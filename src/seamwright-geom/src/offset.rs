// SPDX-License-Identifier: GPL-3.0-only
//! Offsets of curves and paths: cubic approximation of the parallel curve, with corner joins.

use crate::arc::CircleArc;
use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::line::LineSeg;
use crate::path::Path;
use crate::quadrature::integrate;
use crate::tolerance::{ANGLE_TOLERANCE, LENGTH_TOLERANCE};
use glam::DVec2;

/// Deepest halving of a curve whose offset does not fit within the tolerance.
const MAX_DEPTH: u32 = 16;

/// Number of interior parameters at which a fitted cubic is checked against the exact offset.
const CHECK_SAMPLES: usize = 8;

/// Parameter half-width of the finite difference that approximates the second derivative.
const SECOND_DERIVATIVE_STEP: f64 = 1e-5;

/// Absolute tolerance, in millimetres, of the offset arc length that sizes the cubic handles.
const OFFSET_LENGTH_TOLERANCE: f64 = 1e-6;

/// Smallest speed, in millimetres per unit of parameter, at which curvature is still defined.
const MIN_SPEED: f64 = 1e-12;

/// How the outer side of a corner is closed when a path is offset.
///
/// # Examples
///
/// ```
/// use seamwright_geom::Join;
///
/// let join = Join::Miter { limit: 4.0 };
/// assert_ne!(join, Join::Bevel);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Join {
    /// Extend both offset pieces along their end tangents to their meeting point. The miter
    /// falls back to a bevel when its length from the corner exceeds `limit × |distance|`.
    Miter {
        /// Largest miter length as a multiple of the offset distance.
        limit: f64,
    },
    /// A circular arc about the corner, of radius `|distance|`.
    Round,
    /// A straight segment between the two offset ends.
    Bevel,
}

/// The second derivative of `curve` at `t`, in millimetres per unit of parameter squared, by a
/// central difference of the first derivative (one-sided at the ends).
fn second_derivative(curve: &Curve, t: f64) -> DVec2 {
    let lo = (t - SECOND_DERIVATIVE_STEP).max(0.0);
    let hi = (t + SECOND_DERIVATIVE_STEP).min(1.0);
    (curve.deriv(hi) - curve.deriv(lo)) / (hi - lo)
}

/// The speed of the exact offset at `t`, in millimetres per unit of parameter.
///
/// For `O(t) = B(t) + d n(t)` the speed is `|B'| |1 - d k|` with signed curvature `k`, which
/// equals `|s - d (B' x B'') / s^2|` for `s = |B'|`.
fn offset_speed(curve: &Curve, d: f64, t: f64) -> f64 {
    let v = curve.deriv(t);
    let s = v.length();
    if s < MIN_SPEED {
        return s;
    }
    (s - d * v.perp_dot(second_derivative(curve, t)) / (s * s)).abs()
}

/// The point and unit direction of travel of the exact offset at `t` (0 or 1).
///
/// The direction is the curve tangent, reversed where `1 - d k` is negative.
fn offset_end(curve: &Curve, d: f64, t: f64) -> Result<(DVec2, DVec2), GeomError> {
    let tangent = curve.tangent(t).ok_or(GeomError::Degenerate {
        what: "zero_length",
    })?;
    let v = curve.deriv(t);
    let s = v.length();
    let factor = if s < MIN_SPEED {
        1.0
    } else {
        1.0 - d * v.perp_dot(second_derivative(curve, t)) / (s * s * s)
    };
    let direction = if factor < 0.0 { -tangent } else { tangent };
    Ok((curve.eval(t) + d * tangent.perp(), direction))
}

/// The cubic Hermite approximation of the offset of `curve` over its whole parameter range.
///
/// The end points and end directions are exact; both handles have a third of the offset arc
/// length.
fn hermite_offset(curve: &Curve, d: f64) -> Result<CubicBez, GeomError> {
    let (p0, d0) = offset_end(curve, d, 0.0)?;
    let (p3, d3) = offset_end(curve, d, 1.0)?;
    let arc = integrate(
        |t| offset_speed(curve, d, t),
        0.0,
        1.0,
        OFFSET_LENGTH_TOLERANCE,
    );
    let handle = arc / 3.0;
    CubicBez::new(p0, p0 + handle * d0, p3 - handle * d3, p3)
}

/// Whether `candidate` stays within `tolerance` millimetres of the offset of `curve` at
/// `CHECK_SAMPLES` interior parameters.
///
/// The error of a sample is the difference between its distance to `curve` and `|d|`.
fn fits(curve: &Curve, candidate: &CubicBez, d: f64, tolerance: f64) -> bool {
    (1..=CHECK_SAMPLES).all(|k| {
        let sample = candidate.eval(k as f64 / (CHECK_SAMPLES + 1) as f64);
        (curve.closest(sample).distance - d.abs()).abs() <= tolerance
    })
}

/// Appends the cubics approximating the offset of `curve`, halving the curve while a cubic does
/// not fit.
fn fit(
    curve: &Curve,
    d: f64,
    tolerance: f64,
    depth: u32,
    out: &mut Vec<Curve>,
) -> Result<(), GeomError> {
    let candidate = hermite_offset(curve, d)?;
    if depth < MAX_DEPTH && !fits(curve, &candidate, d, tolerance) {
        let (a, b) = curve.split(0.5);
        fit(&a, d, tolerance, depth + 1, out)?;
        return fit(&b, d, tolerance, depth + 1, out);
    }
    out.push(Curve::Cubic(candidate));
    Ok(())
}

/// The curves that trace the parallel curve of `curve` at `distance` millimetres, positive to
/// the left of travel.
///
/// A line gives one line. A conic or cubic gives cubics.
///
/// Algorithm: cubic Hermite approximation of the exact offset `B(t) + d n(t)`. The end points
/// and end tangents come from the exact offset and the end tangent lengths from the arc length
/// of the offset. The cubic is checked at 8 interior samples against the exact offset distance;
/// a span whose error exceeds `tolerance` is halved, to depth 16 (Elber, Lee and Kim 1997,
/// "Comparing offset curve approximation methods", IEEE Computer Graphics and Applications
/// 17(3)). Where `|distance|` exceeds the local radius of curvature the result may cusp, and
/// loops are not removed.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite argument,
/// `GeomError::InvalidParameter { what: "tolerance" }` for `tolerance <= 0`, and
/// `GeomError::Degenerate { what: "zero_length" }` for a curve with no direction at an end.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg, ParamCurve, offset_curve};
///
/// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
/// let offset = offset_curve(&line, 2.0, 0.01).unwrap();
/// assert_eq!(offset[0].start(), dvec2(0.0, 2.0));
/// ```
pub fn offset_curve(curve: &Curve, distance: f64, tolerance: f64) -> Result<Vec<Curve>, GeomError> {
    if !(distance.is_finite() && tolerance.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    if tolerance <= 0.0 {
        return Err(GeomError::InvalidParameter { what: "tolerance" });
    }
    if let Curve::Line(line) = curve {
        let normal = (line.p1 - line.p0).normalize().perp() * distance;
        return Ok(vec![Curve::Line(LineSeg::new(
            line.p0 + normal,
            line.p1 + normal,
        )?)]);
    }
    let mut out = Vec::new();
    fit(curve, distance, tolerance, 0, &mut out)?;
    Ok(out)
}

/// A line from `a` to `b`, or nothing when they are within `LENGTH_TOLERANCE`.
fn connector(a: DVec2, b: DVec2) -> Result<Vec<Curve>, GeomError> {
    if a.distance(b) < LENGTH_TOLERANCE {
        return Ok(Vec::new());
    }
    Ok(vec![Curve::Line(LineSeg::new(a, b)?)])
}

/// The curves that close the outer side of a corner at `vertex`, from the end `a` of the
/// incoming offset to the start `b` of the outgoing offset. `ta` and `tb` are the unit
/// tangents of the original curves at the corner.
fn outer_join(
    join: Join,
    vertex: DVec2,
    (a, ta): (DVec2, DVec2),
    (b, tb): (DVec2, DVec2),
    distance: f64,
) -> Result<Vec<Curve>, GeomError> {
    match join {
        Join::Bevel => connector(a, b),
        Join::Miter { limit } => {
            let denominator = ta.perp_dot(tb);
            if denominator.abs() < ANGLE_TOLERANCE {
                return connector(a, b);
            }
            let along = (b - a).perp_dot(tb) / denominator;
            let tip = a + along * ta;
            if along < 0.0 || tip.distance(vertex) > limit * distance.abs() {
                return connector(a, b);
            }
            let mut pieces = connector(a, tip)?;
            pieces.extend(connector(tip, b)?);
            Ok(pieces)
        }
        Join::Round => {
            let (from, to) = (a - vertex, b - vertex);
            let sweep = from.angle_to(to);
            if sweep.abs() < ANGLE_TOLERANCE {
                return connector(a, b);
            }
            let arc = CircleArc::new(vertex, distance.abs(), from.to_angle(), sweep)?;
            Ok(arc.to_conics().into_iter().map(Curve::Conic).collect())
        }
    }
}

/// `curve` with its end point moved to `p`.
fn with_end(curve: Curve, p: DVec2) -> Curve {
    match curve {
        Curve::Line(c) => Curve::Line(LineSeg { p1: p, ..c }),
        Curve::Conic(c) => Curve::Conic(crate::conic::Conic { p2: p, ..c }),
        Curve::Cubic(c) => Curve::Cubic(CubicBez { p3: p, ..c }),
    }
}

/// `curve` with its start point moved to `p`.
fn with_start(curve: Curve, p: DVec2) -> Curve {
    match curve {
        Curve::Line(c) => Curve::Line(LineSeg { p0: p, ..c }),
        Curve::Conic(c) => Curve::Conic(crate::conic::Conic { p0: p, ..c }),
        Curve::Cubic(c) => Curve::Cubic(CubicBez { p0: p, ..c }),
    }
}

/// Whether `curve` is longer than `LENGTH_TOLERANCE`.
fn has_length(curve: &Curve) -> bool {
    curve.length() > LENGTH_TOLERANCE
}

/// Trims the end of the chain `incoming` and the start of the chain `outgoing` at their
/// mutual intersection nearest the corner. Returns `false` when they do not intersect.
fn trim_inner(incoming: &mut Vec<Curve>, outgoing: &mut Vec<Curve>) -> Result<bool, GeomError> {
    let a = Path::new(incoming.clone(), false)?;
    let b = Path::new(outgoing.clone(), false)?;
    let a_total = a.length();
    let best = a
        .intersections(&b)
        .into_iter()
        .map(|c| {
            let cost = a_total - a.length_at(c.a.0, c.a.1) + b.length_at(c.b.0, c.b.1);
            (cost, c)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0));
    let Some((_, crossing)) = best else {
        return Ok(false);
    };
    let (index_a, t_a) = crossing.a;
    let (index_b, t_b) = crossing.b;
    let mut kept: Vec<Curve> = a.curves().iter().take(index_a).copied().collect();
    if let Some(piece) = a.curves().get(index_a) {
        kept.push(piece.split(t_a).0);
    }
    let mut rest: Vec<Curve> = b
        .curves()
        .get(index_b)
        .map(|piece| piece.split(t_b).1)
        .into_iter()
        .collect();
    rest.extend(b.curves().iter().skip(index_b + 1).copied());
    kept.retain(has_length);
    rest.retain(has_length);
    let (Some(last), Some(first)) = (kept.pop(), rest.first().copied()) else {
        return Err(GeomError::Degenerate {
            what: "zero_length",
        });
    };
    kept.push(with_end(last, crossing.point));
    rest[0] = with_start(first, crossing.point);
    *incoming = kept;
    *outgoing = rest;
    Ok(true)
}

/// The curves traced by offsetting every curve of `path` by `distance` millimetres, positive
/// to the left of travel, with the corners joined.
///
/// Consecutive offset pieces that meet within `LENGTH_TOLERANCE` get nothing added. On the
/// outer side of a corner the `join` is added. On the inner side both pieces are trimmed at
/// their first mutual intersection, or joined by a straight connector when they do not
/// intersect. `Join::Miter` falls back to a bevel when the miter length exceeds
/// `limit × |distance|`. A closed path stays closed.
///
/// # Errors
///
/// The errors of `offset_curve`, `GeomError::Discontinuous` when the pieces cannot be chained,
/// and `GeomError::Degenerate { what: "zero_length" }` when trimming removes a whole curve.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, Join, LineSeg, Path, offset_path};
///
/// let p = [dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0), dvec2(0.0, 100.0)];
/// let square = Path::new(
///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
///     true,
/// )
/// .unwrap();
/// let outer = offset_path(&square, -10.0, Join::Miter { limit: 4.0 }, 0.01).unwrap();
/// assert!((outer.signed_area().unwrap() - 14400.0).abs() < 1e-6);
/// ```
pub fn offset_path(
    path: &Path,
    distance: f64,
    join: Join,
    tolerance: f64,
) -> Result<Path, GeomError> {
    let originals = path.curves();
    let count = originals.len();
    let mut chains: Vec<Vec<Curve>> = originals
        .iter()
        .map(|c| offset_curve(c, distance, tolerance))
        .collect::<Result<_, _>>()?;
    let joints = if path.is_closed() { count } else { count - 1 };
    let mut between: Vec<Vec<Curve>> = vec![Vec::new(); count];
    for i in 0..joints {
        let j = (i + 1) % count;
        let (Some(a), Some(b)) = (
            chains[i].last().map(ParamCurve::end),
            chains[j].first().map(ParamCurve::start),
        ) else {
            return Err(GeomError::Degenerate {
                what: "zero_length",
            });
        };
        if a.distance(b) <= LENGTH_TOLERANCE {
            continue;
        }
        let tangents = originals[i].tangent(1.0).zip(originals[j].tangent(0.0));
        let outer = tangents.is_some_and(|(ta, tb)| ta.perp_dot(tb) * distance < 0.0);
        if let (true, Some((ta, tb))) = (outer, tangents) {
            between[i] = outer_join(join, originals[i].end(), (a, ta), (b, tb), distance)?;
            continue;
        }
        let trimmed = if i == j {
            false
        } else {
            let mut incoming = std::mem::take(&mut chains[i]);
            let mut outgoing = std::mem::take(&mut chains[j]);
            let result = trim_inner(&mut incoming, &mut outgoing);
            chains[i] = incoming;
            chains[j] = outgoing;
            result?
        };
        if !trimmed {
            between[i] = connector(a, b)?;
        }
    }
    let mut curves = Vec::new();
    for (chain, joint) in chains.into_iter().zip(between) {
        curves.extend(chain);
        curves.extend(joint);
    }
    Path::new(curves, path.is_closed())
}

#[cfg(test)]
mod tests;
