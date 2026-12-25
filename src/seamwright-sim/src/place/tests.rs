// SPDX-License-Identifier: GPL-3.0-only
//! Tests of pin places: locating a point in a mesh, the cloth point, the floor raise and the places
//! of pins on points, primitives and cloths.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_cmd::Session;
use seamwright_doc::cloth::{
    DEFAULT_PIN_SPLIT_PERCENT, DEFAULT_PIN_STRENGTH_N_M, KIND_PIN, PinView,
};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;
use seamwright_doc::{ObjectId, Value};
use seamwright_geom::SolidShape;

use super::{above_floor, cloth_point, locate, pin_places};
use crate::cloth::{FlatMeshes, PieceCloth, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, run, session, stored_positions};
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};

/// The mesh of a 100 by 60 millimetre rectangle at 20 millimetre particles.
fn mesh() -> PieceMesh {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(100.0, 0.0),
            dvec2(100.0, 60.0),
            dvec2(0.0, 60.0),
        ],
        holes: vec![],
        lines: vec![],
    };
    mesh_rings(&rings, 20.0).unwrap()
}

/// The point of `mesh` given by `corners` and `weights`, pattern millimetres.
fn reproduce(mesh: &PieceMesh, corners: [u32; 3], weights: DVec3) -> DVec2 {
    let [a, b, c] = corners.map(|i| mesh.vertices[i as usize]);
    a * weights.x + b * weights.y + c * weights.z
}

/// The twice-signed area of the triangle `corners` of `mesh`.
fn area2(mesh: &PieceMesh, corners: [u32; 3]) -> f64 {
    let [a, b, c] = corners.map(|i| mesh.vertices[i as usize]);
    (b - a).perp_dot(c - a)
}

#[test]
fn locate_gives_the_triangle_and_weights_of_a_point_inside() {
    let mesh = mesh();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.vertices[i as usize]);
        let point = (a + b + c) / 3.0 + dvec2(0.3, -0.2) * 0.1;
        let (corners, weights) = locate(&mesh, point);
        assert!((weights.x + weights.y + weights.z - 1.0).abs() < 1e-12);
        assert!(weights.min_element() >= 0.0, "{weights}");
        assert!(reproduce(&mesh, corners, weights).distance(point) < 1e-9);
    }
}

#[test]
fn locate_orders_the_corners_counter_clockwise() {
    let clockwise = PieceMesh {
        vertices: vec![DVec2::ZERO, dvec2(10.0, 0.0), dvec2(0.0, 10.0)],
        triangles: vec![[0, 2, 1]],
        boundary: 3,
    };
    let (corners, weights) = locate(&clockwise, dvec2(2.0, 3.0));
    assert!(area2(&clockwise, corners) > 0.0);
    assert!(reproduce(&clockwise, corners, weights).distance(dvec2(2.0, 3.0)) < 1e-9);
    let mesh = mesh();
    for point in [dvec2(10.0, 10.0), dvec2(77.0, 41.0), dvec2(50.0, 30.0)] {
        let (corners, _) = locate(&mesh, point);
        assert!(area2(&mesh, corners) > 0.0);
    }
}

#[test]
fn a_cloth_pin_point_outside_its_piece_uses_the_nearest_mesh_point() {
    let mesh = mesh();
    let (corners, weights) = locate(&mesh, dvec2(47.0, -30.0));
    assert!(weights.min_element() >= 0.0);
    assert!(reproduce(&mesh, corners, weights).distance(dvec2(47.0, 0.0)) < 1e-9);
    let (corners, weights) = locate(&mesh, dvec2(130.0, 61.0));
    assert!(reproduce(&mesh, corners, weights).distance(dvec2(100.0, 60.0)) < 1e-9);
}

#[test]
fn a_cloth_point_is_moved_off_the_front_normal() {
    let corners = [DVec3::ZERO, DVec3::X * 10.0, DVec3::Y * 10.0];
    let point = cloth_point(corners, dvec3(0.5, 0.25, 0.25), 2.0);
    assert!(point.distance(dvec3(2.5, 2.5, 2.0)) < 1e-12);
}

#[test]
fn a_place_below_the_floor_is_raised_to_the_thickness() {
    assert_eq!(
        above_floor(dvec3(1.0, -50.0, 3.0), 2.0),
        dvec3(1.0, 2.0, 3.0)
    );
    assert_eq!(above_floor(dvec3(1.0, 9.0, 3.0), 2.0), dvec3(1.0, 9.0, 3.0));
}

/// The cloths of the active document, in geometry order.
fn cloths_of(session: &seamwright_cmd::Session) -> Vec<PieceCloth> {
    let document = document(session);
    let geometry = PatternGeometry::build(document);
    piece_cloths(document, &geometry, &mut FlatMeshes::new())
}

/// Inserts a pin on `piece` at `anchor` pinned to `to` at `at` and returns its id.
fn add_pin(
    session: &mut seamwright_cmd::Session,
    piece: ObjectId,
    anchor: DVec2,
    to: Option<ObjectId>,
    at: DVec3,
) -> ObjectId {
    let pin = PinView {
        piece,
        anchor,
        to,
        at,
        strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
        split_percent: DEFAULT_PIN_SPLIT_PERCENT,
        pull_n: 0.0,
    };
    insert_sim(session, KIND_PIN, &pin.values());
    let kind = seamwright_doc::KindId::parse(KIND_PIN).unwrap();
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

#[test]
fn a_space_pin_is_placed_at_its_point() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let pin = add_pin(
        &mut session,
        piece,
        dvec2(0.0, 0.0),
        None,
        dvec3(10.0, 50.0, 20.0),
    );
    let cloths = cloths_of(&session);
    let placed = pin_places(
        document(&session),
        &cloths,
        &stored_positions(&cloths),
        None,
    );
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].pin, pin);
    assert_eq!(placed[0].place, dvec3(10.0, 50.0, 20.0));
    let held = cloths[0]
        .mesh
        .vertices
        .iter()
        .position(|v| *v == DVec2::ZERO)
        .unwrap();
    assert_eq!(placed[0].spot, cloths[0].positions[held]);
}

#[test]
fn a_pin_is_placed_over_the_positions_it_is_given() {
    // Pass: with the cloth's positions given 100 mm above the ones it stores, the spot of a pin is
    // the given position of the held vertex.
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    add_pin(
        &mut session,
        piece,
        DVec2::ZERO,
        None,
        dvec3(10.0, 50.0, 20.0),
    );
    let cloths = cloths_of(&session);
    let lifted: Vec<DVec3> = cloths[0]
        .positions
        .iter()
        .map(|p| *p + dvec3(0.0, 100.0, 0.0))
        .collect();
    let placed = pin_places(document(&session), &cloths, &[lifted.as_slice()], None);
    let held = cloths[0]
        .mesh
        .vertices
        .iter()
        .position(|v| *v == DVec2::ZERO)
        .unwrap();
    assert_eq!(placed[0].spot, lifted[held]);
}

/// The id of the first primitive of the active document.
fn primitive(session: &seamwright_cmd::Session) -> ObjectId {
    document(session)
        .objects()
        .find(|object| solid_of(object).is_some())
        .unwrap()
        .id()
}

#[test]
fn a_primitive_pin_is_placed_one_thickness_off_the_surface_and_moves_with_the_primitive() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    run(&mut session, "scene.add_sphere", &[]);
    let sphere = primitive(&session);
    let solid = solid_of(document(&session).object(sphere).unwrap()).unwrap();
    let SolidShape::Sphere { radius } = solid.shape() else {
        panic!("the primitive is a sphere");
    };
    add_pin(
        &mut session,
        piece,
        DVec2::ZERO,
        Some(sphere),
        dvec3(0.0, radius, 0.0),
    );
    let top = solid.position() + dvec3(0.0, radius * solid.scale(), 0.0);
    let cloths = cloths_of(&session);
    let before = pin_places(
        document(&session),
        &cloths,
        &stored_positions(&cloths),
        None,
    )[0]
    .place;
    assert!(
        before.distance(top + dvec3(0.0, 2.0, 0.0)) < 1e-9,
        "{before} vs {top}"
    );
    let shift = dvec3(0.0, 0.0, 200.0);
    run(
        &mut session,
        "scene.transform",
        &[
            ("objects", Value::RefList(vec![sphere])),
            (
                "position",
                Value::List(vec![Value::Point3(solid.position() + shift)]),
            ),
        ],
    );
    let moved = cloths_of(&session);
    let after = pin_places(document(&session), &moved, &stored_positions(&moved), None)[0].place;
    assert!(after.distance(before + shift) < 1e-9, "{after} vs {before}");
}

#[test]
fn a_cloth_pin_is_placed_on_the_other_cloth_one_thickness_off_its_front() {
    let mut session = session();
    let held = add_rectangle(&mut session, 100.0, 60.0);
    let target = add_rectangle(&mut session, 100.0, 60.0);
    add_pin(
        &mut session,
        held,
        DVec2::ZERO,
        Some(target),
        dvec3(30.0, 20.0, 0.0),
    );
    let cloths = cloths_of(&session);
    let target_cloth = cloths.iter().find(|c| c.piece == target).unwrap();
    // A flat piece at rotation zero maps pattern (x, y) to its position plus (x, y, 0).
    let offset = target_cloth.positions[0] - target_cloth.mesh.vertices[0].extend(0.0);
    let placed = pin_places(
        document(&session),
        &cloths,
        &stored_positions(&cloths),
        None,
    );
    assert_eq!(placed.len(), 1);
    let expected = offset + dvec3(30.0, 20.0, 2.0);
    assert!(
        placed[0].place.distance(expected) < 1e-9,
        "{} vs {expected}",
        placed[0].place
    );
}

#[test]
fn a_pin_below_the_floor_is_placed_at_the_thickness() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    add_pin(
        &mut session,
        piece,
        DVec2::ZERO,
        None,
        dvec3(0.0, -50.0, 0.0),
    );
    let cloths = cloths_of(&session);
    let placed = pin_places(
        document(&session),
        &cloths,
        &stored_positions(&cloths),
        None,
    );
    assert_eq!(placed[0].place.y, 2.0);
}

/// A session with two 100 by 60 millimetre pieces, the first pinned at its pattern origin to the
/// second's pattern point (30, 20). Returns the session, the held piece and the target piece.
fn cloth_pin_scene() -> (Session, ObjectId, ObjectId) {
    let mut session = session();
    let held = add_rectangle(&mut session, 100.0, 60.0);
    let target = add_rectangle(&mut session, 100.0, 60.0);
    add_pin(
        &mut session,
        held,
        DVec2::ZERO,
        Some(target),
        dvec3(30.0, 20.0, 0.0),
    );
    (session, held, target)
}

/// The positions of `cloths` as stored, with the held piece's cloth moved along z until its
/// vertex at the pattern origin lies `depth_mm` in front of the target's plane (behind it when
/// negative), and the target's point at pattern (30, 20), world millimetres. Each flat piece at
/// rotation zero maps pattern (x, y) to its position plus (x, y, 0), so its front faces +z.
fn held_at_depth(
    cloths: &[PieceCloth],
    held: ObjectId,
    target: ObjectId,
    depth_mm: f64,
) -> (Vec<Vec<DVec3>>, DVec3) {
    let target_cloth = cloths.iter().find(|c| c.piece == target).unwrap();
    let offset = target_cloth.positions[0] - target_cloth.mesh.vertices[0].extend(0.0);
    let held_cloth = cloths.iter().find(|c| c.piece == held).unwrap();
    let origin = held_cloth
        .mesh
        .vertices
        .iter()
        .position(|v| *v == DVec2::ZERO)
        .unwrap();
    let shift = dvec3(
        0.0,
        0.0,
        offset.z + depth_mm - held_cloth.positions[origin].z,
    );
    let positions = cloths
        .iter()
        .map(|cloth| {
            let moved = if cloth.piece == held {
                shift
            } else {
                DVec3::ZERO
            };
            cloth.positions.iter().map(|p| *p + moved).collect()
        })
        .collect();
    (positions, offset + dvec3(30.0, 20.0, 0.0))
}

#[test]
fn a_held_vertex_inside_the_thickness_behind_its_target_is_drawn_on_the_side_the_run_keeps() {
    // Pass: with the held vertex 1 mm behind the target's plane, inside the 2 mm collision
    // thickness, and a run that keeps the front for the pin, the pin is drawn 2 mm in front of the
    // target's point; with no run it is drawn 2 mm behind it, on the held vertex's side.
    let (session, held, target) = cloth_pin_scene();
    let cloths = cloths_of(&session);
    let (positions, point) = held_at_depth(&cloths, held, target, -1.0);
    let drawn: Vec<&[DVec3]> = positions.iter().map(Vec::as_slice).collect();
    let kept = pin_places(document(&session), &cloths, &drawn, Some(&[1.0]))[0].place;
    let front = point + dvec3(0.0, 0.0, 2.0);
    assert!(kept.distance(front) < 1e-9, "{kept} vs {front}");
    let fresh = pin_places(document(&session), &cloths, &drawn, None)[0].place;
    let back = point - dvec3(0.0, 0.0, 2.0);
    assert!(fresh.distance(back) < 1e-9, "{fresh} vs {back}");
}

#[test]
fn a_held_vertex_within_the_in_plane_band_behind_its_target_is_drawn_in_front() {
    // Pass: with no run and the held vertex 5e-7 mm (5e-10 m) behind the target's plane, inside the
    // 1e-9 m band that counts as in the plane, the pin is drawn 2 mm in front of the target's point.
    let (session, held, target) = cloth_pin_scene();
    let cloths = cloths_of(&session);
    let (positions, point) = held_at_depth(&cloths, held, target, -5e-7);
    let drawn: Vec<&[DVec3]> = positions.iter().map(Vec::as_slice).collect();
    let place = pin_places(document(&session), &cloths, &drawn, None)[0].place;
    let front = point + dvec3(0.0, 0.0, 2.0);
    assert!(place.distance(front) < 1e-9, "{place} vs {front}");
}
