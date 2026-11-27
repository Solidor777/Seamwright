// SPDX-License-Identifier: GPL-3.0-only
//! Centripetal Catmull-Rom splines converted to chains of cubic Bezier curves.

use crate::cubic::CubicBez;
use crate::error::GeomError;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec2;

/// A smooth chain of cubics through `points`, one cubic per consecutive pair, in millimetres.
///
/// Algorithm: centripetal parameterisation, where the knot spacing is `|Pi+1 - Pi|^0.5`. Each
/// span takes the non-uniform Catmull-Rom tangents at its two ends and converts them to Bezier
/// controls `P1 + m1 / 3` and `P2 - m2 / 3` (Yuksel, Schaefer and Keyser 2011,
/// "Parameterization and applications of Catmull-Rom curves", Computer-Aided Design 43(7)).
/// Centripetal spacing is chosen because it forms no cusp or self-loop within a span. Without
/// an end handle, the end tangent comes from a phantom point `2 P0 - P1` (and `2 Pn - Pn-1` at
/// the other end).
///
/// `start_handle` is the first cubic's `p1 - p0` and `end_handle` is the last cubic's
/// `p2 - p3`, both in millimetres, the same meaning as a Bezier handle.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite point or handle,
/// `GeomError::Degenerate { what: "too_few_points" }` for fewer than two points, and
/// `GeomError::Degenerate { what: "coincident_points" }` when two consecutive points are
/// within `LENGTH_TOLERANCE`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{ParamCurve, catmull_rom};
///
/// let pts = [dvec2(0.0, 0.0), dvec2(40.0, 30.0), dvec2(80.0, 10.0)];
/// let spline = catmull_rom(&pts, None, None).unwrap();
/// assert_eq!(spline.len(), 2);
/// assert_eq!(spline[1].start(), pts[1]);
/// ```
pub fn catmull_rom(
    points: &[DVec2],
    start_handle: Option<DVec2>,
    end_handle: Option<DVec2>,
) -> Result<Vec<CubicBez>, GeomError> {
    let handles_finite =
        start_handle.is_none_or(DVec2::is_finite) && end_handle.is_none_or(DVec2::is_finite);
    if !handles_finite || !points.iter().all(|p| p.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    let (Some(&first), Some(&second), Some(&last), Some(&before_last)) = (
        points.first(),
        points.get(1),
        points.last(),
        points.len().checked_sub(2).and_then(|i| points.get(i)),
    ) else {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    };
    if points
        .windows(2)
        .any(|w| w[0].distance(w[1]) < LENGTH_TOLERANCE)
    {
        return Err(GeomError::Degenerate {
            what: "coincident_points",
        });
    }
    let mut extended = Vec::with_capacity(points.len() + 2);
    extended.push(2.0 * first - second);
    extended.extend_from_slice(points);
    extended.push(2.0 * last - before_last);
    let spans = points.len() - 1;
    extended
        .windows(4)
        .enumerate()
        .map(|(i, w)| {
            let (a, b, c, d) = (w[0], w[1], w[2], w[3]);
            let t01 = b.distance(a).sqrt();
            let t12 = c.distance(b).sqrt();
            let t23 = d.distance(c).sqrt();
            let m1 = t12 * ((b - a) / t01 - (c - a) / (t01 + t12) + (c - b) / t12);
            let m2 = t12 * ((c - b) / t12 - (d - b) / (t12 + t23) + (d - c) / t23);
            let mut p1 = b + m1 / 3.0;
            let mut p2 = c - m2 / 3.0;
            if let (0, Some(h)) = (i, start_handle) {
                p1 = b + h;
            }
            if let (true, Some(h)) = (i + 1 == spans, end_handle) {
                p2 = c + h;
            }
            CubicBez::new(b, p1, p2, c)
        })
        .collect()
}

#[cfg(test)]
mod tests;
