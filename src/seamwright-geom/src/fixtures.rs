// SPDX-License-Identifier: GPL-3.0-only
//! Shared test helpers: tolerance-based comparisons and sample curves.

use crate::conic::ellipse;
use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::line::LineSeg;
use crate::path::Path;
use crate::triangulate::Triangulation;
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

/// A closed counter-clockwise square path with its corner at the origin and sides of `size`
/// millimetres.
pub(crate) fn square(size: f64) -> Path {
    let p = [
        dvec2(0.0, 0.0),
        dvec2(size, 0.0),
        dvec2(size, size),
        dvec2(0.0, size),
    ];
    let sides = (0..4)
        .map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap()))
        .collect();
    Path::new(sides, true).unwrap()
}

/// A closed path of the ellipse with semi-axes 100 mm and 50 mm centred on the origin.
pub(crate) fn ellipse_path() -> Path {
    let conics = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap();
    Path::new(conics.iter().map(|c| Curve::Conic(*c)).collect(), true).unwrap()
}

/// The distance, in millimetres, from `p` to the nearest point of the polyline `points`.
pub(crate) fn distance_to_polyline(p: DVec2, points: &[DVec2]) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let t = ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            p.distance(w[0] + t * d)
        })
        .fold(f64::INFINITY, f64::min)
}

/// `n` points evenly spaced counter-clockwise on the circle of radius `r` millimetres centred on
/// the origin, starting at angle 0.
pub(crate) fn circle_samples(r: f64, n: usize) -> Vec<DVec2> {
    (0..n)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / n as f64;
            dvec2(r * a.cos(), r * a.sin())
        })
        .collect()
}

/// The sum, in square millimetres, of the absolute areas of the triangles of `t`.
pub(crate) fn triangle_area_sum(t: &Triangulation) -> f64 {
    t.triangles
        .iter()
        .filter_map(|tri| {
            let p = |k: usize| t.vertices.get(usize::try_from(tri[k]).ok()?).copied();
            let (a, b, c) = (p(0)?, p(1)?, p(2)?);
            Some(0.5 * ((b - a).perp_dot(c - a)).abs())
        })
        .sum()
}
