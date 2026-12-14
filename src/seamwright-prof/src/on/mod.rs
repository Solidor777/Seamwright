// SPDX-License-Identifier: GPL-3.0-only
//! The recorder used with the `profile` feature: groups, scope sites, the scope guard, one span
//! buffer per thread, frame marks, and the session that gathers them.
//!
//! Hidden coupling: a scope is recorded only while a session runs, and a session is identified by
//! its generation number. Groups and sites cache what they resolved for one generation, and a
//! span is kept only when its guard's generation is still the running one, so nothing recorded
//! for one session reaches the next.

mod write;

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use crate::SessionConfig;

/// The environment variable that lists the groups to record, comma-separated. Unset, empty or
/// `all` records every group.
const GROUPS_VARIABLE: &str = "SEAMWRIGHT_PROFILE";

/// The environment variable that names the profile file.
const OUTPUT_VARIABLE: &str = "SEAMWRIGHT_PROFILE_OUT";

/// The profile file used when `OUTPUT_VARIABLE` is unset, relative to the current directory.
const DEFAULT_OUTPUT: [&str; 3] = ["debug", "dumps", "profile.txt"];

/// The generation of the running session; 0 while none runs. A scope reads this first, so a
/// build that is not recording pays one atomic read per scope.
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// The last generation handed out.
static LAST_GENERATION: AtomicU32 = AtomicU32::new(0);

/// The instant every time of the recorder is measured from.
static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Whether a session runs. A second `start` waits on `FREED` until it is false.
static BUSY: Mutex<bool> = Mutex::new(false);

/// Signalled when a session ends.
static FREED: Condvar = Condvar::new();

/// What the running session has gathered apart from the thread buffers.
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The span buffer of every thread that has opened a scope and may still hold spans.
static THREADS: Mutex<Vec<Arc<ThreadShared>>> = Mutex::new(Vec::new());

/// The error of the last attempt to write a profile file.
static WRITE_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Locks `mutex`. A lock poisoned by a panic elsewhere is still taken: the recorder's data stays
/// usable after a panic, which is when the panic hook writes the profile.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One timed scope: its name id, its nesting depth on its thread, and its start and length in
/// nanoseconds on the recorder's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    /// The id of the scope's name in the session's name table.
    pub(crate) name: u32,
    /// How many recorded scopes were open on the thread when this one opened.
    pub(crate) depth: u16,
    /// When the scope opened, nanoseconds.
    pub(crate) start_ns: u64,
    /// How long the scope ran, nanoseconds.
    pub(crate) len_ns: u64,
}

/// The spans of one thread, or of one named track such as the GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Track {
    /// The thread's or track's name.
    pub(crate) name: String,
    /// Its spans, sorted by start and then by depth.
    pub(crate) spans: Vec<Span>,
}

/// Everything a session recorded, ready to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dump {
    /// The group and scope name of every name id.
    pub(crate) names: Vec<(String, String)>,
    /// The tracks. When the session has frames, the thread that marked them is first.
    pub(crate) tracks: Vec<Track>,
    /// The start of every frame, nanoseconds.
    pub(crate) frames: Vec<u64>,
    /// When the session started, nanoseconds.
    pub(crate) started_ns: u64,
    /// When the dump was taken, nanoseconds.
    pub(crate) ended_ns: u64,
}

/// A timer group: a name, and whether the running session records it.
///
/// # Examples
///
/// ```
/// static SIM: seamwright_prof::Group = seamwright_prof::Group::new("sim");
/// # let _ = &SIM;
/// ```
#[derive(Debug)]
pub struct Group {
    /// The group's name.
    name: &'static str,
    /// The generation this was resolved for, shifted left by one, with the low bit set when that
    /// session records the group.
    cached: AtomicU32,
}

impl Group {
    /// A group named `name`.
    ///
    /// # Examples
    ///
    /// ```
    /// static SIM: seamwright_prof::Group = seamwright_prof::Group::new("sim");
    /// # let _ = &SIM;
    /// ```
    pub const fn new(name: &'static str) -> Group {
        Group {
            name,
            cached: AtomicU32::new(0),
        }
    }

    /// Whether the session of `generation` records this group. The first call in a session asks
    /// the session and notes the group as seen; later calls read the cached answer.
    fn is_on(&self, generation: u32) -> bool {
        let cached = self.cached.load(Ordering::Relaxed);
        if cached >> 1 == generation {
            return cached & 1 == 1;
        }
        let mut state = lock(&STATE);
        let Some(state) = state.as_mut().filter(|s| s.generation == generation) else {
            return false;
        };
        let on = state.wants(self.name);
        state.seen.insert(self.name);
        self.cached
            .store(generation << 1 | u32::from(on), Ordering::Relaxed);
        on
    }
}

/// The place in the source of one scope: its name, and its id in the running session's name
/// table.
///
/// # Examples
///
/// ```
/// static STEP: seamwright_prof::Site = seamwright_prof::Site::new("solver.step");
/// # let _ = &STEP;
/// ```
#[derive(Debug)]
pub struct Site {
    /// The scope's name.
    name: &'static str,
    /// The generation the id was given in, in the high 32 bits, and the id in the low 32.
    cached: AtomicU64,
}

impl Site {
    /// A site named `name`.
    ///
    /// # Examples
    ///
    /// ```
    /// static STEP: seamwright_prof::Site = seamwright_prof::Site::new("solver.step");
    /// # let _ = &STEP;
    /// ```
    pub const fn new(name: &'static str) -> Site {
        Site {
            name,
            cached: AtomicU64::new(0),
        }
    }

    /// The id of this site's name in the session of `generation`, or `None` when that session has
    /// ended.
    fn id(&self, group: &Group, generation: u32) -> Option<u32> {
        let cached = self.cached.load(Ordering::Relaxed);
        if (cached >> 32) as u32 == generation {
            return Some(cached as u32);
        }
        let mut state = lock(&STATE);
        let state = state.as_mut().filter(|s| s.generation == generation)?;
        let id = state.intern(group.name, self.name);
        self.cached.store(
            u64::from(generation) << 32 | u64::from(id),
            Ordering::Relaxed,
        );
        Some(id)
    }
}

/// The part of a thread's recorder state that other threads read.
#[derive(Debug)]
struct ThreadShared {
    /// The thread's name with white space replaced, or `thread-N` for an unnamed thread.
    name: String,
    /// When the oldest scope still open at depth 0 on this thread opened, nanoseconds;
    /// `u64::MAX` when none is open.
    oldest_open_ns: AtomicU64,
    /// The spans of scopes that have closed, in closing order.
    spans: Mutex<Vec<Span>>,
}

/// A thread's recorder state.
struct Local {
    /// The part other threads read. `THREADS` holds a second reference, so the spans outlive the
    /// thread.
    shared: Arc<ThreadShared>,
    /// How many recorded scopes are open on this thread.
    depth: Cell<u16>,
}

impl Local {
    /// The state of the calling thread, entered in `THREADS`.
    fn register() -> Local {
        let mut threads = lock(&THREADS);
        let name = match std::thread::current().name() {
            Some(name) => write::field(name),
            None => format!("thread-{}", threads.len()),
        };
        let shared = Arc::new(ThreadShared {
            name,
            oldest_open_ns: AtomicU64::new(u64::MAX),
            spans: Mutex::new(Vec::new()),
        });
        threads.push(Arc::clone(&shared));
        Local {
            shared,
            depth: Cell::new(0),
        }
    }
}

thread_local! {
    /// The calling thread's recorder state, made on its first recorded scope or frame mark.
    static LOCAL: Local = Local::register();
}

/// What the running session has gathered apart from the thread buffers.
struct State {
    /// The session's generation.
    generation: u32,
    /// The session's configuration.
    config: SessionConfig,
    /// When the session started, nanoseconds.
    started_ns: u64,
    /// The group and scope name of every name id.
    names: Vec<(&'static str, &'static str)>,
    /// The id of every group and scope name pair.
    ids: HashMap<(&'static str, &'static str), u32>,
    /// The groups a scope has asked about.
    seen: BTreeSet<&'static str>,
    /// The start of every frame, nanoseconds.
    frames: Vec<u64>,
    /// The thread that marked the first frame.
    frame_thread: Option<Arc<ThreadShared>>,
    /// The spans recorded on named tracks, by track name, in first-use order.
    tracks: Vec<(&'static str, Vec<Span>)>,
}

impl State {
    /// Whether the session records the group named `name`.
    fn wants(&self, name: &str) -> bool {
        match &self.config.groups {
            Some(groups) => groups.iter().any(|group| group == name),
            None => true,
        }
    }

    /// The id of the pair of `group` and `name`, given on first use.
    fn intern(&mut self, group: &'static str, name: &'static str) -> u32 {
        if let Some(id) = self.ids.get(&(group, name)) {
            return *id;
        }
        let id = self.names.len() as u32;
        self.names.push((group, name));
        self.ids.insert((group, name), id);
        id
    }

    /// What the session has recorded so far. With `take` the thread buffers are emptied;
    /// without it they are copied.
    fn dump(&self, take: bool) -> Dump {
        let threads = lock(&THREADS);
        let mut tracks = Vec::new();
        let mut frame_track = None;
        for thread in threads.iter() {
            let mut buffer = lock(&thread.spans);
            let spans = if take {
                std::mem::take(&mut *buffer)
            } else {
                buffer.clone()
            };
            let marks_frames = self
                .frame_thread
                .as_ref()
                .is_some_and(|marker| Arc::ptr_eq(marker, thread));
            if marks_frames {
                frame_track = Some(tracks.len());
            } else if spans.is_empty() {
                continue;
            }
            tracks.push(Track {
                name: thread.name.clone(),
                spans,
            });
        }
        if let Some(at) = frame_track {
            tracks[..=at].rotate_right(1);
        }
        for (name, spans) in &self.tracks {
            tracks.push(Track {
                name: (*name).to_owned(),
                spans: spans.clone(),
            });
        }
        for track in &mut tracks {
            track.spans.sort_by_key(|span| (span.start_ns, span.depth));
        }
        Dump {
            names: self
                .names
                .iter()
                .map(|(group, name)| ((*group).to_owned(), (*name).to_owned()))
                .collect(),
            tracks,
            frames: self.frames.clone(),
            started_ns: self.started_ns,
            ended_ns: now_ns(),
        }
    }
}

/// The scope a guard has open.
#[derive(Debug)]
struct Open {
    /// The generation of the session the scope opened in.
    generation: u32,
    /// The id of the scope's name.
    name: u32,
    /// The scope's depth on its thread.
    depth: u16,
    /// When the scope opened, nanoseconds.
    start_ns: u64,
}

/// The guard of one running scope: the scope is recorded when the guard drops.
///
/// # Examples
///
/// ```
/// seamwright_prof::group!(SIM, "sim");
/// seamwright_prof::scope!(SIM, "solver.step");
/// ```
#[derive(Debug)]
pub struct ScopeGuard {
    /// The open scope, or `None` when no session runs or the session does not record the group.
    open: Option<Open>,
}

impl ScopeGuard {
    /// Opens a scope of `site` in `group`. Nothing is recorded when no session runs or the
    /// running session does not record `group`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_prof::{Group, ScopeGuard, Site};
    ///
    /// static SIM: Group = Group::new("sim");
    /// static STEP: Site = Site::new("solver.step");
    /// let guard = ScopeGuard::enter(&SIM, &STEP);
    /// drop(guard);
    /// ```
    #[inline]
    pub fn enter(group: &'static Group, site: &'static Site) -> ScopeGuard {
        let generation = GENERATION.load(Ordering::Relaxed);
        if generation == 0 || !group.is_on(generation) {
            return ScopeGuard { open: None };
        }
        let Some(name) = site.id(group, generation) else {
            return ScopeGuard { open: None };
        };
        let Ok(depth) = LOCAL.try_with(|local| {
            let depth = local.depth.get();
            local.depth.set(depth.saturating_add(1));
            depth
        }) else {
            return ScopeGuard { open: None };
        };
        let start_ns = now_ns();
        if depth == 0 {
            let _ = LOCAL.try_with(|local| {
                local
                    .shared
                    .oldest_open_ns
                    .store(start_ns, Ordering::Relaxed);
            });
        }
        ScopeGuard {
            open: Some(Open {
                generation,
                name,
                depth,
                start_ns,
            }),
        }
    }
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        let end_ns = now_ns();
        let _ = LOCAL.try_with(|local| {
            local.depth.set(local.depth.get().saturating_sub(1));
            if open.depth == 0 {
                local
                    .shared
                    .oldest_open_ns
                    .store(u64::MAX, Ordering::Relaxed);
            }
            if GENERATION.load(Ordering::Relaxed) == open.generation {
                lock(&local.shared.spans).push(Span {
                    name: open.name,
                    depth: open.depth,
                    start_ns: open.start_ns,
                    len_ns: end_ns.saturating_sub(open.start_ns),
                });
            }
        });
    }
}

/// A recording session. Scopes are recorded from `start` until the session finishes or drops.
///
/// # Examples
///
/// ```
/// let session = seamwright_prof::start(seamwright_prof::SessionConfig::default());
/// assert_eq!(session.finish().is_some(), seamwright_prof::ENABLED);
/// ```
#[derive(Debug)]
pub struct Session {
    /// The session's generation.
    generation: u32,
}

impl Session {
    /// Ends the session and returns its profile as text. When the configuration names a file the
    /// text is also written there; a failure to write is kept for `last_write_error`.
    ///
    /// Scopes still open on any thread are left out.
    ///
    /// # Examples
    ///
    /// ```
    /// let session = seamwright_prof::start(seamwright_prof::SessionConfig::default());
    /// assert_eq!(session.finish().is_some(), seamwright_prof::ENABLED);
    /// ```
    pub fn finish(self) -> Option<String> {
        self.end()
    }

    /// Ends the session when it still runs and returns its profile.
    fn end(&self) -> Option<String> {
        if GENERATION
            .compare_exchange(self.generation, 0, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return None;
        }
        let state = lock(&STATE).take()?;
        let text = write::render(&state.dump(true));
        store(&state.config, &text);
        *lock(&BUSY) = false;
        FREED.notify_one();
        Some(text)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end();
    }
}

/// Writes `text` to the file `config` names, making its folder, and keeps a failure for
/// `last_write_error`.
fn store(config: &SessionConfig, text: &str) {
    let Some(path) = &config.output else {
        return;
    };
    let written = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => std::fs::create_dir_all(folder),
        _ => Ok(()),
    }
    .and_then(|()| std::fs::write(path, text));
    *lock(&WRITE_ERROR) = written
        .err()
        .map(|error| format!("{}: {error}", path.display()));
}

/// Starts a session with `config`. Only one session runs in a process: a second call waits until
/// the running session has ended.
///
/// # Examples
///
/// ```
/// let session = seamwright_prof::start(seamwright_prof::SessionConfig::default());
/// assert_eq!(session.finish().is_some(), seamwright_prof::ENABLED);
/// ```
#[must_use = "the session ends when this value is dropped"]
pub fn start(config: SessionConfig) -> Session {
    let mut busy = lock(&BUSY);
    while *busy {
        busy = FREED.wait(busy).unwrap_or_else(PoisonError::into_inner);
    }
    *busy = true;
    drop(busy);
    {
        let mut threads = lock(&THREADS);
        threads.retain(|thread| Arc::strong_count(thread) > 1);
        for thread in threads.iter() {
            lock(&thread.spans).clear();
        }
    }
    *lock(&WRITE_ERROR) = None;
    let generation = LAST_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    *lock(&STATE) = Some(State {
        generation,
        config,
        started_ns: now_ns(),
        names: Vec::new(),
        ids: HashMap::new(),
        seen: BTreeSet::new(),
        frames: Vec::new(),
        frame_thread: None,
        tracks: Vec::new(),
    });
    GENERATION.store(generation, Ordering::Release);
    Session { generation }
}

/// Starts a session configured by the environment: `SEAMWRIGHT_PROFILE` lists the groups to
/// record, comma-separated (unset, empty or `all` records every group), and
/// `SEAMWRIGHT_PROFILE_OUT` names the file (unset, `debug/dumps/profile.txt` under the current
/// directory).
///
/// # Examples
///
/// ```no_run
/// let session = seamwright_prof::start_from_env();
/// drop(session);
/// ```
#[must_use = "the session ends when this value is dropped"]
pub fn start_from_env() -> Session {
    let groups = std::env::var(GROUPS_VARIABLE).ok().and_then(|list| {
        let names: Vec<String> = list
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        let all = names.is_empty() || names.iter().any(|name| name == "all");
        (!all).then_some(names)
    });
    let output = match std::env::var_os(OUTPUT_VARIABLE) {
        Some(path) if !path.is_empty() => path.into(),
        _ => DEFAULT_OUTPUT.iter().collect(),
    };
    start(SessionConfig {
        groups,
        output: Some(output),
        ..SessionConfig::default()
    })
}

/// Writes the running session's profile to its file without ending the session. It does nothing
/// when no session runs, the session names no file, or the recorder's state is locked by the
/// calling thread's own interrupted work (a panic inside the recorder).
///
/// # Examples
///
/// ```
/// seamwright_prof::write_now();
/// ```
pub fn write_now() {
    let Ok(state) = STATE.try_lock() else {
        return;
    };
    if let Some(state) = state.as_ref() {
        let text = write::render(&state.dump(false));
        store(&state.config, &text);
    }
}

/// The error of the last attempt to write a profile file since the last session started, if that
/// attempt failed.
///
/// # Examples
///
/// ```
/// let session = seamwright_prof::start(seamwright_prof::SessionConfig::default());
/// drop(session);
/// assert!(seamwright_prof::last_write_error().is_none());
/// ```
pub fn last_write_error() -> Option<String> {
    lock(&WRITE_ERROR).clone()
}

/// Marks the start of a frame on the calling thread. The frame runs to the next mark. The thread
/// that marks the first frame of a session is the session's frame thread.
///
/// # Examples
///
/// ```
/// seamwright_prof::mark_frame();
/// ```
pub fn mark_frame() {
    let generation = GENERATION.load(Ordering::Relaxed);
    if generation == 0 {
        return;
    }
    let now = now_ns();
    let Ok(shared) = LOCAL.try_with(|local| Arc::clone(&local.shared)) else {
        return;
    };
    let mut state = lock(&STATE);
    if let Some(state) = state.as_mut().filter(|s| s.generation == generation) {
        state.frames.push(now);
        state.frame_thread.get_or_insert(shared);
    }
}

/// The time on the recorder's clock: nanoseconds since the clock's first use in the process.
///
/// # Examples
///
/// ```
/// let now = seamwright_prof::now_ns();
/// assert!(seamwright_prof::ENABLED || now == 0);
/// ```
#[inline]
pub fn now_ns() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// Records a span measured elsewhere (on the GPU, for one) on the track named `track`:
/// `start_ns` on the recorder's clock, `len_ns` long, at `depth` on that track. Nothing is
/// recorded when no session runs or the running session does not record `group`.
///
/// # Examples
///
/// ```
/// use seamwright_prof::{Group, Site};
///
/// static GPU: Group = Group::new("gpu");
/// static CLOTH: Site = Site::new("view3d.cloth");
/// seamwright_prof::record_track_span("gpu", &GPU, &CLOTH, 0, seamwright_prof::now_ns(), 1_000);
/// ```
pub fn record_track_span(
    track: &'static str,
    group: &'static Group,
    site: &'static Site,
    depth: u16,
    start_ns: u64,
    len_ns: u64,
) {
    let generation = GENERATION.load(Ordering::Relaxed);
    if generation == 0 || !group.is_on(generation) {
        return;
    }
    let Some(name) = site.id(group, generation) else {
        return;
    };
    let mut state = lock(&STATE);
    let Some(state) = state.as_mut().filter(|s| s.generation == generation) else {
        return;
    };
    let span = Span {
        name,
        depth,
        start_ns,
        len_ns,
    };
    match state.tracks.iter_mut().find(|(name, _)| *name == track) {
        Some((_, spans)) => spans.push(span),
        None => state.tracks.push((track, vec![span])),
    }
}

#[cfg(test)]
mod tests;
