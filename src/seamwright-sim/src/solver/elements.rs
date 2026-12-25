// SPDX-License-Identifier: GPL-3.0-only
//! Contacts of the placed solids with points inside mesh edges and triangles, so that a solid does
//! not show through the cloth between its vertices.
//!
//! A contact sits at the deepest point of an element, when that point is deeper than every point of
//! the element's boundary (its ends, or its edges). Its push depth is multiplied by a weight that is
//! 0 where the point is no deeper than the boundary and rises smoothly to 1 at `FADE_WIDTH_M`
//! deeper, so the energy does not jump when a contact appears or vanishes: the idea of the edge-edge
//! mollifier of Li, Ferguson, Schneider, Langlois, Zorin, Panozzo, Jiang and Kaufman 2020,
//! "Incremental Potential Contact: intersection- and inversion-free large deformation dynamics",
//! which takes a contact term smoothly to zero where it degenerates.
//!
//! With d the distance of the point, t its target distance, e how much deeper it is than the
//! boundary and g the cubic smoothstep, the energy is k phi^2 / 2 with phi = g(e / `FADE_WIDTH_M`)
//! (t - d) for d < t, and k the contact stiffness of the point's weighted vertex mass.

use glam::{DMat3, DVec3};
use seamwright_geom::Solid;

use super::Solver;
use crate::contact::{
    CONTACT_STIFFNESS_PER_KG, Friction, deepest_on_edge, deepest_on_triangle, gap,
    is_deepest_toward, target_against,
};
use crate::linear::BlockMatrix;

/// How much deeper than its element's boundary a contact's point has its full weight, metres.
const FADE_WIDTH_M: f64 = 5e-4;

/// The weight, 0 to 1, of a contact whose point is `excess` metres deeper than its element's
/// boundary, and the weight's derivative per metre: the cubic smoothstep of
/// `excess` / `FADE_WIDTH_M`.
fn fade(excess: f64) -> (f64, f64) {
    let r = (excess / FADE_WIDTH_M).clamp(0.0, 1.0);
    (r * r * (3.0 - 2.0 * r), 6.0 * r * (1.0 - r) / FADE_WIDTH_M)
}

/// A contact against one solid at a point fixed in an edge (two vertices) or a triangle (three):
/// the point is the sum of the vertex positions times their weights.
pub(super) struct ElementContact {
    /// The vertices as indices into the positions of all pieces; the third is unused for an edge.
    pub(super) vertices: [u32; 3],
    /// The number of vertices: two for an edge, three for a triangle.
    pub(super) count: usize,
    /// The barycentric weight of each vertex at the point; they add up to 1.
    pub(super) weights: [f64; 3],
    /// The barycentric weight of each vertex at the deepest point of the element's boundary, which
    /// the fade measures the point's depth against.
    pub(super) boundary: [f64; 3],
    /// The index of the solid in `Solver::solids`.
    pub(super) solid: usize,
    /// The penalty target distance, metres.
    pub(super) target: f64,
    /// The contact stiffness of the point's weighted vertex mass, newtons per metre.
    pub(super) stiffness: f64,
    /// The lagged friction at the point's place at the start of the step.
    pub(super) friction: Option<Friction>,
}

/// The faded push of a contact at one set of positions.
struct Push {
    /// The fade weight times the push depth, metres.
    depth: f64,
    /// The derivative of `depth` by the position of each vertex, dimensionless.
    derivative: [DVec3; 3],
}

impl ElementContact {
    /// The sum of the positions `x` (metres) of the contact's vertices times `weights`, metres.
    fn at(&self, x: &[DVec3], weights: [f64; 3]) -> DVec3 {
        (0..self.count)
            .map(|k| x[self.vertices[k] as usize] * weights[k])
            .sum()
    }

    /// The faded push at positions `x` (metres), whose contact point is `point`; `None` when the
    /// point is at or beyond its target distance.
    fn push(&self, solids: &[Solid], x: &[DVec3], point: DVec3) -> Option<Push> {
        let (distance, normal) = gap(solids, self.solid, point);
        let depth = self.target - distance;
        if depth <= 0.0 {
            return None;
        }
        let (low_distance, low_normal) = gap(solids, self.solid, self.at(x, self.boundary));
        let (weight, slope) = fade(low_distance - distance);
        let mut derivative = [DVec3::ZERO; 3];
        for (k, out) in derivative.iter_mut().enumerate().take(self.count) {
            let by_point = self.weights[k] * normal;
            let by_excess = self.boundary[k] * low_normal - by_point;
            *out = depth * slope * by_excess - weight * by_point;
        }
        Some(Push {
            depth: weight * depth,
            derivative,
        })
    }

    /// The energy of the faded penalty and the lagged friction at positions `x` (metres), joules.
    pub(super) fn energy(&self, solids: &[Solid], x: &[DVec3]) -> f64 {
        let point = self.at(x, self.weights);
        let penalty = self
            .push(solids, x, point)
            .map_or(0.0, |push| 0.5 * self.stiffness * push.depth * push.depth);
        penalty + self.friction.as_ref().map_or(0.0, |f| f.energy(point))
    }

    /// Adds the gradient (newtons) and the matrix (newtons per metre) of the energy at positions
    /// `x` (metres) to `gradient` and `matrix`. The penalty's matrix is its Gauss-Newton part
    /// k (d phi)(d phi)^T, and friction puts the product of the weights of each pair of vertices
    /// times its Hessian at the point, so what is added is positive semi-definite.
    pub(super) fn add_terms(
        &self,
        solids: &[Solid],
        x: &[DVec3],
        gradient: &mut [DVec3],
        matrix: &mut BlockMatrix,
    ) {
        let point = self.at(x, self.weights);
        let push = self.push(solids, x, point);
        let friction = self
            .friction
            .as_ref()
            .map(|f| (f.gradient(point), f.hessian(point)));
        for k in 0..self.count {
            let vertex = self.vertices[k];
            if let Some(push) = &push {
                gradient[vertex as usize] += self.stiffness * push.depth * push.derivative[k];
            }
            if let Some((force, _)) = friction {
                gradient[vertex as usize] += self.weights[k] * force;
            }
            for l in k..self.count {
                let mut block = DMat3::ZERO;
                if let Some(push) = &push {
                    let row = self.stiffness * push.derivative[k];
                    let column = push.derivative[l];
                    block += DMat3::from_cols(row * column.x, row * column.y, row * column.z);
                }
                if let Some((_, hessian)) = friction {
                    block += hessian * (self.weights[k] * self.weights[l]);
                }
                matrix.add(vertex, self.vertices[l], block);
            }
        }
    }
}

impl Solver {
    /// The contacts at the deepest point of each mesh edge and triangle against each solid, for
    /// the vertices at `at` (metres), with the targets and the lagged friction taken at the
    /// points' places at the positions `start` (metres). The floor has none: the deepest point
    /// of an element against a plane is a vertex.
    ///
    /// A point gets a contact when it is deeper than the element's boundary (its ends, or its
    /// edges) and closer to the solid than the collision thickness plus
    /// `REACH_MARGIN_M`. The loops run in fixed order, edges by first triangle and then
    /// triangles, so the contacts and their sums are deterministic.
    pub(super) fn element_contacts(&self, at: &[DVec3], start: &[DVec3]) -> Vec<ElementContact> {
        /// How far beyond the collision thickness a point still gets a contact, metres.
        const REACH_MARGIN_M: f64 = 0.01;
        let reach = self.fabric.thickness_m + REACH_MARGIN_M;
        let mut out = Vec::new();
        for solid in 0..self.solids.len() {
            let gaps: Vec<(f64, DVec3)> = at.iter().map(|p| gap(&self.solids, solid, *p)).collect();
            // The shallowest known distance on each edge and, for an edge searched, its deepest
            // point and the normal there.
            let mut edge_depth = vec![f64::INFINITY; self.edges.len()];
            let mut edge_low: Vec<Option<(DVec3, DVec3)>> = vec![None; self.edges.len()];
            // The parameter of the shallowest known distance on each edge.
            let mut edge_t = vec![0.0; self.edges.len()];
            for (e, &[a, b]) in self.edges.iter().enumerate() {
                let (pa, pb) = (at[a as usize], at[b as usize]);
                let end = if gaps[a as usize].0 <= gaps[b as usize].0 {
                    0.0
                } else {
                    1.0
                };
                let ends = gaps[a as usize].0.min(gaps[b as usize].0);
                edge_depth[e] = ends;
                edge_t[e] = end;
                // The distance changes by at most the length along an edge, so no point of the
                // edge reaches the solid.
                if ends - pa.distance(pb) > reach {
                    continue;
                }
                if is_deepest_toward(pa, gaps[a as usize].1, &[pb])
                    || is_deepest_toward(pb, gaps[b as usize].1, &[pa])
                {
                    continue;
                }
                let (t, depth) = deepest_on_edge(&self.solids, solid, pa, pb);
                if depth < ends {
                    edge_depth[e] = depth;
                    let p = pa.lerp(pb, t);
                    edge_low[e] = Some((p, gap(&self.solids, solid, p).1));
                    edge_t[e] = t;
                }
                if depth < ends && depth < reach {
                    let points = ([1.0 - t, t, 0.0], [1.0 - end, end, 0.0]);
                    out.push(self.element_contact(
                        [a, b, 0],
                        2,
                        points,
                        solid,
                        ends - depth,
                        start,
                    ));
                }
            }
            for ((triangle, _), around) in self.membranes.iter().zip(&self.triangle_edges) {
                let corners = triangle.map(|v| at[v as usize]);
                let boundary = around
                    .iter()
                    .map(|&e| edge_depth[e as usize])
                    .fold(f64::INFINITY, f64::min);
                let longest = corners[0]
                    .distance(corners[1])
                    .max(corners[1].distance(corners[2]))
                    .max(corners[2].distance(corners[0]));
                // No point of the triangle is farther than its longest edge from a corner.
                if boundary - longest > reach {
                    continue;
                }
                let corner_is_deepest = (0..3).any(|i| {
                    is_deepest_toward(
                        corners[i],
                        gaps[triangle[i] as usize].1,
                        &[corners[(i + 1) % 3], corners[(i + 2) % 3]],
                    )
                });
                let edge_point_is_deepest = around.iter().any(|&e| {
                    let [a, b] = self.edges[e as usize];
                    edge_low[e as usize].is_some_and(|(p, normal)| {
                        let opposite = (0..3).find(|&i| triangle[i] != a && triangle[i] != b);
                        opposite.is_some_and(|i| is_deepest_toward(p, normal, &[corners[i]]))
                    })
                });
                if corner_is_deepest || edge_point_is_deepest {
                    continue;
                }
                let (weights, depth) = deepest_on_triangle(&self.solids, solid, corners);
                if depth < boundary && depth < reach {
                    let low = around
                        .iter()
                        .map(|&e| e as usize)
                        .min_by(|&a, &b| edge_depth[a].total_cmp(&edge_depth[b]))
                        .expect("a triangle has three edges");
                    let [a, b] = self.edges[low];
                    let on_boundary = triangle.map(|v| {
                        if v == a {
                            1.0 - edge_t[low]
                        } else if v == b {
                            edge_t[low]
                        } else {
                            0.0
                        }
                    });
                    out.push(self.element_contact(
                        *triangle,
                        3,
                        (weights, on_boundary),
                        solid,
                        boundary - depth,
                        start,
                    ));
                }
            }
        }
        out
    }

    /// The contact against `solid` at the point of the first of `points` in the `count` leading
    /// entries of `vertices`, the second being the deepest point of the element's boundary. The
    /// target and friction are taken at the point's place at `start` (metres), and the friction
    /// fades with `excess`, how much deeper the point is than the boundary (metres).
    fn element_contact(
        &self,
        vertices: [u32; 3],
        count: usize,
        (weights, boundary): ([f64; 3], [f64; 3]),
        solid: usize,
        excess: f64,
        start: &[DVec3],
    ) -> ElementContact {
        let at_start: DVec3 = (0..count)
            .map(|k| start[vertices[k] as usize] * weights[k])
            .sum();
        let mass: f64 = (0..count)
            .map(|k| self.mass[vertices[k] as usize] * weights[k])
            .sum();
        let target = target_against(&self.solids, solid, at_start, self.fabric.thickness_m);
        // The penalty's push is its weight squared times the unfaded one, and friction's normal
        // force, which follows the mass, takes the same factor.
        let friction = Friction::lagged_against(
            &self.solids,
            solid,
            at_start,
            mass * fade(excess).0.powi(2),
            &self.fabric,
            self.step_time_s(),
            target,
        );
        ElementContact {
            vertices,
            count,
            weights,
            boundary,
            solid,
            target,
            stiffness: CONTACT_STIFFNESS_PER_KG * mass,
            friction,
        }
    }
}
