// SPDX-License-Identifier: GPL-3.0-only
//! Tests of how a tool of a tool grid stays on: it starts again when it finishes, a double-click
//! ends an outline of any number of points, and Escape drops only what was begun.

use egui::Modifiers;
use glam::{DVec2, dvec2};
use seamwright_cmd::control::ControlRequest;
use seamwright_cmd::{PickKind, ToolId};
use seamwright_doc::sewing::SewingKinds;
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::fixtures::{Shell, pattern_geometry, undo_len};

/// The running tool's id.
fn running(shell: &Shell) -> Option<String> {
    shell.app().session().active_tool().map(ToolId::to_string)
}

/// Whether the running tool holds part of an action, which each tool tried here shows by
/// accepting a step back.
fn begun(shell: &Shell) -> bool {
    let prompt = shell.app().session().tool_prompt().unwrap();
    prompt.accepts.contains(&PickKind::Back)
}

/// A finished tool is on again with its options, undo leaves it on, and a mode command ends it.
#[test]
fn a_grid_tool_starts_again_with_its_options_until_another_tool_is_chosen() {
    let mut shell = Shell::start();
    let mut options = ParamValues::new();
    options.insert(ParamName::new("count").unwrap(), Value::Int(2));
    shell.control(ControlRequest::SetTool {
        tool: "pattern.rectangle".into(),
        on: true,
        options,
    });
    for x in [-150.0, 50.0] {
        shell.canvas_drag(dvec2(x, 0.0), dvec2(x + 20.0, 20.0), Modifiers::default());
    }
    assert_eq!(pattern_geometry(&shell).pieces().len(), 4);
    assert_eq!(undo_len(&shell), 2);
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
    assert!(shell.is_selected("Rectangle Piece"));
    shell.press("Mod+Z");
    assert_eq!(pattern_geometry(&shell).pieces().len(), 2);
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
    shell.press("V");
    assert_eq!(running(&shell), None);
}

/// One press of Sew sews two seams in a row.
#[test]
fn one_press_of_sew_sews_two_seams() {
    let mut shell = Shell::start();
    for x in [-150.0, 50.0] {
        let params = [
            ("corner", Value::Point(dvec2(x, 0.0))),
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
        ];
        shell.run_pattern("pattern.create_rectangle", &params);
    }
    shell.click("Sew");
    shell.canvas_click(dvec2(-50.0, 25.0));
    shell.canvas_click(dvec2(50.0, 25.0));
    shell.canvas_click(dvec2(-100.0, 50.0));
    shell.canvas_click(dvec2(100.0, 50.0));
    let open = shell.app().session().active_document().unwrap();
    let kind = SewingKinds::new().seam;
    let seams = open.editor().document().objects_of_kind(&kind);
    assert_eq!(seams.count(), 2);
    assert_eq!(running(&shell).as_deref(), Some("sewing.sew_tool"));
}

/// The number of vertices of each closed shape drawn by a polygon tool.
fn outlines(shell: &Shell, internal: bool) -> Vec<usize> {
    let geometry = pattern_geometry(shell);
    if internal {
        let internals = geometry.pieces()[0].internals.iter();
        internals.map(|contour| contour.vertices().len()).collect()
    } else {
        let pieces = geometry.pieces().iter();
        pieces.map(|piece| piece.outline.vertices().len()).collect()
    }
}

/// A double-click ends an outline: its two clicks add one point at most, on a new point and on the
/// first point alike.
#[test]
fn a_double_click_ends_an_outline_of_any_number_of_points() {
    let square: [DVec2; 4] = [
        dvec2(20.0, 20.0),
        dvec2(120.0, 20.0),
        dvec2(120.0, 120.0),
        dvec2(20.0, 120.0),
    ];
    for (label, tool, internal) in [
        ("Polygon Piece", "pattern.polygon", false),
        ("Internal Polygon", "pattern.internal_polygon", true),
    ] {
        let mut shell = Shell::start();
        if internal {
            let size = [("width", Value::mm(200.0)), ("height", Value::mm(200.0))];
            shell.run_pattern("pattern.create_rectangle", &size);
        }
        let steps = undo_len(&shell);
        shell.click(label);

        // Too few points to end: the pair adds one point and the outline stays open.
        shell.canvas_click(square[0]);
        shell.canvas_double_click(square[1]);
        assert_eq!(undo_len(&shell), steps, "{label}");
        shell.canvas_double_click(square[2]);
        assert_eq!(outlines(&shell, internal), [3], "{label}");
        assert_eq!(undo_len(&shell), steps + 1, "{label}");
        assert_eq!(running(&shell).as_deref(), Some(tool));
        assert!(!begun(&shell), "{label}");

        // On the first point the first click ends the outline and the second starts nothing.
        for point in &square[..3] {
            shell.canvas_click(*point + dvec2(0.0, 30.0));
        }
        shell.canvas_double_click(square[0] + dvec2(0.0, 30.0));
        assert_eq!(outlines(&shell, internal).last(), Some(&3), "{label}");
        assert_eq!(undo_len(&shell), steps + 2, "{label}");
        assert!(!begun(&shell), "{label}");
    }
}

/// Escape drops a begun action, one held by a drag too, and never ends the tool.
#[test]
fn escape_drops_a_begun_action_and_keeps_the_tool() {
    let mut shell = Shell::start();
    shell.click("Rectangle Piece");
    shell.canvas_click(dvec2(0.0, 0.0));
    assert!(shell.has("Click the opposite corner."));
    shell.press("Escape");
    assert!(!shell.has("Click the opposite corner."));
    shell.press("Escape");
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
    shell.canvas_drag_then(dvec2(0.0, 0.0), dvec2(80.0, 40.0), |shell| {
        shell.press("Escape");
    });
    assert_eq!(undo_len(&shell), 0);
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
}
