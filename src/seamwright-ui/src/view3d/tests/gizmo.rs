// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the transform gizmo in the 3D view: the mode commands and what a drag on each
//! handle does to a primitive.

use glam::{DVec2, DVec3, dvec3};
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::scene::solid_of;
use seamwright_doc::{ObjectId, Value};
use seamwright_render::view3d::{Camera, selection_centre};

use super::picking::{add, selected, shell_with_view};
use crate::fixtures::{Shell, shell_rect, undo_len, value_of};
use crate::view3d::{CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_TRANSFORM_TOOL};

/// The ids of the mode commands the session marks, in menu order.
fn marked(shell: &Shell) -> Vec<&'static str> {
    [CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE]
        .into_iter()
        .filter(|id| {
            let command = CommandId::parse(id).unwrap();
            shell.app().session().check_state(&command) == Some((CheckKind::Choice, true))
        })
        .collect()
}

/// Whether the session marks the Transform tool as on.
fn tool_is_on(shell: &Shell) -> bool {
    let command = CommandId::parse(CMD_TRANSFORM_TOOL).unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
}

/// A shell with the 3D view in front, the Transform tool on and a cone standing at the origin,
/// selected.
fn cone_shell() -> (Shell, ObjectId) {
    let mut shell = shell_with_view();
    let cone = add(&mut shell, "cone", DVec3::ZERO, None);
    shell.run_command(CMD_TRANSFORM_TOOL);
    (shell, cone)
}

/// The position of the primitive `id`, in millimetres.
fn position(shell: &Shell, id: ObjectId) -> DVec3 {
    match value_of(shell, id, "position") {
        Value::Point3(position) => position,
        other => panic!("the position is {other:?}"),
    }
}

/// The rotation of the primitive `id`, in radians.
fn rotation(shell: &Shell, id: ObjectId) -> DVec3 {
    match value_of(shell, id, "rotation") {
        Value::Rotation(angles) => angles,
        other => panic!("the rotation is {other:?}"),
    }
}

/// The size parameter `name` of the primitive `id`, in millimetres.
fn size(shell: &Shell, id: ObjectId, name: &str) -> f64 {
    match value_of(shell, id, name) {
        Value::Number { value, .. } => value,
        other => panic!("{name} is {other:?}"),
    }
}

/// The gizmo centre of the primitive `id` in millimetres and the millimetres one point of the
/// view stands for at that centre.
fn centre_and_unit(shell: &Shell, id: ObjectId) -> (DVec3, f64) {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(id).unwrap();
    let centre = selection_centre(&[solid_of(object).unwrap()]).unwrap();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = DVec2::new(f64::from(rect.width()), f64::from(rect.height()));
    (centre, Camera::fixed().pixel_size_at(centre, viewport))
}

/// The screen position of the world point `world` in millimetres.
fn screen_at(shell: &Shell, world: DVec3) -> egui::Pos2 {
    shell.view3d_point(world)
}

/// Exactly one mode command is marked at a time; Move is marked at the start, a command moves
/// the mark, and the shortcut G brings it back to Move.
#[test]
fn the_mode_commands_carry_one_radio_mark() {
    let mut shell = shell_with_view();
    assert_eq!(marked(&shell), vec![CMD_GIZMO_MOVE]);
    shell.run_command(CMD_GIZMO_ROTATE);
    assert_eq!(marked(&shell), vec![CMD_GIZMO_ROTATE]);
    shell.press("G");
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
    let moved = position(&shell, cone);
    assert!((moved.x - 100.0).abs() < 0.5, "x is {}", moved.x);
    assert!(moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9);
    assert_eq!(undo_len(&shell), steps_before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(position(&shell, cone), DVec3::ZERO);
}

/// With Ctrl held the move snaps to steps of ten millimetres: 47 millimetres becomes 50.
#[test]
fn a_ctrl_drag_moves_in_ten_millimetre_steps() {
    let (mut shell, cone) = cone_shell();
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    let x = position(&shell, cone).x;
    assert!((x - 50.0).abs() < 1e-9, "x is {x}");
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
    assert!(position(&shell, cone).x > 50.0);
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(position(&shell, cone), DVec3::ZERO);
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
    assert!((size(&shell, cone, "height") - 600.0).abs() < 1.0);
    assert!((size(&shell, cone, "radius") - 150.0).abs() < 1e-9);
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
    let turned = rotation(&shell, cone);
    assert!(turned.y.abs() > 0.1, "y is {}", turned.y);
    assert!(turned.x.abs() < 1e-9 && turned.z.abs() < 1e-9);
}

/// With only a piece selected no gizmo shows: a press where the X arrow would be selects by
/// picking and runs no transform.
#[test]
fn with_only_pattern_objects_selected_no_gizmo_shows() {
    let (mut shell, cone) = cone_shell();
    let (centre, _) = centre_and_unit(&shell, cone);
    let piece = shell_rect(&mut shell, DVec2::ZERO, DVec2::new(100.0, 50.0));
    shell.select(&[piece]);
    shell.show_panel("view3d.main");
    let steps_before = undo_len(&shell);
    let at = screen_at(&shell, centre + dvec3(30.0, 0.0, 0.0));
    shell.click_view3d(at, false);
    assert_eq!(undo_len(&shell), steps_before);
    assert_eq!(position(&shell, cone), DVec3::ZERO);
    assert_eq!(selected(&shell), vec![cone]);
}

/// The tool is off at the start, the Transform Tool command turns it on and off, and the mode
/// commands and their shortcuts turn it on in their mode.
#[test]
fn the_tool_toggles_and_the_mode_commands_turn_it_on() {
    let mut shell = shell_with_view();
    assert!(!tool_is_on(&shell));
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(tool_is_on(&shell));
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(!tool_is_on(&shell));
    shell.press("T");
    assert!(tool_is_on(&shell));
    assert_eq!(marked(&shell), vec![CMD_GIZMO_ROTATE]);
    shell.run_command(CMD_TRANSFORM_TOOL);
    shell.run_command(CMD_GIZMO_SCALE);
    assert!(tool_is_on(&shell));
    assert_eq!(marked(&shell), vec![CMD_GIZMO_SCALE]);
}

/// While the tool is off the gizmo does not show: a press on the spot of the X arrow runs no
/// transform.
#[test]
fn with_the_tool_off_no_gizmo_shows() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_TRANSFORM_TOOL);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    assert_eq!(undo_len(&shell), steps_before);
    assert_eq!(position(&shell, cone), DVec3::ZERO);
}

/// Escape with no drag running turns the tool off.
#[test]
fn escape_without_a_drag_turns_the_tool_off() {
    let (mut shell, _) = cone_shell();
    assert!(tool_is_on(&shell));
    shell.press("Escape");
    assert!(!tool_is_on(&shell));
}

/// Escape during a drag cancels the drag and leaves the tool on.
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
    assert!(tool_is_on(&shell));
    assert_eq!(position(&shell, cone), DVec3::ZERO);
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
    assert!((position(&shell, cone).x - 10.0).abs() < 1e-9);
    shell.move_view3d(from);
    assert_eq!(position(&shell, cone), DVec3::ZERO);
    shell.release_view3d(from);
    assert_eq!(position(&shell, cone), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps_before + 1);
}

/// Escape while a number field has the keyboard focus leaves the Transform tool on.
#[test]
fn escape_in_a_text_field_leaves_the_tool_on() {
    let (mut shell, _) = cone_shell();
    shell.type_into("Radius", "12");
    shell.press("Escape");
    assert!(tool_is_on(&shell));
}

/// Escape that closes the command palette leaves the Transform tool on.
#[test]
fn escape_closing_the_palette_leaves_the_tool_on() {
    let (mut shell, _) = cone_shell();
    shell.press("Mod+Shift+P");
    shell.press("Escape");
    assert!(shell.app().palette_labels().is_none());
    assert!(tool_is_on(&shell));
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
    assert!((position(&shell, cone).x - 20.0).abs() < 1e-9);
    shell.move_and_release_view3d(end);
    assert!((position(&shell, cone).x - 50.0).abs() < 1e-9);
}
