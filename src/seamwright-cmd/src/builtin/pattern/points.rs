// SPDX-License-Identifier: GPL-3.0-only
//! The commands that add points to segments and change what kind of point a point is: adding and
//! splitting at lengths, adding points where two segments cross, adding curve points, straightening,
//! converting a vertex between corner, smooth and curve point, and turning a Bezier or conic into a
//! spline.
//!
//! Every command edits the objects in place: a split keeps the id of the first part and gives the
//! second part a new segment, a merge keeps the id of the first segment, so selections and
//! references to surviving objects stay valid. A selection-based command takes its target from the
//! parameter, else from the active selection. Every command refuses a locked target with
//! `PatternError::Locked`, and ends by calling [`check_pieces`] on the piece it touched inside
//! the edit, so a refusal rolls the run back.
//!
//! A cut of a Bezier or conic is exact (de Casteljau subdivision through `Curve::split`). A cut of a
//! spline cannot be exact, because a Catmull-Rom spline is a chain of cubics whose inner tangents
//! come from their neighbours: each half takes the control offsets of the cubic span that holds
//! the cut as its handle at the cut, then gains curve points on the original curve until the samples
//! `refine_part` checks and its length are within `SPLIT_MARGIN_MM` of that curve, or the command fails. Every cut of one command
//! is measured against the original curve, and a via point turned into a corner is cut the same way.

use std::collections::BTreeSet;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourRole, ContourView, Owner, PatternError, PatternGeometry, PatternKinds, SegmentShape,
    SegmentView, segment_curves,
};
use seamwright_doc::{
    Document, KindId, ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Transaction, Unit,
    Value,
};
use seamwright_geom::{Curve, LENGTH_TOLERANCE, ParamCurve, Path};

use crate::builtin::pattern::create::{
    COUNT, choice, choice_type, def, flag, id, missing, number, number_def, pn,
};
use crate::builtin::pattern::ops::{
    active_geometry, check_pieces, ensure_unlocked, insert_point, object, read_point,
};
#[cfg(test)]
pub(super) use crate::builtin::pattern::points::refine::SPLIT_MARGIN_MM;
use crate::builtin::pattern::points::refine::{Part, PartVia, refine_part};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError};

mod refine;
#[cfg(test)]
mod tests;

/// The id of the command that adds a point at a distance along a segment.
pub const CMD_ADD_POINT: &str = "pattern.add_point";
/// The id of the command that splits a segment at lengths.
pub const CMD_SPLIT_SEGMENT: &str = "pattern.split_segment";
/// The id of the command that adds points where two segments cross.
pub const CMD_ADD_POINT_AT_INTERSECTION: &str = "pattern.add_point_at_intersection";
/// The id of the command that adds a curve point to a line or spline.
pub const CMD_ADD_CURVE_POINT: &str = "pattern.add_curve_point";
/// The id of the command that turns a curved segment into a line.
pub const CMD_STRAIGHTEN_SEGMENT: &str = "pattern.straighten_segment";
/// The id of the command that converts a point to a corner, a smooth point or a curve point.
pub const CMD_CONVERT_POINT: &str = "pattern.convert_point";
/// The id of the command that turns a Bezier or conic into a spline through new curve points.
pub const CMD_CURVE_TO_CURVE_POINTS: &str = "pattern.curve_to_curve_points";
/// The id of the command that sets one handle of a segment.
pub const CMD_SET_HANDLE: &str = "pattern.set_handle";

/// The name of the segment parameter.
const SEGMENT: &str = "segment";
/// The name of the point parameter.
const POINT: &str = "point";
/// The name of the first segment parameter of the intersection command.
const FIRST: &str = "first";
/// The name of the second segment parameter of the intersection command.
const SECOND: &str = "second";
/// The name of the parameter that says whether both segments get a point.
const BOTH: &str = "both";
/// The name of the distance parameter, in millimetres.
const DISTANCE: &str = "distance";
/// The name of the parameter that says where lengths are measured from.
const FROM: &str = "from";
/// The name of the split mode parameter.
const MODE: &str = "mode";
/// The name of the split length parameter, in millimetres.
const LENGTH: &str = "length";
/// The name of the split ratio parameter, dimensionless.
const RATIO: &str = "ratio";
/// The name of the position parameter of the curve point command, in millimetres.
const AT: &str = "at";
/// The name of the parameter that says which handle of a segment is set.
const END: &str = "end";
/// The name of the handle offset parameter, in millimetres.
const OFFSET: &str = "offset";
/// The name of the target kind parameter of the convert command.
const TO: &str = "to";
/// The name of the parameter that keeps the shape when a vertex becomes a curve point.
const KEEP_SHAPE: &str = "keep_shape";

/// The choice that measures from the start of the segment.
const FROM_START: &str = "start";
/// The choice that measures from the end of the segment.
const FROM_END: &str = "end";
/// The choice that measures from the middle of the segment.
const FROM_CENTRE: &str = "centre";
/// The split mode that cuts once at a length.
const MODE_AT_LENGTH: &str = "at_length";
/// The split mode that cuts once at a fraction of the length.
const MODE_AT_RATIO: &str = "at_ratio";
/// The split mode that cuts into parts of a given length.
const MODE_EVERY_LENGTH: &str = "every_length";
/// The split mode that cuts into equal parts.
const MODE_EQUAL_PARTS: &str = "equal_parts";
/// The convert target that makes a sharp corner.
const TO_CORNER: &str = "corner";
/// The convert target that makes a smooth vertex.
const TO_SMOOTH: &str = "smooth";
/// The convert target that makes a point the spline of its segment passes through.
const TO_CURVE: &str = "curve";

/// The largest distance or length a parameter may hold, in millimetres.
const LENGTH_LIMIT_MM: f64 = 1e6;
/// The default split length, in millimetres.
const DEFAULT_LENGTH_MM: f64 = 10.0;
/// The curve parameter distance from 0 or 1 within which a cut counts as on a spline's via point.
const BOUNDARY: f64 = 1e-9;
/// The most parts a split may make.
const MAX_PARTS: i64 = 1000;
/// The most curve points the Bezier conversion may add.
const MAX_CURVE_POINTS: i64 = 100;

/// A segment read from a document: its view, its end points and its curves.
pub(super) struct SegmentData {
    /// The typed values of the segment.
    pub(super) view: SegmentView,
    /// The position of the start point, in millimetres.
    pub(super) start: DVec2,
    /// The position of the end point, in millimetres.
    pub(super) end: DVec2,
    /// The curves the segment draws: one except for a spline, which has one per via point plus one.
    pub(super) curves: Vec<Curve>,
}

impl SegmentData {
    /// Reads the segment `id` from `doc`.
    pub(super) fn read(doc: &Document, id: ObjectId) -> Result<SegmentData, CommandError> {
        let view = SegmentView::read(object(doc, id)?)?;
        let start = read_point(doc, view.start)?.at;
        let end = read_point(doc, view.end)?.at;
        let mut vias = Vec::with_capacity(view.via.len());
        for via in &view.via {
            vias.push(read_point(doc, *via)?.at);
        }
        let curves = segment_curves(&view, start, end, &vias)
            .map_err(|error| PatternError::Geometry { object: id, error })?;
        Ok(SegmentData {
            view,
            start,
            end,
            curves,
        })
    }

    /// The length of the segment in millimetres.
    pub(super) fn length(&self) -> f64 {
        self.curves.iter().map(Curve::length).sum()
    }

    /// The segment as an open path.
    pub(super) fn path(&self) -> Result<Path, PatternError> {
        Path::new(self.curves.clone(), false).map_err(|error| PatternError::Geometry {
            object: self.view.id,
            error,
        })
    }
}

/// One part of a cut segment: the values that differ from the original.
#[derive(Clone, Default)]
struct Half {
    /// The start handle offset in millimetres.
    handle_start: DVec2,
    /// The end handle offset in millimetres.
    handle_end: DVec2,
    /// The weight of a conic control point; dimensionless.
    weight: f64,
    /// The via points of a spline part.
    via: Vec<ObjectId>,
}

/// A segment cut in two: the cut position, both parts, and the via point that becomes the new
/// vertex when the cut lies on one.
struct Cut {
    /// The cut position in millimetres.
    at: DVec2,
    /// The length along the original segment at the cut, in millimetres.
    arc: f64,
    /// The part from the original start to the cut.
    first: Half,
    /// The part from the cut to the original end.
    second: Half,
    /// The via point that the cut lands on, which becomes the vertex.
    reused: Option<ObjectId>,
}

/// The start and end handle offsets of `curve` in millimetres: the offset of the first control
/// point from the start and of the last control point from the end. A line has none.
pub(super) fn offsets(curve: &Curve) -> (DVec2, DVec2) {
    match curve {
        Curve::Line(_) => (DVec2::ZERO, DVec2::ZERO),
        Curve::Conic(c) => (c.p1 - c.p0, c.p1 - c.p2),
        Curve::Cubic(c) => (c.p1 - c.p0, c.p2 - c.p3),
    }
}

/// The control point weight of `curve` when it is a conic, else `fallback`.
fn weight_of(curve: &Curve, fallback: f64) -> f64 {
    match curve {
        Curve::Conic(c) => c.w,
        _ => fallback,
    }
}

/// The curve index and parameter at arc length `length` mm along the curves of `data`.
fn locate(data: &SegmentData, length: f64) -> Result<(usize, f64), PatternError> {
    let last = data.curves.len() - 1;
    let mut start = 0.0;
    for (index, curve) in data.curves.iter().enumerate() {
        let span = curve.length();
        if length < start + span || index == last {
            let t = curve
                .t_at_length((length - start).clamp(0.0, span))
                .map_err(|error| PatternError::Geometry {
                    object: data.view.id,
                    error,
                })?;
            return Ok((index, t));
        }
        start += span;
    }
    Err(PatternError::OutOfRange { what: LENGTH })
}

/// The cut of a spline at its via point number `index`. The parts are left empty for
/// `refine_cuts` to build.
fn cut_at_via(data: &SegmentData, index: usize) -> Cut {
    Cut {
        at: data.curves[index].end(),
        arc: data.curves[..=index].iter().map(Curve::length).sum(),
        first: Half::default(),
        second: Half::default(),
        reused: Some(data.view.via[index]),
    }
}

/// The cut of curve `index` of `data` at parameter `t`. A spline cut that lands on a via point
/// cuts at the via point instead.
fn cut_curve(data: &SegmentData, index: usize, t: f64) -> Cut {
    let view = &data.view;
    if view.shape == SegmentShape::Spline {
        if t <= BOUNDARY && index > 0 {
            return cut_at_via(data, index - 1);
        }
        if t >= 1.0 - BOUNDARY && index + 1 < data.curves.len() {
            return cut_at_via(data, index);
        }
    }
    let (left, right) = data.curves[index].split(t);
    let at = left.end();
    let (first, second) = match view.shape {
        SegmentShape::Spline => (Half::default(), Half::default()),
        SegmentShape::Line => {
            let part = || Half {
                handle_start: view.handle_start,
                handle_end: view.handle_end,
                weight: view.weight,
                via: Vec::new(),
            };
            (part(), part())
        }
        SegmentShape::Bezier | SegmentShape::Conic => {
            let part = |curve: &Curve| Half {
                handle_start: offsets(curve).0,
                handle_end: offsets(curve).1,
                weight: weight_of(curve, view.weight),
                via: Vec::new(),
            };
            (part(&left), part(&right))
        }
    };
    Cut {
        at,
        arc: data.curves[..index].iter().map(Curve::length).sum::<f64>() + left.length(),
        first,
        second,
        reused: None,
    }
}

/// Adds curve points to every part of the spline `data`, cut at `cuts` (in order along it), by
/// `refine_part` against the original curve, and gives each cut the refined parts on its
/// two sides. Every part is refined against the original curve of `data`. The new points are
/// inserted into the document.
fn refine_cuts(
    tx: &mut Transaction<'_>,
    data: &SegmentData,
    cuts: &mut [Cut],
) -> Result<(), CommandError> {
    let original = data.path()?;
    let mut arcs = Vec::with_capacity(data.view.via.len());
    let mut run = 0.0;
    for curve in &data.curves[..data.view.via.len()] {
        run += curve.length();
        arcs.push(run);
    }
    let mut bounds = vec![0.0];
    bounds.extend(cuts.iter().map(|cut| cut.arc));
    bounds.push(data.length());
    let reused: Vec<ObjectId> = cuts.iter().filter_map(|cut| cut.reused).collect();
    let last = cuts.len();
    let mut parts = Vec::with_capacity(last + 1);
    for index in 0..=last {
        let (lo, hi) = (bounds[index], bounds[index + 1]);
        let vias: Vec<PartVia> = data
            .view
            .via
            .iter()
            .enumerate()
            .filter(|(at, id)| arcs[*at] > lo && arcs[*at] < hi && !reused.contains(id))
            .map(|(at, id)| PartVia {
                id: Some(*id),
                at: data.curves[at].end(),
                arc: arcs[at],
            })
            .collect();
        let part = Part {
            segment: &data.view,
            start: index.checked_sub(1).map_or(data.start, |i| cuts[i].at),
            end: cuts.get(index).map_or(data.end, |cut| cut.at),
            vias,
            range: (lo, hi),
        };
        parts.push(refine_part(&original, &part)?);
    }
    let weight = data.view.weight;
    let mut halves = Vec::with_capacity(parts.len());
    for refined in parts {
        halves.push(Half {
            handle_start: refined.handle_start,
            handle_end: refined.handle_end,
            weight,
            via: insert_vias(tx, refined.vias)?,
        });
    }
    for (index, cut) in cuts.iter_mut().enumerate() {
        cut.first = halves[index].clone();
        cut.second = halves[index + 1].clone();
    }
    Ok(())
}

/// The ids of `vias` in order, inserting a point object for each one that has none yet.
fn insert_vias(
    tx: &mut Transaction<'_>,
    vias: Vec<PartVia>,
) -> Result<Vec<ObjectId>, CommandError> {
    let mut ids = Vec::with_capacity(vias.len());
    for via in vias {
        ids.push(match via.id {
            Some(id) => id,
            None => insert_point(tx, &PatternKinds::new(), via.at, false)?,
        });
    }
    Ok(ids)
}

/// The curve points and end handles, in millimetres, of a spline from `ends.0` to `ends.1` that
/// follows `original` within `SPLIT_MARGIN_MM` in shape and length. The spline starts from
/// `vias` (existing curve points with their positions in millimetres and their lengths along
/// `original` in millimetres) and gains the curve points the walk of `refine_part` needs, which are
/// inserted into the document. `segment` is the spline's view; its id names refusals.
pub(super) fn keep_curve(
    tx: &mut Transaction<'_>,
    original: &Path,
    segment: &SegmentView,
    ends: (DVec2, DVec2),
    vias: Vec<(ObjectId, DVec2, f64)>,
) -> Result<(Vec<ObjectId>, (DVec2, DVec2)), CommandError> {
    let part = Part {
        segment,
        start: ends.0,
        end: ends.1,
        vias: vias
            .into_iter()
            .map(|(id, at, arc)| PartVia {
                id: Some(id),
                at,
                arc,
            })
            .collect(),
        range: (0.0, original.length()),
    };
    let refined = refine_part(original, &part)?;
    let ids = insert_vias(tx, refined.vias)?;
    Ok((ids, (refined.handle_start, refined.handle_end)))
}

/// Writes the shape values of the segment `id`.
pub(super) fn write_shape(
    tx: &mut Transaction<'_>,
    id: ObjectId,
    shape: SegmentShape,
    handles: (DVec2, DVec2),
    via: Vec<ObjectId>,
) -> Result<(), CommandError> {
    tx.set(id, &pn("shape"), Value::Choice(shape.as_str().to_owned()))?;
    tx.set(id, &pn("handle_start"), Value::Point(handles.0))?;
    tx.set(id, &pn("handle_end"), Value::Point(handles.1))?;
    tx.set(id, &pn("via"), Value::RefList(via))?;
    Ok(())
}

/// Applies `cut` to the segment `data` of `contour`, whose end point is now `end`: the segment
/// becomes the first part and a new segment from `vertex` to `end` becomes the second part, listed
/// right after it.
fn apply_cut(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    data: &SegmentData,
    end: ObjectId,
    vertex: ObjectId,
    cut: Cut,
) -> Result<(), CommandError> {
    let segment = data.view.id;
    let shape = data.view.shape;
    let values = ParamValues::from([
        (pn("start"), Value::Ref(Some(vertex))),
        (pn("end"), Value::Ref(Some(end))),
        (pn("shape"), Value::Choice(shape.as_str().to_owned())),
        (pn("handle_start"), Value::Point(cut.second.handle_start)),
        (pn("handle_end"), Value::Point(cut.second.handle_end)),
        (pn("weight"), Value::number(cut.second.weight)),
        (pn("via"), Value::RefList(cut.second.via)),
    ]);
    let second = tx.insert(&PatternKinds::new().segment, values)?;
    tx.set(segment, &pn("end"), Value::Ref(Some(vertex)))?;
    tx.set(segment, &pn("weight"), Value::number(cut.first.weight))?;
    write_shape(
        tx,
        segment,
        shape,
        (cut.first.handle_start, cut.first.handle_end),
        cut.first.via,
    )?;
    let mut segments = ContourView::read(object(tx.document(), contour)?)?.segments;
    let at = segments
        .iter()
        .position(|listed| *listed == segment)
        .ok_or(PatternError::MissingObject(segment))?;
    segments.insert(at + 1, second);
    tx.set(contour, &pn("segments"), Value::RefList(segments))?;
    Ok(())
}

/// Applies `cuts` (in order along the segment) to the segment `data` of `contour`, last first, so
/// that each new segment ends where the one after it starts. Each cut gets a vertex, which is
/// smooth when `smooth` is set. The parts of a spline are refined against the original curve first.
fn cut_all(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    data: &SegmentData,
    mut cuts: Vec<Cut>,
    smooth: bool,
) -> Result<(), CommandError> {
    if data.view.shape == SegmentShape::Spline {
        refine_cuts(tx, data, &mut cuts)?;
    }
    let mut end = data.view.end;
    for cut in cuts.into_iter().rev() {
        let vertex = match cut.reused {
            Some(via) => {
                tx.set(via, &pn("smooth"), Value::Bool(smooth))?;
                via
            }
            None => insert_point(tx, &PatternKinds::new(), cut.at, smooth)?,
        };
        apply_cut(tx, contour, data, end, vertex, cut)?;
        end = vertex;
    }
    Ok(())
}

/// Splits the segment `segment` of `contour` at `length` mm from its start with a new vertex,
/// which is smooth unless the segment is a line. A length that is not inside the segment gives
/// `OutOfRange`.
pub(super) fn split_segment(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    segment: ObjectId,
    length: f64,
) -> Result<(), CommandError> {
    split_all(tx, contour, segment, vec![length])
}

/// Splits `segment` at each of `lengths` (millimetres from its start). A spline is cut at every
/// length of the original curve and each part is refined against that curve; any other shape is
/// cut last first, so that each length still measures from the start of the part that keeps the
/// segment's id.
fn split_all(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    segment: ObjectId,
    mut lengths: Vec<f64>,
) -> Result<(), CommandError> {
    let data = SegmentData::read(tx.document(), segment)?;
    let total = data.length();
    if lengths
        .iter()
        .any(|length| *length <= LENGTH_TOLERANCE || *length >= total - LENGTH_TOLERANCE)
    {
        return Err(PatternError::OutOfRange { what: LENGTH }.into());
    }
    let smooth = data.view.shape != SegmentShape::Line;
    if data.view.shape == SegmentShape::Spline {
        lengths.sort_by(f64::total_cmp);
        let mut cuts = Vec::with_capacity(lengths.len());
        for length in lengths {
            let (index, t) = locate(&data, length)?;
            cuts.push(cut_curve(&data, index, t));
        }
        return cut_all(tx, contour, &data, cuts, smooth);
    }
    lengths.sort_by(|a, b| b.total_cmp(a));
    for length in lengths {
        let data = SegmentData::read(tx.document(), segment)?;
        let (index, t) = locate(&data, length)?;
        cut_all(tx, contour, &data, vec![cut_curve(&data, index, t)], smooth)?;
    }
    Ok(())
}

/// The ids of the active selection, in order.
pub(super) fn selected(context: &CommandContext<'_>) -> Vec<ObjectId> {
    context
        .session()
        .active_document()
        .map(|open| open.selection().ids().to_vec())
        .unwrap_or_default()
}

/// The segment a command works on: the parameter `name` when it names one, else the selection's
/// primary segment (the last selected segment), else `NothingSelected`.
pub(super) fn segment_arg(
    context: &CommandContext<'_>,
    geometry: &PatternGeometry,
    params: &ParamValues,
    name: &str,
) -> Result<ObjectId, CommandError> {
    if let Some(Value::Ref(Some(segment))) = params.get(&pn(name)) {
        if geometry.edge(*segment).is_none() {
            return Err(PatternError::WrongKind {
                object: *segment,
                expected: "segment",
            }
            .into());
        }
        return Ok(*segment);
    }
    selected(context)
        .into_iter()
        .rev()
        .find(|candidate| geometry.edge(*candidate).is_some())
        .ok_or_else(|| PatternError::NothingSelected.into())
}

/// The point a command works on: the parameter, else the selection's primary point (the last
/// selected point).
pub(super) fn point_arg(
    context: &CommandContext<'_>,
    geometry: &PatternGeometry,
    params: &ParamValues,
) -> Result<ObjectId, CommandError> {
    if let Some(Value::Ref(Some(point))) = params.get(&pn(POINT)) {
        if geometry.point(*point).is_none() {
            return Err(PatternError::WrongKind {
                object: *point,
                expected: "point",
            }
            .into());
        }
        return Ok(*point);
    }
    selected(context)
        .into_iter()
        .rev()
        .find(|candidate| geometry.point(*candidate).is_some())
        .ok_or_else(|| PatternError::NothingSelected.into())
}

/// The two segments of the intersection command: the second is its parameter or the selection's
/// last segment, and the first is its parameter or the last other selected segment.
fn segment_pair(
    context: &CommandContext<'_>,
    geometry: &PatternGeometry,
    params: &ParamValues,
) -> Result<(ObjectId, ObjectId), CommandError> {
    let second = segment_arg(context, geometry, params, SECOND)?;
    if let Some(Value::Ref(Some(_))) = params.get(&pn(FIRST)) {
        return Ok((segment_arg(context, geometry, params, FIRST)?, second));
    }
    let first = selected(context)
        .into_iter()
        .rev()
        .find(|candidate| *candidate != second && geometry.edge(*candidate).is_some())
        .ok_or(PatternError::NothingSelected)?;
    Ok((first, second))
}

/// The owner record of `id` in `geometry`.
pub(super) fn owner_of(geometry: &PatternGeometry, id: ObjectId) -> Result<Owner, CommandError> {
    geometry
        .owner(id)
        .ok_or_else(|| PatternError::MissingObject(id).into())
}

/// The contour that `owner` names.
pub(super) fn contour_of(owner: &Owner) -> Result<ObjectId, CommandError> {
    owner
        .contour
        .ok_or_else(|| PatternError::MissingObject(owner.piece).into())
}

/// Refuses with `Locked` when one of `ids` is locked or owned by a locked object.
pub(super) fn unlocked(
    context: &CommandContext<'_>,
    geometry: &PatternGeometry,
    ids: &[ObjectId],
) -> Result<(), CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    Ok(ensure_unlocked(geometry, open.editor().document(), ids)?)
}

/// Splits one segment at the lengths `plan` gives for its total length in millimetres.
fn split_by(
    context: &mut CommandContext<'_>,
    geometry: &PatternGeometry,
    segment: ObjectId,
    plan: impl Fn(f64) -> Result<Vec<f64>, PatternError>,
) -> Result<(), CommandError> {
    unlocked(context, geometry, &[segment])?;
    let owner = owner_of(geometry, segment)?;
    let contour = contour_of(&owner)?;
    context.edit_active(|tx| {
        let total = SegmentData::read(tx.document(), segment)?.length();
        split_all(tx, contour, segment, plan(total)?)?;
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The add point command: one split at `distance` mm from the chosen end.
fn add_point(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let distance = number(params, DISTANCE)?;
    let from_end = choice(params, FROM)? == FROM_END;
    split_by(context, &geometry, segment, |total| {
        let at = if from_end { total - distance } else { distance };
        Ok(vec![at])
    })
}

/// How a split command places its cuts.
struct SplitSpec<'a> {
    /// The mode id.
    mode: &'a str,
    /// The end the lengths are measured from.
    from: &'a str,
    /// The length of the cut or of each part, in millimetres.
    length: f64,
    /// The fraction of the segment length for `at_ratio`; dimensionless.
    ratio: f64,
    /// The number of parts.
    count: usize,
}

/// The cut lengths in millimetres from the start for a segment of `total` mm. Every cut must lie
/// strictly inside the segment, except that a centred `every_length` keeps only the cuts that do.
fn split_positions(total: f64, spec: &SplitSpec<'_>) -> Result<Vec<f64>, PatternError> {
    let count = spec.count as f64;
    let steps = |first: usize, last: usize, at: &dyn Fn(f64) -> f64| -> Vec<f64> {
        (first..=last).map(|k| at(k as f64)).collect()
    };
    let (cuts, lenient) = match (spec.mode, spec.from) {
        (MODE_AT_LENGTH, FROM_END) => (vec![total - spec.length], false),
        (MODE_AT_LENGTH, FROM_CENTRE) => (
            vec![
                total / 2.0 - spec.length / 2.0,
                total / 2.0 + spec.length / 2.0,
            ],
            false,
        ),
        (MODE_AT_LENGTH, _) => (vec![spec.length], false),
        (MODE_AT_RATIO, FROM_END) => (vec![(1.0 - spec.ratio) * total], false),
        (MODE_AT_RATIO, _) => (vec![spec.ratio * total], false),
        (MODE_EVERY_LENGTH, FROM_END) => {
            (steps(1, spec.count, &|k| total - k * spec.length), false)
        }
        (MODE_EVERY_LENGTH, FROM_CENTRE) => (
            steps(0, spec.count, &|k| {
                total / 2.0 - count * spec.length / 2.0 + k * spec.length
            }),
            true,
        ),
        (MODE_EVERY_LENGTH, _) => (steps(1, spec.count, &|k| k * spec.length), false),
        _ => (
            steps(1, spec.count.saturating_sub(1), &|k| k * total / count),
            false,
        ),
    };
    let inside = |s: &f64| *s > LENGTH_TOLERANCE && *s < total - LENGTH_TOLERANCE;
    if cuts.is_empty() {
        return Err(PatternError::OutOfRange { what: COUNT });
    }
    if lenient {
        let kept: Vec<f64> = cuts.into_iter().filter(inside).collect();
        return if kept.is_empty() {
            Err(PatternError::OutOfRange { what: LENGTH })
        } else {
            Ok(kept)
        };
    }
    if cuts.iter().all(inside) {
        Ok(cuts)
    } else {
        Err(PatternError::OutOfRange { what: LENGTH })
    }
}

/// The split command.
fn split_command(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let spec = SplitSpec {
        mode: choice(params, MODE)?,
        from: choice(params, FROM)?,
        length: number(params, LENGTH)?,
        ratio: number(params, RATIO)?,
        count: count_of(params)?,
    };
    split_by(context, &geometry, segment, |total| {
        split_positions(total, &spec)
    })
}

/// The value of the required count parameter.
fn count_of(params: &ParamValues) -> Result<usize, CommandError> {
    match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => usize::try_from(*count).map_err(|_| missing(COUNT)),
        _ => Err(missing(COUNT)),
    }
}

/// The lengths in millimetres from the start of `path` at which the crossings `at` (curve index
/// and parameter) lie strictly inside the path, in ascending order with repeats merged.
fn crossing_lengths(path: &Path, at: impl Iterator<Item = (usize, f64)>) -> Vec<f64> {
    let total = path.length();
    let mut lengths: Vec<f64> = at
        .map(|(index, t)| path.length_at(index, t))
        .filter(|s| *s > LENGTH_TOLERANCE && *s < total - LENGTH_TOLERANCE)
        .collect();
    lengths.sort_by(f64::total_cmp);
    lengths.dedup_by(|a, b| (*a - *b).abs() <= LENGTH_TOLERANCE);
    lengths
}

/// The intersection command: a vertex on the first segment at each crossing with the second, and
/// on the second too when `both` is set. A crossing at an end of a segment is already a vertex
/// there and adds nothing; with no crossing inside either segment the command gives
/// `NoIntersection`.
fn add_point_at_intersection(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let (first, second) = segment_pair(context, &geometry, params)?;
    let both = flag(params, BOTH)?;
    unlocked(context, &geometry, &[first, second])?;
    let owners = [owner_of(&geometry, first)?, owner_of(&geometry, second)?];
    let contours = [contour_of(&owners[0])?, contour_of(&owners[1])?];
    let pieces: BTreeSet<ObjectId> = owners.iter().map(|owner| owner.piece).collect();
    context.edit_active(|tx| {
        let paths = [
            SegmentData::read(tx.document(), first)?.path()?,
            SegmentData::read(tx.document(), second)?.path()?,
        ];
        let crossings = paths[0].intersections(&paths[1]);
        let on_first = crossing_lengths(&paths[0], crossings.iter().map(|c| c.a));
        let on_second = if both {
            crossing_lengths(&paths[1], crossings.iter().map(|c| c.b))
        } else {
            Vec::new()
        };
        if on_first.is_empty() && on_second.is_empty() {
            return Err(PatternError::NoIntersection.into());
        }
        split_all(tx, contours[0], first, on_first)?;
        split_all(tx, contours[1], second, on_second)?;
        check_pieces(tx.document(), &pieces)?;
        Ok(())
    })
}

/// The curve point command: a via point at the point of the segment closest to `at`. A line
/// becomes a spline; a spline gets the via point in order along its length; a Bezier or conic gives
/// `ConvertFirst`.
fn add_curve_point(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let at = match params.get(&pn(AT)) {
        Some(Value::Point(at)) => *at,
        _ => return Err(missing(AT)),
    };
    unlocked(context, &geometry, &[segment])?;
    let owner = owner_of(&geometry, segment)?;
    context.edit_active(|tx| {
        let data = SegmentData::read(tx.document(), segment)?;
        let handles = match data.view.shape {
            SegmentShape::Line => (DVec2::ZERO, DVec2::ZERO),
            SegmentShape::Spline => (data.view.handle_start, data.view.handle_end),
            SegmentShape::Bezier | SegmentShape::Conic => {
                return Err(PatternError::ConvertFirst(segment).into());
            }
        };
        let nearest = data.path()?.closest(at);
        let via = insert_point(tx, &PatternKinds::new(), nearest.point, false)?;
        let mut vias = data.view.via.clone();
        vias.insert(nearest.index, via);
        write_shape(tx, segment, SegmentShape::Spline, handles, vias)?;
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The straighten command: the segment becomes a line with zero handles and its via points leave
/// the document. A segment that is already a line gives `NotCurved`.
fn straighten_segment(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    unlocked(context, &geometry, &[segment])?;
    let owner = owner_of(&geometry, segment)?;
    context.edit_active(|tx| {
        let view = SegmentView::read(object(tx.document(), segment)?)?;
        if view.shape == SegmentShape::Line {
            return Err(PatternError::NotCurved(segment).into());
        }
        let handles = (DVec2::ZERO, DVec2::ZERO);
        write_shape(tx, segment, SegmentShape::Line, handles, Vec::new())?;
        for via in view.via {
            tx.remove(via)?;
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The Bezier conversion command: a Bezier or conic becomes a spline with `count` via points at
/// equal lengths and the original's end control offsets as its end handles. A line or spline gives
/// `ConvertFirst`.
fn curve_to_curve_points(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let count = count_of(params)?;
    unlocked(context, &geometry, &[segment])?;
    let owner = owner_of(&geometry, segment)?;
    context.edit_active(|tx| {
        let data = SegmentData::read(tx.document(), segment)?;
        let (SegmentShape::Bezier | SegmentShape::Conic, Some(curve)) =
            (data.view.shape, data.curves.first())
        else {
            return Err(PatternError::ConvertFirst(segment).into());
        };
        let path = data.path()?;
        let kinds = PatternKinds::new();
        let mut vias = Vec::with_capacity(count);
        for k in 1..=count {
            let s = path.length() * k as f64 / (count + 1) as f64;
            let found = path
                .point_at_length(s)
                .map_err(|error| PatternError::Geometry {
                    object: segment,
                    error,
                })?;
            vias.push(insert_point(tx, &kinds, found.point, false)?);
        }
        write_shape(tx, segment, SegmentShape::Spline, offsets(curve), vias)?;
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The segment that meets `segment` at its start vertex, or at its end vertex when `at_end` is set,
/// when that vertex is smooth and the contour has another segment there.
fn smooth_partner(
    geometry: &PatternGeometry,
    doc: &Document,
    segment: ObjectId,
    at_end: bool,
) -> Result<Option<ObjectId>, CommandError> {
    let owner = owner_of(geometry, segment)?;
    let contour = geometry
        .contour(contour_of(&owner)?)
        .ok_or(PatternError::MissingObject(segment))?;
    let edge = geometry
        .edge(segment)
        .ok_or(PatternError::MissingObject(segment))?;
    let vertex = if at_end { edge.end } else { edge.start };
    if !read_point(doc, vertex)?.smooth {
        return Ok(None);
    }
    Ok(contour
        .edges
        .iter()
        .find(|other| {
            other.segment != segment
                && if at_end {
                    other.start == vertex
                } else {
                    other.end == vertex
                }
        })
        .map(|other| other.segment))
}

/// The field and new value, in millimetres, that point the handle of `other` at the vertex it shares
/// with the segment being edited along `direction` (a unit vector) and keep its reach: the length
/// of the handle, or for a conic the distance of its control point from that vertex. `at_end` says
/// that `other` starts at the vertex. A line has no handle, so it gives `None`.
fn turned_handle(
    other: &SegmentData,
    at_end: bool,
    direction: DVec2,
) -> Option<(&'static str, DVec2)> {
    match (other.view.shape, at_end) {
        (SegmentShape::Line, _) => None,
        (SegmentShape::Conic, false) => {
            let reach = (other.start + other.view.handle_start - other.end).length();
            Some(("handle_start", other.end + direction * reach - other.start))
        }
        (_, true) => Some(("handle_start", direction * other.view.handle_start.length())),
        (_, false) => Some(("handle_end", direction * other.view.handle_end.length())),
    }
}

/// The set handle command: the handle of `segment` at its `end` becomes `offset` mm from that end
/// point. When the vertex there is smooth, the handle of the neighbouring segment at the same
/// vertex turns to point the opposite way and keeps its reach (see `turned_handle`; a line has no
/// handle). A line, and the end handle of a conic, give `ConvertFirst`; a spline
/// stores the offset as its handle at that end, where zero means automatic.
fn set_handle(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let segment = segment_arg(context, &geometry, params, SEGMENT)?;
    let at_end = choice(params, END)? == FROM_END;
    let offset = match params.get(&pn(OFFSET)) {
        Some(Value::Point(offset)) => *offset,
        _ => return Err(missing(OFFSET)),
    };
    let owner = owner_of(&geometry, segment)?;
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let partner = smooth_partner(&geometry, open.editor().document(), segment, at_end)?;
    let mut targets = vec![segment];
    targets.extend(partner);
    unlocked(context, &geometry, &targets)?;
    context.edit_active(|tx| {
        let shape = SegmentView::read(object(tx.document(), segment)?)?.shape;
        if shape == SegmentShape::Line || (shape == SegmentShape::Conic && at_end) {
            return Err(PatternError::ConvertFirst(segment).into());
        }
        let own = if at_end { "handle_end" } else { "handle_start" };
        tx.set(segment, &pn(own), Value::Point(offset))?;
        let direction = -offset.normalize_or_zero();
        if let Some(partner) = partner
            && direction != DVec2::ZERO
        {
            let other = SegmentData::read(tx.document(), partner)?;
            if let Some((field, value)) = turned_handle(&other, at_end, direction)
                && value != DVec2::ZERO
            {
                tx.set(partner, &pn(field), Value::Point(value))?;
            }
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The handle at the start of `data` that a smooth join may turn, in millimetres: a line's is a
/// third of its chord, other shapes give their explicit handle, if any.
fn start_handle(data: &SegmentData) -> Option<DVec2> {
    let handle = match data.view.shape {
        SegmentShape::Line => (data.end - data.start) / 3.0,
        _ => data.view.handle_start,
    };
    (handle != DVec2::ZERO).then_some(handle)
}

/// The handle at the end of `data` that a smooth join may turn, in millimetres: a line's is a third
/// of its chord backwards, a conic has none, other shapes give their explicit handle, if any.
fn end_handle(data: &SegmentData) -> Option<DVec2> {
    let handle = match data.view.shape {
        SegmentShape::Line => (data.start - data.end) / 3.0,
        SegmentShape::Conic => DVec2::ZERO,
        _ => data.view.handle_end,
    };
    (handle != DVec2::ZERO).then_some(handle)
}

/// The segments of `contour` that end and start at the vertex `point`, when it has both.
pub(super) fn joining(
    doc: &Document,
    contour: ObjectId,
    point: ObjectId,
) -> Result<Option<(SegmentData, SegmentData)>, CommandError> {
    let mut before = None;
    let mut after = None;
    for segment in ContourView::read(object(doc, contour)?)?.segments {
        let data = SegmentData::read(doc, segment)?;
        if data.view.end == point {
            before = Some(data);
        } else if data.view.start == point {
            after = Some(data);
        }
    }
    Ok(before.zip(after))
}

/// The shape a segment has once it carries handles: a line becomes a Bezier.
fn with_handles(shape: SegmentShape) -> SegmentShape {
    match shape {
        SegmentShape::Line => SegmentShape::Bezier,
        other => other,
    }
}

/// Sets the vertex `point` smooth and, when both segments there have a handle (a line has one
/// third of its chord), turns both handles to the bisector of the in direction and the out
/// direction and keeps their lengths. A line that gets a handle becomes a Bezier.
fn make_smooth(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    point: ObjectId,
) -> Result<(), CommandError> {
    tx.set(point, &pn("smooth"), Value::Bool(true))?;
    let Some((before, after)) = joining(tx.document(), contour, point)? else {
        return Ok(());
    };
    let (Some(incoming), Some(outgoing)) = (end_handle(&before), start_handle(&after)) else {
        return Ok(());
    };
    let bisector = ((-incoming).normalize() + outgoing.normalize()).normalize_or_zero();
    if bisector == DVec2::ZERO {
        return Ok(());
    }
    let before_start = start_handle(&before).unwrap_or(before.view.handle_start);
    let after_end = end_handle(&after).unwrap_or(after.view.handle_end);
    write_shape(
        tx,
        before.view.id,
        with_handles(before.view.shape),
        (before_start, -bisector * incoming.length()),
        before.view.via.clone(),
    )?;
    write_shape(
        tx,
        after.view.id,
        with_handles(after.view.shape),
        (bisector * outgoing.length(), after_end),
        after.view.via.clone(),
    )
}

/// The point at half the length of `data`.
fn midpoint(data: &SegmentData) -> Result<DVec2, PatternError> {
    let path = data.path()?;
    path.point_at_length(path.length() / 2.0)
        .map(|found| found.point)
        .map_err(|error| PatternError::Geometry {
            object: data.view.id,
            error,
        })
}

/// Turns the vertex `point` of `contour` into a via point: the segment before it takes the
/// segment after it, and the vertex and the vias of both become vias of the merged spline. With
/// `keep_shape` a segment that was not a spline adds a via at its midpoint by length and keeps its
/// outer end handle. An outline that would keep fewer than three vertices, and a vertex that is
/// not between two segments, give `WouldDegenerate`.
fn make_curve_point(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    point: ObjectId,
    keep_shape: bool,
) -> Result<(), CommandError> {
    let view = ContourView::read(object(tx.document(), contour)?)?;
    if view.role == ContourRole::Outline && view.segments.len() <= 3 {
        return Err(PatternError::WouldDegenerate(point).into());
    }
    let Some((before, after)) = joining(tx.document(), contour, point)? else {
        return Err(PatternError::WouldDegenerate(point).into());
    };
    let kinds = PatternKinds::new();
    let mut vias = Vec::new();
    if keep_shape && before.view.shape != SegmentShape::Spline {
        vias.push(insert_point(tx, &kinds, midpoint(&before)?, false)?);
    }
    vias.extend(before.view.via.iter().copied());
    vias.push(point);
    if keep_shape && after.view.shape != SegmentShape::Spline {
        vias.push(insert_point(tx, &kinds, midpoint(&after)?, false)?);
    }
    vias.extend(after.view.via.iter().copied());
    let carries = |data: &SegmentData| keep_shape || data.view.shape == SegmentShape::Spline;
    let handle_start = match (before.curves.first(), before.view.shape) {
        (_, SegmentShape::Spline) => before.view.handle_start,
        (Some(curve), _) if carries(&before) => offsets(curve).0,
        _ => DVec2::ZERO,
    };
    let handle_end = match (after.curves.last(), after.view.shape) {
        (_, SegmentShape::Spline) => after.view.handle_end,
        (Some(curve), _) if carries(&after) => offsets(curve).1,
        _ => DVec2::ZERO,
    };
    let removed = after.view.id;
    let kept = before.view.id;
    let mut segments = view.segments;
    segments.retain(|listed| *listed != removed);
    tx.set(contour, &pn("segments"), Value::RefList(segments))?;
    tx.set(kept, &pn("end"), Value::Ref(Some(after.view.end)))?;
    let handles = (handle_start, handle_end);
    write_shape(tx, kept, SegmentShape::Spline, handles, vias)?;
    tx.remove(removed)?;
    Ok(())
}

/// The convert command. A vertex becomes a corner, a smooth vertex or a curve point; a via point
/// becomes a corner by splitting its spline there, and is already a curve point and smooth, so the
/// other two targets leave it alone.
fn convert_point(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(context)?;
    let point = point_arg(context, &geometry, params)?;
    let to = choice(params, TO)?;
    let keep_shape = flag(params, KEEP_SHAPE)?;
    let owner = owner_of(&geometry, point)?;
    let contour = contour_of(&owner)?;
    let mut targets = vec![point];
    targets.extend(owner.segment);
    unlocked(context, &geometry, &targets)?;
    context.edit_active(|tx| {
        match (owner.segment, to) {
            (Some(segment), TO_CORNER) => {
                let data = SegmentData::read(tx.document(), segment)?;
                let index = data
                    .view
                    .via
                    .iter()
                    .position(|via| *via == point)
                    .ok_or(PatternError::MissingObject(point))?;
                let cut = cut_at_via(&data, index);
                cut_all(tx, contour, &data, vec![cut], false)?;
            }
            (Some(_), _) => return Ok(()),
            (None, TO_CORNER) => tx.set(point, &pn("smooth"), Value::Bool(false))?,
            (None, TO_SMOOTH) => make_smooth(tx, contour, point)?,
            (None, _) => make_curve_point(tx, contour, point, keep_shape)?,
        }
        check_pieces(tx.document(), &BTreeSet::from([owner.piece]))?;
        Ok(())
    })
}

/// The optional reference parameter `name` to an object of `kind`; it defaults to no object,
/// which means the selection's primary one.
pub(super) fn ref_def(name: &str, label: &str, kind: KindId) -> ParamDef {
    let ty = ParamType::Ref {
        kinds: vec![kind],
        optional: true,
    };
    def(name, label, ty, Some(Value::Ref(None)))
}

/// The optional segment reference parameter `name`.
pub(super) fn segment_def(name: &str, label: &str) -> ParamDef {
    ref_def(name, label, PatternKinds::new().segment)
}

/// A required length in millimetres from 0 to the limit.
fn distance_def() -> ParamDef {
    let ty = ParamType::Number {
        unit: Unit::Millimetre,
        min: 0.0,
        max: LENGTH_LIMIT_MM,
    };
    def(DISTANCE, "Distance", ty, None)
}

/// A choice parameter `name` over `ids` that defaults to `default`.
pub(super) fn choice_def(name: &str, label: &str, ids: &[&str], default: &str) -> ParamDef {
    let default = Some(Value::Choice(default.to_owned()));
    def(name, label, choice_type(ids), default)
}

/// A count parameter from 1 to `max` with the default `default`.
fn count_def(max: i64, default: i64) -> ParamDef {
    let ty = ParamType::Int { min: 1, max };
    def(COUNT, "Count", ty, Some(Value::Int(default)))
}

/// The schema of `defs`; the names in each list are distinct.
pub(super) fn schema(defs: Vec<ParamDef>) -> ParamSchema {
    ParamSchema::new(defs)
        .expect("the point command parameters have distinct names")
        .grouped_as_options()
}

/// Registers the eight point editing commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let ends = [FROM_START, FROM_END];
    registrar.command(
        CommandDef::new(id(CMD_ADD_POINT), "Add Point…", add_point).with_params(schema(vec![
            segment_def(SEGMENT, "Segment"),
            distance_def(),
            choice_def(FROM, "From", &ends, FROM_START),
        ])),
    )?;
    let modes = [
        MODE_AT_LENGTH,
        MODE_AT_RATIO,
        MODE_EVERY_LENGTH,
        MODE_EQUAL_PARTS,
    ];
    let range = (0.001, LENGTH_LIMIT_MM);
    let length = number_def(LENGTH, "Length", Unit::Millimetre, range, DEFAULT_LENGTH_MM);
    let ratio = number_def(
        RATIO,
        "Ratio",
        Unit::Dimensionless,
        (0.000_001, 0.999_999),
        0.5,
    );
    registrar.command(
        CommandDef::new(id(CMD_SPLIT_SEGMENT), "Split Segment…", split_command).with_params(
            schema(vec![
                segment_def(SEGMENT, "Segment"),
                choice_def(MODE, "Mode", &modes, MODE_AT_RATIO),
                length,
                ratio,
                count_def(MAX_PARTS, 2),
                choice_def(
                    FROM,
                    "From",
                    &[FROM_START, FROM_END, FROM_CENTRE],
                    FROM_START,
                ),
            ]),
        ),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_POINT_AT_INTERSECTION),
            "Add Point at Intersection…",
            add_point_at_intersection,
        )
        .with_params(schema(vec![
            segment_def(FIRST, "First"),
            segment_def(SECOND, "Second"),
            def(BOTH, "Both", ParamType::Bool, Some(Value::Bool(true))),
        ])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_ADD_CURVE_POINT), "Add Curve Point…", add_curve_point).with_params(
            schema(vec![
                segment_def(SEGMENT, "Segment"),
                def(AT, "At", ParamType::Point, None),
            ]),
        ),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_STRAIGHTEN_SEGMENT),
            "Straighten Segment",
            straighten_segment,
        )
        .with_params(schema(vec![segment_def(SEGMENT, "Segment")])),
    )?;
    let kinds = choice_type(&[TO_CORNER, TO_SMOOTH, TO_CURVE]);
    registrar.command(
        CommandDef::new(id(CMD_CONVERT_POINT), "Convert Point…", convert_point).with_params(
            schema(vec![
                ref_def(POINT, "Point", PatternKinds::new().point),
                def(TO, "To", kinds, None),
                def(
                    KEEP_SHAPE,
                    "Keep shape",
                    ParamType::Bool,
                    Some(Value::Bool(true)),
                ),
            ]),
        ),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_CURVE_TO_CURVE_POINTS),
            "Bezier to Curve Points…",
            curve_to_curve_points,
        )
        .with_params(schema(vec![
            segment_def(SEGMENT, "Segment"),
            count_def(MAX_CURVE_POINTS, 3),
        ])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_SET_HANDLE), "Set Handle…", set_handle).with_params(schema(vec![
            segment_def(SEGMENT, "Segment"),
            def(END, "End", choice_type(&[FROM_START, FROM_END]), None),
            def(OFFSET, "Offset", ParamType::Point, None),
        ])),
    )
}
