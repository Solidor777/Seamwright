// SPDX-License-Identifier: GPL-3.0-only
//! Tests of dragging objects and the transform frame on the canvas.

use egui::Modifiers;
use glam::{DVec2, dvec2};

use super::{assert_close, assert_point_close};
use crate::fixtures::{
    Shell, active_document, piece_bounds, piece_rotation, redo_len, shell_rect, undo_len,
};

/// A shell with a selected 100 by 50 mm rectangle piece at the origin and the id of the piece.
/// Its frame has the pivot at (50, 25) and the corner handles at the corners of the piece.
fn framed_piece() -> (Shell, seamwright_doc::ObjectId) {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    (shell, piece)
}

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

/// A corner handle scales both axes about the centre, as one undo step.
#[test]
fn a_corner_handle_scales_both_axes_about_the_centre() {
    let (mut shell, piece) = framed_piece();
    let undo = undo_len(&shell);
    shell.canvas_drag(
        dvec2(100.0, 50.0),
        dvec2(150.0, 100.0),
        Modifiers::default(),
    );
    let bounds = piece_bounds(&shell, piece);
    assert_point_close(bounds.min, dvec2(-50.0, -50.0), 1e-6);
    assert_point_close(bounds.max, dvec2(150.0, 100.0), 1e-6);
    assert_eq!(undo_len(&shell), undo + 1);
}

/// An edge handle scales its own axis only.
#[test]
fn an_edge_handle_scales_one_axis() {
    let (mut shell, piece) = framed_piece();
    shell.canvas_drag(dvec2(100.0, 25.0), dvec2(150.0, 40.0), Modifiers::default());
    let bounds = piece_bounds(&shell, piece);
    assert_point_close(bounds.min, dvec2(-50.0, 0.0), 1e-6);
    assert_point_close(bounds.max, dvec2(150.0, 50.0), 1e-6);
}

/// With Shift held, a corner handle gives both axes the factor of the axis that moved more.
#[test]
fn shift_on_a_corner_handle_keeps_the_factors_equal() {
    let (mut shell, piece) = framed_piece();
    shell.canvas_drag_path_keys(
        &[dvec2(100.0, 50.0), dvec2(150.0, 60.0)],
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    let bounds = piece_bounds(&shell, piece);
    assert_point_close(bounds.min, dvec2(-50.0, -25.0), 1e-6);
    assert_point_close(bounds.max, dvec2(150.0, 75.0), 1e-6);
}

/// A pointer that crosses the pivot does not flip or collapse the piece, and the piece follows
/// it again once it is back on the side of the press.
#[test]
fn a_pointer_that_crosses_the_pivot_waits_on_the_far_side() {
    let (mut shell, piece) = framed_piece();
    shell.canvas_drag_path(
        &[dvec2(100.0, 50.0), dvec2(20.0, 50.0), dvec2(80.0, 50.0)],
        Modifiers::default(),
    );
    let bounds = piece_bounds(&shell, piece);
    assert_point_close(bounds.min, dvec2(20.0, 0.0), 1e-6);
    assert_point_close(bounds.max, dvec2(80.0, 50.0), 1e-6);
}

/// Dragging the pivot changes no piece and records no undo step, and the next scale uses the new
/// pivot.
#[test]
fn dragging_the_pivot_moves_no_piece_and_sets_the_scale_origin() {
    let (mut shell, piece) = framed_piece();
    let before = active_document(&shell);
    let undo = undo_len(&shell);
    let zoom = shell.app().canvas_status().unwrap().view.zoom;
    shell.canvas_drag(
        dvec2(50.0 + 4.0 / zoom, 25.0),
        dvec2(20.0, 10.0),
        Modifiers::default(),
    );
    assert_eq!(active_document(&shell).content(), before.content());
    assert_eq!(undo_len(&shell), undo);
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(150.0, 50.0), Modifiers::default());
    let bounds = piece_bounds(&shell, piece);
    assert_point_close(bounds.min, dvec2(-12.5, 0.0), 1e-6);
    assert_point_close(bounds.max, dvec2(150.0, 50.0), 1e-6);
}
