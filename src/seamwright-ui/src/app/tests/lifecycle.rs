// SPDX-License-Identifier: GPL-3.0-only
//! Tests for autosave, crash recovery, recent files, session restore, quitting and closing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use seamwright_cmd::CommandId;
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::AppDirs;
use crate::fixtures::{FakeDialogs, Shell, scratch_dir};

/// The crash copy interval of the shells that must not write again within the frames a command
/// takes: long against the frames a key press runs, short against `Shell::advance`.
const SLOW_COPY_SECONDS: u64 = 30;

/// A shell over `root` with a crash copy interval of `SLOW_COPY_SECONDS` and file pickers, and
/// those pickers.
fn slow_copies_with_dialogs(root: &Path) -> (Shell, FakeDialogs) {
    let dialogs = FakeDialogs::default();
    let given = dialogs.clone();
    let interval = Duration::from_secs(SLOW_COPY_SECONDS);
    let shell = Shell::start_at(root, |config| {
        config
            .with_crash_copy_interval(interval)
            .with_file_dialogs(Box::new(given))
    });
    (shell, dialogs)
}

/// The folder of the recovery slot `slot` under `root`.
fn slot_dir(root: &Path, slot: &str) -> PathBuf {
    AppDirs::at(root).data.join("recovery").join(slot)
}

/// Overwrites every recovery copy in the slot `slot` with bytes that are no document.
fn corrupt_copies(root: &Path, slot: &str) {
    for entry in std::fs::read_dir(slot_dir(root, slot)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "seamwright") {
            std::fs::write(&path, b"not a document").unwrap();
        }
    }
}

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
fn crash_copies_of_modified_documents_are_written_on_their_timer() {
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

/// A crash right after a save must not offer the older copy written before the save.
#[test]
fn a_crash_after_a_save_does_not_offer_the_older_copy() {
    let scratch = scratch_dir();
    let (mut shell, dialogs) = slow_copies_with_dialogs(&scratch);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(SLOW_COPY_SECONDS as f64 + 1.0);
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    let root = shell.crash();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

/// A crash right after closing a document without saving does not offer its copy.
#[test]
fn a_crash_after_a_close_does_not_offer_the_closed_copy() {
    let scratch = scratch_dir();
    let (mut shell, _dialogs) = slow_copies_with_dialogs(&scratch);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(SLOW_COPY_SECONDS as f64 + 1.0);
    shell.press("Mod+W");
    shell.click("Close Without Saving");
    assert_eq!(shell.app().session().documents().count(), 0);
    let root = shell.crash();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

/// A copy that cannot be opened keeps its run for the next start.
#[test]
fn recover_keeps_a_run_whose_copy_cannot_be_opened() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    corrupt_copies(&root, "slot-0");
    let mut shell = Shell::start_quick_at(&root);
    shell.click("Recover");
    assert!(!shell.app().recovery_offered());
    assert!(!shell.status().is_empty());
    let root = shell.quit();
    assert!(Shell::start_quick_at(&root).app().recovery_offered());
}

/// With two crashed runs, Recover answers the run whose copy opened and keeps only the run whose
/// copy failed, so nothing is lost and nothing is offered twice.
#[test]
fn recover_answers_the_runs_that_opened_and_keeps_the_one_that_failed() {
    let root = scratch_dir();
    let mut first = Shell::start_quick_at(&root);
    save_as(&mut first, "a.seamwright");
    first.run("pad.add_note", ParamValues::new());
    first.advance(1.5);
    let root = first.crash();
    let mut second = Shell::start_quick_at(&root);
    second.press("Escape");
    second.run("seamwright.new", ParamValues::new());
    let other = save_as(&mut second, "b.seamwright");
    second.run("pad.add_note", ParamValues::new());
    second.advance(1.5);
    let root = second.crash();
    corrupt_copies(&root, "slot-0");

    let mut third = Shell::start_quick_at(&root);
    assert!(third.has("a.seamwright") && third.has("b.seamwright"));
    third.click("Recover");
    let recovered = third.app().session().documents();
    let recovered: Vec<_> = recovered
        .filter(|(_, open)| open.editor().is_modified())
        .map(|(_, open)| open.path().map(Path::to_path_buf))
        .collect();
    assert_eq!(recovered, [Some(other)]);
    let root = third.quit();

    let fourth = Shell::start_quick_at(&root);
    assert!(fourth.app().recovery_offered());
    assert!(fourth.has("a.seamwright"));
    assert!(!fourth.has("b.seamwright"));
}

/// While the recovery dialog is open the timer leaves the last run's session file alone.
#[test]
fn the_session_file_is_not_rewritten_while_the_recovery_dialog_is_open() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    save_as(&mut shell, "a.seamwright");
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    assert!(shell.app().recovery_offered());
    shell.advance(1.5);
    let session = std::fs::read_to_string(AppDirs::at(&root).data.join("session.json")).unwrap();
    assert!(session.contains("a.seamwright"));
}

/// Save All saves every modified document in turn, then quits.
#[test]
fn save_all_over_two_documents_saves_both_then_quits() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    shell.run("pad.add_note", ParamValues::new());
    let first = shell.root().join("one.seamwright");
    let second = shell.root().join("two.seamwright");
    dialogs.answer_save(Some(first.clone()));
    dialogs.answer_save(Some(second.clone()));
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(first.is_file() && second.is_file());
    assert!(shell.app().should_close());
}

/// A cancelled save of the second document stops the quit and leaves that document modified.
#[test]
fn cancelling_the_second_save_of_save_all_stops_the_quit() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    shell.run("pad.add_note", ParamValues::new());
    let first = shell.root().join("one.seamwright");
    dialogs.answer_save(Some(first.clone()));
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(first.is_file());
    assert!(!shell.app().should_close());
    assert!(!shell.app().quit_asked());
    assert_eq!(shell.status(), "Quit cancelled");
    let documents = shell.app().session().documents();
    let modified = documents.filter(|(_, open)| open.editor().is_modified());
    assert_eq!(modified.count(), 1);
}

/// A saved file that is gone at the next start is named in the status bar, and the start goes
/// on with an empty document.
#[test]
fn session_restore_names_a_file_that_has_gone() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let path = save_as(&mut shell, "front.seamwright");
    let root = shell.quit();
    std::fs::rename(&path, path.with_extension("moved")).unwrap();
    let shell = Shell::start_quick_at(&root);
    assert!(shell.status().contains("Could not reopen"));
    assert_eq!(shell.app().session().documents().count(), 1);
    assert!(open_paths(&shell).is_empty());
}

/// A failed crash copy write is reported in the status bar.
#[test]
fn a_crash_copy_write_failure_is_reported() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    let recovery = AppDirs::at(&root).data.join("recovery");
    let slot = std::fs::read_dir(recovery)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    // A folder where the copy file belongs makes the write of the copy fail. A copy an earlier
    // timer write made is moved aside first.
    for number in 0..8 {
        let blocker = slot.path().join(format!("doc-{number}.seamwright"));
        if blocker.is_file() {
            std::fs::rename(&blocker, blocker.with_extension("aside")).unwrap();
        }
        std::fs::create_dir(blocker).unwrap();
    }
    shell.advance(1.5);
    assert!(shell.status().contains("Crash copies are off"));
}

/// Puts a folder where each copy file of the run's recovery slot belongs, so every copy write
/// fails.
fn block_copy_writes(root: &Path) {
    let recovery = AppDirs::at(root).data.join("recovery");
    let slot = std::fs::read_dir(recovery)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    for number in 0..8 {
        std::fs::create_dir(slot.path().join(format!("doc-{number}.seamwright"))).unwrap();
    }
}

/// Starts a shell with a long crash copy interval, one modified document left open and a second, modified one
/// that the next save writes to a file. Copy writes fail from then on.
fn two_documents_with_failing_copies() -> (Shell, FakeDialogs, PathBuf) {
    let scratch = scratch_dir();
    let (mut shell, dialogs) = slow_copies_with_dialogs(&scratch);
    shell.run("pad.add_note", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    shell.run("pad.add_note", ParamValues::new());
    block_copy_writes(shell.root());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    (shell.keeping(scratch), dialogs, path)
}

/// A save whose recovery copy write fails says so in the status bar, although a successful
/// command clears the status.
#[test]
fn a_save_whose_recovery_write_fails_shows_the_failure() {
    let (mut shell, _dialogs, path) = two_documents_with_failing_copies();
    shell.press("Mod+S");
    assert!(path.is_file());
    shell.app_mut().finish_writes();
    assert!(shell.status().contains("Crash copies are off"));
}

/// The failure of a save's copy write is shown even when a timer write failed before and its
/// message is gone.
#[test]
fn a_save_reports_a_copy_failure_after_an_earlier_one() {
    let (mut shell, _dialogs, path) = two_documents_with_failing_copies();
    shell.advance(SLOW_COPY_SECONDS as f64 + 1.0);
    assert!(shell.status().contains("Crash copies are off"));
    shell.press("Mod+S");
    assert!(path.is_file());
    shell.app_mut().finish_writes();
    assert!(shell.status().contains("Crash copies are off"));
}

/// Close Without Saving does nothing when the document the dialog asked about is no longer open.
#[test]
fn close_without_saving_leaves_the_active_document_when_the_asked_one_has_gone() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    shell.run("pad.add_note", ParamValues::new());
    let handles: Vec<_> = shell.app().session().documents().map(|(h, _)| h).collect();
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    let close = CommandId::parse("seamwright.close").unwrap();
    let discard = ParamValues::from([(ParamName::new("discard").unwrap(), Value::Bool(true))]);
    let session = &mut shell.app_mut().session;
    assert!(session.set_active(handles[1]));
    session.run(&close, &discard, None).unwrap();
    shell.step();
    shell.click("Close Without Saving");
    let remaining: Vec<_> = shell.app().session().documents().map(|(h, _)| h).collect();
    assert_eq!(remaining, [handles[0]]);
    assert!(!shell.app().close_asked());
}

/// Close Without Saving closes the document the dialog asked about, even when another one has
/// become active meanwhile.
#[test]
fn close_without_saving_closes_the_document_the_dialog_asked_about() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    shell.run("pad.add_note", ParamValues::new());
    let handles: Vec<_> = shell.app().session().documents().map(|(h, _)| h).collect();
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    shell.app_mut().session.set_active(handles[0]);
    shell.step();
    shell.click("Close Without Saving");
    let remaining: Vec<_> = shell.app().session().documents().map(|(h, _)| h).collect();
    assert_eq!(remaining, [handles[0]]);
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

/// The data-folder file `name` of the per-user folders under `root`.
fn data_file(root: &Path, name: &str) -> PathBuf {
    AppDirs::at(root).data.join(name)
}

/// Writes bytes that no settings parser accepts as the data-folder file `name` under `root`.
fn break_data_file(root: &Path, name: &str) -> PathBuf {
    let path = data_file(root, name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    path
}

/// A recent-files list that cannot be read is named in the status bar, and the file is still
/// there, byte for byte, after the run saves a document and quits.
#[test]
fn an_unusable_recent_files_list_is_named_and_kept() {
    let root = scratch_dir();
    let path = break_data_file(&root, "recent.json");
    let mut shell = Shell::start_quick_at(&root);
    assert!(shell.status().contains("recent.json"), "{}", shell.status());
    assert!(shell.has(&shell.status()));
    save_as(&mut shell, "front.seamwright");
    shell.quit();
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}

/// A session list that cannot be read is named in the status bar, and the file is still there,
/// byte for byte, after the run quits.
#[test]
fn an_unusable_session_list_is_named_and_kept() {
    let root = scratch_dir();
    let path = break_data_file(&root, "session.json");
    let mut shell = Shell::start_quick_at(&root);
    assert!(
        shell.status().contains("session.json"),
        "{}",
        shell.status()
    );
    assert!(shell.has(&shell.status()));
    save_as(&mut shell, "front.seamwright");
    shell.quit();
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}

/// A file that fails to reopen does not hide the start-up messages about an unusable settings
/// file and about crash copies being off.
#[test]
fn a_failed_reopen_keeps_the_other_start_up_messages() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let path = save_as(&mut shell, "front.seamwright");
    let root = shell.quit();
    std::fs::rename(&path, path.with_extension("moved")).unwrap();
    break_data_file(&root, "recent.json");
    let recovery = data_file(&root, "recovery");
    std::fs::rename(&recovery, data_file(&root, "recovery_old")).unwrap();
    std::fs::write(&recovery, b"in the way").unwrap();
    let shell = Shell::start_quick_at(&root);
    let status = shell.status();
    assert!(status.contains("recent.json"), "{status}");
    assert!(status.contains("Crash copies are off"), "{status}");
    assert!(status.contains("Could not reopen"), "{status}");
}

/// The window's close button while the close dialog is open keeps that dialog and opens no
/// second one.
#[test]
fn window_close_while_the_close_dialog_is_open_opens_no_second_dialog() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    shell.request_close();
    assert!(shell.app().close_asked());
    assert!(!shell.app().quit_asked());
}

/// The window's close button while Save and Close waits for a path opens no quit dialog.
#[test]
fn window_close_while_save_and_close_waits_opens_no_dialog() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.press("Mod+W");
    shell.click("Save and Close");
    assert!(!shell.app().close_asked());
    shell.request_close();
    assert!(!shell.app().quit_asked());
    assert!(!shell.app().close_asked());
}
