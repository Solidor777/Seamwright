// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the point editing commands: the shared fixtures, the run-undo-compare test over every
//! command and the refusal of locked targets.

use glam::dvec2;
use seamwright_doc::pattern::{ContourGeom, PatternError, SegmentView};
use seamwright_doc::{ObjectId, Value};

use crate::builtin::pattern::fixtures::{
    choices, geometry, lock, pattern_session, points, run, snapshot, undo,
};
use crate::{CommandError, Session};

mod convert;
mod handle;
mod spline_split;
mod split;

/// Creates a 100 mm by 50 mm rectangle piece and returns the piece and its bottom segment, a
/// 100 mm line from the lower-left corner.
pub(super) fn line_piece(session: &mut Session) -> (ObjectId, ObjectId) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    run(session, "pattern.create_rectangle", &size).unwrap();
    let piece = selected_piece(session);
    (piece, first_segment(session, piece))
}

/// The primary selection of the active document, which a creation command leaves on its piece.
fn selected_piece(session: &Session) -> ObjectId {
    session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap()
}

/// The first segment of the outline of `piece`.
fn first_segment(session: &Session, piece: ObjectId) -> ObjectId {
    geometry(session).piece(piece).unwrap().outline.edges[0].segment
}

/// Creates a closed piece from the polygon vertices `vertices`, their `kinds` and their out-handles
/// and returns the first segment of its outline.
fn polygon_piece(
    session: &mut Session,
    vertices: &[(f64, f64)],
    kinds: &[&str],
    handles: &[(f64, f64)],
) -> ObjectId {
    let params = [
        ("vertices", points(vertices)),
        ("kinds", choices(kinds)),
        ("handles", points(handles)),
    ];
    run(session, "pattern.create_polygon", &params).unwrap();
    let piece = selected_piece(session);
    first_segment(session, piece)
}

/// Creates a piece whose first segment is a cubic Bezier from (0, 0) to (100, 0) that bulges above
/// the x axis, and returns that segment.
pub(super) fn bezier_piece_segment(session: &mut Session) -> ObjectId {
    let vertices = [(0.0, 0.0), (100.0, 0.0), (100.0, -50.0), (0.0, -50.0)];
    let kinds = ["bezier", "bezier", "corner", "corner"];
    let handles = [(20.0, 40.0), (20.0, -40.0), (0.0, 0.0), (0.0, 0.0)];
    polygon_piece(session, &vertices, &kinds, &handles)
}

/// The curve points of a gentle spline from (0, 0) to (100, 0), in millimetres.
pub(super) const GENTLE: [(f64, f64); 2] = [(30.0, 5.0), (70.0, 5.0)];

/// The curve points of a medium spline from (0, 0) to (100, 0), in millimetres.
pub(super) const MEDIUM: [(f64, f64); 2] = [(30.0, 40.0), (70.0, 40.0)];

/// The curve points of a tight spline from (0, 0) to (100, 0), in millimetres.
pub(super) const TIGHT: [(f64, f64); 5] = [
    (20.0, 30.0),
    (35.0, -25.0),
    (50.0, 30.0),
    (65.0, -25.0),
    (80.0, 30.0),
];

/// Creates a closed piece whose first segment is the spline from (0, 0) to (100, 0) through the
/// curve points `vias`, and returns that segment.
pub(super) fn spline_piece(session: &mut Session, vias: &[(f64, f64)]) -> ObjectId {
    let mut vertices = vec![(0.0, 0.0)];
    vertices.extend_from_slice(vias);
    vertices.extend([(100.0, 0.0), (100.0, -50.0), (0.0, -50.0)]);
    let mut kinds = vec!["corner"];
    kinds.extend(vias.iter().map(|_| "curve"));
    kinds.extend(["corner", "corner", "corner"]);
    polygon_piece(session, &vertices, &kinds, &[])
}

/// Creates a closed piece whose first segment is the medium spline and returns that segment.
pub(super) fn spline_piece_segment(session: &mut Session) -> ObjectId {
    spline_piece(session, &MEDIUM)
}

/// The lengths in millimetres of the outline segments of `piece`, in order.
pub(super) fn edge_lengths(session: &Session, piece: ObjectId) -> Vec<f64> {
    let geometry = geometry(session);
    let outline = &geometry.piece(piece).unwrap().outline;
    outline.edges.iter().map(|edge| edge.length).collect()
}

/// The geometry of the contour that owns `segment`.
pub(super) fn contour_of(session: &Session, segment: ObjectId) -> ContourGeom {
    let geometry = geometry(session);
    let contour = geometry.owner(segment).unwrap().contour.unwrap();
    geometry.contour(contour).unwrap().clone()
}

/// The typed values of the segment `segment`.
pub(super) fn segment_view(session: &Session, segment: ObjectId) -> SegmentView {
    let open = session.active_document().unwrap();
    SegmentView::read(open.editor().document().object(segment).unwrap()).unwrap()
}

/// Runs each command on a fresh document, undoes it and compares the content with the original.
#[test]
fn every_point_command_runs_undoes_and_compares() {
    type Setup = fn(&mut Session) -> Vec<(&'static str, Value)>;
    let cases: Vec<(&str, Setup)> = vec![
        ("pattern.add_point", |s| {
            let (_, seg) = line_piece(s);
            vec![
                ("segment", Value::Ref(Some(seg))),
                ("distance", Value::mm(30.0)),
            ]
        }),
        ("pattern.split_segment", |s| {
            let (_, seg) = line_piece(s);
            vec![("segment", Value::Ref(Some(seg)))]
        }),
        ("pattern.add_curve_point", |s| {
            let (_, seg) = line_piece(s);
            vec![
                ("segment", Value::Ref(Some(seg))),
                ("at", Value::Point(dvec2(50.0, 5.0))),
            ]
        }),
        ("pattern.straighten_segment", |s| {
            vec![("segment", Value::Ref(Some(spline_piece_segment(s))))]
        }),
        ("pattern.curve_to_curve_points", |s| {
            vec![("segment", Value::Ref(Some(bezier_piece_segment(s))))]
        }),
        ("pattern.set_handle", |s| {
            vec![
                ("segment", Value::Ref(Some(bezier_piece_segment(s)))),
                ("end", Value::Choice("start".to_owned())),
                ("offset", Value::Point(dvec2(0.0, 30.0))),
            ]
        }),
    ];
    for (id, setup) in cases {
        let mut s = pattern_session();
        let params = setup(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

/// Every command that edits a segment refuses a locked segment and changes nothing.
#[test]
fn locked_targets_refuse_every_point_command() {
    let cases: [(&str, Vec<(&str, Value)>); 6] = [
        ("pattern.add_point", vec![("distance", Value::mm(30.0))]),
        ("pattern.split_segment", vec![]),
        (
            "pattern.add_curve_point",
            vec![("at", Value::Point(dvec2(50.0, 5.0)))],
        ),
        ("pattern.straighten_segment", vec![]),
        ("pattern.curve_to_curve_points", vec![]),
        (
            "pattern.set_handle",
            vec![
                ("end", Value::Choice("start".to_owned())),
                ("offset", Value::Point(dvec2(0.0, 30.0))),
            ],
        ),
    ];
    for (id, extra) in cases {
        let mut s = pattern_session();
        let seg = if id == "pattern.straighten_segment" {
            spline_piece_segment(&mut s)
        } else if id == "pattern.curve_to_curve_points" || id == "pattern.set_handle" {
            bezier_piece_segment(&mut s)
        } else {
            line_piece(&mut s).1
        };
        lock(&mut s, seg);
        let before = snapshot(&s);
        let mut params = vec![("segment", Value::Ref(Some(seg)))];
        params.extend(extra);
        let refused = run(&mut s, id, &params).unwrap_err();
        let expected = CommandError::Failed(PatternError::Locked(seg).message());
        assert_eq!(refused, expected, "{id}");
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}
