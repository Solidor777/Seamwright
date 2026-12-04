// SPDX-License-Identifier: GPL-3.0-only
//! The command that deletes pattern objects together with what depends on them.
//!
//! Objects are handled pieces first, then guides, contours, segments and points, each group in
//! ascending id, and an object that an earlier step already removed is skipped. Every removal keeps
//! each reference in the document valid: a contour leaves its piece's internals before it is
//! removed, a vertex merges its two segments, and a point is removed only when no segment still
//! uses it. An outline is never left with fewer than three vertices or open; such a delete is
//! refused with `PatternError::WouldDegenerate` and changes nothing. A locked target, or one owned
//! by a locked object, refuses the whole run with `PatternError::Locked`. The run ends with
//! [`check_pieces`] on every piece it edited and leaves the selection empty.
//!
//! A delete that changes a curve (a curve point, or a vertex whose two segments are not both lines)
//! either merges the segments by fixed rules or keeps the shape: with `keep_shape` the changed
//! segment becomes a spline that gains curve points until it follows the original path within the
//! margin of a spline split (see `SPLIT_MARGIN_MM` in the points module).

use std::collections::BTreeSet;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourRole, ContourView, PatternError, PatternGeometry, PatternKinds, PieceView, SegmentShape,
    SegmentView,
};
use seamwright_doc::{Document, ObjectId, ParamSchema, ParamType, ParamValues, Transaction, Value};
use seamwright_geom::{ParamCurve, Path};

use super::create::{choice, choice_type, def, id, pn};
use super::ops::{check_pieces, ensure_unlocked, object, read_point, targets};
use super::points::{SegmentData, joining, keep_curve, offsets, write_shape};
use crate::{
    CommandContext, CommandDef, CommandError, KeyChord, PromptField, PromptLayout, Registrar,
    RegistryError, Selection, Session,
};

#[cfg(test)]
mod tests;

/// The id of the command that deletes objects with their dependents.
pub const CMD_DELETE: &str = "pattern.delete";

/// The name of the parameter that lists the objects to delete.
const OBJECTS: &str = "objects";
/// The name of the parameter that says how a changed curve is treated.
const CURVES: &str = "curves";
/// The curves choice that merges segments by fixed rules.
const CHANGE: &str = "change";
/// The curves choice that keeps the shape of a changed curve.
const KEEP_SHAPE: &str = "keep_shape";

/// How a delete treats a curve it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Curves {
    /// The merged or reduced segment follows the fixed rules.
    Change,
    /// The changed segment becomes a spline that follows the original path within the margin.
    KeepShape,
}

/// The first segment of the document that lists `point` as a curve point.
fn segment_with_via(doc: &Document, point: ObjectId) -> Option<ObjectId> {
    let kinds = PatternKinds::new();
    doc.objects_of_kind(&kinds.segment)
        .find(|segment| SegmentView::read(segment).is_ok_and(|view| view.via.contains(&point)))
        .map(|segment| segment.id())
}

/// The contour that lists `segment`.
fn contour_of_segment(doc: &Document, segment: ObjectId) -> Option<ObjectId> {
    let kinds = PatternKinds::new();
    doc.objects_of_kind(&kinds.contour)
        .find(|contour| {
            ContourView::read(contour).is_ok_and(|view| view.segments.contains(&segment))
        })
        .map(|contour| contour.id())
}

/// The contour with a segment that starts or ends at the vertex `point`.
fn contour_with_vertex(doc: &Document, point: ObjectId) -> Option<ObjectId> {
    let kinds = PatternKinds::new();
    let segment = doc.objects_of_kind(&kinds.segment).find(|segment| {
        SegmentView::read(segment).is_ok_and(|view| view.start == point || view.end == point)
    })?;
    contour_of_segment(doc, segment.id())
}

/// The piece that has `contour` as its outline or lists it as an internal contour.
fn piece_of_contour(doc: &Document, contour: ObjectId) -> Option<ObjectId> {
    let kinds = PatternKinds::new();
    doc.objects_of_kind(&kinds.piece)
        .find(|piece| {
            PieceView::read(piece)
                .is_ok_and(|view| view.outline == contour || view.internals.contains(&contour))
        })
        .map(|piece| piece.id())
}

/// The end points and curve points of the segment `segment`.
fn segment_points(doc: &Document, segment: ObjectId) -> Result<Vec<ObjectId>, PatternError> {
    let view = SegmentView::read(object(doc, segment)?)?;
    let mut points = vec![view.start, view.end];
    points.extend(view.via);
    Ok(points)
}

/// Removes each point of `candidates` that no segment of the document uses any more.
fn remove_unreferenced(
    tx: &mut Transaction<'_>,
    candidates: BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    let kinds = PatternKinds::new();
    let mut used = BTreeSet::new();
    for segment in tx.document().objects_of_kind(&kinds.segment) {
        let view = SegmentView::read(segment)?;
        used.extend([view.start, view.end]);
        used.extend(view.via);
    }
    for point in candidates.difference(&used) {
        if tx.document().object(*point).is_some() {
            tx.remove(*point)?;
        }
    }
    Ok(())
}

/// Removes `contours`, their segments, and the points that no remaining segment uses.
fn remove_contours(tx: &mut Transaction<'_>, contours: &[ObjectId]) -> Result<(), CommandError> {
    let mut points = BTreeSet::new();
    for &contour in contours {
        let view = ContourView::read(object(tx.document(), contour)?)?;
        for segment in view.segments {
            points.extend(segment_points(tx.document(), segment)?);
            tx.remove(segment)?;
        }
        tx.remove(contour)?;
    }
    remove_unreferenced(tx, points)
}

/// Takes the internal contour `contour` out of its piece's internals and returns the piece, or
/// `None` when no piece lists it.
fn detach(tx: &mut Transaction<'_>, contour: ObjectId) -> Result<Option<ObjectId>, CommandError> {
    let Some(piece) = piece_of_contour(tx.document(), contour) else {
        return Ok(None);
    };
    let internals: Vec<ObjectId> = PieceView::read(object(tx.document(), piece)?)?
        .internals
        .into_iter()
        .filter(|listed| *listed != contour)
        .collect();
    tx.set(piece, &pn("internals"), Value::RefList(internals))?;
    Ok(Some(piece))
}

/// Deletes `piece` with every contour, segment and point it owns.
fn delete_piece(tx: &mut Transaction<'_>, piece: ObjectId) -> Result<(), CommandError> {
    let view = PieceView::read(object(tx.document(), piece)?)?;
    let mut contours = vec![view.outline];
    contours.extend(view.internals);
    tx.remove(piece)?;
    remove_contours(tx, &contours)
}

/// Deletes the internal contour `contour` with its segments and points. An outline gives
/// `WouldDegenerate`.
fn delete_contour(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    touched: &mut BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    let view = ContourView::read(object(tx.document(), contour)?)?;
    if view.role == ContourRole::Outline {
        return Err(PatternError::WouldDegenerate(contour).into());
    }
    touched.extend(detach(tx, contour)?);
    remove_contours(tx, &[contour])
}

/// Deletes the segment `segment` of an internal contour. A closed contour opens at the segment
/// (the chain starts after it, and a hole becomes an internal contour); an open contour splits
/// into the parts before and after it, and an empty part is dropped. An outline segment gives
/// `WouldDegenerate`.
fn delete_segment(
    tx: &mut Transaction<'_>,
    segment: ObjectId,
    touched: &mut BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    let contour =
        contour_of_segment(tx.document(), segment).ok_or(PatternError::MissingObject(segment))?;
    let view = ContourView::read(object(tx.document(), contour)?)?;
    if view.role == ContourRole::Outline {
        return Err(PatternError::WouldDegenerate(segment).into());
    }
    let at = view
        .segments
        .iter()
        .position(|listed| *listed == segment)
        .ok_or(PatternError::MissingObject(segment))?;
    let points: BTreeSet<ObjectId> = segment_points(tx.document(), segment)?
        .into_iter()
        .collect();
    let piece = piece_of_contour(tx.document(), contour);
    touched.extend(piece);
    let segments = pn("segments");
    if view.closed {
        let mut rest = view.segments[at + 1..].to_vec();
        rest.extend_from_slice(&view.segments[..at]);
        tx.set(contour, &segments, Value::RefList(rest))?;
        tx.set(contour, &pn("closed"), Value::Bool(false))?;
        if view.role == ContourRole::Hole {
            let role = Value::Choice(ContourRole::Internal.as_str().to_owned());
            tx.set(contour, &pn("role"), role)?;
        }
    } else {
        let before = view.segments[..at].to_vec();
        let after = view.segments[at + 1..].to_vec();
        match (before.is_empty(), after.is_empty()) {
            (true, true) => {
                detach(tx, contour)?;
                tx.remove(contour)?;
            }
            (false, true) => tx.set(contour, &segments, Value::RefList(before))?,
            (true, false) => tx.set(contour, &segments, Value::RefList(after))?,
            (false, false) => {
                tx.set(contour, &segments, Value::RefList(before))?;
                let values = ParamValues::from([
                    (segments, Value::RefList(after)),
                    (pn("closed"), Value::Bool(false)),
                    (pn("role"), Value::Choice(view.role.as_str().to_owned())),
                ]);
                let second = tx.insert(&PatternKinds::new().contour, values)?;
                if let Some(piece) = piece {
                    let mut internals = PieceView::read(object(tx.document(), piece)?)?.internals;
                    let place = internals.iter().position(|listed| *listed == contour);
                    internals.insert(place.map_or(internals.len(), |place| place + 1), second);
                    tx.set(piece, &pn("internals"), Value::RefList(internals))?;
                }
            }
        }
    }
    tx.remove(segment)?;
    remove_unreferenced(tx, points)
}

/// The curve points of `data` with their positions and their lengths along the segment, in
/// millimetres, each length increased by `from`.
fn via_positions(data: &SegmentData, from: f64) -> Vec<(ObjectId, DVec2, f64)> {
    let mut run = from;
    data.view
        .via
        .iter()
        .zip(&data.curves)
        .map(|(via, curve)| {
            run += curve.length();
            (*via, curve.end(), run)
        })
        .collect()
}

/// The factor that turns the offset of a conic's control point from an end point into the offset
/// of the matching cubic control point; dimensionless.
fn conic_factor(weight: f64) -> f64 {
    2.0 * weight / (1.0 + weight)
}

/// The control offset at the start of `data` in cubic form, in millimetres: a line's is a third
/// of its chord, a Bezier's is its handle, a conic's is its control offset scaled by
/// `conic_factor`, and a spline's is that of its first cubic span.
fn outer_start(data: &SegmentData) -> DVec2 {
    match data.view.shape {
        SegmentShape::Line => (data.end - data.start) / 3.0,
        SegmentShape::Bezier => data.view.handle_start,
        SegmentShape::Conic => conic_factor(data.view.weight) * data.view.handle_start,
        SegmentShape::Spline => data.curves.first().map_or(DVec2::ZERO, |c| offsets(c).0),
    }
}

/// The control offset at the end of `data` in cubic form, in millimetres; see `outer_start`.
fn outer_end(data: &SegmentData) -> DVec2 {
    match data.view.shape {
        SegmentShape::Line => (data.start - data.end) / 3.0,
        SegmentShape::Bezier => data.view.handle_end,
        SegmentShape::Conic => {
            let control = data.start + data.view.handle_start;
            conic_factor(data.view.weight) * (control - data.end)
        }
        SegmentShape::Spline => data.curves.last().map_or(DVec2::ZERO, |c| offsets(c).1),
    }
}

/// Deletes the curve point `point` of `segment`. A spline with no curve point left becomes a
/// Bezier with its end handles, or a line when both are automatic; with `KeepShape` it stays a
/// spline that follows its original path.
fn delete_via(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    segment: ObjectId,
    point: ObjectId,
    curves: Curves,
    touched: &mut BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    ensure_unlocked(geometry, tx.document(), &[segment])?;
    let data = SegmentData::read(tx.document(), segment)?;
    let contour = contour_of_segment(tx.document(), segment);
    touched.extend(contour.and_then(|contour| piece_of_contour(tx.document(), contour)));
    let kept: Vec<(ObjectId, DVec2, f64)> = via_positions(&data, 0.0)
        .into_iter()
        .filter(|(via, _, _)| *via != point)
        .collect();
    let handles = (data.view.handle_start, data.view.handle_end);
    if curves == Curves::KeepShape {
        let original = data.path()?;
        let ends = (data.start, data.end);
        let (vias, handles) = keep_curve(tx, &original, &data.view, ends, kept)?;
        write_shape(tx, segment, SegmentShape::Spline, handles, vias)?;
    } else if kept.is_empty() {
        let straight = handles == (DVec2::ZERO, DVec2::ZERO);
        let shape = if straight {
            SegmentShape::Line
        } else {
            SegmentShape::Bezier
        };
        write_shape(tx, segment, shape, handles, Vec::new())?;
    } else {
        let vias = kept.into_iter().map(|(via, _, _)| via).collect();
        write_shape(tx, segment, SegmentShape::Spline, handles, vias)?;
    }
    tx.remove(point)?;
    Ok(())
}

/// The shape, handles and curve points of the segment that replaces two segments when the vertex
/// between them is deleted.
struct Merged {
    /// The shape of the merged segment.
    shape: SegmentShape,
    /// The start and end handle offsets in millimetres; zero is automatic.
    handles: (DVec2, DVec2),
    /// The curve points of the merged segment, in order.
    vias: Vec<ObjectId>,
}

/// The segment that replaces `before` and `after` when the vertex between them is deleted.
fn merged_shape(
    tx: &mut Transaction<'_>,
    before: &SegmentData,
    after: &SegmentData,
    curves: Curves,
) -> Result<Merged, CommandError> {
    use SegmentShape::{Bezier, Line, Spline};
    let (first, second) = (before.view.shape, after.view.shape);
    if first == Line && second == Line {
        return Ok(Merged {
            shape: Line,
            handles: (DVec2::ZERO, DVec2::ZERO),
            vias: Vec::new(),
        });
    }
    if curves == Curves::KeepShape {
        let mut walked = before.curves.clone();
        walked.extend(after.curves.iter().cloned());
        let original = Path::new(walked, false).map_err(|error| PatternError::Geometry {
            object: before.view.id,
            error,
        })?;
        let mut positions = via_positions(before, 0.0);
        positions.extend(via_positions(after, before.length()));
        let mut view = before.view.clone();
        view.shape = Spline;
        let ends = (before.start, after.end);
        let (vias, handles) = keep_curve(tx, &original, &view, ends, positions)?;
        return Ok(Merged {
            shape: Spline,
            handles,
            vias,
        });
    }
    if first == Spline && second == Spline {
        let mut vias = before.view.via.clone();
        vias.extend(after.view.via.iter().copied());
        return Ok(Merged {
            shape: Spline,
            handles: (before.view.handle_start, after.view.handle_end),
            vias,
        });
    }
    Ok(Merged {
        shape: Bezier,
        handles: (outer_start(before), outer_end(after)),
        vias: Vec::new(),
    })
}

/// Merges the segments `before` and `after` of `contour` at the vertex `point`, which is
/// removed. The segment `before` keeps its id and runs to the end of `after`.
fn merge_at_vertex(
    tx: &mut Transaction<'_>,
    contour: ObjectId,
    point: ObjectId,
    segments: (&SegmentData, &SegmentData),
    curves: Curves,
) -> Result<(), CommandError> {
    let (before, after) = segments;
    let merged = merged_shape(tx, before, after, curves)?;
    let vias = merged.vias;
    let removed = after.view.id;
    let mut listed = ContourView::read(object(tx.document(), contour)?)?.segments;
    listed.retain(|segment| *segment != removed);
    tx.set(contour, &pn("segments"), Value::RefList(listed))?;
    tx.set(before.view.id, &pn("end"), Value::Ref(Some(after.view.end)))?;
    write_shape(
        tx,
        before.view.id,
        merged.shape,
        merged.handles,
        vias.clone(),
    )?;
    tx.remove(removed)?;
    tx.remove(point)?;
    let dropped = before.view.via.iter().chain(&after.view.via);
    for via in dropped.filter(|via| !vias.contains(via)) {
        tx.remove(*via)?;
    }
    Ok(())
}

/// Deletes the vertex `point` of `contour`. Its two segments merge into one; a closed internal
/// contour left with fewer than three vertices is deleted whole, and an outline left with fewer
/// gives `WouldDegenerate`. At an end of an open contour the end segment and the point go.
fn delete_vertex(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    contour: ObjectId,
    point: ObjectId,
    curves: Curves,
    touched: &mut BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    let view = ContourView::read(object(tx.document(), contour)?)?;
    touched.extend(piece_of_contour(tx.document(), contour));
    let Some((before, after)) = joining(tx.document(), contour, point)? else {
        return delete_end_vertex(tx, geometry, &view, point);
    };
    if view.closed && view.segments.len() <= 3 {
        if view.role == ContourRole::Outline {
            return Err(PatternError::WouldDegenerate(point).into());
        }
        return delete_contour(tx, contour, touched);
    }
    ensure_unlocked(geometry, tx.document(), &[before.view.id, after.view.id])?;
    merge_at_vertex(tx, contour, point, (&before, &after), curves)
}

/// Deletes the vertex `point` at an end of the open contour `view`: its one segment goes with
/// it, and a contour left with no segment is deleted whole.
fn delete_end_vertex(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    view: &ContourView,
    point: ObjectId,
) -> Result<(), CommandError> {
    let mut end = None;
    for &segment in &view.segments {
        let read = SegmentView::read(object(tx.document(), segment)?)?;
        if read.start == point || read.end == point {
            end = Some(segment);
        }
    }
    let Some(segment) = end else {
        tx.remove(point)?;
        return Ok(());
    };
    ensure_unlocked(geometry, tx.document(), &[segment])?;
    let rest: Vec<ObjectId> = view
        .segments
        .iter()
        .copied()
        .filter(|listed| *listed != segment)
        .collect();
    if rest.is_empty() {
        detach(tx, view.id)?;
        return remove_contours(tx, &[view.id]);
    }
    let points: BTreeSet<ObjectId> = segment_points(tx.document(), segment)?
        .into_iter()
        .collect();
    tx.set(view.id, &pn("segments"), Value::RefList(rest))?;
    tx.remove(segment)?;
    remove_unreferenced(tx, points)
}

/// Deletes the point `point`: a curve point leaves its segment, a vertex merges its segments,
/// and a point no segment uses is removed.
fn delete_point(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    point: ObjectId,
    curves: Curves,
    touched: &mut BTreeSet<ObjectId>,
) -> Result<(), CommandError> {
    if let Some(segment) = segment_with_via(tx.document(), point) {
        return delete_via(tx, geometry, segment, point, curves, touched);
    }
    if let Some(contour) = contour_with_vertex(tx.document(), point) {
        return delete_vertex(tx, geometry, contour, point, curves, touched);
    }
    tx.remove(point)?;
    Ok(())
}

/// What each curve change of deleting `objects` is: `true` for a vertex that is a sharp corner,
/// `false` for a curve point or a smooth vertex. A change is a curve point, or a vertex whose two
/// segments are not both lines, that neither it nor its segment, contour or piece is deleted whole
/// by the same run. A vertex is sharp when its point object has `smooth` unset; a curve point
/// always passes smoothly.
fn curve_changes(doc: &Document, objects: &[ObjectId]) -> Vec<bool> {
    let kinds = PatternKinds::new();
    let listed = |id: Option<ObjectId>| id.is_some_and(|id| objects.contains(&id));
    objects
        .iter()
        .filter_map(|&id| {
            if doc.object(id).is_none_or(|o| *o.kind() != kinds.point) {
                return None;
            }
            let (segment, contour, sharp) = match segment_with_via(doc, id) {
                Some(segment) => (Some(segment), contour_of_segment(doc, segment), Some(false)),
                None => {
                    let contour = contour_with_vertex(doc, id);
                    let joined =
                        contour.and_then(|contour| joining(doc, contour, id).ok().flatten());
                    let curved = joined.is_some_and(|(before, after)| {
                        before.view.shape != SegmentShape::Line
                            || after.view.shape != SegmentShape::Line
                    });
                    let sharp = curved.then(|| read_point(doc, id).is_ok_and(|p| !p.smooth));
                    (None, contour, sharp)
                }
            };
            let piece = contour.and_then(|contour| piece_of_contour(doc, contour));
            let whole = listed(segment) || listed(contour) || listed(piece);
            sharp.filter(|_| !whole)
        })
        .collect()
}

/// The parameter prompt of a delete of the active selection. A delete that changes no curve opens
/// none. Otherwise the prompt shows `curves`: both answers, or only `change` when any vertex
/// deleted is a sharp corner, because one answer applies to every curve the delete changes and
/// `keep_shape` cannot follow a corner.
fn delete_prompt(session: &Session) -> Option<PromptLayout> {
    let open = session.active_document()?;
    let changes = curve_changes(open.editor().document(), open.selection().ids());
    if changes.is_empty() {
        return None;
    }
    let field = PromptField::new(CURVES);
    Some(PromptLayout::new(vec![if changes.contains(&true) {
        field.with_choices(&[CHANGE])
    } else {
        field
    }]))
}

/// Deletes the listed objects, or the selection, with their dependents.
fn run_delete(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let objects = targets(cx, params, OBJECTS)?;
    let curves = match choice(params, CURVES)? {
        KEEP_SHAPE => Curves::KeepShape,
        _ => Curves::Change,
    };
    let open = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let document = open.editor().document().clone();
    let geometry = PatternGeometry::build(&document);
    ensure_unlocked(&geometry, &document, &objects)?;
    let kinds = PatternKinds::new();
    let mut groups: [BTreeSet<ObjectId>; 5] = Default::default();
    for &id in &objects {
        let Some(found) = document.object(id) else {
            continue;
        };
        let kind = found.kind();
        let at = [
            &kinds.piece,
            &kinds.guide,
            &kinds.contour,
            &kinds.segment,
            &kinds.point,
        ]
        .iter()
        .position(|candidate| *candidate == kind);
        if let Some(at) = at {
            groups[at].insert(id);
        }
    }
    cx.edit_active(|tx| {
        let mut touched = BTreeSet::new();
        let [pieces, guides, contours, segments, points] = &groups;
        let present = |tx: &Transaction<'_>, id: ObjectId| tx.document().object(id).is_some();
        for &piece in pieces {
            if present(tx, piece) {
                delete_piece(tx, piece)?;
            }
        }
        for &guide in guides {
            if present(tx, guide) {
                tx.remove(guide)?;
            }
        }
        for &contour in contours {
            if present(tx, contour) {
                delete_contour(tx, contour, &mut touched)?;
            }
        }
        for &segment in segments {
            if present(tx, segment) {
                delete_segment(tx, segment, &mut touched)?;
            }
        }
        for &point in points {
            if present(tx, point) {
                delete_point(tx, &geometry, point, curves, &mut touched)?;
            }
        }
        touched.retain(|piece| present(tx, *piece));
        check_pieces(tx.document(), &touched)?;
        Ok(())
    })?;
    cx.set_selection(Selection::new());
    Ok(())
}

/// Registers the delete command.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let objects = def(
        OBJECTS,
        "Objects",
        ParamType::RefList { kinds: Vec::new() },
        Some(Value::RefList(Vec::new())),
    );
    let curves = def(
        CURVES,
        "Curves",
        choice_type(&[CHANGE, KEEP_SHAPE]),
        Some(Value::Choice(CHANGE.to_owned())),
    );
    let schema = ParamSchema::new(vec![objects, curves])
        .expect("the delete parameter names are distinct")
        .grouped_as_options();
    let shortcut = KeyChord::parse("Delete").expect("the delete shortcut is chord text");
    registrar.command(
        CommandDef::new(id(CMD_DELETE), "Delete", run_delete)
            .with_params(schema)
            .with_shortcut(shortcut)
            .with_prompt(delete_prompt),
    )
}
