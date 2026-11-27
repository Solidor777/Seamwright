// SPDX-License-Identifier: GPL-3.0-only
//! Fitting chains of cubic Bezier curves to point sequences.

use crate::cubic::CubicBez;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::simplify::simplify_indices;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec2;

/// Turn angle, in radians, above which an input point is a corner (60 degrees).
const CORNER_ANGLE: f64 = std::f64::consts::FRAC_PI_3;

/// Number of Newton reparameterisation passes tried on one span.
const REPARAM_PASSES: usize = 4;

/// One least-squares cubic and how well it fits its points.
pub(crate) struct SingleFit {
    /// The fitted cubic.
    pub(crate) cubic: CubicBez,
    /// The largest distance, in millimetres, from a point to the cubic at its parameter.
    pub(crate) error: f64,
    /// Index of the interior point with the largest error; 1 when there is no interior point.
    pub(crate) worst: usize,
}

/// The unit vector of `v`, or `None` when it is shorter than `LENGTH_TOLERANCE`.
fn unit(v: DVec2) -> Option<DVec2> {
    (v.length() >= LENGTH_TOLERANCE).then(|| v.normalize())
}

/// Chord-length parameters in `[0, 1]` for `points`.
fn chord_params(points: &[DVec2]) -> Result<Vec<f64>, GeomError> {
    let mut u = Vec::with_capacity(points.len());
    let mut total = 0.0;
    u.push(0.0);
    for w in points.windows(2) {
        total += w[0].distance(w[1]);
        u.push(total);
    }
    if total.is_nan() || total < LENGTH_TOLERANCE {
        return Err(GeomError::Degenerate {
            what: "zero_length",
        });
    }
    for v in &mut u {
        *v /= total;
    }
    if let Some(last) = u.last_mut() {
        *last = 1.0;
    }
    Ok(u)
}

/// Builds the least-squares cubic for parameters `u` with fixed end tangents and measures it.
///
/// Algorithm: Schneider 1990, "An algorithm for automatically fitting digitized curves",
/// Graphics Gems I. The control lengths along `tan_start` and `tan_end` solve a 2 x 2 normal
/// system; a singular system or a non-positive length falls back to a third of the chord.
fn candidate(
    points: &[DVec2],
    u: &[f64],
    tan_start: DVec2,
    tan_end: DVec2,
) -> Result<SingleFit, GeomError> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    };
    let chord = first.distance(last);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&p, &t) in points.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let a1 = tan_start * b1;
        let a2 = tan_end * b2;
        c00 += a1.dot(a1);
        c01 += a1.dot(a2);
        c11 += a2.dot(a2);
        let rest = p - (first * (b0 + b1) + last * (b2 + b3));
        x0 += a1.dot(rest);
        x1 += a2.dot(rest);
    }
    let det = c00 * c11 - c01 * c01;
    let mut alpha = (chord / 3.0, chord / 3.0);
    if det.is_finite() && det.abs() > 1e-12 * c00 * c11 {
        let left = (x0 * c11 - x1 * c01) / det;
        let right = (c00 * x1 - c01 * x0) / det;
        let floor = 1e-6 * chord;
        if left.is_finite() && right.is_finite() && left > floor && right > floor {
            alpha = (left, right);
        }
    }
    let cubic = CubicBez::new(
        first,
        first + tan_start * alpha.0,
        last + tan_end * alpha.1,
        last,
    )?;
    let mut error = 0.0_f64;
    let mut worst = 1;
    let interior = points.len().saturating_sub(1);
    for (i, (&p, &t)) in points.iter().zip(u).enumerate() {
        let d = cubic.eval(t).distance(p);
        if d > error {
            error = d;
            if i > 0 && i < interior {
                worst = i;
            }
        }
    }
    Ok(SingleFit {
        cubic,
        error,
        worst,
    })
}

/// Moves each parameter in `u` one Newton step towards the point of `cubic` nearest its sample.
///
/// Algorithm: Newton-Raphson on the derivative of the squared distance (Schneider 1990). The
/// end parameters stay at 0 and 1.
fn reparameterise(points: &[DVec2], u: &mut [f64], cubic: &CubicBez) {
    let last = u.len().saturating_sub(1);
    for (i, (&p, t)) in points.iter().zip(u.iter_mut()).enumerate() {
        if i == 0 || i == last {
            continue;
        }
        let d = cubic.eval(*t) - p;
        let d1 = cubic.deriv(*t);
        let s = 1.0 - *t;
        let d2 = 6.0
            * (s * (cubic.p2 - 2.0 * cubic.p1 + cubic.p0)
                + *t * (cubic.p3 - 2.0 * cubic.p2 + cubic.p1));
        let denominator = d1.dot(d1) + d.dot(d2);
        if denominator.abs() > 1e-12 {
            let next = *t - d.dot(d1) / denominator;
            if next.is_finite() {
                *t = next.clamp(0.0, 1.0);
            }
        }
    }
}

/// Fits one cubic to `points` with fixed end directions.
///
/// `tan_start` is the unit direction leaving the first point and `tan_end` the unit direction
/// leaving the last point back into the span. Reparameterisation passes stop once the error is
/// at most `accept` millimetres; the best cubic found is returned.
pub(crate) fn fit_single(
    points: &[DVec2],
    tan_start: DVec2,
    tan_end: DVec2,
    accept: f64,
) -> Result<SingleFit, GeomError> {
    let mut u = chord_params(points)?;
    let mut best = candidate(points, &u, tan_start, tan_end)?;
    for _ in 0..REPARAM_PASSES {
        if best.error <= accept {
            break;
        }
        reparameterise(points, &mut u, &best.cubic);
        let next = candidate(points, &u, tan_start, tan_end)?;
        if next.error < best.error {
            best = next;
        }
    }
    Ok(best)
}

/// Drops points within `LENGTH_TOLERANCE` of the previous kept point (and, for a closed ring, a
/// last point within it of the first).
fn merge_close(points: &[DVec2], closed: bool) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().is_none_or(|l| l.distance(p) >= LENGTH_TOLERANCE) {
            out.push(p);
        }
    }
    if closed
        && out.len() > 1
        && out
            .last()
            .zip(out.first())
            .is_some_and(|(l, f)| l.distance(*f) < LENGTH_TOLERANCE)
    {
        out.pop();
    }
    out
}

/// Indices into `ring`, ascending, of the kept points whose turn exceeds `CORNER_ANGLE`.
fn corner_indices(ring: &[DVec2], kept: &[usize], closed: bool) -> Vec<usize> {
    let k = kept.len();
    if closed && k < 3 {
        return Vec::new();
    }
    let range = if closed { 0..k } else { 1..k.saturating_sub(1) };
    let mut corners = Vec::new();
    for c in range {
        let at = |pos: usize| kept.get(pos % k).and_then(|&i| ring.get(i)).copied();
        let (Some(a), Some(b), Some(d)) = (at(c + k - 1), at(c), at(c + 1)) else {
            continue;
        };
        if (b - a).angle_to(d - b).abs() > CORNER_ANGLE
            && let Some(&i) = kept.get(c)
        {
            corners.push(i);
        }
    }
    corners.sort_unstable();
    corners
}

/// The unit directions leaving the first point of `chain` towards its second point and leaving
/// the last point towards the one before it.
fn one_sided_tangents(chain: &[DVec2]) -> Result<(DVec2, DVec2), GeomError> {
    let (Some(&a), Some(&b), Some(&y), Some(&z)) = (
        chain.first(),
        chain.get(1),
        chain.last(),
        chain.len().checked_sub(2).and_then(|i| chain.get(i)),
    ) else {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    };
    let degenerate = GeomError::Degenerate {
        what: "zero_length",
    };
    Ok((
        unit(b - a).ok_or(degenerate.clone())?,
        unit(z - y).ok_or(degenerate)?,
    ))
}

/// Fits `chain` and appends the cubics to `out`, splitting at the worst point until every span
/// is within `tolerance` millimetres.
///
/// A split shares one tangent between the two halves (Schneider 1990). An explicit stack keeps a
/// long chain from overflowing the call stack.
fn fit_chain(
    chain: &[DVec2],
    tan_start: DVec2,
    tan_end: DVec2,
    tolerance: f64,
    out: &mut Vec<CubicBez>,
) -> Result<(), GeomError> {
    let mut stack = vec![(0, chain.len().saturating_sub(1), tan_start, tan_end)];
    while let Some((lo, hi, t1, t2)) = stack.pop() {
        let span = chain
            .get(lo..=hi)
            .ok_or(GeomError::OutOfRange { what: "parameter" })?;
        let fit = fit_single(span, t1, t2, tolerance)?;
        if fit.error <= tolerance || span.len() <= 2 {
            out.push(fit.cubic);
            continue;
        }
        let split = lo + fit.worst;
        let (Some(&before), Some(&at), Some(&after)) = (
            chain.get(split.wrapping_sub(1)),
            chain.get(split),
            chain.get(split + 1),
        ) else {
            out.push(fit.cubic);
            continue;
        };
        let centre =
            unit(before - after)
                .or_else(|| unit(before - at))
                .ok_or(GeomError::Degenerate {
                    what: "coincident_points",
                })?;
        stack.push((split, hi, -centre, t2));
        stack.push((lo, split, t1, centre));
    }
    Ok(())
}

/// A chain of cubics through `points` that stays within `tolerance` millimetres of every
/// input point.
///
/// Algorithm: Schneider 1990, "An algorithm for automatically fitting digitized curves",
/// Graphics Gems I: chord-length parameters, least-squares control lengths with fixed end
/// tangents, up to four Newton reparameterisation passes, and a split at the point of largest
/// error with a shared tangent. Consecutive points closer than `LENGTH_TOLERANCE` are merged
/// first. A turn sharper than 60 degrees at an input point, measured on the polyline simplified
/// to a quarter of `tolerance`, starts a new fit there so the corner stays sharp. For a
/// `closed` ring the last cubic ends at the first point, and the seam is smooth when the ring
/// has no corner.
///
/// # Errors
///
/// `GeomError::InvalidParameter { what: "tolerance" }` for a tolerance that is not positive and
/// finite, `GeomError::NonFinite` for a non-finite point, and
/// `GeomError::Degenerate { what: "too_few_points" }` for fewer than 2 distinct points (3 when
/// `closed`).
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{ParamCurve, fit_cubics};
///
/// let pts: Vec<_> = (0..=20).map(|i| dvec2(i as f64 * 5.0, 0.0)).collect();
/// let fit = fit_cubics(&pts, 0.1, false).unwrap();
/// assert_eq!(fit.len(), 1);
/// assert_eq!(fit[0].end(), dvec2(100.0, 0.0));
/// ```
pub fn fit_cubics(
    points: &[DVec2],
    tolerance: f64,
    closed: bool,
) -> Result<Vec<CubicBez>, GeomError> {
    if !(tolerance.is_finite() && tolerance > 0.0) {
        return Err(GeomError::InvalidParameter { what: "tolerance" });
    }
    if !points.iter().all(|p| p.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    let ring = merge_close(points, closed);
    let m = ring.len();
    if m < if closed { 3 } else { 2 } {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    }
    let kept = simplify_indices(&ring, tolerance / 4.0, closed);
    let corners = corner_indices(&ring, &kept, closed);
    let mut out = Vec::new();
    if closed {
        let smooth = corners.is_empty();
        let starts = if smooth { vec![0] } else { corners };
        let wrap_end = starts.first().copied().unwrap_or(0) + m;
        for (k, &s) in starts.iter().enumerate() {
            let e = starts.get(k + 1).copied().unwrap_or(wrap_end);
            let chain: Vec<DVec2> = (s..=e).filter_map(|i| ring.get(i % m).copied()).collect();
            let (mut t1, mut t2) = one_sided_tangents(&chain)?;
            if smooth
                && let (Some(&prev), Some(&next)) =
                    (ring.get((s + m - 1) % m), ring.get((s + 1) % m))
                && let Some(centre) = unit(next - prev)
            {
                t1 = centre;
                t2 = -centre;
            }
            fit_chain(&chain, t1, t2, tolerance, &mut out)?;
        }
    } else {
        let mut cuts = vec![0];
        cuts.extend(corners);
        cuts.push(m - 1);
        for w in cuts.windows(2) {
            let chain = ring
                .get(w[0]..=w[1])
                .ok_or(GeomError::OutOfRange { what: "parameter" })?;
            let (t1, t2) = one_sided_tangents(chain)?;
            fit_chain(chain, t1, t2, tolerance, &mut out)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
