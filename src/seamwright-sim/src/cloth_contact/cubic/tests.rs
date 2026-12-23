// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the cubic barrier.

use super::{curvature, energy, gradient};

/// The barrier width used by the tests, metres.
const GHAT_M: f64 = 1e-3;

/// The half width of the central differences, metres.
const DELTA_M: f64 = 1e-9;

#[test]
fn the_barrier_at_the_offset_has_its_reference_values() {
    // Pass: at a gap of 0 above the offset the energy is 2 ghat^2 / 3, the gradient is -2 ghat and
    // the curvature is 4, each within 1e-12 relative.
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
    assert!(near(energy(0.0, GHAT_M), 2.0 * GHAT_M * GHAT_M / 3.0));
    assert!(near(gradient(0.0, GHAT_M), -2.0 * GHAT_M));
    assert!(near(curvature(0.0, GHAT_M), 4.0));
}

#[test]
fn the_barrier_vanishes_from_its_width_on() {
    // Pass: energy, gradient and curvature are exactly 0 at a gap of ghat and of 2 ghat.
    for g in [GHAT_M, 2.0 * GHAT_M] {
        assert_eq!(energy(g, GHAT_M), 0.0);
        assert_eq!(gradient(g, GHAT_M), 0.0);
        assert_eq!(curvature(g, GHAT_M), 0.0);
    }
}

#[test]
fn the_barrier_gradient_and_curvature_match_finite_differences() {
    // Pass: at 10 gaps in (0, ghat), the central difference of the energy over DELTA_M matches the
    // gradient, and the central difference of the gradient matches the curvature, each within 1e-5
    // relative.
    for i in 0..10 {
        let g = GHAT_M * (i as f64 + 0.5) / 10.0;
        let slope = (energy(g + DELTA_M, GHAT_M) - energy(g - DELTA_M, GHAT_M)) / (2.0 * DELTA_M);
        let want = gradient(g, GHAT_M);
        assert!((slope - want).abs() <= 1e-5 * want.abs(), "gradient at {g}");
        let bend =
            (gradient(g + DELTA_M, GHAT_M) - gradient(g - DELTA_M, GHAT_M)) / (2.0 * DELTA_M);
        let want = curvature(g, GHAT_M);
        assert!((bend - want).abs() <= 1e-5 * want.abs(), "curvature at {g}");
    }
}
