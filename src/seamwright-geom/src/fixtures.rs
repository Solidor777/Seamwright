// SPDX-License-Identifier: GPL-3.0-only
//! Shared test helpers: tolerance-based comparisons and sample curves.

use crate::cubic::CubicBez;
use glam::{DVec2, dvec2};

/// Asserts that `a` and `b` differ by at most `tol`.
pub(crate) fn assert_close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// Asserts that every coordinate of `a` and `b` differs by at most `tol`.
pub(crate) fn assert_point_close(a: DVec2, b: DVec2, tol: f64) {
    assert!(
        (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// A symmetric arch: its length is 200 mm and its top is at (50, 75) mm.
pub(crate) fn symmetric() -> CubicBez {
    CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(0.0, 100.0),
        dvec2(100.0, 100.0),
        dvec2(100.0, 0.0),
    )
    .unwrap()
}

/// An S-shaped cubic with no symmetry, of length 183.05037020450067 mm.
pub(crate) fn asymmetric() -> CubicBez {
    CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(30.0, 80.0),
        dvec2(120.0, -40.0),
        dvec2(150.0, 50.0),
    )
    .unwrap()
}
