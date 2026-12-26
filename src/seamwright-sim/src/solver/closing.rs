// SPDX-License-Identifier: GPL-3.0-only
//! How a pin closes the distance between its held point and its goal.
//!
//! A pin whose held point starts away from its goal would pull with its strength times the whole
//! distance at once. Its spring instead has a rest length L that starts at the distance and
//! shortens at `CLOSING_SPEED_M_S`, so the goal is reached at that speed. L also drops to the
//! distance whenever the cloth is nearer than L, so it never pushes the cloth away for more than
//! one step. A pin that already pulls starts with the rest length that gives its pull, L = distance
//! - pull / strength, so a rebuilt solver leaves resting cloth where it is.

use glam::DVec3;

use super::{PinForce, SolverPin};

/// The speed at which a pin's rest length shortens, metres per second of the run.
pub(super) const CLOSING_SPEED_M_S: f64 = 0.25;

impl SolverPin {
    /// The held point less its goal at the positions `x` (metres), metres.
    fn gap(&self, x: &[DVec3]) -> DVec3 {
        match &self.force {
            PinForce::Spring(spring) => spring.gap(x),
            PinForce::Pull(pull) => pull.gap(x),
        }
    }

    /// The strength, newtons per metre, and the rest length, metres.
    fn spring(&mut self) -> (f64, &mut f64) {
        match &mut self.force {
            PinForce::Spring(spring) => (spring.strength_n_m, &mut spring.rest_m),
            PinForce::Pull(pull) => (pull.strength_n_m, &mut pull.rest_m),
        }
    }

    /// Sets the rest length from the positions `x` (metres) of a solver being built, whose pins
    /// have their sides chosen.
    pub(super) fn start_closing(&mut self, x: &[DVec3]) {
        let gap = self.gap(x);
        let pull_n = self.pull_n;
        let (strength, rest) = self.spring();
        *rest = if strength > 0.0 {
            (gap.length() - pull_n / strength).max(0.0)
        } else {
            gap.length()
        };
    }

    /// Shortens the rest length for a step that is to cover `step_s` seconds from the positions
    /// `x` (metres).
    pub(super) fn close(&mut self, x: &[DVec3], step_s: f64) {
        let gap = self.gap(x).length();
        let (_, rest) = self.spring();
        *rest = (rest.min(gap) - CLOSING_SPEED_M_S * step_s).max(0.0);
    }

    /// Whether the pin still has a rest length.
    pub(super) fn is_closing(&self) -> bool {
        match &self.force {
            PinForce::Spring(spring) => spring.rest_m > 0.0,
            PinForce::Pull(pull) => pull.rest_m > 0.0,
        }
    }

    /// Records the pull at the positions `x` (metres) a step ended at.
    pub(super) fn record_pull(&mut self, x: &[DVec3]) {
        let gap = self.gap(x).length();
        let (strength, rest) = self.spring();
        self.pull_n = (strength * (gap - *rest)).max(0.0);
    }
}
