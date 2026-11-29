// SPDX-License-Identifier: GPL-3.0-only
//! Tests of curvature editing on the canvas: bending a segment by dragging it.

use egui::Modifiers;
use glam::{DVec2, dvec2};

use crate::fixtures::{Shell, pattern_geometry, shell_rect, undo_len};

/// A drag on the middle of a rectangle's bottom edge in curvature mode bends the edge through the
/// release point, and the whole drag is one undo step.
#[test]
fn a_curvature_drag_bends_a_line_in_one_step() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("C");
    let undo = undo_len(&shell);
    let release = dvec2(50.0, -10.0);
    shell.canvas_drag(dvec2(50.0, 0.0), release, Modifiers::default());
    assert_eq!(undo_len(&shell), undo + 1);
    let geometry = pattern_geometry(&shell);
    let outline = &geometry.piece(piece).unwrap().outline;
    assert!(outline.path.closest(release).distance < 1e-3);
}
