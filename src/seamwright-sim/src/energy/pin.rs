// SPDX-License-Identifier: GPL-3.0-only
//! The pull of a pin on the cloth it holds.
//!
//! A pin holds a point of its piece's cloth ([`ClothSpot`]): x = sum of w_i x_i over the three
//! corners of a mesh triangle, with w the barycentric weights. A force on x goes to the corners in
//! proportion to the weights.
//!
//! A pin to a place that is not cloth (a point in space or a primitive) is [`PinSpring`]: a linear
//! spring from the held point to the pin's place. Energy: E = k |x - p|^2 / 2 with k the pin's
//! strength and p its place, so the force on x is k (p - x), the Hessian block of the corners i and
//! j is k w_i w_j I and the sag of a hung load at x is load / k. A
//! plain quadratic spring has a constant, positive semi-definite Hessian, which keeps the step a single
//! minimisation (Martin et al. 2011, "Example-based elastic materials"; the same form as the grab
//! spring of the solver). The place is constant during a step, so the spring stays symmetric.
//!
//! A pin to another spot of cloth, another piece or the same one, is [`ClothPull`]: it pulls the
//! held point toward the target triangle and the target point toward the held point, each
//! side with its own strength. With m the smaller strength, the pull is the sum of two parts.
//! The shared part is m |x_h - c(x) - s t n(x)|^2 / 2 at the step's own positions, with c the
//! corners weighted by the barycentric weights, n the triangle's unit front normal, t the collision
//! thickness in metres and s the side of the target the held point is aimed at (1 in front, -1
//! behind; the solver keeps it between steps), and x_h the held point. The held triangle and the
//! target triangle may share vertices. A rigid motion of the whole cloth leaves it
//! unchanged (the normal turns with the triangle), so its forces sum to zero and so do their
//! moments. Its gradient is exact (the normal's derivative included); its matrix is the
//! Gauss-Newton form m J^T J (Nocedal and Wright 2006, "Numerical Optimization", section 10.3),
//! which is symmetric and positive semi-definite. The excess of the stronger side is a spring
//! whose goal is frozen at the start of the step (the held side: the place; the target side: the
//! carried point and the held point at the start), so the whole step stays one minimisation with
//! a symmetric matrix. Chosen over a force applied to the target alone, which has no energy and so
//! no symmetric matrix.

use glam::{DMat3, DVec3};

use crate::place::cloth_point;

/// A point of the cloth: a triangle of mesh vertices and the barycentric weights of the point in it.
#[derive(Clone, Copy)]
pub(crate) struct ClothSpot {
    /// The corners of the triangle, as indices into the positions of all pieces.
    pub(crate) vertices: [u32; 3],
    /// The barycentric weights of the point in those corners.
    pub(crate) weights: DVec3,
}

impl ClothSpot {
    /// The point at the positions `x`, in their unit.
    pub(crate) fn point(&self, x: &[DVec3]) -> DVec3 {
        cloth_point(self.vertices.map(|v| x[v as usize]), self.weights, 0.0)
    }

    /// The derivative `force` of an energy with respect to the point, as each corner's share of it.
    fn shares(&self, force: DVec3) -> [(u32, DVec3); 3] {
        let weights = self.weights.to_array();
        std::array::from_fn(|i| (self.vertices[i], weights[i] * force))
    }

    /// The blocks (row vertex, column vertex, block) of a spring of `strength_n_m` on the point,
    /// newtons per metre. Only one of each mirrored pair is listed.
    fn spring_blocks(&self, strength_n_m: f64) -> impl Iterator<Item = (u32, u32, DMat3)> {
        let (vertices, weights) = (self.vertices, self.weights.to_array());
        (0..3).flat_map(move |a| {
            (a..3).map(move |b| {
                let k = strength_n_m * weights[a] * weights[b];
                let block = DMat3::from_diagonal(DVec3::splat(k));
                (vertices[a], vertices[b], block)
            })
        })
    }
}

/// The spring of one pin to a place.
pub(crate) struct PinSpring {
    /// The held point.
    pub(crate) held: ClothSpot,
    /// The spring stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
}

impl PinSpring {
    /// The energy at the positions `x` for the place `place` (both metres), joules.
    pub(crate) fn energy(&self, x: &[DVec3], place: DVec3) -> f64 {
        0.5 * self.strength_n_m * (self.held.point(x) - place).length_squared()
    }

    /// The derivative of the energy with respect to the positions `x` (metres) of the held
    /// triangle's corners, newtons: each corner and its share.
    pub(crate) fn gradient(&self, x: &[DVec3], place: DVec3) -> [(u32, DVec3); 3] {
        self.held
            .shares(self.strength_n_m * (self.held.point(x) - place))
    }

    /// The Hessian of the energy as blocks (row vertex, column vertex, block) in newtons per metre.
    /// Only one of each mirrored pair is listed; the matrix is symmetric.
    pub(crate) fn hessian(&self) -> Vec<(u32, u32, DMat3)> {
        self.held.spring_blocks(self.strength_n_m).collect()
    }
}

/// The goals of one step of a [`ClothPull`], frozen at the start of the step.
pub(crate) struct PullStep {
    /// Where the held side is pulled to by the stronger side's excess, metres: the pin's place, the
    /// thickness off the target on the held point's side and above the floor.
    pub(crate) place: DVec3,
    /// The place less the target point carried by the weights at the start of the step, metres.
    pub(crate) offset: DVec3,
    /// The held point at the start of the step, metres.
    pub(crate) held_start: DVec3,
}

/// The pull between a held point of cloth and a point of another triangle, or of the same one.
pub(crate) struct ClothPull {
    /// The held point.
    pub(crate) held: ClothSpot,
    /// The target point. Its triangle may share vertices with the held one.
    pub(crate) target: ClothSpot,
    /// The strength on the held side, newtons per metre.
    pub(crate) held_n_m: f64,
    /// The strength on the target side, newtons per metre.
    pub(crate) target_n_m: f64,
    /// The distance of the held side from the target, metres: the collision thickness.
    pub(crate) thickness_m: f64,
    /// The side of the target the held point is aimed at: 1 along the target triangle's front
    /// normal, -1 against it.
    pub(crate) side: f64,
}

/// The cross product matrix of `a`: `skew(a) * b == a.cross(b)`.
fn skew(a: DVec3) -> DMat3 {
    DMat3::from_cols(a.cross(DVec3::X), a.cross(DVec3::Y), a.cross(DVec3::Z))
}

/// The target triangle of a pull at some positions.
struct Triangle {
    /// The weighted corner point, metres.
    point: DVec3,
    /// The unit front normal, zero for a degenerate triangle.
    normal: DVec3,
    /// The length of the cross product of the first two edges, square metres.
    area2: f64,
    /// The first and second edge from the first corner, metres.
    edges: [DVec3; 2],
}

impl ClothPull {
    /// The smaller of the two strengths, newtons per metre: the part both sides share.
    fn shared(&self) -> f64 {
        self.held_n_m.min(self.target_n_m)
    }

    /// The distance of the held side's aim along the target's front normal, metres: the thickness
    /// times the side.
    fn offset_m(&self) -> f64 {
        self.side * self.thickness_m
    }

    /// The target triangle at the positions `x`.
    fn triangle(&self, x: &[DVec3]) -> Triangle {
        let [a, b, c] = self.target.vertices.map(|v| x[v as usize]);
        let edges = [b - a, c - a];
        let cross = edges[0].cross(edges[1]);
        Triangle {
            point: self.target.point(x),
            normal: cross.normalize_or_zero(),
            area2: cross.length(),
            edges,
        }
    }

    /// The goals of the step that starts at the positions `start`, for the place `place` (metres).
    pub(crate) fn step(&self, place: DVec3, start: &[DVec3]) -> PullStep {
        PullStep {
            place,
            offset: place - self.target.point(start),
            held_start: self.held.point(start),
        }
    }

    /// The energy at the positions `x` (metres) for the goals `step`, joules.
    pub(crate) fn energy(&self, x: &[DVec3], step: &PullStep) -> f64 {
        let m = self.shared();
        let held = self.held.point(x);
        let triangle = self.triangle(x);
        let gap = held - triangle.point - self.offset_m() * triangle.normal;
        0.5 * m * gap.length_squared()
            + 0.5 * (self.held_n_m - m) * (held - step.place).length_squared()
            + 0.5
                * (self.target_n_m - m)
                * (triangle.point + step.offset - step.held_start).length_squared()
    }

    /// The gap of the held point from its place on the target and its derivative with respect to
    /// each vertex it depends on, merged so that a vertex appears once.
    fn gap_rows(&self, x: &[DVec3]) -> (DVec3, Vec<(u32, DMat3)>) {
        let triangle = self.triangle(x);
        let gap = self.held.point(x) - triangle.point - self.offset_m() * triangle.normal;
        let [e1, e2] = triangle.edges;
        let project = DMat3::IDENTITY
            - DMat3::from_cols(
                triangle.normal * triangle.normal.x,
                triangle.normal * triangle.normal.y,
                triangle.normal * triangle.normal.z,
            );
        let turn = if triangle.area2 > 0.0 {
            self.offset_m() / triangle.area2
        } else {
            0.0
        };
        let cross_derivative = [skew(e2) - skew(e1), -skew(e2), skew(e1)];
        let held = self.held.weights.to_array().into_iter().enumerate();
        let mut rows: Vec<(u32, DMat3)> = held
            .map(|(corner, weight)| {
                let block = DMat3::from_diagonal(DVec3::splat(weight));
                (self.held.vertices[corner], block)
            })
            .collect();
        for (corner, weight) in self.target.weights.to_array().into_iter().enumerate() {
            let block = DMat3::from_diagonal(DVec3::splat(-weight))
                - project * cross_derivative[corner] * turn;
            let vertex = self.target.vertices[corner];
            match rows.iter_mut().find(|row| row.0 == vertex) {
                Some(row) => row.1 += block,
                None => rows.push((vertex, block)),
            }
        }
        (gap, rows)
    }

    /// The derivative of the energy with respect to the positions of the vertices it depends on,
    /// newtons: the vertex and its share. A vertex may appear more than once; the shares add.
    pub(crate) fn gradient(&self, x: &[DVec3], step: &PullStep) -> Vec<(u32, DVec3)> {
        let m = self.shared();
        let (gap, rows) = self.gap_rows(x);
        let mut shares: Vec<(u32, DVec3)> = rows
            .iter()
            .map(|(vertex, jacobian)| (*vertex, m * (jacobian.transpose() * gap)))
            .collect();
        let held = (self.held_n_m - m) * (self.held.point(x) - step.place);
        shares.extend(self.held.shares(held));
        let pulled = self.target.point(x) + step.offset - step.held_start;
        shares.extend(self.target.shares((self.target_n_m - m) * pulled));
        shares
    }

    /// The Newton matrix of the energy as blocks (row vertex, column vertex, block) in newtons per
    /// metre: the Gauss-Newton form of the shared part and the exact matrix of the two excess
    /// springs. Only one of each mirrored pair is listed; the matrix is symmetric.
    pub(crate) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let m = self.shared();
        let (_, rows) = self.gap_rows(x);
        let mut blocks = Vec::new();
        for (a, (va, ja)) in rows.iter().enumerate() {
            for (vb, jb) in &rows[a..] {
                blocks.push((*va, *vb, ja.transpose() * *jb * m));
            }
        }
        blocks.extend(self.held.spring_blocks(self.held_n_m - m));
        blocks.extend(self.target.spring_blocks(self.target_n_m - m));
        blocks
    }
}

#[cfg(test)]
mod tests;
