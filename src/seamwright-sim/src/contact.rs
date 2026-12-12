// SPDX-License-Identifier: GPL-3.0-only
//! Contact of a cloth vertex with the placed primitives and the floor: a penalty energy on the
//! signed distance and a lagged smoothed Coulomb friction energy, with gradients and Hessians in SI units
//! (metres, kilograms, seconds, newtons, joules).
//!
//! Sources: the penalty is the one-sided quadratic of the signed distance to a target distance;
//! its Hessian keeps the Gauss-Newton part k n nT, which is exact on flat faces and positive
//! semi-definite on curved ones. The target is the collision thickness, except that a vertex
//! deeper than the thickness less `MAX_PUSH_M` at the start of a step is pushed at most
//! `MAX_PUSH_M` farther out in that step: a vertex that starts deep inside a solid then comes out
//! at a bounded speed instead of releasing the whole penalty energy of its depth as speed, which
//! launches the cloth. This bounds the depenetration speed in the way of a maximum
//! depenetration velocity in rigid-body contact solvers. The friction is the lagged smoothed Coulomb potential
//! of Li, Ferguson, Schneider, Langlois, Zorin, Panozzo, Jiang and Kaufman 2020, "Incremental
//! Potential Contact: intersection- and inversion-free large deformation dynamics", section 5.
//!
//! The floor is the half-space y < 0 (world millimetres, Y up) and is one more obstacle after the
//! solids: its signed distance is the vertex's y and its normal is +Y. It takes the same target
//! rule, stiffness and friction as a solid, and every list of per-obstacle values has
//! `solids.len() + 1` entries.

use crate::Fabric;
use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::Solid;

/// The contact stiffness per kilogram of vertex mass, in newtons per metre per kilogram (s^-2).
/// A vertex at 2 m/s stops within 0.63 mm. The stiffness must also hold the load the cloth's
/// tension puts on a vertex at a convex edge or corner of a solid, which is not bounded by the
/// vertex's own weight: a 500 mm cotton square draped over a 200 mm cube presses a vertex of
/// 2.7e-5 kg at a top corner with about 0.07 N, about 250 times its weight, which this stiffness
/// holds 0.24 mm past the collision thickness.
pub(crate) const CONTACT_STIFFNESS_PER_KG: f64 = 1.0e7;

/// The farthest the penalty pushes a vertex out of a solid in one step, metres: a depenetration
/// speed of at most 0.24 m/s at the 1/240 s step. A vertex whose load exceeds the contact
/// stiffness times this distance sinks, so it stays well above the loads the stiffness is sized
/// for (0.24 mm at a cube corner).
pub(crate) const MAX_PUSH_M: f64 = 1.0e-3;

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

/// The signed distance in metres and the outward unit normal at `x` (metres) of obstacle `index`:
/// the solid at that index of `solids`, or the floor for the index after the last solid.
fn gap(solids: &[Solid], index: usize, x: DVec3) -> (f64, DVec3) {
    match solids.get(index) {
        Some(solid) => {
            let s = solid.signed_distance(x * MM_PER_M);
            (s.distance / MM_PER_M, s.normal)
        }
        None => (x.y, DVec3::Y),
    }
}

/// The outer product of `n` with itself.
fn outer(n: DVec3) -> DMat3 {
    DMat3::from_cols(n * n.x, n * n.y, n * n.z)
}

/// The target distance of the penalty against each solid and then the floor for a step that
/// starts with the vertex at `start` (metres), metres: the collision thickness `thickness_m`, or
/// the start's signed distance plus `MAX_PUSH_M` when that is smaller.
pub(crate) fn targets(solids: &[Solid], start: DVec3, thickness_m: f64) -> Vec<f64> {
    (0..=solids.len())
        .map(|index| thickness_m.min(gap(solids, index, start).0 + MAX_PUSH_M))
        .collect()
}

/// The penalty of a vertex of `mass_kg` at `x` (metres) against every solid and the floor: for
/// each obstacle with signed distance d below its target distance t (`targets`, metres, one per
/// obstacle), the energy k (t - d)^2 / 2 with k the contact stiffness per kilogram times the
/// mass, summed over the obstacles.
pub(crate) fn penalty(solids: &[Solid], x: DVec3, mass_kg: f64, targets: &[f64]) -> Penalty {
    let k = CONTACT_STIFFNESS_PER_KG * mass_kg;
    let mut out = Penalty {
        energy: 0.0,
        gradient: DVec3::ZERO,
        hessian: DMat3::ZERO,
    };
    for (index, &target) in targets.iter().enumerate() {
        let (d, n) = gap(solids, index, x);
        if d < target {
            let depth = target - d;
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
    /// One friction term per obstacle (solid or floor) the vertex touches at `start` (metres):
    /// outside the obstacle and within the fabric thickness of it. The normal force is the penalty
    /// force k (t - d) at the start, with t the obstacle's entry in `targets` (metres). A vertex
    /// inside a solid or below the floor gets no friction from it: it is not in contact with the surface but intersecting the solid, and
    /// friction from the penalty force there holds the intersection in place. The vertex mass is
    /// `mass_kg` and the step `step_s` seconds.
    pub(crate) fn lagged(
        solids: &[Solid],
        start: DVec3,
        mass_kg: f64,
        fabric: &Fabric,
        step_s: f64,
        targets: &[f64],
    ) -> Vec<Friction> {
        let k = CONTACT_STIFFNESS_PER_KG * mass_kg;
        targets
            .iter()
            .enumerate()
            .filter_map(|(index, &target)| {
                let (d, n) = gap(solids, index, start);
                if d < 0.0 || d >= fabric.thickness_m {
                    return None;
                }
                let axis = if n.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
                let t1 = n.cross(axis).normalize();
                let t2 = n.cross(t1);
                Some(Friction {
                    normal_force_n: k * (target - d),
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
