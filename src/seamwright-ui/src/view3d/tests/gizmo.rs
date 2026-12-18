// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the transform gizmo in the 3D view: the mode commands and what a drag on each
//! handle does to a primitive.

use std::f64::consts::FRAC_PI_4;

use glam::{DVec2, DVec3, dvec3};
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::view::Projection;
use seamwright_doc::{ObjectId, Value};

use super::picking::{add, selected, shell_with_view};
use crate::fixtures::{Shell, centre_and_unit, length, shell_rect, triple, undo_len};
use crate::view3d::commands::{CMD_SET_MOVE_STEP, CMD_SET_SCALE_STEP, CMD_SET_TURN_STEP};
use crate::view3d::{
    CMD_AXES_RELATIVE, CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM,
    CMD_PROJECTION_ORTHOGRAPHIC, CMD_SELECT_TOOL, CMD_TOGGLE_MOVE_SNAP, CMD_TOGGLE_SCALE_SNAP,
    CMD_TOGGLE_TURN_SNAP,
};

/// The ids of the choice tool commands the session marks, in menu order.
fn marked(shell: &Shell) -> Vec<&'static str> {
    [
        CMD_SELECT_TOOL,
        CMD_GIZMO_MOVE,
        CMD_GIZMO_ROTATE,
        CMD_GIZMO_SCALE,
        CMD_GIZMO_TRANSFORM,
    ]
    .into_iter()
    .filter(|id| {
        let command = CommandId::parse(id).unwrap();
        shell.app().session().check_state(&command) == Some((CheckKind::Choice, true))
    })
    .collect()
}

/// A shell with the 3D view in front, the Move tool active and a cone standing at the origin,
/// selected.
fn cone_shell() -> (Shell, ObjectId) {
    let mut shell = shell_with_view();
    let cone = add(&mut shell, "cone", DVec3::ZERO, None);
    (shell, cone)
}

/// The screen position of the world point `world` in millimetres.
fn screen_at(shell: &Shell, world: DVec3) -> egui::Pos2 {
    shell.view3d_point(world)
}

/// Exactly one tool command is marked at a time; Move is marked at the start, a command moves
/// the mark, and the shortcut W over the 3D view brings it back to Move.
#[test]
fn the_mode_commands_carry_one_radio_mark() {
    let mut shell = shell_with_view();
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
    shell.run_command(CMD_GIZMO_ROTATE);
    assert_eq!(marked(&shell), vec![CMD_GIZMO_ROTATE]);
    shell.press_over("view3d.main", "W");
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
}

/// A drag on the X arrow moves the cone along X by the distance the pointer moved, in one
/// undo step that one undo takes back.
#[test]
fn dragging_the_x_arrow_moves_the_cone_in_one_undo_step() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    let moved = triple(&shell, cone, "position");
    assert!((moved.x - 100.0).abs() < 0.5, "x is {}", moved.x);
    assert!(moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9);
    assert_eq!(undo_len(&shell), steps_before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
}

/// With Ctrl held the move snaps to steps of ten millimetres: 47 millimetres becomes 50.
#[test]
fn a_ctrl_drag_moves_in_ten_millimetre_steps() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    let x = triple(&shell, cone, "position").x;
    assert!((x - 50.0).abs() < 1e-9, "x is {x}");
}

/// A drag on the X arrow of a selected locked primitive moves nothing.
#[test]
fn the_gizmo_does_not_move_a_locked_primitive() {
    let (mut shell, cone) = cone_shell();
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![cone]))]);
    shell.select(&[cone]);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = from + egui::vec2(60.0, 0.0);
    shell.drag_view3d(from, to, false, 5);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps_before);
}

/// Escape before the release puts the cone back and leaves the undo list as it was before the
/// drag.
#[test]
fn escape_during_a_drag_restores_the_primitive() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 100.0));
    shell.press_view3d(from, false);
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
    assert!(triple(&shell, cone, "position").x > 50.0);
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps_before);
}

/// Dragging the Y box of the scale gizmo to twice its distance doubles the cone's height and
/// leaves its radius.
#[test]
fn the_scale_y_box_changes_the_cone_height() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_SCALE);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::Y * 90.0 * unit);
    let to = screen_at(&shell, centre + DVec3::Y * 180.0 * unit);
    shell.drag_view3d(from, to, false, 5);
    assert!((length(&shell, cone, "height") - 600.0).abs() < 1.0);
    assert!((length(&shell, cone, "radius") - 150.0).abs() < 1e-9);
}

/// A drag on the Y ring turns the cone about world Y only.
#[test]
fn the_rotate_mode_turns_about_world_y() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_ROTATE);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let from = screen_at(&shell, on_ring(45.0));
    let to = screen_at(&shell, on_ring(75.0));
    shell.drag_view3d(from, to, false, 5);
    let turned = triple(&shell, cone, "rotation");
    assert!(turned.y.abs() > 0.1, "y is {}", turned.y);
    assert!(turned.x.abs() < 1e-9 && turned.z.abs() < 1e-9);
}

/// A press 11 points from the Y ring starts a turn; a press 13 points away does nothing. At 22
/// degrees round the ring no other handle lies within 13 points of the press.
#[test]
fn a_press_eleven_points_from_a_ring_drags_and_thirteen_does_not() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_ROTATE);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let middle = screen_at(&shell, centre);
    let at = screen_at(&shell, on_ring(22.0));
    let tangent =
        (screen_at(&shell, on_ring(22.2)) - screen_at(&shell, on_ring(21.8))).normalized();
    let normal = egui::vec2(-tangent.y, tangent.x);
    let outward = if normal.dot(at - middle) < 0.0 {
        -normal
    } else {
        normal
    };
    for (offset, turns) in [(11.0, true), (13.0, false)] {
        let from = at + outward * offset;
        let to = from + tangent * 40.0;
        let (steps, before) = (undo_len(&shell), triple(&shell, cone, "rotation"));
        shell.drag_view3d(from, to, false, 5);
        assert_eq!(undo_len(&shell) == steps + 1, turns, "{offset}");
        assert_eq!(
            triple(&shell, cone, "rotation") != before,
            turns,
            "{offset}"
        );
    }
}

/// With only a locked piece selected no gizmo shows: a press where the X arrow would be selects
/// by picking and runs no transform.
#[test]
fn with_only_a_locked_piece_selected_no_gizmo_shows() {
    let (mut shell, cone) = cone_shell();
    let (centre, _) = centre_and_unit(&shell, cone);
    let piece = shell_rect(&mut shell, DVec2::ZERO, DVec2::new(100.0, 50.0));
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![piece]))]);
    shell.select(&[piece]);
    shell.show_panel("view3d.main");
    let steps_before = undo_len(&shell);
    let at = screen_at(&shell, centre + dvec3(30.0, 0.0, 0.0));
    shell.click_view3d(at, false);
    assert_eq!(undo_len(&shell), steps_before);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(selected(&shell), vec![cone]);
}

/// Q, W, E and R over the 3D view each leave exactly their tool marked.
#[test]
fn the_tool_keys_choose_one_tool() {
    let mut shell = shell_with_view();
    for (key, id) in [
        ("Q", CMD_SELECT_TOOL),
        ("W", CMD_GIZMO_MOVE),
        ("E", CMD_GIZMO_SCALE),
        ("R", CMD_GIZMO_ROTATE),
        ("T", CMD_GIZMO_TRANSFORM),
    ] {
        shell.press_over("view3d.main", key);
        assert_eq!(marked(&shell), vec![id], "{key}");
    }
}

/// With Transform active a Ctrl drag on the X arrow moves 47 mm as 50, and a drag on the Y ring turns the cone.
#[test]
fn with_transform_an_arrow_drag_moves_and_a_ring_drag_turns() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_TRANSFORM);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    assert!((triple(&shell, cone, "position").x - 50.0).abs() < 1e-9);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let on_ring = |degrees: f64| {
        let turn = degrees.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let turned_from = triple(&shell, cone, "rotation");
    shell.drag_view3d(
        screen_at(&shell, on_ring(45.0)),
        screen_at(&shell, on_ring(75.0)),
        false,
        5,
    );
    assert_ne!(triple(&shell, cone, "rotation"), turned_from);
}

/// A press 105 points out along X, on the arrowhead that only Transform's longer arrows reach, moves the cone.
#[test]
fn with_transform_a_press_on_an_arrowhead_moves() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_TRANSFORM);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 105.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (105.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    assert!((triple(&shell, cone, "position").x - 50.0).abs() < 1e-9);
}

/// While Select is active the gizmo does not show: a press on the spot of the X arrow runs no
/// transform.
#[test]
fn with_select_active_no_gizmo_shows() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_SELECT_TOOL);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    assert_eq!(undo_len(&shell), steps_before);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
}

/// Escape during a drag cancels the drag and leaves the tool active.
#[test]
fn escape_during_a_drag_keeps_the_tool_on() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 100.0));
    shell.press_view3d(from, false);
    shell.move_view3d(to);
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
}

/// Dragging out one ten-millimetre step and back to the start with Ctrl held leaves the cone where
/// it started, the document agrees with the gizmo at each frame, and the drag is one undo step.
#[test]
fn a_drag_back_to_the_start_returns_the_cone_to_the_start() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let out = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 10.0));
    shell.press_view3d(from, true);
    shell.move_view3d(out);
    assert!((triple(&shell, cone, "position").x - 10.0).abs() < 1e-9);
    shell.move_view3d(from);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    shell.release_view3d(from);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps_before + 1);
}

/// Escape while a number field has the keyboard focus leaves the Move tool active.
#[test]
fn escape_in_a_text_field_leaves_the_tool_on() {
    let (mut shell, _) = cone_shell();
    shell.type_into("Radius", "12");
    shell.press("Escape");
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
}

/// Escape that closes the command palette leaves the Move tool active.
#[test]
fn escape_closing_the_palette_leaves_the_tool_on() {
    let (mut shell, _) = cone_shell();
    shell.press("Mod+Shift+P");
    shell.press("Escape");
    assert!(shell.app().palette_labels().is_none());
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
}

/// A pointer move that arrives in the frame of the release is applied: the cone ends where the
/// pointer was released.
#[test]
fn a_move_in_the_frame_of_the_release_is_applied() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let halfway = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 20.0));
    let end = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 50.0));
    shell.press_view3d(from, true);
    shell.move_view3d(halfway);
    assert!((triple(&shell, cone, "position").x - 20.0).abs() < 1e-9);
    shell.move_and_release_view3d(end);
    assert!((triple(&shell, cone, "position").x - 50.0).abs() < 1e-9);
}

/// Under an orthographic camera, a drag of 100 points on the X arrow moves the cone by 100 times
/// the view height over the height of the view in points, in millimetres.
#[test]
fn dragging_the_x_arrow_under_an_orthographic_camera_moves_by_the_pointer_travel() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_PROJECTION_ORTHOGRAPHIC);
    let height = match shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active_pose()
        .projection
    {
        Projection::Orthographic { height } => height,
        other => panic!("the projection is {other:?}"),
    };
    let rect = shell.app().view3d_rect().unwrap();
    let from = screen_at(&shell, dvec3(0.0, 150.0, 0.0)) + egui::vec2(60.0, 0.0);
    let to = from + egui::vec2(100.0, 0.0);
    shell.drag_view3d(from, to, false, 5);
    let travel = f64::from((to.x - rect.min.x) - (from.x - rect.min.x));
    let expected = travel * height / f64::from(rect.height());
    let moved = triple(&shell, cone, "position");
    assert!(
        (moved.x - expected).abs() < 1e-6,
        "x is {} not {expected}",
        moved.x
    );
    assert!(moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9);
}

/// With Relative Axes and a cube turned a quarter pi about Y, the X arrow drags along the cube's
/// own X axis.
#[test]
fn relative_axes_drag_along_the_last_selected_primitives_x_axis() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.run_pattern(
        "scene.transform",
        &[
            ("objects", Value::RefList(vec![cube])),
            (
                "rotation",
                Value::List(vec![Value::Rotation(dvec3(0.0, FRAC_PI_4, 0.0))]),
            ),
        ],
    );
    shell.run_command(CMD_AXES_RELATIVE);
    let (centre, unit) = centre_and_unit(&shell, cube);
    let along = dvec3(FRAC_PI_4.cos(), 0.0, -FRAC_PI_4.sin());
    let from = screen_at(&shell, centre + along * 60.0 * unit);
    let to = screen_at(&shell, centre + along * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    let moved = triple(&shell, cube, "position");
    assert!((moved - along * 100.0).length() < 0.5, "moved by {moved}");
}

/// With the move snap toggle on and a step of 30 millimetres, a drag of 47 millimetres lands on
/// 60 without Ctrl; the default step of 10 millimetres would give 50.
#[test]
fn the_move_snap_toggle_snaps_a_drag_to_the_move_step() {
    let (mut shell, cone) = cone_shell();
    shell.run_pattern(CMD_SET_MOVE_STEP, &[("step", Value::mm(30.0))]);
    shell.run_command(CMD_TOGGLE_MOVE_SNAP);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, false, 5);
    let x = triple(&shell, cone, "position").x;
    assert!((x - 60.0).abs() < 1e-9, "x is {x}");
}

/// With the toggle off, Ctrl snaps a 47 millimetre drag to 60, the multiple of the stored 30
/// millimetre step; the default step of 10 millimetres would give 50.
#[test]
fn ctrl_snaps_a_drag_with_the_toggle_off() {
    let (mut shell, cone) = cone_shell();
    shell.run_pattern(CMD_SET_MOVE_STEP, &[("step", Value::mm(30.0))]);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    let x = triple(&shell, cone, "position").x;
    assert!((x - 60.0).abs() < 1e-9, "x is {x}");
}

/// With the turn snap toggle on and a step of 40 degrees, a 30 degree drag on the Y ring turns the
/// cone by 40 degrees; the default step of 15 degrees would give 30.
#[test]
fn the_turn_snap_toggle_snaps_a_drag_to_the_turn_step() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_ROTATE);
    shell.run_pattern(
        CMD_SET_TURN_STEP,
        &[("step", Value::rad(40.0_f64.to_radians()))],
    );
    shell.run_command(CMD_TOGGLE_TURN_SNAP);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let from = screen_at(&shell, on_ring(45.0));
    let to = screen_at(&shell, on_ring(75.0));
    shell.drag_view3d(from, to, false, 5);
    let turned = triple(&shell, cone, "rotation");
    assert!(
        (turned.y.abs() - 40.0_f64.to_radians()).abs() < 1e-6,
        "y is {}",
        turned.y
    );
}

/// With the scale snap toggle on and a step of 25 percent, dragging the Y box to 1.3 times its
/// distance sets the cone's height to 1.25 times 300 millimetres; the default step of 10 percent
/// would give 1.3 times.
#[test]
fn the_scale_snap_toggle_snaps_a_drag_to_the_scale_step() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_SCALE);
    shell.run_pattern(CMD_SET_SCALE_STEP, &[("step", Value::number(25.0))]);
    shell.run_command(CMD_TOGGLE_SCALE_SNAP);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::Y * 90.0 * unit);
    let to = screen_at(&shell, centre + DVec3::Y * 117.0 * unit);
    shell.drag_view3d(from, to, false, 5);
    let height = length(&shell, cone, "height");
    assert!((height - 375.0).abs() < 1.0, "height is {height}");
}
