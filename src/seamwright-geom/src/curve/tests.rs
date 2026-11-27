// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `Curve`, its lengths and its closest-point search.

use super::*;
use crate::arc::CircleArc;
use crate::conic::{Conic, ellipse};
use crate::cubic::CubicBez;
use crate::fixtures::{assert_close, assert_point_close, asymmetric, symmetric};
use glam::{DAffine2, dvec2};

/// Length, partial length and point-at-length of an arch have closed forms.
#[test]
fn cubic_length_matches_the_analytic_value() {
    let c = Curve::Cubic(symmetric());
    assert_close(c.length(), 200.0, 1e-9);
    assert_close(c.length_between(0.0, 0.25), 59.375, 1e-9);
    assert_point_close(
        c.eval(c.t_at_length(100.0).unwrap()),
        dvec2(50.0, 75.0),
        1e-9,
    );
}

/// An S-shaped cubic matches values computed with high-precision quadrature.
#[test]
fn asymmetric_cubic_length_matches_a_high_precision_reference() {
    let c = Curve::Cubic(asymmetric());
    assert_close(c.length(), 183.05037020450067, 1e-6);
    let t = c.t_at_length(100.0).unwrap();
    assert_close(t, 0.5552320390537285, 1e-6);
    assert_point_close(
        c.eval(t),
        dvec2(84.92154827156838, 18.465_157_378_600_81),
        1e-5,
    );
}

/// A quarter-circle conic stays on the circle and has the exact arc length.
#[test]
fn a_quarter_circle_conic_is_exact() {
    let arc = CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
    let conics = arc.to_conics();
    assert_eq!(conics.len(), 1);
    let c = Curve::Conic(conics[0]);
    for i in 0..=10 {
        assert_close(c.eval(i as f64 / 10.0).length(), 100.0, 1e-9);
    }
    assert_close(c.length(), 157.07963267948966, 1e-6);
    assert_point_close(
        c.eval(c.t_at_length(50.0).unwrap()),
        dvec2(87.75825618903727, 47.942_553_860_420_3),
        1e-6,
    );
    assert_eq!(
        CircleArc::new(DVec2::ZERO, 10.0, 0.0, 3.0 * std::f64::consts::PI)
            .unwrap()
            .to_conics()
            .len(),
        6
    );
}

/// The four quarters of an ellipse add up to the elliptic-integral perimeter.
#[test]
fn ellipse_perimeter_matches_the_elliptic_integral() {
    let quarters = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap();
    let total: f64 = quarters.iter().map(|q| Curve::Conic(*q).length()).sum();
    assert_close(total, 484.4224110273838, 1e-6);
    assert_point_close(quarters[0].p0, dvec2(100.0, 0.0), 1e-12);
    assert_point_close(quarters[0].p2, dvec2(0.0, 50.0), 1e-12);
}

/// An affine map keeps a conic on the mapped ellipse.
#[test]
fn affine_transform_of_a_conic_stays_exact() {
    let q = Curve::Conic(ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap()[1]);
    let s = q.transformed(&DAffine2::from_scale(dvec2(2.0, 1.0)));
    for i in 0..=10 {
        let p = s.eval(i as f64 / 10.0);
        assert_close((p.x / 200.0).powi(2) + (p.y / 50.0).powi(2), 1.0, 1e-9);
    }
}

/// The nearest point of an arch to a point above its top is the top.
#[test]
fn closest_point_on_a_cubic() {
    let n = Curve::Cubic(symmetric()).closest(dvec2(50.0, 100.0));
    assert_close(n.t, 0.5, 1e-9);
    assert_point_close(n.point, dvec2(50.0, 75.0), 1e-9);
    assert_close(n.distance, 25.0, 1e-9);
}

/// The projection onto a line is clamped to the segment, and the search handles conics.
#[test]
fn closest_point_on_a_line_and_a_conic() {
    let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    assert_close(line.closest(dvec2(-5.0, 2.0)).t, 0.0, 0.0);
    assert_close(line.closest(dvec2(4.0, 2.0)).t, 0.4, 1e-12);
    let quarter = Curve::Conic(ellipse(DVec2::ZERO, 100.0, 100.0, 0.0).unwrap()[0]);
    let n = quarter.closest(dvec2(200.0, 200.0));
    assert_close(n.distance, 200.0 * 2.0_f64.sqrt() - 100.0, 1e-6);
}

/// Bad input to the constructors and to the length solver gives typed errors.
#[test]
fn invalid_curves_are_refused() {
    assert_eq!(
        Conic::new(DVec2::ZERO, DVec2::X, DVec2::Y, 0.0),
        Err(GeomError::InvalidParameter { what: "weight" })
    );
    assert_eq!(
        CubicBez::new(DVec2::ZERO, DVec2::X, dvec2(f64::INFINITY, 0.0), DVec2::Y),
        Err(GeomError::NonFinite)
    );
    assert_eq!(
        CubicBez::new(DVec2::ONE, DVec2::ONE, DVec2::ONE, DVec2::ONE),
        Err(GeomError::Degenerate {
            what: "coincident_points"
        })
    );
    assert_eq!(
        Curve::Cubic(symmetric()).t_at_length(-1.0),
        Err(GeomError::OutOfRange { what: "length" })
    );
    assert_eq!(
        Curve::Cubic(symmetric()).t_at_length(200.1),
        Err(GeomError::OutOfRange { what: "length" })
    );
    assert!(matches!(
        ellipse(DVec2::ZERO, 0.0, 5.0, 0.0),
        Err(GeomError::Degenerate { what: "zero_size" })
    ));
}
