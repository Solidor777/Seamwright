// SPDX-License-Identifier: GPL-3.0-only
//! Tests for autosave, crash recovery, recent files, session restore, quitting and closing.

use std::path::{Path, PathBuf};

use seamwright_cmd::CommandId;
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::AppDirs;
use crate::fixtures::{Shell, scratch_dir};

/// The number of objects in the active document.
fn note_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().len()
}

/// Saves the active document to `name` under the shell's root as the shell does when a command
/// runs, and returns the path.
fn save_as(shell: &mut Shell, name: &str) -> PathBuf {
    let path = shell.root().join(name);
    let param = ParamName::new("path").unwrap();
    let params = ParamValues::from([(param, Value::Path(path.clone()))]);
    let command = CommandId::parse("seamwright.save_as").unwrap();
    shell.app_mut().run_command(&command, &params, None);
    shell.step();
    path
}

/// The paths of the open documents that have one, in the order opened.
fn open_paths(shell: &Shell) -> Vec<PathBuf> {
    let documents = shell.app().session().documents();
    documents
        .filter_map(|(_, d)| d.path().map(Path::to_path_buf))
        .collect()
}

/// On its timer the shell writes a copy of each modified document and lists it in the manifest.
#[test]
fn autosave_writes_modified_documents_on_its_timer() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let recovery = AppDirs::at(&root).data.join("recovery");
    let slot = std::fs::read_dir(&recovery)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let bytes = std::fs::read(slot.join("recovery.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(manifest["documents"].as_array().unwrap().len(), 1);
}

/// Recover opens each copy as a modified document under the path it was saved in, and answers
/// the crashed run for good.
#[test]
fn recovering_after_a_crash_reopens_the_copy_under_its_original_path() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let path = save_as(&mut shell, "front.seamwright");
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    assert!(shell.app().recovery_offered());
    assert!(shell.has("front.seamwright"));
    shell.click("Recover");
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 1);
    let doc = s.active_document().unwrap();
    assert_eq!(doc.path(), Some(path.as_path()));
    assert!(doc.editor().is_modified());
    assert_eq!(doc.editor().document().len(), 1);
    let root = shell.quit();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

/// Discard opens none of the copies and answers the crashed run for good.
#[test]
fn discarding_resolves_the_crashed_run() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.click("Discard");
    assert_eq!(note_count(&shell), 0);
    let root = shell.quit();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

/// Escape on the recovery dialog leaves the crashed run for the next start.
#[test]
fn deciding_later_offers_recovery_again_next_start() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.press("Escape");
    assert!(!shell.app().recovery_offered());
    let root = shell.quit();
    assert!(Shell::start_quick_at(&root).app().recovery_offered());
}

/// A run that left no modified document is not a crash worth offering.
#[test]
fn a_crashed_run_with_no_changes_is_not_offered() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.advance(1.5);
    let root = shell.crash();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

/// The documents of the last run reopen in order with the same one active, except one that a
/// recovered copy stands in for.
#[test]
fn session_restore_reopens_saved_documents_and_skips_recovered_ones() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let front = save_as(&mut shell, "front.seamwright");
    shell.run("seamwright.new", ParamValues::new());
    let back = save_as(&mut shell, "back.seamwright");
    let root = shell.quit();
    let shell = Shell::start_quick_at(&root);
    assert_eq!(open_paths(&shell), [front.clone(), back.clone()]);
    let active = shell.app().session().active_document().unwrap();
    assert_eq!(active.path(), Some(back.as_path()));

    let mut shell = shell;
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.click("Recover");
    let paths = open_paths(&shell);
    assert_eq!(paths.iter().filter(|p| **p == back).count(), 1);
    assert!(paths.contains(&front));
}

/// A saved file is listed in the File menu and the palette, and choosing one that has gone drops
/// it from the list and says so.
#[test]
fn recent_files_appear_in_the_file_menu_and_palette_and_missing_ones_are_dropped() {
    let mut shell = Shell::start();
    let path = save_as(&mut shell, "front.seamwright");
    assert_eq!(shell.app().recent_paths(), std::slice::from_ref(&path));
    let entry = format!("front.seamwright ({})", path.parent().unwrap().display());
    shell.click("File");
    shell.click("Open Recent");
    assert!(shell.has(&entry));
    shell.press("Escape");
    shell.press("Mod+Shift+P");
    let labels = shell.app().palette_labels().unwrap();
    assert!(labels.iter().any(|l| l == "Open Recent: front.seamwright"));
    shell.press("Escape");
    std::fs::rename(&path, path.with_extension("moved")).unwrap();
    shell.click("File");
    shell.click("Open Recent");
    shell.click(&entry);
    assert!(shell.status().contains("no longer available"));
    assert!(shell.app().recent_paths().is_empty());
}

/// Quit asks first while a document has unsaved changes; Cancel keeps the program open.
#[test]
fn quit_with_unsaved_documents_asks_first() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.click("File");
    shell.click("Quit");
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
    shell.click("Cancel");
    assert!(!shell.app().quit_asked());
    shell.click("File");
    shell.click("Quit");
    shell.click("Quit Without Saving");
    assert!(shell.app().should_close());
}

/// Save All saves every modified document, then quits.
#[test]
fn save_all_saves_each_modified_document_then_quits() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(path.is_file());
    assert!(shell.app().should_close());
}

/// A cancelled save picker during Save All stops the quit.
#[test]
fn cancelling_a_save_during_save_all_stops_the_quit() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(!shell.app().should_close());
    assert_eq!(shell.status(), "Quit cancelled");
}

/// The window's close button asks about unsaved documents as the quit command does.
#[test]
fn window_close_with_an_unsaved_document_asks_first() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.request_close();
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
}

/// An unmodified document closes at once, from the menu and from its shortcut, and closing the
/// last one opens no new one.
#[test]
fn closing_an_unmodified_document_needs_no_answer() {
    let mut shell = Shell::start();
    shell.run("seamwright.new", ParamValues::new());
    let first = shell.app().session().documents().next().map(|(h, _)| h);
    shell.click("File");
    shell.click("Close");
    assert!(!shell.app().close_asked());
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(shell.app().session().active(), first);
    shell.press("Mod+W");
    assert_eq!(shell.app().session().documents().count(), 0);
    assert!(!shell.app().should_close());
}

/// Closing a modified document asks; Cancel keeps it and Close Without Saving drops it.
#[test]
fn closing_an_unsaved_document_asks_and_cancel_keeps_it() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    assert_eq!(shell.app().session().documents().count(), 1);
    shell.click("Cancel");
    assert!(!shell.app().close_asked());
    assert_eq!(note_count(&shell), 1);
    shell.press("Mod+W");
    shell.click("Close Without Saving");
    assert_eq!(shell.app().session().documents().count(), 0);
}

/// Save and Close writes the file, then closes the document.
#[test]
fn save_and_close_saves_first() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+W");
    shell.click("Save and Close");
    assert!(path.is_file());
    assert_eq!(shell.app().session().documents().count(), 0);
    assert!(!shell.app().close_asked());
}

/// While a dialog is open no shortcut runs, a click outside it does not answer it, and Enter
/// chooses its first button because no widget has the focus.
#[test]
fn an_open_dialog_stops_shortcuts_ignores_outside_clicks_and_takes_enter() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
    shell.primary_click_document_area();
    assert!(shell.app().close_asked());
    shell.press("Enter");
    assert!(path.is_file());
    assert_eq!(shell.app().session().documents().count(), 0);
}

/// A cancelled save picker keeps the document open and says the close was cancelled.
#[test]
fn cancelling_the_picker_from_the_close_dialog_keeps_the_document() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    dialogs.answer_save(None);
    shell.press("Mod+W");
    shell.click("Save and Close");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(note_count(&shell), 1);
    assert_eq!(shell.status(), "Close cancelled");
}
