// SPDX-License-Identifier: GPL-3.0-only
// File: friction.hpp
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/energy/model/friction.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! The friction of a pair of cloth elements: a quadratic of the slip of the gap vector whose
//! stiffness is held for one Newton iteration.
//!
//! Source: the friction of the open reference solver of Ando 2024, "A Cubic Barrier with
//! Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on Graphics 43, 6). The stiffness is
//! the Coulomb limit over the slip at the iterate, so the force at the iterate is the Coulomb force
//! of a sliding pair, and the matrix resists the slip in every tangent direction. Chosen over the
//! smoothed Coulomb potential that the solids and the floor use (`Friction` in `contact`), whose
//! matrix is stiff below a slip of 4 micrometres in a step and has no stiffness along the slip
//! above it. With that potential, 200 Fitting steps move a 200 mm square in free fall with a pin of
//! 100,000 N/m across it 1,002 mm up: the swept check cuts every move to a small share, and the cut
//! holds back the fall as well. With this quadratic it ends 1.3 mm from the square with no pin.

use glam::{DMat3, DVec3};

/// The smallest slip the stiffness is worked out from, metres. A pair that slips less in a step is
/// held by a spring instead of the Coulomb force.
const MIN_SLIP_M: f64 = 1.0e-5;

/// The friction of one pair, held while the line search of one Newton iteration runs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PairFriction {
    /// The projection onto the plane normal to the gap vector at the iterate.
    projection: DMat3,
    /// The stiffness against slip, newtons per metre.
    stiffness: f64,
    /// The gap vector at the start of the step, metres.
    start: DVec3,
}

impl PairFriction {
    /// The friction of a pair with the gap vector `e` at the iterate and `start` at the start of the
    /// step (metres), pushed apart along `e` with `push_n` newtons, for the Coulomb `coefficient`.
    /// `e` must not be zero.
    pub(crate) fn new(push_n: f64, e: DVec3, start: DVec3, coefficient: f64) -> PairFriction {
        let normal = e.normalize();
        let projection = DMat3::IDENTITY
            - DMat3::from_cols(normal * normal.x, normal * normal.y, normal * normal.z);
        let slip = (projection * (e - start)).length();
        PairFriction {
            projection,
            stiffness: coefficient * push_n / slip.max(MIN_SLIP_M),
            start,
        }
    }

    /// The energy at the gap vector `e` (metres), joules: half the stiffness times the squared slip.
    pub(crate) fn energy(&self, e: DVec3) -> f64 {
        0.5 * self.stiffness * (self.projection * (e - self.start)).length_squared()
    }

    /// The derivative of the energy with respect to the gap vector at `e` (metres), newtons. It
    /// points along the slip.
    pub(crate) fn gradient(&self, e: DVec3) -> DVec3 {
        self.projection * (e - self.start) * self.stiffness
    }

    /// The Hessian of the energy, newtons per metre: the stiffness times the projection, positive
    /// semi-definite.
    pub(crate) fn hessian(&self) -> DMat3 {
        self.projection * self.stiffness
    }
}

#[cfg(test)]
mod tests;
