// SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{LOG_FILE, PREVIOUS_LOG_FILE, open_log};

/// A fresh, empty folder under the workspace's temporary folder, for a test that writes files.
///
/// The name holds the process id, the time this process made its first folder (in nanoseconds
/// since the Unix epoch) and a counter, so a later process that gets the same process id never
/// meets this process's files. The folder is made with `create_dir`, which fails when the name
/// exists, so a reused folder fails the test instead of leaking its files into it. Every call
/// returns a new folder.
fn scratch_dir() -> PathBuf {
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
    dir
}

#[test]
fn a_new_run_keeps_the_previous_log_and_starts_an_empty_one() {
    let data = scratch_dir().join("data");
    {
        let mut first = open_log(&data).unwrap();
        std::io::Write::write_all(&mut first, b"first run").unwrap();
    }
    assert!(data.join(LOG_FILE).is_file());
    drop(open_log(&data).unwrap());
    assert_eq!(
        std::fs::read(data.join(PREVIOUS_LOG_FILE)).unwrap(),
        b"first run"
    );
    assert_eq!(std::fs::read(data.join(LOG_FILE)).unwrap(), b"");
}
