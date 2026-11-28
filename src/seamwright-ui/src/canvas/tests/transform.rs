// SPDX-License-Identifier: GPL-3.0-only
//! Tests of dragging objects and the transform frame on the canvas.

use egui::Modifiers;
use glam::{DVec2, dvec2};

use super::{assert_close, assert_point_close};
use crate::fixtures::{
    Shell, active_document, piece_bounds, piece_rotation, redo_len, shell_rect, undo_len,
};

/// A drag of 400 moves is one undo step and moves the piece by the whole drag.
#[test]
fn a_long_drag_is_one_undo_step() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    let undo = undo_len(&shell);
    shell.canvas_drag_steps(dvec2(50.0, 25.0), dvec2(250.0, 125.0), 400);
    assert_eq!(undo_len(&shell), undo + 1);
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(200.0, 100.0), 1e-6);
}

/// Escape during a drag puts the piece back, leaves no undo or redo step, and the drag does not
/// resume when the pointer moves on.
#[test]
fn escape_during_a_drag_restores_the_piece() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    let before = active_document(&shell);
    let undo = undo_len(&shell);
    shell.canvas_drag_then(dvec2(50.0, 25.0), dvec2(150.0, 75.0), |sh| {
        sh.press("Escape")
    });
    assert_eq!(active_document(&shell).content(), before.content());
    assert_eq!(undo_len(&shell), undo);
    assert_eq!(redo_len(&shell), 0);
    assert_point_close(piece_bounds(&shell, piece).min, DVec2::ZERO, 0.0);
}

/// With Shift held, the rotate handle turns the piece in steps of 15 degrees.
#[test]
fn the_rotate_handle_snaps_to_fifteen_degrees_with_shift() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.canvas_drag_rotate_handle(
        0.30,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_close(piece_rotation(&shell, piece), 15f64.to_radians(), 1e-9);
}
