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
