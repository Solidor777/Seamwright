// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the grab tool of the 3D view: the geometry of a grab and the Move tool pulling
//! running cloth.

use std::time::{Duration, Instant};

use glam::{DVec2, DVec3, dvec3};
use seamwright_doc::{ObjectId, ParamValues, Value};
use seamwright_geom::Ray3;
use seamwright_render::view3d::ClothHit;
use seamwright_sim::{CMD_SIMULATE, Snapshot};

use super::cloth::{in_front_of, shell_with_piece, the_piece};
use super::navigation::orbit_with_left_button;
use super::picking::{add, selected};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::CMD_SELECT_TOOL;
use crate::view3d::grab::GrabDrag;

/// The longest a test waits for the worker, in seconds.
const WAIT_BOUND_S: u64 = 10;

/// A cloth hit on `piece` at `point` millimetres.
fn hit_at(piece: ObjectId, point: DVec3) -> ClothHit {
    ClothHit {
        piece,
        triangle: 0,
        point,
        distance: 1.0,
    }
}

/// A grab starts on the vertex of the hit triangle that lies nearest the hit point, and its drag
/// plane passes through that vertex.
#[test]
fn grab_start_takes_the_nearest_vertex_of_the_hit_triangle() {
    let piece = ObjectId::from_raw(1).unwrap();
    let positions = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(100.0, 0.0, 0.0),
        dvec3(0.0, 100.0, 0.0),
        dvec3(5.0, 5.0, 0.0),
    ];
    let hit = hit_at(piece, dvec3(80.0, 10.0, 0.0));
    let grab = GrabDrag::start(&hit, [0, 1, 2], &positions, DVec3::NEG_Z);
    assert_eq!(grab.piece, piece);
    assert_eq!(grab.vertex, 1);
    assert_eq!(grab.plane_point, positions[1]);
    assert_eq!(grab.plane_normal, DVec3::NEG_Z);
}

/// The target is where the ray meets the plane through the held vertex that faces the camera, and
/// a ray parallel to the plane or meeting it behind its origin has none.
#[test]
fn the_grab_target_lies_in_the_plane_facing_the_camera() {
    let piece = ObjectId::from_raw(1).unwrap();
    let positions = [dvec3(0.0, 0.0, 50.0), DVec3::X, DVec3::Y];
    let hit = hit_at(piece, dvec3(0.0, 0.0, 50.0));
    let grab = GrabDrag::start(&hit, [0, 1, 2], &positions, DVec3::NEG_Z);
    let ray = Ray3::new(dvec3(10.0, 20.0, 500.0), dvec3(0.0, 0.0, -1.0)).unwrap();
    assert_eq!(grab.target(&ray), Some(dvec3(10.0, 20.0, 50.0)));
    let slanted = Ray3::new(dvec3(0.0, 0.0, 500.0), dvec3(1.0, 0.0, -1.0)).unwrap();
    let at = grab.target(&slanted).unwrap();
    assert!((at.z - 50.0).abs() < 1e-9 && (at.x - 450.0).abs() < 1e-9);
    let parallel = Ray3::new(dvec3(0.0, 0.0, 500.0), DVec3::X).unwrap();
    assert_eq!(grab.target(&parallel), None);
    let behind = Ray3::new(dvec3(0.0, 0.0, 100.0), dvec3(0.0, 0.0, 1.0)).unwrap();
    assert!(grab.target(&behind).is_none());
}

/// The point of the hanging cloth that the grab tests press on, in millimetres.
const GRAB_TARGET: DVec3 = dvec3(300.0, 300.0, 300.0);

/// A shell with the Move tool active and a 600 mm square piece pinned at its two top corners,
/// running: the cloth hangs.
fn hanging_shell() -> Shell {
    hanging_shell_with(false)
}

/// The hanging shell, with a sphere of radius 50 mm between the camera and `GRAB_TARGET` when
/// `blocker` is set.
fn hanging_shell_with(blocker: bool) -> Shell {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    if blocker {
        let at = in_front_of(&shell, GRAB_TARGET, 200.0);
        add(&mut shell, "sphere", at, Some(50.0));
    }
    for (anchor, at) in [
        (DVec2::new(0.0, 600.0), dvec3(0.0, 600.0, 300.0)),
        (DVec2::new(600.0, 600.0), dvec3(600.0, 600.0, 300.0)),
    ] {
        let params = [
            ("piece", Value::Ref(Some(piece))),
            ("anchor", Value::Point(anchor)),
            ("at", Value::Point3(at)),
        ];
        shell.run_pattern("sim.add_pin", &params);
    }
    shell.select(&[piece]);
    shell.run(CMD_SIMULATE, ParamValues::new());
    shell
}

/// The latest snapshot the view read, once it holds a step; waits at most the bound.
pub(super) fn snapshot_with_steps(shell: &mut Shell) -> std::sync::Arc<Snapshot> {
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        if let Some(snapshot) = shell.app().view3d_drawn().unwrap().1
            && snapshot.steps > 0
        {
            return snapshot;
        }
        assert!(Instant::now() < bound, "no step was drawn within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Pressing on a vertex of the hanging cloth and moving the pointer 80 points to the right pulls
/// that vertex toward the pointer: within the bound its x grows by at least 20 millimetres.
#[test]
fn timed_dragging_cloth_pulls_the_grabbed_vertex_toward_the_pointer() {
    let mut shell = hanging_shell();
    let before = snapshot_with_steps(&mut shell);
    let vertex = before.pieces[0]
        .1
        .iter()
        .enumerate()
        .min_by(|a, b| {
            let target = dvec3(300.0, 200.0, 300.0);
            a.1.distance(target).total_cmp(&b.1.distance(target))
        })
        .map(|(index, _)| index)
        .unwrap();
    let start = before.pieces[0].1[vertex];
    let from = shell.view3d_point(start);
    shell.press_view3d(from, false);
    let to = from + egui::vec2(80.0, 0.0);
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.move_view3d(to);
        let snapshot = shell.app().view3d_drawn().unwrap().1.unwrap();
        let grown = snapshot.pieces[0].1[vertex].x - start.x;
        if grown >= 20.0 {
            break;
        }
        assert!(
            Instant::now() < bound,
            "the vertex moved {grown} mm within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.release_view3d(to);
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// A press and a drag on cloth begin a grab, and its release lets go; none of it adds an undo
/// step.
#[test]
fn timed_a_grab_records_no_undo_step_and_the_release_lets_go() {
    let mut shell = hanging_shell();
    snapshot_with_steps(&mut shell);
    let steps_before = undo_len(&shell);
    let from = shell.view3d_point(GRAB_TARGET);
    shell.press_view3d(from, false);
    assert!(shell.app().view3d_grab_held(), "the press began no grab");
    shell.move_view3d(from + egui::vec2(60.0, 0.0));
    assert!(shell.app().view3d_grab_held());
    shell.release_view3d(from + egui::vec2(60.0, 0.0));
    assert!(!shell.app().view3d_grab_held(), "the release kept the grab");
    assert_eq!(undo_len(&shell), steps_before);
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// Escape during a grab lets the cloth go while the button is still down.
#[test]
fn timed_escape_lets_go_of_a_grab() {
    let mut shell = hanging_shell();
    snapshot_with_steps(&mut shell);
    let from = shell.view3d_point(GRAB_TARGET);
    shell.press_view3d(from, false);
    assert!(shell.app().view3d_grab_held(), "the press began no grab");
    shell.press("Escape");
    assert!(!shell.app().view3d_grab_held(), "Escape kept the grab");
    shell.release_view3d(from);
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// A sphere between the camera and the cloth blocks a grab at the pixel it covers; the same press
/// without the sphere grabs.
#[test]
fn timed_a_primitive_in_front_of_the_cloth_blocks_the_grab() {
    for blocker in [false, true] {
        let mut shell = hanging_shell_with(blocker);
        snapshot_with_steps(&mut shell);
        let from = shell.view3d_point(GRAB_TARGET);
        shell.press_view3d(from, false);
        assert_eq!(shell.app().view3d_grab_held(), !blocker);
        shell.release_view3d(from);
        shell.run(CMD_SIMULATE, ParamValues::new());
    }
}

/// With orbit on the left button, a press on running cloth and a drag orbit the camera and grab
/// nothing.
#[test]
fn timed_a_left_orbit_that_starts_on_running_cloth_grabs_nothing() {
    let mut shell = hanging_shell();
    orbit_with_left_button(&mut shell);
    snapshot_with_steps(&mut shell);
    let pose_of = |shell: &Shell| {
        *shell
            .app()
            .session()
            .active_document()
            .unwrap()
            .view_state()
            .active_pose()
    };
    let before = pose_of(&shell);
    let from = shell.view3d_point(GRAB_TARGET);
    shell.press_view3d(from, false);
    assert!(!shell.app().view3d_grab_held(), "the press began a grab");
    shell.move_view3d(from + egui::vec2(60.0, 0.0));
    assert!(!shell.app().view3d_grab_held(), "the drag began a grab");
    shell.release_view3d(from + egui::vec2(60.0, 0.0));
    assert_ne!(pose_of(&shell), before);
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// With the Move tool active and a piece selected the gizmo is drawn; while Simulate runs it is
/// not, and it returns when the run ends.
#[test]
fn timed_the_gizmo_is_hidden_while_simulating() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    assert!(!shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty());
    shell.run(CMD_SIMULATE, ParamValues::new());
    snapshot_with_steps(&mut shell);
    assert!(shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty());
    shell.run(CMD_SIMULATE, ParamValues::new());
    assert!(!shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty());
}

/// With Select active, a press on running cloth grabs nothing and a click selects the piece.
#[test]
fn timed_with_select_active_a_press_on_running_cloth_selects_and_grabs_nothing() {
    let mut shell = hanging_shell();
    shell.run_command(CMD_SELECT_TOOL);
    snapshot_with_steps(&mut shell);
    shell.select(&[]);
    let at = shell.view3d_point(GRAB_TARGET);
    shell.press_view3d(at, false);
    assert!(!shell.app().view3d_grab_held());
    shell.release_view3d(at);
    assert!(!shell.app().view3d_grab_held());
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![the_piece(&shell)]);
}
