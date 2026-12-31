// SPDX-License-Identifier: GPL-3.0-only
//! How hard a pin may pull and the mass it moves: [`limit_pulls`] sets, from the weights of the
//! pieces, the far pull of each pin's `PullLaw`, the mass its damping reads and the separate limit
//! on the part of a pull that the split shares unevenly. Each is needed: without the far pull a
//! pull of a strong pin grows with its distance, without the damping several pins that close at
//! once throw a pair up off a solid, and without the split's limit the pins of a pair caught on a
//! solid together push it with many times its weight and throw it.

use super::{GRAVITY_M_S2, PinForce, SolverPin};

/// The far pull of a pin, over the weight that can hang from it: one weight to carry it when no
/// other pin does, and one more to set it in motion or to drag it over a surface with a friction
/// coefficient of up to 1.
pub(super) const FAR_PULL_IN_WEIGHTS: f64 = 2.0;

/// Sets the limits of the pulls of `pins` and the masses they move from `weights_n`, the weight of
/// each piece in newtons.
/// `pieces` holds, for each pin, the piece of its held point and the piece of its goal, which is the
/// held piece again for a goal that is not cloth.
///
/// A pin's far pull is `FAR_PULL_IN_WEIGHTS` times the weight that can hang from it:
/// every piece joined to it by pins between pieces, directly or through other pieces, less the
/// lighter of its own two pieces when it joins two, since one of them is on the side that holds.
/// For a pair that is the weight of the heavier piece. The split shares at most the mean, over the
/// pin's two pieces, of the piece's weight over the number of pins on it: the pins between two
/// pieces then push the pair with at most the pair's weight.
///
/// The mass a pin moves is the held piece's weight over gravity and over the number of pins on it.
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
        let far_n = FAR_PULL_IN_WEIGHTS * hanging_n;
        let law = match &mut pin.force {
            PinForce::Spring(spring) => &mut spring.law,
            PinForce::Pull(pull) => {
                pull.uneven_limit_n = 0.5 * (shares_n[held] + shares_n[goal]);
                &mut pull.law
            }
        };
        law.far_n = far_n;
        law.mass_kg = shares_n[held] / GRAVITY_M_S2;
    }
}
