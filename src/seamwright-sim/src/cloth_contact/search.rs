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
use std::sync::PoisonError;

use glam::DVec3;
use rayon::prelude::*;

use super::accd::{
    CcdParams, edge_edge_ccd, edge_edge_squared_dist, point_triangle_ccd,
    point_triangle_squared_dist,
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
/// that is not finite when a position is not finite.
pub(super) fn element_box(x: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let mut points = [DVec3::ZERO; 3];
    for (point, &v) in points.iter_mut().zip(vertices) {
        *point = x[v as usize];
    }
    Aabb::around(&points[..vertices.len()], margin_m)
}

/// The box of the element with the given `vertices` (at most 3) over its positions at `x` and at
/// `y`, grown by `margin_m` metres; a box that is not finite when a position is not finite.
pub(super) fn swept_box(x: &[DVec3], y: &[DVec3], vertices: &[u32], margin_m: f64) -> Aabb {
    let mut points = [DVec3::ZERO; 6];
    for (pair, &v) in points.as_chunks_mut::<2>().0.iter_mut().zip(vertices) {
        pair[0] = x[v as usize];
        pair[1] = y[v as usize];
    }
    Aabb::around(&points[..2 * vertices.len()], margin_m)
}

/// The elements one task takes of a loop over a candidate set, and of the loop that builds one,
/// where each element costs far more. A loop is split only while half of it holds this many, so a
/// small scene stays on the calling thread: handing work to the pool costs more than a small loop
/// saves. Chosen from profiles of drapes of about 800 and 6,000 vertices.
const ELEMENTS_PER_TASK: usize = 2048;
/// The elements one task takes of the loop that builds a candidate set.
pub(super) const BUILD_ELEMENTS_PER_TASK: usize = 128;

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
pub(super) fn in_tasks<R: Send>(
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

/// How much nearer than it starts a listed pair may come once it is at the gap floor, metres:
/// above what rounding does to a 64-bit distance with coordinates of a few metres (one unit in
/// the last place of 3 m is 4.4e-16 m).
const SWEEP_ROUNDING_M: f64 = 1.0e-14;

/// The settings of the swept check.
const SWEEP_PARAMS: CcdParams = CcdParams {
    line_search_max_t: LOOK_AHEAD,
    ccd_reduction: GAP_REDUCTION,
    ccd_max_iter: SWEEP_MAX_ITERATIONS,
};

/// One box for each vertex, edge and triangle.
#[derive(Debug)]
pub(super) struct Boxes {
    /// The box of each vertex.
    vertices: Vec<Aabb>,
    /// The box of each edge.
    edges: Vec<Aabb>,
    /// The box of each triangle.
    triangles: Vec<Aabb>,
}

impl Boxes {
    /// The largest side of any finite box, metres.
    pub(super) fn largest_side(&self) -> f64 {
        [&self.vertices, &self.edges, &self.triangles]
            .into_iter()
            .flatten()
            .filter(|b| b.is_finite())
            .fold(0.0, |largest, b| largest.max((b.max - b.min).max_element()))
    }
}

/// Lists of element indices, one list for each of a run of elements, in one allocation.
#[derive(Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
pub(super) struct Rows {
    /// Where each list ends in `items`.
    pub(super) ends: Vec<usize>,
    /// The lists, one after another.
    pub(super) items: Vec<u32>,
}

impl Rows {
    /// Appends a list of the indices of `items`.
    pub(super) fn push(&mut self, items: impl Iterator<Item = u32>) {
        self.items.extend(items);
        self.ends.push(self.items.len());
    }

    /// The list at `index`.
    fn row(&self, index: usize) -> &[u32] {
        let start = index.checked_sub(1).map_or(0, |i| self.ends[i]);
        &self.items[start..self.ends[index]]
    }

    /// The lists of `parts`, in order.
    pub(super) fn join(parts: impl Iterator<Item = Rows>) -> Rows {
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
    /// The pairs of the set.
    lists: NearLists,
}

/// Ascending lists of the elements to test against each vertex or edge.
#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(super) struct NearLists {
    /// For each vertex, triangles.
    pub(super) vertex_triangles: Rows,
    /// For each vertex, edges.
    pub(super) vertex_edges: Rows,
    /// For each vertex, smaller vertices.
    pub(super) vertex_vertices: Rows,
    /// For each edge, edges after it.
    pub(super) edge_edges: Rows,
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
            boxes.iter().zip(reach).all(|(b, r)| {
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
    /// The boxes of `vertex_count` vertices, of every edge and of every triangle, each as
    /// `box_of` gives it for the element's vertices.
    pub(super) fn boxes(&self, vertex_count: usize, box_of: impl Fn(&[u32]) -> Aabb) -> Boxes {
        Boxes {
            vertices: (0..vertex_count as u32).map(|v| box_of(&[v])).collect(),
            edges: self.edges.iter().map(|e| box_of(e)).collect(),
            triangles: self.triangles.iter().map(|t| box_of(t)).collect(),
        }
    }

    /// What `read` gives for the candidate set for `boxes`: the one at hand while it covers them,
    /// else a new one, which is kept.
    fn with_candidates<R>(&self, boxes: &Boxes, read: impl FnOnce(&Candidates) -> R) -> R {
        let mut slot = self
            .candidates
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let set = match slot.take() {
            Some(set) if set.covers(boxes) => set,
            _ => self.build_candidates(boxes),
        };
        read(slot.insert(set))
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
            lists: NearLists {
                vertex_triangles: triangles,
                vertex_edges: edges,
                vertex_vertices: vertices,
                edge_edges: Rows::join(by_edge.into_iter()),
            },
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
        let boxes = self.boxes(x.len(), |element| swept_box(x, &ahead, element, margin_m));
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
        // A task gives the smallest time of impact of its pairs, or none when a pair lies within
        // `closest_m`.
        let sweep = |set: &Candidates| {
            let from_vertices = in_tasks(x.len(), ELEMENTS_PER_TASK, |vertices| {
                let mut toi = LOOK_AHEAD;
                for v in vertices {
                    let query = &boxes.vertices[v];
                    for &t in set.lists.vertex_triangles.row(v) {
                        if !query.overlaps(&boxes.triangles[t as usize]) {
                            continue;
                        }
                        toi = toi.min(self.vertex_triangle_toi(x, &next, v, t, offset_of)?);
                    }
                }
                Some(toi)
            });
            let from_edges = in_tasks(self.edges.len(), ELEMENTS_PER_TASK, |edges| {
                let mut toi = LOOK_AHEAD;
                for e in edges {
                    for &u in set.lists.edge_edges.row(e) {
                        if !boxes.edges[e].overlaps(&boxes.edges[u as usize]) {
                            continue;
                        }
                        toi = toi.min(self.edge_edge_toi(x, &next, e, u, offset_of)?);
                    }
                }
                Some(toi)
            });
            from_vertices
                .into_iter()
                .chain(from_edges)
                .try_fold(LOOK_AHEAD, |smallest, task| Some(smallest.min(task?)))
        };
        let toi = self.with_candidates(&boxes, sweep);
        toi.map_or(0.0, |toi| (toi / LOOK_AHEAD).min(1.0))
    }

    /// The smallest time of impact, in units of the move and at most `LOOK_AHEAD`, of the listed
    /// pairs, in 64-bit; none when one of them already lies within `closest_m`. A pair stops no
    /// nearer than `closest_m + GAP_FLOOR_M`; one that starts less than `SWEEP_ROUNDING_M` above
    /// that level or below it stops no more than `SWEEP_ROUNDING_M` nearer than it starts, and
    /// never at `closest_m`. So every pair above `closest_m` starts with a gap above its offset
    /// that 64-bit numbers resolve, or with its whole gap above `closest_m`.
    ///
    /// A pair is its kind (bits 30 and 31: 0 vertex and triangle, 3 edge and edge) with the first
    /// element, then the second element. The positions `x` and moves `dx` (metres) are finite.
    pub(super) fn listed_toi(&self, x: &[DVec3], dx: &[DVec3], pairs: &[[u32; 2]]) -> Option<f64> {
        let next: Vec<DVec3> = x.iter().zip(dx).map(|(p, d)| *p + *d).collect();
        let closest_m = self.closest_m();
        let offset_of = |d0: f64| {
            (d0 > closest_m)
                .then(|| (d0 - SWEEP_ROUNDING_M).clamp(closest_m, closest_m + GAP_FLOOR_M))
        };
        let tasks = in_tasks(pairs.len(), ELEMENTS_PER_TASK, |range| {
            let mut toi = LOOK_AHEAD;
            for &[first, other] in &pairs[range] {
                let element = (first & 0x3fff_ffff) as usize;
                toi = toi.min(match first >> 30 {
                    0 => self.vertex_triangle_toi(x, &next, element, other, offset_of)?,
                    _ => self.edge_edge_toi(x, &next, element, other, offset_of)?,
                });
            }
            Some(toi)
        });
        tasks
            .into_iter()
            .try_fold(LOOK_AHEAD, |smallest, task| Some(smallest.min(task?)))
    }

    /// The time of impact of vertex `v` and triangle `t` moving from `x` to `next` (metres), in
    /// units of the move, with the offset that `offset_of` gives for their starting distance
    /// (metres); none when it gives none.
    fn vertex_triangle_toi(
        &self,
        x: &[DVec3],
        next: &[DVec3],
        v: usize,
        t: u32,
        offset_of: impl Fn(f64) -> Option<f64>,
    ) -> Option<f64> {
        let triangle = self.triangles[t as usize];
        let p = x[v];
        let [t0, t1, t2] = triangle.map(|i| x[i as usize]);
        let distance = point_triangle_squared_dist(&[p, t0, t1, t2]).sqrt();
        let offset_m = offset_of(distance)?;
        Some(point_triangle_ccd(
            [p, next[v]],
            [t0, t1, t2],
            triangle.map(|i| next[i as usize]),
            offset_m,
            &SWEEP_PARAMS,
        ))
    }

    /// The time of impact of the edges `e` and `u` moving from `x` to `next` (metres), in units
    /// of the move, with the offset as for `vertex_triangle_toi`.
    fn edge_edge_toi(
        &self,
        x: &[DVec3],
        next: &[DVec3],
        e: usize,
        u: u32,
        offset_of: impl Fn(f64) -> Option<f64>,
    ) -> Option<f64> {
        let (edge, other) = (self.edges[e], self.edges[u as usize]);
        let ends = [edge[0], edge[1], other[0], other[1]];
        let [a0, a1, b0, b1] = ends.map(|i| x[i as usize]);
        let distance = edge_edge_squared_dist(&[a0, a1, b0, b1]).sqrt();
        let offset_m = offset_of(distance)?;
        Some(edge_edge_ccd(
            [a0, a1, b0, b1],
            ends.map(|i| next[i as usize]),
            offset_m,
            &SWEEP_PARAMS,
        ))
    }

    /// Links, for the life of the contact data, the vertices of every pair of elements that
    /// starts too close or crossed at the positions `x` (metres, one per vertex): each
    /// vertex-triangle and edge-edge pair within `closest_m`, for which `sweep_fraction` allows
    /// no move, and each edge with a triangle it passes through. Pairs the pair rules exclude
    /// are passed over. Linking joins every vertex of one element with every vertex of the other.
    pub(crate) fn scan_start(&mut self, x: &[DVec3]) {
        let closest_m = self.closest_m();
        let Boxes {
            vertices: vertex_boxes,
            edges: edge_boxes,
            triangles: triangle_boxes,
        } = self.boxes(x.len(), |element| element_box(x, element, closest_m));
        let edge_grid = BoxGrid::new(&edge_boxes);
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let mut links = Vec::new();
        let mut link = |a: &[u32], b: &[u32]| {
            for &u in a {
                links.extend(b.iter().map(|&v| (u.min(v), u.max(v))));
            }
        };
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
                if point_triangle_squared_dist(&[p, t0, t1, t2]).sqrt() <= closest_m {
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
                if edge_edge_squared_dist(&[a0, a1, b0, b1]).sqrt() <= closest_m {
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
        let Boxes {
            edges: edge_boxes,
            triangles: triangle_boxes,
            ..
        } = self.boxes(0, |element| element_box(x, element, 0.0));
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
        let boxes = self.boxes(x.len(), |element| element_box(x, element, margin_m));
        self.with_candidates(&boxes, |set| self.pairs_from(x, &boxes, &set.lists))
    }

    /// The pairs of `lists` whose boxes overlap and that the rules of `proximity` accept at the
    /// positions `x` (metres, one per vertex): those of each vertex in turn (triangles, edges,
    /// vertices), then those of each edge, each list in its own order.
    pub(super) fn pairs_from(
        &self,
        x: &[DVec3],
        boxes: &Boxes,
        lists: &NearLists,
    ) -> Vec<ContactPair> {
        let (offset_m, width_m) = (self.closest_m(), self.barrier_width_m());
        let from_vertices = in_tasks(x.len(), ELEMENTS_PER_TASK, |vertices| {
            let mut pairs = Vec::new();
            for i in vertices {
                let query = &boxes.vertices[i];
                let v = i as u32;
                for &t in lists.vertex_triangles.row(i) {
                    if query.overlaps(&boxes.triangles[t as usize]) {
                        let triangle = self.triangles[t as usize];
                        pairs.extend(point_face(v, triangle, x, offset_m, width_m));
                    }
                }
                for &e in lists.vertex_edges.row(i) {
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
                for &u in lists.vertex_vertices.row(i) {
                    if query.overlaps(&boxes.vertices[u as usize]) {
                        let around = Around {
                            edges: &self.vertex_edges[u as usize],
                            faces: &self.vertex_triangles[u as usize],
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
                for &u in lists.edge_edges.row(e) {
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
