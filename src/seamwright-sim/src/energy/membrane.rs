// SPDX-License-Identifier: GPL-3.0-only
//! Orthotropic Saint Venant-Kirchhoff membrane energy of one triangle.
//!
//! The deformation gradient F = Ds * Dm^-1 maps the flat rest triangle (2D, metres) to the
//! triangle's current shape (3D, metres), as in Baraff and Witkin 1998, "Large steps in cloth
//! simulation". The Green strain E = (F^T F - I) / 2 is exact for large rotations. Energy per rest
//! area is k_warp E11^2 / 2 + k_weft E22^2 / 2 + 2 k_shear E12^2, with warp along the rest x axis
//! and weft along the rest y axis; separate warp, weft and shear values follow Volino,
//! Magnenat-Thalmann and Faure 2009, "A simple approach to nonlinear tensile stiffness for
//! accurate cloth simulation". The Newton matrix projects the second derivative of the energy with
//! respect to the deformation gradient (6 by 6) to positive semi-definite by clamping its
//! eigenvalues before mapping it to the vertices, as Teran, Sifakis, Irving and Fedkiw 2005,
//! "Robust quasistatic finite elements and flesh simulation", project per element in
//! deformation-gradient space. The map from vertex positions to F is onto, so the mapped matrix is
//! positive semi-definite, equals the exact Hessian whenever that is positive semi-definite, and
//! Newton steps are descent directions. Projecting the 6 by 6 matrix instead of the 9 by 9 vertex
//! Hessian costs about a third of the eigenvalue work.

use glam::{DVec2, DVec3};

use super::psd::project_psd;
use crate::fabric::Fabric;

/// The smallest rest area, square metres, that still defines a deformation gradient.
const MIN_REST_AREA_SQ_M: f64 = 1e-12;

/// The membrane of one triangle: its rest shape reduced to what the energy reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Membrane {
    /// For each vertex k and each column p of F, the coefficient of vertex k in F column p
    /// (F column p is the sum over k of `coefficients[k][p]` times the vertex position).
    coefficients: [[f64; 2]; 3],
    /// Rest area, square metres.
    area_m2: f64,
    /// Warp stretch stiffness, newtons per metre.
    warp_n_m: f64,
    /// Weft stretch stiffness, newtons per metre.
    weft_n_m: f64,
    /// Shear stiffness, newtons per metre.
    shear_n_m: f64,
}

impl Membrane {
    /// The membrane of the rest triangle `rest` (metres) of `fabric`. `None` when the rest area
    /// is below 1e-12 square metres.
    pub(crate) fn new(rest: [DVec2; 3], fabric: &Fabric) -> Option<Membrane> {
        let e1 = rest[1] - rest[0];
        let e2 = rest[2] - rest[0];
        let det = e1.x * e2.y - e1.y * e2.x;
        let area_m2 = det.abs() / 2.0;
        if area_m2 < MIN_REST_AREA_SQ_M {
            return None;
        }
        // Inverse of the rest edge matrix Dm = [e1 e2].
        let inverse = [[e2.y / det, -e2.x / det], [-e1.y / det, e1.x / det]];
        let mut coefficients = [[0.0; 2]; 3];
        for p in 0..2 {
            coefficients[1][p] = inverse[0][p];
            coefficients[2][p] = inverse[1][p];
            coefficients[0][p] = -inverse[0][p] - inverse[1][p];
        }
        Some(Membrane {
            coefficients,
            area_m2,
            warp_n_m: fabric.warp_n_m,
            weft_n_m: fabric.weft_n_m,
            shear_n_m: fabric.shear_n_m,
        })
    }

    /// The two columns of the deformation gradient for the vertex positions `x`.
    fn columns(&self, x: &[DVec3; 3]) -> [DVec3; 2] {
        let mut f = [DVec3::ZERO; 2];
        for (k, position) in x.iter().enumerate() {
            for (p, column) in f.iter_mut().enumerate() {
                *column += self.coefficients[k][p] * *position;
            }
        }
        f
    }

    /// The Green strain components (E11, E22, E12) of the columns `f`.
    fn strain(f: &[DVec3; 2]) -> (f64, f64, f64) {
        (
            0.5 * (f[0].dot(f[0]) - 1.0),
            0.5 * (f[1].dot(f[1]) - 1.0),
            0.5 * f[0].dot(f[1]),
        )
    }

    /// The elastic energy of the triangle at positions `x` (metres), joules.
    pub(crate) fn energy(&self, x: [DVec3; 3]) -> f64 {
        let (e11, e22, e12) = Self::strain(&self.columns(&x));
        self.area_m2
            * (0.5 * self.warp_n_m * e11 * e11
                + 0.5 * self.weft_n_m * e22 * e22
                + 2.0 * self.shear_n_m * e12 * e12)
    }

    /// The gradient of the energy with respect to each vertex position, newtons.
    pub(crate) fn gradient(&self, x: [DVec3; 3]) -> [DVec3; 3] {
        let f = self.columns(&x);
        let (e11, e22, e12) = Self::strain(&f);
        let a = self.area_m2;
        let g = [
            a * (self.warp_n_m * e11 * f[0] + 2.0 * self.shear_n_m * e12 * f[1]),
            a * (self.weft_n_m * e22 * f[1] + 2.0 * self.shear_n_m * e12 * f[0]),
        ];
        let mut gradient = [DVec3::ZERO; 3];
        for (k, entry) in gradient.iter_mut().enumerate() {
            *entry = self.coefficients[k][0] * g[0] + self.coefficients[k][1] * g[1];
        }
        gradient
    }

    /// The exact Hessian of the energy, newtons per metre, ordered by vertex then axis.
    #[cfg(test)]
    pub(crate) fn hessian(&self, x: [DVec3; 3]) -> [[f64; 9]; 9] {
        self.vertex_hessian(&self.column_hessian(&x))
    }

    /// The second derivative of the energy with respect to the two columns of the deformation
    /// gradient, joules, as a 6 by 6 matrix ordered by column then axis.
    fn column_hessian(&self, x: &[DVec3; 3]) -> [[f64; 6]; 6] {
        let f = self.columns(x);
        let (e11, e22, e12) = Self::strain(&f);
        let a = self.area_m2;
        let (kw, kf, ks) = (self.warp_n_m, self.weft_n_m, self.shear_n_m);
        let outer = |u: DVec3, v: DVec3| glam::DMat3::from_cols(u * v.x, u * v.y, u * v.z);
        let identity = glam::DMat3::IDENTITY;
        // Second derivatives of the energy with respect to the F columns, as 3x3 blocks.
        let h = [
            [
                a * (kw * (e11 * identity + outer(f[0], f[0])) + ks * outer(f[1], f[1])),
                a * ks * (2.0 * e12 * identity + outer(f[1], f[0])),
            ],
            [
                a * ks * (2.0 * e12 * identity + outer(f[0], f[1])),
                a * (kf * (e22 * identity + outer(f[1], f[1])) + ks * outer(f[0], f[0])),
            ],
        ];
        let mut column_hessian = [[0.0; 6]; 6];
        for (p, row) in h.iter().enumerate() {
            for (q, block) in row.iter().enumerate() {
                for r in 0..3 {
                    for c in 0..3 {
                        column_hessian[3 * p + r][3 * q + c] = block.col(c)[r];
                    }
                }
            }
        }
        column_hessian
    }

    /// The Hessian with respect to the vertex positions, newtons per metre, of the column
    /// Hessian `h`: block (k, l) is the sum over columns p and q of the coefficient of vertex k in
    /// column p times the coefficient of vertex l in column q times block (p, q) of `h`.
    fn vertex_hessian(&self, h: &[[f64; 6]; 6]) -> [[f64; 9]; 9] {
        let mut hessian = [[0.0; 9]; 9];
        for k in 0..3 {
            for l in 0..3 {
                let mut block = [[0.0; 3]; 3];
                for p in 0..2 {
                    for q in 0..2 {
                        let weight = self.coefficients[k][p] * self.coefficients[l][q];
                        for (r, row) in block.iter_mut().enumerate() {
                            for (c, entry) in row.iter_mut().enumerate() {
                                *entry += weight * h[3 * p + r][3 * q + c];
                            }
                        }
                    }
                }
                for r in 0..3 {
                    for c in 0..3 {
                        hessian[3 * k + r][3 * l + c] = block[r][c];
                    }
                }
            }
        }
        hessian
    }

    /// The Hessian with every negative eigenvalue of the column Hessian clamped to zero before it
    /// is mapped to the vertices, newtons per metre. It is positive semi-definite, and equal to
    /// `hessian` when that is positive semi-definite.
    pub(crate) fn projected_hessian(&self, x: [DVec3; 3]) -> [[f64; 9]; 9] {
        let mut column_hessian = self.column_hessian(&x);
        project_psd(&mut column_hessian);
        self.vertex_hessian(&column_hessian)
    }
}

#[cfg(test)]
mod tests;
