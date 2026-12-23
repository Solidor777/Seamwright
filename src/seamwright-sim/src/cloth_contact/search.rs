// SPDX-License-Identifier: GPL-3.0-only
//! The search for pairs of mesh elements that lie closer than the collision thickness, the swept
//! check that gives the share of a move keeping every pair farther apart than the barrier's offset,
//! the scan that links the vertices of elements that start within that offset or crossed, and, in
//! test builds, the count of mesh edges that pass through triangles.
//!
//! Each vertex, edge and triangle gets a box grown by half the reach, so two elements whose boxes
//! overlap may lie within the reach of each other. The pairs to test come from a candidate set
//! that the search and the swept check share: the pairs the pair rules do not exclude whose boxes,
//! grown by a skin, overlap, found by a uniform grid over each kind of box (the neighbour list of
//! Verlet 1967, "Computer Experiments on Classical Fluids"). It serves until a box leaves its
//! grown box, so a call gives the same result with any set at hand. The pair rules of
//! `proximity` decide. The order of the result is fixed by the
//! element indices alone: each vertex in turn (triangles, edges, then smaller vertices, each by
//! index), then each edge against the edges after it.

use std::ops::Range;
use std::sync::{MutexGuard, PoisonError};

use glam::DVec3;
use rayon::prelude::*;

use super::accd::{CcdParams, edge_edge_ccd, point_triangle_ccd};
use super::distance::{
    edge_edge_distance_coeff_unclassified, point_triangle_distance_coeff_unclassified,
};
use super::grid::{Aabb, BoxGrid};
use super::proximity::{Around, edge_edge, point_edge, point_face, point_point};
use crate::prof::SIM;

use super::{
    ClothContact, ContactPair, GAP_FLOOR_M, GAP_REDUCTION, LOOK_AHEAD, SWEEP_MAX_ITERATIONS,
};

#[cfg(test)]
mod tests;

/// The box of the element with the given `vertices` (at most 3), grown by `margin_m` metres; a box
/// that is not finite when a vertex has no position or a position is not finite.
fn element_box(x: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let mut points = [DVec3::NAN; 3];
    for (point, &v) in points.iter_mut().zip(vertices) {
        *point = x.get(v as usize).copied().unwrap_or(DVec3::NAN);
    }
    Aabb::around(&points[..vertices.len().min(3)], margin_m)
}

/// The box of the element with the given `vertices` (at most 3) over its positions at `x` and at
/// `y`, grown by `margin_m` metres; a box that is not finite when a vertex has no position in
/// either.
fn swept_box(x: &[DVec3], y: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let mut points = [DVec3::NAN; 6];
    for (pair, &v) in points.as_chunks_mut::<2>().0.iter_mut().zip(vertices) {
        pair[0] = x.get(v as usize).copied().unwrap_or(DVec3::NAN);
        pair[1] = y.get(v as usize).copied().unwrap_or(DVec3::NAN);
    }
    Aabb::around(&points[..2 * vertices.len().min(3)], margin_m)
}

/// The elements one task takes of a loop over a candidate set, and of the loop that builds one,
/// where each element costs far more. A loop is split only while half of it holds this many, so a
/// small scene stays on the calling thread: handing work to the pool costs more than a small loop
/// saves. Chosen from profiles of drapes of about 800 and 6,000 vertices.
const ELEMENTS_PER_TASK: usize = 2048;
/// The elements one task takes of the loop that builds a candidate set.
const BUILD_ELEMENTS_PER_TASK: usize = 128;

/// How far a candidate set reaches past the boxes it is built from, on every side, metres: the
/// skin of the neighbour list of Verlet 1967, "Computer Experiments on Classical Fluids". A wider
/// skin keeps a set in use over a longer move and puts more pairs in it.
const CANDIDATE_SKIN_M: f64 = 5.0e-3;

/// How far inside its reach box a box must lie, metres: above the rounding of the shift that
/// `Candidates::covers` takes off it.
const COVER_GUARD_M: f64 = 1.0e-9;

/// The results of `run` over runs of `per_task` indices that make up `0..count`, in index order.
/// The runs are tasks on `rayon`'s pool; a count under twice `per_task` is one run on the calling
/// thread.
fn in_tasks<R: Send>(
    count: usize,
    per_task: usize,
    run: impl Fn(Range<usize>) -> R + Sync,
) -> Vec<R> {
    if count < 2 * per_task {
        return vec![run(0..count)];
    }
    (0..count.div_ceil(per_task))
        .into_par_iter()
        .map(|task| {
            let start = task * per_task;
            run(start..count.min(start + per_task))
        })
        .collect()
}

/// One box for each vertex, edge and triangle.
#[derive(Debug)]
struct Boxes {
    /// The box of each vertex.
    vertices: Vec<Aabb>,
    /// The box of each edge.
    edges: Vec<Aabb>,
    /// The box of each triangle.
    triangles: Vec<Aabb>,
}

/// Lists of element indices, one list for each of a run of elements, in one allocation.
#[derive(Debug, Default)]
struct Rows {
    /// Where each list ends in `items`.
    ends: Vec<usize>,
    /// The lists, one after another.
    items: Vec<u32>,
}

impl Rows {
    /// Appends a list of the indices of `items`.
    fn push(&mut self, items: impl Iterator<Item = u32>) {
        self.items.extend(items);
        self.ends.push(self.items.len());
    }

    /// The list at `index`; empty past the last list.
    fn row(&self, index: usize) -> &[u32] {
        let start = index.checked_sub(1).and_then(|i| self.ends.get(i));
        let start = start.copied().unwrap_or(0);
        let end = self.ends.get(index).copied().unwrap_or(start);
        &self.items[start..end]
    }

    /// The lists of `parts`, in order.
    fn join(parts: impl Iterator<Item = Rows>) -> Rows {
        let mut all = Rows::default();
        for part in parts {
            let offset = all.items.len();
            all.ends.extend(part.ends.iter().map(|end| offset + end));
            all.items.extend(part.items);
        }
        all
    }
}

/// The pairs the pair rules do not exclude whose reach boxes overlap, as ascending lists. It holds
/// every such pair of any boxes that lie inside the reach boxes, after one shift common to all, so
/// the pair search and the swept check read it until a box leaves its reach box.
#[derive(Debug)]
pub(super) struct Candidates {
    /// The boxes the set is built from, grown by `CANDIDATE_SKIN_M`.
    reach: Boxes,
    /// For each vertex, triangles.
    vertex_triangles: Rows,
    /// For each vertex, edges.
    vertex_edges: Rows,
    /// For each vertex, smaller vertices.
    vertex_vertices: Rows,
    /// For each edge, edges after it.
    edge_edges: Rows,
}

impl Candidates {
    /// Whether every finite box of `boxes`, moved back by one shift, lies inside its reach box.
    /// The shift is the middle of the range of the moves of the vertex boxes' centres, so cloth
    /// that moves as a whole stays covered.
    fn covers(&self, boxes: &Boxes) -> bool {
        let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for (b, r) in boxes.vertices.iter().zip(&self.reach.vertices) {
            if b.is_finite() && r.is_finite() {
                let moved = (b.min + b.max - r.min - r.max) * 0.5;
                (low, high) = (low.min(moved), high.max(moved));
            }
        }
        let shift = if low.cmple(high).all() {
            (low + high) * 0.5
        } else {
            DVec3::ZERO
        };
        let inside = |boxes: &[Aabb], reach: &[Aabb]| {
            boxes.len() == reach.len()
                && boxes.iter().zip(reach).all(|(b, r)| {
                    !b.is_finite()
                        || (r.is_finite()
                            && (b.min - shift).cmpge(r.min + COVER_GUARD_M).all()
                            && (b.max - shift).cmple(r.max - COVER_GUARD_M).all())
                })
        };
        inside(&boxes.vertices, &self.reach.vertices)
            && inside(&boxes.edges, &self.reach.edges)
            && inside(&boxes.triangles, &self.reach.triangles)
    }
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
    /// The candidate set for `boxes`: the one at hand while it covers them, else a new one.
    fn candidates(&self, boxes: &Boxes) -> MutexGuard<'_, Option<Candidates>> {
        let mut set = self
            .candidates
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !set.as_ref().is_some_and(|set| set.covers(boxes)) {
            *set = Some(self.build_candidates(boxes));
        }
        set
    }

    /// The candidate set built from `boxes`.
    fn build_candidates(&self, boxes: &Boxes) -> Candidates {
        seamwright_prof::scope!(SIM, "contact.candidates");
        let grown = |boxes: &[Aabb]| -> Vec<Aabb> {
            boxes
                .iter()
                .map(|b| Aabb {
                    min: b.min - DVec3::splat(CANDIDATE_SKIN_M),
                    max: b.max + DVec3::splat(CANDIDATE_SKIN_M),
                })
                .collect()
        };
        let reach = Boxes {
            vertices: grown(&boxes.vertices),
            edges: grown(&boxes.edges),
            triangles: grown(&boxes.triangles),
        };
        let vertex_grid = BoxGrid::new(&reach.vertices);
        let edge_grid = BoxGrid::new(&reach.edges);
        let triangle_grid = BoxGrid::new(&reach.triangles);
        let by_vertex = in_tasks(reach.vertices.len(), BUILD_ELEMENTS_PER_TASK, |vertices| {
            let mut found = Vec::new();
            let mut rows = [Rows::default(), Rows::default(), Rows::default()];
            for v in vertices {
                let query = &reach.vertices[v];
                let v = v as u32;
                triangle_grid.overlapping(query, &reach.triangles, &mut found);
                rows[0].push(
                    found
                        .iter()
                        .copied()
                        .filter(|&t| !self.excluded(&[v], &self.triangles[t as usize])),
                );
                edge_grid.overlapping(query, &reach.edges, &mut found);
                rows[1].push(
                    found
                        .iter()
                        .copied()
                        .filter(|&e| !self.excluded(&[v], &self.edges[e as usize])),
                );
                vertex_grid.overlapping(query, &reach.vertices, &mut found);
                rows[2].push(
                    found
                        .iter()
                        .copied()
                        .take_while(|&u| u < v)
                        .filter(|&u| !self.excluded(&[v], &[u])),
                );
            }
            rows
        });
        let by_edge =
            in_tasks(self.edges.len(), BUILD_ELEMENTS_PER_TASK, |edges| {
                let mut found = Vec::new();
                let mut rows = Rows::default();
                for e in edges {
                    let edge = self.edges[e];
                    edge_grid.overlapping(&reach.edges[e], &reach.edges, &mut found);
                    rows.push(found.iter().copied().filter(|&u| {
                        u as usize > e && !self.excluded(&edge, &self.edges[u as usize])
                    }));
                }
                rows
            });
        let mut rows: [Vec<Rows>; 3] = Default::default();
        for task in by_vertex {
            for (all, part) in rows.iter_mut().zip(task) {
                all.push(part);
            }
        }
        let [triangles, edges, vertices] = rows.map(|parts| Rows::join(parts.into_iter()));
        Candidates {
            reach,
            vertex_triangles: triangles,
            vertex_edges: edges,
            vertex_vertices: vertices,
            edge_edges: Rows::join(by_edge.into_iter()),
        }
    }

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
        let boxes = Boxes {
            vertices: (0..x.len() as u32)
                .map(|v| swept_box(x, &ahead, &[v], margin_m))
                .collect(),
            edges: self
                .edges
                .iter()
                .map(|e| swept_box(x, &ahead, e, margin_m))
                .collect(),
            triangles: self
                .triangles
                .iter()
                .map(|t| swept_box(x, &ahead, t, margin_m))
                .collect(),
        };
        let set = self.candidates(&boxes);
        let Some(set) = set.as_ref() else {
            return 0.0;
        };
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
        // and `next`, so the indexing below cannot go out of range. A task gives the smallest
        // time of impact of its pairs, or none when a pair lies within `closest_m`.
        let from_vertices = in_tasks(x.len(), ELEMENTS_PER_TASK, |vertices| {
            let mut toi = LOOK_AHEAD;
            for v in vertices {
                let query = &boxes.vertices[v];
                for &t in set.vertex_triangles.row(v) {
                    if !query.overlaps(&boxes.triangles[t as usize]) {
                        continue;
                    }
                    let triangle = self.triangles[t as usize];
                    let p = x[v];
                    let [t0, t1, t2] = triangle.map(|i| x[i as usize]);
                    let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
                    let offset_m = offset_of(p.distance(t0 * c.x + t1 * c.y + t2 * c.z))?;
                    toi = toi.min(point_triangle_ccd(
                        [p, next[v]],
                        [t0, t1, t2],
                        triangle.map(|i| next[i as usize]),
                        offset_m,
                        &params,
                    ));
                }
            }
            Some(toi)
        });
        let from_edges = in_tasks(self.edges.len(), ELEMENTS_PER_TASK, |edges| {
            let mut toi = LOOK_AHEAD;
            for e in edges {
                let edge = self.edges[e];
                for &u in set.edge_edges.row(e) {
                    if !boxes.edges[e].overlaps(&boxes.edges[u as usize]) {
                        continue;
                    }
                    let other = self.edges[u as usize];
                    let ends = [edge[0], edge[1], other[0], other[1]];
                    let [a0, a1, b0, b1] = ends.map(|i| x[i as usize]);
                    let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
                    let distance = (a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w);
                    let offset_m = offset_of(distance)?;
                    toi = toi.min(edge_edge_ccd(
                        [a0, a1, b0, b1],
                        ends.map(|i| next[i as usize]),
                        offset_m,
                        &params,
                    ));
                }
            }
            Some(toi)
        });
        let toi = from_vertices
            .into_iter()
            .chain(from_edges)
            .try_fold(LOOK_AHEAD, |smallest, task| Some(smallest.min(task?)));
        toi.map_or(0.0, |toi| (toi / LOOK_AHEAD).min(1.0))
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
        self.candidates = Default::default();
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
        let boxes = Boxes {
            vertices: (0..x.len() as u32)
                .map(|v| element_box(x, &[v], margin_m))
                .collect(),
            edges: self
                .edges
                .iter()
                .map(|e| element_box(x, e, margin_m))
                .collect(),
            triangles: self
                .triangles
                .iter()
                .map(|t| element_box(x, t, margin_m))
                .collect(),
        };
        let set = self.candidates(&boxes);
        let Some(set) = set.as_ref() else {
            return Vec::new();
        };
        let none: &[u32] = &[];
        let from_vertices = in_tasks(x.len(), ELEMENTS_PER_TASK, |vertices| {
            let mut pairs = Vec::new();
            for i in vertices {
                let query = &boxes.vertices[i];
                let v = i as u32;
                for &t in set.vertex_triangles.row(i) {
                    if query.overlaps(&boxes.triangles[t as usize]) {
                        let triangle = self.triangles[t as usize];
                        pairs.extend(point_face(v, triangle, x, offset_m, width_m));
                    }
                }
                for &e in set.vertex_edges.row(i) {
                    if query.overlaps(&boxes.edges[e as usize]) {
                        pairs.extend(point_edge(
                            v,
                            self.edges[e as usize],
                            &self.edge_triangles[e as usize],
                            &self.triangles,
                            x,
                            offset_m,
                            width_m,
                        ));
                    }
                }
                for &u in set.vertex_vertices.row(i) {
                    if query.overlaps(&boxes.vertices[u as usize]) {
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
            pairs
        });
        let from_edges = in_tasks(self.edges.len(), ELEMENTS_PER_TASK, |edges| {
            let mut pairs = Vec::new();
            for e in edges {
                let edge = self.edges[e];
                for &u in set.edge_edges.row(e) {
                    if boxes.edges[e].overlaps(&boxes.edges[u as usize]) {
                        let other = self.edges[u as usize];
                        pairs.extend(edge_edge(edge, other, x, offset_m, width_m));
                    }
                }
            }
            pairs
        });
        from_vertices
            .into_iter()
            .chain(from_edges)
            .flatten()
            .collect()
    }
}
