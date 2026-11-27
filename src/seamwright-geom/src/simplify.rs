// SPDX-License-Identifier: GPL-3.0-only
//! Polyline simplification.

use glam::DVec2;

/// The distance, in millimetres, from `p` to the segment from `a` to `b`.
fn distance_to_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let len_sq = d.length_squared();
    if len_sq == 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / len_sq).clamp(0.0, 1.0);
    p.distance(a + t * d)
}

/// The indices of the points Douglas-Peucker keeps on an open chain; the first and last index
/// are always kept.
///
/// Iterative, with an explicit stack, so a long chain cannot overflow the call stack.
fn douglas_peucker(points: &[DVec2], tolerance: f64) -> Vec<usize> {
    let n = points.len();
    let mut keep = vec![false; n];
    if let (Some(first), Some(last)) = (keep.first_mut(), n.checked_sub(1)) {
        *first = true;
        if let Some(l) = keep.get_mut(last) {
            *l = true;
        }
    }
    let mut stack = vec![(0, n.saturating_sub(1))];
    while let Some((lo, hi)) = stack.pop() {
        let (Some(&a), Some(&b)) = (points.get(lo), points.get(hi)) else {
            continue;
        };
        let mut worst: Option<(usize, f64)> = None;
        for i in lo + 1..hi {
            let Some(&p) = points.get(i) else { continue };
            let d = distance_to_segment(p, a, b);
            if d > tolerance && worst.is_none_or(|(_, w)| d > w) {
                worst = Some((i, d));
            }
        }
        if let Some((i, _)) = worst {
            if let Some(k) = keep.get_mut(i) {
                *k = true;
            }
            stack.push((lo, i));
            stack.push((i, hi));
        }
    }
    keep.iter()
        .enumerate()
        .filter_map(|(i, &k)| k.then_some(i))
        .collect()
}

/// The indices `(i, j)` with `i < j` of the two points farthest apart.
fn farthest_pair(points: &[DVec2]) -> (usize, usize) {
    let mut best = (0, 1, -1.0_f64);
    for (i, a) in points.iter().enumerate() {
        for (j, b) in points.iter().enumerate().skip(i + 1) {
            let d = a.distance_squared(*b);
            if d > best.2 {
                best = (i, j, d);
            }
        }
    }
    (best.0, best.1)
}

/// The indices into `points` that [`simplify_polyline`] keeps, in polyline order. For a closed
/// polyline the order starts at the first point of the farthest pair and goes round the ring.
pub(crate) fn simplify_indices(points: &[DVec2], tolerance: f64, closed: bool) -> Vec<usize> {
    let n = points.len();
    if n <= 2 {
        return (0..n).collect();
    }
    if !closed {
        return douglas_peucker(points, tolerance);
    }
    let (i, j) = farthest_pair(points);
    let first_arc: Vec<DVec2> = (i..=j).filter_map(|k| points.get(k).copied()).collect();
    let second_arc: Vec<DVec2> = (j..=i + n)
        .filter_map(|k| points.get(k % n).copied())
        .collect();
    let mut out: Vec<usize> = douglas_peucker(&first_arc, tolerance)
        .into_iter()
        .map(|k| i + k)
        .collect();
    let second = douglas_peucker(&second_arc, tolerance);
    let inner = second.len().saturating_sub(1);
    out.extend(second.into_iter().take(inner).skip(1).map(|k| (j + k) % n));
    out
}

/// Removes points that lie within `tolerance` millimetres of the line the kept points make.
///
/// Algorithm: Douglas and Peucker 1973, "Algorithms for the reduction of the number of points
/// required to represent a digitized line or its caricature", Canadian Cartographer 10(2). The
/// first and last points are kept; for a `closed` polyline the two points farthest apart are
/// kept and the result starts at the first of them. A polyline of two or fewer points is
/// returned unchanged.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::simplify_polyline;
///
/// let pts = [dvec2(0.0, 0.0), dvec2(50.0, 0.02), dvec2(100.0, 0.0)];
/// assert_eq!(simplify_polyline(&pts, 0.1, false), vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0)]);
/// ```
pub fn simplify_polyline(points: &[DVec2], tolerance: f64, closed: bool) -> Vec<DVec2> {
    simplify_indices(points, tolerance, closed)
        .into_iter()
        .filter_map(|i| points.get(i).copied())
        .collect()
}

#[cfg(test)]
mod tests;
