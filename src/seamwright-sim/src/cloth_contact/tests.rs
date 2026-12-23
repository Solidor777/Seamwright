// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pair rules and the neighbour lists.

use std::collections::BTreeSet;

use glam::{DVec3, dvec3};

use super::{ActivePair, ClothContact, ContactPair, PairFriction};
use crate::linear::BlockMatrix;

/// The collision thickness used by the tests, metres.
const THICKNESS_M: f64 = 0.002;

/// A rest position from millimetres in the pattern plane, metres.
fn rest_mm(x: f64, y: f64) -> DVec3 {
    dvec3(x, y, 0.0) * 1e-3
}

/// One piece of two triangles, one on each side of a slot, where the second triangle's corner 3
/// lies `slot_mm` millimetres from the first triangle's corner 1. The triangles share no vertex.
fn slotted_piece(slot_mm: f64) -> ClothContact {
    let rest = vec![
        rest_mm(0.0, 0.0),
        rest_mm(10.0, 0.0),
        rest_mm(10.0, 10.0),
        rest_mm(10.0 + slot_mm, 0.0),
        rest_mm(20.0 + slot_mm, 0.0),
        rest_mm(20.0 + slot_mm, 10.0),
    ];
    ClothContact::new(
        vec![[0, 1, 2], [3, 4, 5]],
        vec![[0, 1], [1, 2], [2, 0], [3, 4], [4, 5], [5, 3]],
        rest,
        vec![0; 6],
        THICKNESS_M,
    )
}

#[test]
fn elements_that_share_a_vertex_are_excluded() {
    // Pass: a vertex and a triangle that holds it, and two edges with one shared end, are
    // excluded.
    let contact = slotted_piece(40.0);
    assert!(contact.excluded(&[1], &[0, 1, 2]));
    assert!(contact.excluded(&[0, 1], &[1, 2]));
}

#[test]
fn elements_of_one_piece_closer_than_the_thickness_in_the_pattern_are_excluded() {
    // Pass: with thickness 2 mm, vertices 1 and 3 of one piece that are 1.5 mm apart in the pattern
    // and share no element are excluded as a vertex-vertex pair, and so are the vertex 3 and the
    // first triangle, and the two edges that face each other across the slot.
    let contact = slotted_piece(1.5);
    assert!(contact.excluded(&[1], &[3]));
    assert!(contact.excluded(&[3], &[0, 1, 2]));
    assert!(contact.excluded(&[1, 2], &[3, 5]));
}

#[test]
fn elements_of_one_piece_farther_than_the_thickness_in_the_pattern_are_not_excluded() {
    // Pass: the same piece with the two vertices 2.5 mm apart: the vertex-vertex pair, the
    // vertex-triangle pair and the edge-edge pair are not excluded.
    let contact = slotted_piece(2.5);
    assert!(!contact.excluded(&[1], &[3]));
    assert!(!contact.excluded(&[3], &[0, 1, 2]));
    assert!(!contact.excluded(&[1, 2], &[3, 5]));
}

#[test]
fn the_gap_of_a_pair_is_the_weighted_sum_of_its_vertices() {
    // Pass: a pair of count 4 with weights (1, -0.5, -0.25, -0.25) over four fixed points gives the
    // gap equal to that sum within 1e-15 m, a multiplicity of 3 leaves the gap unchanged, and the
    // entries past the count of a pair of count 2 are not read.
    let x = [
        dvec3(0.1, 0.2, 0.3),
        dvec3(0.4, -0.2, 0.0),
        dvec3(-0.3, 0.5, 0.1),
        dvec3(0.2, 0.2, -0.4),
    ];
    let pair = ContactPair {
        vertices: [0, 1, 2, 3],
        count: 4,
        weights: [1.0, -0.5, -0.25, -0.25],
        multiplicity: 1.0,
        friction: true,
    };
    let want = x[0] - x[1] * 0.5 - x[2] * 0.25 - x[3] * 0.25;
    assert!((pair.gap(&x) - want).abs().max_element() <= 1e-15);
    let repeated = ContactPair {
        multiplicity: 3.0,
        ..pair
    };
    assert_eq!(repeated.gap(&x), pair.gap(&x));
    assert_eq!(repeated.multiplicity, 3.0);
    let short = ContactPair {
        vertices: [2, 0, 99, 99],
        count: 2,
        weights: [1.0, -1.0, 7.0, 7.0],
        multiplicity: 1.0,
        friction: true,
    };
    assert!((short.gap(&x) - (x[2] - x[0])).abs().max_element() <= 1e-15);
}

#[test]
fn the_neighbour_lists_hold_each_element_once_in_ascending_order() {
    // Pass: for a 3 by 3 vertex square of 8 triangles, each of the vertex-to-edge, vertex-to-triangle
    // and edge-to-triangle lists equals the ascending list of the stored edges or triangles that
    // contain the vertex or the edge.
    let mut triangles = Vec::new();
    for r in 0..2u32 {
        for c in 0..2u32 {
            let v00 = r * 3 + c;
            triangles.push([v00, v00 + 1, v00 + 4]);
            triangles.push([v00, v00 + 4, v00 + 3]);
        }
    }
    let mut edge_set = BTreeSet::new();
    for t in &triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_set.insert([a.min(b), a.max(b)]);
        }
    }
    let edges: Vec<[u32; 2]> = edge_set.into_iter().collect();
    let rest = (0..9)
        .map(|i| rest_mm((i % 3) as f64 * 10.0, (i / 3) as f64 * 10.0))
        .collect();
    let contact = ClothContact::new(
        triangles.clone(),
        edges.clone(),
        rest,
        vec![0; 9],
        THICKNESS_M,
    );
    assert_eq!(triangles.len(), 8);
    assert_eq!(contact.triangles, triangles);
    assert_eq!(contact.edges, edges);
    for v in 0..9u32 {
        let want_edges: Vec<u32> = (0..edges.len() as u32)
            .filter(|&e| edges[e as usize].contains(&v))
            .collect();
        let want_triangles: Vec<u32> = (0..triangles.len() as u32)
            .filter(|&t| triangles[t as usize].contains(&v))
            .collect();
        assert_eq!(contact.vertex_edges[v as usize], want_edges, "vertex {v}");
        assert_eq!(
            contact.vertex_triangles[v as usize], want_triangles,
            "vertex {v}"
        );
    }
    for (e, edge) in edges.iter().enumerate() {
        let want: Vec<u32> = (0..triangles.len() as u32)
            .filter(|&t| {
                let tri = triangles[t as usize];
                tri.contains(&edge[0]) && tri.contains(&edge[1])
            })
            .collect();
        assert_eq!(contact.edge_triangles[e], want, "edge {e}");
    }
}

#[test]
fn elements_of_two_pieces_are_never_excluded_by_the_pattern() {
    // Pass: two pieces with equal rest positions: a vertex of one and a triangle of the other, and
    // two edges, one from each, are not excluded although their pattern distance is zero.
    let rest = vec![
        rest_mm(0.0, 0.0),
        rest_mm(10.0, 0.0),
        rest_mm(0.0, 10.0),
        rest_mm(0.0, 0.0),
        rest_mm(10.0, 0.0),
        rest_mm(0.0, 10.0),
    ];
    let contact = ClothContact::new(
        vec![[0, 1, 2], [3, 4, 5]],
        vec![[0, 1], [1, 2], [2, 0], [3, 4], [4, 5], [5, 3]],
        rest,
        vec![0, 0, 0, 1, 1, 1],
        THICKNESS_M,
    );
    assert!(!contact.excluded(&[0], &[3, 4, 5]));
    assert!(!contact.excluded(&[0, 1], &[3, 4]));
}

#[test]
fn closest_is_half_the_thickness_and_the_barrier_fills_the_rest() {
    // Pass: a thickness of 0.002 m gives reach 0.002 m, closest 0.001 m and barrier width 0.001 m.
    let contact = ClothContact::new(vec![], vec![], vec![], vec![], 0.002);
    assert_eq!(contact.reach_m(), 0.002);
    assert_eq!(contact.closest_m(), 0.001);
    assert_eq!(contact.barrier_width_m(), 0.001);
}

#[test]
fn the_assembled_pair_gradient_matches_a_finite_difference_of_its_energy() {
    // Pass: a point-face pair 1.4 mm apart with stiffness 50 N/m and multiplicity 2 gives, at each
    // vertex and axis, an `add_terms` gradient equal to the central difference of `energy` over
    // 1e-7 m, within 1e-6 of the largest gradient component.
    let x = vec![
        dvec3(2.0, 3.0, 1.4) * 1e-3,
        dvec3(0.0, 0.0, 0.0),
        dvec3(10.0, 0.0, 0.0) * 1e-3,
        dvec3(0.0, 10.0, 0.0) * 1e-3,
    ];
    let active = ActivePair {
        pair: ContactPair {
            vertices: [0, 1, 2, 3],
            count: 4,
            weights: [1.0, -0.5, -0.2, -0.3],
            multiplicity: 2.0,
            friction: true,
        },
        stiffness: 50.0,
        friction: None,
    };
    let (offset_m, ghat_m) = (1e-3, 1e-3);
    let mut gradient = vec![DVec3::ZERO; 4];
    let mut matrix = BlockMatrix::new(4, &[]);
    active.add_terms(&x, offset_m, ghat_m, &mut gradient, &mut matrix);
    let largest = gradient
        .iter()
        .map(|g| g.abs().max_element())
        .fold(0.0, f64::max);
    assert!(largest > 1e-3, "the pair feels the barrier: {largest} N");
    let delta = 1e-7;
    for vertex in 0..4 {
        for axis in 0..3 {
            let mut shifted = x.clone();
            shifted[vertex][axis] += delta;
            let up = active.energy(&shifted, offset_m, ghat_m);
            shifted[vertex][axis] -= 2.0 * delta;
            let down = active.energy(&shifted, offset_m, ghat_m);
            let slope = (up - down) / (2.0 * delta);
            assert!(
                (slope - gradient[vertex][axis]).abs() <= 1e-6 * largest,
                "vertex {vertex} axis {axis}: {slope} against {}",
                gradient[vertex][axis]
            );
        }
    }
}

#[test]
fn a_pair_friction_gradient_matches_a_finite_difference_of_its_energy() {
    // Pass: a point-face pair with stiffness 50 N/m and friction from a normal force of 0.01 N,
    // slipped 0.3 mm sideways, gives at each vertex and axis an `add_terms` gradient equal to the
    // central difference of `energy` over 1e-7 m, within 1e-6 of the largest gradient component.
    let mut x = vec![
        dvec3(2.0, 3.0, 1.4) * 1e-3,
        dvec3(0.0, 0.0, 0.0),
        dvec3(10.0, 0.0, 0.0) * 1e-3,
        dvec3(0.0, 10.0, 0.0) * 1e-3,
    ];
    let pair = ContactPair {
        vertices: [0, 1, 2, 3],
        count: 4,
        weights: [1.0, -0.5, -0.2, -0.3],
        multiplicity: 1.0,
        friction: true,
    };
    let start = pair.gap(&x);
    x[0].x += 0.3e-3;
    let active = ActivePair {
        pair,
        stiffness: 50.0,
        friction: Some(PairFriction::new(0.01, pair.gap(&x), start, 0.41)),
    };
    let (offset_m, ghat_m) = (1e-3, 1e-3);
    let mut gradient = vec![DVec3::ZERO; 4];
    let mut matrix = BlockMatrix::new(4, &[]);
    active.add_terms(&x, offset_m, ghat_m, &mut gradient, &mut matrix);
    let largest = gradient
        .iter()
        .map(|g| g.abs().max_element())
        .fold(0.0, f64::max);
    let frictionless = ActivePair {
        friction: None,
        ..active
    };
    assert!(
        active.energy(&x, offset_m, ghat_m) > frictionless.energy(&x, offset_m, ghat_m),
        "the slip costs friction energy"
    );
    let delta = 1e-7;
    for vertex in 0..4 {
        for axis in 0..3 {
            let mut shifted = x.clone();
            shifted[vertex][axis] += delta;
            let up = active.energy(&shifted, offset_m, ghat_m);
            shifted[vertex][axis] -= 2.0 * delta;
            let down = active.energy(&shifted, offset_m, ghat_m);
            let slope = (up - down) / (2.0 * delta);
            assert!(
                (slope - gradient[vertex][axis]).abs() <= 1e-6 * largest,
                "vertex {vertex} axis {axis}: {slope} against {}",
                gradient[vertex][axis]
            );
        }
    }
}
