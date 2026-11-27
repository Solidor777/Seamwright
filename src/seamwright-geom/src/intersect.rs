// SPDX-License-Identifier: GPL-3.0-only
//! Intersection of two curves by bounding-box subdivision and Newton refinement.

use crate::aabb::Aabb;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::line::LineSeg;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::{DVec2, DVec3, dvec2};

/// Box size, in millimetres, below which a pair of parameter ranges is refined by Newton.
const LEAF_SIZE: f64 = 1e-3;

/// Deepest subdivision of a parameter range, which bounds the work when curves overlap.
const MAX_DEPTH: u32 = 48;

/// Margin, in millimetres, added to a box so that touching curves still overlap in floating point.
const BOX_MARGIN: f64 = 1e-9;

/// Newton iterations per candidate. A double root converges linearly, so the cap is generous.
const NEWTON_ITERATIONS: usize = 100;

/// Parameter step at which Newton stops.
const NEWTON_STEP: f64 = 1e-12;

/// Smallest ratio of the Jacobian determinant to the product of the two speeds that Newton
/// still inverts.
const SINGULAR_RATIO: f64 = 1e-14;

/// Largest distance, in millimetres, between the two curves at a refined candidate that still
/// counts as an intersection.
const ACCEPT_DISTANCE: f64 = LENGTH_TOLERANCE;

/// Box of the control points of the piece of `curve` over the parameter range `[a, b]`.
///
/// The piece keeps the parametrisation of `curve`, so the box bounds `eval(t)` for `t` in
/// the range. A conic is subdivided in homogeneous coordinates (the de Casteljau scheme on
/// `(w x, w y, w)`) because `Conic::split` renormalises the weights and so changes the
/// parametrisation. Weights are positive, so the projected control points are a convex hull.
fn range_box(curve: &Curve, a: f64, b: f64) -> Aabb {
    let points: Vec<DVec2> = match curve {
        Curve::Line(c) => vec![c.eval(a), c.eval(b)],
        Curve::Cubic(c) => {
            let (_, right) = c.split(a);
            let s = if a < 1.0 { (b - a) / (1.0 - a) } else { 0.0 };
            let (piece, _) = right.split(s);
            vec![piece.p0, piece.p1, piece.p2, piece.p3]
        }
        Curve::Conic(c) => {
            let q0 = DVec3::new(c.p0.x, c.p0.y, 1.0);
            let q1 = DVec3::new(c.w * c.p1.x, c.w * c.p1.y, c.w);
            let q2 = DVec3::new(c.p2.x, c.p2.y, 1.0);
            let at = |t: f64| (1.0 - t) * (1.0 - t) * q0 + 2.0 * t * (1.0 - t) * q1 + t * t * q2;
            let m = (1.0 - a) * q1 + a * q2;
            let s = if a < 1.0 { (b - a) / (1.0 - a) } else { 0.0 };
            let (ra, rb) = (at(a), at(b));
            let r1 = (1.0 - s) * ra + s * m;
            [ra, r1, rb]
                .iter()
                .map(|v| dvec2(v.x / v.z, v.y / v.z))
                .collect()
        }
    };
    let mut min = points[0];
    let mut max = points[0];
    for p in &points {
        min = min.min(*p);
        max = max.max(*p);
    }
    Aabb { min, max }
}

/// Parameter pairs, in the two curves' own parametrisations, of the cells small enough to refine.
fn candidates(a: &Curve, b: &Curve) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut stack = vec![(0.0, 1.0, 0.0, 1.0, 0_u32)];
    while let Some((a0, a1, b0, b1, depth)) = stack.pop() {
        let box_a = range_box(a, a0, a1);
        let box_b = range_box(b, b0, b1);
        if !box_a.expanded(BOX_MARGIN).intersects(box_b) {
            continue;
        }
        let small_a = box_a.size().max_element() < LEAF_SIZE;
        let small_b = box_b.size().max_element() < LEAF_SIZE;
        if (small_a && small_b) || depth >= MAX_DEPTH {
            found.push((0.5 * (a0 + a1), 0.5 * (b0 + b1)));
            continue;
        }
        let a_parts = if small_a {
            vec![(a0, a1)]
        } else {
            let m = 0.5 * (a0 + a1);
            vec![(a0, m), (m, a1)]
        };
        let b_parts = if small_b {
            vec![(b0, b1)]
        } else {
            let m = 0.5 * (b0 + b1);
            vec![(b0, m), (m, b1)]
        };
        for &(x0, x1) in &a_parts {
            for &(y0, y1) in &b_parts {
                stack.push((x0, x1, y0, y1, depth + 1));
            }
        }
    }
    found
}

/// Newton iteration on `a(s) - b(t) = 0` from `(s, t)`, clamped to `[0, 1]`. Returns the
/// parameters when the curves meet within `ACCEPT_DISTANCE` at the end.
///
/// Algorithm: the 2x2 system `[a'(s), -b'(t)] (ds, dt) = -(a(s) - b(t))` solved by Cramer's
/// rule. A tangent contact is a double root, which Newton approaches linearly; iterating to a
/// tiny step lets every candidate of one contact settle on the same point.
fn refine(a: &Curve, b: &Curve, start: (f64, f64)) -> Option<(f64, f64)> {
    let (mut s, mut t) = start;
    for _ in 0..NEWTON_ITERATIONS {
        let residual = a.eval(s) - b.eval(t);
        let (da, db) = (a.deriv(s), b.deriv(t));
        let det = -da.perp_dot(db);
        if det.abs() <= SINGULAR_RATIO * da.length() * db.length() || !det.is_finite() {
            break;
        }
        let ds = (-residual).perp_dot(-db) / det;
        let dt = da.perp_dot(-residual) / det;
        let (next_s, next_t) = ((s + ds).clamp(0.0, 1.0), (t + dt).clamp(0.0, 1.0));
        let moved = (next_s - s).abs().max((next_t - t).abs());
        (s, t) = (next_s, next_t);
        if moved < NEWTON_STEP {
            break;
        }
    }
    (a.eval(s).distance(b.eval(t)) <= ACCEPT_DISTANCE).then_some((s, t))
}

/// Intersection of two segments by Cramer's rule; parallel segments give none.
fn line_line(a: &LineSeg, b: &LineSeg) -> Vec<(f64, f64)> {
    const EDGE: f64 = 1e-12;
    let (d1, d2) = (a.p1 - a.p0, b.p1 - b.p0);
    let denom = d1.perp_dot(d2);
    if denom.abs() <= 1e-12 * d1.length() * d2.length() {
        return Vec::new();
    }
    let r = b.p0 - a.p0;
    let s = r.perp_dot(d2) / denom;
    let t = r.perp_dot(d1) / denom;
    let inside = |u: f64| (-EDGE..=1.0 + EDGE).contains(&u);
    if inside(s) && inside(t) {
        vec![(s.clamp(0.0, 1.0), t.clamp(0.0, 1.0))]
    } else {
        Vec::new()
    }
}

impl Curve {
    /// The parameter pairs `(t_self, t_other)` at which the curves meet.
    ///
    /// Algorithm: two lines use the closed form. Other pairs use recursive bounding-box
    /// subdivision (Lane and Riesenfeld 1980, IEEE PAMI 2(1)) until both boxes are under 1e-3 mm,
    /// then Newton iteration on `A(s) - B(t) = 0` to a parameter step of 1e-12. Results whose
    /// points lie within 1e-6 mm of each other are one intersection.    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg};
    ///
    /// let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 10.0)).unwrap());
    /// let b = Curve::Line(LineSeg::new(dvec2(0.0, 10.0), dvec2(10.0, 0.0)).unwrap());
    /// let hits = a.intersect(&b);
    /// assert_eq!(hits.len(), 1);
    /// assert!((hits[0].0 - 0.5).abs() < 1e-12);
    /// ```
    pub fn intersect(&self, other: &Curve) -> Vec<(f64, f64)> {
        if let (Curve::Line(a), Curve::Line(b)) = (self, other) {
            return line_line(a, b);
        }
        let mut hits: Vec<(f64, f64)> = Vec::new();
        for start in candidates(self, other) {
            let Some((s, t)) = refine(self, other, start) else {
                continue;
            };
            let point = self.eval(s);
            if hits
                .iter()
                .all(|&(hs, _)| self.eval(hs).distance(point) > LENGTH_TOLERANCE)
            {
                hits.push((s, t));
            }
        }
        hits
    }
}

#[cfg(test)]
mod tests;
