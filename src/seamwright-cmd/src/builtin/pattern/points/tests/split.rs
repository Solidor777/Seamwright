// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the splitting commands: add point, split segment, curve points and straightening.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::{PatternError, SegmentShape};

use super::{
    bezier_piece_segment, contour_of, edge_lengths, line_piece, segment_view, spline_piece_segment,
};
use crate::CommandError;
use crate::builtin::pattern::fixtures::{assert_close, pattern_session, run, snapshot};

/// A point added at a distance splits a line into two lines of the stated lengths.
#[test]
fn adding_a_point_splits_a_line_exactly() {
    let mut s = pattern_session();
    let (piece, seg) = line_piece(&mut s);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    assert_eq!(edge_lengths(&s, piece), vec![30.0, 70.0, 50.0, 100.0, 50.0]);
}

/// A point added from the end measures from the end of the segment.
#[test]
fn adding_a_point_from_the_end_measures_from_the_end() {
    let mut s = pattern_session();
    let (piece, seg) = line_piece(&mut s);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(30.0)),
        ("from", Value::Choice("end".into())),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    assert_eq!(edge_lengths(&s, piece)[..2], [70.0, 30.0]);
}

/// A Bezier split in two keeps its shape and length.
#[test]
fn splitting_a_bezier_keeps_its_shape_and_length() {
    let mut s = pattern_session();
    let seg = bezier_piece_segment(&mut s);
    let before = contour_of(&s, seg).path.clone();
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(40.0)),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    let after = contour_of(&s, seg).path.clone();
    assert_close(after.length(), before.length(), 1e-6);
    for p in before.flatten(0.01) {
        assert!(after.closest(p).distance < 1e-6);
    }
}

/// Each split mode places its cuts where the mode says.
#[test]
fn split_modes_place_points_where_stated() {
    let choice = |id: &str| Value::Choice(id.into());
    let cases = [
        (
            "at_ratio",
            vec![("ratio", Value::number(0.25))],
            vec![25.0, 75.0],
        ),
        (
            "at_length",
            vec![("length", Value::mm(30.0)), ("from", choice("centre"))],
            vec![35.0, 30.0, 35.0],
        ),
        (
            "every_length",
            vec![("length", Value::mm(30.0)), ("count", Value::Int(3))],
            vec![30.0, 30.0, 30.0, 10.0],
        ),
        (
            "every_length",
            vec![
                ("length", Value::mm(30.0)),
                ("count", Value::Int(3)),
                ("from", choice("end")),
            ],
            vec![10.0, 30.0, 30.0, 30.0],
        ),
        (
            "every_length",
            vec![
                ("length", Value::mm(30.0)),
                ("count", Value::Int(2)),
                ("from", choice("centre")),
            ],
            vec![20.0, 30.0, 30.0, 20.0],
        ),
        (
            "equal_parts",
            vec![("count", Value::Int(4))],
            vec![25.0, 25.0, 25.0, 25.0],
        ),
    ];
    for (mode, extra, want) in cases {
        let mut s = pattern_session();
        let (piece, seg) = line_piece(&mut s);
        let mut params = vec![("segment", Value::Ref(Some(seg))), ("mode", choice(mode))];
        params.extend(extra);
        run(&mut s, "pattern.split_segment", &params).unwrap();
        let lens = edge_lengths(&s, piece);
        assert_eq!(lens.len(), want.len() + 3, "{mode}");
        for (got, w) in lens.iter().zip(&want) {
            assert_close(*got, *w, 1e-9);
        }
    }
}

/// A spline split at half its length stays within 0.9 mm of the original curve: the tangents at the
/// via points next to the cut come from the new neighbours.
#[test]
fn a_split_spline_at_half_its_length_stays_within_nine_tenths_of_a_millimetre() {
    let mut s = pattern_session();
    let seg = spline_piece_segment(&mut s);
    let before = contour_of(&s, seg).path.clone();
    let half = contour_of(&s, seg).edges[0].length / 2.0;
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(half)),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    let after = contour_of(&s, seg).path.clone();
    for p in before.flatten(0.01) {
        assert!(after.closest(p).distance < 0.9);
    }
}

/// A spline split near its start keeps the vias that lie after the cut in the second part.
#[test]
fn a_spline_split_shares_its_via_points_between_the_parts() {
    let mut s = pattern_session();
    let seg = spline_piece_segment(&mut s);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(10.0)),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    let contour = contour_of(&s, seg);
    let first = segment_view(&s, contour.edges[0].segment);
    let second = segment_view(&s, contour.edges[1].segment);
    assert_eq!((first.via.len(), second.via.len()), (0, 2));
    assert_eq!(first.shape, SegmentShape::Spline);
    assert_eq!(second.shape, SegmentShape::Spline);
}

/// A split outside the segment and a curve point on a Bezier are refused.
#[test]
fn out_of_range_splits_and_bezier_curve_points_are_refused() {
    let mut s = pattern_session();
    let (_, seg) = line_piece(&mut s);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(100.0)),
    ];
    assert!(matches!(
        run(&mut s, "pattern.add_point", &params),
        Err(CommandError::Failed(m)) if m.key().local() == "error_out_of_range"
    ));
    let b = bezier_piece_segment(&mut s);
    let params = [
        ("segment", Value::Ref(Some(b))),
        ("at", Value::Point(dvec2(10.0, 10.0))),
    ];
    assert_eq!(
        run(&mut s, "pattern.add_curve_point", &params).unwrap_err(),
        CommandError::Failed(PatternError::ConvertFirst(b).message())
    );
}

/// A curve point on a line makes it a spline through the closest point, and one on a spline
/// lands between the vias it lies between.
#[test]
fn curve_points_join_lines_and_splines_in_order() {
    let mut s = pattern_session();
    let (_, seg) = line_piece(&mut s);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("at", Value::Point(dvec2(50.0, 5.0))),
    ];
    run(&mut s, "pattern.add_curve_point", &params).unwrap();
    assert_eq!(segment_view(&s, seg).shape, SegmentShape::Spline);
    assert_eq!(segment_view(&s, seg).via.len(), 1);

    let mut s = pattern_session();
    let seg = spline_piece_segment(&mut s);
    let before = segment_view(&s, seg).via;
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("at", Value::Point(dvec2(50.0, 50.0))),
    ];
    run(&mut s, "pattern.add_curve_point", &params).unwrap();
    let after = segment_view(&s, seg).via;
    assert_eq!((after.len(), after[0], after[2]), (3, before[0], before[1]));
}

/// Straightening turns a spline into a line and removes its via points from the document.
#[test]
fn straightening_removes_the_via_points() {
    let mut s = pattern_session();
    let seg = spline_piece_segment(&mut s);
    let vias = segment_view(&s, seg).via;
    let params = [("segment", Value::Ref(Some(seg)))];
    run(&mut s, "pattern.straighten_segment", &params).unwrap();
    assert_eq!(segment_view(&s, seg).shape, SegmentShape::Line);
    let open = s.active_document().unwrap();
    assert!(
        vias.iter()
            .all(|via| open.editor().document().object(*via).is_none())
    );

    let (_, line) = line_piece(&mut s);
    let before = snapshot(&s);
    let params = [("segment", Value::Ref(Some(line)))];
    assert_eq!(
        run(&mut s, "pattern.straighten_segment", &params).unwrap_err(),
        CommandError::Failed(PatternError::NotCurved(line).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}
