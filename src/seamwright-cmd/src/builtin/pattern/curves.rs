// SPDX-License-Identifier: GPL-3.0-only
//! The commands that reshape curves: bending a segment through a point, scaling the curvature of a
//! segment, rounding a corner, and removing curve points and vertices that a curve does not need.
//!
//! Every command refuses a locked target with `PatternError::Locked` and ends by calling
//! [`check_pieces`] on the pieces it touched inside the edit, so a refusal rolls the run back.
//!
//! Bending moves the control values of a segment so that its curve passes through a target point
//! at a given fraction of its length (a Bezier through the Bernstein weights of its handles, a
//! conic through the rational weights of its control point, a spline by moving its nearest curve
//! point). Rounding a corner cuts both segments at the same distance from the corner and joins
//! the cuts with a Bezier whose handles lie along the cut tangents. Reduction removes spline
//! curve points with the greedy elimination of `reduce_spline_vias` and merges chains of smooth
//! Beziers with `reduce_cubic_chain` (Visvalingam and Whyatt 1993, Cartographic Journal 30(1)).

use std::collections::BTreeSet;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourGeom, ContourView, PatternError, PatternGeometry, PatternKinds, SegmentShape,
};
use seamwright_doc::{
    Document, ObjectId, ParamDef, ParamType, ParamValues, Transaction, Unit, Value,
};
use seamwright_geom::{
    CubicBez, Curve, ReduceTarget, ReducedChain, reduce_cubic_chain, reduce_spline_vias,
};

use crate::builtin::pattern::create::{choice, def, id, number, number_def, pn, point};
use crate::builtin::pattern::ops::{
    active_geometry, check_pieces, ensure_unlocked, insert_point, object, read_point,
};
use crate::builtin::pattern::points::{
    SegmentData, choice_def, contour_of, joining, owner_of, point_arg, ref_def, schema,
    segment_arg, segment_def, selected, split_segment, unlocked, write_shape,
};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError, Selection};

#[cfg(test)]
mod tests;

/// The id of the command that bends a segment through a point.
pub const CMD_BEND_SEGMENT: &str = "pattern.bend_segment";
/// The id of the command that scales the curvature of a segment.
pub const CMD_SCALE_CURVATURE: &str = "pattern.scale_curvature";
/// The id of the command that rounds a corner.
pub const CMD_SMOOTH_CORNER: &str = "pattern.smooth_corner";
/// The id of the command that removes curve points and vertices a curve does not need.
pub const CMD_REDUCE_POINTS: &str = "pattern.reduce_points";

/// The name of the segment parameter.
const SEGMENT: &str = "segment";
/// The name of the length-fraction parameter of the bend command; dimensionless.
const T: &str = "t";
/// The name of the target point parameter of the bend command, in millimetres.
const TO: &str = "to";
/// The name of the curvature factor parameter of the scale command; dimensionless.
const FACTOR: &str = "factor";
/// The name of the corner point parameter.
const POINT: &str = "point";
/// The name of the rounding length parameter, in millimetres.
const LENGTH: &str = "length";
/// The name of the handle length factor parameter of the rounding command; dimensionless.
pub(super) const CURVATURE: &str = "curvature";
/// The name of the objects parameter of the reduction command.
const SEGMENTS: &str = "segments";
/// The name of the reduction mode parameter.
const MODE: &str = "mode";
/// The name of the ratio parameter of the reduction command; dimensionless.
const RATIO: &str = "ratio";
/// The name of the tolerance parameter of the reduction command, in millimetres.
const TOLERANCE: &str = "tolerance";

/// The reduction mode that keeps a share of the removable points.
const MODE_RATIO: &str = "ratio";
/// The reduction mode that removes points while the curve stays within a tolerance.
const MODE_TOLERANCE: &str = "tolerance";

/// The smallest length fraction a bend grabs; dimensionless.
const BEND_MIN: f64 = 0.05;
/// The largest length fraction a bend grabs; dimensionless.
const BEND_MAX: f64 = 0.95;
/// The largest curvature factor; dimensionless.
const FACTOR_MAX: f64 = 10.0;
/// The default rounding length, in millimetres.
const DEFAULT_LENGTH_MM: f64 = 10.0;
/// The range of the rounding length, in millimetres.
const LENGTH_RANGE_MM: (f64, f64) = (0.01, 1e5);
/// The default handle length factor of a rounded corner, which approximates a circular arc
/// through a quarter turn (4/3 · (√2 − 1) ≈ 0.552); dimensionless.
const DEFAULT_CURVATURE: f64 = 0.55;
/// The largest handle length factor of a rounded corner; dimensionless.
const CURVATURE_MAX: f64 = 2.0;
/// The default reduction ratio; dimensionless.
const DEFAULT_RATIO: f64 = 0.5;
/// The range of the reduction tolerance, in millimetres.
const TOLERANCE_RANGE_MM: (f64, f64) = (0.001, 100.0);
/// The default reduction tolerance, in millimetres.
const DEFAULT_TOLERANCE_MM: f64 = 0.2;
/// The tolerance, in millimetres, whose point count the suggested ratio reproduces.
const SUGGEST_TOLERANCE_MM: f64 = 0.2;

/// A geometry refusal on `segment` as a command error.
fn refused(segment: ObjectId) -> impl Fn(seamwright_geom::GeomError) -> PatternError {
    move |error| PatternError::Geometry {
        object: segment,
        error,
    }
}

/// The bend command: the curve of the segment passes through `to` at the fraction `t` of its length
/// (clamped to 0.05 to 0.95).
///
/// Let Δ be `to` minus the curve point at that length, and u the curve parameter there. A line
/// first becomes a Bezier with handles at a third and two thirds of its chord. A Bezier moves its
/// control points P1 by k(1 − u)Δ and P2 by k u Δ with k = 1 / (3u(1 − u)((1 − u)² + u²)), which
/// moves the curve point at u by exactly Δ (Bernstein weights of a cubic). A conic moves its
/// control point by Δ · D(u) / (2 w u (1 − u)) with D(u) = (1 − u)² + 2 w u (1 − u) + u² (the
/// rational weights of a conic of weight w). A spline moves the curve point nearest to the grab
/// by Δ, or gains a curve point at `to` when it has none.
fn bend_segment(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let t = number(params, T)?.clamp(BEND_MIN, BEND_MAX);
    let to = point(params, TO)?;
    unlocked(context, &geometry, &[segment])?;
    let owner = owner_of(&geometry, segment)?;
    context.edit_active(|tx| {
        let data = SegmentData::read(tx.document(), segment)?;
        let path = data.path()?;
        let length = t * path.length();
        let grab = path.point_at_length(length).map_err(refused(segment))?;
        let delta = to - grab.point;
        let u = grab.t;
        match data.view.shape {
            SegmentShape::Line => {
                let third = (data.end - data.start) / 3.0;
                bend_cubic(tx, &data, (third, -third), u, delta)?;
            }
            SegmentShape::Bezier => {
                let handles = (data.view.handle_start, data.view.handle_end);
                bend_cubic(tx, &data, handles, u, delta)?;
            }
            SegmentShape::Conic => {
                let w = data.view.weight;
                let rational = (1.0 - u).powi(2) + 2.0 * w * u * (1.0 - u) + u * u;
                let moved = delta * rational / (2.0 * w * u * (1.0 - u));
                let handle = data.view.handle_start + moved;
                tx.set(segment, &pn("handle_start"), Value::Point(handle))?;
            }
            SegmentShape::Spline => bend_spline(tx, &geometry, &data, (&path, length), delta, to)?,
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// Writes the Bezier that is `data`'s segment with its handles `handles` (millimetres) moved so
/// the curve point at parameter `u` moves by `delta` (millimetres).
fn bend_cubic(
    tx: &mut Transaction<'_>,
    data: &SegmentData,
    handles: (DVec2, DVec2),
    u: f64,
    delta: DVec2,
) -> Result<(), CommandError> {
    let k = 1.0 / (3.0 * u * (1.0 - u) * ((1.0 - u).powi(2) + u * u));
    let moved = (
        handles.0 + delta * (k * (1.0 - u)),
        handles.1 + delta * (k * u),
    );
    write_shape(tx, data.view.id, SegmentShape::Bezier, moved, Vec::new())
}

/// Moves the curve point of the spline `data` that lies nearest, along the length, to the grab at
/// `grab.1` millimetres on `grab.0` by `delta`; a spline with no curve point gains one at `to`.
fn bend_spline(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    data: &SegmentData,
    grab: (&seamwright_geom::Path, f64),
    delta: DVec2,
    to: DVec2,
) -> Result<(), CommandError> {
    let (path, length) = grab;
    let nearest = (0..data.view.via.len())
        .map(|index| (index, (path.length_at(index, 1.0) - length).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((index, _)) = nearest else {
        let via = insert_point(tx, &PatternKinds::new(), to, false)?;
        let handles = (data.view.handle_start, data.view.handle_end);
        return write_shape(tx, data.view.id, SegmentShape::Spline, handles, vec![via]);
    };
    let via = data.view.via[index];
    ensure_unlocked(geometry, tx.document(), &[via])?;
    let at = read_point(tx.document(), via)?.at;
    tx.set(via, &pn("at"), Value::Point(at + delta))?;
    Ok(())
}

/// The scale command: the handles of a Bezier scale by `factor`, the control point of a conic moves
/// to M + factor · (P1 − M) with M the chord midpoint, and each curve point of a spline moves so its
/// distance from the chord line scales by `factor`. A line gives `NotCurved`.
fn scale_curvature(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let factor = number(params, FACTOR)?;
    let owner = owner_of(&geometry, segment)?;
    let mut targets = vec![segment];
    targets.extend(
        geometry
            .edge(segment)
            .map(|edge| edge.via.clone())
            .unwrap_or_default(),
    );
    unlocked(context, &geometry, &targets)?;
    context.edit_active(|tx| {
        let data = SegmentData::read(tx.document(), segment)?;
        let view = &data.view;
        match view.shape {
            SegmentShape::Line => return Err(PatternError::NotCurved(segment).into()),
            SegmentShape::Bezier => {
                let handles = (view.handle_start * factor, view.handle_end * factor);
                write_shape(tx, segment, SegmentShape::Bezier, handles, Vec::new())?;
            }
            SegmentShape::Conic => {
                let middle = (data.start + data.end) / 2.0;
                let control = data.start + view.handle_start;
                let scaled = middle + (control - middle) * factor;
                tx.set(
                    segment,
                    &pn("handle_start"),
                    Value::Point(scaled - data.start),
                )?;
            }
            SegmentShape::Spline => {
                let along = (data.end - data.start).normalize_or_zero();
                for via in &view.via {
                    let at = read_point(tx.document(), *via)?.at;
                    let offset = at - data.start;
                    let across = offset - along * offset.dot(along);
                    let moved = at + across * (factor - 1.0);
                    tx.set(*via, &pn("at"), Value::Point(moved))?;
                }
            }
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The handle offsets, in millimetres, of the Bezier that rounds a corner: `reach` millimetres
/// along `toward_start` (the unit tangent at the start cut, pointing toward the corner) from the
/// start cut, and `reach` millimetres back along `toward_end` (the unit tangent at the end cut,
/// pointing away from the corner) from the end cut.
fn corner_handles(toward_start: DVec2, toward_end: DVec2, reach: f64) -> (DVec2, DVec2) {
    (toward_start * reach, -toward_end * reach)
}

/// The Bezier that the round corner command would join the two segments at the vertex `vertex`
/// with when run with `length` and `curvature` (millimetres and a dimensionless factor), read from
/// `doc` without changing it. `None` when the command would refuse: the vertex is not between two
/// segments of one contour, the length reaches either segment's end, or the vertex, a joining
/// segment or an owner is locked. The cuts lie on the original segments at `length` from the
/// vertex, and a split keeps the tangent at its cut, so the tangents read here are the ones the
/// command reads after splitting.
pub(super) fn rounded_corner(
    doc: &Document,
    vertex: ObjectId,
    length: f64,
    curvature: f64,
) -> Option<Curve> {
    let geometry = PatternGeometry::build(doc);
    let owner = geometry.owner(vertex)?;
    if owner.segment.is_some() || geometry.is_locked(vertex) {
        return None;
    }
    let (before, after) = joining(doc, owner.contour?, vertex).ok()??;
    if geometry.is_locked(before.view.id) || geometry.is_locked(after.view.id) {
        return None;
    }
    let (before_path, after_path) = (before.path().ok()?, after.path().ok()?);
    if !(length > 0.0 && length < before_path.length() && length < after_path.length()) {
        return None;
    }
    let cut_start = before_path
        .point_at_length(before_path.length() - length)
        .ok()?;
    let cut_end = after_path.point_at_length(length).ok()?;
    let (handle_start, handle_end) =
        corner_handles(cut_start.tangent, cut_end.tangent, curvature * length);
    CubicBez::new(
        cut_start.point,
        cut_start.point + handle_start,
        cut_end.point + handle_end,
        cut_end.point,
    )
    .ok()
    .map(Curve::Cubic)
}

/// The round corner command: both segments at the vertex are cut `length` mm from it, the vertex and
/// the two short parts are removed, and a Bezier joins the cuts with handles of
/// `curvature · length` mm along the cut tangents toward the old vertex. A vertex that is not
/// between two segments, or a length at or past either segment, gives `OutOfRange`.
fn smooth_corner(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let vertex = point_arg(context, &geometry, params)?;
    let length = number(params, LENGTH)?;
    let curvature = number(params, CURVATURE)?;
    let owner = owner_of(&geometry, vertex)?;
    let out_of_range = |what| CommandError::from(PatternError::OutOfRange { what });
    if owner.segment.is_some() {
        return Err(out_of_range(POINT));
    }
    let contour = contour_of(&owner)?;
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let (before, after) =
        joining(open.editor().document(), contour, vertex)?.ok_or_else(|| out_of_range(POINT))?;
    let (before, after) = (before.view.id, after.view.id);
    unlocked(context, &geometry, &[vertex, before, after])?;
    context.edit_active(|tx| {
        let before_length = SegmentData::read(tx.document(), before)?.length();
        split_segment(tx, contour, before, before_length - length)?;
        split_segment(tx, contour, after, length)?;
        let listed = ContourView::read(object(tx.document(), contour)?)?.segments;
        let at = |segment: ObjectId| listed.iter().position(|listed| *listed == segment);
        let before_at = at(before).ok_or(PatternError::MissingObject(before))?;
        let short_before = listed[(before_at + 1) % listed.len()];
        let short_before_data = SegmentData::read(tx.document(), short_before)?;
        let short_after_data = SegmentData::read(tx.document(), after)?;
        let (cut_start, cut_end) = (short_before_data.view.start, short_after_data.view.end);
        let toward_start = short_before_data
            .path()?
            .point_at_length(0.0)
            .map_err(refused(short_before))?
            .tangent;
        let after_path = short_after_data.path()?;
        let toward_end = after_path
            .point_at_length(after_path.length())
            .map_err(refused(after))?
            .tangent;
        let (handle_start, handle_end) =
            corner_handles(toward_start, toward_end, curvature * length);
        let values = ParamValues::from([
            (pn("start"), Value::Ref(Some(cut_start))),
            (pn("end"), Value::Ref(Some(cut_end))),
            (
                pn("shape"),
                Value::Choice(SegmentShape::Bezier.as_str().to_owned()),
            ),
            (pn("handle_start"), Value::Point(handle_start)),
            (pn("handle_end"), Value::Point(handle_end)),
        ]);
        let rounded = tx.insert(&PatternKinds::new().segment, values)?;
        let mut segments = listed.clone();
        let (i, j) = (
            at(short_before).ok_or(PatternError::MissingObject(short_before))?,
            at(after).ok_or(PatternError::MissingObject(after))?,
        );
        segments.retain(|listed| *listed != short_before && *listed != after);
        let place = if j == i + 1 { i } else { segments.len() };
        segments.insert(place, rounded);
        tx.set(contour, &pn("segments"), Value::RefList(segments))?;
        let removed_vias: Vec<ObjectId> = short_before_data
            .view
            .via
            .iter()
            .chain(&short_after_data.view.via)
            .copied()
            .collect();
        tx.remove(short_before)?;
        tx.remove(after)?;
        for via in removed_vias {
            tx.remove(via)?;
        }
        tx.remove(vertex)?;
        for end in [cut_start, cut_end] {
            tx.set(end, &pn("smooth"), Value::Bool(true))?;
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The reduction target the parameters ask for.
fn reduction_target(params: &ParamValues) -> Result<ReduceTarget, CommandError> {
    match choice(params, MODE)? {
        MODE_TOLERANCE => Ok(ReduceTarget::Tolerance(number(params, TOLERANCE)?)),
        _ => Ok(ReduceTarget::Ratio(number(params, RATIO)?)),
    }
}

/// The objects the `segments` parameter lists; empty when it lists none.
fn listed(params: &ParamValues) -> Vec<ObjectId> {
    match params.get(&pn(SEGMENTS)) {
        Some(Value::RefList(ids)) => ids.clone(),
        _ => Vec::new(),
    }
}

/// The unlocked segments that `requested` names, directly or through their contour or piece, in
/// ascending id order. An empty `requested` names every unlocked piece.
fn scope_segments(geometry: &PatternGeometry, requested: &[ObjectId]) -> BTreeSet<ObjectId> {
    let whole: Vec<ObjectId>;
    let requested = if requested.is_empty() {
        whole = geometry
            .pieces()
            .iter()
            .filter(|piece| !geometry.is_locked(piece.id))
            .map(|piece| piece.id)
            .collect();
        &whole[..]
    } else {
        requested
    };
    let mut found = BTreeSet::new();
    for id in requested {
        let contours: Vec<&ContourGeom> = if let Some(piece) = geometry.piece(*id) {
            std::iter::once(&piece.outline)
                .chain(&piece.internals)
                .collect()
        } else {
            geometry.contour(*id).into_iter().collect()
        };
        for contour in contours {
            found.extend(contour.edges.iter().map(|edge| edge.segment));
        }
        if geometry.edge(*id).is_some() {
            found.insert(*id);
        }
    }
    found.retain(|segment| !geometry.is_locked(*segment));
    found
}

/// What a reduction does to one segment or one run of segments.
enum Edit {
    /// A spline keeps only the listed curve points; the rest leave the document.
    Spline {
        /// The spline segment.
        segment: ObjectId,
        /// Its curve points before the reduction.
        vias: Vec<ObjectId>,
        /// The curve points that stay, in travel order.
        kept: Vec<ObjectId>,
    },
    /// A run of Beziers joined at smooth vertices becomes fewer Beziers.
    Chain {
        /// The contour that lists the segments.
        contour: ObjectId,
        /// The segments of the run, in travel order.
        segments: Vec<ObjectId>,
        /// The end vertex of each segment of the run.
        ends: Vec<ObjectId>,
        /// The chain after the reduction.
        reduced: ReducedChain,
    },
}

/// One reduction edit with the counts the suggestion compares.
struct Job {
    /// The piece the edit changes.
    piece: ObjectId,
    /// How many curve points or joints could be removed.
    removable: usize,
    /// How many of those stay.
    kept: usize,
    /// The edit.
    edit: Edit,
}

/// Plans the reduction of the segments `scope` to `target`: every spline in it, and every run of
/// at least two consecutive Beziers in it that meet at smooth, in-scope vertices. Locked curve
/// points and vertices stay.
fn plan_reduction(
    doc: &Document,
    geometry: &PatternGeometry,
    scope: &BTreeSet<ObjectId>,
    target: ReduceTarget,
) -> Result<Vec<Job>, CommandError> {
    let mut jobs = Vec::new();
    let contours = geometry.pieces().iter().flat_map(|piece| {
        std::iter::once(&piece.outline)
            .chain(&piece.internals)
            .map(|contour| (piece.id, contour))
    });
    for (piece, contour) in contours {
        let mut run: Vec<usize> = Vec::new();
        for (index, edge) in contour.edges.iter().enumerate() {
            if !scope.contains(&edge.segment) {
                flush_run(&mut run, (piece, contour), geometry, target, &mut jobs)?;
                continue;
            }
            match edge.shape {
                SegmentShape::Spline => {
                    flush_run(&mut run, (piece, contour), geometry, target, &mut jobs)?;
                    jobs.push(plan_spline(doc, geometry, piece, edge.segment, target)?);
                }
                SegmentShape::Bezier => {
                    let joined = match run.last() {
                        Some(last) => read_point(doc, contour.edges[*last].end)?.smooth,
                        None => true,
                    };
                    if !joined {
                        flush_run(&mut run, (piece, contour), geometry, target, &mut jobs)?;
                    }
                    run.push(index);
                }
                _ => flush_run(&mut run, (piece, contour), geometry, target, &mut jobs)?,
            }
        }
        flush_run(&mut run, (piece, contour), geometry, target, &mut jobs)?;
    }
    Ok(jobs)
}

/// Plans the reduction of the spline `segment` of `piece`.
fn plan_spline(
    doc: &Document,
    geometry: &PatternGeometry,
    piece: ObjectId,
    segment: ObjectId,
    target: ReduceTarget,
) -> Result<Job, CommandError> {
    let data = SegmentData::read(doc, segment)?;
    let mut points = vec![data.start];
    for via in &data.view.via {
        points.push(read_point(doc, *via)?.at);
    }
    points.push(data.end);
    let explicit = |handle: DVec2| (handle != DVec2::ZERO).then_some(handle);
    let handles = (
        explicit(data.view.handle_start),
        explicit(data.view.handle_end),
    );
    let indices =
        reduce_spline_vias(&points, handles.0, handles.1, target).map_err(refused(segment))?;
    let mut kept = Vec::new();
    for (position, via) in data.view.via.iter().enumerate() {
        if indices.contains(&(position + 1)) || geometry.is_locked(*via) {
            kept.push(*via);
        }
    }
    Ok(Job {
        piece,
        removable: data.view.via.len(),
        kept: kept.len(),
        edit: Edit::Spline {
            segment,
            vias: data.view.via,
            kept,
        },
    })
}

/// Plans the reduction of the run of edge indices `run` of `contour` when it holds at least two
/// Beziers, pushes the job, and empties the run.
fn flush_run(
    run: &mut Vec<usize>,
    (piece, contour): (ObjectId, &ContourGeom),
    geometry: &PatternGeometry,
    target: ReduceTarget,
    jobs: &mut Vec<Job>,
) -> Result<(), CommandError> {
    let indices = std::mem::take(run);
    if indices.len() < 2 {
        return Ok(());
    }
    let edges: Vec<&seamwright_doc::pattern::EdgeGeom> =
        indices.iter().map(|index| &contour.edges[*index]).collect();
    let mut cubics: Vec<CubicBez> = Vec::new();
    for edge in &edges {
        match contour.path.curves().get(edge.curves.start) {
            Some(Curve::Cubic(cubic)) => cubics.push(*cubic),
            _ => return Ok(()),
        }
    }
    let joints: Vec<ObjectId> = edges[..edges.len() - 1]
        .iter()
        .map(|edge| edge.end)
        .collect();
    let pinned: Vec<bool> = joints
        .iter()
        .map(|joint| geometry.is_locked(*joint))
        .collect();
    let reduced =
        reduce_cubic_chain(&cubics, &pinned, target).map_err(refused(edges[0].segment))?;
    let removable = pinned.iter().filter(|pin| !**pin).count();
    let kept = reduced
        .kept_joints
        .iter()
        .filter(|joint| !pinned[**joint])
        .count();
    jobs.push(Job {
        piece,
        removable,
        kept,
        edit: Edit::Chain {
            contour: contour.id,
            segments: edges.iter().map(|edge| edge.segment).collect(),
            ends: edges.iter().map(|edge| edge.end).collect(),
            reduced,
        },
    });
    Ok(())
}

/// Applies the reduction edit `edit` inside `tx`.
fn apply_reduction(tx: &mut Transaction<'_>, edit: &Edit) -> Result<(), CommandError> {
    match edit {
        Edit::Spline {
            segment,
            vias,
            kept,
        } => {
            tx.set(*segment, &pn("via"), Value::RefList(kept.clone()))?;
            for via in vias.iter().filter(|via| !kept.contains(via)) {
                tx.remove(*via)?;
            }
        }
        Edit::Chain {
            contour,
            segments,
            ends,
            reduced,
        } => {
            let count = segments.len();
            let mut bounds = vec![0];
            bounds.extend(reduced.kept_joints.iter().map(|joint| joint + 1));
            bounds.push(count);
            let mut gone_segments = Vec::new();
            for (merged, cubic) in reduced.cubics.iter().enumerate() {
                let (first, last) = (bounds[merged], bounds[merged + 1] - 1);
                let segment = segments[first];
                tx.set(segment, &pn("end"), Value::Ref(Some(ends[last])))?;
                let handles = (cubic.p1 - cubic.p0, cubic.p2 - cubic.p3);
                write_shape(tx, segment, SegmentShape::Bezier, handles, Vec::new())?;
                gone_segments.extend(&segments[first + 1..=last]);
            }
            let mut listed = ContourView::read(object(tx.document(), *contour)?)?.segments;
            listed.retain(|segment| !gone_segments.contains(segment));
            tx.set(*contour, &pn("segments"), Value::RefList(listed))?;
            let gone_vertices: Vec<ObjectId> = (0..count - 1)
                .filter(|joint| !reduced.kept_joints.contains(joint))
                .map(|joint| ends[joint])
                .collect();
            for segment in gone_segments {
                tx.remove(segment)?;
            }
            for vertex in gone_vertices {
                tx.remove(vertex)?;
            }
        }
    }
    Ok(())
}

/// The reduce command: fewer curve points and vertices on the curves in scope, by a kept share
/// (`ratio`) or a distance bound (`tolerance`, millimetres).
fn reduce_points(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let explicit = listed(params);
    unlocked(context, &geometry, &explicit)?;
    let requested = if explicit.is_empty() {
        selected(context)
    } else {
        explicit
    };
    let target = reduction_target(params)?;
    let scope = scope_segments(&geometry, &requested);
    let jobs = {
        let open = context
            .session()
            .active_document()
            .ok_or(CommandError::NoActiveDocument)?;
        plan_reduction(open.editor().document(), &geometry, &scope, target)?
    };
    let jobs: Vec<Job> = jobs
        .into_iter()
        .filter(|job| job.kept < job.removable)
        .collect();
    if jobs.is_empty() {
        return Ok(());
    }
    let pieces: BTreeSet<ObjectId> = jobs.iter().map(|job| job.piece).collect();
    context.edit_active(|tx| {
        for job in &jobs {
            apply_reduction(tx, &job.edit)?;
        }
        check_pieces(tx.document(), &pieces)?;
        Ok(())
    })
}

/// Proposes the ratio that keeps as many points as the tolerance mode keeps at
/// `SUGGEST_TOLERANCE_MM` on the same curves, or nothing when that removes nothing.
///
/// Each curve keeps `ceil(ratio × removable)` points, so the ratio sits half a point below the
/// kept share: the same count comes back for one curve, and the total stays within one point per
/// curve for several.
fn suggest_reduction(
    doc: &Document,
    selection: &Selection,
    params: &ParamValues,
) -> Option<ParamValues> {
    let geometry = PatternGeometry::build(doc);
    let explicit = listed(params);
    let requested = if explicit.is_empty() {
        selection.ids().to_vec()
    } else {
        explicit
    };
    let scope = scope_segments(&geometry, &requested);
    let target = ReduceTarget::Tolerance(SUGGEST_TOLERANCE_MM);
    let jobs = plan_reduction(doc, &geometry, &scope, target).ok()?;
    let removable: usize = jobs.iter().map(|job| job.removable).sum();
    let kept: usize = jobs.iter().map(|job| job.kept).sum();
    if kept >= removable {
        return None;
    }
    let ratio = (kept as f64 - 0.5).max(0.0) / removable as f64;
    Some(ParamValues::from([
        (pn(MODE), Value::Choice(MODE_RATIO.to_owned())),
        (pn(RATIO), Value::number(ratio)),
    ]))
}

/// A required number parameter in `unit` from `range.0` to `range.1`.
fn required_number(name: &str, label: &str, unit: Unit, range: (f64, f64)) -> ParamDef {
    let ty = ParamType::Number {
        unit,
        min: range.0,
        max: range.1,
    };
    def(name, label, ty, None)
}

/// The rounding handle factor parameter, which the round corner tool offers as its option.
pub(super) fn curvature_def() -> ParamDef {
    number_def(
        CURVATURE,
        "Curvature",
        Unit::Dimensionless,
        (0.0, CURVATURE_MAX),
        DEFAULT_CURVATURE,
    )
}

/// Registers the four curve commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let kinds = PatternKinds::new();
    registrar.command(
        CommandDef::new(id(CMD_BEND_SEGMENT), "Bend Segment…", bend_segment).with_params(schema(
            vec![
                segment_def(SEGMENT, "Segment"),
                required_number(T, "Length fraction", Unit::Dimensionless, (0.0, 1.0)),
                def(TO, "To", ParamType::Point, None),
            ],
        )),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_SCALE_CURVATURE), "Scale Curvature…", scale_curvature).with_params(
            schema(vec![
                segment_def(SEGMENT, "Segment"),
                required_number(FACTOR, "Factor", Unit::Dimensionless, (0.0, FACTOR_MAX)),
            ]),
        ),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_SMOOTH_CORNER), "Round Corner…", smooth_corner).with_params(schema(
            vec![
                ref_def(POINT, "Point", kinds.point),
                number_def(
                    LENGTH,
                    "Length",
                    Unit::Millimetre,
                    LENGTH_RANGE_MM,
                    DEFAULT_LENGTH_MM,
                ),
                curvature_def(),
            ],
        )),
    )?;
    let scope_kinds = ParamType::RefList {
        kinds: vec![kinds.segment, kinds.contour, kinds.piece],
    };
    registrar.command(
        CommandDef::new(id(CMD_REDUCE_POINTS), "Reduce Curve Points…", reduce_points)
            .with_params(schema(vec![
                def(
                    SEGMENTS,
                    "Curves",
                    scope_kinds,
                    Some(Value::RefList(Vec::new())),
                ),
                choice_def(MODE, "Mode", &[MODE_RATIO, MODE_TOLERANCE], MODE_RATIO),
                number_def(
                    RATIO,
                    "Ratio",
                    Unit::Dimensionless,
                    (0.0, 1.0),
                    DEFAULT_RATIO,
                ),
                number_def(
                    TOLERANCE,
                    "Tolerance",
                    Unit::Millimetre,
                    TOLERANCE_RANGE_MM,
                    DEFAULT_TOLERANCE_MM,
                ),
            ]))
            .with_suggest(suggest_reduction),
    )
}
