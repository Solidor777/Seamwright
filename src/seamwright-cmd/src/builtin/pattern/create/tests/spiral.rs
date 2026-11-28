// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the spiral command.

use std::f64::consts::TAU;

use glam::{DVec2, dvec2};
use seamwright_doc::Value;
use seamwright_doc::pattern::PatternError;
use seamwright_geom::{Curve, ParamCurve, archimedean_length};

use crate::CommandError;
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, geometry, pattern_session, run,
};

#[test]
fn spiral_inner_edge_has_the_requested_length() {
    for (length_of, length) in [("inner", 660.4630900926562), ("outer", 754.9488191279937)] {
        let mut s = pattern_session();
        run(
            &mut s,
            "pattern.create_spiral",
            &[
                ("width", Value::mm(5.0)),
                ("pitch", Value::mm(10.0)),
                ("length", Value::mm(length)),
                ("length_of", Value::Choice(length_of.into())),
            ],
        )
        .unwrap();
        let g = geometry(&s);
        let o = &g.pieces()[0].outline;
        assert!(o.path.self_intersections().is_empty(), "{length_of}");
        assert!(
            o.vertices()
                .iter()
                .any(|v| g.point(*v).unwrap().distance(dvec2(50.0, 0.0)) < 0.05),
            "{length_of}"
        );
    }
}

#[test]
fn spiral_strips_may_not_overlap_the_next_turn() {
    let mut s = pattern_session();
    let err = run(
        &mut s,
        "pattern.create_spiral",
        &[
            ("width", Value::mm(10.0)),
            ("pitch", Value::mm(10.0)),
            ("length", Value::mm(300.0)),
        ],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::SpiralOverlap.message())
    );
}

/// The curves of the spiral piece's outline before and after its two straight caps: the inner edge
/// in travel order, then the outer edge in reverse travel order.
fn spiral_edges(s: &crate::Session) -> (Vec<Curve>, Vec<Curve>) {
    let g = geometry(s);
    let curves = g.pieces()[0].outline.path.curves().to_vec();
    let caps: Vec<usize> = curves
        .iter()
        .enumerate()
        .filter(|(_, curve)| matches!(curve, Curve::Line(_)))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(caps.len(), 2, "the two caps are the only lines");
    (
        curves[..caps[0]].to_vec(),
        curves[caps[0] + 1..caps[1]].to_vec(),
    )
}

/// The total length of `curves` in millimetres.
fn total_length(curves: &[Curve]) -> f64 {
    curves.iter().map(Curve::length).sum()
}

/// A spiral with the strip inside the curve has its offset edge toward the centre, and the
/// measured edge has the requested length whichever edge is measured.
#[test]
fn spiral_inside_puts_the_offset_edge_toward_the_centre() {
    for (length_of, length) in [
        ("inner", 200.0),
        ("outer", archimedean_length(25.0, 10.0, 1.5)),
    ] {
        let mut s = pattern_session();
        run(
            &mut s,
            "pattern.create_spiral",
            &[
                ("inner_radius", Value::mm(20.0)),
                ("width", Value::mm(5.0)),
                ("pitch", Value::mm(10.0)),
                ("length", Value::mm(length)),
                ("length_of", Value::Choice(length_of.into())),
                ("side", Value::Choice("inside".into())),
                ("centre", Value::Point(DVec2::ZERO)),
            ],
        )
        .unwrap();
        let (inner, outer) = spiral_edges(&s);
        assert_close(inner[0].start().length(), 20.0, 0.05);
        assert_close(outer.last().unwrap().end().length(), 25.0, 0.05);
        let measured = if length_of == "inner" { &inner } else { &outer };
        assert_close(total_length(measured), length, 0.05);
    }
}

/// A clockwise spiral winds clockwise: after a quarter turn past a full one its end lies below the
/// start's horizontal axis, with the offset edge still away from the centre.
#[test]
fn clockwise_spiral_winds_clockwise() {
    let mut s = pattern_session();
    let length = archimedean_length(20.0, 10.0, 1.25);
    run(
        &mut s,
        "pattern.create_spiral",
        &[
            ("inner_radius", Value::mm(20.0)),
            ("width", Value::mm(5.0)),
            ("pitch", Value::mm(10.0)),
            ("length", Value::mm(length)),
            ("clockwise", Value::Bool(true)),
            ("centre", Value::Point(DVec2::ZERO)),
        ],
    )
    .unwrap();
    let (inner, outer) = spiral_edges(&s);
    assert_close(total_length(&inner), length, 0.05);
    assert_point_close(inner.last().unwrap().end(), dvec2(0.0, -32.5), 0.05);
    let offset_end = outer.first().unwrap().start();
    assert_close(offset_end.length(), 37.5, 0.05);
    assert!(offset_end.y < -37.0, "{offset_end}");
}

/// A strip inside the curve is allowed at any inner radius of 0 or more, even one smaller than
/// the width. The offset edge is the true offset of the curve at radius 8 mm by 5 mm toward the
/// centre, so its start lies at the offset vector of the curve point, a little past 3 mm because
/// the curve is not perpendicular to the radius.
#[test]
fn spiral_inside_allows_an_inner_radius_smaller_than_the_width() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_spiral",
        &[
            ("inner_radius", Value::mm(3.0)),
            ("width", Value::mm(5.0)),
            ("pitch", Value::mm(10.0)),
            ("length", Value::mm(100.0)),
            ("side", Value::Choice("inside".into())),
            ("centre", Value::Point(DVec2::ZERO)),
        ],
    )
    .unwrap();
    let (offset_edge, _) = spiral_edges(&s);
    let (radius, width, slope) = (8.0_f64, 5.0_f64, 10.0 / TAU);
    let norm = radius.hypot(slope);
    let start = dvec2(radius - width * radius / norm, width * slope / norm);
    assert_point_close(offset_edge[0].start(), start, 0.01);
    assert_close(start.length(), 3.0, 0.3);
}
