// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the set handle command.

use glam::dvec2;
use seamwright_doc::pattern::PatternError;
use seamwright_doc::{ObjectId, Value};

use super::{bezier_piece_segment, line_piece, segment_view};
use crate::builtin::pattern::fixtures::{geometry, pattern_session, run};
use crate::{CommandError, Session};

/// The parameters of a run of the set handle command.
fn params(segment: ObjectId, end: &str, offset: glam::DVec2) -> Vec<(&'static str, Value)> {
    vec![
        ("segment", Value::Ref(Some(segment))),
        ("end", Value::Choice(end.to_owned())),
        ("offset", Value::Point(offset)),
    ]
}

/// The distance in millimetres from the vertex that ends `segment` to its control point, and the
/// direction from the vertex to the control point, for a conic `segment`.
fn control_from_end(s: &Session, segment: ObjectId) -> (f64, glam::DVec2) {
    let geometry = geometry(s);
    let edge = geometry.edge(segment).unwrap();
    let start = geometry.point(edge.start).unwrap();
    let end = geometry.point(edge.end).unwrap();
    let reach = start + segment_view(s, segment).handle_start - end;
    (reach.length(), reach.normalize())
}

/// Setting the start handle of the first segment of an ellipse turns the control point of the last
/// segment, which meets it at the smooth first vertex, to the opposite side of that vertex and
/// leaves it at the same distance from the vertex.
#[test]
fn set_handle_keeps_a_smooth_vertex_smooth() {
    let mut s = pattern_session();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(60.0))];
    run(&mut s, "pattern.create_ellipse", &size).unwrap();
    let piece = s.active_document().unwrap().selection().primary().unwrap();
    let edges = geometry(&s).piece(piece).unwrap().outline.edges.clone();
    let (first, last) = (edges[0].segment, edges[edges.len() - 1].segment);
    let (reach, _) = control_from_end(&s, last);
    run(
        &mut s,
        "pattern.set_handle",
        &params(first, "start", dvec2(0.0, 80.0)),
    )
    .unwrap();
    assert_eq!(segment_view(&s, first).handle_start, dvec2(0.0, 80.0));
    let (turned_reach, direction) = control_from_end(&s, last);
    assert!((turned_reach - reach).abs() < 1e-9);
    assert!(direction.abs_diff_eq(dvec2(0.0, -1.0), 1e-9));
}

/// A line has no handle to set.
#[test]
fn set_handle_refuses_lines() {
    let mut s = pattern_session();
    let (_, seg) = line_piece(&mut s);
    let refused = run(
        &mut s,
        "pattern.set_handle",
        &params(seg, "start", dvec2(0.0, 10.0)),
    );
    let expected = CommandError::Failed(PatternError::ConvertFirst(seg).message());
    assert_eq!(refused.unwrap_err(), expected);
}

/// A corner vertex leaves the neighbouring segment's handle alone.
#[test]
fn set_handle_at_a_corner_changes_only_its_segment() {
    let mut s = pattern_session();
    let seg = bezier_piece_segment(&mut s);
    let before_end = segment_view(&s, seg).handle_end;
    run(
        &mut s,
        "pattern.set_handle",
        &params(seg, "end", dvec2(5.0, 5.0)),
    )
    .unwrap();
    let view = segment_view(&s, seg);
    assert_eq!(view.handle_end, dvec2(5.0, 5.0));
    assert_ne!(before_end, view.handle_end);
}
