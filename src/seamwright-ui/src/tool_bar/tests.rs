// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the tool bar: the options and the prompt of the running tool.

use glam::{DVec2, dvec2};
use seamwright_cmd::{PointerInput, ToolInput};
use seamwright_doc::{ParamName, Value};

use crate::fixtures::{Shell, pad_trace_points};

/// A shell with the stamp tool running, started from the tools menu.
fn stamp_shell() -> Shell {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    shell
}

#[test]
fn an_active_tool_shows_its_prompt_options_and_buttons() {
    let shell = stamp_shell();
    for label in [
        "Pick a point or confirm",
        "Count",
        "Anchor X",
        "Anchor Y",
        "Apply",
        "Confirm",
        "Cancel Tool",
    ] {
        assert!(shell.has(label), "{label}");
    }
}

#[test]
fn confirm_finishes_the_tool_through_its_command() {
    let mut shell = stamp_shell();
    shell.click("Confirm");
    let session = shell.app().session();
    assert_eq!(session.active_tool(), None);
    let open = session.active_document().unwrap();
    assert_eq!(open.editor().document().len(), 1);
    assert_eq!(open.editor().history().undo_len(), 1);
}

#[test]
fn enter_confirms_and_escape_cancels() {
    let mut shell = stamp_shell();
    shell.press("Enter");
    let notes = |shell: &Shell| {
        let open = shell.app().session().active_document().unwrap();
        open.editor().document().len()
    };
    assert_eq!(notes(&shell), 1);
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    shell.press("Escape");
    assert_eq!(shell.app().session().active_tool(), None);
    assert_eq!(notes(&shell), 1);
}

#[test]
fn a_value_pick_is_typed_in_the_prompt() {
    let mut shell = stamp_shell();
    shell.type_into("Anchor X", "5");
    shell.type_into("Anchor Y", "7");
    shell.click("Apply");
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let anchor = ParamName::new("anchor").unwrap();
    assert_eq!(
        document.objects().next().unwrap().value(&anchor),
        Some(&Value::Point(DVec2::new(5.0, 7.0)))
    );
}

#[test]
fn changing_an_option_restarts_the_tool_and_is_remembered() {
    let mut shell = stamp_shell();
    shell.type_into("Count", "3");
    shell.click("Confirm");
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    shell.click("Confirm");
    let open = shell.app().session().active_document().unwrap();
    let count = ParamName::new("count").unwrap();
    let counts: Vec<_> = open
        .editor()
        .document()
        .objects()
        .map(|object| object.value(&count).cloned())
        .collect();
    assert_eq!(counts, [Some(Value::Int(3)), Some(Value::Int(3))]);
}

/// Backspace takes back the last point of a tool whose prompt accepts it, and the prompt shows a
/// button for it.
#[test]
fn backspace_sends_back_when_the_prompt_accepts_it() {
    let mut shell = Shell::start();
    shell.start_tool("pad.trace");
    shell.send_tool_input(ToolInput::Pointer(PointerInput::click(
        dvec2(1.0, 1.0),
        0.5,
    )));
    shell.send_tool_input(ToolInput::Pointer(PointerInput::click(
        dvec2(2.0, 2.0),
        0.5,
    )));
    assert!(shell.has("Undo last point"));
    shell.press("Backspace");
    assert_eq!(pad_trace_points(&shell), vec![dvec2(1.0, 1.0)]);
}

/// The back button sends the same input as Backspace.
#[test]
fn the_back_button_takes_back_the_last_point() {
    let mut shell = Shell::start();
    shell.start_tool("pad.trace");
    shell.send_tool_input(ToolInput::Pointer(PointerInput::click(
        dvec2(1.0, 1.0),
        0.5,
    )));
    shell.click("Undo last point");
    assert!(pad_trace_points(&shell).is_empty());
}

/// A tool whose prompt takes no back input shows no back button and ignores Backspace.
#[test]
fn a_prompt_without_back_shows_no_back_button() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    assert!(!shell.has("Undo last point"));
    shell.press("Backspace");
    assert!(shell.app().session().active_tool().is_some());
}

#[test]
fn the_tool_options_row_names_its_property() {
    let shell = stamp_shell();
    assert!(shell.has("Options"));
}
