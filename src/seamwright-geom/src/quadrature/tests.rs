// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `integrate`.

use super::*;
use crate::fixtures::assert_close;

/// A smooth integrand reaches the requested tolerance.
#[test]
fn sine_over_half_a_period_is_two() {
    assert_close(
        integrate(|x| x.sin(), 0.0, std::f64::consts::PI, 1e-12),
        2.0,
        1e-11,
    );
}

/// A square-root singularity of the derivative at both ends still converges.
#[test]
fn half_disc_area_handles_endpoint_singularities() {
    assert_close(
        integrate(|x| (1.0 - x * x).sqrt(), -1.0, 1.0, 1e-10),
        std::f64::consts::FRAC_PI_2,
        1e-8,
    );
}
