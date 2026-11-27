// SPDX-License-Identifier: GPL-3.0-only
//! Reducing the number of vias of a spline and the joints of a cubic chain.

use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::fit::fit_single;
use crate::spline::catmull_rom;
use glam::DVec2;

/// Samples taken per original span when a removal is measured.
const SAMPLES_PER_SPAN: usize = 16;

/// How far a reduction goes.
///
/// # Examples
///
/// ```
/// use seamwright_geom::ReduceTarget;
///
/// assert_eq!(ReduceTarget::Ratio(0.5), ReduceTarget::Ratio(0.5));
/// assert_ne!(ReduceTarget::Ratio(0.5), ReduceTarget::Tolerance(0.5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReduceTarget {
    /// Keep this share, in `[0, 1]`, of the removable points, rounded up.
    Ratio(f64),
    /// Remove points while the result stays within this distance, in millimetres, of the
    /// original curve.
    Tolerance(f64),
}

/// A cubic chain after joints were removed.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{CubicBez, ReduceTarget, reduce_cubic_chain};
///
/// let c = CubicBez::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(20.0, 0.0), dvec2(30.0, 0.0)).unwrap();
/// let d = CubicBez::new(dvec2(30.0, 0.0), dvec2(40.0, 0.0), dvec2(50.0, 0.0), dvec2(60.0, 0.0)).unwrap();
/// let r = reduce_cubic_chain(&[c, d], &[false], ReduceTarget::Tolerance(0.01)).unwrap();
/// assert!(r.kept_joints.is_empty());
/// assert_eq!(r.cubics.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ReducedChain {
    /// Indices, ascending, of the input joints that remain; joint `i` sits between input
    /// cubics `i` and `i + 1`.
    pub kept_joints: Vec<usize>,
    /// The cubics of the reduced chain, one more than `kept_joints`.
    pub cubics: Vec<CubicBez>,
}

/// Checks `target` and returns the number of removable points to keep (0 for a tolerance).
fn kept_goal(target: ReduceTarget, removable: usize) -> Result<usize, GeomError> {
    match target {
        ReduceTarget::Ratio(r) if r.is_finite() && (0.0..=1.0).contains(&r) => {
            Ok(((r * removable as f64).ceil() as usize).min(removable))
        }
        ReduceTarget::Ratio(_) => Err(GeomError::InvalidParameter { what: "ratio" }),
        ReduceTarget::Tolerance(d) if d.is_finite() && d >= 0.0 => Ok(0),
        ReduceTarget::Tolerance(_) => Err(GeomError::InvalidParameter { what: "tolerance" }),
    }
}

/// The distance, in millimetres, from `p` to the nearest of `curves`.
fn distance_to_curves(p: DVec2, curves: &[CubicBez]) -> f64 {
    curves
        .iter()
        .map(|c| Curve::Cubic(*c).closest(p).distance)
        .fold(f64::INFINITY, f64::min)
}

/// The largest distance, in millimetres, from samples of `originals` to `candidate`.
fn max_deviation(originals: &[CubicBez], candidate: &[CubicBez]) -> f64 {
    let mut worst = 0.0_f64;
    for c in originals {
        for i in 0..=SAMPLES_PER_SPAN {
            let p = c.eval(i as f64 / SAMPLES_PER_SPAN as f64);
            worst = worst.max(distance_to_curves(p, candidate));
        }
    }
    worst
}

/// The cost, in millimetres, of removing the via at `pos` in `kept`: the deviation of the
/// affected original spans from the spline through the remaining points. Infinite when the
/// remaining points cannot form a spline.
fn via_cost(
    points: &[DVec2],
    original: &[CubicBez],
    kept: &[usize],
    pos: usize,
    handles: (Option<DVec2>, Option<DVec2>),
) -> f64 {
    let remaining: Vec<DVec2> = kept
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != pos)
        .filter_map(|(_, &k)| points.get(k).copied())
        .collect();
    let Ok(candidate) = catmull_rom(&remaining, handles.0, handles.1) else {
        return f64::INFINITY;
    };
    let last = kept.len().saturating_sub(1);
    let (Some(&from), Some(&to)) = (
        kept.get(pos.saturating_sub(2)),
        kept.get((pos + 2).min(last)),
    ) else {
        return f64::INFINITY;
    };
    let first_span = pos.saturating_sub(2);
    let last_span = pos.min(candidate.len().saturating_sub(1));
    let (Some(originals), Some(changed)) = (
        original.get(from..to),
        candidate.get(first_span..=last_span),
    ) else {
        return f64::INFINITY;
    };
    max_deviation(originals, changed)
}

/// The vias of a spline that survive a reduction.
///
/// `points` holds the start, the vias and the end of a centripetal spline (see
/// `catmull_rom`, which also takes the end handles). The result lists the indices into
/// `points`, each in `1..points.len() - 1` and ascending, of the vias kept.
///
/// Algorithm: greedy elimination in the order of least added deviation (Visvalingam and Whyatt
/// 1993, "Line generalisation by repeated elimination of points", Cartographic Journal 30(1)).
/// The cost of removing a via is the largest distance from 16 samples per original span of the
/// affected range to the spline through the remaining points; the samples come from the
/// original spline, so the error never accumulates over removals. Each removal re-evaluates
/// `catmull_rom` over the remaining points.
///
/// # Errors
///
/// The errors of `catmull_rom` for `points` and the handles,
/// `GeomError::InvalidParameter { what: "ratio" }` for a ratio outside `[0, 1]`, and
/// `GeomError::InvalidParameter { what: "tolerance" }` for a negative or non-finite tolerance.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{ReduceTarget, reduce_spline_vias};
///
/// let line: Vec<_> = (0..=4).map(|i| dvec2(i as f64 * 25.0, 0.0)).collect();
/// let kept = reduce_spline_vias(&line, None, None, ReduceTarget::Tolerance(0.01)).unwrap();
/// assert!(kept.is_empty());
/// ```
pub fn reduce_spline_vias(
    points: &[DVec2],
    start_handle: Option<DVec2>,
    end_handle: Option<DVec2>,
    target: ReduceTarget,
) -> Result<Vec<usize>, GeomError> {
    let original = catmull_rom(points, start_handle, end_handle)?;
    let removable = points.len().saturating_sub(2);
    let goal = kept_goal(target, removable)?;
    let mut kept: Vec<usize> = (0..points.len()).collect();
    let mut costs: Vec<Option<f64>> = vec![None; kept.len()];
    while kept.len().saturating_sub(2) > goal {
        let mut best: Option<(usize, f64)> = None;
        for pos in 1..kept.len() - 1 {
            let cost = match costs.get(pos).copied().flatten() {
                Some(c) => c,
                None => {
                    let c = via_cost(points, &original, &kept, pos, (start_handle, end_handle));
                    if let Some(slot) = costs.get_mut(pos) {
                        *slot = Some(c);
                    }
                    c
                }
            };
            if best.is_none_or(|(_, b)| cost < b) {
                best = Some((pos, cost));
            }
        }
        let Some((pos, cost)) = best else { break };
        let over = matches!(target, ReduceTarget::Tolerance(d) if cost > d);
        if !cost.is_finite() || over {
            break;
        }
        kept.remove(pos);
        costs.remove(pos);
        for q in pos.saturating_sub(3)..=pos + 2 {
            if let Some(slot) = costs.get_mut(q) {
                *slot = None;
            }
        }
    }
    Ok(kept
        .get(1..kept.len() - 1)
        .map(<[usize]>::to_vec)
        .unwrap_or_default())
}

/// The index of the first original cubic of span `span` when `joints` are the kept joints.
fn span_start(joints: &[usize], span: usize) -> usize {
    match span.checked_sub(1).and_then(|i| joints.get(i)) {
        Some(j) => j + 1,
        None => 0,
    }
}

/// Merges the two spans around the joint at `pos` into one cubic and returns the cost, in
/// millimetres, of the merge with that cubic.
///
/// The cubic is one Schneider fit to 16 samples per original cubic, keeping the outer end
/// tangents of the merged range.
fn merge_cost(
    cubics: &[CubicBez],
    joints: &[usize],
    pos: usize,
) -> Result<(f64, CubicBez), GeomError> {
    let lo = span_start(joints, pos);
    let hi = if pos + 1 < joints.len() {
        span_start(joints, pos + 2)
    } else {
        cubics.len()
    };
    let range = cubics
        .get(lo..hi)
        .ok_or(GeomError::OutOfRange { what: "parameter" })?;
    let mut samples: Vec<DVec2> = Vec::with_capacity(range.len() * SAMPLES_PER_SPAN + 1);
    for c in range {
        samples.extend((0..SAMPLES_PER_SPAN).map(|i| c.eval(i as f64 / SAMPLES_PER_SPAN as f64)));
    }
    let (Some(first), Some(last)) = (range.first(), range.last()) else {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    };
    samples.push(last.end());
    let degenerate = GeomError::Degenerate {
        what: "zero_length",
    };
    let t1 = first.tangent(0.0).ok_or(degenerate.clone())?;
    let t2 = -last.tangent(1.0).ok_or(degenerate)?;
    let fit = fit_single(&samples, t1, t2, 0.0)?;
    let merged = [fit.cubic];
    Ok((max_deviation(range, &merged), fit.cubic))
}

/// The chain that survives removing joints between cubics.
///
/// `pinned[i]` marks joint `i`, between cubic `i` and cubic `i + 1`, as one that stays.
/// `Ratio(r)` keeps `ceil(r * removable)` of the unpinned joints; `Tolerance(d)` removes
/// joints while every sample of the original curve stays within `d` millimetres of the result.
///
/// Algorithm: greedy elimination in the order of least added deviation (Visvalingam and Whyatt
/// 1993, Cartographic Journal 30(1)). Removing a joint replaces its two spans with one cubic
/// fitted by Schneider's method (see `fit_cubics`) with the outer end tangents kept; the cost
/// is the largest distance from 16 samples per original cubic of the merged range to that
/// cubic, so the error never accumulates over removals.
///
/// # Errors
///
/// `GeomError::Degenerate { what: "too_few_points" }` for an empty chain,
/// `GeomError::OutOfRange { what: "parameter" }` when `pinned.len()` is not
/// `cubics.len() - 1`, `GeomError::InvalidParameter` for a bad ratio or tolerance, and the
/// errors of the fit.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{CubicBez, ReduceTarget, reduce_cubic_chain};
///
/// let c = CubicBez::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(20.0, 0.0), dvec2(30.0, 0.0)).unwrap();
/// let d = CubicBez::new(dvec2(30.0, 0.0), dvec2(40.0, 0.0), dvec2(50.0, 0.0), dvec2(60.0, 0.0)).unwrap();
/// let pinned = reduce_cubic_chain(&[c, d], &[true], ReduceTarget::Ratio(0.0)).unwrap();
/// assert_eq!(pinned.kept_joints, vec![0]);
/// ```
pub fn reduce_cubic_chain(
    cubics: &[CubicBez],
    pinned: &[bool],
    target: ReduceTarget,
) -> Result<ReducedChain, GeomError> {
    if cubics.is_empty() {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    }
    if pinned.len() + 1 != cubics.len() {
        return Err(GeomError::OutOfRange { what: "parameter" });
    }
    let removable = pinned.iter().filter(|p| !**p).count();
    let goal = kept_goal(target, removable)?;
    let mut joints: Vec<usize> = (0..pinned.len()).collect();
    let mut spans: Vec<CubicBez> = cubics.to_vec();
    let mut costs: Vec<Option<(f64, CubicBez)>> = vec![None; joints.len()];
    let is_pinned = |joint: usize| pinned.get(joint).copied().unwrap_or(true);
    loop {
        if joints.iter().filter(|&&j| !is_pinned(j)).count() <= goal {
            break;
        }
        let mut best: Option<(usize, f64, CubicBez)> = None;
        for (pos, &joint) in joints.iter().enumerate() {
            if is_pinned(joint) {
                continue;
            }
            let entry = match costs.get(pos).copied().flatten() {
                Some(e) => e,
                None => {
                    let e = merge_cost(cubics, &joints, pos)?;
                    if let Some(slot) = costs.get_mut(pos) {
                        *slot = Some(e);
                    }
                    e
                }
            };
            if best.is_none_or(|(_, b, _)| entry.0 < b) {
                best = Some((pos, entry.0, entry.1));
            }
        }
        let Some((pos, cost, merged)) = best else {
            break;
        };
        if matches!(target, ReduceTarget::Tolerance(d) if cost > d) {
            break;
        }
        if let Some(slot) = spans.get_mut(pos) {
            *slot = merged;
        }
        spans.remove(pos + 1);
        joints.remove(pos);
        costs.remove(pos);
        for q in [pos.wrapping_sub(1), pos] {
            if let Some(slot) = costs.get_mut(q) {
                *slot = None;
            }
        }
    }
    Ok(ReducedChain {
        kept_joints: joints,
        cubics: spans,
    })
}

#[cfg(test)]
mod tests;
