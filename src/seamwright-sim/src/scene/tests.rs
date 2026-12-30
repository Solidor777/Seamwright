// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solver scene built from a document.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{
    DEFAULT_PIN_SPLIT_PERCENT, DEFAULT_PIN_STRENGTH_N_M, KIND_PIN, PinView,
};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;

use super::sim_scene;
use crate::cloth::{FlatMeshes, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, run, session};
use crate::place::{cloth_point, locate};
use crate::solver::{PinGoal, SimPin};

#[test]
fn sim_scene_includes_every_primitive_as_a_solid() {
    let mut session = session();
    add_rectangle(&mut session, 100.0, 60.0);
    run(&mut session, "scene.add_cube", &[]);
    run(&mut session, "scene.add_sphere", &[]);
    let document = document(&session);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let scene = sim_scene(document, &geometry, &cloths);
    let expected: Vec<_> = document.objects().filter_map(solid_of).collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(scene.solids, expected);
}

/// The pin of strength `strength_n_m` on `piece` at `anchor` pinned in space at `at`.
fn space_pin(
    piece: seamwright_doc::ObjectId,
    anchor: DVec2,
    at: DVec3,
    strength_n_m: f64,
) -> PinView {
    PinView {
        piece,
        anchor,
        to: None,
        at,
        strength_n_m,
        split_percent: DEFAULT_PIN_SPLIT_PERCENT,
        pull_n: 0.0,
    }
}

#[test]
fn sim_scene_binds_each_pin_to_the_cloth_at_its_anchor_with_its_strength() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let cloths = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new())
    };
    let mesh = &cloths[0].mesh;
    let first = 3;
    let at_a = DVec3::new(1.0, 2.0, 3.0);
    let at_b = DVec3::new(4.0, 5.0, 6.0);
    // One anchor on a mesh vertex and one inside a triangle.
    let inside = mesh.triangles[0].map(|v| mesh.vertices[v as usize]);
    let inside = inside[0] * 0.2 + inside[1] * 0.3 + inside[2] * 0.5;
    let anchors = [mesh.vertices[first], inside];
    for (anchor, at, strength) in [(anchors[0], at_a, 100.0), (anchors[1], at_b, 5000.0)] {
        let mut pin = space_pin(piece, anchor, at, strength);
        if at == at_b {
            (pin.split_percent, pin.pull_n) = (25.0, 2.0);
        }
        insert_sim(&mut session, KIND_PIN, &pin.values());
    }
    let scene = sim_scene(
        document(&session),
        &PatternGeometry::build(document(&session)),
        &cloths,
    );
    let [a, b] = anchors.map(|anchor| locate(mesh, anchor));
    assert_eq!(
        scene.pieces[0].pins,
        vec![
            SimPin {
                corners: a.0,
                weights: a.1,
                goal: PinGoal::Point(at_a),
                strength_n_m: 100.0,
                split: 0.5,
                pull_n: 0.0,
            },
            SimPin {
                corners: b.0,
                weights: b.1,
                goal: PinGoal::Point(at_b),
                strength_n_m: 5000.0,
                split: 0.25,
                pull_n: 2.0,
            },
        ]
    );
    for (pin, anchor) in scene.pieces[0].pins.iter().zip(anchors) {
        let rest = pin.corners.map(|v| mesh.vertices[v as usize].extend(0.0));
        let held = cloth_point(rest, pin.weights, 0.0);
        assert!(held.truncate().distance(anchor) < 1e-9, "{held} mm");
    }
    assert_eq!(scene.pieces[0].rest, mesh.vertices);
    assert_eq!(scene.pieces[0].triangles, mesh.triangles);
    assert_eq!(scene.pieces[0].positions, cloths[0].positions);
}

#[test]
fn two_pins_on_one_point_both_pull() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let cloths = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new())
    };
    let anchor = cloths[0].mesh.vertices[3];
    for at in [DVec3::X, DVec3::Y] {
        let pin = space_pin(piece, anchor, at, DEFAULT_PIN_STRENGTH_N_M);
        insert_sim(&mut session, KIND_PIN, &pin.values());
    }
    let pins = &sim_scene(
        document(&session),
        &PatternGeometry::build(document(&session)),
        &cloths,
    )
    .pieces[0]
        .pins;
    assert_eq!(pins.len(), 2);
    let spot = locate(&cloths[0].mesh, anchor);
    assert!(pins.iter().all(|pin| (pin.corners, pin.weights) == spot));
    let rest = spot
        .0
        .map(|v| cloths[0].mesh.vertices[v as usize].extend(0.0));
    assert_eq!(cloth_point(rest, spot.1, 0.0).truncate(), anchor);
    assert_ne!(pins[0].goal, pins[1].goal);
}
