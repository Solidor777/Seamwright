// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the text beside the pointer during a drag in the 3D view.

use glam::{DVec3, dvec3};
use seamwright_doc::ObjectId;

use super::direct_drag::{PRESS, big_cube, off_handles};
use super::picking::{add, shell_with_view};
use crate::fixtures::{Shell, centre_and_unit};
use crate::view3d::{CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE};

/// Presses at `from` and moves to `to` in 5 steps, without letting go; `ctrl` holds Ctrl.
fn hold_drag(shell: &mut Shell, from: egui::Pos2, to: egui::Pos2, ctrl: bool) {
    shell.press_view3d(from, ctrl);
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
}

/// Adds a cone at the origin (selected) and returns it with its gizmo centre in millimetres and
/// the millimetres per point there.
fn cone(shell: &mut Shell) -> (ObjectId, DVec3, f64) {
    let cone = add(shell, "cone", DVec3::ZERO, None);
    let (centre, unit) = centre_and_unit(shell, cone);
    (cone, centre, unit)
}

/// A drag on the X arrow with Ctrl held shows the snapped distance until the release.
#[test]
fn a_ctrl_arrow_drag_shows_the_snapped_distance_until_release() {
    let mut shell = shell_with_view();
    let (_, centre, unit) = cone(&mut shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + 47.0));
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("50.00 mm"));
    shell.release_view3d(to);
    assert!(!shell.has("50.00 mm"));
}

/// A drag back along the X arrow shows a negative distance.
#[test]
fn an_arrow_drag_back_along_the_axis_shows_a_negative_distance() {
    let mut shell = shell_with_view();
    let (_, centre, unit) = cone(&mut shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit - 47.0));
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("-50.00 mm"));
}

/// A drag on the Y ring with Ctrl held shows the snapped angle.
#[test]
fn a_ctrl_ring_drag_shows_the_snapped_angle() {
    let mut shell = shell_with_view();
    let (_, centre, unit) = cone(&mut shell);
    shell.run_command(CMD_GIZMO_ROTATE);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let from = shell.view3d_point(on_ring(45.0));
    let to = shell.view3d_point(on_ring(75.0));
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("30.00 °"));
}

/// A drag on the Y scale box with Ctrl held shows the snapped factor.
#[test]
fn a_ctrl_scale_drag_shows_the_snapped_factor() {
    let mut shell = shell_with_view();
    let (_, centre, unit) = cone(&mut shell);
    shell.run_command(CMD_GIZMO_SCALE);
    let from = shell.view3d_point(centre + DVec3::Y * 90.0 * unit);
    let to = shell.view3d_point(centre + DVec3::Y * 90.0 * unit * 1.47);
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("× 1.500"));
}

/// A direct drag with Ctrl held shows the snapped distance.
#[test]
fn a_ctrl_direct_drag_shows_the_snapped_distance() {
    let mut shell = shell_with_view();
    big_cube(&mut shell);
    let from = off_handles(&shell, dvec3(0.0, 400.0, 0.0), PRESS);
    let to = shell.view3d_point(PRESS + DVec3::X * 47.0);
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("50.00 mm"));
}
