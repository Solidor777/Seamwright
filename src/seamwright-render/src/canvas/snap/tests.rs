// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the snapping helpers.

use glam::dvec2;

use super::constrain_angle;
use crate::fixtures::{assert_close, assert_point_close};

/// The constrained point keeps its distance from the anchor and sits on a multiple of the step.
#[test]
fn constrain_angle_keeps_distance_and_snaps_direction() {
    let c = constrain_angle(
        glam::DVec2::ZERO,
        dvec2(10.0, 9.0),
        std::f64::consts::FRAC_PI_4,
    );
    assert_close(c.x, c.y, 1e-12);
    assert_close(c.length(), dvec2(10.0, 9.0).length(), 1e-12);
    assert_point_close(
        constrain_angle(dvec2(5.0, 5.0), dvec2(5.0, 5.0), 0.1),
        dvec2(5.0, 5.0),
        0.0,
    );
}
