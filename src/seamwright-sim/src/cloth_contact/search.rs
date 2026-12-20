// SPDX-License-Identifier: GPL-3.0-only
//! The search for pairs of mesh elements that lie closer than the collision thickness.
//!
//! Each vertex, edge and triangle gets a box grown by half the reach, so two elements whose boxes
//! overlap may lie within the reach of each other. A uniform grid over each kind of box lists the
//! candidates; the pair rules of `proximity` decide. The order of the result is fixed by the
//! element indices alone: each vertex in turn (triangles, edges, then smaller vertices, each by
//! index), then each edge against the edges after it.

use glam::DVec3;

use super::grid::{Aabb, BoxGrid};
use super::proximity::{Around, edge_edge, point_edge, point_face, point_point};
use super::{ClothContact, ContactPair};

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

impl ClothContact {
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
