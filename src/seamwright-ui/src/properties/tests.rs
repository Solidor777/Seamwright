// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the property panel, driven through the shell's accessibility tree.

use glam::DVec2;
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};

use crate::LengthUnit;
use crate::editors::{ParamEdit, set_param_args};
use crate::fixtures::{Shell, undo_len, value_of};

/// A shell with `n` notes whose anchors are `(10 * i, 100 + i)` millimetres, all selected.
/// Returns the shell and the notes' ids.
fn notes_shell(n: usize) -> (Shell, Vec<ObjectId>) {
    let mut shell = Shell::start();
    let name = |text: &str| ParamName::new(text).unwrap();
    for i in 0..n {
        let anchor = Value::Point(DVec2::new(10.0 * i as f64, 100.0 + i as f64));
        let args = ParamValues::from([(name("anchor"), anchor)]);
        shell.run("pad.add_note", args);
    }
    let ids = shell.select_all();
    (shell, ids)
}

#[test]
fn the_panel_lists_the_parameters_of_the_selection() {
    let (shell, _) = notes_shell(1);
    for label in [
        "Width", "Angle", "Title", "Pinned", "Style", "Anchor X", "Anchor Y", "Count",
    ] {
        assert!(shell.has(label), "{label}");
    }
}

#[test]
fn nothing_selected_says_so() {
    assert!(Shell::start().has("Nothing selected"));
}

#[test]
fn typing_a_number_sets_it_on_every_selected_object_as_one_step() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Width", "25");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(25.0));
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn display_units_convert_typed_values() {
    let (mut shell, ids) = notes_shell(1);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    shell.step();
    shell.enter_value("Width", "2.5");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(25.0));
}

#[test]
fn editing_x_of_differing_points_keeps_each_y() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Anchor X", "5");
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            value_of(&shell, *id, "anchor"),
            Value::Point(DVec2::new(5.0, 100.0 + i as f64))
        );
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn untouched_fields_record_no_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    let width = ParamName::new("width").unwrap();
    let args = set_param_args(&ids, &width, &ParamEdit::Set(Value::mm(10.123456)));
    shell.run("seamwright.set_param", args);
    let steps = undo_len(&shell);
    shell.blur_after_focus("Width");
    shell.drag_by("Width", 12.0, 12.0, 2);
    shell.blur_after_focus("Title");
    assert_eq!(undo_len(&shell), steps);
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(10.123456));
    }
}

#[test]
fn a_number_drag_is_one_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.drag("Width", 40.0, 4);
    assert_eq!(undo_len(&shell), steps + 1);
    assert_ne!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
    assert_eq!(
        value_of(&shell, ids[0], "width"),
        value_of(&shell, ids[1], "width")
    );
}

#[test]
fn checkbox_choice_and_text_fields_write_through_commands() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.click("Pinned");
    shell.choose("Style", "Bold");
    shell.enter_value("Title", "Hem");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "pinned"), Value::Bool(true));
        assert_eq!(value_of(&shell, *id, "style"), Value::Choice("bold".into()));
        assert_eq!(value_of(&shell, *id, "title"), Value::Text("Hem".into()));
    }
    assert_eq!(undo_len(&shell), steps + 3);
}

#[test]
fn a_mixed_checkbox_is_indeterminate_and_a_click_sets_true() {
    let (mut shell, ids) = notes_shell(2);
    let pinned = ParamName::new("pinned").unwrap();
    let args = set_param_args(&ids[..1], &pinned, &ParamEdit::Set(Value::Bool(true)));
    shell.run("seamwright.set_param", args);
    assert_eq!(shell.is_checked("Pinned"), None);
    shell.click("Pinned");
    assert_eq!(value_of(&shell, ids[1], "pinned"), Value::Bool(true));
}

#[test]
fn reset_to_default_from_the_row_menu() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Width", "30");
    shell.secondary_click("Width");
    shell.click("Reset to Default");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
}

#[test]
fn objects_of_different_kinds_show_only_shared_parameters() {
    let (mut shell, _) = notes_shell(1);
    shell.run("pad.add_pin", ParamValues::new());
    shell.select_all();
    assert!(shell.has("2 objects"));
    assert!(shell.has("Width"));
    assert!(!shell.has("Angle"));
}

#[test]
fn text_longer_than_the_limit_cannot_be_typed() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Title", &"a".repeat(40));
    assert_eq!(
        value_of(&shell, ids[0], "title"),
        Value::Text("a".repeat(32))
    );
}
