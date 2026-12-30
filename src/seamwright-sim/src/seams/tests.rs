// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the ties that the seams of a document lay along its cloth.

use glam::{DVec2, DVec3};
use seamwright_cmd::Session;
use seamwright_cmd::builtin::{CMD_SET_PARAM, CMD_SEW};
use seamwright_doc::cloth::{ClothView, KIND_CLOTH};
use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide, SideGeom};
use seamwright_doc::sewing::{SewingKinds, side_values};
use seamwright_doc::{ObjectId, Value};

use super::seam_places;
use crate::cloth::{FlatMeshes, PieceCloth, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, run, session};
use crate::scene::sim_scene;
use crate::solver::SimScene;

/// The first edge of the outline of `piece` that is `length_mm` long, as a whole side.
fn edge_side(session: &Session, piece: ObjectId, length_mm: f64) -> SeamSide {
    let geometry = PatternGeometry::build(document(session));
    let outline = &geometry.piece(piece).unwrap().outline;
    let edge = outline
        .edges
        .iter()
        .find(|edge| (edge.length - length_mm).abs() < 1e-6)
        .unwrap();
    let place = |fraction| ContourPlace {
        segment: edge.segment,
        fraction,
    };
    SeamSide {
        contour: outline.id,
        from: place(0.0),
        to: place(1.0),
        forward: true,
    }
}

/// Sews the first edge of `a_mm` of `a` to the first edge of `b_mm` of `b` and returns the seam.
fn sew(session: &mut Session, a: ObjectId, a_mm: f64, b: ObjectId, b_mm: f64) -> ObjectId {
    let mut values = side_values(0, &edge_side(session, a, a_mm));
    values.extend(side_values(1, &edge_side(session, b, b_mm)));
    let params: Vec<(&str, Value)> = values
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    run(session, CMD_SEW, &params);
    let kind = SewingKinds::new().seam;
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// Sets the parameter `param` of `object`.
fn set(session: &mut Session, object: ObjectId, param: &str, value: Value) {
    let params = [
        ("objects", Value::RefList(vec![object])),
        ("param", Value::Text(param.to_owned())),
        ("value", value),
    ];
    run(session, CMD_SET_PARAM, &params);
}

/// The geometry and the cloths of the active document.
fn cloths(session: &Session) -> (PatternGeometry, Vec<PieceCloth>) {
    let document = document(session);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    (geometry, cloths)
}

/// The solver scene of the active document.
fn scene(session: &Session) -> SimScene {
    let (geometry, cloths) = cloths(session);
    sim_scene(document(session), &geometry, &cloths)
}

/// The number of boundary vertices of the cloth of `piece` on each edge of its outline.
fn vertices_per_edge(session: &Session, piece: ObjectId) -> Vec<usize> {
    let (geometry, cloths) = cloths(session);
    let cloth = cloths.iter().find(|cloth| cloth.piece == piece).unwrap();
    let outline = &geometry.piece(piece).unwrap().outline;
    outline
        .edges
        .iter()
        .map(|edge| {
            let place = |fraction| ContourPlace {
                segment: edge.segment,
                fraction,
            };
            let side = SeamSide {
                contour: outline.id,
                from: place(0.0),
                to: place(1.0),
                forward: true,
            };
            let side = SideGeom::read(&geometry, &side).unwrap();
            cloth.mesh.vertices[..cloth.mesh.boundary]
                .iter()
                .filter(|&&vertex| side.closest(vertex).1 < 0.01)
                .count()
        })
        .collect()
}

#[test]
fn equal_sides_get_a_tie_at_each_vertex() {
    let mut session = session();
    let a = add_rectangle(&mut session, 300.0, 100.0);
    let b = add_rectangle(&mut session, 300.0, 100.0);
    sew(&mut session, a, 300.0, b, 300.0);
    let ties = scene(&session).seams.remove(0).ties;
    assert_eq!(ties.len(), 16);
    for (i, tie) in ties.iter().enumerate() {
        let expected = if i == 0 || i == 15 { 10.0 } else { 20.0 };
        assert!(
            (tie.length_mm - expected).abs() < 1e-6,
            "tie {i}: {} mm",
            tie.length_mm
        );
    }
}

#[test]
fn a_longer_side_is_sampled_so_that_two_vertices_lie_between_ties() {
    let mut session = session();
    let long = add_rectangle(&mut session, 450.0, 100.0);
    let short = add_rectangle(&mut session, 300.0, 100.0);
    let before = vertices_per_edge(&session, long);
    let seam = sew(&mut session, long, 450.0, short, 300.0);
    let (geometry, cloths) = cloths(&session);
    let places = seam_places(document(&session), &geometry, &cloths);
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].seam, seam);
    assert_eq!(places[0].sides.each_ref().map(Vec::len), [16, 16]);
    let after = vertices_per_edge(&session, long);
    let sewn = before
        .iter()
        .zip(&after)
        .position(|(was, is)| was != is)
        .unwrap();
    assert_eq!(after[sewn], 46);
    for (i, (was, is)) in before.iter().zip(&after).enumerate() {
        assert!(i == sewn || was == is, "edge {i}: {was} then {is}");
    }
}

#[test]
fn a_seam_does_not_change_the_mesh_of_a_stored_drape() {
    let mut session = session();
    let long = add_rectangle(&mut session, 450.0, 100.0);
    let short = add_rectangle(&mut session, 300.0, 100.0);
    for flat in cloths(&session).1 {
        let drape = ClothView {
            piece: flat.piece,
            vertices: flat.mesh.vertices.clone(),
            triangles: flat.mesh.triangles.clone(),
            boundary: flat.mesh.boundary,
            positions: flat.positions.clone(),
        };
        insert_sim(&mut session, KIND_CLOTH, &drape.values());
    }
    let stored = cloths(&session).1;
    let (long_mm, short_mm) = (450.0, 300.0);
    sew(&mut session, long, long_mm, short, short_mm);
    let (geometry, sewn) = cloths(&session);
    assert_eq!(sewn, stored);
    let places = seam_places(document(&session), &geometry, &sewn).remove(0);
    let sides = [(long, long_mm), (short, short_mm)];
    for ((piece, length_mm), spots) in sides.into_iter().zip(&places.sides) {
        let side = edge_side(&session, piece, length_mm);
        let side = SideGeom::read(&geometry, &side).unwrap();
        let mesh = &sewn.iter().find(|cloth| cloth.piece == piece).unwrap().mesh;
        assert_eq!(spots.len(), 16);
        for spot in spots {
            assert_eq!(spot.piece, piece);
            let point: DVec2 = spot
                .corners
                .iter()
                .zip(spot.weights.to_array())
                .map(|(&v, weight)| mesh.vertices[v as usize] * weight)
                .sum();
            assert!(side.closest(point).1 < 0.01, "{point} mm");
        }
    }
}

#[test]
fn a_flat_piece_ripples_only_when_its_sewing_starts() {
    let mut session = session();
    let a = add_rectangle(&mut session, 300.0, 200.0);
    let b = add_rectangle(&mut session, 300.0, 200.0);
    add_rectangle(&mut session, 100.0, 60.0);
    // The two sewn pieces cover the same x and y, 3 mm apart in z.
    let corner = |piece| {
        let geometry = PatternGeometry::build(document(&session));
        geometry.piece(piece).unwrap().bounds.min
    };
    let (at_a, at_b) = (corner(a), corner(b));
    for (piece, at, z) in [(a, at_a, 300.0), (b, at_b, 303.0)] {
        let position = DVec3::new(-at.x, 500.0 - at.y, z);
        set(&mut session, piece, "position", Value::Point3(position));
    }
    let flat = cloths(&session).1;
    let unsewn = scene(&session);
    for (piece, cloth) in unsewn.pieces.iter().zip(&flat) {
        assert_eq!(piece.positions, cloth.positions, "no seam, no ripple");
    }

    let seam = sew(&mut session, a, 300.0, b, 300.0);
    let flat = cloths(&session).1;
    let rippled = scene(&session);
    assert_eq!(rippled.pieces, scene(&session).pieces);
    for (piece, cloth) in rippled.pieces.iter().zip(&flat).take(2) {
        let mut most: f64 = 0.0;
        for (is, was) in piece.positions.iter().zip(&cloth.positions) {
            let off = *is - *was;
            assert!(
                off.truncate().length() < 1e-9 && off.z.abs() <= 1.0,
                "{off} mm"
            );
            most = most.max(off.z.abs());
        }
        assert!(most > 0.1, "{most} mm");
    }
    assert_eq!(rippled.pieces[2].positions, flat[2].positions);
    let (first, second) = (&rippled.pieces[0].positions, &rippled.pieces[1].positions);
    assert_eq!(first.len(), second.len());
    for (p, q) in first.iter().zip(second) {
        let apart = *q - *p;
        assert!(
            apart.distance(DVec3::new(0.0, 0.0, 3.0)) < 1e-6,
            "{apart} mm"
        );
    }

    set(&mut session, seam, "sewn", Value::Bool(true));
    for (piece, cloth) in scene(&session).pieces.iter().zip(&flat) {
        assert_eq!(piece.positions, cloth.positions, "sewn, no ripple");
    }
}
