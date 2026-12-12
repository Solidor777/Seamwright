// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solver scene built from a document.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{DEFAULT_PIN_STRENGTH_N_M, KIND_PIN, PinView};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;

use super::{nearest_vertex, sim_scene};
use crate::cloth::{FlatMeshes, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, run, session};

#[test]
fn sim_scene_binds_each_pin_to_the_nearest_vertex() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let cloths = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new())
    };
    let mesh = &cloths[0].mesh;
    let (first, second) = (3, mesh.vertices.len() - 1);
    let near = |index: usize, shift: DVec2| mesh.vertices[index] + shift;
    let pin = |anchor: DVec2, at: DVec3| PinView {
        piece,
        anchor,
        to: None,
        at,
        strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
    };
    let held_a = DVec3::new(1.0, 2.0, 3.0);
    let held_b = DVec3::new(4.0, 5.0, 6.0);
    let held_c = DVec3::new(7.0, 8.0, 9.0);
    insert_sim(
        &mut session,
        KIND_PIN,
        &pin(near(first, DVec2::new(0.1, 0.1)), held_a).values(),
    );
    insert_sim(
        &mut session,
        KIND_PIN,
        &pin(near(second, DVec2::new(-0.1, 0.0)), held_b).values(),
    );
    insert_sim(
        &mut session,
        KIND_PIN,
        &pin(near(first, DVec2::new(0.0, 0.2)), held_c).values(),
    );
    let document = document(&session);
    let scene = sim_scene(document, &cloths);
    assert_eq!(scene.pieces.len(), 1);
    assert_eq!(
        nearest_vertex(mesh, near(first, DVec2::new(0.1, 0.1))),
        first as u32
    );
    assert_eq!(
        scene.pieces[0].pins,
        vec![(first as u32, held_a), (second as u32, held_b)]
    );
    assert_eq!(scene.pieces[0].rest, mesh.vertices);
    assert_eq!(scene.pieces[0].triangles, mesh.triangles);
    assert_eq!(scene.pieces[0].positions, cloths[0].positions);
}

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
