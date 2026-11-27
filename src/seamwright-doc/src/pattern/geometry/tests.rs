// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the assembled pattern geometry.

use super::*;
use crate::fixtures::{
    assert_close, assert_point_close, insert_line, insert_point, insert_rect_piece, label, p as pn,
    pattern_catalog,
};
use crate::pattern::PatternKinds;
use crate::{EditError, Editor, ParamValues, Transaction, Value};
use glam::dvec2;
use seamwright_geom::GeomError;

/// Runs `build` as one edit on a fresh pattern document and returns the document with its result.
fn doc_with<R>(build: impl FnOnce(&mut Transaction<'_>) -> R) -> (Document, R) {
    let mut ed = Editor::new(pattern_catalog());
    let result = ed
        .edit(&label(), None, |tx| Ok::<_, EditError>(build(tx)))
        .unwrap();
    (ed.document().clone(), result)
}

/// Like `doc_with`, for a closure that returns two ids.
fn doc_with2(
    build: impl FnOnce(&mut Transaction<'_>) -> (ObjectId, ObjectId),
) -> (Document, ObjectId, ObjectId) {
    let (doc, (a, b)) = doc_with(build);
    (doc, a, b)
}

/// Like `doc_with`, for a closure that returns three ids.
fn doc_with3(
    build: impl FnOnce(&mut Transaction<'_>) -> (ObjectId, ObjectId, ObjectId),
) -> (Document, ObjectId, ObjectId, ObjectId) {
    let (doc, (a, b, c)) = doc_with(build);
    (doc, a, b, c)
}

/// The outline contour of `piece`.
fn outline_of(tx: &Transaction<'_>, piece: ObjectId) -> ObjectId {
    PieceView::read(tx.document().object(piece).unwrap())
        .unwrap()
        .outline
}

/// The segments of `contour` in order.
fn segments_of(tx: &Transaction<'_>, contour: ObjectId) -> Vec<ObjectId> {
    ContourView::read(tx.document().object(contour).unwrap())
        .unwrap()
        .segments
}

/// The start point of the first segment of `contour`.
fn first_vertex(tx: &Transaction<'_>, contour: ObjectId) -> ObjectId {
    let first = segments_of(tx, contour)[0];
    SegmentView::read(tx.document().object(first).unwrap())
        .unwrap()
        .start
}

/// Inserts a closed rectangle contour with the role `role`, appends it to the internals of
/// `piece` and returns its id.
fn insert_internal_rect(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
    role: &str,
) -> ObjectId {
    let kinds = PatternKinds::new();
    let corners = [
        min,
        min + dvec2(size.x, 0.0),
        min + size,
        min + dvec2(0.0, size.y),
    ];
    let points: Vec<ObjectId> = corners.iter().map(|c| insert_point(tx, *c)).collect();
    let segments: Vec<ObjectId> = (0..4)
        .map(|i| insert_line(tx, points[i], points[(i + 1) % 4]))
        .collect();
    let contour = tx
        .insert(
            &kinds.contour,
            ParamValues::from([
                (pn("segments"), Value::RefList(segments)),
                (pn("role"), Value::Choice(role.to_owned())),
            ]),
        )
        .unwrap();
    let mut internals = PieceView::read(tx.document().object(piece).unwrap())
        .unwrap()
        .internals;
    internals.push(contour);
    tx.set(piece, &pn("internals"), Value::RefList(internals))
        .unwrap();
    contour
}

/// A rectangle piece assembles with owners, lengths and bounds.
#[test]
fn a_rectangle_piece_assembles_with_owners_and_bounds() {
    let (doc, piece) =
        doc_with(|tx| insert_rect_piece(tx, dvec2(10.0, 20.0), dvec2(100.0, 50.0), "Front"));
    let g = PatternGeometry::build(&doc);
    assert!(g.issues().is_empty());
    let p = g.piece(piece).unwrap();
    assert_eq!(p.outline.edges.len(), 4);
    assert_close(p.outline.path.length(), 300.0, 1e-9);
    assert_point_close(p.bounds.min, dvec2(10.0, 20.0), 0.0);
    let v = p.outline.vertices();
    assert_eq!(v.len(), 4);
    assert_eq!(
        g.owner(v[0]),
        Some(Owner {
            piece,
            contour: Some(p.outline.id),
            segment: None
        })
    );
    let e = &p.outline.edges[1];
    assert_eq!(g.edge(e.segment).unwrap().start, v[1]);
    assert_close(e.length, 50.0, 1e-12);
    assert_eq!(g.point(v[2]), Some(dvec2(110.0, 70.0)));
}

/// A piece whose chain is broken is left out and reported; its neighbour is kept.
#[test]
fn broken_pieces_are_skipped_and_reported() {
    let (doc, good, bad) = doc_with2(|tx| {
        let good = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "Good");
        let bad = insert_rect_piece(tx, dvec2(50.0, 0.0), dvec2(10.0, 10.0), "Bad");
        let outline = outline_of(tx, bad);
        let segs = segments_of(tx, outline);
        tx.set(
            outline,
            &pn("segments"),
            Value::RefList(vec![segs[0], segs[2], segs[1], segs[3]]),
        )
        .unwrap();
        (good, bad)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(good).is_some());
    assert!(g.piece(bad).is_none());
    let issues: Vec<_> = g.issues_for(bad).collect();
    assert!(matches!(
        issues[0].error,
        PatternError::BrokenChain { index: 0, .. }
    ));
    assert_eq!(issues[0].severity, Severity::Error);
}

/// A removed point and an open outline each leave their piece out.
#[test]
fn dangling_references_and_open_outlines_are_errors() {
    let (doc, a, b) = doc_with2(|tx| {
        let a = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "A");
        let b = insert_rect_piece(tx, dvec2(20.0, 0.0), dvec2(10.0, 10.0), "B");
        let pa = outline_of(tx, a);
        let first_point = first_vertex(tx, pa);
        tx.remove(first_point).unwrap();
        let pb = outline_of(tx, b);
        tx.set(pb, &pn("closed"), Value::Bool(false)).unwrap();
        (a, b)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.pieces().is_empty());
    assert!(
        g.issues_for(a)
            .any(|i| matches!(i.error, PatternError::MissingObject(_)))
    );
    assert!(
        g.issues_for(b)
            .any(|i| matches!(i.error, PatternError::OpenOutline(_)))
    );
}

/// A piece that names an outline another piece owns is refused.
#[test]
fn objects_owned_twice_are_reported() {
    let (doc, first, second) = doc_with2(|tx| {
        let first = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "A");
        let outline = outline_of(tx, first);
        let second = tx
            .insert(
                &PatternKinds::new().piece,
                ParamValues::from([(pn("outline"), Value::Ref(Some(outline)))]),
            )
            .unwrap();
        (first, second)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(first).is_some());
    assert!(
        g.issues_for(second)
            .any(|i| matches!(i.error, PatternError::OwnedTwice(_)))
    );
}

/// An open hole is an error; an internal shape outside the outline is a warning and is kept.
#[test]
fn holes_must_be_closed_and_shapes_outside_warn() {
    let (doc, piece, open_hole, outside) = doc_with3(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "P");
        let open_hole =
            insert_internal_rect(tx, piece, dvec2(10.0, 10.0), dvec2(10.0, 10.0), "hole");
        tx.set(open_hole, &pn("closed"), Value::Bool(false))
            .unwrap();
        let outside =
            insert_internal_rect(tx, piece, dvec2(90.0, 90.0), dvec2(30.0, 30.0), "internal");
        (piece, open_hole, outside)
    });
    let g = PatternGeometry::build(&doc);
    let p = g.piece(piece).unwrap();
    assert_eq!(
        p.internals.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![outside]
    );
    assert!(g.issues().iter().any(|i| i.object == open_hole
        && i.error == PatternError::OpenHole(open_hole)
        && i.severity == Severity::Error));
    assert!(
        g.issues()
            .iter()
            .any(|i| i.object == outside && i.severity == Severity::Warning)
    );
    assert!(g.contour(outside).is_some());
    assert_eq!(g.bounds(), Some(p.bounds));
}

/// Replaces the value of the parameter `param` of `id` in `doc` with `to`, bypassing the schema.
fn corrupt(doc: &mut Document, id: ObjectId, param: &str, to: Value) {
    let name = pn(param);
    let from = doc.object(id).unwrap().value(&name).unwrap().clone();
    assert!(doc.swap_value(id, &name, &from, &to));
}

/// An internal contour that an earlier piece owns is dropped alone: the later piece is kept and
/// the contour is reported as owned twice under that piece.
#[test]
fn an_internal_contour_owned_elsewhere_is_dropped_alone() {
    let (doc, first, second, shared) = doc_with3(|tx| {
        let first = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "A");
        let shared =
            insert_internal_rect(tx, first, dvec2(10.0, 10.0), dvec2(10.0, 10.0), "internal");
        let second = insert_rect_piece(tx, dvec2(200.0, 0.0), dvec2(100.0, 100.0), "B");
        tx.set(second, &pn("internals"), Value::RefList(vec![shared]))
            .unwrap();
        (first, second, shared)
    });
    let g = PatternGeometry::build(&doc);
    assert_eq!(g.piece(first).unwrap().internals.len(), 1);
    let kept = g.piece(second).unwrap();
    assert!(kept.internals.is_empty());
    assert_eq!(g.owner(shared).unwrap().piece, first);
    let issues: Vec<_> = g.issues_for(second).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].object, shared);
    assert_eq!(issues[0].error, PatternError::OwnedTwice(shared));
    assert_eq!(issues[0].severity, Severity::Error);
    assert_eq!(g.issues_for(first).count(), 0);
}

/// An outline contour with no segments leaves its piece out.
#[test]
fn an_empty_outline_is_reported() {
    let (doc, piece, contour) = doc_with2(|tx| {
        let kinds = PatternKinds::new();
        let contour = tx.insert(&kinds.contour, ParamValues::new()).unwrap();
        let piece = tx
            .insert(
                &kinds.piece,
                ParamValues::from([(pn("outline"), Value::Ref(Some(contour)))]),
            )
            .unwrap();
        (piece, contour)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).is_none());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].object, piece);
    assert_eq!(issues[0].error, PatternError::EmptyContour(contour));
    assert_eq!(issues[0].severity, Severity::Error);
}

/// A piece whose outline contour has another role is left out.
#[test]
fn an_outline_with_another_role_is_reported() {
    let (doc, piece, outline) = doc_with2(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let outline = outline_of(tx, piece);
        tx.set(outline, &pn("role"), Value::Choice("internal".to_owned()))
            .unwrap();
        (piece, outline)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).is_none());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].error, PatternError::NotAnOutline(outline));
    assert_eq!(issues[0].severity, Severity::Error);
}

/// A segment the geometry crate refuses leaves its piece out, with the refusal unchanged.
#[test]
fn a_refused_outline_segment_is_reported_with_the_geometry_error() {
    let (doc, piece, first_segment) = doc_with2(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(0.0, 10.0), "Flat");
        let outline = outline_of(tx, piece);
        (piece, segments_of(tx, outline)[0])
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).is_none());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(
        issues[0].error,
        PatternError::Geometry {
            object: first_segment,
            error: GeomError::Degenerate {
                what: "zero_length"
            },
        }
    );
    assert_eq!(issues[0].severity, Severity::Error);
}

/// An internal contour with the role outline is left out alone, with a bad value on its role.
#[test]
fn an_internal_contour_with_the_outline_role_is_dropped_alone() {
    let (doc, piece, contour) = doc_with2(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "P");
        let contour =
            insert_internal_rect(tx, piece, dvec2(10.0, 10.0), dvec2(10.0, 10.0), "outline");
        (piece, contour)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).unwrap().internals.is_empty());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].object, contour);
    assert_eq!(
        issues[0].error,
        PatternError::BadValue {
            object: contour,
            param: "role"
        }
    );
    assert_eq!(issues[0].severity, Severity::Error);
}

/// A closed contour whose last segment ends away from the first start breaks at the last index.
#[test]
fn a_break_at_the_closing_segment_reports_the_last_index() {
    let (doc, piece, outline) = doc_with2(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let outline = outline_of(tx, piece);
        let last = segments_of(tx, outline)[3];
        let elsewhere = insert_point(tx, dvec2(-5.0, 5.0));
        tx.set(last, &pn("end"), Value::Ref(Some(elsewhere)))
            .unwrap();
        (piece, outline)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).is_none());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(
        issues[0].error,
        PatternError::BrokenChain {
            contour: outline,
            index: 3
        }
    );
}

/// A guide that cannot be read is an error owned by no piece; a readable guide is listed.
#[test]
fn an_unreadable_guide_is_an_issue_owned_by_no_piece() {
    let (mut doc, (piece, good, bad)) = doc_with(|tx| {
        let kinds = PatternKinds::new();
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let good = tx
            .insert(
                &kinds.guide,
                ParamValues::from([(pn("angle"), Value::rad(0.5))]),
            )
            .unwrap();
        let bad = tx.insert(&kinds.guide, ParamValues::new()).unwrap();
        (piece, good, bad)
    });
    corrupt(&mut doc, bad, "origin", Value::Bool(true));
    let g = PatternGeometry::build(&doc);
    assert_eq!(g.guides().len(), 1);
    assert_eq!(g.guides()[0].id, good);
    assert_close(g.guides()[0].angle, 0.5, 0.0);
    assert!(g.piece(piece).is_some());
    assert_eq!(g.issues().len(), 1);
    assert_eq!(g.issues()[0].object, bad);
    assert_eq!(
        g.issues()[0].error,
        PatternError::BadValue {
            object: bad,
            param: "origin"
        }
    );
    assert_eq!(g.issues()[0].severity, Severity::Error);
    assert_eq!(g.issues_for(piece).count(), 0);
}

/// A spline segment with one via point produces two curves; the next edge continues after them.
#[test]
fn a_spline_edge_covers_a_range_of_several_curves() {
    let (doc, piece, spline, via) = {
        let (doc, (piece, spline, via)) = doc_with(|tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
            let outline = outline_of(tx, piece);
            let spline = segments_of(tx, outline)[0];
            let via = insert_point(tx, dvec2(5.0, -4.0));
            tx.set(spline, &pn("shape"), Value::Choice("spline".to_owned()))
                .unwrap();
            tx.set(spline, &pn("via"), Value::RefList(vec![via]))
                .unwrap();
            (piece, spline, via)
        });
        (doc, piece, spline, via)
    };
    let g = PatternGeometry::build(&doc);
    assert!(g.issues().is_empty());
    let outline = &g.piece(piece).unwrap().outline;
    assert_eq!(outline.edges[0].curves, 0..2);
    assert_eq!(outline.edges[1].curves, 2..3);
    assert_eq!(g.edge(spline).unwrap().via, vec![via]);
    assert!(outline.edges[0].length > 10.0);
    assert_eq!(g.owner(via).unwrap().segment, Some(spline));
}

/// A point holding a value of the wrong type leaves its piece out with a bad value on that point.
#[test]
fn a_wrong_typed_value_is_a_bad_value() {
    let (mut doc, (piece, point)) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let outline = outline_of(tx, piece);
        (piece, first_vertex(tx, outline))
    });
    corrupt(&mut doc, point, "at", Value::Bool(true));
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(piece).is_none());
    let issues: Vec<_> = g.issues_for(piece).collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].object, piece);
    assert_eq!(
        issues[0].error,
        PatternError::BadValue {
            object: point,
            param: "at"
        }
    );
    assert_eq!(issues[0].severity, Severity::Error);
}

/// Sets the `locked` flag of `id`.
fn lock(tx: &mut Transaction<'_>, id: ObjectId) {
    tx.set(id, &pn("locked"), Value::Bool(true)).unwrap();
}

/// A lock on a point, a via point, a segment, a guide, a contour or a piece shows in `is_locked`;
/// a contour or piece lock covers what it owns; unlocked objects and unknown ids are not locked.
#[test]
fn is_locked_reads_each_kind_and_the_owner_chain() {
    let (doc, ids) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let outline = outline_of(tx, piece);
        let segments = segments_of(tx, outline);
        let via = insert_point(tx, dvec2(5.0, -4.0));
        tx.set(
            segments[0],
            &pn("shape"),
            Value::Choice("spline".to_owned()),
        )
        .unwrap();
        tx.set(segments[0], &pn("via"), Value::RefList(vec![via]))
            .unwrap();
        let vertex = first_vertex(tx, outline);
        let guide = tx
            .insert(
                &PatternKinds::new().guide,
                ParamValues::from([(pn("angle"), Value::rad(0.0))]),
            )
            .unwrap();
        lock(tx, vertex);
        lock(tx, via);
        lock(tx, segments[1]);
        lock(tx, guide);
        (piece, segments, vertex, via, guide)
    });
    let (piece, segments, vertex, via, guide) = ids;
    let g = PatternGeometry::build(&doc);
    assert!(g.issues().is_empty());
    let outline = &g.piece(piece).unwrap().outline;
    assert!(g.is_locked(vertex) && g.is_locked(via) && g.is_locked(guide));
    assert!(g.is_locked(segments[1]));
    assert!(!g.is_locked(segments[0]) && !g.is_locked(segments[2]));
    assert!(!g.is_locked(outline.vertices()[1]));
    assert!(!g.is_locked(outline.id) && !g.is_locked(piece));
    assert!(!g.is_locked(ObjectId::from_raw(9999).unwrap()));

    let (doc, (piece, contour)) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        let outline = outline_of(tx, piece);
        lock(tx, outline);
        (piece, outline)
    });
    let g = PatternGeometry::build(&doc);
    let outline = &g.piece(piece).unwrap().outline;
    assert!(g.is_locked(contour) && !g.is_locked(piece));
    assert!(outline.edges.iter().all(|e| g.is_locked(e.segment)));
    assert!(outline.vertices().into_iter().all(|v| g.is_locked(v)));

    let (doc, (piece, _)) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P");
        lock(tx, piece);
        (piece, ())
    });
    let g = PatternGeometry::build(&doc);
    let outline = &g.piece(piece).unwrap().outline;
    assert!(g.is_locked(piece) && g.is_locked(outline.id));
    assert!(outline.vertices().into_iter().all(|v| g.is_locked(v)));
}
