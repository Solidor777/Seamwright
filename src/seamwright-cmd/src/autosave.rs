// SPDX-License-Identifier: GPL-3.0-only
//! Numbered autosaves: copies of a project beside its file, named `<name> autosave 001` and up.
//!
//! Only a name of exactly this form is counted or retired, so a file the user named is never
//! taken for an autosave.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::builtin::DocumentSnapshot;
use crate::{CommandError, recycle};

#[cfg(test)]
mod tests;

/// What stands between a project's name and the number of an autosave of it.
const INFIX: &str = " autosave ";

/// The number `digits` stands for, if it is a number as an autosave's name writes it: at least
/// three digits, with no more leading zeros than that needs.
fn number(digits: &str) -> Option<u64> {
    let n = digits.parse::<u64>().ok()?;
    (format!("{n:03}") == digits).then_some(n)
}

/// The project name that `stem`, a file name without its extension, belongs to: `stem` without
/// the autosave suffix when it has one.
fn project_name(stem: &str) -> &str {
    match stem.rsplit_once(INFIX) {
        Some((name, digits)) if number(digits).is_some() => name,
        _ => stem,
    }
}

/// The numbers of the autosaves of the project `name` with the extension `extension` in
/// `folder`, ascending, each with its path.
fn autosaves(
    folder: &Path,
    name: &str,
    extension: &str,
) -> Result<Vec<(u64, PathBuf)>, CommandError> {
    let fault = |error: std::io::Error| CommandError::Io {
        path: folder.to_owned(),
        message: error.to_string(),
    };
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(fault)? {
        let entry = entry.map_err(fault)?;
        let file = entry.file_name();
        let digits = file
            .to_str()
            .and_then(|file| file.strip_prefix(name))
            .and_then(|rest| rest.strip_prefix(INFIX))
            .and_then(|rest| rest.strip_suffix(extension))
            .and_then(|rest| rest.strip_suffix('.'));
        if let Some(n) = digits.and_then(number) {
            found.push((n, folder.join(file)));
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// Writes `snapshot` beside its file as the next numbered autosave of its project, one above the
/// highest number there, and returns the path written. An autosave of an autosave counts on
/// with the project's numbers.
///
/// With a `cap`, the oldest autosaves of the project over that many then go to the recycle bin.
/// Those listed in `open` and the one just written stay, even if more than `cap` are left.
///
/// # Errors
///
/// Fails when the folder cannot be listed or the file cannot be written.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use std::sync::Arc;
///
/// use seamwright_cmd::{Session, write_numbered_autosave};
/// use seamwright_cmd::builtin::{DocumentSnapshot, builtin_registry};
///
/// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
/// let folder = temp.join(format!("seamwright-cmd-doc-{}-numbered", std::process::id()));
/// std::fs::create_dir_all(&folder).unwrap();
/// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
/// let file = folder.join("Skirt.seamwright");
/// let handle = session.add_document(session.new_editor(), Some(file), Vec::new());
/// let snapshot = DocumentSnapshot::of(&session, handle).unwrap().unwrap();
/// let written = write_numbered_autosave(&snapshot, None, &[]).unwrap();
/// assert_eq!(written, folder.join("Skirt autosave 001.seamwright"));
/// # seamwright_cmd::recycle(&folder);
/// ```
pub fn write_numbered_autosave(
    snapshot: &DocumentSnapshot,
    cap: Option<u32>,
    open: &[PathBuf],
) -> Result<PathBuf, CommandError> {
    let file = snapshot.path();
    // A bare file name lies in the current folder, which its empty parent does not name.
    let folder = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stem = file.file_stem().and_then(OsStr::to_str);
    let extension = file.extension().and_then(OsStr::to_str);
    let (Some(stem), Some(extension)) = (stem, extension) else {
        return Err(CommandError::NoFormat {
            path: file.to_owned(),
        });
    };
    let name = project_name(stem);
    let found = autosaves(folder, name, extension)?;
    let next = found.last().map_or(0, |(n, _)| *n).saturating_add(1);
    let path = folder.join(format!("{name}{INFIX}{next:03}.{extension}"));
    snapshot.write_to(&path)?;
    if let Some(cap) = cap {
        // `found` was listed before the write, so the new file is counted and never retired.
        let excess = (found.len() + 1).saturating_sub(usize::try_from(cap).unwrap_or(usize::MAX));
        let oldest = found.iter().filter(|(_, file)| !open.contains(file));
        for (_, old) in oldest.take(excess) {
            recycle(old);
        }
    }
    Ok(path)
}
