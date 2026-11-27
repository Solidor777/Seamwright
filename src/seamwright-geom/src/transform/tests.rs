// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `the transform helpers`.

use super::*;
use crate::fixtures::assert_point_close;
use glam::{DVec2, dvec2};

/// Pivot stays fixed; rotation, scaling and reflection move other points as expected.
#[test]
fn transforms_about_a_pivot_keep_the_pivot_fixed() {
    let pivot = dvec2(10.0, 20.0);
    let r = rotation_about(pivot, std::f64::consts::FRAC_PI_2);
    assert_point_close(r.transform_point2(pivot), pivot, 1e-12);
    assert_point_close(
        r.transform_point2(dvec2(11.0, 20.0)),
        dvec2(10.0, 21.0),
        1e-12,
    );
    let s = scale_about(pivot, 2.0, 3.0);
    assert_point_close(
        s.transform_point2(dvec2(11.0, 21.0)),
        dvec2(12.0, 23.0),
        1e-12,
    );
    let m = reflection_across(dvec2(0.0, 0.0), dvec2(0.0, 1.0)).unwrap();
    assert_point_close(m.transform_point2(dvec2(5.0, 7.0)), dvec2(-5.0, 7.0), 1e-12);
    assert_eq!(
        reflection_across(DVec2::ZERO, DVec2::ZERO),
        Err(GeomError::Degenerate {
            what: "zero_length"
        })
    );
}

/// A reflection about an offset oblique axis fixes points on the axis.
#[test]
fn reflection_fixes_points_on_the_axis() {
    let m = reflection_across(dvec2(1.0, 1.0), dvec2(1.0, 1.0)).unwrap();
    assert_point_close(m.transform_point2(dvec2(4.0, 4.0)), dvec2(4.0, 4.0), 1e-12);
    assert_point_close(m.transform_point2(dvec2(2.0, 1.0)), dvec2(1.0, 2.0), 1e-12);
    assert_eq!(
        reflection_across(DVec2::ZERO, dvec2(f64::NAN, 1.0)),
        Err(GeomError::NonFinite)
    );
}
