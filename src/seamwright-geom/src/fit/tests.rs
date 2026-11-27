// SPDX-License-Identifier: GPL-3.0-only
//! Tests of cubic fitting.

use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::error::GeomError;
use crate::fit::fit_cubics;
use crate::fixtures::{assert_point_close, circle_samples};
use crate::path::Path;
use glam::{DVec2, dvec2};

/// A sampled circle fits within the tolerance with few cubics and a closed chain.
#[test]
fn fitting_a_sampled_circle_stays_within_tolerance() {
    let s = circle_samples(50.0, 200);
    let fit = fit_cubics(&s, 0.1, true).unwrap();
    assert!(fit.len() <= 8);
    assert_point_close(fit.last().unwrap().p3, fit[0].p0, 1e-12);
    let path = Path::new(fit.into_iter().map(Curve::Cubic).collect(), true).unwrap();
    for p in &s {
        assert!(path.closest(*p).distance <= 0.1 + 1e-9);
    }
}

/// The corners of a square outline start new cubics, and too few points are refused.
#[test]
fn fitting_keeps_sharp_corners() {
    let mut s = Vec::new();
    for i in 0..100 {
        s.push(dvec2(i as f64, 0.0));
    }
    for i in 0..100 {
        s.push(dvec2(100.0, i as f64));
    }
    for i in 0..100 {
        s.push(dvec2(100.0 - i as f64, 100.0));
    }
    for i in 0..100 {
        s.push(dvec2(0.0, 100.0 - i as f64));
    }
    let fit = fit_cubics(&s, 0.1, true).unwrap();
    for corner in [dvec2(100.0, 0.0), dvec2(100.0, 100.0), dvec2(0.0, 100.0)] {
        assert!(fit.iter().any(|c| c.p0.distance(corner) <= 0.1));
    }
    assert_eq!(
        fit_cubics(&[DVec2::ONE, DVec2::ONE], 0.1, false),
        Err(GeomError::Degenerate {
            what: "too_few_points"
        })
    );
}

/// A bad tolerance and a non-finite point are refused.
#[test]
fn fitting_refuses_a_bad_tolerance_and_non_finite_points() {
    let s = circle_samples(50.0, 20);
    assert_eq!(
        fit_cubics(&s, 0.0, false),
        Err(GeomError::InvalidParameter { what: "tolerance" })
    );
    let mut bad = s;
    bad[3] = dvec2(f64::NAN, 0.0);
    assert_eq!(fit_cubics(&bad, 0.1, false), Err(GeomError::NonFinite));
}

/// Every input point of an open freehand stroke lies within the tolerance of the chain.
#[test]
fn an_open_stroke_fits_within_tolerance() {
    let s: Vec<DVec2> = (0..=200)
        .map(|i| dvec2(i as f64, 20.0 * (i as f64 * 0.05).sin()))
        .collect();
    let fit: Vec<CubicBez> = fit_cubics(&s, 0.2, false).unwrap();
    let path = Path::new(fit.into_iter().map(Curve::Cubic).collect(), false).unwrap();
    for p in &s {
        assert!(path.closest(*p).distance <= 0.2 + 1e-9);
    }
}

/// A closed lobed ring without a corner fits within each requested tolerance.
#[test]
fn a_closed_lobed_ring_fits_within_tolerance() {
    let s: Vec<DVec2> = (0..200)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 200.0;
            let radius = 50.0 + 20.0 * (5.0 * a).sin();
            dvec2(radius * a.cos(), radius * a.sin())
        })
        .collect();
    for tolerance in [0.05, 0.1, 0.5, 1.0] {
        let fit = fit_cubics(&s, tolerance, true).unwrap();
        assert_point_close(fit.last().unwrap().p3, fit[0].p0, 1e-12);
        let path = Path::new(fit.into_iter().map(Curve::Cubic).collect(), true).unwrap();
        for p in &s {
            assert!(path.closest(*p).distance <= tolerance + 1e-9);
        }
    }
}
