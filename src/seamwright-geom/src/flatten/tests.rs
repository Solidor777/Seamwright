// SPDX-License-Identifier: GPL-3.0-only
//! Tests of curve flattening.

use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::fixtures::{assert_close, distance_to_polyline, ellipse_path};
use glam::dvec2;

/// A cubic polyline stays within the requested tolerance of the curve.
#[test]
fn cubic_flattening_stays_within_tolerance() {
    let c = Curve::Cubic(
        CubicBez::new(
            dvec2(0.0, 0.0),
            dvec2(30.0, 80.0),
            dvec2(120.0, -40.0),
            dvec2(150.0, 50.0),
        )
        .unwrap(),
    );
    let mut pts = vec![c.start()];
    c.flatten_into(0.01, &mut pts);
    assert!(pts.len() < 200);
    for i in 0..=1000 {
        assert!(distance_to_polyline(c.eval(i as f64 / 1000.0), &pts) <= 0.01 + 1e-9);
    }
}

/// A conic polyline has vertices on the curve and chords within the tolerance.
#[test]
fn conic_flattening_stays_within_tolerance() {
    let e = ellipse_path();
    let pts = e.flatten(0.05);
    for i in 0..pts.len() {
        let mid = (pts[i] + pts[(i + 1) % pts.len()]) / 2.0;
        assert!(e.closest(mid).distance <= 0.05 + 1e-9);
    }
    for p in &pts {
        assert!(e.closest(*p).distance <= 1e-9);
    }
}

/// A bad tolerance falls back to 0.01 mm.
#[test]
fn a_bad_tolerance_uses_the_default() {
    let e = ellipse_path();
    let c = e.curves()[0];
    let (mut a, mut b, mut d) = (Vec::new(), Vec::new(), Vec::new());
    c.flatten_into(0.01, &mut a);
    c.flatten_into(f64::NAN, &mut b);
    c.flatten_into(-1.0, &mut d);
    assert_eq!(a, b);
    assert_eq!(a, d);
    assert_close(a.last().unwrap().x, 0.0, 1e-9);
}
