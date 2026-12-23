// SPDX-License-Identifier: GPL-3.0-only
//! Cloth-on-cloth contact: the gap of a pair of mesh elements and the rules for which pairs may
//! never touch.
//!
//! Lengths are metres. A pair of elements (point and triangle, point and edge, point and point, or
//! edge and edge) has a gap vector that is a weighted sum of its vertex positions; its length is
//! the distance between the two closest points. Distances follow the open reference solver of
//! Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on
//! Graphics 43, 6). Elements that share a vertex, or that lie within the collision thickness of
//! each other in the flat pattern of one piece, are excluded: they touch in the rest shape. So are
//! elements with vertices linked by the scan of the start positions: cloth that starts closer than
//! the barrier's offset, or crossed, is left out of contact for the life of the contact data.

use std::sync::Mutex;

use glam::{DMat3, DVec3};

mod accd;
pub(crate) mod barrier;
pub(crate) mod cubic;
mod distance;
mod friction;
mod grid;
mod proximity;
mod search;

use crate::linear::BlockMatrix;
use barrier::{compute_edge_gradient, compute_edge_hessian};
use distance::{
    edge_edge_distance_coeff_unclassified, point_edge_distance_coeff_unclassified,
    point_triangle_distance_coeff_unclassified,
};
pub(crate) use friction::PairFriction;
use search::Candidates;

#[cfg(test)]
mod tests;

/// The floor added to the swept check's offset, metres: the check stops pairs short of the
/// barrier's offset plus this floor, so rounding in the distance of nearly parallel edges does not
/// carry a pair to the offset. The reference's swept check has no floor of its own.
pub(crate) const GAP_FLOOR_M: f64 = 1.0e-8;

/// How far past a whole move the swept check looks, in units of the move; a move is then cut to
/// the time of impact over this value. The reference's default `line_search_max_t` is 1.25.
pub(crate) const LOOK_AHEAD: f64 = 1.25;

/// The share of a pair's starting gap above the offset that the swept check leaves,
/// dimensionless. The reference's default `ccd_reduction` is 0.01.
pub(crate) const GAP_REDUCTION: f64 = 0.01;

/// The most advances the swept check makes for one pair. The reference's default
/// `ccd_max_iter` is 4096.
pub(crate) const SWEEP_MAX_ITERATIONS: usize = 4096;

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
    /// Whether the pair has friction: a vertex has none against a vertex or an edge that a mesh
    /// element of its own connects it to.
    pub(crate) friction: bool,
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

/// A pair that feels the barrier in the current Newton iteration, with the stiffness worked out for
/// it in that iteration.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActivePair {
    /// The pair.
    pub(crate) pair: ContactPair,
    /// The stiffness of the barrier, newtons per metre; held while the iteration's line search runs.
    pub(crate) stiffness: f64,
    /// The pair's friction, held with the stiffness: its normal force is the pair's push.
    pub(crate) friction: Option<PairFriction>,
}

impl ActivePair {
    /// The energy of the pair at positions `x` (metres), joules: multiplicity times stiffness
    /// times the cubic energy of the gap above `offset_m`, for a barrier of width `ghat_m`, plus
    /// the friction energy of the gap vector.
    pub(crate) fn energy(&self, x: &[DVec3], offset_m: f64, ghat_m: f64) -> f64 {
        let e = self.pair.gap(x);
        let barrier =
            self.pair.multiplicity * self.stiffness * cubic::energy(e.length() - offset_m, ghat_m);
        barrier + self.friction.as_ref().map_or(0.0, |f| f.energy(e))
    }

    /// Adds the pair's gradient (newtons) to `gradient` and its Hessian (newtons per metre) to
    /// `matrix`, at positions `x` (metres). The gap vector is the weighted sum of the pair's
    /// vertices, so vertex k takes `weights[k]` times the gradient with respect to the gap vector
    /// and the block (k, l) takes `weights[k] * weights[l]` times the Hessian with respect to it.
    /// The barrier's terms are times multiplicity and stiffness; the friction's are not, as its
    /// normal force holds both. A block on the diagonal joins the diagonal and each off-diagonal
    /// pair is added once, for k < l.
    pub(crate) fn add_terms(
        &self,
        x: &[DVec3],
        offset_m: f64,
        ghat_m: f64,
        gradient: &mut [DVec3],
        matrix: &mut BlockMatrix,
    ) {
        let e = self.pair.gap(x);
        let scale = self.pair.multiplicity * self.stiffness;
        let mut slope = compute_edge_gradient(e, offset_m, ghat_m) * scale;
        let mut curve: DMat3 = compute_edge_hessian(e, offset_m, ghat_m) * scale;
        if let Some(friction) = &self.friction {
            slope += friction.gradient(e);
            curve += friction.hessian();
        }
        let count = self.pair.count.min(4);
        for k in 0..count {
            let (vertex, weight) = (self.pair.vertices[k], self.pair.weights[k]);
            gradient[vertex as usize] += weight * slope;
            for l in k..count {
                matrix.add_pair_block(
                    vertex,
                    self.pair.vertices[l],
                    curve * (weight * self.pair.weights[l]),
                );
            }
        }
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
    /// The pairs of vertices whose elements may never touch because they start too close or
    /// crossed: the smaller index first, sorted, without repeats.
    links: Vec<(u32, u32)>,
    /// The candidate pairs of the last search or swept check that had to find them; none before
    /// the first and after the links change.
    candidates: Mutex<Option<Candidates>>,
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
            links: Vec::new(),
            candidates: Mutex::new(None),
        }
    }

    /// The number of linked vertex pairs.
    #[cfg(test)]
    pub(crate) fn link_count(&self) -> usize {
        self.links.len()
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
    /// a vertex, a vertex of one is linked with a vertex of the other, or every vertex of both is
    /// in one piece and the two elements lie closer than `reach_m` in the flat pattern. A pair of
    /// kinds the search does not form (an edge or a triangle against a triangle) is excluded by a
    /// shared or linked vertex only.
    pub(crate) fn excluded(&self, a: &[u32], b: &[u32]) -> bool {
        if a.iter().any(|v| b.contains(v)) {
            return true;
        }
        if a.iter().any(|&u| {
            b.iter()
                .any(|&v| self.links.binary_search(&(u.min(v), u.max(v))).is_ok())
        }) {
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
