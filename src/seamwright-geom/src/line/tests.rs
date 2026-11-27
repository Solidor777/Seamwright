// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `LineSeg`.

use super::*;
use crate::curve_trait::ParamCurve;
use crate::fixtures::assert_point_close;
use glam::dvec2;

/// Zero-length and non-finite ends are refused.
#[test]
fn line_segment_refuses_zero_length_and_non_finite_ends() {
    assert_eq!(
        LineSeg::new(dvec2(1.0, 1.0), dvec2(1.0, 1.0 + 1e-7)),
        Err(GeomError::Degenerate {
            what: "zero_length"
        })
    );
    assert_eq!(
        LineSeg::new(dvec2(f64::NAN, 0.0), dvec2(1.0, 0.0)),
        Err(GeomError::NonFinite)
    );
}

/// Length, evaluation, tangent, split and reversal of a 3-4-5 segment.
#[test]
fn line_length_and_evaluation_are_exact() {
    let l = LineSeg::new(dvec2(0.0, 0.0), dvec2(30.0, 40.0)).unwrap();
    assert_eq!(l.length(), 50.0);
    assert_point_close(l.eval(0.2), dvec2(6.0, 8.0), 1e-12);
    assert_point_close(l.tangent(0.7).unwrap(), dvec2(0.6, 0.8), 1e-12);
    let (a, b) = l.split(0.25);
    assert_point_close(a.end(), b.start(), 0.0);
    assert_point_close(l.reversed().start(), dvec2(30.0, 40.0), 0.0);
}

/// A parameter outside [0, 1] is clamped.
#[test]
fn line_parameter_is_clamped() {
    let l = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    assert_point_close(l.eval(-3.0), dvec2(0.0, 0.0), 0.0);
    assert_point_close(l.eval(9.0), dvec2(10.0, 0.0), 0.0);
    assert_point_close(l.bounds().max, dvec2(10.0, 0.0), 0.0);
}
