// SPDX-License-Identifier: GPL-3.0-only
//! How a pin closes the distance between its held point and its goal.
//!
//! A pin whose held point starts away from its goal would pull with its strength times the whole
//! distance at once. Its spring instead has a rest length L that starts at the distance and
//! shortens at `CLOSING_SPEED_M_S`, so the goal is reached at that speed. L also drops to the
//! distance whenever the cloth is nearer than L, so it never pushes the cloth away for more than
//! one step. A pin that already pulls starts with the rest length that gives its pull, L = distance
//! - pull / strength, so a rebuilt solver leaves resting cloth where it is.
//!
//! A pin to cloth that has a level part of its starting distance also gets a [`Guide`] along it,
//! which sets how the two sides share that part. The guide holds while L is above 0 and fades over
//! `GUIDE_FADE_S` after, so the sides are let go without a jolt.

use glam::DVec3;

use super::{PinForce, SolverPin};
use crate::energy::Guide;

/// The speed at which a pin's rest length shortens, metres per second of the run.
pub(super) const CLOSING_SPEED_M_S: f64 = 0.25;

/// The time over which a guide fades once its pin's rest length is 0, seconds.
pub(super) const GUIDE_FADE_S: f64 = 0.25;

/// The shortest level part of a starting gap that gets a guide, metres: a shorter one has no
/// direction worth holding.
pub(super) const GUIDE_LEAST_GAP_M: f64 = 0.001;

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

    /// Sets the rest length, and for a pin to cloth the guide, from the positions `x` (metres) of
    /// a solver being built, whose pins have their sides chosen.
    pub(super) fn start_closing(&mut self, x: &[DVec3]) {
        let gap = self.gap(x);
        let (pull_n, split) = (self.pull_n, self.split);
        let (strength, rest) = self.spring();
        *rest = if strength > 0.0 {
            (gap.length() - pull_n / strength).max(0.0)
        } else {
            gap.length()
        };
        let closing = *rest > 0.0;
        let level = DVec3::new(gap.x, 0.0, gap.z);
        if let PinForce::Pull(pull) = &mut self.force
            && closing
            && level.length() >= GUIDE_LEAST_GAP_M
        {
            let direction = level.normalize();
            pull.guide = Some(Guide {
                direction,
                split,
                start_m: pull.guide_value(x, split, direction),
                strength_n_m: pull.strength_n_m,
            });
        }
    }

    /// Shortens the rest length for a step that is to cover `step_s` seconds from the positions
    /// `x` (metres), and fades the guide of a pin whose rest length is 0.
    pub(super) fn close(&mut self, x: &[DVec3], step_s: f64) {
        let gap = self.gap(x).length();
        let (strength, rest) = self.spring();
        *rest = (rest.min(gap) - CLOSING_SPEED_M_S * step_s).max(0.0);
        if *rest > 0.0 {
            return;
        }
        let PinForce::Pull(pull) = &mut self.force else {
            return;
        };
        let Some(guide) = &mut pull.guide else {
            return;
        };
        self.faded_s += step_s;
        // The margin absorbs the rounding of a sum of step times.
        if self.faded_s > GUIDE_FADE_S - 1e-9 {
            pull.guide = None;
        } else {
            guide.strength_n_m = strength * (1.0 - self.faded_s / GUIDE_FADE_S);
        }
    }

    /// Whether the pin still has a rest length or a guide.
    pub(super) fn is_closing(&self) -> bool {
        match &self.force {
            PinForce::Spring(spring) => spring.rest_m > 0.0,
            PinForce::Pull(pull) => pull.rest_m > 0.0 || pull.guide.is_some(),
        }
    }

    /// Records the pull at the positions `x` (metres) a step ended at.
    pub(super) fn record_pull(&mut self, x: &[DVec3]) {
        let gap = self.gap(x).length();
        let (strength, rest) = self.spring();
        self.pull_n = (strength * (gap - *rest)).max(0.0);
    }
}
