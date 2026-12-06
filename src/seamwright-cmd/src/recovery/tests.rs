// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the recovery store: crashed, live, closed and resolved runs, and what a slot holds.

use seamwright_doc::view::{DisplayMode, ViewState};
use seamwright_doc::{ParamName, ParamValues, Value};

use super::*;
use crate::builtin::{CMD_OPEN_RECOVERED, CMD_SAVE_AS, builtin_mods};
use crate::fixtures::{GeoMod, scratch_dir};
use crate::{CommandId, Mod, Registry};

/// A session over the built-in mods and `GeoMod`, with one new document that holds one note.
fn modified_session() -> Session {
    let builtin = builtin_mods();
    let mods = builtin
        .iter()
        .map(|a_mod| a_mod.as_ref())
        .chain(std::iter::once(&GeoMod as &dyn Mod));
    let mut session = Session::new(std::sync::Arc::new(Registry::from_mods(mods).unwrap()));
    for id in ["seamwright.new", "geo.add_note"] {
        session
            .run(&CommandId::parse(id).unwrap(), &ParamValues::new(), None)
            .unwrap();
    }
    session
}

/// The sorted names of the entries of the folder `dir`.
fn file_names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).unwrap();
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The sorted names of the slot folders under `root`.
fn slot_names(root: &Path) -> Vec<String> {
    let names = file_names(root).into_iter();
    names.filter(|name| name.starts_with("slot-")).collect()
}

/// The parameters of the save-as command for the file `path`.
fn save_as_params(path: PathBuf) -> ParamValues {
    ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path))])
}

/// A run that wrote a copy and ended without closing is offered by the next run, with the
/// document and its undo history.
#[test]
fn a_run_that_ends_without_close_is_offered_after_restart() {
    let root = scratch_dir();
    let (mut store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    let session = modified_session();
    assert_eq!(store.write_modified(&session).unwrap(), 1);
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert_eq!(crashed.len(), 1);
    let docs = crashed[0].documents();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].original, None);
    let loaded = seamwright_doc::native::read(
        &fs::read(&docs[0].file).unwrap(),
        session.registry().catalog(),
    )
    .unwrap();
    assert_eq!(
        loaded.document.content(),
        session
            .active_document()
            .unwrap()
            .editor()
            .document()
            .content()
    );
    assert_eq!(loaded.history.undo_len(), 1);
}

/// A run that closed, and a crashed run the user answered, are not offered again.
#[test]
fn closed_and_resolved_runs_are_not_offered() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    store.close().unwrap();
    let (mut store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_store, mut crashed) = RecoveryStore::open(&root).unwrap();
    crashed.remove(0).resolve().unwrap();
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

/// A second run beside a live one does not offer the live run's slot and does not write to it.
#[test]
fn live_run_is_not_reported_as_crashed() {
    let root = scratch_dir();
    let (mut first, _) = RecoveryStore::open(&root).unwrap();
    first.write_modified(&modified_session()).unwrap();
    let manifest = fs::read(first.slot_dir().join("recovery.json")).unwrap();
    let (second, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    assert_ne!(second.slot_dir(), first.slot_dir());
    second.close().unwrap();
    assert_eq!(
        fs::read(first.slot_dir().join("recovery.json")).unwrap(),
        manifest
    );
}

/// A crashed run one process holds, waiting for the user's answer, is not offered to another.
#[test]
fn a_crashed_run_awaiting_an_answer_is_not_offered_twice() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_second, held) = RecoveryStore::open(&root).unwrap();
    assert_eq!(held.len(), 1);
    let (_third, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

/// A document that was saved loses its copy and its manifest line at the next write.
#[test]
fn saved_documents_leave_the_manifest() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    let mut session = modified_session();
    store.write_modified(&session).unwrap();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    session
        .run(
            &CommandId::parse(CMD_SAVE_AS).unwrap(),
            &save_as_params(path),
            None,
        )
        .unwrap();
    assert_eq!(store.write_modified(&session).unwrap(), 0);
    assert!(
        file_names(store.slot_dir())
            .iter()
            .all(|n| !n.starts_with("doc-")),
        "{:?}",
        file_names(store.slot_dir())
    );
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

/// Resolving a crashed run moves its copies out of the slot.
#[test]
fn resolving_a_crashed_run_retires_its_copies() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_store, mut crashed) = RecoveryStore::open(&root).unwrap();
    let copy = crashed[0].documents()[0].file.clone();
    assert!(copy.is_file());
    crashed.remove(0).resolve().unwrap();
    assert!(!copy.exists());
}

/// A reused slot starts with its lock and manifest only.
#[test]
fn a_reused_slot_keeps_only_its_lock_and_manifest() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    fs::write(store.slot_dir().join("doc-99.seamwright.tmp"), b"left over").unwrap();
    store.close().unwrap();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    assert_eq!(file_names(store.slot_dir()), ["lock", "recovery.json"]);
}

/// The copy of a saved document that changed again records the file it stands in for.
#[test]
fn the_original_path_of_a_changed_saved_document_is_recorded() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    let mut session = modified_session();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    session
        .run(
            &CommandId::parse(CMD_SAVE_AS).unwrap(),
            &save_as_params(path.clone()),
            None,
        )
        .unwrap();
    session
        .run(
            &CommandId::parse("geo.add_note").unwrap(),
            &ParamValues::new(),
            None,
        )
        .unwrap();
    store.write_modified(&session).unwrap();
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert_eq!(crashed[0].documents()[0].original, Some(path));
}

/// The slot of a run that closed is used by the next run.
#[test]
fn slots_are_reused_after_a_clean_close() {
    let root = scratch_dir();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    let slot = store.slot_dir().to_path_buf();
    store.close().unwrap();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    assert_eq!(store.slot_dir(), slot.as_path());
    assert_eq!(slot_names(&root), ["slot-0"]);
}

/// A slot whose manifest cannot be read is neither offered, reused nor changed.
#[test]
fn an_unreadable_manifest_is_left_alone() {
    let root = scratch_dir();
    fs::create_dir_all(root.join("slot-0")).unwrap();
    fs::write(root.join("slot-0").join("recovery.json"), b"not json").unwrap();
    let (store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    assert_ne!(store.slot_dir(), root.join("slot-0").as_path());
    assert_eq!(
        fs::read(root.join("slot-0").join("recovery.json")).unwrap(),
        b"not json"
    );
}

/// A manifest that names a file outside its slot is treated as unreadable.
#[test]
fn a_manifest_that_names_a_file_outside_its_slot_is_left_alone() {
    let root = scratch_dir();
    let outside = root.join("keep.seamwright");
    fs::write(&outside, b"not a copy").unwrap();
    fs::create_dir_all(root.join("slot-0")).unwrap();
    let manifest = br#"{"format":"seamwright-recovery","version":1,"state":"running","documents":[{"file":"../keep.seamwright","original":null}]}"#;
    fs::write(root.join("slot-0").join("recovery.json"), manifest).unwrap();
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    assert!(outside.is_file());
}

/// After a write the slot holds no temporary file.
#[test]
fn a_written_slot_holds_no_temporary_files() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    let names = file_names(store.slot_dir());
    assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
    assert!(names.contains(&"recovery.json".to_string()));
    assert!(names.contains(&"lock".to_string()));
}

/// A recovery copy stores the document's view state, and restoring the copy gives it back.
#[test]
fn a_recovery_copy_keeps_the_view_state() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    let mut session = modified_session();
    let handle = session.active().unwrap();
    let mut state = ViewState::new();
    state.set_display(DisplayMode::Wireframe);
    assert!(session.set_view_state(handle, state.clone()));
    store.write_modified(&session).unwrap();
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    let copy = crashed[0].documents()[0].file.clone();
    let params = ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(copy))]);
    session
        .run(
            &CommandId::parse(CMD_OPEN_RECOVERED).unwrap(),
            &params,
            None,
        )
        .unwrap();
    assert_eq!(session.active_document().unwrap().view_state(), &state);
}
