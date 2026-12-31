// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the autosaves: the files they write, when they write none, and the preferences that
//! set them.

use std::path::{Path, PathBuf};

use glam::{DVec3, dvec2};
use seamwright_cmd::CommandId;
use seamwright_doc::{ParamName, ParamValues, Value, native};

use super::drape::{click_simulate, running, snapshot, stop};
use crate::AutosaveTarget;
use crate::fixtures::{Shell, scratch_dir, shell_rect};

/// The name of the project file the tests save.
const PROJECT: &str = "Skirt.seamwright";

/// Saves the active document to `path`, as the menu command does.
fn save_as(shell: &mut Shell, path: &Path) {
    let param = ParamName::new("path").unwrap();
    let params = ParamValues::from([(param, Value::Path(path.to_path_buf()))]);
    let command = CommandId::parse("seamwright.save_as").unwrap();
    shell.app_mut().run_command(&command, &params, None);
    shell.step();
}

/// The number of objects the project file at `path` holds, read as `shell` reads it.
fn objects_in(shell: &Shell, path: &Path) -> usize {
    let registry = shell.app().session().registry();
    let bytes = std::fs::read(path).unwrap();
    native::read(&bytes, registry.catalog())
        .unwrap()
        .document
        .len()
}

/// Whether the active document has changes its file does not.
fn modified(shell: &Shell) -> bool {
    let open = shell.app().session().active_document().unwrap();
    open.editor().is_modified()
}

/// A shell whose active document, with one note, is saved as `PROJECT` in `root` and then given
/// a second note, autosaving to `target` every minute. Returns the path of the project file.
fn changed_project(root: &Path, target: AutosaveTarget) -> (Shell, PathBuf) {
    let mut shell = Shell::start_at(root, |config| config);
    let preferences = shell.app_mut().preferences_mut();
    preferences.autosave_minutes = 1;
    preferences.autosave_to = target;
    shell.run("pad.add_note", ParamValues::new());
    let path = root.join(PROJECT);
    save_as(&mut shell, &path);
    shell.run("pad.add_note", ParamValues::new());
    (shell, path)
}

/// The numbered file `number` of the project in `root`.
fn numbered(root: &Path, number: u32) -> PathBuf {
    root.join(format!("Skirt autosave {number:03}.seamwright"))
}

/// A numbered autosave leaves the project, its file and its changed mark as they were, and no
/// file is written while nothing has changed since the last one.
#[test]
fn a_numbered_autosave_leaves_the_project_and_is_not_repeated_without_a_change() {
    let root = scratch_dir();
    let (mut shell, path) = changed_project(&root, AutosaveTarget::NumberedFiles);
    let before = std::fs::read(&path).unwrap();
    shell.advance(61.0);
    assert_eq!(objects_in(&shell, &numbered(&root, 1)), 2);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(modified(&shell));
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.path(), Some(path.as_path()));
    shell.advance(61.0);
    assert!(!numbered(&root, 2).exists());
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(61.0);
    assert_eq!(objects_in(&shell, &numbered(&root, 2)), 3);
}

/// An autosave to the project file writes it as Save does and clears the changed mark.
#[test]
fn an_autosave_to_the_project_file_clears_the_changed_mark() {
    let root = scratch_dir();
    let (mut shell, path) = changed_project(&root, AutosaveTarget::ProjectFile);
    shell.advance(61.0);
    assert_eq!(objects_in(&shell, &path), 2);
    assert!(!modified(&shell));
    assert!(!numbered(&root, 1).exists());
}

/// A change made while the project file is being written is not in the file, so the project
/// stays marked as changed.
#[test]
fn a_project_edited_while_its_file_is_written_stays_changed() {
    let root = scratch_dir();
    let (mut shell, path) = changed_project(&root, AutosaveTarget::ProjectFile);
    let add = CommandId::parse("pad.add_note").unwrap();
    let app = shell.app_mut();
    app.autosave_documents();
    // No frame runs here, so the result of the write is not taken in before the edit.
    app.session_mut()
        .run(&add, &ParamValues::new(), None)
        .unwrap();
    app.finish_writes();
    assert_eq!(objects_in(&shell, &path), 2);
    assert!(modified(&shell));
}

/// A project never saved has nowhere to be autosaved to: it stays changed and nothing is
/// reported.
#[test]
fn a_project_never_saved_gets_no_autosave() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root, |config| config);
    shell.app_mut().preferences_mut().autosave_minutes = 1;
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(61.0);
    assert!(modified(&shell));
    assert_eq!(shell.status(), "");
    let written = std::fs::read_dir(&*root)
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().is_file())
        .count();
    assert_eq!(written, 0);
}

/// A run of failed autosaves is reported once, and a failure after one that worked again.
#[test]
fn a_failing_autosave_is_reported_once_until_one_works() {
    let root = scratch_dir();
    let (mut shell, path) = changed_project(&root, AutosaveTarget::ProjectFile);
    // A folder where the project file belongs makes its write fail.
    let aside = root.join("aside");
    let block = |path: &Path| {
        std::fs::rename(path, &aside).unwrap();
        std::fs::create_dir(path).unwrap();
    };
    let unblock = |path: &Path| {
        std::fs::remove_dir(path).unwrap();
        std::fs::rename(&aside, path).unwrap();
    };
    block(&path);
    shell.advance(61.0);
    assert!(
        shell.status().starts_with("Autosave failed: "),
        "{}",
        shell.status()
    );
    assert!(modified(&shell));
    shell.app_mut().clear_status();
    shell.advance(61.0);
    assert_eq!(shell.status(), "");
    unblock(&path);
    shell.advance(61.0);
    assert!(!modified(&shell));
    shell.run("pad.add_note", ParamValues::new());
    block(&path);
    shell.advance(61.0);
    assert!(
        shell.status().starts_with("Autosave failed: "),
        "{}",
        shell.status()
    );
}

/// An autosave while the cloth is being simulated writes the file and leaves the run going.
#[test]
fn an_autosave_during_a_simulation_leaves_it_running() {
    let root = scratch_dir();
    let (mut shell, _path) = changed_project(&root, AutosaveTarget::NumberedFiles);
    shell.show_panel("view3d.main");
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(120.0, 120.0));
    let position = Value::List(vec![Value::Point3(DVec3::new(0.0, 400.0, 0.0))]);
    shell.run_pattern(
        "scene.transform",
        &[
            ("objects", Value::RefList(vec![piece])),
            ("position", position),
        ],
    );
    shell.select(&[piece]);
    click_simulate(&mut shell);
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while snapshot(&shell).is_none_or(|s| s.steps == 0) {
        assert!(std::time::Instant::now() < bound);
        shell.step();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    shell.advance(61.0);
    assert!(running(&shell));
    assert!(numbered(&root, 1).is_file());
    stop(&mut shell);
}

/// The four settings of the Saving page, set with clicks and typing, give numbered files at the
/// interval and cap set.
#[test]
fn the_saving_page_sets_how_the_project_is_autosaved() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root, |config| config);
    shell.run("pad.add_note", ParamValues::new());
    save_as(&mut shell, &root.join(PROJECT));
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Saving");
    shell.enter_value("Autosave every", "1");
    shell.choose("Autosave to", "Project file");
    shell.choose("Autosave to", "Numbered files");
    shell.type_into("Keep", "1");
    shell.press("Enter");
    shell.enter_value("Crash copy every", "3");
    let preferences = shell.app().preferences();
    assert_eq!(preferences.autosave_minutes, 1);
    assert_eq!(preferences.autosave_to, AutosaveTarget::NumberedFiles);
    assert_eq!(preferences.autosave_keep, Some(1));
    assert_eq!(preferences.crash_copy_minutes, 3);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(61.0);
    assert_eq!(objects_in(&shell, &numbered(&root, 1)), 2);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(61.0);
    assert_eq!(objects_in(&shell, &numbered(&root, 2)), 3);
    assert!(!numbered(&root, 1).exists());
}
