// SPDX-License-Identifier: GPL-3.0-only
//! Keeps the shape of a spline when it is split.
//!
//! A part of a split spline is a Catmull-Rom spline whose inner tangents come from its neighbours,
//! so after the cut it differs from the original curve it replaces. [`refine_part`] walks the
//! part, compares each sample with the original at the same fraction of length and adds curve
//! points on the original until every sample is within the margin and the length matches.

use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{PatternError, SegmentView, segment_curves};
use seamwright_geom::{GeomError, LENGTH_TOLERANCE, Path};

/// The largest distance, in millimetres, that a part of a split spline may lie from the original
/// curve, and the largest difference between the length of a part and of the original curve it
/// replaces.
pub(in crate::builtin::pattern) const SPLIT_MARGIN_MM: f64 = 0.1;

/// The samples taken along a part for each of its cubic spans.
const SAMPLES_PER_SPAN: usize = 64;

/// A curve point of a part: its object, or `None` for one not yet inserted, and its position in
/// millimetres.
pub(super) type PartVia = (Option<ObjectId>, DVec2);

/// A part of a split spline after refinement: its curve points and its end handles.
pub(super) struct Refined {
    /// The curve points in order along the part.
    pub vias: Vec<PartVia>,
    /// The start handle offset in millimetres; zero is automatic.
    pub handle_start: DVec2,
    /// The end handle offset in millimetres; zero is automatic.
    pub handle_end: DVec2,
}

/// A part of a split spline.
pub(super) struct Part<'a> {
    /// The original segment; its shape is a spline and its id names errors.
    pub segment: &'a SegmentView,
    /// The position of the first end point, in millimetres.
    pub start: DVec2,
    /// The position of the last end point, in millimetres.
    pub end: DVec2,
    /// The start handle offset in millimetres; zero is automatic.
    pub handle_start: DVec2,
    /// The end handle offset in millimetres; zero is automatic.
    pub handle_end: DVec2,
    /// The curve points in order along the part.
    pub vias: Vec<PartVia>,
}

/// A geometry refusal of the part, reported on its segment.
fn geometry(segment: &SegmentView, error: GeomError) -> PatternError {
    PatternError::Geometry {
        object: segment.id,
        error,
    }
}

/// The handle `handle` at `end` of a part, rescaled for the curve point or end point `next`
/// that now follows it, given that `was` followed it when the handle was set. A zero handle is
/// automatic and stays zero.
fn rescaled(handle: DVec2, end: DVec2, next: DVec2, was: DVec2) -> DVec2 {
    if handle == DVec2::ZERO {
        return handle;
    }
    handle * (end.distance(next) / end.distance(was))
}

/// The point of `original` at the fraction `f` of the length range `range` in millimetres.
fn original_at(
    segment: &SegmentView,
    original: &Path,
    range: (f64, f64),
    f: f64,
) -> Result<DVec2, PatternError> {
    original
        .point_at_length(range.0 + f * (range.1 - range.0))
        .map(|at| at.point)
        .map_err(|error| geometry(segment, error))
}

/// The curve points and end handles of `part` after adding the fewest that keep it within `margin` mm of the
/// stretch `range` (start and end lengths in millimetres) of `original`, in length as well.
///
/// Algorithm: walk the part with `SAMPLES_PER_SPAN` samples per span, matching each sample to the
/// original at the same fraction of length. Each run of consecutive samples farther than `margin`
/// gets one curve point, at the original position of its worst sample, inserted in the span that
/// sample lies in. The whole part is walked again after each pass that adds points, because a new
/// point moves the tangents of its neighbours. A pass that finds nothing wrong but a length off by
/// more than `margin` adds a point at the worst sample. A failing sample whose original position
/// already holds a point cannot be improved and gives a geometry error, which reports the walk as
/// unable to converge.
///
/// An explicit end handle keeps its direction and scales with the length of the span next to it, so
/// a point added near an end does not leave a long handle on a short span, which would loop the
/// curve.
pub(super) fn refine_part(
    original: &Path,
    part: &Part<'_>,
    range: (f64, f64),
    margin: f64,
) -> Result<Refined, PatternError> {
    let segment = part.segment;
    let mut view = segment.clone();
    let mut vias = part.vias.clone();
    let first_of = |vias: &[PartVia]| vias.first().map_or(part.end, |via| via.1);
    let last_of = |vias: &[PartVia]| vias.last().map_or(part.start, |via| via.1);
    let (first_was, last_was) = (first_of(&vias), last_of(&vias));
    loop {
        view.handle_start = rescaled(part.handle_start, part.start, first_of(&vias), first_was);
        view.handle_end = rescaled(part.handle_end, part.end, last_of(&vias), last_was);
        let positions: Vec<DVec2> = vias.iter().map(|via| via.1).collect();
        let curves = segment_curves(&view, part.start, part.end, &positions)
            .map_err(|error| geometry(segment, error))?;
        let samples = SAMPLES_PER_SPAN * curves.len();
        let path = Path::new(curves, false).map_err(|error| geometry(segment, error))?;
        let length = path.length();
        let mut runs: Vec<(usize, DVec2, f64)> = Vec::new();
        let mut open: Option<(usize, DVec2, f64)> = None;
        let mut worst: Option<(usize, DVec2, f64)> = None;
        for i in 1..samples {
            let f = i as f64 / samples as f64;
            let here = path
                .point_at_length(f * length)
                .map_err(|error| geometry(segment, error))?;
            let want = original_at(segment, original, range, f)?;
            let gap = here.point.distance(want);
            let candidate = (here.index, want, gap);
            if worst.is_none_or(|w| gap > w.2) {
                worst = Some(candidate);
            }
            if gap > margin {
                if open.is_none_or(|o| gap > o.2) {
                    open = Some(candidate);
                }
            } else if let Some(run) = open.take() {
                runs.push(run);
            }
        }
        runs.extend(open);
        if runs.is_empty() {
            if (length - (range.1 - range.0)).abs() <= margin {
                return Ok(Refined {
                    vias,
                    handle_start: view.handle_start,
                    handle_end: view.handle_end,
                });
            }
            runs.extend(worst);
        }
        let mut added = 0;
        for (index, at, _) in runs.into_iter().rev() {
            let taken = part.start.distance(at) < LENGTH_TOLERANCE
                || part.end.distance(at) < LENGTH_TOLERANCE
                || vias.iter().any(|via| via.1.distance(at) < LENGTH_TOLERANCE);
            if !taken {
                vias.insert(index, (None, at));
                added += 1;
            }
        }
        if added == 0 {
            return Err(geometry(
                segment,
                GeomError::Degenerate {
                    what: "split_not_converged",
                },
            ));
        }
    }
}
