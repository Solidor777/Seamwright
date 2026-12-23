// SPDX-License-Identifier: GPL-3.0-only
//! The pull of a pin on the cloth it holds.
//!
//! A pin to a place that is not cloth (a point in space or a primitive) is [`PinSpring`]: a linear
//! spring to the pin's place. Energy: E = k |x - p|^2 / 2 with k the pin's strength and p its
//! place, so the force is k (p - x), the Hessian is k I and the sag of a hung load is load / k. A
//! plain quadratic spring has a constant, positive definite Hessian, which keeps the step a single
//! minimisation (Martin et al. 2011, "Example-based elastic materials"; the same form as the grab
//! spring of the solver). The place is constant during a step, so the spring stays symmetric.
//!
//! A pin to another spot of cloth, another piece or the same one, is [`ClothPull`]: it pulls the
//! held vertex toward the target triangle and the triangle's corners toward the held vertex, each
//! side with its own strength. With m the smaller strength, the pull is the sum of two parts.
//! The shared part is m |x_h - c(x) - s t n(x)|^2 / 2 at the step's own positions, with c the
//! corners weighted by the barycentric weights, n the triangle's unit front normal, t the collision
//! thickness in metres and s the side of the target the held vertex is aimed at (1 in front, -1
//! behind; the solver keeps it between steps). A rigid motion of the whole cloth leaves it
//! unchanged (the normal turns with the triangle), so its forces sum to zero and so do their
//! moments. Its gradient is exact (the normal's derivative included); its matrix is the
//! Gauss-Newton form m J^T J (Nocedal and Wright 2006, "Numerical Optimization", section 10.3),
//! which is symmetric and positive semi-definite. The excess of the stronger side is a spring
//! whose goal is frozen at the start of the step (the held side: the place; the target side: the
//! carried point and the held vertex at the start), so the whole step stays one minimisation with
//! a symmetric matrix. Chosen over a force applied to the target alone, which has no energy and so
//! no symmetric matrix.

use glam::{DMat3, DVec3};

/// The spring of one pin to a place.
pub(crate) struct PinSpring {
    /// The spring stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
}

impl PinSpring {
    /// The energy at the held vertex position `x` for the place `place` (both metres), joules.
    pub(crate) fn energy(&self, x: DVec3, place: DVec3) -> f64 {
        0.5 * self.strength_n_m * (x - place).length_squared()
    }

    /// The derivative of the energy with respect to `x` (positions in metres), newtons. It points
    /// away from the place.
    pub(crate) fn gradient(&self, x: DVec3, place: DVec3) -> DVec3 {
        self.strength_n_m * (x - place)
    }

    /// The Hessian of the energy, newtons per metre: the strength times the identity.
    pub(crate) fn hessian(&self) -> DMat3 {
        DMat3::from_diagonal(DVec3::splat(self.strength_n_m))
    }
}

/// The goals of one step of a [`ClothPull`], frozen at the start of the step.
pub(crate) struct PullStep {
    /// Where the held side is pulled to by the stronger side's excess, metres: the pin's place, the
    /// thickness off the target on the held vertex's side and above the floor.
    pub(crate) place: DVec3,
    /// The place less the target point carried by the weights at the start of the step, metres.
    pub(crate) offset: DVec3,
    /// The held vertex at the start of the step, metres.
    pub(crate) held_start: DVec3,
}

/// The pull between a held vertex and a triangle of cloth, which may share the held vertex.
pub(crate) struct ClothPull {
    /// The held vertex, then the three corners of the target triangle, as indices into the
    /// positions of all pieces. The held vertex may equal a corner.
    pub(crate) vertices: [u32; 4],
    /// The barycentric weights of the target point in the corners.
    pub(crate) weights: DVec3,
    /// The strength on the held side, newtons per metre.
    pub(crate) held_n_m: f64,
    /// The strength on the target side, newtons per metre.
    pub(crate) target_n_m: f64,
    /// The distance of the held side from the target, metres: the collision thickness.
    pub(crate) thickness_m: f64,
    /// The side of the target the held vertex is aimed at: 1 along the target triangle's front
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
        let [a, b, c] = [1, 2, 3].map(|i| x[self.vertices[i] as usize]);
        let edges = [b - a, c - a];
        let cross = edges[0].cross(edges[1]);
        Triangle {
            point: a * self.weights.x + b * self.weights.y + c * self.weights.z,
            normal: cross.normalize_or_zero(),
            area2: cross.length(),
            edges,
        }
    }

    /// The goals of the step that starts at the positions `start`, for the place `place` (metres).
    pub(crate) fn step(&self, place: DVec3, start: &[DVec3]) -> PullStep {
        PullStep {
            place,
            offset: place - self.triangle(start).point,
            held_start: start[self.vertices[0] as usize],
        }
    }

    /// The energy at the positions `x` (metres) for the goals `step`, joules.
    pub(crate) fn energy(&self, x: &[DVec3], step: &PullStep) -> f64 {
        let m = self.shared();
        let held = x[self.vertices[0] as usize];
        let triangle = self.triangle(x);
        let gap = held - triangle.point - self.offset_m() * triangle.normal;
        0.5 * m * gap.length_squared()
            + 0.5 * (self.held_n_m - m) * (held - step.place).length_squared()
            + 0.5
                * (self.target_n_m - m)
                * (triangle.point + step.offset - step.held_start).length_squared()
    }

    /// The gap of the held vertex from its place on the target and its derivative with respect to
    /// each vertex it depends on, merged so that a vertex appears once.
    fn gap_rows(&self, x: &[DVec3]) -> (DVec3, Vec<(u32, DMat3)>) {
        let triangle = self.triangle(x);
        let held = x[self.vertices[0] as usize];
        let gap = held - triangle.point - self.offset_m() * triangle.normal;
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
        let mut rows: Vec<(u32, DMat3)> = vec![(self.vertices[0], DMat3::IDENTITY)];
        for (corner, weight) in self.weights.to_array().into_iter().enumerate() {
            let block = DMat3::from_diagonal(DVec3::splat(-weight))
                - project * cross_derivative[corner] * turn;
            let vertex = self.vertices[corner + 1];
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
        let held = x[self.vertices[0] as usize];
        shares.push((self.vertices[0], (self.held_n_m - m) * (held - step.place)));
        let pulled = self.triangle(x).point + step.offset - step.held_start;
        for (corner, weight) in self.weights.to_array().into_iter().enumerate() {
            shares.push((
                self.vertices[corner + 1],
                (self.target_n_m - m) * weight * pulled,
            ));
        }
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
        blocks.push((
            self.vertices[0],
            self.vertices[0],
            DMat3::from_diagonal(DVec3::splat(self.held_n_m - m)),
        ));
        let weights = self.weights.to_array();
        for a in 0..3 {
            for b in a..3 {
                blocks.push((
                    self.vertices[a + 1],
                    self.vertices[b + 1],
                    DMat3::from_diagonal(DVec3::splat(
                        (self.target_n_m - m) * weights[a] * weights[b],
                    )),
                ));
            }
        }
        blocks
    }
}

#[cfg(test)]
mod tests;
