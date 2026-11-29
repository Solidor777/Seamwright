// SPDX-License-Identifier: GPL-3.0-only
//! Tests of point editing on the canvas: dragging handles, adding points by double-click and
//! Alt-click, and the original outline drawn during a drag.

use egui::Modifiers;
use glam::{DVec2, dvec2};

use super::assert_point_close;
use crate::fixtures::{
    Shell, canvas_overlay_lines, handle_world, piece_exists, shell_bezier_triangle, shell_rect,
    undo_len, vertex_count,
};

/// A drag of a handle is one undo step and leaves the handle where the pointer ended.
#[test]
fn dragging_a_handle_is_one_undo_step() {
    let mut shell = Shell::start();
    let (piece, seg) = shell_bezier_triangle(&mut shell);
    shell.press("D");
    shell.select(&[seg]);
    let h = handle_world(&shell, seg);
    let undo = undo_len(&shell);
    shell.canvas_drag(h, h + dvec2(10.0, 0.0), Modifiers::default());
    assert_eq!(undo_len(&shell), undo + 1);
    assert_point_close(handle_world(&shell, seg), h + dvec2(10.0, 0.0), 1e-3);
    assert!(piece_exists(&shell, piece));
}

/// A double-click on a segment adds a point there.
#[test]
fn double_click_on_a_segment_adds_a_point() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("D");
    shell.canvas_double_click(dvec2(40.0, 0.0));
    assert_eq!(vertex_count(&shell, piece), 5);
}

/// An Alt-click on a line makes it a spline through a new curve point at the click.
#[test]
fn alt_click_on_a_line_adds_a_curve_point() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("D");
    let undo = undo_len(&shell);
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    shell.canvas_click_with(dvec2(40.0, 0.0), alt);
    assert_eq!(undo_len(&shell), undo + 1);
    assert_eq!(vertex_count(&shell, piece), 4);
    assert!(
        crate::fixtures::pattern_geometry(&shell)
            .piece(piece)
            .unwrap()
            .outline
            .edges
            .iter()
            .any(|edge| edge.via.len() == 1)
    );
}

/// While a vertex is dragged the overlay also holds the outline the piece had when the drag
/// started, unless the setting is off.
#[test]
fn the_original_outline_shows_during_a_point_drag() {
    let drawn = |toggle: bool| {
        let mut shell = Shell::start();
        let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
        shell.press("D");
        if toggle {
            shell.run_command("canvas.toggle_reference_outline");
        }
        let lines = shell.canvas_drag_inspect(dvec2(100.0, 50.0), dvec2(120.0, 60.0), |sh| {
            canvas_overlay_lines(sh)
        });
        assert!(piece_exists(&shell, piece));
        lines
    };
    let with = drawn(false);
    let without = drawn(true);
    assert!(with >= 4);
    assert_eq!(with, without + 4);
}
