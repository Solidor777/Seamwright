// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the nudge commands and the transform panel.

use glam::{DVec2, dvec2};

use seamwright_cmd::PanelId;

use super::assert_point_close;
use crate::fixtures::{Shell, piece_bounds, shell_rect, undo_len};

/// The arrow keys move the selection by the small step and Shift+arrow by the large step, one
/// undo step per press.
#[test]
fn arrow_keys_nudge_by_the_configured_steps() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Right");
    shell.press("Shift+Up");
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(1.0, 10.0), 1e-9);
    assert_eq!(undo_len(&shell), 3);
}

/// Typed values in the transform panel move the selection to the anchor position and scale it
/// about the anchor.
#[test]
fn typed_values_in_the_transform_panel_move_and_scale() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.show_panel("canvas.transform");
    shell.choose("Anchor", "Bottom left");
    shell.enter_value("X", "20");
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(20.0, 0.0), 1e-9);
    shell.enter_value("W", "200");
    assert_point_close(piece_bounds(&shell, piece).max, dvec2(220.0, 100.0), 1e-9);
}

/// The unit chosen in the transform panel's heading is the unit its fields show and read.
#[test]
fn the_transform_panel_reads_its_own_unit_choice() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.show_panel("canvas.transform");
    assert_eq!(shell.field_number("X"), Some(50.0));
    shell.choose("Transform units", "in");
    shell.step();
    let shown = shell.field_number("X").unwrap();
    assert!((shown - 50.0 / 25.4).abs() < 1e-3, "{shown}");
    shell.enter_value("X", "1");
    let bounds = piece_bounds(&shell, piece);
    assert_point_close((bounds.min + bounds.max) / 2.0, dvec2(25.4, 25.0), 1e-9);
}

/// X shares a line with Y, and W with H; the two lines are one above the other, and at the default
/// window size sizes of four digits still fit in the panel.
#[test]
fn x_and_y_share_a_line_and_w_and_h_the_next() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(1500.0, 1200.0));
    shell.show_panel("canvas.transform");
    let panel = PanelId::parse("canvas.transform").unwrap();
    let area = shell.app().dock().panel_rect(&panel).unwrap();
    let [x, y, w, h] = ["X", "Y", "W", "H"].map(|label| shell.rect_of(label));
    assert!((x.center().y - y.center().y).abs() < 1.0, "{x:?} {y:?}");
    assert!((w.center().y - h.center().y).abs() < 1.0, "{w:?} {h:?}");
    assert!(x.max.x <= y.min.x && w.max.x <= h.min.x);
    assert!(w.min.y >= x.max.y);
    assert!(
        y.max.x <= area.max.x && h.max.x <= area.max.x,
        "{y:?} {h:?} {area:?}"
    );
}
