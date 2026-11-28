// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the commands that add points at crossings and convert points.

use seamwright_doc::pattern::{PatternError, SegmentShape};
use seamwright_doc::{ObjectId, Value};

use super::{bezier_piece_segment, contour_of, line_piece, segment_view};
use crate::builtin::pattern::fixtures::{
    assert_close, geometry, piece_200x100, points, run, snapshot,
};
use crate::{CommandError, Session};

/// The second vertex of the outline of `piece`, which lies between two segments.
fn second_vertex(session: &Session, piece: ObjectId) -> ObjectId {
    geometry(session).piece(piece).unwrap().outline.vertices()[1]
}

/// Converts `point` to the kind `to`.
fn convert(session: &mut Session, point: ObjectId, to: &str) -> Result<(), CommandError> {
    let params = [
        ("point", Value::Ref(Some(point))),
        ("to", Value::Choice(to.into())),
    ];
    run(session, "pattern.convert_point", &params)
}

/// A rectangle vertex becomes a curve point of one spline and back to a corner.
#[test]
fn a_corner_becomes_a_curve_point_and_back() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let (piece, _) = line_piece(&mut s);
    let vertex = second_vertex(&s, piece);
    convert(&mut s, vertex, "curve").unwrap();
    let outline = geometry(&s).piece(piece).unwrap().outline.clone();
    assert_eq!(outline.vertices().len(), 3);
    let splines: Vec<_> = outline
        .edges
        .iter()
        .filter(|edge| edge.shape == SegmentShape::Spline)
        .collect();
    assert_eq!(splines.len(), 1);
    assert_eq!(splines[0].via.len(), 3);

    convert(&mut s, vertex, "corner").unwrap();
    assert_eq!(
        geometry(&s).piece(piece).unwrap().outline.vertices().len(),
        4
    );
}

/// Smoothing a vertex turns both handles to one line and keeps their lengths.
#[test]
fn smoothing_aligns_both_handles() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let (piece, bottom) = line_piece(&mut s);
    let vertex = second_vertex(&s, piece);
    convert(&mut s, vertex, "smooth").unwrap();
    let contour = contour_of(&s, bottom);
    let incoming = segment_view(&s, contour.edges[0].segment).handle_end;
    let outgoing = segment_view(&s, contour.edges[1].segment).handle_start;
    assert!(outgoing.angle_to(-incoming).abs() < 1e-9);
    assert_close(incoming.length(), 100.0 / 3.0, 1e-9);
    assert_close(outgoing.length(), 50.0 / 3.0, 1e-9);
}

/// A vertex of a triangle cannot become a curve point.
#[test]
fn a_triangle_vertex_cannot_become_a_curve_point() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let triangle = points(&[(0.0, 0.0), (100.0, 0.0), (50.0, 80.0)]);
    run(&mut s, "pattern.create_polygon", &[("vertices", triangle)]).unwrap();
    let piece = s.active_document().unwrap().selection().primary().unwrap();
    let vertex = second_vertex(&s, piece);
    let before = snapshot(&s);
    assert_eq!(
        convert(&mut s, vertex, "curve").unwrap_err(),
        CommandError::Failed(PatternError::WouldDegenerate(vertex).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A via point converted to a corner splits its spline there; to another kind it changes nothing.
#[test]
fn a_via_point_becomes_a_corner_by_splitting() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let seg = super::spline_piece_segment(&mut s);
    let via = segment_view(&s, seg).via[0];
    let before = snapshot(&s);
    let steps = before.content();
    convert(&mut s, via, "smooth").unwrap();
    assert_eq!(snapshot(&s).content(), steps);
    let undo_len = |s: &Session| s.active_document().unwrap().editor().history().undo_len();
    let recorded = undo_len(&s);
    convert(&mut s, via, "corner").unwrap();
    assert_eq!(undo_len(&s), recorded + 1);
    let contour = contour_of(&s, seg);
    assert_eq!(contour.edges.len(), 5);
    assert_eq!(segment_view(&s, seg).via.len(), 0);
    assert_eq!(segment_view(&s, contour.edges[1].segment).via.len(), 1);
}

/// Two internal lines that cross each get a vertex at the crossing.
#[test]
fn intersections_add_points_on_both_segments() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let piece = piece_200x100(&mut s);
    for line in [
        [(50.0, 50.0), (150.0, 50.0)],
        [(100.0, 20.0), (100.0, 80.0)],
    ] {
        let params = [("vertices", points(&line)), ("closed", Value::Bool(false))];
        run(&mut s, "pattern.add_internal_polygon", &params).unwrap();
    }
    let internals = geometry(&s).piece(piece).unwrap().internals.clone();
    let first = internals[0].edges[0].segment;
    let second = internals[1].edges[0].segment;
    let params = [
        ("first", Value::Ref(Some(first))),
        ("second", Value::Ref(Some(second))),
    ];
    run(&mut s, "pattern.add_point_at_intersection", &params).unwrap();
    let after = geometry(&s).piece(piece).unwrap().internals.clone();
    assert_eq!(after[0].edges.len(), 2);
    assert_eq!(after[1].edges.len(), 2);
    assert_close(after[0].edges[0].length, 50.0, 1e-6);
    assert_close(after[1].edges[0].length, 30.0, 1e-6);

    assert_eq!(
        run(&mut s, "pattern.add_point_at_intersection", &params).unwrap_err(),
        CommandError::Failed(PatternError::NoIntersection.message())
    );
}

/// A Bezier turned into curve points keeps the tangents at both ends.
#[test]
fn curve_points_from_a_bezier_keep_its_end_tangents() {
    let mut s = crate::builtin::pattern::fixtures::pattern_session();
    let seg = bezier_piece_segment(&mut s);
    let before = segment_view(&s, seg);
    let params = [("segment", Value::Ref(Some(seg))), ("count", Value::Int(3))];
    run(&mut s, "pattern.curve_to_curve_points", &params).unwrap();
    let after = segment_view(&s, seg);
    assert_eq!(after.shape, SegmentShape::Spline);
    assert_eq!(after.via.len(), 3);
    assert_eq!(after.handle_start, before.handle_start);
    assert_eq!(after.handle_end, before.handle_end);
}
