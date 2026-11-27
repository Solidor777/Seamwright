// SPDX-License-Identifier: GPL-3.0-only
//! Shared test helpers: tolerance-based comparisons.

use glam::DVec2;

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
