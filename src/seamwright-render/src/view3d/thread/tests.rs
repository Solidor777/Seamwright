// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the render thread: the slot a scene is handed over through, the set the thread
//! publishes and the end of the thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use glam::{DVec3, dvec3};
use seamwright_geom::{Solid, SolidShape};

use super::{RenderLink, RenderThread, Shared};
use crate::fixtures::gpu_device;
use crate::view3d::{SceneBuffers, SceneCloth, SceneSolid, View3dScene};

/// The document number of the scenes the tests hand over.
const DOCUMENT: u64 = 3;

/// A scene of one 200 mm cube with the change number `solids_change` and one 400 mm square
/// cloth whose mesh and positions numbers are both `cloth_numbers`.
fn scene_with_cloth(solids_change: u64, cloth_numbers: u64) -> View3dScene {
    let shape = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    View3dScene {
        document: DOCUMENT,
        solids: vec![SceneSolid {
            solid: Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).expect("a valid cube"),
            selected: false,
        }],
        solids_change,
        cloths: vec![SceneCloth {
            positions: Arc::new(vec![
                dvec3(-200.0, 0.0, 0.0),
                dvec3(200.0, 0.0, 0.0),
                dvec3(200.0, 400.0, 0.0),
                dvec3(-200.0, 400.0, 0.0),
            ]),
            positions_change: cloth_numbers,
            triangles: Arc::new(vec![[0, 1, 2], [0, 2, 3]]),
            mesh_change: cloth_numbers,
            selected: false,
        }],
        ..View3dScene::default()
    }
}

/// Waits until the thread behind `link` has published the newest scene handed over, polling
/// every millisecond, and fails after 10 seconds.
fn wait_until_caught_up(link: &RenderLink) {
    let bound = Instant::now() + Duration::from_secs(10);
    while !link.caught_up() {
        assert!(
            Instant::now() < bound,
            "the render thread did not publish within 10 s"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Two scenes handed over before the thread takes one: the thread gets the second, and the
/// window has caught up only once that one is published.
#[test]
fn a_newer_scene_replaces_one_not_yet_taken() {
    let shared = Shared::new();
    shared.hand_over(Arc::new(View3dScene {
        solids_change: 1,
        ..View3dScene::default()
    }));
    shared.hand_over(Arc::new(View3dScene {
        solids_change: 2,
        ..View3dScene::default()
    }));
    let (number, scene) = shared.take().unwrap();
    assert_eq!((number, scene.solids_change), (2, 2));
    assert!(!shared.caught_up());
    shared.publish(number, Arc::new(SceneBuffers::new()));
    assert!(shared.caught_up());
}

/// The thread prepares the scene handed over into a set that holds the scene's numbers,
/// publishes it and asks for a repaint.
#[test]
fn timed_the_render_thread_publishes_the_scene_handed_over() {
    let (device, queue) = gpu_device();
    let repaints = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&repaints);
    let thread = RenderThread::start(
        device,
        queue,
        Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let link = thread.link();
    assert!(link.caught_up());
    link.hand_over(Arc::new(scene_with_cloth(7, 9)));
    wait_until_caught_up(&link);
    assert_eq!(
        link.latest(DOCUMENT).unwrap().numbers(),
        (Some(7), vec![(Some(9), Some(9), false)])
    );
    assert!(repaints.load(Ordering::SeqCst) >= 1);
}

/// Dropping the thread right after a hand-over returns: the thread either published the scene
/// or ended before it took it. The test hangs if the join does not return.
#[test]
fn dropping_the_render_thread_ends_it() {
    let (device, queue) = gpu_device();
    let thread = RenderThread::start(device, queue, Arc::new(|| {}));
    let link = thread.link();
    link.hand_over(Arc::new(scene_with_cloth(1, 1)));
    drop(thread);
    assert!(link.latest(DOCUMENT).is_none() || link.caught_up());
}

/// The newest set is given only for the document its scene shows, so a view that changed to
/// another document does not draw the shapes of the one before.
#[test]
fn timed_a_set_is_given_only_for_the_document_it_was_made_from() {
    let (device, queue) = gpu_device();
    let thread = RenderThread::start(device, queue, Arc::new(|| {}));
    let link = thread.link();
    link.hand_over(Arc::new(scene_with_cloth(1, 1)));
    wait_until_caught_up(&link);
    assert!(link.latest(DOCUMENT).is_some());
    assert!(link.latest(DOCUMENT + 1).is_none());
}

/// A scene the thread cannot prepare (a triangle names a vertex that does not exist) ends the
/// thread; the link's owner can see that, and dropping the thread resumes its panic.
#[test]
fn timed_a_panic_on_the_render_thread_is_seen_and_resumed() {
    let (device, queue) = gpu_device();
    let thread = RenderThread::start(device, queue, Arc::new(|| {}));
    assert!(!thread.has_ended());
    let mut scene = scene_with_cloth(1, 1);
    scene.cloths[0].triangles = Arc::new(vec![[0, 1, 9]]);
    thread.link().hand_over(Arc::new(scene));
    let bound = Instant::now() + Duration::from_secs(10);
    while !thread.has_ended() {
        assert!(Instant::now() < bound, "the thread did not end within 10 s");
        std::thread::sleep(Duration::from_millis(1));
    }
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(thread)));
    assert!(dropped.is_err());
}
