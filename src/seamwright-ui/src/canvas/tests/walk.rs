// SPDX-License-Identifier: GPL-3.0-only
//! Tests of walk mode.

use glam::dvec2;
use seamwright_doc::Value;

use super::assert_close;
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
