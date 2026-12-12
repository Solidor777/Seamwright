// SPDX-License-Identifier: GPL-3.0-only
//! The pull of a pin on the cloth vertex it holds: a linear spring to the pin's place.
//!
//! Energy: E = k |x - p|^2 / 2 with k the pin's strength and p its place, so the force is
//! k (p - x), the Hessian is k I and the sag of a hung load is load / k. A plain quadratic spring
//! has a constant, positive definite Hessian, which keeps the step a single minimisation (Martin
//! et al. 2011, "Example-based elastic materials"; the same form as the grab spring of the
//! solver). The place is constant during a step, so the spring stays symmetric.

use glam::{DMat3, DVec3};

/// The spring of one pin.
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

#[cfg(test)]
mod tests;
