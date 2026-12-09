// SPDX-License-Identifier: GPL-3.0-only
//! Contact of a cloth vertex with the placed primitives: a penalty energy on the signed distance
//! and a lagged smoothed Coulomb friction energy, with gradients and Hessians in SI units
//! (metres, kilograms, seconds, newtons, joules).
//!
//! Sources: the penalty is the one-sided quadratic of the signed distance to a collision
//! thickness; its Hessian keeps the Gauss-Newton part k n nT, which is exact on flat faces and
//! positive semi-definite on curved ones. The friction is the lagged smoothed Coulomb potential
//! of Li, Ferguson, Schneider, Langlois, Zorin, Panozzo, Jiang and Kaufman 2020, "Incremental
//! Potential Contact: intersection- and inversion-free large deformation dynamics", section 5.

use crate::Fabric;
use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::Solid;

/// The contact stiffness per kilogram of vertex mass, in newtons per metre per kilogram (s^-2).
/// A vertex at 2 m/s stops within 2 mm.
pub(crate) const CONTACT_STIFFNESS_PER_KG: f64 = 1.0e6;

/// The speed below which friction is smoothed, in metres per second.
pub(crate) const FRICTION_SMOOTHING_M_S: f64 = 1.0e-3;

/// Millimetres per metre: the solids are in millimetres and the solver in metres.
const MM_PER_M: f64 = 1000.0;

/// The contact energy of one vertex with its derivatives.
pub(crate) struct Penalty {
    /// Joules.
    pub(crate) energy: f64,
    /// Newtons: the derivative of the energy with respect to the vertex position.
    pub(crate) gradient: DVec3,
    /// Newtons per metre.
    pub(crate) hessian: DMat3,
}

/// The signed distance in metres and the outward unit normal of `solid` at `x` in metres.
fn gap(solid: &Solid, x: DVec3) -> (f64, DVec3) {
    let s = solid.signed_distance(x * MM_PER_M);
    (s.distance / MM_PER_M, s.normal)
}

/// The outer product of `n` with itself.
fn outer(n: DVec3) -> DMat3 {
    DMat3::from_cols(n * n.x, n * n.y, n * n.z)
}

/// The penalty of a vertex of `mass_kg` at `x` (metres) against every solid: for each solid with
/// signed distance d below `thickness_m`, the energy k (thickness - d)^2 / 2 with k the contact
/// stiffness per kilogram times the mass, summed over the solids.
pub(crate) fn penalty(solids: &[Solid], x: DVec3, mass_kg: f64, thickness_m: f64) -> Penalty {
    let k = CONTACT_STIFFNESS_PER_KG * mass_kg;
    let mut out = Penalty {
        energy: 0.0,
        gradient: DVec3::ZERO,
        hessian: DMat3::ZERO,
    };
    for solid in solids {
        let (d, n) = gap(solid, x);
        if d < thickness_m {
            let depth = thickness_m - d;
            out.energy += 0.5 * k * depth * depth;
            out.gradient -= k * depth * n;
            out.hessian += outer(n) * k;
        }
    }
    out
}

/// The friction of one vertex against one solid it touched at the start of a step. The normal
/// force and the tangent plane are frozen at the start position (lagging), so the energy is a
/// function of the tangential slip alone.
pub(crate) struct Friction {
    /// The normal force at the start, newtons.
    normal_force_n: f64,
    /// An orthonormal basis of the tangent plane at the start.
    tangent: [DVec3; 2],
    /// The position at the start of the step, metres.
    start: DVec3,
    /// The Coulomb coefficient, dimensionless.
    coefficient: f64,
    /// The slip below which the energy is smoothed, metres.
    smoothing_m: f64,
}

impl Friction {
    /// One friction term per solid whose signed distance is below the fabric thickness at
    /// `start` (metres), for a vertex of `mass_kg` and a step of `step_s` seconds. The normal
    /// force is the penalty force k (thickness - d) at the start.
    pub(crate) fn lagged(
        solids: &[Solid],
        start: DVec3,
        mass_kg: f64,
        fabric: &Fabric,
        step_s: f64,
    ) -> Vec<Friction> {
        let k = CONTACT_STIFFNESS_PER_KG * mass_kg;
        solids
            .iter()
            .filter_map(|solid| {
                let (d, n) = gap(solid, start);
                if d >= fabric.thickness_m {
                    return None;
                }
                let axis = if n.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
                let t1 = n.cross(axis).normalize();
                let t2 = n.cross(t1);
                Some(Friction {
                    normal_force_n: k * (fabric.thickness_m - d),
                    tangent: [t1, t2],
                    start,
                    coefficient: fabric.friction,
                    smoothing_m: FRICTION_SMOOTHING_M_S * step_s,
                })
            })
            .collect()
    }

    /// The slip in the tangent plane at `x`, metres.
    fn slip(&self, x: DVec3) -> DVec2 {
        let delta = x - self.start;
        DVec2::new(delta.dot(self.tangent[0]), delta.dot(self.tangent[1]))
    }

    /// The smoothed friction magnitude f0 of the slip length `y` (metres), with f0 equal to
    /// `y` from the smoothing length on.
    fn f0(&self, y: f64) -> f64 {
        let e = self.smoothing_m;
        if y >= e {
            y
        } else {
            -y * y * y / (3.0 * e * e) + y * y / e + e / 3.0
        }
    }

    /// The derivative of f0 divided by `y`.
    fn f1(&self, y: f64) -> f64 {
        let e = self.smoothing_m;
        if y >= e {
            1.0 / y
        } else {
            -y / (e * e) + 2.0 / e
        }
    }

    /// The second derivative of f0.
    fn f0_second(&self, y: f64) -> f64 {
        let e = self.smoothing_m;
        if y >= e {
            0.0
        } else {
            -2.0 * y / (e * e) + 2.0 / e
        }
    }

    /// The friction energy at `x` (metres), joules: the Coulomb coefficient times the normal
    /// force times f0 of the slip length.
    pub(crate) fn energy(&self, x: DVec3) -> f64 {
        self.coefficient * self.normal_force_n * self.f0(self.slip(x).length())
    }

    /// The derivative of the energy with respect to `x`, newtons. It opposes the slip.
    pub(crate) fn gradient(&self, x: DVec3) -> DVec3 {
        let u = self.slip(x);
        let along = self.tangent[0] * u.x + self.tangent[1] * u.y;
        along * (self.coefficient * self.normal_force_n * self.f1(u.length()))
    }

    /// The Hessian of the energy with respect to `x`, newtons per metre. It is positive
    /// semi-definite for every slip: f1 and the second derivative of f0 are never negative.
    pub(crate) fn hessian(&self, x: DVec3) -> DMat3 {
        let u = self.slip(x);
        let y = u.length();
        let f1 = self.f1(y);
        let [t1, t2] = self.tangent;
        let mut h = (outer(t1) + outer(t2)) * f1;
        if y > 0.0 {
            let w = (t1 * u.x + t2 * u.y) / y;
            h += outer(w) * (self.f0_second(y) - f1);
        }
        h * (self.coefficient * self.normal_force_n)
    }
}

#[cfg(test)]
mod tests;
