// SPDX-License-Identifier: GPL-3.0-only
// File: contact.cu
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/contact/contact.cu of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! The rules that turn a candidate pair of mesh elements into a contact pair: the point and
//! triangle, point and edge, point and point and edge and edge cases of Ando 2024, "A Cubic Barrier
//! with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on Graphics 43, 6).
//!
//! A pair of a vertex and a triangle, of a vertex and an edge, or of two edges forms when the
//! closest points lie strictly inside the elements (a coefficient of 0 or 1 belongs to a
//! lower-dimensional pair); a pair of two vertices has no closest-point test. In every kind the gap
//! is between the offset and the offset plus the barrier width. A vertex near an edge or a vertex
//! has a multiplicity, the number of neighbouring triangles (and, for a vertex, edges) that count
//! it; a neighbour whose closest point to the vertex lies strictly inside it takes the vertex and
//! is not counted, so each region of the neighbourhood is pushed once. A vertex pair or a vertex
//! and edge pair has no friction when a neighbouring edge or triangle holds both sides. All lengths
//! are metres.

use glam::DVec3;

use super::ContactPair;
use super::distance::{
    edge_edge_distance_coeff, point_edge_distance_coeff, point_triangle_distance_coeff,
};

#[cfg(test)]
mod tests;

/// The position of vertex `index`, or none when `x` has no such vertex.
fn at(x: &[DVec3], index: u32) -> Option<DVec3> {
    x.get(index as usize).copied()
}

/// Whether every coefficient lies strictly between 0 and 1. A coefficient that is not a number
/// fails.
fn strictly_inside(coefficients: &[f64]) -> bool {
    coefficients.iter().all(|&c| c > 0.0 && c < 1.0)
}

/// Whether the gap vector `gap` is longer than `offset_m` and shorter than `offset_m + ghat_m`,
/// metres.
fn within_barrier(gap: DVec3, offset_m: f64, ghat_m: f64) -> bool {
    let squared = gap.length_squared();
    let reach_m = ghat_m + offset_m;
    squared < reach_m * reach_m && squared > offset_m * offset_m
}

/// Whether the point `vertex` is closer than the reach to the interior of the triangle `face`: the
/// pair (1, -c0, -c1, -c2) with its multiplicity 1. None when the vertex is a corner of the face,
/// the closest point is not inside the face, or the gap is not between the offset and the reach.
pub(crate) fn point_face(
    vertex: u32,
    face: [u32; 3],
    x: &[DVec3],
    offset_m: f64,
    ghat_m: f64,
) -> Option<ContactPair> {
    if face.contains(&vertex) {
        return None;
    }
    let p = at(x, vertex)?;
    let [t0, t1, t2] = [at(x, face[0])?, at(x, face[1])?, at(x, face[2])?];
    let c = point_triangle_distance_coeff(p, t0, t1, t2);
    if !strictly_inside(&c.to_array()) {
        return None;
    }
    let gap = (p - t0) * c.x + (p - t1) * c.y + (p - t2) * c.z;
    if !within_barrier(gap, offset_m, ghat_m) {
        return None;
    }
    Some(ContactPair {
        vertices: [vertex, face[0], face[1], face[2]],
        count: 4,
        weights: [1.0, -c.x, -c.y, -c.z],
        multiplicity: 1.0,
        friction: true,
    })
}

/// Whether the point `vertex` is closer than the reach to the interior of `edge`: the pair
/// (1, -c0, -c1). `edge_faces` holds the indices into `faces` of the triangles that contain the
/// edge. The multiplicity is the number of those triangles that count: a triangle that holds the
/// vertex counts, a triangle whose closest point to the vertex is strictly inside it does not, and
/// any other triangle counts; it is 1 for an edge with no triangle. None when the vertex is an end of the
/// edge, the closest point is not inside the edge, the gap is not between the offset and the reach,
/// or every triangle of the edge takes the vertex.
pub(crate) fn point_edge(
    vertex: u32,
    edge: [u32; 2],
    edge_faces: &[u32],
    faces: &[[u32; 3]],
    x: &[DVec3],
    offset_m: f64,
    ghat_m: f64,
) -> Option<ContactPair> {
    if edge.contains(&vertex) {
        return None;
    }
    let p = at(x, vertex)?;
    let [t0, t1] = [at(x, edge[0])?, at(x, edge[1])?];
    let c = point_edge_distance_coeff(p, t0, t1);
    if !strictly_inside(&c.to_array()) {
        return None;
    }
    let gap = (p - t0) * c.x + (p - t1) * c.y;
    if !within_barrier(gap, offset_m, ghat_m) {
        return None;
    }
    let (count, connected) = if edge_faces.is_empty() {
        (1, false)
    } else {
        face_count(vertex, p, edge_faces, faces, x)?
    };
    if count == 0 {
        return None;
    }
    Some(ContactPair {
        vertices: [vertex, edge[0], edge[1], 0],
        count: 3,
        weights: [1.0, -c.x, -c.y, 0.0],
        multiplicity: count as f64,
        friction: !connected,
    })
}

/// How many of the triangles `face_ids` (indices into `faces`) the point `p` of vertex `vertex`
/// counts: a triangle that holds the vertex, or whose closest point to `p` is on its boundary; and
/// whether any of them holds the vertex. None when a position is missing.
fn face_count(
    vertex: u32,
    p: DVec3,
    face_ids: &[u32],
    faces: &[[u32; 3]],
    x: &[DVec3],
) -> Option<(u32, bool)> {
    let mut count = 0;
    let mut connected = false;
    for &id in face_ids {
        let f = *faces.get(id as usize)?;
        if f.contains(&vertex) {
            count += 1;
            connected = true;
        } else {
            let c = point_triangle_distance_coeff(p, at(x, f[0])?, at(x, f[1])?, at(x, f[2])?);
            if !strictly_inside(&c.to_array()) {
                count += 1;
            }
        }
    }
    Some((count, connected))
}

/// The mesh elements around the second vertex of a point and point pair.
pub(crate) struct Around<'a> {
    /// The indices into `all_edges` of the edges that contain the vertex.
    pub(crate) edges: &'a [u32],
    /// The indices into `all_faces` of the triangles that contain the vertex.
    pub(crate) faces: &'a [u32],
    /// Every edge of the mesh, as vertex indices.
    pub(crate) all_edges: &'a [[u32; 2]],
    /// Every triangle of the mesh, as vertex indices.
    pub(crate) all_faces: &'a [[u32; 3]],
}

/// Whether the point `vertex` is closer than the reach to the point `other`: the pair (1, -1).
/// `around` holds the edges and triangles that contain `other`. The multiplicity is the number of
/// those edges and triangles that count, by the rule of `point_edge` (an element whose closest point
/// to the vertex is strictly inside it does not count); it is 1 for a point with no edge. None when the gap is not
/// between the offset and the reach, or every element takes the vertex.
pub(crate) fn point_point(
    vertex: u32,
    other: u32,
    around: &Around,
    x: &[DVec3],
    offset_m: f64,
    ghat_m: f64,
) -> Option<ContactPair> {
    let p = at(x, vertex)?;
    let gap = p - at(x, other)?;
    if !within_barrier(gap, offset_m, ghat_m) {
        return None;
    }
    let (count, connected) = if around.edges.is_empty() {
        (1, false)
    } else {
        let mut count = 0;
        let mut connected = false;
        for &id in around.edges {
            let f = *around.all_edges.get(id as usize)?;
            if f.contains(&vertex) {
                count += 1;
                connected = true;
            } else {
                let c = point_edge_distance_coeff(p, at(x, f[0])?, at(x, f[1])?);
                if !strictly_inside(&c.to_array()) {
                    count += 1;
                }
            }
        }
        if !around.faces.is_empty() {
            let (faces, held) = face_count(vertex, p, around.faces, around.all_faces, x)?;
            count += faces;
            connected |= held;
        }
        (count, connected)
    };
    if count == 0 {
        return None;
    }
    Some(ContactPair {
        vertices: [vertex, other, 0, 0],
        count: 2,
        weights: [1.0, -1.0, 0.0, 0.0],
        multiplicity: count as f64,
        friction: !connected,
    })
}

/// Whether the edges `a` and `b` have a vertex in common.
fn edge_has_shared_vert(a: [u32; 2], b: [u32; 2]) -> bool {
    a.iter().any(|v| b.contains(v))
}

/// Whether the edge `edge` is closer than the reach to the edge `other`, both closest points
/// strictly inside: the pair (c0, c1, -c2, -c3) with its multiplicity 1. None when the edges share
/// a vertex or the gap is not between the offset and the reach.
pub(crate) fn edge_edge(
    edge: [u32; 2],
    other: [u32; 2],
    x: &[DVec3],
    offset_m: f64,
    ghat_m: f64,
) -> Option<ContactPair> {
    if edge_has_shared_vert(edge, other) {
        return None;
    }
    let [p0, p1] = [at(x, edge[0])?, at(x, edge[1])?];
    let [q0, q1] = [at(x, other[0])?, at(x, other[1])?];
    let c = edge_edge_distance_coeff(p0, p1, q0, q1);
    if !strictly_inside(&c.to_array()) {
        return None;
    }
    let gap = (p0 * c.x + p1 * c.y) - (q0 * c.z + q1 * c.w);
    if !within_barrier(gap, offset_m, ghat_m) {
        return None;
    }
    Some(ContactPair {
        vertices: [edge[0], edge[1], other[0], other[1]],
        count: 4,
        weights: [c.x, c.y, -c.z, -c.w],
        multiplicity: 1.0,
        friction: true,
    })
}
