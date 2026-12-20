// SPDX-License-Identifier: GPL-3.0-only
//! Cloth-on-cloth contact: the gap of a pair of mesh elements and the rules for which pairs may
//! never touch.
//!
//! Lengths are metres. A pair of elements (point and triangle, point and edge, point and point, or
//! edge and edge) has a gap vector that is a weighted sum of its vertex positions; its length is
//! the distance between the two closest points. Distances follow the open reference solver of
//! Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on
//! Graphics 43, 6). Elements that share a vertex, or that lie within the collision thickness of
//! each other in the flat pattern of one piece, are excluded: they touch in the rest shape.

use glam::DVec3;

mod distance;
mod grid;
mod proximity;
mod search;

use distance::{
    edge_edge_distance_coeff_unclassified, point_edge_distance_coeff_unclassified,
    point_triangle_distance_coeff_unclassified,
};

#[cfg(test)]
mod tests;

/// A pair of elements that may touch. The gap vector is the sum over the first `count` entries of
/// `weights[k]` times the position of `vertices[k]`, with the signs of the pair's kind: point and
/// face (1, -c0, -c1, -c2), point and edge (1, -c0, -c1), point and point (1, -1), edge and edge
/// (c0, c1, -c2, -c3), where c are the closest-point coefficients.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactPair {
    /// The vertex of each weight; only the first `count` entries are used.
    pub(crate) vertices: [u32; 4],
    /// How many leading entries of `vertices` and `weights` are used: 2, 3 or 4.
    pub(crate) count: usize,
    /// The weight of each vertex in the gap vector, dimensionless.
    pub(crate) weights: [f64; 4],
    /// How many identical pairs this one stands for, dimensionless.
    pub(crate) multiplicity: f64,
}

impl ContactPair {
    /// The gap vector of the pair for the vertex positions `x`, metres.
    pub(crate) fn gap(&self, x: &[DVec3]) -> DVec3 {
        let mut gap = DVec3::ZERO;
        for k in 0..self.count.min(4) {
            gap += x[self.vertices[k] as usize] * self.weights[k];
        }
        gap
    }
}

/// The mesh elements, their neighbour lists, the rest shape and the distances of cloth contact.
#[derive(Debug)]
pub(crate) struct ClothContact {
    /// The collision thickness: pairs closer than this feel the barrier, metres.
    reach_m: f64,
    /// The distance at which the barrier starts, metres.
    closest_m: f64,
    /// The triangles, as vertex indices.
    triangles: Vec<[u32; 3]>,
    /// The edges, as vertex indices.
    edges: Vec<[u32; 2]>,
    /// For each vertex, the indices of the edges that contain it, ascending.
    vertex_edges: Vec<Vec<u32>>,
    /// For each vertex, the indices of the triangles that contain it, ascending.
    vertex_triangles: Vec<Vec<u32>>,
    /// For each edge, the indices of the triangles that contain both its ends, ascending.
    edge_triangles: Vec<Vec<u32>>,
    /// The rest position of each vertex: the pattern x and y, with z = 0, metres.
    rest: Vec<DVec3>,
    /// The piece that each vertex belongs to.
    piece_of: Vec<u32>,
}

impl ClothContact {
    /// The contact data for the given elements, with the collision thickness `thickness_m`
    /// (metres) as the reach. The barrier starts at half the thickness. An index past the vertex
    /// count is left out of the neighbour lists.
    pub(crate) fn new(
        triangles: Vec<[u32; 3]>,
        edges: Vec<[u32; 2]>,
        rest: Vec<DVec3>,
        piece_of: Vec<u32>,
        thickness_m: f64,
    ) -> ClothContact {
        let mut vertex_edges = vec![Vec::new(); rest.len()];
        let mut vertex_triangles = vec![Vec::new(); rest.len()];
        for (e, edge) in edges.iter().enumerate() {
            for v in *edge {
                if let Some(list) = vertex_edges.get_mut(v as usize) {
                    list.push(e as u32);
                }
            }
        }
        for (t, triangle) in triangles.iter().enumerate() {
            for v in *triangle {
                if let Some(list) = vertex_triangles.get_mut(v as usize) {
                    list.push(t as u32);
                }
            }
        }
        let edge_triangles = edges
            .iter()
            .map(|edge| {
                let Some(first) = vertex_triangles.get(edge[0] as usize) else {
                    return Vec::new();
                };
                first
                    .iter()
                    .copied()
                    .filter(|&t| triangles[t as usize].contains(&edge[1]))
                    .collect()
            })
            .collect();
        ClothContact {
            reach_m: thickness_m,
            closest_m: thickness_m / 2.0,
            triangles,
            edges,
            vertex_edges,
            vertex_triangles,
            edge_triangles,
            rest,
            piece_of,
        }
    }

    /// The distance below which a pair feels the barrier, metres.
    pub(crate) fn reach_m(&self) -> f64 {
        self.reach_m
    }

    /// The distance at which the barrier starts, metres.
    pub(crate) fn closest_m(&self) -> f64 {
        self.closest_m
    }

    /// The width of the barrier: from `closest_m` to `reach_m`, metres.
    pub(crate) fn barrier_width_m(&self) -> f64 {
        self.reach_m - self.closest_m
    }

    /// Whether the two elements, each given by its 1, 2 or 3 vertices, may never touch: they share
    /// a vertex, or every vertex of both is in one piece and the two elements lie closer than
    /// `reach_m` in the flat pattern. A pair of kinds the search does not form (an edge or a
    /// triangle against a triangle) is excluded by a shared vertex only.
    pub(crate) fn excluded(&self, a: &[u32], b: &[u32]) -> bool {
        if a.iter().any(|v| b.contains(v)) {
            return true;
        }
        let Some(&first) = a.first() else {
            return false;
        };
        let piece = self.piece_of.get(first as usize);
        if piece.is_none()
            || !a
                .iter()
                .chain(b)
                .all(|&v| self.piece_of.get(v as usize) == piece)
        {
            return false;
        }
        self.pattern_distance_m(a, b)
            .is_some_and(|distance| distance < self.reach_m)
    }

    /// The distance between the elements `a` and `b` in the flat pattern, metres; none when a
    /// vertex has no rest position or the kinds are not one the search forms.
    fn pattern_distance_m(&self, a: &[u32], b: &[u32]) -> Option<f64> {
        let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
        let at = |v: u32| self.rest.get(v as usize).copied();
        match (a, b) {
            (&[p], &[q]) => Some(at(p)?.distance(at(q)?)),
            (&[p], &[e0, e1]) => {
                let (p, e0, e1) = (at(p)?, at(e0)?, at(e1)?);
                let c = point_edge_distance_coeff_unclassified(p, e0, e1);
                Some(p.distance(e0 * c.x + e1 * c.y))
            }
            (&[p], &[t0, t1, t2]) => {
                let (p, t0, t1, t2) = (at(p)?, at(t0)?, at(t1)?, at(t2)?);
                let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
                Some(p.distance(t0 * c.x + t1 * c.y + t2 * c.z))
            }
            (&[a0, a1], &[b0, b1]) => {
                let (a0, a1, b0, b1) = (at(a0)?, at(a1)?, at(b0)?, at(b1)?);
                let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
                Some((a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w))
            }
            _ => None,
        }
    }
}
