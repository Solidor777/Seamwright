// SPDX-License-Identifier: GPL-3.0-only
//! Tests that splitting a spline keeps its shape and length within the split margin.

use glam::dvec2;
use seamwright_doc::pattern::ContourGeom;
use seamwright_doc::{ObjectId, Value};
use seamwright_geom::Path;

use super::{GENTLE, MEDIUM, TIGHT, bezier_piece_segment, contour_of, segment_view, spline_piece};
use crate::Session;
use crate::builtin::pattern::fixtures::{pattern_session, run, snapshot, undo};
use crate::builtin::pattern::points::refine::SPLIT_MARGIN_MM;

/// The samples a gap is measured at along each part.
const MEASURED_SAMPLES: usize = 2000;

/// The path of the edge number `edge` of `contour`.
fn edge_path(contour: &ContourGeom, edge: usize) -> Path {
    let curves = contour.path.curves()[contour.edges[edge].curves.clone()].to_vec();
    Path::new(curves, false).unwrap()
}

/// The largest distance in millimetres between `part` and the stretch `range` (millimetres of
/// length) of `original`, matched by fraction of length.
fn largest_gap(original: &Path, part: &Path, range: (f64, f64)) -> f64 {
    (0..=MEASURED_SAMPLES)
        .map(|i| {
            let f = i as f64 / MEASURED_SAMPLES as f64;
            let here = part.point_at_length(f * part.length()).unwrap().point;
            let want = original
                .point_at_length(range.0 + f * (range.1 - range.0))
                .unwrap()
                .point;
            here.distance(want)
        })
        .fold(0.0, f64::max)
}

/// Splits the spline through `vias` at the fraction `ratio` of its length with
/// `pattern.add_point` and returns the largest gap and the largest length difference of the two
/// parts, in millimetres.
fn split_at(session: &mut Session, vias: &[(f64, f64)], ratio: f64) -> (f64, f64) {
    let seg = spline_piece(session, vias);
    split_segment_at(session, seg, ratio)
}

/// Splits the segment `seg` at the fraction `ratio` of its length with `pattern.add_point` and
/// returns the largest gap and the largest length difference of the two parts, in millimetres.
fn split_segment_at(session: &mut Session, seg: ObjectId, ratio: f64) -> (f64, f64) {
    let before = contour_of(session, seg);
    let original = edge_path(&before, 0);
    let cut = ratio * original.length();
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(cut)),
    ];
    run(session, "pattern.add_point", &params).unwrap();
    let after = contour_of(session, seg);
    let ranges = [(0.0, cut), (cut, original.length())];
    let mut worst = (0.0_f64, 0.0_f64);
    for (edge, range) in ranges.into_iter().enumerate() {
        let part = edge_path(&after, edge);
        worst.0 = worst.0.max(largest_gap(&original, &part, range));
        worst.1 = worst.1.max((part.length() - (range.1 - range.0)).abs());
    }
    worst
}

/// Splitting the medium spline at every 5 percent of its length keeps the shape and the length
/// within the margin.
#[test]
fn a_spline_split_at_every_five_percent_stays_within_the_margin() {
    for step in 1..20 {
        let mut s = pattern_session();
        let (gap, length) = split_at(&mut s, &MEDIUM, f64::from(step) * 0.05);
        assert!(gap <= SPLIT_MARGIN_MM, "gap {gap} mm at step {step}");
        assert!(
            length <= SPLIT_MARGIN_MM,
            "length {length} mm at step {step}"
        );
    }
}

/// A gentle, a medium and a tight spline each stay within the margin at several cuts.
#[test]
fn gentle_medium_and_tight_splines_stay_within_the_margin() {
    let curves: [&[(f64, f64)]; 3] = [&GENTLE, &MEDIUM, &TIGHT];
    for vias in curves {
        for ratio in [0.2, 0.37, 0.5, 0.8] {
            let mut s = pattern_session();
            let (gap, length) = split_at(&mut s, vias, ratio);
            assert!(gap <= SPLIT_MARGIN_MM, "gap {gap} mm at {ratio}");
            assert!(length <= SPLIT_MARGIN_MM, "length {length} mm at {ratio}");
        }
    }
}

/// A gentler curve needs no more added points than a tighter one at the same cut.
#[test]
fn a_gentle_spline_gains_no_more_points_than_a_tight_one() {
    let added = |vias: &[(f64, f64)]| {
        let mut s = pattern_session();
        let seg = spline_piece(&mut s, vias);
        let cut = contour_of(&s, seg).edges[0].length * 0.37;
        let params = [
            ("segment", Value::Ref(Some(seg))),
            ("distance", Value::mm(cut)),
        ];
        run(&mut s, "pattern.add_point", &params).unwrap();
        let contour = contour_of(&s, seg);
        let total: usize = contour.edges[..2].iter().map(|e| e.via.len()).sum();
        total - vias.len()
    };
    assert!(added(&GENTLE) <= added(&TIGHT));
}

/// The largest gap and length difference between the original `original` and the first `count`
/// edges of `contour`, which are equal parts of it, in millimetres.
fn equal_parts_worst(original: &Path, contour: &ContourGeom, count: usize) -> (f64, f64) {
    let each = original.length() / count as f64;
    let mut worst = (0.0_f64, 0.0_f64);
    for edge in 0..count {
        let part = edge_path(contour, edge);
        let range = (edge as f64 * each, (edge + 1) as f64 * each);
        worst.0 = worst.0.max(largest_gap(original, &part, range));
        worst.1 = worst.1.max((part.length() - each).abs());
    }
    worst
}

/// Splits the spline through `vias` into `count` equal parts and returns the original path and
/// the contour after the split.
fn split_equal(vias: &[(f64, f64)], count: i64) -> (Path, ContourGeom) {
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, vias);
    let original = edge_path(&contour_of(&s, seg), 0);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("mode", Value::Choice("equal_parts".into())),
        ("count", Value::Int(count)),
    ];
    run(&mut s, "pattern.split_segment", &params).unwrap();
    (original, contour_of(&s, seg))
}

/// A split command that cuts a spline in several places measures every part against the original
/// curve, so each part stays within the margin however many parts there are.
#[test]
fn an_equal_parts_split_of_a_spline_stays_within_the_margin() {
    let (original, after) = split_equal(&TIGHT, 4);
    let (gap, length) = equal_parts_worst(&original, &after, 4);
    assert!(gap <= SPLIT_MARGIN_MM, "gap {gap} mm");
    assert!(length <= SPLIT_MARGIN_MM, "length {length} mm");
}

/// One hundred equal parts of the medium spline each stay within the margin.
#[test]
fn a_hundred_equal_parts_of_a_spline_stay_within_the_margin() {
    let (original, after) = split_equal(&MEDIUM, 100);
    let (gap, length) = equal_parts_worst(&original, &after, 100);
    assert!(gap <= SPLIT_MARGIN_MM, "gap {gap} mm");
    assert!(length <= SPLIT_MARGIN_MM, "length {length} mm");
}

/// Runs `pattern.set_handle` on the start of `seg`.
fn set_start_handle(session: &mut Session, seg: ObjectId, offset: glam::DVec2) {
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("end", Value::Choice("start".to_owned())),
        ("offset", Value::Point(offset)),
    ];
    run(session, "pattern.set_handle", &params).unwrap();
}

/// Asserts that splitting `seg` at `ratio` stays within the margin in shape and length.
fn assert_split_within_margin(session: &mut Session, seg: ObjectId, ratio: f64) {
    let (gap, length) = split_segment_at(session, seg, ratio);
    assert!(gap <= SPLIT_MARGIN_MM, "gap {gap} mm at {ratio}");
    assert!(length <= SPLIT_MARGIN_MM, "length {length} mm at {ratio}");
}

/// A Bezier turned into three curve points, whose end handles are explicit, splits within the
/// margin at 10 and 30 percent.
#[test]
fn a_converted_bezier_splits_within_the_margin() {
    for ratio in [0.1, 0.3] {
        let mut s = pattern_session();
        let seg = bezier_piece_segment(&mut s);
        let params = [("segment", Value::Ref(Some(seg))), ("count", Value::Int(3))];
        run(&mut s, "pattern.curve_to_curve_points", &params).unwrap();
        assert_split_within_margin(&mut s, seg, ratio);
    }
}

/// A spline with one curve point and a 500 mm start handle splits within the margin at 39.6
/// percent.
#[test]
fn a_spline_with_a_long_start_handle_splits_within_the_margin() {
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, &[(50.0, 30.0)]);
    set_start_handle(&mut s, seg, dvec2(500.0, 0.0));
    assert_split_within_margin(&mut s, seg, 0.396);
}

/// A five-point spline with an explicit start handle splits within the margin at 23.3 percent.
#[test]
fn a_five_point_spline_with_a_start_handle_splits_within_the_margin() {
    let vias = [
        (6.26, 58.80),
        (35.80, -40.60),
        (53.91, -2.65),
        (67.99, 19.30),
        (88.49, -14.27),
    ];
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, &vias);
    set_start_handle(&mut s, seg, dvec2(3.33, -9.43));
    assert_split_within_margin(&mut s, seg, 0.233);
}

/// A via point turned into a corner keeps the spline within the margin of the original curve.
#[test]
fn a_via_point_turned_into_a_corner_keeps_the_curve() {
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, &TIGHT);
    let original = edge_path(&contour_of(&s, seg), 0);
    let via = segment_view(&s, seg).via[2];
    let params = [
        ("point", Value::Ref(Some(via))),
        ("to", Value::Choice("corner".into())),
    ];
    run(&mut s, "pattern.convert_point", &params).unwrap();
    let after = contour_of(&s, seg);
    let first = edge_path(&after, 0);
    let range = (0.0, first.length());
    assert!(largest_gap(&original, &first, range) <= SPLIT_MARGIN_MM);
    let second = edge_path(&after, 1);
    let range = (original.length() - second.length(), original.length());
    assert!(largest_gap(&original, &second, range) <= SPLIT_MARGIN_MM);
    assert!((first.length() + second.length() - original.length()).abs() <= SPLIT_MARGIN_MM);
}

/// Undoing a spline split restores the document, new curve points included.
#[test]
fn undoing_a_spline_split_restores_the_document() {
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, &TIGHT);
    let before = snapshot(&s);
    let vias = segment_view(&s, seg).via;
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("distance", Value::mm(37.0)),
    ];
    run(&mut s, "pattern.add_point", &params).unwrap();
    let after = contour_of(&s, seg);
    assert!(after.edges[0].via.len() + after.edges[1].via.len() > vias.len());
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}
