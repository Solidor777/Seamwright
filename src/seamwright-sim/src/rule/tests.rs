// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the rule that keeps stored cloth and pins in step with edits.

use glam::{DMat2, DVec2, DVec3};
use seamwright_doc::pattern::{PatternGeometry, PieceView, Placement};
use seamwright_doc::{Document, ObjectId, Value};

use crate::fixtures::{
    add_pin_to, add_rectangle, cloth_view, document, document_session, drape, draped_piece,
    move_points, pin_view, run, seam_view, select, sew, snapshot, store_seam_run, undo, undo_len,
    vertex_at,
};
use crate::{FlatMeshes, piece_cloths};

const TOLERANCE_MM: f64 = 1e-6;

/// The world positions of the sampled boundary of the piece, millimetres, as the piece's cloth
/// reads now.
fn boundary_world(document: &Document, piece: ObjectId) -> Vec<DVec3> {
    let geometry = PatternGeometry::build(document);
    let cloth = piece_cloths(document, &geometry, &mut FlatMeshes::new())
        .into_iter()
        .find(|cloth| cloth.piece == piece)
        .unwrap();
    cloth.positions[..cloth.mesh.boundary].to_vec()
}

fn placement_position(session: &seamwright_cmd::Session, piece: ObjectId) -> DVec3 {
    PieceView::read(document(session).object(piece).unwrap())
        .unwrap()
        .placement
        .position
}

fn assert_all_close(actual: &[DVec3], expected: &[DVec3]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        assert!(a.distance(*e) <= TOLERANCE_MM, "{a} differs from {e}");
    }
}

#[test]
fn moving_a_piece_in_2d_keeps_it_still_in_3d() {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    select(&mut session, &[piece]);
    let before = snapshot(&session);
    let world = boundary_world(document(&session), piece);
    let steps = undo_len(&session);
    run(
        &mut session,
        "pattern.move",
        &[("delta", Value::Point(DVec2::new(40.0, -15.0)))],
    );
    assert_eq!(undo_len(&session), steps + 1);
    assert_all_close(&boundary_world(document(&session), piece), &world);
    assert_ne!(
        placement_position(&session, piece),
        PieceView::read(before.object(piece).unwrap())
            .unwrap()
            .placement
            .position
    );
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn a_2d_move_leaves_the_start_where_it_is_in_the_world() {
    let (mut session, _piece, cloth, _pin) = draped_piece();
    let start = Placement::new(DVec3::new(50.0, 900.0, -20.0), DVec3::new(0.4, 0.2, 0.7));
    for (name, value) in [
        ("start_position", Value::Point3(start.position)),
        ("start_rotation", Value::Rotation(start.rotation)),
    ] {
        run(
            &mut session,
            "seamwright.set_param",
            &[
                ("objects", Value::RefList(vec![cloth])),
                ("param", Value::Text(name.to_owned())),
                ("value", Value::List(vec![value])),
            ],
        );
    }
    let (angle, pivot) = (30.0_f64.to_radians(), DVec2::new(10.0, 20.0));
    run(
        &mut session,
        "pattern.rotate",
        &[
            ("angle", Value::rad(angle)),
            ("pivot_mode", Value::Choice("point".into())),
            ("pivot", Value::Point(pivot)),
        ],
    );
    let moved = cloth_view(&session, cloth).start.unwrap();
    assert_ne!(moved, start);
    for point in [DVec2::ZERO, DVec2::new(100.0, 60.0)] {
        let turned = pivot + DMat2::from_angle(angle) * (point - pivot);
        assert!(moved.to_world(turned).distance(start.to_world(point)) <= TOLERANCE_MM);
    }
}

#[test]
fn rotating_a_piece_in_2d_keeps_its_drape_and_pins() {
    let (mut session, piece, cloth, pin) = draped_piece();
    let (old_cloth, old_pin) = (cloth_view(&session, cloth), pin_view(&session, pin));
    let (angle, pivot) = (30.0_f64.to_radians(), DVec2::new(10.0, 20.0));
    run(
        &mut session,
        "pattern.rotate",
        &[
            ("angle", Value::rad(angle)),
            ("pivot_mode", Value::Choice("point".into())),
            ("pivot", Value::Point(pivot)),
        ],
    );
    let turn = |p: DVec2| pivot + DMat2::from_angle(angle) * (p - pivot);
    let (cloth, pin) = (cloth_view(&session, cloth), pin_view(&session, pin));
    assert_all_close(&cloth.positions, &old_cloth.positions);
    assert!(pin.at.distance(old_pin.at) <= TOLERANCE_MM);
    assert_eq!(cloth.vertices.len(), old_cloth.vertices.len());
    for (new, old) in cloth.vertices.iter().zip(&old_cloth.vertices) {
        assert!(new.distance(turn(*old)) <= TOLERANCE_MM);
    }
    assert!(pin.anchor.distance(turn(old_pin.anchor)) <= TOLERANCE_MM);
    assert!(document(&session).object(piece).is_some());
}

#[test]
fn flipping_a_piece_makes_it_flat() {
    // Pass: the cloth is gone, the pin stays, and the sewn seam is not sewn and holds no pulls.
    let (mut session, piece, cloth, pin) = draped_piece();
    let other = add_rectangle(&mut session, 100.0, 60.0);
    drape(&mut session, other);
    let seam = sew(&mut session, piece, 100.0, other, 100.0);
    store_seam_run(&mut session, seam, &[1.0, 2.0]);
    select(&mut session, &[piece]);
    run(
        &mut session,
        "pattern.flip",
        &[("axis", Value::Choice("horizontal".into()))],
    );
    assert!(document(&session).object(cloth).is_none());
    assert!(document(&session).object(pin).is_some());
    let now = seam_view(&session, seam);
    assert!(!now.sewn);
    assert!(now.pulls_n.is_empty());
}

#[test]
fn a_pin_keeps_its_spot_when_its_piece_changes_shape() {
    // Pass: with the side at x = 100 mm moved 20 mm out, the anchor at (30, 20) is at (36, 20) and
    // the pin's target and pull are untouched.
    let (mut session, piece, _cloth, pin) = draped_piece();
    let old = pin_view(&session, pin);
    let corners = [0.0, 60.0].map(|y| vertex_at(&session, piece, DVec2::new(100.0, y)));
    move_points(&mut session, &corners, DVec2::new(20.0, 0.0));
    let new = pin_view(&session, pin);
    assert!(
        new.anchor.distance(DVec2::new(36.0, 20.0)) <= TOLERANCE_MM,
        "{}",
        new.anchor
    );
    assert_eq!(new.at, old.at);
    assert_eq!(new.pull_n, old.pull_n);
}

#[test]
fn typing_a_new_placement_carries_the_drape_and_leaves_the_pins() {
    let (mut session, piece, cloth, pin) = draped_piece();
    let (old_cloth, old_pin) = (cloth_view(&session, cloth), pin_view(&session, pin));
    let old = placement_position(&session, piece);
    let target = DVec3::new(120.0, -30.0, 80.0);
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![piece])),
            ("param", Value::Text("position".into())),
            ("value", Value::Point3(target)),
        ],
    );
    let offset = target - old;
    let (cloth, pin) = (cloth_view(&session, cloth), pin_view(&session, pin));
    let expected: Vec<DVec3> = old_cloth.positions.iter().map(|p| *p + offset).collect();
    assert_all_close(&cloth.positions, &expected);
    assert_eq!(pin.at, old_pin.at);
    assert_eq!(cloth.vertices, old_cloth.vertices);
    assert_eq!(pin.anchor, old_pin.anchor);
}

/// Two pieces and a pin held on the first, pinned to the second at (30, 20) with z 5. Returns the
/// session, both pieces and the pin.
fn pin_between_pieces() -> (seamwright_cmd::Session, ObjectId, ObjectId, ObjectId) {
    let mut session = document_session();
    let held = add_rectangle(&mut session, 100.0, 60.0);
    let target = add_rectangle(&mut session, 80.0, 80.0);
    let pin = add_pin_to(
        &mut session,
        held,
        DVec2::new(10.0, 10.0),
        Some(target),
        DVec3::new(30.0, 20.0, 5.0),
    );
    (session, held, target, pin)
}

/// A sphere added to the session's document, returned by id.
fn add_sphere(session: &mut seamwright_cmd::Session) -> ObjectId {
    run(session, "scene.add_sphere", &[]);
    document(session)
        .objects()
        .find(|object| object.kind().to_string() == "scene.sphere")
        .unwrap()
        .id()
}

#[test]
fn rotating_a_piece_in_2d_moves_the_target_points_of_pins_pinned_to_it() {
    let (mut session, _held, target, pin) = pin_between_pieces();
    let old = pin_view(&session, pin);
    select(&mut session, &[target]);
    let (angle, pivot) = (30.0_f64.to_radians(), DVec2::new(10.0, 20.0));
    run(
        &mut session,
        "pattern.rotate",
        &[
            ("angle", Value::rad(angle)),
            ("pivot_mode", Value::Choice("point".into())),
            ("pivot", Value::Point(pivot)),
        ],
    );
    let turned = pivot + DMat2::from_angle(angle) * (old.at.truncate() - pivot);
    let now = pin_view(&session, pin);
    assert!(now.at.truncate().distance(turned) <= TOLERANCE_MM);
    assert_eq!(now.at.z, old.at.z);
    assert_eq!(now.anchor, old.anchor);
}

#[test]
fn deleting_a_primitive_removes_the_pins_pinned_to_it_and_undo_restores_them() {
    let (mut session, piece, _cloth, _pin) = draped_piece();
    let sphere = add_sphere(&mut session);
    let pinned = add_pin_to(
        &mut session,
        piece,
        DVec2::new(5.0, 5.0),
        Some(sphere),
        DVec3::new(1.0, 2.0, 3.0),
    );
    let before = snapshot(&session);
    let steps = undo_len(&session);
    run(
        &mut session,
        "seamwright.delete",
        &[("objects", Value::RefList(vec![sphere]))],
    );
    assert_eq!(undo_len(&session), steps + 1);
    assert!(document(&session).object(sphere).is_none());
    assert!(document(&session).object(pinned).is_none());
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn deleting_a_piece_removes_the_pins_pinned_to_it() {
    let (mut session, held, target, pin) = pin_between_pieces();
    run(
        &mut session,
        "seamwright.delete",
        &[("objects", Value::RefList(vec![target]))],
    );
    assert!(document(&session).object(pin).is_none());
    assert!(document(&session).object(held).is_some());
}

#[test]
fn moving_a_primitive_leaves_its_pins_stored_point_unchanged() {
    let (mut session, piece, _cloth, _pin) = draped_piece();
    let sphere = add_sphere(&mut session);
    let pinned = add_pin_to(
        &mut session,
        piece,
        DVec2::new(5.0, 5.0),
        Some(sphere),
        DVec3::new(1.0, 2.0, 3.0),
    );
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![sphere])),
            ("param", Value::Text("position".into())),
            ("value", Value::Point3(DVec3::new(300.0, 40.0, -50.0))),
        ],
    );
    assert_eq!(pin_view(&session, pinned).at, DVec3::new(1.0, 2.0, 3.0));
}

#[test]
fn renaming_a_piece_changes_nothing_else() {
    let (mut session, piece, cloth, pin) = draped_piece();
    let before = snapshot(&session);
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![piece])),
            ("param", Value::Text("name".into())),
            ("value", Value::Text("Sleeve".into())),
        ],
    );
    let after = document(&session);
    assert_eq!(after.object(cloth), before.object(cloth));
    assert_eq!(after.object(pin), before.object(pin));
}

#[test]
fn an_edit_to_a_primitive_leaves_cloth_alone() {
    let (mut session, _piece, cloth, pin) = draped_piece();
    run(&mut session, "scene.add_cube", &[]);
    let before = snapshot(&session);
    let cube = document(&session)
        .objects()
        .find(|object| object.kind().to_string() == "scene.cube")
        .unwrap()
        .id();
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![cube])),
            ("param", Value::Text("position".into())),
            ("value", Value::Point3(DVec3::new(1.0, 2.0, 3.0))),
        ],
    );
    assert_ne!(document(&session).object(cube), before.object(cube));
    assert_eq!(document(&session).object(cloth), before.object(cloth));
    assert_eq!(document(&session).object(pin), before.object(pin));
}

#[test]
fn a_pin_keeps_its_target_spot_when_the_target_piece_changes_shape() {
    // Pass: with the target's side at x = 80 mm moved 20 mm out, the pinned point at x = 30 mm is
    // at x = 37.5 mm with its y and z unchanged, and the anchor is untouched.
    let (mut session, _held, target, pin) = pin_between_pieces();
    drape(&mut session, target);
    let old = pin_view(&session, pin);
    let corners = [0.0, 80.0].map(|y| vertex_at(&session, target, DVec2::new(80.0, y)));
    move_points(&mut session, &corners, DVec2::new(20.0, 0.0));
    let new = pin_view(&session, pin);
    assert!(
        new.at.distance(DVec3::new(37.5, 20.0, 5.0)) <= TOLERANCE_MM,
        "{}",
        new.at
    );
    assert_eq!(new.at.z, old.at.z);
    assert_eq!(new.anchor, old.anchor);
}

#[test]
fn a_sewn_seam_stays_sewn_when_a_side_changes() {
    // Pass: after a corner of one side's piece moves, a sewn seam is still sewn and holds no
    // pulls, and a seam that is not sewn stays so.
    let mut session = document_session();
    let [a, b, c, d] = [(); 4].map(|()| add_rectangle(&mut session, 100.0, 60.0));
    for piece in [a, b, c, d] {
        drape(&mut session, piece);
    }
    let sewn = sew(&mut session, a, 100.0, b, 100.0);
    let unsewn = sew(&mut session, c, 100.0, d, 100.0);
    store_seam_run(&mut session, sewn, &[1.0, 2.0]);
    for piece in [a, c] {
        let corner = vertex_at(&session, piece, DVec2::ZERO);
        move_points(&mut session, &[corner], DVec2::new(-5.0, -3.0));
    }
    let now = seam_view(&session, sewn);
    assert!(now.sewn);
    assert!(now.pulls_n.is_empty());
    assert!(!seam_view(&session, unsewn).sewn);
}
