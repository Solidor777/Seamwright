// SPDX-License-Identifier: GPL-3.0-only
//! Retiring files the program itself no longer needs, and replacing a file in one step.
//!
//! Nothing here deletes permanently: a retired file goes to the recycle bin, where the user can
//! still restore it by hand.

use std::fs;
use std::io;
use std::path::Path;

/// Moves `path` to the recycle bin.
#[cfg(target_os = "macos")]
fn move_to_bin(path: &Path) -> Result<(), trash::Error> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};

    // The default method drives the file manager application, which needs an automation
    // permission a headless run lacks; this method asks the operating system directly.
    let mut context = trash::TrashContext::default();
    context.set_delete_method(DeleteMethod::NsFileManager);
    context.delete(path)
}

/// Moves `path` to the recycle bin.
#[cfg(not(target_os = "macos"))]
fn move_to_bin(path: &Path) -> Result<(), trash::Error> {
    trash::delete(path)
}

/// Moves `path`, a file or a folder, to the recycle bin. A failure is logged and reported to no
/// one, so that it never replaces the result of the operation that retires the path. On macOS it
/// asks the operating system directly, so it needs no automation permission.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
/// let folder = temp.join(format!("seamwright-cmd-doc-{}-recycle", std::process::id()));
/// std::fs::create_dir_all(&folder).unwrap();
/// seamwright_cmd::recycle(&folder);
/// assert!(!folder.exists());
/// ```
pub fn recycle(path: &Path) {
    if let Err(fault) = move_to_bin(path) {
        tracing::warn!(
            path = %path.display(),
            %fault,
            "a file the program no longer needs could not be moved to the recycle bin"
        );
    }
}

/// Writes `bytes` to `path` by way of the file `temporary` in the same folder, so that a
/// failure leaves any file already at `path` as it was. A temporary file left by a failure is
/// moved to the recycle bin.
pub(crate) fn write_replacing(path: &Path, temporary: &Path, bytes: &[u8]) -> io::Result<()> {
    let written = fs::write(temporary, bytes).and_then(|()| fs::rename(temporary, path));
    if written.is_err() && fs::symlink_metadata(temporary).is_ok() {
        recycle(temporary);
    }
    written
}
