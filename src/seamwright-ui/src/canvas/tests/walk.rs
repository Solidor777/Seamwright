// SPDX-License-Identifier: GPL-3.0-only
//! Tests of walk mode.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::Value;

use super::assert_close;
use super::assert_point_close;
use crate::canvas::snapping::TOLERANCE_POINTS;
use crate::fixtures::{Shell, undo_len};

/// Creates two 100 millimetre squares 200 millimetres apart, zooms to fit both and switches to
/// walk mode.
fn walking_two_squares() -> Shell {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let far = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(200.0, 0.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    shell.run_command("canvas.zoom_fit");
    shell.press("W");
    shell
}

/// After two clicks set up a walk, the walk keys advance it by the nudge step and leave the
/// document alone.
#[test]
fn walk_mode_steps_with_the_keyboard() {
    let mut shell = walking_two_squares();
    let undo = undo_len(&shell);
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(200.0, 0.0));
    let step = shell.app().canvas_settings().nudge_step;
    assert_close(step, 1.0, 1e-12);
    for _ in 0..3 {
        shell.press("Period");
    }
    let pose = shell.app().canvas_status().unwrap().walk.unwrap();
    assert_close(pose.fixed_point.distance(dvec2(0.0, 0.0)), 3.0, 1e-6);
    assert_eq!(undo_len(&shell), undo);
    shell.press("Comma");
    let pose = shell.app().canvas_status().unwrap().walk.unwrap();
    assert_close(pose.fixed_point.distance(dvec2(0.0, 0.0)), 2.0, 1e-6);
}

/// Sets the fixed start on the first square's corner (0, 0) and the moving start on the second
/// square's corner (200, 0), and returns the shell.
fn walk_set_up() -> Shell {
    let mut shell = walking_two_squares();
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(200.0, 0.0));
    shell
}

/// The walking point on the fixed square, in millimetres.
fn fixed_point(shell: &Shell) -> glam::DVec2 {
    shell
        .app()
        .canvas_status()
        .unwrap()
        .walk
        .unwrap()
        .fixed_point
}

/// A drag along the fixed outline sets the walked distance to the length along the outline from
/// the start to the pointer, in the direction of the path, past a corner and back to the start's
/// side: the squares run counter-clockwise from their corner, so the point (100, 40) is 140
/// millimetres along and the point (0, 40) is 360 millimetres along. A drag back to a point nearer
/// the start shortens the walk.
#[test]
fn a_drag_along_the_fixed_outline_walks_by_the_dragged_length() {
    let mut shell = walk_set_up();
    let undo = undo_len(&shell);
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(60.0, 0.0), Modifiers::default());
    assert_point_close(fixed_point(&shell), dvec2(60.0, 0.0), 1e-2);
    shell.canvas_drag(dvec2(60.0, 0.0), dvec2(100.0, 40.0), Modifiers::default());
    assert_point_close(fixed_point(&shell), dvec2(100.0, 40.0), 1e-2);
    let pose = shell.app().canvas_status().unwrap().walk.unwrap();
    assert_eq!(pose.fixed_marks.len(), 2);
    assert_close(pose.fixed_marks[1].1, 100.0, 1e-6);
    shell.canvas_drag(dvec2(100.0, 40.0), dvec2(0.0, 40.0), Modifiers::default());
    assert_point_close(fixed_point(&shell), dvec2(0.0, 40.0), 1e-2);
    let pose = shell.app().canvas_status().unwrap().walk.unwrap();
    assert_eq!(pose.fixed_marks.len(), 4);
    assert_close(pose.fixed_marks[3].1, 300.0, 1e-6);
    shell.canvas_drag(dvec2(0.0, 40.0), dvec2(30.0, 0.0), Modifiers::default());
    assert_point_close(fixed_point(&shell), dvec2(30.0, 0.0), 1e-2);
    assert_eq!(undo_len(&shell), undo);
}

/// A drag that ends within the snap tolerance of a vertex of the fixed outline lands exactly on
/// it, and one that ends beyond the tolerance does not.
#[test]
fn a_drag_ending_near_a_mark_lands_on_it() {
    let mut shell = walk_set_up();
    let zoom = shell.app().canvas_status().unwrap().view.zoom;
    let tolerance = TOLERANCE_POINTS / zoom;
    shell.canvas_drag(
        dvec2(0.0, 0.0),
        dvec2(100.0, tolerance / 2.0),
        Modifiers::default(),
    );
    assert_point_close(fixed_point(&shell), dvec2(100.0, 0.0), 1e-9);
    shell.canvas_drag(
        dvec2(0.0, 0.0),
        dvec2(100.0, tolerance * 3.0),
        Modifiers::default(),
    );
    assert_point_close(fixed_point(&shell), dvec2(100.0, tolerance * 3.0), 1e-2);
}

/// A second start click on the outline that holds the fixed start sets nothing: no walk exists
/// until a click lands on the other outline, and the fixed start stays where it was.
#[test]
fn a_second_start_click_on_the_fixed_outline_is_ignored() {
    let mut shell = walking_two_squares();
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(50.0, 0.0));
    assert!(shell.app().canvas_status().unwrap().walk.is_none());
    shell.canvas_click(dvec2(200.0, 0.0));
    assert_point_close(fixed_point(&shell), dvec2(0.0, 0.0), 1e-2);
}
