// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pair rules for each kind of pair.

use glam::{DVec3, dvec3};

use super::{Around, edge_edge, point_edge, point_face, point_point};

/// The barrier offset used by the tests, metres.
const OFFSET_M: f64 = 1e-3;
/// The barrier width used by the tests, metres.
const GHAT_M: f64 = 1e-3;

/// A position from millimetres.
fn mm(x: f64, y: f64, z: f64) -> DVec3 {
    dvec3(x, y, z) * 1e-3
}

/// The corners of a right triangle in the plane z = 0 followed by a vertex `height_mm` over the
/// point (2, 2) of the plane, which lies inside the triangle.
fn vertex_over_triangle(height_mm: f64) -> Vec<DVec3> {
    vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(0.0, 10.0, 0.0),
        mm(2.0, 2.0, height_mm),
    ]
}

#[test]
fn a_vertex_over_a_triangle_within_reach_is_a_point_face_pair() {
    // Pass: a vertex 1.5 mm over the point (2, 2) mm of a triangle with corners (0, 0), (10, 0),
    // (0, 10) mm gives count 4, weights (1, -0.6, -0.2, -0.2) within 1e-12, a gap of length 1.5e-3 m
    // within 1e-12 and multiplicity 1.
    let x = vertex_over_triangle(1.5);
    let pair = point_face(3, [0, 1, 2], &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.count, 4);
    assert_eq!(pair.vertices, [3, 0, 1, 2]);
    for (got, want) in pair.weights.iter().zip([1.0, -0.6, -0.2, -0.2]) {
        assert!((got - want).abs() < 1e-12, "{got} against {want}");
    }
    assert!((pair.gap(&x).length() - 1.5e-3).abs() < 1e-12);
    assert_eq!(pair.multiplicity, 1.0);
    assert!(pair.friction);
}

#[test]
fn a_vertex_closer_than_the_offset_gives_no_pair() {
    // Pass: the same vertex 0.9 mm over the triangle, closer than the 1 mm offset, gives none.
    let x = vertex_over_triangle(0.9);
    assert!(point_face(3, [0, 1, 2], &x, OFFSET_M, GHAT_M).is_none());
}

#[test]
fn a_vertex_beyond_reach_gives_no_pair() {
    // Pass: the same vertex 2.1 mm over the triangle, beyond offset plus width (2 mm), gives none.
    let x = vertex_over_triangle(2.1);
    assert!(point_face(3, [0, 1, 2], &x, OFFSET_M, GHAT_M).is_none());
}

#[test]
fn two_crossing_edges_within_reach_are_an_edge_edge_pair() {
    // Pass: two perpendicular edges whose middles are 1.5 mm apart give count 4, the first two
    // weights in (0, 1) and the last two in (-1, 0).
    let x = vec![
        mm(-5.0, 0.0, 0.0),
        mm(5.0, 0.0, 0.0),
        mm(0.0, -5.0, 1.5),
        mm(0.0, 5.0, 1.5),
    ];
    let pair = edge_edge([0, 1], [2, 3], &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.count, 4);
    assert_eq!(pair.vertices, [0, 1, 2, 3]);
    assert!(pair.weights[..2].iter().all(|&w| w > 0.0 && w < 1.0));
    assert!(pair.weights[2..].iter().all(|&w| w > -1.0 && w < 0.0));
    assert!((pair.gap(&x).length() - 1.5e-3).abs() < 1e-12);
}

/// The vertices of a fan of four spokes and four triangles around a middle vertex at the origin
/// (vertex 0; vertices 1 to 4 lie 10 mm out on +x, +y, -x, -y), the edges (four spokes, then the
/// rim) and the triangles, followed by a last vertex (5) at `vertex`.
fn fan_with_vertex(vertex: DVec3) -> (Vec<DVec3>, Vec<[u32; 2]>, Vec<[u32; 3]>) {
    let x = vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(0.0, 10.0, 0.0),
        mm(-10.0, 0.0, 0.0),
        mm(0.0, -10.0, 0.0),
        vertex,
    ];
    let edges = vec![
        [0, 1],
        [0, 2],
        [0, 3],
        [0, 4],
        [1, 2],
        [2, 3],
        [3, 4],
        [4, 1],
    ];
    let faces = vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1]];
    (x, edges, faces)
}

#[test]
fn a_vertex_near_a_vertex_counts_the_neighbours_that_did_not_take_it() {
    // Pass: a vertex 1.5 mm straight over the middle vertex of a fan of four spokes and four
    // triangles has its closest point on the boundary of every incident edge and triangle, so the
    // multiplicity is 4 edges plus 4 triangles.
    let (x, edges, faces) = fan_with_vertex(mm(0.0, 0.0, 1.5));
    let around = Around {
        edges: &[0, 1, 2, 3],
        faces: &[0, 1, 2, 3],
        all_edges: &edges,
        all_faces: &faces,
    };
    let pair = point_point(5, 0, &around, &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.count, 2);
    assert_eq!(pair.multiplicity, 8.0);
    assert_eq!(pair.weights[..2], [1.0, -1.0]);
}

#[test]
fn a_vertex_near_a_vertex_leaves_out_the_neighbours_that_take_it() {
    // Pass: a vertex at (1.2, 0.9, 0) mm, 1.5 mm from the middle vertex of the same fan and in the
    // plane of the fan, gives multiplicity 5. By the reference's rule a spoke or triangle whose
    // closest point to the vertex lies strictly inside it takes the vertex and is not counted: the
    // spokes along +x and +y (the vertex projects to (1.2, 0) and (0, 0.9), inside them) and the
    // triangle (0, 1, 2) (the vertex lies inside it) take it, so 2 spokes plus 3 triangles count.
    let (x, edges, faces) = fan_with_vertex(mm(1.2, 0.9, 0.0));
    let around = Around {
        edges: &[0, 1, 2, 3],
        faces: &[0, 1, 2, 3],
        all_edges: &edges,
        all_faces: &faces,
    };
    let pair = point_point(5, 0, &around, &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.multiplicity, 5.0);
}

#[test]
fn a_vertex_near_a_vertex_that_every_neighbour_takes_gives_no_pair() {
    // Pass: a vertex at (1, 1, 0) mm, 1.41 mm from the corner of a triangle with corners (0, 0),
    // (10, 0), (0, 10) mm, inside that triangle and projecting inside both spokes that meet at the
    // corner, is taken by every neighbour, so the count is 0 and there is no pair.
    let x = vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(0.0, 10.0, 0.0),
        mm(1.0, 1.0, 0.0),
    ];
    let edges = [[0, 1], [0, 2]];
    let faces = [[0, 1, 2]];
    let around = Around {
        edges: &[0, 1],
        faces: &[0],
        all_edges: &edges,
        all_faces: &faces,
    };
    assert!(point_point(3, 0, &around, &x, OFFSET_M, GHAT_M).is_none());
}

#[test]
fn a_vertex_beside_an_edge_counts_the_triangles_that_do_not_take_it() {
    // Pass: a vertex 1.5 mm over the middle of an edge from (0, 0, 0) to (10, 0, 0) mm, whose two
    // triangles lie in the plane z = 0 on its two sides, gives the pair (1, -0.5, -0.5) with
    // multiplicity 2. By the reference's rule each triangle counts unless the closest point of the
    // vertex is strictly inside it; the vertex projects to the middle of the edge, which is on the
    // boundary of both triangles, so both count.
    let x = vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(5.0, 10.0, 0.0),
        mm(5.0, -10.0, 0.0),
        mm(5.0, 0.0, 1.5),
    ];
    let faces = [[0, 1, 2], [1, 0, 3]];
    let pair = point_edge(4, [0, 1], &[0, 1], &faces, &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.count, 3);
    assert_eq!(pair.vertices[..3], [4, 0, 1]);
    for (got, want) in pair.weights[..3].iter().zip([1.0, -0.5, -0.5]) {
        assert!((got - want).abs() < 1e-12, "{got} against {want}");
    }
    assert!((pair.gap(&x).length() - 1.5e-3).abs() < 1e-12);
    assert_eq!(pair.multiplicity, 2.0);
}

#[test]
fn a_vertex_beside_an_edge_leaves_out_the_triangle_that_takes_it() {
    // Pass: a vertex at (5, 1.5, 0) mm, 1.5 mm from the middle of the same edge and in the plane of
    // its two triangles, gives multiplicity 1. By the reference's rule the triangle on the +y side
    // takes the vertex (its closest point is the vertex itself, strictly inside) and is not
    // counted; the triangle on the -y side has its closest point on the edge, so it counts.
    let x = vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(5.0, 10.0, 0.0),
        mm(5.0, -10.0, 0.0),
        mm(5.0, 1.5, 0.0),
    ];
    let faces = [[0, 1, 2], [1, 0, 3]];
    let pair = point_edge(4, [0, 1], &[0, 1], &faces, &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.multiplicity, 1.0);
}

#[test]
fn a_vertex_beside_an_edge_that_every_triangle_takes_gives_no_pair() {
    // Pass: a vertex at (5, 1.5, 0) mm beside an edge from (0, 0, 0) to (10, 0, 0) mm whose only
    // triangle, with its third corner at (5, 10, 0) mm, contains the vertex, gives no pair: the
    // count of triangles that do not take the vertex is 0.
    let x = vec![
        mm(0.0, 0.0, 0.0),
        mm(10.0, 0.0, 0.0),
        mm(5.0, 10.0, 0.0),
        mm(5.0, 1.5, 0.0),
    ];
    let faces = [[0, 1, 2]];
    assert!(point_edge(3, [0, 1], &[0], &faces, &x, OFFSET_M, GHAT_M).is_none());
}

#[test]
fn a_vertex_beside_an_edge_with_no_triangle_has_multiplicity_one() {
    // Pass: a vertex 1.5 mm over the middle of an edge with no triangle gives multiplicity 1 (the
    // reference sets the count to 1 when the edge has no triangle).
    let x = vec![mm(0.0, 0.0, 0.0), mm(10.0, 0.0, 0.0), mm(5.0, 0.0, 1.5)];
    let pair = point_edge(2, [0, 1], &[], &[], &x, OFFSET_M, GHAT_M).unwrap();
    assert_eq!(pair.multiplicity, 1.0);
}
