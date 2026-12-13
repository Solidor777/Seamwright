// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solver scene built from a document.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{DEFAULT_PIN_STRENGTH_N_M, KIND_PIN, PinView};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;

use super::{nearest_vertex, sim_scene};
use crate::cloth::{FlatMeshes, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, run, session};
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
    let scene = sim_scene(document, &cloths);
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
        target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
    }
}

#[test]
fn sim_scene_binds_each_pin_to_the_vertex_nearest_its_anchor_with_its_strength() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let cloths = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new())
    };
    let mesh = &cloths[0].mesh;
    let (first, second) = (3, mesh.vertices.len() - 1);
    let at_a = DVec3::new(1.0, 2.0, 3.0);
    let at_b = DVec3::new(4.0, 5.0, 6.0);
    for (vertex, shift, at, strength) in [
        (first, DVec2::new(0.1, 0.1), at_a, 100.0),
        (second, DVec2::new(-0.1, 0.0), at_b, 5000.0),
    ] {
        let pin = space_pin(piece, mesh.vertices[vertex] + shift, at, strength);
        insert_sim(&mut session, KIND_PIN, &pin.values());
    }
    let scene = sim_scene(document(&session), &cloths);
    assert_eq!(nearest_vertex(mesh, mesh.vertices[first]), first as u32);
    assert_eq!(
        scene.pieces[0].pins,
        vec![
            SimPin {
                vertex: first as u32,
                goal: PinGoal::Point(at_a),
                strength_n_m: 100.0,
                target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
            },
            SimPin {
                vertex: second as u32,
                goal: PinGoal::Point(at_b),
                strength_n_m: 5000.0,
                target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
            },
        ]
    );
    assert_eq!(scene.pieces[0].rest, mesh.vertices);
    assert_eq!(scene.pieces[0].triangles, mesh.triangles);
    assert_eq!(scene.pieces[0].positions, cloths[0].positions);
}

#[test]
fn two_pins_on_one_vertex_both_pull() {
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
    let pins = &sim_scene(document(&session), &cloths).pieces[0].pins;
    assert_eq!(pins.len(), 2);
    assert!(pins.iter().all(|pin| pin.vertex == 3));
    assert_ne!(pins[0].goal, pins[1].goal);
}
