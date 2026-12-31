// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the piece cloth readers and the flat mesh cache.

use std::collections::BTreeMap;

use glam::DVec3;
use seamwright_doc::cloth::{ClothView, KIND_CLOTH};
use seamwright_doc::pattern::{DEFAULT_PARTICLE_DISTANCE_MM, PatternGeometry, PieceView};

use super::{FlatMeshes, flat_positions, piece_cloths};
use crate::fixtures::{add_rectangle, document, insert_sim, session};

#[test]
fn a_piece_without_stored_cloth_is_flat_at_its_placement() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let document = document(&session);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    assert_eq!(cloths.len(), 1);
    let placement = PieceView::read(document.object(piece).unwrap())
        .unwrap()
        .placement;
    assert_eq!(cloths[0].piece, piece);
    assert_eq!(cloths[0].stored, None);
    assert!(!cloths[0].mesh.triangles.is_empty());
    assert_eq!(cloths[0].positions.len(), cloths[0].mesh.vertices.len());
    for (vertex, position) in cloths[0].mesh.vertices.iter().zip(&cloths[0].positions) {
        assert_eq!(*position, placement.to_world(*vertex));
    }
    assert_eq!(
        cloths[0].positions,
        flat_positions(&cloths[0].mesh, &placement)
    );
}

#[test]
fn a_stored_cloth_is_read_as_stored() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let flat = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new()).remove(0)
    };
    let draped = ClothView {
        piece,
        vertices: flat.mesh.vertices.clone(),
        triangles: flat.mesh.triangles.clone(),
        boundary: flat.mesh.boundary,
        positions: flat
            .mesh
            .vertices
            .iter()
            .map(|v| DVec3::new(v.x, 500.0 + v.y, -40.0))
            .collect(),
        start: None,
    };
    insert_sim(&mut session, KIND_CLOTH, &draped.values());
    let document = document(&session);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    assert_eq!(cloths.len(), 1);
    let stored = document
        .objects_of_kind(&seamwright_doc::cloth::ClothKinds::new().cloth)
        .next()
        .unwrap()
        .id();
    assert_eq!(cloths[0].stored, Some(stored));
    assert_eq!(cloths[0].positions, draped.positions);
    assert_eq!(cloths[0].mesh.vertices, draped.vertices);
    assert_eq!(cloths[0].mesh.triangles, draped.triangles);
    assert_eq!(cloths[0].mesh.boundary, draped.boundary);
}

#[test]
fn flat_meshes_reuse_the_mesh_until_the_piece_changes() {
    let mut meshes = FlatMeshes::new();
    let mut first = session();
    let piece = add_rectangle(&mut first, 100.0, 60.0);
    let geometry = PatternGeometry::build(document(&first));
    let a = meshes
        .mesh(
            &geometry.pieces()[0],
            DEFAULT_PARTICLE_DISTANCE_MM,
            &BTreeMap::new(),
        )
        .unwrap();
    let b = meshes
        .mesh(
            &geometry.pieces()[0],
            DEFAULT_PARTICLE_DISTANCE_MM,
            &BTreeMap::new(),
        )
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b));

    let mut second = session();
    assert_eq!(add_rectangle(&mut second, 120.0, 60.0), piece);
    let wider = PatternGeometry::build(document(&second));
    let c = meshes
        .mesh(
            &wider.pieces()[0],
            DEFAULT_PARTICLE_DISTANCE_MM,
            &BTreeMap::new(),
        )
        .unwrap();
    assert!(!std::sync::Arc::ptr_eq(&a, &c));
    assert_ne!(a.vertices, c.vertices);
}

#[test]
fn flat_meshes_follow_each_pieces_particle_distance() {
    let mut session = session();
    add_rectangle(&mut session, 200.0, 200.0);
    let geometry = PatternGeometry::build(document(&session));
    let piece = &geometry.pieces()[0];
    let mut meshes = FlatMeshes::new();
    let fine = meshes.mesh(piece, 20.0, &BTreeMap::new()).unwrap();
    let coarse = meshes.mesh(piece, 40.0, &BTreeMap::new()).unwrap();
    assert!(coarse.vertices.len() * 2 < fine.vertices.len());
    let again = meshes.mesh(piece, 20.0, &BTreeMap::new()).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&fine, &again));
    assert_eq!(fine.vertices, again.vertices);
}
