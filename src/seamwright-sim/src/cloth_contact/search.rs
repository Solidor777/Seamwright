// SPDX-License-Identifier: GPL-3.0-only
//! The search for pairs of mesh elements that lie closer than the collision thickness, the swept
//! check that gives the share of a move keeping every pair farther apart than the barrier's offset,
//! the scan that links the vertices of elements that start within that offset or crossed, and, in
//! test builds, the count of mesh edges that pass through triangles.
//!
//! Each vertex, edge and triangle gets a box grown by half the reach, so two elements whose boxes
//! overlap may lie within the reach of each other. A uniform grid over each kind of box lists the
//! candidates; the pair rules of `proximity` decide. The order of the result is fixed by the
//! element indices alone: each vertex in turn (triangles, edges, then smaller vertices, each by
//! index), then each edge against the edges after it.

use glam::DVec3;

use super::accd::{CcdParams, edge_edge_ccd, point_triangle_ccd};
use super::distance::{
    edge_edge_distance_coeff_unclassified, point_triangle_distance_coeff_unclassified,
};
use super::grid::{Aabb, BoxGrid};
use super::proximity::{Around, edge_edge, point_edge, point_face, point_point};
use super::{
    ClothContact, ContactPair, GAP_FLOOR_M, GAP_REDUCTION, LOOK_AHEAD, SWEEP_MAX_ITERATIONS,
};

#[cfg(test)]
mod tests;

/// The box of the element with the given `vertices`, grown by `margin_m` metres; a box that is not
/// finite when a vertex has no position or a position is not finite.
fn element_box(x: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let points: Vec<DVec3> = vertices
        .iter()
        .filter_map(|&v| x.get(v as usize).copied())
        .collect();
    if points.len() != vertices.len() {
        return Aabb::around(&[], margin_m);
    }
    Aabb::around(&points, margin_m)
}

/// The box of the element with the given `vertices` over its positions at `x` and at `y`, grown
/// by `margin_m` metres; a box that is not finite when a vertex has no position in either.
fn swept_box(x: &[DVec3], y: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let points: Vec<DVec3> = vertices
        .iter()
        .flat_map(|&v| [x.get(v as usize).copied(), y.get(v as usize).copied()])
        .flatten()
        .collect();
    if points.len() != 2 * vertices.len() {
        return Aabb::around(&[], margin_m);
    }
    Aabb::around(&points, margin_m)
}

/// Whether the segment from `a` to `b` passes through the triangle `t` (metres): the segment
/// form of Möller and Trumbore 1997, "Fast, Minimum Storage Ray-Triangle Intersection". A segment
/// parallel to the triangle's plane, or lying in it, does not cross; a point on the triangle's
/// boundary or at an end of the segment counts as a crossing.
fn edge_crosses_triangle(a: DVec3, b: DVec3, t: [DVec3; 3]) -> bool {
    let direction = b - a;
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = direction.cross(e2);
    let det = e1.dot(p);
    // Below this the segment is parallel to the plane up to rounding of the cross product.
    if det.abs() <= f64::EPSILON * e1.length() * e2.length() * direction.length() {
        return false;
    }
    let inverse = 1.0 / det;
    let s = a - t[0];
    let u = s.dot(p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(e1);
    let v = direction.dot(q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    (0.0..=1.0).contains(&(e2.dot(q) * inverse))
}

impl ClothContact {
    /// The share of the move `dx` from the positions `x` (metres, one each per vertex) that keeps
    /// every vertex-triangle and edge-edge pair farther apart than `closest_m`: the smallest time
    /// of impact of the swept check over the candidate pairs, over `LOOK_AHEAD`, at most 1.0.
    /// Exactly 1.0 when no candidate limits the move; 0.0 when a pair already lies within
    /// `closest_m` or an input is not finite.
    ///
    /// Candidates are the pairs the pair rules do not exclude whose boxes, around the positions at
    /// `x` and at `x + LOOK_AHEAD dx` and grown by `closest_m + GAP_FLOOR_M`, overlap; they are
    /// visited in the order of `find_pairs`. A pair stops at `closest_m + GAP_FLOOR_M`, or at
    /// `closest_m` when it starts within the floor. Capping a Newton move by a swept check follows
    /// Li et al. 2020, "Incremental Potential Contact".
    pub(crate) fn sweep_fraction(&self, x: &[DVec3], dx: &[DVec3]) -> f64 {
        if x.iter().chain(dx).any(|p| !p.is_finite()) {
            return 0.0;
        }
        let closest_m = self.closest_m();
        let margin_m = closest_m + GAP_FLOOR_M;
        let ahead: Vec<DVec3> = x
            .iter()
            .zip(dx)
            .map(|(p, d)| *p + LOOK_AHEAD * *d)
            .collect();
        let next: Vec<DVec3> = x.iter().zip(dx).map(|(p, d)| *p + *d).collect();
        let vertex_boxes: Vec<Aabb> = (0..x.len() as u32)
            .map(|v| swept_box(x, &ahead, &[v], margin_m))
            .collect();
        let edge_boxes: Vec<Aabb> = self
            .edges
            .iter()
            .map(|e| swept_box(x, &ahead, e, margin_m))
            .collect();
        let triangle_boxes: Vec<Aabb> = self
            .triangles
            .iter()
            .map(|t| swept_box(x, &ahead, t, margin_m))
            .collect();
        let edge_grid = BoxGrid::new(&edge_boxes);
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let params = CcdParams {
            line_search_max_t: LOOK_AHEAD,
            ccd_reduction: GAP_REDUCTION,
            ccd_max_iter: SWEEP_MAX_ITERATIONS,
        };
        // The offset of a pair at distance `d0`, or none when it already lies within `closest_m`.
        let offset_of = |d0: f64| {
            if d0 <= closest_m {
                None
            } else if d0 <= margin_m {
                Some(closest_m)
            } else {
                Some(margin_m)
            }
        };
        // A finite swept box means every vertex of the element has a position in `x`, `ahead`
        // and `next`, so the indexing below cannot go out of range.
        let mut toi = LOOK_AHEAD;
        let mut candidates = Vec::new();
        for (v, query) in vertex_boxes.iter().enumerate() {
            triangle_grid.overlapping(query, &triangle_boxes, &mut candidates);
            for &t in &candidates {
                let triangle = self.triangles[t as usize];
                if self.excluded(&[v as u32], &triangle) {
                    continue;
                }
                let p = x[v];
                let [t0, t1, t2] = triangle.map(|i| x[i as usize]);
                let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
                let Some(offset_m) = offset_of(p.distance(t0 * c.x + t1 * c.y + t2 * c.z)) else {
                    return 0.0;
                };
                toi = toi.min(point_triangle_ccd(
                    [p, next[v]],
                    [t0, t1, t2],
                    triangle.map(|i| next[i as usize]),
                    offset_m,
                    &params,
                ));
            }
        }
        for (e, query) in edge_boxes.iter().enumerate() {
            let edge = self.edges[e];
            edge_grid.overlapping(query, &edge_boxes, &mut candidates);
            for &u in candidates.iter().skip_while(|&&u| (u as usize) <= e) {
                let other = self.edges[u as usize];
                if self.excluded(&edge, &other) {
                    continue;
                }
                let ends = [edge[0], edge[1], other[0], other[1]];
                let [a0, a1, b0, b1] = ends.map(|i| x[i as usize]);
                let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
                let Some(offset_m) = offset_of((a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w))
                else {
                    return 0.0;
                };
                toi = toi.min(edge_edge_ccd(
                    [a0, a1, b0, b1],
                    ends.map(|i| next[i as usize]),
                    offset_m,
                    &params,
                ));
            }
        }
        (toi / LOOK_AHEAD).min(1.0)
    }

    /// Links, for the life of the contact data, the vertices of every pair of elements that
    /// starts too close or crossed at the positions `x` (metres, one per vertex): each
    /// vertex-triangle and edge-edge pair within `closest_m`, for which `sweep_fraction` allows
    /// no move, and each edge with a triangle it passes through. Pairs the pair rules exclude
    /// are passed over. Linking joins every vertex of one element with every vertex of the other.
    pub(crate) fn scan_start(&mut self, x: &[DVec3]) {
        let closest_m = self.closest_m();
        let vertex_boxes: Vec<Aabb> = (0..x.len() as u32)
            .map(|v| element_box(x, &[v], closest_m))
            .collect();
        let edge_boxes: Vec<Aabb> = self
            .edges
            .iter()
            .map(|e| element_box(x, e, closest_m))
            .collect();
        let triangle_boxes: Vec<Aabb> = self
            .triangles
            .iter()
            .map(|t| element_box(x, t, closest_m))
            .collect();
        let edge_grid = BoxGrid::new(&edge_boxes);
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let mut links = Vec::new();
        let mut link = |a: &[u32], b: &[u32]| {
            for &u in a {
                links.extend(b.iter().map(|&v| (u.min(v), u.max(v))));
            }
        };
        let mut candidates = Vec::new();
        // A finite box means every vertex of the element has a position in `x`.
        for (v, query) in vertex_boxes.iter().enumerate() {
            triangle_grid.overlapping(query, &triangle_boxes, &mut candidates);
            for &t in &candidates {
                let triangle = self.triangles[t as usize];
                if self.excluded(&[v as u32], &triangle) {
                    continue;
                }
                let p = x[v];
                let [t0, t1, t2] = triangle.map(|i| x[i as usize]);
                let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
                if p.distance(t0 * c.x + t1 * c.y + t2 * c.z) <= closest_m {
                    link(&[v as u32], &triangle);
                }
            }
        }
        for (e, query) in edge_boxes.iter().enumerate() {
            let edge = self.edges[e];
            edge_grid.overlapping(query, &edge_boxes, &mut candidates);
            for &u in candidates.iter().skip_while(|&&u| (u as usize) <= e) {
                let other = self.edges[u as usize];
                if self.excluded(&edge, &other) {
                    continue;
                }
                let [a0, a1, b0, b1] =
                    [edge[0], edge[1], other[0], other[1]].map(|i| x[i as usize]);
                let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
                if (a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w) <= closest_m {
                    link(&edge, &other);
                }
            }
        }
        self.visit_crossings(x, |edge, triangle| link(&edge, &triangle));
        links.sort_unstable();
        links.dedup();
        self.links = links;
    }

    /// Calls `visit` with each (edge, triangle) element pair at the positions `x` (metres) that
    /// the pair rules do not exclude and where the edge's segment passes through the triangle, by
    /// `edge_crosses_triangle`, in index order.
    fn visit_crossings(&self, x: &[DVec3], mut visit: impl FnMut([u32; 2], [u32; 3])) {
        let edge_boxes: Vec<Aabb> = self.edges.iter().map(|e| element_box(x, e, 0.0)).collect();
        let triangle_boxes: Vec<Aabb> = self
            .triangles
            .iter()
            .map(|t| element_box(x, t, 0.0))
            .collect();
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let mut candidates = Vec::new();
        for (e, query) in edge_boxes.iter().enumerate() {
            let edge = self.edges[e];
            triangle_grid.overlapping(query, &triangle_boxes, &mut candidates);
            for &t in &candidates {
                let triangle = self.triangles[t as usize];
                let corners = triangle.map(|v| x[v as usize]);
                if edge_crosses_triangle(x[edge[0] as usize], x[edge[1] as usize], corners)
                    && !self.excluded(&edge, &triangle)
                {
                    visit(edge, triangle);
                }
            }
        }
    }

    /// The number of (edge, triangle) element pairs `visit_crossings` finds at the positions `x`
    /// (metres).
    #[cfg(test)]
    pub(crate) fn crossing_count(&self, x: &[DVec3]) -> usize {
        let mut count = 0;
        self.visit_crossings(x, |_, _| count += 1);
        count
    }

    /// The pairs of elements that lie closer than the reach at the positions `x` (metres, one per
    /// vertex), in a fixed order. A pair is tested only when the pair rules of the contact data do
    /// not exclude it; an element with a position that is not finite forms no pair.
    pub(crate) fn find_pairs(&self, x: &[DVec3]) -> Vec<ContactPair> {
        let margin_m = self.reach_m() / 2.0;
        let (offset_m, width_m) = (self.closest_m(), self.barrier_width_m());
        let vertex_boxes: Vec<Aabb> = (0..x.len() as u32)
            .map(|v| element_box(x, &[v], margin_m))
            .collect();
        let edge_boxes: Vec<Aabb> = self
            .edges
            .iter()
            .map(|e| element_box(x, e, margin_m))
            .collect();
        let triangle_boxes: Vec<Aabb> = self
            .triangles
            .iter()
            .map(|t| element_box(x, t, margin_m))
            .collect();
        let vertex_grid = BoxGrid::new(&vertex_boxes);
        let edge_grid = BoxGrid::new(&edge_boxes);
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let none: &[u32] = &[];
        let mut pairs = Vec::new();
        let mut candidates = Vec::new();
        for (v, query) in vertex_boxes.iter().enumerate() {
            let v = v as u32;
            triangle_grid.overlapping(query, &triangle_boxes, &mut candidates);
            for &t in &candidates {
                let triangle = self.triangles[t as usize];
                if !self.excluded(&[v], &triangle) {
                    pairs.extend(point_face(v, triangle, x, offset_m, width_m));
                }
            }
            edge_grid.overlapping(query, &edge_boxes, &mut candidates);
            for &e in &candidates {
                let edge = self.edges[e as usize];
                if !self.excluded(&[v], &edge) {
                    pairs.extend(point_edge(
                        v,
                        edge,
                        &self.edge_triangles[e as usize],
                        &self.triangles,
                        x,
                        offset_m,
                        width_m,
                    ));
                }
            }
            vertex_grid.overlapping(query, &vertex_boxes, &mut candidates);
            for &u in candidates.iter().take_while(|&&u| u < v) {
                if !self.excluded(&[v], &[u]) {
                    let around = Around {
                        edges: self.vertex_edges.get(u as usize).map_or(none, |l| l),
                        faces: self.vertex_triangles.get(u as usize).map_or(none, |l| l),
                        all_edges: &self.edges,
                        all_faces: &self.triangles,
                    };
                    pairs.extend(point_point(v, u, &around, x, offset_m, width_m));
                }
            }
        }
        for (e, query) in edge_boxes.iter().enumerate() {
            let edge = self.edges[e];
            edge_grid.overlapping(query, &edge_boxes, &mut candidates);
            for &u in candidates.iter().skip_while(|&&u| (u as usize) <= e) {
                let other = self.edges[u as usize];
                if !self.excluded(&edge, &other) {
                    pairs.extend(edge_edge(edge, other, x, offset_m, width_m));
                }
            }
        }
        pairs
    }
}
