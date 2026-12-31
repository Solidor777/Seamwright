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

/// A tool whose command is refused is on again: an internal shape may not cross the outline.
#[test]
fn a_refused_command_leaves_the_tool_on() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(200.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let steps = undo_len(&shell);
    shell.click("Internal Rectangle");
    shell.canvas_click(dvec2(50.0, 50.0));
    shell.canvas_click(dvec2(250.0, 80.0));
    assert_eq!(undo_len(&shell), steps);
    assert!(!shell.status().is_empty());
    assert_eq!(
        running(&shell).as_deref(),
        Some("pattern.internal_rectangle")
    );
}

/// A paste hands the pointer back: the tool that was on before is on again with its options,
/// after the paste places its objects and after Escape drops it.
#[test]
fn a_paste_gives_back_the_tool_that_was_on() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(60.0)), ("height", Value::mm(40.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.press("Mod+C");
    let mut options = ParamValues::new();
    options.insert(ParamName::new("count").unwrap(), Value::Int(2));
    shell.control(ControlRequest::SetTool {
        tool: "pattern.rectangle".into(),
        on: true,
        options,
    });
    shell.canvas_hover(dvec2(150.0, 100.0));
    shell.press("Mod+V");
    assert_eq!(pattern_geometry(&shell).pieces().len(), 2);
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
    shell.canvas_drag(
        dvec2(-150.0, 0.0),
        dvec2(-130.0, 20.0),
        Modifiers::default(),
    );
    assert_eq!(pattern_geometry(&shell).pieces().len(), 4);

    // With the pointer over the tool grid the paste waits for a click.
    shell.click("Rectangle Piece");
    shell.press("Mod+V");
    assert_eq!(running(&shell).as_deref(), Some("pattern.paste_here"));
    shell.press("Escape");
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));

    shell.press("V");
    shell.hover_panel("shell.properties");
    shell.press("Mod+V");
    assert_eq!(running(&shell).as_deref(), Some("pattern.paste_here"));
    shell.press("Escape");
    assert_eq!(running(&shell), None);
}

/// With a tool on and nothing begun, a right-click picks what the menu acts on.
#[test]
fn a_right_click_with_a_fresh_tool_selects_what_it_is_on() {
    let mut shell = Shell::start();
    shell.click("Rectangle Piece");
    for x in [-150.0, 50.0] {
        shell.canvas_drag(dvec2(x, 0.0), dvec2(x + 40.0, 40.0), Modifiers::default());
    }
    shell.canvas_right_click(dvec2(-130.0, 20.0));
    shell.click("Delete");
    let geometry = pattern_geometry(&shell);
    assert_eq!(geometry.pieces().len(), 1);
    assert!(geometry.bounds().unwrap().min.x > 0.0);
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
}

/// A double-click on the point placed a while before ends the outline with one point there.
#[test]
fn a_double_click_on_the_last_point_adds_no_second_point() {
    let mut shell = Shell::start();
    shell.click("Polygon Piece");
    for point in [dvec2(20.0, 20.0), dvec2(120.0, 20.0), dvec2(120.0, 120.0)] {
        shell.canvas_click(point);
    }
    // Long enough that the next click starts a pair of its own.
    for x in [0.0, 10.0, 0.0] {
        shell.canvas_hover(dvec2(x, 150.0));
    }
    shell.canvas_double_click(dvec2(121.0, 121.0));
    assert_eq!(outlines(&shell, false), [3]);
}

/// The tool bar's Cancel button is there while an action is begun and drops it, as Escape does.
#[test]
fn the_cancel_button_drops_a_begun_action_and_keeps_the_tool() {
    let mut shell = Shell::start();
    shell.click("Rectangle Piece");
    assert!(!shell.has("Cancel"));
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.click("Cancel");
    assert!(!shell.has("Click the opposite corner."));
    assert!(!shell.has("Cancel"));
    assert_eq!(running(&shell).as_deref(), Some("pattern.rectangle"));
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
