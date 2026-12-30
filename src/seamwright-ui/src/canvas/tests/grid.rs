// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the grid of tool buttons along the right edge of the pattern canvas.

use glam::dvec2;

use crate::fixtures::{Shell, pattern_geometry, shell_rect, undo_len};

/// The grid's buttons in the order they are registered.
const GRID_LABELS: [&str; 18] = [
    "Select Pieces",
    "Edit Points",
    "Polygon Piece",
    "Rectangle Piece",
    "Ellipse Piece",
    "Freehand Piece",
    "Internal Polygon",
    "Internal Rectangle",
    "Internal Ellipse",
    "Perpendicular Line",
    "Round Corner",
    "Sew",
    "New Circle Piece…",
    "New Spiral Piece…",
    "Add Point…",
    "Add Curve Point…",
    "Split Segment…",
    "Add Point at Intersection…",
];

/// The grid holds the two pick modes, the nine drafting tools, the sewing slot, the circle and
/// spiral pieces, then the four point commands, filled row by row in two columns.
#[test]
fn the_grid_holds_the_modes_tools_and_commands_in_order() {
    let shell = Shell::start();
    let rects: Vec<_> = GRID_LABELS
        .iter()
        .map(|label| shell.rect_of(label))
        .collect();
    for (index, rect) in rects.iter().enumerate() {
        let (row, column) = (index / 2, index % 2);
        let first = rects[row * 2];
        assert_eq!(rect.min.y, first.min.y, "{}", GRID_LABELS[index]);
        if column == 1 {
            assert!(rect.min.x > first.min.x, "{}", GRID_LABELS[index]);
        } else if row > 0 {
            assert!(
                rect.min.y > rects[index - 2].min.y,
                "{}",
                GRID_LABELS[index]
            );
            assert_eq!(rect.min.x, rects[0].min.x, "{}", GRID_LABELS[index]);
        }
    }
}

/// The grid lies along the right edge of the canvas pane, and the canvas keeps the rest of the
/// pane, so a click on the canvas still lands on the pattern point under it.
#[test]
fn the_grid_is_on_the_right_edge_and_the_canvas_keeps_the_rest() {
    let shell = Shell::start();
    let canvas_right = shell.right_edge_of("Pattern canvas");
    let button = shell.rect_of("Polygon Piece");
    assert!(button.min.x >= canvas_right, "{button:?} {canvas_right}");
    assert!(canvas_right > 400.0);
}

/// A click on a tool button starts the tool, and the button shows as pressed while it runs.
#[test]
fn a_tool_button_starts_its_tool_and_shows_pressed_while_it_runs() {
    let mut shell = Shell::start();
    assert_eq!(shell.is_checked("Freehand Piece"), Some(false));
    shell.click("Freehand Piece");
    assert_eq!(
        shell.app().session().active_tool().map(ToString::to_string),
        Some("pattern.freehand".into())
    );
    assert_eq!(shell.is_checked("Freehand Piece"), Some(true));
    assert_eq!(shell.is_checked("Polygon Piece"), Some(false));
    assert_eq!(undo_len(&shell), 0);
    shell.press("Escape");
    assert_eq!(shell.is_checked("Freehand Piece"), Some(true));
    shell.click("Polygon Piece");
    assert_eq!(shell.is_checked("Freehand Piece"), Some(false));
}

/// The pick-mode button of the canvas's mode shows as pressed while no tool runs, a click on the
/// other one switches the mode, and neither shows pressed while a tool runs.
#[test]
fn a_mode_button_shows_pressed_for_the_canvas_mode() {
    let mut shell = Shell::start();
    assert_eq!(shell.is_checked("Select Pieces"), Some(true));
    assert_eq!(shell.is_checked("Edit Points"), Some(false));
    shell.click("Edit Points");
    assert_eq!(shell.is_checked("Select Pieces"), Some(false));
    assert_eq!(shell.is_checked("Edit Points"), Some(true));
    shell.click("Polygon Piece");
    assert_eq!(shell.is_checked("Edit Points"), Some(false));
    assert_eq!(undo_len(&shell), 0);
}

/// A click on the circle button asks for the circle's parameters through its prompt.
#[test]
fn the_circle_button_asks_for_its_parameters() {
    let mut shell = Shell::start();
    shell.click("New Circle Piece…");
    assert!(shell.prompt_open());
    assert_eq!(undo_len(&shell), 0);
}

/// A click on a command button runs the command through the one invocation path: Split Segment
/// on a selected segment adds a vertex in one undo step.
#[test]
fn a_command_button_runs_its_command() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let bottom = pattern_geometry(&shell).pieces()[0].outline.edges[0].segment;
    shell.select(&[bottom]);
    let before = undo_len(&shell);
    shell.click("Split Segment…");
    assert_eq!(pattern_geometry(&shell).pieces()[0].outline.edges.len(), 5);
    assert_eq!(undo_len(&shell), before + 1);
}

/// In an 800 by 600 window every button of the grid is reachable and has a name.
#[test]
fn every_grid_button_is_reachable_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(800.0, 600.0);
    assert!(
        shell.controls_out_of_reach().is_empty(),
        "{:?}",
        shell.controls_out_of_reach()
    );
    for label in GRID_LABELS {
        let rect = shell.rect_of(label);
        assert!(
            rect.max.y <= 600.0 && rect.max.x <= 800.0,
            "{label} {rect:?}"
        );
    }
}
