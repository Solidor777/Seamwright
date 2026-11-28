// SPDX-License-Identifier: GPL-3.0-only
//! Tests that splitting a spline keeps its shape and length within the split margin.

use seamwright_doc::Value;
use seamwright_doc::pattern::ContourGeom;
use seamwright_geom::Path;

use super::{GENTLE, MEDIUM, TIGHT, contour_of, segment_view, spline_piece};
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

/// A split command that cuts a spline in several places keeps each cut within the margin of the
/// part it cuts, so the whole stays within the margin times the number of cuts.
#[test]
fn an_equal_parts_split_of_a_spline_stays_close_to_the_original() {
    let mut s = pattern_session();
    let seg = spline_piece(&mut s, &TIGHT);
    let original = edge_path(&contour_of(&s, seg), 0);
    let params = [
        ("segment", Value::Ref(Some(seg))),
        ("mode", Value::Choice("equal_parts".into())),
        ("count", Value::Int(4)),
    ];
    run(&mut s, "pattern.split_segment", &params).unwrap();
    let after = contour_of(&s, seg);
    let total = original.length();
    let mut start = 0.0;
    for edge in 0..4 {
        let part = edge_path(&after, edge);
        let range = (start, start + total / 4.0);
        assert!(largest_gap(&original, &part, range) <= 3.0 * SPLIT_MARGIN_MM);
        start = range.1;
    }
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
