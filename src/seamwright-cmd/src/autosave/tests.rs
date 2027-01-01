// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the numbered autosaves.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::write_numbered_autosave;
use crate::Session;
use crate::builtin::{DocumentSnapshot, builtin_registry};
use crate::fixtures::scratch_dir;

/// Writes an autosave of a document saved in `file`, keeping `cap` of them, and returns the
/// name of the file written.
fn autosave(file: &Path, cap: Option<u32>, open: &[PathBuf]) -> String {
    let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    let handle = session.add_document(session.new_editor(), Some(file.to_owned()), Vec::new());
    let snapshot = DocumentSnapshot::of(&session, handle).unwrap().unwrap();
    let written = write_numbered_autosave(&snapshot, cap, open).unwrap();
    written.file_name().unwrap().to_str().unwrap().to_owned()
}

/// The names of the files in `folder`.
fn names(folder: &Path) -> BTreeSet<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// The set of `names`.
fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// The first autosave is number one, and the next one is above the highest number there, not in
/// a gap below it.
#[test]
fn numbers_go_on_after_the_highest() {
    let folder = scratch_dir();
    let file = folder.join("Skirt.seamwright");
    assert_eq!(autosave(&file, None, &[]), "Skirt autosave 001.seamwright");
    std::fs::write(folder.join("Skirt autosave 007.seamwright"), b"").unwrap();
    assert_eq!(autosave(&file, None, &[]), "Skirt autosave 008.seamwright");
}

/// A document opened from an autosave counts on with its project's numbers.
#[test]
fn an_opened_autosave_goes_on_with_its_project() {
    let folder = scratch_dir();
    let file = folder.join("Skirt autosave 003.seamwright");
    std::fs::write(&file, b"").unwrap();
    assert_eq!(autosave(&file, None, &[]), "Skirt autosave 004.seamwright");
}

/// Past the cap the oldest autosaves of the project go, and nothing else does: not a file of the
/// user's with a similar name, another project's autosave or an autosave that is open.
#[test]
fn the_cap_retires_only_the_oldest_autosaves() {
    let folder = scratch_dir();
    let kept = [
        "Skirt.seamwright",
        "Skirt autosave 1.seamwright",
        "Skirt autosave 0001.seamwright",
        "Skirt autosave 001 final.seamwright",
        "Coat autosave 001.seamwright",
        "Skirt autosave 001.seamwright",
    ];
    for name in kept {
        std::fs::write(folder.join(name), b"").unwrap();
    }
    for name in [
        "Skirt autosave 002.seamwright",
        "Skirt autosave 003.seamwright",
    ] {
        std::fs::write(folder.join(name), b"").unwrap();
    }
    let open = [folder.join("Skirt autosave 001.seamwright")];
    autosave(&folder.join("Skirt.seamwright"), Some(2), &open);
    let mut expected = set(&kept);
    expected.insert("Skirt autosave 004.seamwright".to_owned());
    assert_eq!(names(&folder), expected);
}

/// The autosave just written stays when the open autosaves alone reach the cap.
#[test]
fn the_cap_never_retires_the_autosave_just_written() {
    let folder = scratch_dir();
    let file = folder.join("Skirt autosave 003.seamwright");
    std::fs::write(&file, b"").unwrap();
    autosave(&file, Some(1), std::slice::from_ref(&file));
    assert_eq!(
        names(&folder),
        set(&[
            "Skirt autosave 003.seamwright",
            "Skirt autosave 004.seamwright",
        ])
    );
}

/// Without a cap every autosave stays.
#[test]
fn no_cap_keeps_every_autosave() {
    let folder = scratch_dir();
    let file = folder.join("Skirt.seamwright");
    for _ in 0..3 {
        autosave(&file, None, &[]);
    }
    assert_eq!(
        names(&folder),
        set(&[
            "Skirt autosave 001.seamwright",
            "Skirt autosave 002.seamwright",
            "Skirt autosave 003.seamwright",
        ])
    );
}
