// SPDX-License-Identifier: GPL-3.0-only
//! Intersection of two curves by bounding-box subdivision and Newton refinement.

use crate::aabb::Aabb;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::line::LineSeg;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::{DVec2, DVec3, dvec2};
use std::collections::HashMap;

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

/// Largest distance, in millimetres, between two neighbouring refined candidates that still
/// belong to one run along an overlap. Neighbouring leaf cells are under `LEAF_SIZE` apart in
/// each axis, so four leaf sizes holds every neighbour with margin.
const OVERLAP_STEP: f64 = 4.0 * LEAF_SIZE;

/// Largest distance, in millimetres, between a point of a piece and the other curve for the piece
/// to count as lying on it. It is far under `ACCEPT_DISTANCE` so that a curve that only grazes
/// another (a line tangent to a circle stays within 1e-9 mm of a circle of 50 mm radius for under 0.001 mm) is refined,
/// not taken for an overlap; rounding in a moved copy is about 1e-12 mm.
const COVER_DISTANCE: f64 = 1e-9;

/// Number of evenly spaced parameters, ends included, at which a piece of one curve is checked
/// against the other curve to decide that it lies on it.
const COVER_SAMPLES: usize = 7;

/// The cells of the subdivision that need no further work.
struct Cells {
    /// Parameter pairs, in the two curves' own parametrisations, of the cells small enough to
    /// refine.
    leaves: Vec<(f64, f64)>,
    /// Pieces of the first curve that lie on the second: the end parameters of the piece and the
    /// parameters of the second curve at those two ends.
    covered: Vec<[(f64, f64); 2]>,
}

/// Box of the control points of the piece of `curve` over the parameter range `[a, b]`.
///
/// The piece keeps the parametrisation of `curve`, so the box bounds `eval(t)` for `t` in
/// the range. A conic is subdivided in homogeneous coordinates (the de Casteljau scheme on
/// `(w x, w y, w)`) because `Conic::split` renormalises the weights and so changes the
/// parametrisation. Weights are positive, so the projected control points are a convex hull.
fn range_box(curve: &Curve, a: f64, b: f64) -> Aabb {
    match curve {
        Curve::Line(c) => bounds(&[c.eval(a), c.eval(b)]),
        Curve::Cubic(c) => {
            let (_, right) = c.split(a);
            let s = if a < 1.0 { (b - a) / (1.0 - a) } else { 0.0 };
            let (piece, _) = right.split(s);
            bounds(&[piece.p0, piece.p1, piece.p2, piece.p3])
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
            bounds(&[ra, r1, rb].map(|v| dvec2(v.x / v.z, v.y / v.z)))
        }
    }
}

/// The smallest box that holds `points`, which has at least one point.
fn bounds(points: &[DVec2]) -> Aabb {
    let mut min = points[0];
    let mut max = points[0];
    for p in points {
        min = min.min(*p);
        max = max.max(*p);
    }
    Aabb { min, max }
}

/// The two ends of the piece of `a` over `[a0, a1]` as parameter pairs `(t_a, t_b)` when that
/// piece lies on `b`: `COVER_SAMPLES` points of it, ends included, are each within
/// `COVER_DISTANCE` of their closest point on `b`. The middle point is checked first so that
/// a piece that does not lie on `b` is rejected after one closest-point search.
fn lies_on(a: &Curve, b: &Curve, a0: f64, a1: f64) -> Option<[(f64, f64); 2]> {
    let on_b = |t: f64| {
        let near = b.closest(a.eval(t));
        (near.distance <= COVER_DISTANCE).then_some((t, near.t))
    };
    on_b(0.5 * (a0 + a1))?;
    let mut ends = [(0.0, 0.0); 2];
    for k in 0..COVER_SAMPLES {
        let t = a0 + (a1 - a0) * k as f64 / (COVER_SAMPLES - 1) as f64;
        let hit = on_b(t)?;
        if k == 0 {
            ends[0] = hit;
        } else if k == COVER_SAMPLES - 1 {
            ends[1] = hit;
        }
    }
    Some(ends)
}

/// Subdivides the parameter ranges of `a` and `b` into the cells that must be refined and the
/// pieces of `a` that lie on `b`. A piece that lies on `b` is not subdivided further, so the
/// work along an overlap does not grow with its length.
fn candidates(a: &Curve, b: &Curve) -> Cells {
    let mut found = Cells {
        leaves: Vec::new(),
        covered: Vec::new(),
    };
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
            found.leaves.push((0.5 * (a0 + a1), 0.5 * (b0 + b1)));
            continue;
        }
        if !small_a && let Some(ends) = lies_on(a, b, a0, a1) {
            found.covered.push(ends);
            continue;
        }
        let (a_mid, b_mid) = (0.5 * (a0 + a1), 0.5 * (b0 + b1));
        let a_parts = [(a0, if small_a { a1 } else { a_mid }), (a_mid, a1)];
        let b_parts = [(b0, if small_b { b1 } else { b_mid }), (b_mid, b1)];
        let (a_count, b_count) = (if small_a { 1 } else { 2 }, if small_b { 1 } else { 2 });
        for &(x0, x1) in &a_parts[..a_count] {
            for &(y0, y1) in &b_parts[..b_count] {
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

/// The positions of the entries of `points` that no earlier kept entry lies within
/// `LENGTH_TOLERANCE` of, in order. Kept points are filed in a grid of `LEAF_SIZE` cells, so a
/// point is compared with the points of its own cell and of a neighbouring cell only when it lies
/// within the tolerance of that cell's border; the work is linear however many points coincide.
fn first_of_each(points: &[DVec2]) -> Vec<usize> {
    /// The cell of `v` and the neighbouring cell within `LENGTH_TOLERANCE` of it, if any.
    fn cells(v: f64) -> (i64, Option<i64>) {
        let cell = (v / LEAF_SIZE).floor() as i64;
        let into_cell = v - cell as f64 * LEAF_SIZE;
        let neighbour = if into_cell <= LENGTH_TOLERANCE {
            Some(cell - 1)
        } else if LEAF_SIZE - into_cell <= LENGTH_TOLERANCE {
            Some(cell + 1)
        } else {
            None
        };
        (cell, neighbour)
    }
    let mut grid: HashMap<(i64, i64), Vec<DVec2>> = HashMap::new();
    let mut kept = Vec::new();
    for (index, &point) in points.iter().enumerate() {
        let (cx, nx) = cells(point.x);
        let (cy, ny) = cells(point.y);
        let xs = [Some(cx), nx];
        let ys = [Some(cy), ny];
        let duplicate = xs.iter().flatten().any(|&x| {
            ys.iter().flatten().any(|&y| {
                grid.get(&(x, y)).is_some_and(|cell| {
                    cell.iter()
                        .any(|other| other.distance(point) <= LENGTH_TOLERANCE)
                })
            })
        });
        if !duplicate {
            grid.entry((cx, cy)).or_default().push(point);
            kept.push(index);
        }
    }
    kept
}

/// Whether the control points `a` and `b` are within `LENGTH_TOLERANCE` of each other, one by one.
fn points_agree(a: &[DVec2], b: impl Iterator<Item = DVec2>) -> bool {
    a.iter()
        .zip(b)
        .all(|(p, q)| p.distance(q) <= LENGTH_TOLERANCE)
}

/// Whether `a` and `b` are one curve: the same kind with the same control points (and the same
/// weight for a conic), within `LENGTH_TOLERANCE`. `Some(true)` when `b` runs the other way.
fn same_curve(a: &Curve, b: &Curve) -> Option<bool> {
    let (a_points, b_points): (Vec<DVec2>, Vec<DVec2>) = match (a, b) {
        (Curve::Cubic(x), Curve::Cubic(y)) => {
            (vec![x.p0, x.p1, x.p2, x.p3], vec![y.p0, y.p1, y.p2, y.p3])
        }
        (Curve::Conic(x), Curve::Conic(y)) if (x.w - y.w).abs() <= LENGTH_TOLERANCE => {
            (vec![x.p0, x.p1, x.p2], vec![y.p0, y.p1, y.p2])
        }
        _ => return None,
    };
    if points_agree(&a_points, b_points.iter().copied()) {
        Some(false)
    } else if points_agree(&a_points, b_points.iter().rev().copied()) {
        Some(true)
    } else {
        None
    }
}

/// The hits of an intersection, from the refined leaf hits and the covered pieces, with every
/// overlap reduced to its two ends. Hits and pieces are ordered by the parameter of `curve`
/// (the first curve). A run is a chain of hits and pieces, each starting at most `OVERLAP_STEP`
/// from where the previous ones end along `curve`. A run holding a piece, or three or more hits,
/// is an overlap and gives its first and last end; any other run gives its hits.
fn merge_overlaps(
    curve: &Curve,
    hits: &[(f64, f64)],
    covered: &[[(f64, f64); 2]],
) -> Vec<(f64, f64)> {
    let mut items: Vec<[(f64, f64); 2]> = hits.iter().map(|&h| [h, h]).collect();
    items.extend_from_slice(covered);
    items.sort_by(|x, y| x[0].0.total_cmp(&y[0].0));
    let mut out = Vec::new();
    let mut start = 0;
    let mut last_end = 0;
    for next in 1..=items.len() {
        let continues = next < items.len() && {
            let end = items[last_end][1].0;
            let begin = items[next][0].0;
            begin <= end || curve.eval(end).distance(curve.eval(begin)) <= OVERLAP_STEP
        };
        if continues {
            if items[next][1].0 > items[last_end][1].0 {
                last_end = next;
            }
            continue;
        }
        let run = &items[start..next];
        if run.len() >= 3 || run.iter().any(|item| item[0] != item[1]) {
            out.push(items[start][0]);
            out.push(items[last_end][1]);
        } else {
            out.extend(run.iter().map(|item| item[0]));
        }
        start = next;
        last_end = next;
    }
    out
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
    /// points lie within 1e-6 mm of each other are one intersection. Curves that coincide along
    /// a stretch have no isolated crossing there; the result holds the two ends of the stretch,
    /// at the parameters of its first and last subdivision cell, and nothing between them. A
    /// piece of this curve that lies on the other curve (seven points within 1e-9 mm of it) is not
    /// subdivided, so the work does not grow with the length of an overlap. Two curves of one kind
    /// with the same control points, forwards or backwards, meet at their two ends exactly. Two
    /// lines that lie on one line have no result: the closed form treats parallel segments as
    /// disjoint.
    ///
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
        if let Some(reversed) = same_curve(self, other) {
            return if self.eval(0.0).distance(self.eval(1.0)) <= LENGTH_TOLERANCE {
                vec![(0.0, if reversed { 1.0 } else { 0.0 })]
            } else if reversed {
                vec![(0.0, 1.0), (1.0, 0.0)]
            } else {
                vec![(0.0, 0.0), (1.0, 1.0)]
            };
        }
        let cells = candidates(self, other);
        let refined: Vec<(f64, f64)> = cells
            .leaves
            .into_iter()
            .filter_map(|start| refine(self, other, start))
            .collect();
        let points: Vec<DVec2> = refined.iter().map(|&(s, _)| self.eval(s)).collect();
        let hits: Vec<(f64, f64)> = first_of_each(&points)
            .into_iter()
            .map(|index| refined[index])
            .collect();
        merge_overlaps(self, &hits, &cells.covered)
    }
}

#[cfg(test)]
mod tests;
