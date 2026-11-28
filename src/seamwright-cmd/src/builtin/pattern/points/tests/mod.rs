// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the point editing commands: the shared fixtures, the run-undo-compare test over every
//! command and the refusal of locked targets.

use glam::dvec2;
use seamwright_doc::pattern::{ContourGeom, PatternError};
use seamwright_doc::{ObjectId, Value};

use crate::builtin::pattern::fixtures::{
    GENTLE, MEDIUM, TIGHT, bezier_piece_segment, geometry, lock, pattern_session, run,
    segment_view, selected_piece, snapshot, spline_piece, spline_piece_segment, undo,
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

/// The first segment of the outline of `piece`.
fn first_segment(session: &Session, piece: ObjectId) -> ObjectId {
    geometry(session).piece(piece).unwrap().outline.edges[0].segment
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
