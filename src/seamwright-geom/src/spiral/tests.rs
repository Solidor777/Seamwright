// SPDX-License-Identifier: GPL-3.0-only
//! Tests of Archimedean spirals.

use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::fixtures::{assert_close, assert_point_close};
use crate::spiral::{archimedean_length, archimedean_spiral, archimedean_turns_for_length};
use glam::{DVec2, dvec2};

/// The cubic chain matches the closed-form length and the exact spiral points.
#[test]
fn spiral_length_matches_the_closed_form() {
    assert_close(archimedean_length(20.0, 10.0, 3.0), 660.4630900926562, 1e-9);
    let s = archimedean_spiral(DVec2::ZERO, 20.0, 10.0, 3.0, false).unwrap();
    assert_eq!(s.len(), 24);
    let total: f64 = s.iter().map(|c| Curve::Cubic(*c).length()).sum();
    assert_close(total, 660.4630900926562, 0.05);
    assert_point_close(s[0].p0, dvec2(20.0, 0.0), 1e-12);
    assert_point_close(s[23].p3, dvec2(50.0, 0.0), 1e-9);
    for (k, c) in s.iter().enumerate() {
        let theta = (k as f64 + 0.5) * std::f64::consts::FRAC_PI_4;
        let r = 20.0 + 10.0 * theta / std::f64::consts::TAU;
        let exact = dvec2(r * theta.cos(), r * theta.sin());
        assert!(Curve::Cubic(*c).closest(exact).distance < 0.05);
    }
    let cw = archimedean_spiral(DVec2::ZERO, 20.0, 10.0, 1.0, true).unwrap();
    assert!(cw[0].eval(0.5).y < 0.0);
}

/// The turn solver inverts the length, and a zero pitch is refused.
#[test]
fn turns_for_length_inverts_the_length() {
    assert_close(
        archimedean_turns_for_length(20.0, 10.0, 660.4630900926562).unwrap(),
        3.0,
        1e-9,
    );
    assert_eq!(
        archimedean_spiral(DVec2::ZERO, 20.0, 0.0, 1.0, false),
        Err(GeomError::InvalidParameter { what: "pitch" })
    );
}
