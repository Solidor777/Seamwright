// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the transform gizmo on pieces in the 3D view: pieces move and turn with the
//! gizmo in one undo step, keep their drape and are left alone by scale.

use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{ClothKinds, ClothView};
use seamwright_doc::{ObjectId, ParamValues};
use seamwright_render::view3d::Camera;
use seamwright_sim::CMD_SIMULATE;

use super::cloth::{centre_of, drawn_cloths, lock_piece, shell_with_piece, the_piece};
use super::picking::add;
use crate::fixtures::{Shell, centre_and_unit, length, triple, undo_len};
use crate::view3d::{CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_TRANSFORM_TOOL};

/// The longest a test waits for the worker, in seconds.
const WAIT_BOUND_S: u64 = 10;

/// A shell with one piece at its default placement, selected, and the Transform tool on. Returns
/// the piece, the middle of its drawn cloth in millimetres and the millimetres one point of the
/// view stands for there.
fn piece_shell() -> (Shell, ObjectId, DVec3, f64) {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    shell.run_command(CMD_TRANSFORM_TOOL);
    let (centre, unit) = piece_centre_and_unit(&shell);
    (shell, piece, centre, unit)
}

/// The middle of the first drawn cloth and the millimetres one point of the view stands for
/// there, from the camera the view draws with.
fn piece_centre_and_unit(shell: &Shell) -> (DVec3, f64) {
    let centre = centre_of(&drawn_cloths(shell)[0]);
    let open = shell.app().session().active_document().unwrap();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = DVec2::new(f64::from(rect.width()), f64::from(rect.height()));
    let camera = Camera::from_pose(open.view_state().active_pose());
    (centre, camera.pixel_size_at(centre, viewport))
}

/// A drag on the X arrow moves a selected piece along X by the distance the pointer moved, in one
/// undo step that one undo takes back.
#[test]
fn dragging_the_x_arrow_moves_a_selected_piece() {
    let (mut shell, piece, centre, unit) = piece_shell();
    let steps_before = undo_len(&shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    let moved = triple(&shell, piece, "position");
    assert!((moved.x - 100.0).abs() < 0.5, "x is {}", moved.x);
    assert!(moved.y.abs() < 1e-9 && (moved.z - 300.0).abs() < 1e-9);
    assert_eq!(undo_len(&shell), steps_before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(
        triple(&shell, piece, "position"),
        DVec3::new(0.0, 0.0, 300.0)
    );
}

/// A drag on the ring that faces the camera turns a selected piece about the Z axis by the angle
/// the pointer swept.
#[test]
fn dragging_a_ring_turns_a_selected_piece() {
    let (mut shell, piece, centre, unit) = piece_shell();
    shell.run_command(CMD_GIZMO_ROTATE);
    let steps_before = undo_len(&shell);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::X * turn.cos() + DVec3::Y * turn.sin()) * 80.0 * unit
    };
    let from = shell.view3d_point(on_ring(45.0));
    let to = shell.view3d_point(on_ring(75.0));
    shell.drag_view3d(from, to, false, 5);
    let turned = triple(&shell, piece, "rotation");
    assert!(
        (turned.z.abs() - 30.0_f64.to_radians()).abs() < 0.02,
        "z is {}",
        turned.z
    );
    assert!(turned.x.abs() < 1e-9 && turned.y.abs() < 1e-9);
    assert_eq!(undo_len(&shell), steps_before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(triple(&shell, piece, "rotation"), DVec3::ZERO);
}

/// The stored cloth positions of the piece, in world millimetres.
fn stored_positions(shell: &Shell) -> Vec<DVec3> {
    let open = shell.app().session().active_document().unwrap();
    let kinds = ClothKinds::new();
    let object = open
        .editor()
        .document()
        .objects_of_kind(&kinds.cloth)
        .next()
        .expect("the document stores a drape");
    ClothView::read(object).unwrap().positions
}

/// A piece with a stored drape moves with the gizmo and its drape moves by the same offset.
#[test]
fn timed_a_draped_piece_keeps_its_drape_when_moved() {
    let (mut shell, piece, ..) = piece_shell();
    shell.run(CMD_SIMULATE, ParamValues::new());
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        let drawn = shell.app().view3d_drawn().unwrap();
        if drawn.1.is_some_and(|snapshot| snapshot.steps > 0) {
            break;
        }
        assert!(Instant::now() < bound, "no step was drawn within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.run(CMD_SIMULATE, ParamValues::new());
    shell.select(&[piece]);
    let before = stored_positions(&shell);
    let (centre, unit) = piece_centre_and_unit(&shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    let offset = triple(&shell, piece, "position") - DVec3::new(0.0, 0.0, 300.0);
    assert!((offset.x - 100.0).abs() < 0.5, "x is {}", offset.x);
    let after = stored_positions(&shell);
    assert_eq!(after.len(), before.len());
    for (was, now) in before.iter().zip(&after) {
        assert!(
            (*now - *was - offset).length() < 1e-6,
            "{was:?} became {now:?}"
        );
    }
}

/// The gizmo is drawn for a selected piece and disappears once the piece is locked.
#[test]
fn the_gizmo_skips_a_locked_piece() {
    let (mut shell, piece, ..) = piece_shell();
    assert!(!shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty());
    lock_piece(&mut shell, piece);
    shell.select(&[piece]);
    assert!(shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty());
}

/// With a piece and a cube selected, dragging the Y scale box doubles the cube's height and
/// leaves the piece's placement as it was.
#[test]
fn scale_handles_leave_a_piece_alone() {
    let (mut shell, piece, ..) = piece_shell();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[cube, piece]);
    shell.run_command(CMD_GIZMO_SCALE);
    let (centre, unit) = centre_and_unit(&shell, cube);
    let from = shell.view3d_point(centre + DVec3::Y * 90.0 * unit);
    let to = shell.view3d_point(centre + DVec3::Y * 180.0 * unit);
    shell.drag_view3d(from, to, false, 5);
    assert!((length(&shell, cube, "height") - 400.0).abs() < 1.0);
    assert_eq!(
        triple(&shell, piece, "position"),
        DVec3::new(0.0, 0.0, 300.0)
    );
    assert_eq!(triple(&shell, piece, "rotation"), DVec3::ZERO);
}
