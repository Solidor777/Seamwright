// SPDX-License-Identifier: GPL-3.0-only
//! The executable's log: a file in the data folder, replaced on each run.

use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

use tracing::Level;

/// The file name of the current run's log, inside the data folder.
pub const LOG_FILE: &str = "seamwright.log";

/// The file name the previous run's log is renamed to, inside the data folder.
pub const PREVIOUS_LOG_FILE: &str = "seamwright.previous.log";

/// Starts the log of this run in `data` and returns the new, empty file.
///
/// Creates `data` when it is missing. A log left by the run before is renamed over
/// `PREVIOUS_LOG_FILE`, so the log of the run before a crash survives one restart.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
///
/// let file = open_log(Path::new("data")).unwrap();
/// drop(file);
/// ```
pub fn open_log(data: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(data)?;
    let current = data.join(LOG_FILE);
    if current.exists() {
        std::fs::rename(&current, data.join(PREVIOUS_LOG_FILE))?;
    }
    File::create(current)
}

/// Installs the global `tracing` subscriber: level INFO and above, no ANSI colours.
///
/// With `Some(data)` the output goes to the log file `open_log` opens there. Without a folder,
/// or when the file cannot be opened, it goes to standard error, and a warning gives the reason.
/// A subscriber that is already installed stays in place.
///
/// # Examples
///
/// ```no_run
/// init(None);
/// tracing::info!("started");
/// ```
pub fn init(data: Option<&Path>) {
    let opened = data.map(open_log);
    let builder = tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_ansi(false);
    let (installed, problem) = match opened {
        Some(Ok(file)) => (
            builder.with_writer(Mutex::new(file)).try_init().is_ok(),
            None,
        ),
        Some(Err(error)) => (
            builder.with_writer(std::io::stderr).try_init().is_ok(),
            Some(format!("the log file could not be opened: {error}")),
        ),
        None => (
            builder.with_writer(std::io::stderr).try_init().is_ok(),
            None,
        ),
    };
    if let (true, Some(reason)) = (installed, problem) {
        tracing::warn!("{reason}");
    }
}

#[cfg(test)]
mod tests;
