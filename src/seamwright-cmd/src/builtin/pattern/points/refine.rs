// SPDX-License-Identifier: GPL-3.0-only
//! Keeps the shape of a spline when it is split.
//!
//! A part of a split spline is a Catmull-Rom spline whose inner tangents come from its neighbours,
//! so after the cut it differs from the original curve it replaces. [`refine_part`] walks the
//! part, compares each sample with the original at the matching position along its length and adds
//! curve points on the original until every sample is within the margin and the length matches.
//! Every part of a split is walked against the original curve, never against another part.

use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{PatternError, SegmentView, segment_curves};
use seamwright_geom::{GeomError, LENGTH_TOLERANCE, ParamCurve, Path};

use super::offsets;

/// The largest distance, in millimetres, that a part of a split spline may lie from the original
/// curve, and the largest difference between the length of a part and of the original curve it
/// replaces.
pub(super) const SPLIT_MARGIN_MM: f64 = 0.1;

/// The samples taken along each span of a part.
const SAMPLES_PER_SPAN: usize = 64;

/// A curve point of a part.
#[derive(Clone)]
pub(super) struct PartVia {
    /// The point object, or `None` for one not yet inserted.
    pub id: Option<ObjectId>,
    /// The position in millimetres.
    pub at: DVec2,
    /// The length along the original curve at `at`, in millimetres.
    pub arc: f64,
}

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
    /// The curve points in order along the part.
    pub vias: Vec<PartVia>,
    /// The stretch of the original curve the part replaces: start and end lengths in millimetres.
    pub range: (f64, f64),
}

/// A geometry refusal of the part, reported on its segment.
fn geometry(segment: &SegmentView, error: GeomError) -> PatternError {
    PatternError::Geometry {
        object: segment.id,
        error,
    }
}

/// The handles of the stretch from `from` to `to` (lengths in millimetres) of `original`, which
/// lies within one cubic of it: the offset of the first control point from the start of the stretch
/// and of the last control point from its end, in millimetres. They are the control offsets of the
/// piece of that cubic between the two lengths (de Casteljau subdivision), so a span of a part that
/// covers the stretch with these handles leaves each end along the original's own tangent at the
/// speed of the original cubic.
fn stretch_handles(
    segment: &SegmentView,
    original: &Path,
    from: f64,
    to: f64,
) -> Result<(DVec2, DVec2), PatternError> {
    let found = original
        .point_at_length((from + to) / 2.0)
        .map_err(|error| geometry(segment, error))?;
    let curve = &original.curves()[found.index];
    let base = original.length_at(found.index, 0.0);
    let span = curve.length();
    let param = |length: f64| {
        curve
            .t_at_length((length - base).clamp(0.0, span))
            .map_err(|error| geometry(segment, error))
    };
    let (t0, t1) = (param(from)?, param(to)?);
    let (head, _) = curve.split(t1);
    let (_, piece) = head.split(t0 / t1);
    Ok(offsets(&piece))
}

/// The point of `original` at the length `arc` in millimetres.
fn original_at(segment: &SegmentView, original: &Path, arc: f64) -> Result<DVec2, PatternError> {
    original
        .point_at_length(arc)
        .map(|at| at.point)
        .map_err(|error| geometry(segment, error))
}

/// The largest distance in millimetres between `path` and the stretch `range` (start and end
/// lengths in millimetres) of `original`, matching each sample to the original at the same
/// fraction of length, with `SAMPLES_PER_SPAN` samples per cubic of `path`.
fn registered_gap(
    segment: &SegmentView,
    original: &Path,
    path: &Path,
    range: (f64, f64),
) -> Result<f64, PatternError> {
    let samples = SAMPLES_PER_SPAN * path.curves().len();
    let length = path.length();
    let mut worst = 0.0_f64;
    for i in 1..samples {
        let f = i as f64 / samples as f64;
        let here = path
            .point_at_length(f * length)
            .map_err(|error| geometry(segment, error))?;
        let want = original_at(segment, original, range.0 + f * (range.1 - range.0))?;
        worst = worst.max(here.point.distance(want));
    }
    Ok(worst)
}

/// A sample farther than the margin from the original: the original's position there, the gap and
/// the length along the original, in millimetres.
type Miss = (DVec2, f64, f64);

/// The curve points and end handles of `part` after adding curve points on the stretch
/// `part.range` of `original` until the part is within `SPLIT_MARGIN_MM` of that stretch in
/// shape and in length.
///
/// Algorithm: walk every span of the part (the stretch between two neighbouring points) with
/// `SAMPLES_PER_SPAN` samples. A span runs between two points that lie on the original, so a sample
/// at a fraction of the span's length is matched to the original at the same fraction of the
/// original's length between those two points. Each run of consecutive samples farther than the
/// margin gets one curve point, at the original position of its worst sample, placed among the
/// part's points by its length along the original. The whole part is walked again after each pass
/// that adds points, because a new point moves the tangents of its neighbours. When no span has a
/// failing sample, the part is checked as a whole: its samples are matched to the original at the
/// same fraction of the whole length (`registered_gap`), and its length is compared with the
/// stretch's. The part is returned when that check is within the margin. Otherwise a point is added at
/// the middle, along the original, of the span whose length differs most from the original's. There
/// is no limit on the number of points or passes.
///
/// What is shown: every point added lies on the original and splits one span in two, either under
/// a failing sample or at the middle of the span whose length differs most, so the stretch of original
/// between neighbouring points only shrinks, and each pass adds at least one point or returns an
/// error. The two end handles are recomputed from the original on every pass (see `stretch_handles`),
/// so no handle keeps a length set for a longer span.
///
/// What is not shown: that the gap and the length difference reach the margin as the spans shrink.
/// No rate or bound is derived, and the whole-part length correction has no argument of its own. The
/// expectation rests on the part being a Catmull-Rom spline through points on the original, whose
/// end spans are pieces of the original's own cubics; that such a spline approaches the original
/// in shape and length as the stretches shrink is assumed here, not proven.
///
/// What is measured, all with the shipped margin, by splitting once with `pattern.add_point`,
/// `split_segment`, equal parts or a via converted to a corner: 66 inputs on the test spline (nine
/// end-handle shapes with 500, 2000 and 8000 mm handles, each at three cuts, and 39 random splines
/// of 1 to 6 vias with explicit handles up to 100 mm) and 240 random cases of 1 to 7 vias with
/// handles up to 400 mm (single cuts, 2 to 40 equal parts, a via to a corner, cuts near a via). All
/// of them finished, and none returned `split_not_converged`. A 2000-sample check of each result
/// stayed within 0.1004 mm in shape; one result, an 8000 mm start handle cut at 90%, measured
/// 0.10017 mm, above the margin by less than the sample spacing (the walk checks
/// `SAMPLES_PER_SPAN` samples per span, so a gap between samples can exceed the margin slightly).
/// Run time grows faster than the number of points: in a release build the slowest of these took
/// 2.7 s and 4.8 s (seven zigzag vias of 60 mm over 100 mm with large end handles, ending with 80
/// and 93 points) and typical random cases 0.1 to 0.6 s; a debug build took up to 86 s on a
/// spline with both handles at 8000 mm.
///
/// Errors: the walk returns a geometry error in two ways. A pass that can add nothing, because
/// every position it needs lies within `LENGTH_TOLERANCE` (1e-6 mm, measured in space, not along
/// the curve) of the part's start, its end or an existing point, reports `split_not_converged`;
/// that includes a position at a different arc length that coincides in space, such as a self
/// crossing, and spans shorter than `LENGTH_TOLERANCE`. A cut about 1e-6 mm from an existing via
/// fails earlier, when the spline is built, with `coincident_points` (6 of 240 near-via cuts of
/// that distance; cuts 1e-8 mm from a via snap to it, and cuts 1e-4 and 1e-2 mm from one passed).
pub(super) fn refine_part(original: &Path, part: &Part<'_>) -> Result<Refined, PatternError> {
    let segment = part.segment;
    let (lo, hi) = part.range;
    let mut vias = part.vias.clone();
    let mut view = segment.clone();
    loop {
        let first_arc = vias.first().map_or(hi, |via| via.arc);
        let last_arc = vias.last().map_or(lo, |via| via.arc);
        view.handle_start = stretch_handles(segment, original, lo, first_arc)?.0;
        view.handle_end = stretch_handles(segment, original, last_arc, hi)?.1;
        let positions: Vec<DVec2> = vias.iter().map(|via| via.at).collect();
        let curves = segment_curves(&view, part.start, part.end, &positions)
            .map_err(|error| geometry(segment, error))?;
        let anchors: Vec<f64> = std::iter::once(lo)
            .chain(vias.iter().map(|via| via.arc))
            .chain(std::iter::once(hi))
            .collect();
        let mut found: Vec<Miss> = Vec::new();
        for (span, curve) in curves.iter().enumerate() {
            let (from, to) = (anchors[span], anchors[span + 1]);
            let length = curve.length();
            let mut open: Option<Miss> = None;
            for i in 1..SAMPLES_PER_SPAN {
                let u = i as f64 / SAMPLES_PER_SPAN as f64;
                let t = curve
                    .t_at_length(u * length)
                    .map_err(|error| geometry(segment, error))?;
                let arc = from + u * (to - from);
                let want = original_at(segment, original, arc)?;
                let gap = curve.eval(t).distance(want);
                if gap > SPLIT_MARGIN_MM {
                    if open.is_none_or(|o| gap > o.1) {
                        open = Some((want, gap, arc));
                    }
                } else if let Some(run) = open.take() {
                    found.push(run);
                }
            }
            found.extend(open);
        }
        if found.is_empty() {
            let path =
                Path::new(curves.clone(), false).map_err(|error| geometry(segment, error))?;
            let within = (path.length() - (hi - lo)).abs() <= SPLIT_MARGIN_MM
                && registered_gap(segment, original, &path, part.range)? <= SPLIT_MARGIN_MM;
            if within {
                return Ok(Refined {
                    vias,
                    handle_start: view.handle_start,
                    handle_end: view.handle_end,
                });
            }
            let off =
                |span: usize| (curves[span].length() - (anchors[span + 1] - anchors[span])).abs();
            let worst = (0..curves.len()).fold(
                0,
                |best, span| {
                    if off(span) > off(best) { span } else { best }
                },
            );
            let arc = (anchors[worst] + anchors[worst + 1]) / 2.0;
            found.push((original_at(segment, original, arc)?, 0.0, arc));
        }
        let mut added = 0;
        for (at, _, arc) in found {
            let taken = part.start.distance(at) < LENGTH_TOLERANCE
                || part.end.distance(at) < LENGTH_TOLERANCE
                || vias
                    .iter()
                    .any(|via| via.at.distance(at) < LENGTH_TOLERANCE);
            if !taken {
                let index = vias.partition_point(|via| via.arc < arc);
                vias.insert(index, PartVia { id: None, at, arc });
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
