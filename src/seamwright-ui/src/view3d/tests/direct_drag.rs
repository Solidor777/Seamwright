// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the direct drag in the 3D view: a press on a selected object that no handle covers
//! moves the selection parallel to the screen with Move or Transform, and with any other tool it
//! starts a box.

use egui::Pos2;
use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};
use seamwright_render::view3d::{Camera, Gizmo, GizmoMode, GizmoSnap};

use super::cloth::{centre_of, drawn_cloths, the_piece};
use super::picking::{add, lock, selected, shell_with_view};
use crate::fixtures::{Shell, triple, undo_len};
use crate::view3d::{
    CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM, CMD_PROJECTION_ORTHOGRAPHIC,
    CMD_SELECT_TOOL,
};

/// A point on the front face of the cube of `big_cube`, in millimetres, away from its handles.
pub(super) const PRESS: DVec3 = DVec3::new(-350.0, 50.0, 400.0);

/// The gizmo centre of the cube of `big_cube` in millimetres.
const CUBE_CENTRE: DVec3 = DVec3::new(0.0, 400.0, 0.0);

/// Adds a cube at the origin, sizes it 800 mm each way (set-up) and returns its id. The cube is
/// selected and its centre is (0, 400, 0) mm.
pub(super) fn big_cube(shell: &mut Shell) -> ObjectId {
    let cube = add(shell, "cube", DVec3::ZERO, None);
    let sizes = [("width", 800.0), ("height", 800.0), ("depth", 800.0)];
    let mut params = ParamValues::new();
    params.insert(
        ParamName::new("objects").unwrap(),
        Value::RefList(vec![cube]),
    );
    for (name, size) in sizes {
        params.insert(
            ParamName::new(name).unwrap(),
            Value::List(vec![Value::mm(size)]),
        );
    }
    shell.run("scene.transform", params);
    cube
}

/// The screen point of the world point `world` in millimetres, after checking that no handle of
/// a gizmo of any of the four modes at `centre` (world axes) is hit there, so a test of the
/// direct drag is not a test of a handle.
pub(super) fn off_handles(shell: &Shell, centre: DVec3, world: DVec3) -> Pos2 {
    let open = shell.app().session().active_document().unwrap();
    let camera = Camera::from_pose(open.view_state().active_pose());
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let local: DVec2 = camera.project(world, viewport).unwrap();
    for mode in [
        GizmoMode::Move,
        GizmoMode::Rotate,
        GizmoMode::Scale,
        GizmoMode::Transform,
    ] {
        let gizmo = Gizmo {
            mode,
            centre,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        assert_eq!(gizmo.hit(&camera, viewport, local), None, "{mode:?}");
    }
    rect.min + egui::vec2(local.x as f32, local.y as f32)
}

/// A shell with the 3D view in front and the cube of `big_cube`.
fn cube_shell() -> (Shell, ObjectId) {
    let mut shell = shell_with_view();
    let cube = big_cube(&mut shell);
    (shell, cube)
}

/// Adds a sphere at (900, 150, 0) mm with its default radius.
fn sphere_beside(shell: &mut Shell) -> ObjectId {
    add(shell, "sphere", dvec3(900.0, 150.0, 0.0), None)
}

/// Drags from `PRESS` to 100 mm right of it, as seen from the camera, in 5 steps.
fn drag_right(shell: &mut Shell, centre: DVec3) {
    let from = off_handles(shell, centre, PRESS);
    let to = shell.view3d_point(PRESS + DVec3::X * 100.0);
    shell.drag_view3d(from, to, false, 5);
}

/// Creates a 1000 mm by 800 mm piece (set-up), selects it and returns it with a point of its
/// drawn cloth, in millimetres, four fifths of the way from the middle of the cloth to its
/// farthest vertex.
fn piece_and_press(shell: &mut Shell) -> (ObjectId, DVec3) {
    let size = [("width", Value::mm(1000.0)), ("height", Value::mm(800.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let piece = the_piece(shell);
    shell.select(&[piece]);
    let cloth = drawn_cloths(shell).remove(0);
    let centre = centre_of(&cloth);
    let corner = cloth
        .positions()
        .iter()
        .copied()
        .max_by(|a, b| (*a - centre).length().total_cmp(&(*b - centre).length()))
        .unwrap();
    (piece, centre + (corner - centre) * 0.8)
}

/// With Move a drag on the selected cube moves it by the pointer travel, as one undo step.
#[test]
fn with_move_a_drag_on_a_selected_cube_moves_it_by_the_pointer_travel_in_one_undo_step() {
    let (mut shell, cube) = cube_shell();
    let before = undo_len(&shell);
    drag_right(&mut shell, CUBE_CENTRE);
    let moved = triple(&shell, cube, "position");
    assert!((moved - dvec3(100.0, 0.0, 0.0)).length() < 0.5, "{moved}");
    assert_eq!(undo_len(&shell), before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
}

/// Escape during a direct drag restores the cube and leaves no undo step.
#[test]
fn escape_during_a_direct_drag_restores_the_cube() {
    let (mut shell, cube) = cube_shell();
    let before = undo_len(&shell);
    let from = off_handles(&shell, CUBE_CENTRE, PRESS);
    let to = shell.view3d_point(PRESS + DVec3::X * 100.0);
    shell.press_view3d(from, false);
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
    assert!(triple(&shell, cube, "position").x > 50.0);
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), before);
}

/// With Ctrl held each screen part of the move is rounded to the move step.
#[test]
fn a_ctrl_direct_drag_snaps_each_screen_part_to_the_move_step() {
    let (mut shell, cube) = cube_shell();
    let from = off_handles(&shell, CUBE_CENTRE, PRESS);
    let to = shell.view3d_point(PRESS + DVec3::X * 47.0);
    shell.drag_view3d(from, to, true, 5);
    let moved = triple(&shell, cube, "position");
    assert!(
        (moved.x - 50.0).abs() < 1e-9 && moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9,
        "{moved}"
    );
}

/// With Select, Rotate or Scale the same drag moves nothing.
#[test]
fn with_select_rotate_or_scale_a_drag_on_a_selected_cube_moves_nothing() {
    for tool in [CMD_SELECT_TOOL, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE] {
        let (mut shell, cube) = cube_shell();
        shell.run_command(tool);
        shell.select(&[cube]);
        let before = undo_len(&shell);
        drag_right(&mut shell, CUBE_CENTRE);
        assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO, "{tool}");
        assert_eq!(undo_len(&shell), before, "{tool}");
    }
}

/// A drag on a selected piece moves it by the pointer travel.
#[test]
fn a_direct_drag_moves_a_selected_piece() {
    let mut shell = shell_with_view();
    let (piece, press) = piece_and_press(&mut shell);
    let start = triple(&shell, piece, "position");
    let centre = centre_of(&drawn_cloths(&shell)[0]);
    let from = off_handles(&shell, centre, press);
    let to = shell.view3d_point(press + DVec3::X * 100.0);
    shell.drag_view3d(from, to, false, 5);
    let moved = triple(&shell, piece, "position");
    assert!(
        (moved - (start + dvec3(100.0, 0.0, 0.0))).length() < 0.5,
        "{moved}"
    );
}

/// Every selected object follows the pointer.
#[test]
fn a_direct_drag_moves_every_selected_object() {
    let (mut shell, cube) = cube_shell();
    let sphere = sphere_beside(&mut shell);
    shell.select(&[cube, sphere]);
    drag_right(&mut shell, dvec3(325.0, 400.0, 0.0));
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
    assert!((triple(&shell, sphere, "position") - dvec3(1000.0, 150.0, 0.0)).length() < 0.5);
}

/// A selected locked object stays where it is while the rest of the selection moves.
#[test]
fn a_direct_drag_leaves_a_selected_locked_object() {
    let (mut shell, cube) = cube_shell();
    let sphere = sphere_beside(&mut shell);
    lock(&mut shell, sphere);
    shell.select(&[cube, sphere]);
    drag_right(&mut shell, CUBE_CENTRE);
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
    assert_eq!(triple(&shell, sphere, "position"), dvec3(900.0, 150.0, 0.0));
}

/// A press that travels 3 points is a click: nothing moves and the cube stays selected. The
/// frames are short so the press is not held long enough to be a long press.
#[test]
fn a_three_point_drag_on_a_selected_cube_is_a_click_and_moves_nothing() {
    let mut shell = Shell::start_with_frames_of(0.01);
    shell.show_panel("view3d.main");
    let cube = big_cube(&mut shell);
    let before = undo_len(&shell);
    let from = off_handles(&shell, CUBE_CENTRE, PRESS);
    shell.drag_view3d(from, from + egui::vec2(3.0, 0.0), false, 3);
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), before);
    assert_eq!(selected(&shell), vec![cube]);
}

/// A press on an object that is not selected starts a box and moves nothing.
#[test]
fn a_press_on_an_unselected_object_starts_a_box_and_moves_nothing() {
    let (mut shell, cube) = cube_shell();
    let sphere = sphere_beside(&mut shell);
    shell.select(&[cube]);
    let from = shell.view3d_point(dvec3(900.0, 150.0, 0.0));
    shell.drag_view3d(from, from + egui::vec2(60.0, 0.0), false, 5);
    assert_eq!(triple(&shell, sphere, "position"), dvec3(900.0, 150.0, 0.0));
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
}

/// With Transform the drag moves the cube as with Move.
#[test]
fn with_transform_a_direct_drag_moves_the_cube() {
    let (mut shell, cube) = cube_shell();
    shell.run_command(CMD_GIZMO_TRANSFORM);
    shell.select(&[cube]);
    drag_right(&mut shell, CUBE_CENTRE);
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
}

/// Under an orthographic camera the cube moves by the pointer travel too.
#[test]
fn under_an_orthographic_camera_a_direct_drag_moves_by_the_pointer_travel() {
    let (mut shell, cube) = cube_shell();
    shell.run_command(CMD_PROJECTION_ORTHOGRAPHIC);
    drag_right(&mut shell, CUBE_CENTRE);
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
}

/// A direct drag that becomes real in the frame of its release moves both selected objects, so
/// the release is not also a click that selects only the cube under the pointer. The travel is
/// inside the distance egui counts as a click.
#[test]
fn a_direct_drag_made_and_released_in_one_frame_is_not_also_a_click() {
    let (mut shell, cube) = cube_shell();
    let sphere = sphere_beside(&mut shell);
    shell.select(&[cube, sphere]);
    let from = off_handles(&shell, CUBE_CENTRE, PRESS);
    shell.press_view3d(from, true);
    shell.move_and_release_view3d(from + egui::vec2(5.0, 0.0));
    assert_ne!(triple(&shell, cube, "position"), DVec3::ZERO);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}
