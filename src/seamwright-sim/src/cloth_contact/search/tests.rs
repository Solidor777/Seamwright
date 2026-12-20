// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pair search against a search of every element pair.

use std::collections::BTreeSet;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::super::proximity::{Around, edge_edge, point_edge, point_face, point_point};
use super::super::{ClothContact, ContactPair};
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};

/// The collision thickness used by the tests, metres.
const THICKNESS_M: f64 = 0.002;

/// The mesh of a rectangle with a corner at the origin, millimetres.
fn rectangle(width_mm: f64, height_mm: f64, particle_mm: f64) -> PieceMesh {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(width_mm, 0.0),
            dvec2(width_mm, height_mm),
            dvec2(0.0, height_mm),
        ],
        holes: vec![],
        lines: vec![],
    };
    mesh_rings(&rings, particle_mm).unwrap()
}

/// The contact data and the positions of pieces meshed from `meshes`, each vertex placed by the
/// function next to its mesh (millimetres to metres), every piece a piece of its own.
fn scene(meshes: &[(&PieceMesh, &dyn Fn(DVec2) -> DVec3)]) -> (ClothContact, Vec<DVec3>) {
    let mut triangles = Vec::new();
    let mut rest = Vec::new();
    let mut piece_of = Vec::new();
    let mut x = Vec::new();
    for (piece, (mesh, place)) in meshes.iter().enumerate() {
        let shift = rest.len() as u32;
        triangles.extend(mesh.triangles.iter().map(|t| t.map(|v| v + shift)));
        rest.extend(mesh.vertices.iter().map(|p| dvec3(p.x, p.y, 0.0) * 1e-3));
        piece_of.extend(mesh.vertices.iter().map(|_| piece as u32));
        x.extend(mesh.vertices.iter().map(|&p| place(p) * 1e-3));
    }
    let mut edge_set = BTreeSet::new();
    for t in &triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_set.insert([a.min(b), a.max(b)]);
        }
    }
    let edges = edge_set.into_iter().collect();
    (
        ClothContact::new(triangles, edges, rest, piece_of, THICKNESS_M),
        x,
    )
}

/// The pair as numbers that compare exactly: vertices, count, the bits of the weights and of the
/// multiplicity.
type Key = ([u32; 4], usize, [u64; 4], u64);

/// The exact-comparison form of `pair`.
fn key(pair: &ContactPair) -> Key {
    (
        pair.vertices,
        pair.count,
        pair.weights.map(f64::to_bits),
        pair.multiplicity.to_bits(),
    )
}

/// Every pair of elements tested in the order of the search, with no grid.
fn every_pair(contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair> {
    let (offset, width) = (contact.closest_m(), contact.barrier_width_m());
    let mut out = Vec::new();
    let none: &[u32] = &[];
    for v in 0..x.len() as u32 {
        for triangle in &contact.triangles {
            if !contact.excluded(&[v], triangle) {
                out.extend(point_face(v, *triangle, x, offset, width));
            }
        }
        for (e, edge) in contact.edges.iter().enumerate() {
            if !contact.excluded(&[v], edge) {
                out.extend(point_edge(
                    v,
                    *edge,
                    &contact.edge_triangles[e],
                    &contact.triangles,
                    x,
                    offset,
                    width,
                ));
            }
        }
        for u in 0..v {
            if !contact.excluded(&[v], &[u]) {
                let around = Around {
                    edges: contact.vertex_edges.get(u as usize).map_or(none, |l| l),
                    faces: contact.vertex_triangles.get(u as usize).map_or(none, |l| l),
                    all_edges: &contact.edges,
                    all_faces: &contact.triangles,
                };
                out.extend(point_point(v, u, &around, x, offset, width));
            }
        }
    }
    for (e, edge) in contact.edges.iter().enumerate() {
        for other in &contact.edges[e + 1..] {
            if !contact.excluded(edge, other) {
                out.extend(edge_edge(*edge, *other, x, offset, width));
            }
        }
    }
    out
}

/// The kind of a pair, from its vertex count and weights: a vertex pair has two, a vertex and an
/// edge three, a vertex and a triangle four with the first weight 1, and two edges four with the
/// first weight below 1.
fn kind_of(pair: &ContactPair) -> &'static str {
    match (pair.count, pair.weights[0] == 1.0) {
        (2, _) => "vertex-vertex",
        (3, _) => "vertex-edge",
        (4, true) => "vertex-triangle",
        _ => "edge-edge",
    }
}

/// The two squares of the first two scenes: a lower one flat and an upper one `shift_mm` to the
/// side, 1.5 mm higher.
fn two_squares(shift_mm: f64) -> (ClothContact, Vec<DVec3>) {
    let mesh = rectangle(60.0, 60.0, 10.0);
    scene(&[
        (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
        (&mesh, &move |p| dvec3(p.x + shift_mm, 1.5, p.y)),
    ])
}

#[test]
fn find_pairs_matches_a_search_of_every_element_pair() {
    // Pass: in each of three scenes (two squares 1.5 mm apart, the same with the upper one shifted
    // 3 mm sideways, and one strip folded so its halves lie 1.5 mm apart) the pairs found equal,
    // element for element and bit for bit, those of a loop over every combination, every scene
    // holds pairs, and the four kinds (vertex-vertex, vertex-edge, vertex-triangle, edge-edge)
    // all occur across the scenes.
    let strip = rectangle(20.0, 60.0, 10.0);
    let folded = scene(&[(&strip, &|p| {
        if p.y > 30.0 {
            dvec3(p.x, 1.5, 60.0 - p.y)
        } else {
            dvec3(p.x, 0.0, p.y)
        }
    })]);
    let scenes = [two_squares(0.0), two_squares(3.0), folded];
    let mut kinds = BTreeSet::new();
    for (i, (contact, x)) in scenes.iter().enumerate() {
        let found: Vec<Key> = contact.find_pairs(x).iter().map(key).collect();
        let want: Vec<Key> = every_pair(contact, x).iter().map(key).collect();
        assert_eq!(found, want, "scene {i}");
        assert!(!found.is_empty(), "scene {i}");
        for pair in contact.find_pairs(x) {
            kinds.insert(kind_of(&pair));
        }
    }
    assert_eq!(
        kinds,
        BTreeSet::from([
            "edge-edge",
            "vertex-edge",
            "vertex-triangle",
            "vertex-vertex"
        ])
    );
}

#[test]
fn find_pairs_skips_elements_with_non_finite_positions() {
    // Pass: with one vertex of the first scene at NaN, the search does not panic, finds pairs, and
    // none of them holds that vertex.
    let (contact, mut x) = two_squares(0.0);
    let bad = 20;
    x[bad] = DVec3::NAN;
    let pairs = contact.find_pairs(&x);
    assert!(!pairs.is_empty());
    assert!(
        pairs
            .iter()
            .all(|p| !p.vertices[..p.count].contains(&(bad as u32)))
    );
}

#[test]
fn flat_cloth_within_one_piece_finds_no_pair() {
    // Pass: one flat 60 mm square meshed at 5 mm gives an empty list.
    let mesh = rectangle(60.0, 60.0, 5.0);
    let (contact, x) = scene(&[(&mesh, &|p| dvec3(p.x, p.y, 0.0))]);
    assert!(contact.find_pairs(&x).is_empty());
}
