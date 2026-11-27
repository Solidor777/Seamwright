// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `CubicBez`.

use super::*;
use crate::curve::Curve;
use crate::fixtures::{assert_close, assert_point_close, asymmetric, symmetric};
use glam::dvec2;

/// The box of an arch includes its interior extremum, not just the end points.
#[test]
fn exact_bounds_include_curve_extrema() {
    let b = symmetric().bounds();
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(100.0, 75.0), 1e-9);
}

/// A control point on its end point still gives a tangent, towards the next distinct point.
#[test]
fn collapsed_handles_still_give_a_tangent() {
    let c = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(0.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(100.0, 0.0),
    )
    .unwrap();
    assert_point_close(c.tangent(0.0).unwrap(), dvec2(1.0, 1.0).normalize(), 1e-9);
    assert!(Curve::Cubic(c).length() > 0.0);
    let d = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 0.0),
    )
    .unwrap();
    assert_point_close(d.tangent(1.0).unwrap(), dvec2(0.0, -1.0), 1e-9);
}

/// The halves meet and their lengths add up to the whole.
#[test]
fn split_halves_rejoin_and_keep_length() {
    let (a, b) = asymmetric().split(0.3);
    assert_point_close(a.end(), b.start(), 1e-12);
    assert_close(
        Curve::Cubic(a).length() + Curve::Cubic(b).length(),
        183.05037020450067,
        1e-6,
    );
}

/// Reversal swaps the ends.
#[test]
fn reversal_swaps_the_ends() {
    let c = asymmetric();
    assert_point_close(c.reversed().start(), c.end(), 0.0);
    assert_point_close(c.reversed().eval(0.25), c.eval(0.75), 1e-12);
}

/// Coincident points and non-finite coordinates are refused.
#[test]
fn cubic_refuses_collapsed_and_non_finite_input() {
    assert_eq!(
        CubicBez::new(
            dvec2(1.0, 1.0),
            dvec2(1.0, 1.0),
            dvec2(1.0, 1.0),
            dvec2(1.0, 1.0)
        ),
        Err(GeomError::Degenerate {
            what: "coincident_points"
        })
    );
    assert_eq!(
        CubicBez::new(DVec2::ZERO, DVec2::X, dvec2(f64::INFINITY, 0.0), DVec2::Y),
        Err(GeomError::NonFinite)
    );
}
