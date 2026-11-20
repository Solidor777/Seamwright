// SPDX-License-Identifier: GPL-3.0-only
//! Tests of command invocation: the pickers, the parameter prompt and what follows a run.

use seamwright_cmd::CommandId;
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::SchemaOwner;
use crate::fixtures::{DialogCall, Shell};

/// The label the prompt gives the parameter `param` of the command `command`.
fn param_text(shell: &Shell, command: &str, param: &str) -> String {
    let id = CommandId::parse(command).unwrap();
    let name = ParamName::new(param).unwrap();
    let registry = shell.app().session().registry();
    let def = registry.command(&id).unwrap().params.get(&name).unwrap();
    shell
        .app()
        .strings()
        .param_label(SchemaOwner::Command(&id), def)
}

#[test]
fn a_command_missing_only_a_file_path_opens_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.click("File");
    shell.click("Save As…");
    assert!(path.is_file());
    assert_eq!(
        dialogs.calls(),
        [DialogCall::Save {
            title: "Save As…".into(),
            extensions: vec!["seamwright".into()],
            suggested: "Untitled.seamwright".into()
        }]
    );
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.path(), Some(path.as_path()));
}

#[test]
fn cancelling_the_picker_runs_nothing() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Save As…");
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.path(), None);
    assert_eq!(shell.status(), "");
}

#[test]
fn save_without_a_path_continues_as_save_as() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Save { .. }]));
}

#[test]
fn a_save_path_without_an_extension_gets_the_first_one() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(Some(shell.root().join("front")));
    shell.press("Mod+Shift+S");
    assert!(shell.root().join("front.seamwright").is_file());
}

#[test]
fn without_a_picker_the_prompt_asks_for_the_path() {
    let mut shell = Shell::start();
    let path = shell.root().join("front.seamwright");
    let given = ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path.clone()))]);
    shell.run("seamwright.save_as", given);
    shell.click("File");
    shell.click("Open…");
    let label = param_text(&shell, "seamwright.open", "path");
    shell.type_into(&label, path.to_str().unwrap());
    shell.click("Run");
    assert_eq!(shell.app().session().documents().count(), 2);
    assert!(!shell.has("Run"));
}

#[test]
fn the_prompt_asks_for_missing_text_and_runs_on_enter() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Enter");
    assert!(shell.status().contains("Cutting"));
    assert!(!shell.has("Run"));
}

#[test]
fn run_with_a_required_value_missing_explains_inside_the_prompt() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.click("Run");
    assert!(shell.has("Name is required"));
    assert!(shell.has("Run"));
}

#[test]
fn escape_closes_the_prompt_without_running() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Escape");
    assert!(!shell.has("Run"));
    assert_eq!(shell.status(), "");
}

#[test]
fn a_click_outside_the_prompt_leaves_it_open_with_its_text() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    let outside = egui::pos2(2.0, 2.0);
    shell.send(egui::Event::PointerMoved(outside));
    for pressed in [true, false] {
        shell.send(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    assert!(shell.has("Run"));
    assert_eq!(shell.status(), "");
    shell.click("Run");
    assert!(shell.status().contains("Cutting"));
}

#[test]
fn cancel_closes_the_prompt_without_running() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.click("Cancel");
    assert!(!shell.has("Run"));
    assert_eq!(shell.status(), "");
}

#[test]
fn enter_on_the_browse_button_browses_and_does_not_run() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.focus("Browse…");
    shell.press("Enter");
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Open { .. }]));
    assert!(shell.has("Run"));
    let document = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document();
    assert_eq!(document.objects().count(), 0);
}

#[test]
fn enter_reaches_run_when_the_first_parameter_is_a_checkbox() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Style Note…");
    shell.press("Enter");
    assert!(shell.has("Style is required"));
}

#[test]
fn the_prompt_keeps_working_while_a_browse_picker_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    dialogs.hold();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    shell.click("Browse…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.click("Run");
    assert!(shell.has("Run"), "the path is still missing");
    dialogs.release();
    shell.step();
    shell.click("Run");
    assert!(!shell.has("Run"));
    assert_eq!(dialogs.calls().len(), 1);
}

#[test]
fn the_window_keeps_working_while_a_picker_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    dialogs.hold();
    shell.click("File");
    shell.click("Save As…");
    assert!(!path.exists());
    shell.click("File");
    assert!(shell.has("Quit"));
    dialogs.release();
    shell.step();
    assert!(path.is_file());
}

#[test]
fn a_second_picker_is_refused_while_one_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.hold();
    shell.click("File");
    shell.click("Save As…");
    shell.click("File");
    shell.click("Open…");
    assert_eq!(shell.status(), "A file picker is already open");
    assert_eq!(dialogs.calls().len(), 1);
}

#[test]
fn the_answer_reaches_the_document_the_picker_was_opened_for() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    dialogs.hold();
    let first = shell.app().session().active().unwrap();
    shell.click("File");
    shell.click("Save As…");
    shell.click("File");
    shell.click("New");
    let second = shell.app().session().active().unwrap();
    assert_ne!(first, second);
    dialogs.release();
    shell.step();
    let session = shell.app().session();
    assert_eq!(
        session.document(first).unwrap().path(),
        Some(path.as_path())
    );
    assert_eq!(session.document(second).unwrap().path(), None);
}

#[test]
fn browse_fills_a_path_row_from_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    shell.click("Browse…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.click("Run");
    let document = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document();
    let title = ParamName::new("title").unwrap();
    assert_eq!(
        document.objects().next().unwrap().value(&title),
        Some(&Value::Text("Hem".into()))
    );
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Open { .. }]));
}
