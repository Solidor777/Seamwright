// SPDX-License-Identifier: GPL-3.0-only
use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{PatternGeometry, SideGeom, nearest_place};
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{ObjectId, Value, native};

use super::{CMD_MOVE_SEAM_END, CMD_REVERSE_SEAM, CMD_SEW};
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, geometry, pattern_session, polygon, rect, run, selected,
    set_selected, snapshot, undo, undo_len, vertex,
};
use crate::builtin::{CMD_DELETE, CMD_SET_PARAM};
use crate::{CommandError, CommandId, Session};

/// The side of a whole edge of `piece`, walked forward or backward.
fn edge_side(session: &Session, piece: ObjectId, index: usize, forward: bool) -> [Value; 6] {
    let geometry = geometry(session);
    let contour = &geometry.piece(piece).unwrap().outline;
    let segment = Value::Ref(Some(contour.edges[index].segment));
    let (from, to) = if forward { (0.0, 1.0) } else { (1.0, 0.0) };
    [
        Value::Ref(Some(contour.id)),
        segment.clone(),
        segment,
        Value::number(from),
        Value::number(to),
        Value::Bool(forward),
    ]
}

/// Runs the sew command on two sides.
fn sew_sides(session: &mut Session, a: [Value; 6], b: [Value; 6]) -> Result<(), CommandError> {
    let names = ["contour", "from", "to", "from_at", "to_at", "forward"];
    let params: Vec<(String, Value)> = [("a", a), ("b", b)]
        .into_iter()
        .flat_map(|(side, values)| {
            names
                .iter()
                .zip(values)
                .map(move |(name, value)| (format!("{name}_{side}"), value))
        })
        .collect();
    let params: Vec<(&str, Value)> = params
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    run(session, CMD_SEW, &params)
}

/// Two 100 mm by 50 mm rectangles.
fn two_rectangles(session: &mut Session) -> (ObjectId, ObjectId) {
    let a = rect(session, DVec2::ZERO, dvec2(100.0, 50.0));
    let b = rect(session, dvec2(200.0, 0.0), dvec2(100.0, 50.0));
    (a, b)
}

/// Sews the right edge of the first piece to the left edge of the second, both walked upward.
fn sew_edges(session: &mut Session, a: ObjectId, b: ObjectId) -> ObjectId {
    let (first, second) = (
        edge_side(session, a, 1, true),
        edge_side(session, b, 3, false),
    );
    sew_sides(session, first, second).unwrap();
    selected(session)[0]
}

/// A session with two rectangles sewn at one edge.
fn sewn() -> (Session, ObjectId, ObjectId, ObjectId) {
    let mut session = pattern_session();
    let (a, b) = two_rectangles(&mut session);
    let seam = sew_edges(&mut session, a, b);
    (session, a, b, seam)
}

/// The seams of the active document.
fn seams(session: &Session) -> Vec<(ObjectId, SeamView)> {
    let document = session.active_document().unwrap().editor().document();
    document
        .objects_of_kind(&SewingKinds::new().seam)
        .map(|object| (object.id(), SeamView::read(object).unwrap()))
        .collect()
}

/// The view of the one seam.
fn only_seam(session: &Session) -> SeamView {
    let found = seams(session);
    assert_eq!(found.len(), 1);
    found[0].1.clone()
}

/// The length, start and end of a side.
fn measured(geometry: &PatternGeometry, seam: &SeamView, side: usize) -> (f64, DVec2, DVec2) {
    let side = SideGeom::read(geometry, &seam.sides[side]).unwrap();
    (side.length_mm(), side.at(0.0).point, side.at(1.0).point)
}

/// Asserts that two measured sides are the same stretch, to 1e-6 mm.
fn assert_same(actual: (f64, DVec2, DVec2), expected: (f64, DVec2, DVec2)) {
    assert_close(actual.0, expected.0, 1e-6);
    assert_point_close(actual.1, expected.1, 1e-6);
    assert_point_close(actual.2, expected.2, 1e-6);
}

/// Sets one stored value of an object.
fn set(session: &mut Session, object: ObjectId, param: &str, value: Value) {
    let params = [
        ("objects", Value::RefList(vec![object])),
        ("param", Value::Text(param.to_owned())),
        ("value", value),
    ];
    run(session, CMD_SET_PARAM, &params).unwrap();
}

/// Gives the seam the record of a finished sewing phase.
fn record(session: &mut Session, seam: ObjectId) {
    set(session, seam, "sewn", Value::Bool(true));
    let pull = Value::Number {
        value: 2.0,
        unit: seamwright_doc::Unit::Newton,
    };
    set(session, seam, "pulls", Value::List(vec![pull]));
}

/// Deletes the listed objects.
fn delete(session: &mut Session, objects: &[ObjectId]) -> Result<(), CommandError> {
    let params = [("objects", Value::RefList(objects.to_vec()))];
    run(session, CMD_DELETE, &params)
}

/// The key of the message a run failed with.
fn refusal(result: Result<(), CommandError>) -> String {
    match result {
        Err(CommandError::Failed(message)) => message.key().to_string(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn sewing_makes_one_seam_and_undo_removes_it() {
    let mut session = pattern_session();
    let (a, b) = two_rectangles(&mut session);
    let steps = undo_len(&session);
    let seam = sew_edges(&mut session, a, b);
    assert_eq!(undo_len(&session), steps + 1);
    assert_eq!(selected(&session), vec![seam]);
    let view = only_seam(&session);
    assert_eq!(view.lengths_mm(&geometry(&session)), Some([50.0, 50.0]));

    let document = snapshot(&session);
    let catalog = session.registry().catalog().clone();
    let bytes = native::write(&document, None, None, &catalog).unwrap();
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert_eq!(loaded.document.content(), document.content());

    undo(&mut session);
    assert!(seams(&session).is_empty());
}

#[test]
fn sewing_refuses_a_side_with_no_length_and_overlapping_sides() {
    let mut session = pattern_session();
    let (a, b) = two_rectangles(&mut session);
    let before = snapshot(&session);
    let whole = edge_side(&session, a, 1, true);
    let other = edge_side(&session, b, 3, false);
    let mut empty = whole.clone();
    empty[4] = Value::number(0.0);
    let result = sew_sides(&mut session, empty, other);
    assert_eq!(refusal(result), "sewing.no_length");
    let result = sew_sides(&mut session, whole.clone(), whole);
    assert_eq!(refusal(result), "sewing.overlap");
    assert_eq!(snapshot(&session).content(), before.content());
}

#[test]
fn a_split_of_a_sewn_edge_leaves_the_seam_where_it_was() {
    let (mut session, _, _, _) = sewn();
    let old = measured(&geometry(&session), &only_seam(&session), 0);
    let segment = only_seam(&session).sides[0].from.segment;
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("distance", Value::mm(15.0)),
    ];
    run(&mut session, "pattern.add_point", &params).unwrap();
    let view = only_seam(&session);
    assert_ne!(view.sides[0].to.segment, segment);
    assert_same(measured(&geometry(&session), &view, 0), old);
}

#[test]
fn a_side_round_a_whole_outline_stays_round_it() {
    let mut session = pattern_session();
    let (a, b) = two_rectangles(&mut session);
    let round = |session: &Session, piece| {
        let mut side = edge_side(session, piece, 0, true);
        let last = edge_side(session, piece, 3, true);
        side[2] = last[2].clone();
        side
    };
    let (first, second) = (round(&session, a), round(&session, b));
    sew_sides(&mut session, first, second).unwrap();
    let segment = only_seam(&session).sides[0].from.segment;
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("distance", Value::mm(30.0)),
    ];
    run(&mut session, "pattern.add_point", &params).unwrap();
    let geometry = geometry(&session);
    let view = only_seam(&session);
    assert_close(measured(&geometry, &view, 0).0, 300.0, 1e-6);
    let edges = &geometry.contour(view.sides[0].contour).unwrap().edges;
    assert_eq!(view.sides[0].from.segment, edges[0].segment);
    assert_eq!(view.sides[0].to.segment, edges.last().unwrap().segment);
}

#[test]
fn a_deleted_corner_moves_an_end_to_the_nearest_place() {
    let (mut session, a, _, _) = sewn();
    let old = measured(&geometry(&session), &only_seam(&session), 0);
    let corner = geometry(&session).piece(a).unwrap().outline.edges[1].end;
    delete(&mut session, &[corner]).unwrap();
    let geometry = geometry(&session);
    let view = only_seam(&session);
    let contour = geometry.contour(view.sides[0].contour).unwrap();
    let (place, _) = nearest_place(contour, old.2);
    assert_eq!(view.sides[0].to.segment, place.segment);
    assert_close(view.sides[0].to.fraction, place.fraction, 1e-9);
    assert_point_close(measured(&geometry, &view, 0).1, old.1, 1e-6);
}

/// The first and last edge of a side that runs forward along the outline of the first piece.
type Edges = (usize, usize);

/// A delete of vertices of a sewn outline, and what is left of the seam.
struct Deletion {
    /// The corners of the first piece's outline, millimetres.
    corners: &'static [(f64, f64)],
    /// The edges of the first side.
    first: Edges,
    /// The edges of the second side; [`None`] for the left edge of a rectangle beside the piece.
    second: Option<Edges>,
    /// The vertices that are deleted in one run.
    deleted: &'static [usize],
    /// The start and end of each side on the first piece, millimetres; empty when the seam is
    /// removed.
    left: &'static [[(f64, f64); 2]],
}

#[test]
fn a_deleted_point_moves_its_ends_to_the_edges_that_replace_it() {
    const SPIKE: &[(f64, f64)] = &[
        (0.0, 0.0),
        (100.0, 0.0),
        (60.0, 20.0),
        (60.0, 60.0),
        (0.0, 60.0),
    ];
    const WEDGE: &[(f64, f64)] = &[
        (0.0, 0.0),
        (200.0, 0.0),
        (200.0, 30.0),
        (50.0, 10.0),
        (0.0, 20.0),
    ];
    const DART: &[(f64, f64)] = &[
        (0.0, 0.0),
        (200.0, 0.0),
        (200.0, 400.0),
        (110.0, 400.0),
        (90.0, 250.0),
        (70.0, 400.0),
        (0.0, 400.0),
    ];
    const ZIGZAG: &[(f64, f64)] = &[
        (0.0, 0.0),
        (200.0, 0.0),
        (200.0, 100.0),
        (60.0, 90.0),
        (140.0, 80.0),
        (0.0, 100.0),
    ];
    let cases = [
        // The deleted point is nearer to an edge that stays than to the one that replaces it.
        Deletion {
            corners: SPIKE,
            first: (1, 1),
            second: None,
            deleted: &[2],
            left: &[[(100.0, 0.0), (1020.0 / 13.0, 420.0 / 13.0)]],
        },
        Deletion {
            corners: WEDGE,
            first: (3, 3),
            second: None,
            deleted: &[3],
            left: &[[(19800.0 / 401.0, 9010.0 / 401.0), (0.0, 20.0)]],
        },
        // The two legs of a dart.
        Deletion {
            corners: DART,
            first: (3, 3),
            second: Some((4, 4)),
            deleted: &[4],
            left: &[
                [(110.0, 400.0), (90.0, 400.0)],
                [(90.0, 400.0), (70.0, 400.0)],
            ],
        },
        // A stretch across the dart, with both ends on edges that stay.
        Deletion {
            corners: DART,
            first: (2, 5),
            second: None,
            deleted: &[4],
            left: &[[(200.0, 400.0), (0.0, 400.0)]],
        },
        // The edge that replaces the three runs against the sewn one, so its ends pass each other.
        Deletion {
            corners: ZIGZAG,
            first: (3, 3),
            second: None,
            deleted: &[3, 4],
            left: &[],
        },
    ];
    for (number, case) in cases.iter().enumerate() {
        let mut session = pattern_session();
        let a = polygon(&mut session, case.corners);
        let b = rect(&mut session, dvec2(300.0, 0.0), dvec2(100.0, 50.0));
        let side = |session: &Session, (first, last): Edges| {
            let mut side = edge_side(session, a, first, true);
            side[2] = edge_side(session, a, last, true)[2].clone();
            side
        };
        let first = side(&session, case.first);
        let second = match case.second {
            Some(edges) => side(&session, edges),
            None => edge_side(&session, b, 3, false),
        };
        sew_sides(&mut session, first, second).unwrap();
        let before = snapshot(&session);
        let points: Vec<ObjectId> = case
            .deleted
            .iter()
            .map(|&index| vertex(&session, a, index))
            .collect();
        delete(&mut session, &points).unwrap();
        if case.left.is_empty() {
            assert!(seams(&session).is_empty(), "case {number}");
            undo(&mut session);
            assert_eq!(snapshot(&session).content(), before.content());
            continue;
        }
        let geometry = geometry(&session);
        assert_eq!(seams(&session).len(), 1, "case {number}");
        let view = only_seam(&session);
        for (index, ends) in case.left.iter().enumerate() {
            let (_, start, end) = measured(&geometry, &view, index);
            let [from, to] = ends.map(|(x, y)| dvec2(x, y));
            assert!(
                start.distance(from) < 1e-6 && end.distance(to) < 1e-6,
                "case {number}, side {index}: {start} to {end}"
            );
        }
    }
}

#[test]
fn a_lengthened_edge_stays_sewn_whole() {
    let (mut session, a, _, _) = sewn();
    let old = only_seam(&session);
    let corner = geometry(&session).piece(a).unwrap().outline.edges[1].end;
    let params = [
        ("objects", Value::RefList(vec![corner])),
        ("delta", Value::Point(dvec2(0.0, 20.0))),
    ];
    run(&mut session, "pattern.move", &params).unwrap();
    let view = only_seam(&session);
    assert_eq!(view, old);
    assert_close(measured(&geometry(&session), &view, 0).0, 70.0, 1e-6);
}

#[test]
fn removing_a_piece_removes_its_seam_in_the_same_step() {
    let (mut session, _, b, seam) = sewn();
    let before = snapshot(&session);
    delete(&mut session, &[b]).unwrap();
    assert!(seams(&session).is_empty());
    undo(&mut session);
    assert_eq!(snapshot(&session).content(), before.content());
    assert_eq!(seams(&session)[0].0, seam);
}

#[test]
fn reverse_swaps_which_ends_meet() {
    let (mut session, _, _, seam) = sewn();
    record(&mut session, seam);
    let geometry = geometry(&session);
    let old = only_seam(&session);
    set_selected(&mut session, &[seam]);
    run(&mut session, CMD_REVERSE_SEAM, &[]).unwrap();
    let new = only_seam(&session);
    assert_eq!(new.sides[0], old.sides[0]);
    let (length, start, end) = measured(&geometry, &old, 1);
    assert_same(measured(&geometry, &new, 1), (length, end, start));
    assert!(!new.sewn);
    assert!(new.pulls_n.is_empty());
}

#[test]
fn moving_an_end_sets_it_and_clears_the_record() {
    let (mut session, a, _, seam) = sewn();
    record(&mut session, seam);
    let segment = only_seam(&session).sides[0].to.segment;
    let params = |at: f64| {
        [
            ("seam", Value::Ref(Some(seam))),
            ("side", Value::Int(0)),
            ("end", Value::Choice("to".to_owned())),
            ("segment", Value::Ref(Some(segment))),
            ("at", Value::number(at)),
        ]
    };
    run(&mut session, CMD_MOVE_SEAM_END, &params(0.5)).unwrap();
    let view = only_seam(&session);
    assert_eq!(view.sides[0].to.fraction, 0.5);
    assert!(!view.sewn);
    assert!(view.pulls_n.is_empty());
    let result = run(&mut session, CMD_MOVE_SEAM_END, &params(0.0));
    assert_eq!(refusal(result), "sewing.no_length");

    let across = edge_side(&session, a, 0, true);
    let opposite = edge_side(&session, a, 2, true);
    let Value::Ref(Some(top)) = opposite[1] else {
        panic!("a side names its segment");
    };
    sew_sides(&mut session, across, opposite).unwrap();
    let second = selected(&session)[0];
    let params = [
        ("seam", Value::Ref(Some(second))),
        ("side", Value::Int(0)),
        ("end", Value::Choice("to".to_owned())),
        ("segment", Value::Ref(Some(top))),
        ("at", Value::number(0.5)),
    ];
    let result = run(&mut session, CMD_MOVE_SEAM_END, &params);
    assert_eq!(refusal(result), "sewing.overlap");
}

#[test]
fn a_locked_seam_refuses_reverse_move_and_delete() {
    let (mut session, a, b, seam) = sewn();
    set(&mut session, seam, "locked", Value::Bool(true));
    let bottom = (
        edge_side(&session, a, 0, true),
        edge_side(&session, b, 0, true),
    );
    sew_sides(&mut session, bottom.0, bottom.1).unwrap();
    let open = selected(&session)[0];
    let before = snapshot(&session);

    set_selected(&mut session, &[seam]);
    let id = CommandId::parse(CMD_REVERSE_SEAM).unwrap();
    let reason = session.disabled_reason(&id).unwrap();
    assert_eq!(reason.key().to_string(), "sewing.locked");
    assert!(run(&mut session, CMD_REVERSE_SEAM, &[]).is_err());
    set_selected(&mut session, &[seam, open]);
    let result = run(&mut session, CMD_REVERSE_SEAM, &[]);
    assert_eq!(refusal(result), "sewing.locked");

    let segment = seams(&session)[0].1.sides[0].to.segment;
    let params = [
        ("seam", Value::Ref(Some(seam))),
        ("side", Value::Int(0)),
        ("end", Value::Choice("to".to_owned())),
        ("segment", Value::Ref(Some(segment))),
        ("at", Value::number(0.5)),
    ];
    let result = run(&mut session, CMD_MOVE_SEAM_END, &params);
    assert_eq!(refusal(result), "sewing.locked");
    assert_eq!(refusal(delete(&mut session, &[seam])), "sewing.locked");
    assert_eq!(snapshot(&session).content(), before.content());
}

/// The place of each end of each side of `seam`, as the edge's position in its outline and the
/// share of it, with the walk's direction.
fn places(geometry: &PatternGeometry, seam: &SeamView) -> Vec<(usize, f64, usize, f64, bool)> {
    seam.sides
        .iter()
        .map(|side| {
            let edges = &geometry.contour(side.contour).unwrap().edges;
            let index = |segment| edges.iter().position(|e| e.segment == segment).unwrap();
            (
                index(side.from.segment),
                side.from.fraction,
                index(side.to.segment),
                side.to.fraction,
                side.forward,
            )
        })
        .collect()
}

#[test]
fn a_copy_of_both_pieces_copies_the_seam() {
    for command in ["pattern.paste", "pattern.mirror_paste"] {
        let (mut session, a, b, seam) = sewn();
        record(&mut session, seam);
        set_selected(&mut session, &[a, b]);
        run(&mut session, "pattern.copy", &[]).unwrap();
        run(&mut session, command, &[]).unwrap();

        let pieces = selected(&session);
        assert_eq!(pieces.len(), 2, "{command}");
        let geometry = geometry(&session);
        assert!(pieces.iter().all(|&id| geometry.piece(id).is_some()));
        let found = seams(&session);
        assert_eq!(found.len(), 2, "{command}");
        let pasted = &found[1].1;
        let owners: Vec<ObjectId> = pasted
            .sides
            .iter()
            .map(|side| geometry.owner(side.contour).unwrap().piece)
            .collect();
        assert_eq!(owners, pieces, "{command}");
        assert_eq!(places(&geometry, pasted), places(&geometry, &found[0].1));
        assert!(!pasted.sewn);
        assert!(pasted.pulls_n.is_empty());
    }
}

#[test]
fn a_copy_of_one_piece_copies_no_seam() {
    let (mut session, a, _, _) = sewn();
    set_selected(&mut session, &[a]);
    run(&mut session, "pattern.copy", &[]).unwrap();
    run(&mut session, "pattern.paste", &[]).unwrap();
    assert_eq!(seams(&session).len(), 1);
}
