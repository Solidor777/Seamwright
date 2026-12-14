// SPDX-License-Identifier: GPL-3.0-only
//! The render thread: the thread that prepares the buffers the 3D view draws.
//!
//! One value goes in and one comes out. The window thread hands over a described scene
//! ([`RenderLink::hand_over`]); the thread prepares it into a set of buffers with a
//! [`ScenePreparer`] and publishes the set ([`RenderLink::latest`]); the window thread draws the
//! newest set published, when it was made from the document on screen. A scene handed over before the thread took the one before it replaces
//! that one, so the thread never works through a backlog. The thread holds no lock while it
//! prepares, so a hand-over and a read of the newest set wait only for another short exchange of
//! one value. It reads no document: a scene shares the data it describes.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::{SceneBuffers, ScenePreparer, View3dScene};

#[cfg(test)]
mod tests;

/// The name of the render thread.
const THREAD_NAME: &str = "seamwright-render";

/// What the window thread leaves for the render thread and the counts both read.
struct Inbox {
    /// The newest scene handed over that the thread has not taken, with its number.
    scene: Option<(u64, Arc<View3dScene>)>,
    /// How many scenes were handed over; the number of the newest one.
    handed: u64,
    /// The number of the scene the newest published set was made from.
    published: u64,
    /// Whether the thread is asked to end.
    stop: bool,
}

/// What the render thread and its links share.
struct Shared {
    /// The inbox.
    inbox: Mutex<Inbox>,
    /// Wakes the thread when a scene is handed over or the thread is asked to end.
    wake: Condvar,
    /// The newest set the thread published.
    newest: Mutex<Option<Arc<SceneBuffers>>>,
}

impl Shared {
    /// An empty inbox and no published set.
    fn new() -> Shared {
        Shared {
            inbox: Mutex::new(Inbox {
                scene: None,
                handed: 0,
                published: 0,
                stop: false,
            }),
            wake: Condvar::new(),
            newest: Mutex::new(None),
        }
    }

    /// The inbox. A lock poisoned by a panic elsewhere is still used: the inbox is plain values
    /// that a panic cannot leave half changed.
    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The slot of the newest published set, with the same rule for a poisoned lock.
    fn newest(&self) -> MutexGuard<'_, Option<Arc<SceneBuffers>>> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Leaves `scene` for the thread, in place of a scene it has not taken, and wakes it.
    fn hand_over(&self, scene: Arc<View3dScene>) {
        let mut inbox = self.inbox();
        inbox.handed += 1;
        inbox.scene = Some((inbox.handed, scene));
        self.wake.notify_all();
    }

    /// Waits for a scene and takes it with its number; `None` once the thread is asked to end.
    fn take(&self) -> Option<(u64, Arc<View3dScene>)> {
        let mut inbox = self.inbox();
        loop {
            if inbox.stop {
                return None;
            }
            if let Some(scene) = inbox.scene.take() {
                return Some(scene);
            }
            inbox = self
                .wake
                .wait(inbox)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Makes `set`, prepared from the scene of number `number`, the newest published set. The
    /// set is stored before the number, so a reader that sees the number finds the set.
    fn publish(&self, number: u64, set: Arc<SceneBuffers>) {
        *self.newest() = Some(set);
        self.inbox().published = number;
    }

    /// Whether the newest published set was made from the newest scene handed over; true when
    /// none was handed over.
    fn caught_up(&self) -> bool {
        let inbox = self.inbox();
        inbox.published >= inbox.handed
    }
}

/// The running render thread. Dropping it ends the thread.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
///
/// use seamwright_render::view3d::{RenderThread, View3dScene};
///
/// fn run(device: wgpu::Device, queue: wgpu::Queue) {
///     let thread = RenderThread::start(device, queue, Arc::new(|| {}));
///     thread.link().hand_over(Arc::new(View3dScene::default()));
/// }
/// ```
pub struct RenderThread {
    /// What the thread and the links share.
    shared: Arc<Shared>,
    /// The thread, until it is joined.
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for RenderThread {
    /// Writes the type name only; the thread and its slots carry no useful text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderThread").finish_non_exhaustive()
    }
}

impl RenderThread {
    /// Starts the thread `seamwright-render`. It waits for a scene, prepares it on `device` and
    /// `queue` into a set of buffers with no lock held, publishes the set and calls `repaint`,
    /// then waits again. `repaint` is called on the render thread; it asks the window to draw.
    ///
    /// # Panics
    ///
    /// When the system cannot start a thread.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::sync::Arc;
    ///
    /// use seamwright_render::view3d::RenderThread;
    ///
    /// fn start(device: wgpu::Device, queue: wgpu::Queue) -> RenderThread {
    ///     RenderThread::start(device, queue, Arc::new(|| {}))
    /// }
    /// ```
    pub fn start(
        device: wgpu::Device,
        queue: wgpu::Queue,
        repaint: Arc<dyn Fn() + Send + Sync>,
    ) -> RenderThread {
        let shared = Arc::new(Shared::new());
        let inner = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                let mut preparer = ScenePreparer::new();
                while let Some((number, scene)) = inner.take() {
                    let set = preparer.prepare(&device, &queue, &scene);
                    inner.publish(number, set);
                    repaint();
                }
            })
            .expect("the system starts the render thread");
        RenderThread {
            shared,
            thread: Some(thread),
        }
    }

    /// Whether the thread has ended. A thread that was not dropped ends only by a panic, which
    /// dropping the `RenderThread` resumes.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::RenderThread;
    ///
    /// fn resume_panic(thread: RenderThread) -> Option<RenderThread> {
    ///     (!thread.has_ended()).then_some(thread)
    /// }
    /// ```
    pub fn has_ended(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// A link to the thread: what the window thread hands scenes over through and reads the
    /// newest set from. A link outlives the thread; after the thread ended a hand-over is never
    /// prepared.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::RenderThread;
    ///
    /// fn idle(thread: &RenderThread) -> bool {
    ///     thread.link().caught_up()
    /// }
    /// ```
    pub fn link(&self) -> RenderLink {
        RenderLink {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl Drop for RenderThread {
    /// Asks the thread to end and joins it; resumes a panic of the thread unless this thread is
    /// already unwinding.
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        self.shared.inbox().stop = true;
        self.shared.wake.notify_all();
        if let Err(panic) = thread.join()
            && !std::thread::panicking()
        {
            std::panic::resume_unwind(panic);
        }
    }
}

/// The window thread's side of the render thread. Copies share one thread.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
///
/// use seamwright_render::view3d::{RenderLink, View3dScene};
///
/// fn send(link: &RenderLink) {
///     link.hand_over(Arc::new(View3dScene::default()));
/// }
/// ```
#[derive(Clone)]
pub struct RenderLink {
    /// What the thread and the links share.
    shared: Arc<Shared>,
}

impl std::fmt::Debug for RenderLink {
    /// Whether the thread has caught up; the slots carry no other useful text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderLink")
            .field("caught_up", &self.caught_up())
            .finish_non_exhaustive()
    }
}

impl RenderLink {
    /// Hands `scene` to the thread to prepare. It replaces a scene handed over earlier that the
    /// thread has not taken. The call does not wait for the thread's work.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::sync::Arc;
    ///
    /// use seamwright_render::view3d::{RenderLink, View3dScene};
    ///
    /// fn send(link: &RenderLink, scene: &Arc<View3dScene>) {
    ///     link.hand_over(Arc::clone(scene));
    /// }
    /// ```
    pub fn hand_over(&self, scene: Arc<View3dScene>) {
        self.shared.hand_over(scene);
    }

    /// The newest set the thread published, when it was made from a scene of the document of
    /// number `document` ([`View3dScene::document`]); `None` before the first set and while the
    /// newest one shows another document. The set can be older than the newest scene handed over;
    /// [`RenderLink::caught_up`] tells.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::{RenderLink, View3dRenderer};
    ///
    /// fn draw(link: &RenderLink, renderer: &View3dRenderer, pass: &mut wgpu::RenderPass<'_>) {
    ///     renderer.paint(pass, link.latest(1).as_deref());
    /// }
    /// ```
    pub fn latest(&self, document: u64) -> Option<Arc<SceneBuffers>> {
        self.shared
            .newest()
            .as_ref()
            .filter(|set| set.shows(document))
            .map(Arc::clone)
    }

    /// Whether the newest published set was made from the newest scene handed over. True when
    /// no scene was handed over.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::RenderLink;
    ///
    /// fn settled(link: &RenderLink) -> bool {
    ///     link.caught_up()
    /// }
    /// ```
    pub fn caught_up(&self) -> bool {
        self.shared.caught_up()
    }
}
