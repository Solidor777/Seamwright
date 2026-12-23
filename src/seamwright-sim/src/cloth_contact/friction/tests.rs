// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the friction of a pair of cloth elements.

use glam::{DVec3, dvec3};

use super::{MIN_SLIP_M, PairFriction};

#[test]
fn the_force_is_the_coulomb_force_for_a_sliding_pair_and_falls_with_the_slip_below_the_smallest() {
    // Pass: with a push of 0.02 N along a gap vector on +Y and a coefficient of 0.41, a gap vector
    // that slipped 0.3 mm along +X (and grew 0.1 mm) in the step gives a gradient of 0.0082 N along
    // +X, and one that slipped a tenth of the smallest slip gives 0.00082 N, each within 1e-12 N.
    let e = dvec3(0.0, 1.5e-3, 0.0);
    let gradient = |slip: DVec3| PairFriction::new(0.02, e, e - slip, 0.41).gradient(e);
    let sliding = gradient(dvec3(3.0e-4, 1.0e-4, 0.0));
    assert!((sliding - DVec3::X * 0.0082).length() < 1e-12, "{sliding}");
    let holding = gradient(DVec3::X * (0.1 * MIN_SLIP_M));
    assert!((holding - DVec3::X * 0.00082).length() < 1e-12, "{holding}");
}
