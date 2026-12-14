// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pointer navigation of the canvas.

use egui::MouseWheelUnit;
use glam::dvec2;

use super::{assert_close, assert_point_close};
use crate::canvas::wheel_factor;
use crate::fixtures::Shell;

/// The wheel zooms about the pointer, so the point under it stays under it.
#[test]
fn wheel_zoom_keeps_the_point_under_the_cursor() {
    let mut shell = Shell::start();
    let at = dvec2(30.0, -20.0);
    let screen = shell.app().canvas_status().unwrap().view.to_screen(at);
    shell.canvas_wheel(at, 200.0);
    let view = shell.app().canvas_status().unwrap().view;
    assert_close(view.zoom, wheel_factor(MouseWheelUnit::Point, 200.0), 1e-9);
    assert_point_close(view.to_world(screen), at, 1e-3);
}

/// A middle-button drag moves the content with the pointer.
#[test]
fn middle_drag_pans() {
    let mut shell = Shell::start();
    let centre = shell.app().canvas_status().unwrap().view.centre;
    shell.canvas_pan_drag(egui::vec2(50.0, 0.0));
    let view = shell.app().canvas_status().unwrap().view;
    assert_close(view.centre.x, centre.x - 50.0 / view.zoom, 1e-9);
}
