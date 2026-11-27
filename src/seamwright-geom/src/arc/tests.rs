// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `CircleArc`.

use super::*;
use crate::curve_trait::ParamCurve;
use crate::fixtures::{assert_close, assert_point_close};
use glam::{DVec2, dvec2};

/// Length is radius times sweep; bounds include the axis extremes.
#[test]
fn arc_length_is_radius_times_sweep() {
    let a = CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
    assert_close(a.length(), 157.07963267948966, 1e-9);
    assert_point_close(a.end(), dvec2(0.0, 100.0), 1e-9);
    let b = a.bounds();
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(100.0, 100.0), 1e-9);
    assert_eq!(
        CircleArc::new(DVec2::ZERO, 0.0, 0.0, 1.0),
        Err(GeomError::Degenerate { what: "zero_size" })
    );
}

/// Centre, radius and direction come out of three points.
#[test]
fn arc_through_three_points_finds_centre_and_direction() {
    let a = CircleArc::from_three_points(dvec2(100.0, 0.0), dvec2(0.0, 100.0), dvec2(-100.0, 0.0))
        .unwrap();
    assert_point_close(a.centre, DVec2::ZERO, 1e-9);
    assert_close(a.radius, 100.0, 1e-9);
    assert_close(a.sweep, std::f64::consts::PI, 1e-9);
    let cw = CircleArc::from_three_points(dvec2(-100.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 0.0))
        .unwrap();
    assert_close(cw.sweep, -std::f64::consts::PI, 1e-9);
    assert_eq!(
        CircleArc::from_three_points(dvec2(0.0, 0.0), dvec2(1.0, 1.0), dvec2(2.0, 2.0)),
        Err(GeomError::Degenerate {
            what: "collinear_points"
        })
    );
}

/// Bad arguments give typed errors.
#[test]
fn arc_refuses_bad_input() {
    assert_eq!(
        CircleArc::new(DVec2::ZERO, 1.0, 0.0, 1e-7),
        Err(GeomError::Degenerate {
            what: "zero_length"
        })
    );
    assert_eq!(
        CircleArc::new(DVec2::ZERO, f64::NAN, 0.0, 1.0),
        Err(GeomError::NonFinite)
    );
    assert_eq!(
        CircleArc::from_three_points(dvec2(0.0, 0.0), dvec2(0.0, 0.0), dvec2(2.0, 2.0)),
        Err(GeomError::Degenerate {
            what: "coincident_points"
        })
    );
}

/// Split halves meet and reversal swaps the ends; tangent follows the sweep direction.
#[test]
fn arc_split_reverse_and_tangent() {
    let a = CircleArc::new(dvec2(5.0, 5.0), 10.0, 0.5, 2.0).unwrap();
    let (p, q) = a.split(0.3);
    assert_point_close(p.end(), q.start(), 1e-9);
    assert_point_close(q.end(), a.end(), 1e-9);
    assert_point_close(a.reversed().start(), a.end(), 1e-9);
    assert_point_close(a.reversed().end(), a.start(), 1e-9);
    assert_point_close(
        CircleArc::new(DVec2::ZERO, 1.0, 0.0, 1.0)
            .unwrap()
            .tangent(0.0)
            .unwrap(),
        dvec2(0.0, 1.0),
        1e-12,
    );
}

/// A sweep of more than a full turn bounds the whole circle; an arc through no extreme does not.
#[test]
fn arc_bounds_cover_full_turn_and_small_arc() {
    let full = CircleArc::new(DVec2::ZERO, 10.0, 0.3, 7.0)
        .unwrap()
        .bounds();
    assert_point_close(full.min, dvec2(-10.0, -10.0), 1e-9);
    assert_point_close(full.max, dvec2(10.0, 10.0), 1e-9);
    let small = CircleArc::new(DVec2::ZERO, 10.0, 0.1, 0.2)
        .unwrap()
        .bounds();
    assert!(small.max.x < 10.0 && small.min.y > 0.0);
}
