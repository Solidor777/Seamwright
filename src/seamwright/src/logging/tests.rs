// SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{LOG_FILE, PREVIOUS_LOG_FILE, init, install_panic_hook, open_log, subscriber};

/// A fresh, empty folder under the workspace's temporary folder, for a test that writes files.
///
/// The name holds the process id, the time this process made its first folder (in nanoseconds
/// since the Unix epoch) and a counter, so a later process that gets the same process id never
/// meets this process's files. The folder is made with `create_dir`, which fails when the name
/// exists, so a reused folder fails the test instead of leaking its files into it. Every call
/// returns a new folder.
fn scratch_dir() -> ScratchDir {
    /// The number of the next folder this process makes.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    /// The time this process made its first folder.
    static STARTED: OnceLock<u128> = OnceLock::new();
    let started = *STARTED.get_or_init(|| {
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        since_epoch.map_or(0, |elapsed| elapsed.as_nanos())
    });
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let dir = temp.join(format!("seamwright-{}-{started}-{n}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    ScratchDir(dir)
}

/// A scratch folder that moves itself to the recycle bin when it is dropped, so a test run leaves
/// nothing behind in the temporary folder. A folder the system cannot recycle (a file in it is
/// still open) stays where it is.
struct ScratchDir(PathBuf);

impl std::ops::Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        trash::delete(&self.0).ok();
    }
}

/// Holds the process-wide panic hook for one test. Tests run on parallel threads of one process
/// and each replaces and restores the hook, so two of them at once would restore each other's.
fn hold_panic_hook() -> std::sync::MutexGuard<'static, ()> {
    /// The one lock every test that replaces the panic hook takes.
    static HOOK: Mutex<()> = Mutex::new(());
    HOOK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Starts a run in `data` that writes `text` to its log and ends.
fn run_that_logs(data: &Path, text: &[u8]) {
    let (mut file, rotation) = open_log(data).unwrap();
    assert!(rotation.is_none());
    std::io::Write::write_all(&mut file, text).unwrap();
}

#[test]
fn a_new_run_keeps_the_previous_log_and_starts_an_empty_one() {
    let scratch = scratch_dir();
    let data = scratch.join("data");
    run_that_logs(&data, b"first run");
    assert!(data.join(LOG_FILE).is_file());
    drop(open_log(&data).unwrap());
    assert_eq!(
        std::fs::read(data.join(PREVIOUS_LOG_FILE)).unwrap(),
        b"first run"
    );
    assert_eq!(std::fs::read(data.join(LOG_FILE)).unwrap(), b"");
}

#[test]
fn a_second_rotation_replaces_the_existing_previous_log() {
    let scratch = scratch_dir();
    let data = scratch.join("data");
    run_that_logs(&data, b"first run");
    run_that_logs(&data, b"second run");
    drop(open_log(&data).unwrap());
    assert_eq!(
        std::fs::read(data.join(PREVIOUS_LOG_FILE)).unwrap(),
        b"second run"
    );
    assert_eq!(std::fs::read(data.join(LOG_FILE)).unwrap(), b"");
}

#[test]
fn a_failed_rotation_still_opens_an_empty_log_and_returns_the_error() {
    let scratch = scratch_dir();
    let data = scratch.join("data");
    run_that_logs(&data, b"first run");
    let blocker = data.join(PREVIOUS_LOG_FILE);
    std::fs::create_dir(&blocker).unwrap();
    std::fs::write(blocker.join("occupant"), b"x").unwrap();
    let (file, rotation) = open_log(&data).unwrap();
    drop(file);
    assert!(rotation.is_some());
    assert_eq!(std::fs::read(data.join(LOG_FILE)).unwrap(), b"");
}

#[test]
fn a_panic_reaches_the_log_through_the_hook() {
    let _hook = hold_panic_hook();
    let scratch = scratch_dir();
    let data = scratch.join("data");
    let (file, _) = open_log(&data).unwrap();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .finish();
    let original = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    install_panic_hook();
    tracing::subscriber::with_default(subscriber, || {
        let outcome = std::panic::catch_unwind(|| panic!("the marker of this panic"));
        assert!(outcome.is_err());
    });
    drop(std::panic::take_hook());
    std::panic::set_hook(original);
    let text = std::fs::read_to_string(data.join(LOG_FILE)).unwrap();
    assert!(text.contains("the marker of this panic"), "{text}");
    assert!(text.contains("tests.rs"), "{text}");
}

/// The folder for the test that installs the process-wide log. The log file stays open until the
/// process ends, so the folder cannot be recycled by the test. Its name is fixed and a folder an
/// earlier run left is recycled first, so at most one such folder exists.
fn installed_log_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp")
        .join("seamwright-installed-log");
    if dir.exists() {
        trash::delete(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn init_logs_the_rotation_failure_and_toolkit_records_into_the_new_log() {
    let _hook = hold_panic_hook();
    let data = installed_log_dir().join("data");
    run_that_logs(&data, b"first run");
    let blocker = data.join(PREVIOUS_LOG_FILE);
    std::fs::create_dir(&blocker).unwrap();
    std::fs::write(blocker.join("occupant"), b"x").unwrap();
    let original = std::panic::take_hook();
    init(Some(&data));
    init(None);
    log::info!("a record from the log crate");
    let outcome = std::panic::catch_unwind(|| panic!("a panic after init"));
    assert!(outcome.is_err());
    drop(std::panic::take_hook());
    std::panic::set_hook(original);
    let text = std::fs::read_to_string(data.join(LOG_FILE)).unwrap();
    assert!(text.contains("a panic after init"), "{text}");
    assert!(text.contains("could not be replaced"), "{text}");
    assert!(text.contains("a record from the log crate"), "{text}");
}

/// A writer that appends to a shared buffer.
#[derive(Clone, Default)]
struct Buffer(std::sync::Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Buffer {
    type Writer = Buffer;

    fn make_writer(&'a self) -> Buffer {
        self.clone()
    }
}

/// In a build that records scope times, the interface toolkit's frame mark stays out of the log
/// and the toolkit's messages stay in.
#[cfg(feature = "profile")]
#[test]
fn the_log_leaves_out_the_toolkits_timers_and_keeps_its_messages() {
    let buffer = Buffer::default();
    tracing::subscriber::with_default(subscriber(buffer.clone()), || {
        tracing::event!(target: "eframe::native", tracing::Level::INFO, tracy.frame_mark = true);
        tracing::info!(target: "eframe::native", "a toolkit line");
    });
    let text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(!text.contains("frame_mark"), "{text}");
    assert!(text.contains("a toolkit line"), "{text}");
}

/// The MCP library's info lines stay out of the log, its warnings stay in, and other targets
/// keep their info lines.
#[test]
fn the_log_drops_the_mcp_librarys_info_lines_but_keeps_its_warnings() {
    let buffer = Buffer::default();
    tracing::subscriber::with_default(subscriber(buffer.clone()), || {
        tracing::info!(target: "rmcp::service", "a request line");
        tracing::warn!(target: "rmcp::service", "a warning line");
        tracing::info!(target: "seamwright_ui", "a program line");
    });
    let text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(!text.contains("a request line"), "{text}");
    assert!(text.contains("a warning line"), "{text}");
    assert!(text.contains("a program line"), "{text}");
}
