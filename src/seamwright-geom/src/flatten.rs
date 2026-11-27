// SPDX-License-Identifier: GPL-3.0-only
//! Adaptive conversion of curves to polylines for drawing, picking and triangulation.

use crate::conic::Conic;
use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use glam::DVec2;

/// Tolerance, in millimetres, that replaces a non-finite or non-positive request.
const DEFAULT_TOLERANCE: f64 = 0.01;

/// Most segments one cubic or one conic produces, which bounds the work for a tiny tolerance.
const MAX_SEGMENTS: usize = 65_536;

/// Deepest halving of a conic; `2^16` equals `MAX_SEGMENTS`.
const MAX_CONIC_DEPTH: u32 = 16;

/// Number of uniform steps that keep a cubic within `tolerance` millimetres of its polyline.
///
/// Algorithm: Wang's formula, `n = ceil(sqrt(0.75 * M / tolerance))` with
/// `M = max(|P0 - 2 P1 + P2|, |P1 - 2 P2 + P3|)` (Wang 1984; Goldman 2003, Pyramid Algorithms,
/// section 5.6). It bounds the distance between the curve and its chord polyline from the
/// second differences of the control points, so the step count needs no curve evaluation.
fn cubic_steps(c: &CubicBez, tolerance: f64) -> usize {
    let m = (c.p0 - 2.0 * c.p1 + c.p2)
        .length()
        .max((c.p1 - 2.0 * c.p2 + c.p3).length());
    let n = (0.75 * m / tolerance).sqrt().ceil();
    if n.is_nan() {
        return 1;
    }
    (n as usize).clamp(1, MAX_SEGMENTS)
}

/// Appends the end points of the uniform polyline of a cubic.
fn flatten_cubic(c: &CubicBez, tolerance: f64, out: &mut Vec<DVec2>) {
    let n = cubic_steps(c, tolerance);
    for i in 1..n {
        out.push(c.eval(i as f64 / n as f64));
    }
    out.push(c.p3);
}

/// Appends the end points of the polyline of a conic by halving at `t = 0.5` until the shoulder
/// bound is within `tolerance` millimetres.
///
/// Algorithm: the curve midpoint of a rational quadratic lies `w / (1 + w)` of the way from the
/// chord to the control point `P1` (Farin 2002, Curves and Surfaces for CAGD, section 13.6), so
/// that fraction of the distance from `P1` to the chord line bounds the deviation from the chord.
fn flatten_conic(c: &Conic, tolerance: f64, depth: u32, out: &mut Vec<DVec2>) {
    let chord = c.p2 - c.p0;
    let length = chord.length();
    let offset = c.p1 - c.p0;
    let distance = if length > 0.0 {
        chord.perp_dot(offset).abs() / length
    } else {
        offset.length()
    };
    if depth == 0 || c.w / (1.0 + c.w) * distance <= tolerance {
        out.push(c.p2);
        return;
    }
    let (a, b) = c.split(0.5);
    flatten_conic(&a, tolerance, depth - 1, out);
    flatten_conic(&b, tolerance, depth - 1, out);
}

impl Curve {
    /// Appends the points of a polyline that follows the curve within `tolerance` millimetres.
    /// The start point is not appended and the last appended point is the end point. A
    /// non-finite or non-positive `tolerance` uses 0.01 mm.
    ///
    /// Algorithm: a line appends its end point; a cubic uses uniform steps from Wang's bound; a
    /// conic is halved until its shoulder bound is met.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, ParamCurve};
    ///
    /// let c = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let mut points = vec![c.start()];
    /// c.flatten_into(0.01, &mut points);
    /// assert_eq!(points, vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0)]);
    /// ```
    pub fn flatten_into(&self, tolerance: f64, out: &mut Vec<DVec2>) {
        let tolerance = if tolerance.is_finite() && tolerance > 0.0 {
            tolerance
        } else {
            DEFAULT_TOLERANCE
        };
        match self {
            Curve::Line(c) => out.push(c.p1),
            Curve::Conic(c) => flatten_conic(c, tolerance, MAX_CONIC_DEPTH, out),
            Curve::Cubic(c) => flatten_cubic(c, tolerance, out),
        }
    }
}

#[cfg(test)]
mod tests;
