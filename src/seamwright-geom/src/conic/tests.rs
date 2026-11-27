// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `Conic` and `ellipse`.

use super::*;
use crate::curve::Curve;
use crate::fixtures::{assert_close, assert_point_close};
use glam::dvec2;

/// Splitting an ellipse quarter keeps the shape, the end points and the total length.
#[test]
fn conic_split_halves_rejoin_and_keep_length() {
    let quarter = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap()[0];
    let (a, b) = quarter.split(0.5);
    assert_point_close(a.end(), b.start(), 1e-12);
    assert_point_close(a.start(), quarter.start(), 1e-12);
    assert_point_close(b.end(), quarter.end(), 1e-12);
    for half in [a, b] {
        for i in 0..=10 {
            let p = half.eval(i as f64 / 10.0);
            assert_close((p.x / 100.0).powi(2) + (p.y / 50.0).powi(2), 1.0, 1e-9);
        }
    }
    assert_close(
        Curve::Conic(a).length() + Curve::Conic(b).length(),
        Curve::Conic(quarter).length(),
        1e-6,
    );
}

/// The box of an off-centre ellipse quarter reaches the extremum inside the curve.
#[test]
fn conic_bounds_include_interior_extrema() {
    let c = Conic::new(dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0), 1.0).unwrap();
    let b = c.bounds();
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(100.0, 100.0), 1e-9);
    let tilted = ellipse(DVec2::ZERO, 100.0, 50.0, std::f64::consts::FRAC_PI_6).unwrap();
    let boxed = tilted
        .iter()
        .map(|q| q.bounds())
        .reduce(|a, b| a.union(b))
        .unwrap();
    let half_x = (100.0_f64.powi(2) * 0.75 + 50.0_f64.powi(2) * 0.25).sqrt();
    assert_close(boxed.max.x, half_x, 1e-9);
    assert_close(boxed.min.x, -half_x, 1e-9);
}

/// Reversal swaps the ends and keeps the shape.
#[test]
fn conic_reversal_keeps_the_shape() {
    let c = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap()[0];
    assert_point_close(c.reversed().eval(0.3), c.eval(0.7), 1e-12);
}

/// A non-positive or non-finite weight, and non-finite points, are refused.
#[test]
fn conic_refuses_bad_weights_and_points() {
    assert_eq!(
        Conic::new(DVec2::ZERO, DVec2::X, DVec2::Y, f64::NAN),
        Err(GeomError::InvalidParameter { what: "weight" })
    );
    assert_eq!(
        Conic::new(DVec2::ZERO, dvec2(f64::NAN, 0.0), DVec2::Y, 1.0),
        Err(GeomError::NonFinite)
    );
}
