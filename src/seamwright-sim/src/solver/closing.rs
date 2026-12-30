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
//! The shortening waits for cloth that does not follow. L stops shortening where the pull at the end
//! of the step is the spring's `limit_n` ([`Reel`], solved with the step), so a pin whose spots
//! cannot come nearer pulls with that force however long it waits, and shortens again as soon as
//! they can. L is never lengthened: cloth that is drawn away from the goal meets the spring's whole
//! strength, and a pin that has closed is the plain spring, with no limit on its pull.
//!
//! [`limit_pulls`] sets that limit, and the separate one on the part of a pull that the split
//! shares unevenly, from the weights of the pieces. Each is needed: without the first a pull grows
//! for as long as the cloth is stuck, and without the second the pins of a pair caught on a solid
//! together push it with many times its weight and throw it.

use glam::DVec3;

use super::{PinForce, SolverPin};
use crate::energy::Reel;

/// The pull at which a pin stops shortening, over the weight that can hang from it: one weight to
/// carry it when no other pin does, and one more to set it in motion or to drag it over a surface
/// with a friction coefficient of up to 1.
pub(super) const WAITING_PULL_IN_WEIGHTS: f64 = 2.0;

/// The speed at which a pin's rest length shortens while the cloth follows, metres per second of
/// the run.
pub(super) const CLOSING_SPEED_M_S: f64 = 0.25;

/// Sets the limits of the pulls of `pins` from `weights_n`, the weight of each piece in newtons.
/// `pieces` holds, for each pin, the piece of its held point and the piece of its goal, which is the
/// held piece again for a goal that is not cloth.
///
/// A pin stops shortening at `WAITING_PULL_IN_WEIGHTS` times the weight that can hang from it:
/// every piece joined to it by pins between pieces, directly or through other pieces, less the
/// lighter of its own two pieces when it joins two, since one of them is on the side that holds.
/// For a pair that is the weight of the heavier piece. The split shares at most the mean, over the
/// pin's two pieces, of the piece's weight over the number of pins on it: the pins between two
/// pieces then push the pair with at most the pair's weight.
pub(super) fn limit_pulls(pins: &mut [SolverPin], pieces: &[[usize; 2]], weights_n: &[f64]) {
    let shares_n: Vec<f64> = (0..weights_n.len())
        .map(|piece| {
            let on_piece = pieces.iter().filter(|on| on.contains(&piece)).count();
            weights_n[piece] / on_piece.max(1) as f64
        })
        .collect();
    // The group of each piece: pieces that pins join, directly or through others, share a number.
    let mut groups: Vec<usize> = (0..weights_n.len()).collect();
    for &[held, goal] in pieces {
        let (kept, joined) = (groups[held], groups[goal]);
        for group in groups.iter_mut().filter(|group| **group == joined) {
            *group = kept;
        }
    }
    for (pin, &[held, goal]) in pins.iter_mut().zip(pieces) {
        let lighter = if weights_n[held] < weights_n[goal] {
            held
        } else {
            goal
        };
        let hanging_n: f64 = (0..weights_n.len())
            .filter(|&piece| groups[piece] == groups[held] && (held == goal || piece != lighter))
            .map(|piece| weights_n[piece])
            .sum();
        pin.reel().limit_n = WAITING_PULL_IN_WEIGHTS * hanging_n;
        if let PinForce::Pull(pull) = &mut pin.force {
            pull.uneven_limit_n = 0.5 * (shares_n[held] + shares_n[goal]);
        }
    }
}

impl SolverPin {
    /// The held point less its goal at the positions `x` (metres), metres.
    fn gap(&self, x: &[DVec3]) -> DVec3 {
        match &self.force {
            PinForce::Spring(spring) => spring.gap(x),
            PinForce::Pull(pull) => pull.gap(x),
        }
    }

    /// The spring.
    fn reel(&mut self) -> &mut Reel {
        match &mut self.force {
            PinForce::Spring(spring) => &mut spring.reel,
            PinForce::Pull(pull) => &mut pull.reel,
        }
    }

    /// Sets the rest length from the positions `x` (metres) of a solver being built, whose pins
    /// have their sides chosen.
    pub(super) fn start_closing(&mut self, x: &[DVec3]) {
        let gap = self.gap(x).length();
        let pull_n = self.pull_n;
        start_reel(self.reel(), gap, pull_n);
    }

    /// Sets how far the rest length may shorten in a step that is to cover `step_s` seconds from
    /// the positions `x` (metres).
    pub(super) fn close(&mut self, x: &[DVec3], step_s: f64) {
        let gap = self.gap(x).length();
        shorten_reel(self.reel(), gap, step_s);
    }

    /// Whether the pin still has a rest length and shortened it at the closing speed in the last
    /// step. A pin that waits for the cloth is not closing, so cloth it cannot move can come to rest.
    pub(super) fn is_closing(&self) -> bool {
        let rest_m = match &self.force {
            PinForce::Spring(spring) => spring.reel.rest_m,
            PinForce::Pull(pull) => pull.reel.rest_m,
        };
        !self.waits && rest_m > 0.0
    }

    /// Records the rest length and the pull at the positions `x` (metres) a step ended at.
    pub(super) fn record_pull(&mut self, x: &[DVec3]) {
        let gap = self.gap(x).length();
        (self.waits, self.pull_n) = settle_reel(self.reel(), gap);
    }
}

/// Sets the rest length of a spring that has not stepped, with a gap of `gap_m` metres, so that it
/// pulls with `pull_n` newtons: 0 when the gap alone does not give that pull.
pub(super) fn start_reel(reel: &mut Reel, gap_m: f64, pull_n: f64) {
    reel.rest_m = if reel.strength_n_m > 0.0 {
        (gap_m - pull_n / reel.strength_n_m).max(0.0)
    } else {
        gap_m
    };
    reel.from_m = reel.rest_m;
}

/// Sets how far `reel`'s rest length may shorten in a step that is to cover `step_s` seconds and
/// starts with a gap of `gap_m` metres.
pub(super) fn shorten_reel(reel: &mut Reel, gap_m: f64, step_s: f64) {
    reel.from_m = reel.rest_m.min(gap_m);
    reel.rest_m = (reel.from_m - CLOSING_SPEED_M_S * step_s).max(0.0);
}

/// Records `reel`'s rest length after a step that ended with a gap of `gap_m` metres: whether the
/// shortening waited at the pull's limit, and the pull, newtons.
pub(super) fn settle_reel(reel: &mut Reel, gap_m: f64) -> (bool, f64) {
    let rest = reel.rest_at(gap_m);
    let waits = rest > reel.rest_m;
    (reel.rest_m, reel.from_m) = (rest, rest);
    (waits, (reel.strength_n_m * (gap_m - rest)).max(0.0))
}
