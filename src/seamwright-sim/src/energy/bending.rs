// SPDX-License-Identifier: GPL-3.0-only
//! Quadratic hinge bending energy.
//!
//! Source: Bergou, Wardetzky, Harmon, Zorin and Grinspun 2006, "A quadratic bending model for
//! inextensible surfaces". For each interior edge the two adjacent rest triangles give a vector K
//! of cotangent weights; the energy is B/2 times the sum over the three axes of x^T Q x, with
//! Q = 1 / (summed rest area of the two triangles) * K^T K, so that B is the bending stiffness in
//! newton metres of the continuous energy B/2 kappa^2 per unit rest area (kappa the curvature of
//! the surface, 1/m); a sheet bent onto a cylinder costs B/2 kappa^2 times its area. Chosen over an angle-based hinge
//! because the energy is exactly quadratic in the positions, so the Hessian is constant and the
//! Newton matrix needs no projection. K annihilates rigid motions and affine maps of the flat rest
//! mesh, so a flat piece at rest or moved rigidly costs no bending energy. It does not annihilate
//! every flat arrangement of the vertices.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

/// One interior edge of the mesh with the four vertices of its two triangles.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hinge {
    /// The two edge vertices, then the vertex opposite the edge in each adjacent triangle.
    pub(crate) vertices: [u32; 4],
    /// The 4x4 matrix Q scaled by the bending stiffness, newtons per metre (bending stiffness
    /// in newton metres divided by rest area in square metres, times a squared cotangent sum).
    q: [[f64; 4]; 4],
}

/// The cotangent of the angle at `apex` between the directions to `a` and `b`.
fn cotangent(apex: DVec2, a: DVec2, b: DVec2) -> f64 {
    let u = a - apex;
    let v = b - apex;
    u.dot(v) / (u.x * v.y - u.y * v.x).abs()
}

/// The hinges of the mesh `triangles` over the rest positions `rest` (metres), one per edge
/// shared by exactly two triangles, in edge order. `bending_n_m` is the bending stiffness in
/// newton metres. A boundary edge is no hinge.
pub(crate) fn hinges(triangles: &[[u32; 3]], rest: &[DVec2], bending_n_m: f64) -> Vec<Hinge> {
    let mut edges: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for triangle in triangles {
        for i in 0..3 {
            let (a, b, opposite) = (triangle[i], triangle[(i + 1) % 3], triangle[(i + 2) % 3]);
            edges
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push(opposite);
        }
    }
    let mut result = Vec::new();
    for ((v0, v1), opposites) in edges {
        let [v2, v3] = opposites[..] else {
            continue;
        };
        let point = |v: u32| rest[v as usize];
        let (p0, p1, p2, p3) = (point(v0), point(v1), point(v2), point(v3));
        let c01 = cotangent(p0, p1, p2);
        let c02 = cotangent(p0, p1, p3);
        let c03 = cotangent(p1, p0, p2);
        let c04 = cotangent(p1, p0, p3);
        let k = [c03 + c04, c01 + c02, -c01 - c03, -c02 - c04];
        let first_area = 0.5 * ((p1 - p0).perp_dot(p2 - p0)).abs();
        let second_area = 0.5 * ((p1 - p0).perp_dot(p3 - p0)).abs();
        let scale = bending_n_m / (first_area + second_area);
        let mut q = [[0.0; 4]; 4];
        for (i, row) in q.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate() {
                *entry = scale * k[i] * k[j];
            }
        }
        result.push(Hinge {
            vertices: [v0, v1, v2, v3],
            q,
        });
    }
    result
}

impl Hinge {
    /// The positions of the four hinge vertices out of `x` (metres).
    fn gather(&self, x: &[DVec3]) -> [DVec3; 4] {
        self.vertices.map(|v| x[v as usize])
    }

    /// The bending energy at the positions `x` (metres, indexed by vertex), joules.
    pub(crate) fn energy(&self, x: &[DVec3]) -> f64 {
        let p = self.gather(x);
        let mut sum = 0.0;
        for i in 0..4 {
            for j in 0..4 {
                sum += self.q[i][j] * p[i].dot(p[j]);
            }
        }
        0.5 * sum
    }

    /// The gradient of the energy with respect to each of the four vertices, newtons.
    pub(crate) fn gradient(&self, x: &[DVec3]) -> [DVec3; 4] {
        let p = self.gather(x);
        let mut gradient = [DVec3::ZERO; 4];
        for (i, entry) in gradient.iter_mut().enumerate() {
            for (j, position) in p.iter().enumerate() {
                *entry += self.q[i][j] * *position;
            }
        }
        gradient
    }

    /// The constant Hessian of the energy, newtons per metre. The 12 by 12 Hessian is this
    /// matrix Kronecker the 3 by 3 identity.
    pub(crate) fn hessian(&self) -> [[f64; 4]; 4] {
        self.q
    }
}

#[cfg(test)]
mod tests;
