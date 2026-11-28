// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the curve commands: bending, curvature scaling, rounded corners and point reduction.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::PatternError;
use seamwright_doc::{ParamValues, Value};

use crate::builtin::builtin_registry;
use crate::builtin::pattern::fixtures::{
    assert_point_close, bezier_piece_segment, conic_piece_segment, dense_freehand_circle, geometry,
    line_segment_piece, lock, outline_path, pattern_session, point_at, rect, run, segment_path,
    segment_view, selected_piece, snapshot, spline_piece_segment, undo, undo_len, vertex,
    vertex_count_of,
};
use crate::{CommandError, CommandId, Session};

/// The command error for the pattern error `error`.
fn failed(error: PatternError) -> CommandError {
    CommandError::Failed(error.message())
}

/// The bend parameters for `segment` at the length fraction `t` toward `to`.
fn bend_params(segment: seamwright_doc::ObjectId, t: f64, to: DVec2) -> Vec<(&'static str, Value)> {
    vec![
        ("segment", Value::Ref(Some(segment))),
        ("t", Value::number(t)),
        ("to", Value::Point(to)),
    ]
}

/// The distance in millimetres from `target` to the curve of `segment`.
fn distance_to(session: &Session, segment: seamwright_doc::ObjectId, target: DVec2) -> f64 {
    segment_path(session, segment).closest(target).distance
}

#[test]
fn bending_passes_the_curve_through_the_target() {
    let target = dvec2(50.0, 30.0);
    type Setup = fn(&mut Session) -> seamwright_doc::ObjectId;
    let cases: [(&str, Setup); 3] = [
        ("line", line_segment_piece),
        ("bezier", bezier_piece_segment),
        ("conic", conic_piece_segment),
    ];
    for (label, setup) in cases {
        let mut s = pattern_session();
        let segment = setup(&mut s);
        run(
            &mut s,
            "pattern.bend_segment",
            &bend_params(segment, 0.5, target),
        )
        .unwrap();
        assert!(distance_to(&s, segment, target) < 1e-6, "{label}");
    }
}

#[test]
fn bending_a_line_makes_a_bezier_and_a_spline_moves_its_nearest_point() {
    let mut s = pattern_session();
    let segment = line_segment_piece(&mut s);
    run(
        &mut s,
        "pattern.bend_segment",
        &bend_params(segment, 0.5, dvec2(50.0, 30.0)),
    )
    .unwrap();
    assert_eq!(
        segment_view(&s, segment).shape,
        seamwright_doc::pattern::SegmentShape::Bezier
    );
    let mut s = pattern_session();
    let segment = spline_piece_segment(&mut s);
    let via = segment_view(&s, segment).via[0];
    let before = point_at(&s, via);
    run(
        &mut s,
        "pattern.bend_segment",
        &bend_params(segment, 0.3, dvec2(30.0, 60.0)),
    )
    .unwrap();
    assert_ne!(point_at(&s, via), before);
}

#[test]
fn curvature_scales_and_lines_refuse() {
    let mut s = pattern_session();
    let segment = bezier_piece_segment(&mut s);
    let before = segment_view(&s, segment);
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("factor", Value::number(2.0)),
    ];
    run(&mut s, "pattern.scale_curvature", &params).unwrap();
    let after = segment_view(&s, segment);
    assert_point_close(after.handle_start, before.handle_start * 2.0, 1e-9);
    assert_point_close(after.handle_end, before.handle_end * 2.0, 1e-9);

    let mut s = pattern_session();
    let segment = conic_piece_segment(&mut s);
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("factor", Value::number(0.5)),
    ];
    run(&mut s, "pattern.scale_curvature", &params).unwrap();
    let control = dvec2(0.0, 0.0) + segment_view(&s, segment).handle_start;
    assert_point_close(control, dvec2(50.0, 25.0), 1e-9);

    let mut s = pattern_session();
    let segment = spline_piece_segment(&mut s);
    let via = segment_view(&s, segment).via[0];
    let before = point_at(&s, via);
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("factor", Value::number(0.5)),
    ];
    run(&mut s, "pattern.scale_curvature", &params).unwrap();
    assert_point_close(point_at(&s, via), dvec2(before.x, before.y * 0.5), 1e-9);

    let mut s = pattern_session();
    let segment = line_segment_piece(&mut s);
    let before = snapshot(&s);
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("factor", Value::number(2.0)),
    ];
    let refused = run(&mut s, "pattern.scale_curvature", &params).unwrap_err();
    assert_eq!(refused, failed(PatternError::NotCurved(segment)));
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn rounding_a_rectangle_corner() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let corner = vertex(&s, piece, 1);
    let params = [
        ("point", Value::Ref(Some(corner))),
        ("length", Value::mm(10.0)),
    ];
    run(&mut s, "pattern.smooth_corner", &params).unwrap();
    let built = geometry(&s);
    let outline = &built.piece(piece).unwrap().outline;
    let positions: Vec<DVec2> = outline
        .vertices()
        .iter()
        .map(|v| point_at(&s, *v))
        .collect();
    assert_eq!(positions.len(), 5);
    for expected in [dvec2(90.0, 0.0), dvec2(100.0, 10.0)] {
        assert!(
            positions.iter().any(|p| p.distance(expected) < 1e-9),
            "{expected}"
        );
    }
    assert!(
        !positions
            .iter()
            .any(|p| p.distance(dvec2(100.0, 0.0)) < 1e-9)
    );

    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let corner = vertex(&s, piece, 3);
    let before = snapshot(&s);
    let params = [
        ("point", Value::Ref(Some(corner))),
        ("length", Value::mm(60.0)),
    ];
    let refused = run(&mut s, "pattern.smooth_corner", &params).unwrap_err();
    assert_eq!(refused, failed(PatternError::OutOfRange { what: "length" }));
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn reducing_a_freehand_outline_keeps_its_shape() {
    let mut s = pattern_session();
    let piece = dense_freehand_circle(&mut s);
    let original = outline_path(&s, piece);
    let count = vertex_count_of(&s, piece);
    let params = [
        ("mode", Value::Choice("tolerance".to_owned())),
        ("tolerance", Value::mm(0.2)),
    ];
    run(&mut s, "pattern.reduce_points", &params).unwrap();
    assert!(vertex_count_of(&s, piece) < count);
    let reduced = outline_path(&s, piece);
    for point in original.flatten(0.01) {
        assert!(reduced.closest(point).distance <= 0.2 + 1e-6);
    }
}

#[test]
fn reduction_keeps_corners_and_locked_points() {
    let mut s = pattern_session();
    rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let before = snapshot(&s);
    let steps = undo_len(&s);
    let params = [
        ("mode", Value::Choice("ratio".to_owned())),
        ("ratio", Value::number(0.0)),
    ];
    run(&mut s, "pattern.reduce_points", &params).unwrap();
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(undo_len(&s), steps);

    let mut s = pattern_session();
    let piece = dense_freehand_circle(&mut s);
    let pinned = vertex(&s, piece, 7);
    lock(&mut s, pinned);
    run(&mut s, "pattern.reduce_points", &params).unwrap();
    assert!(
        geometry(&s)
            .piece(piece)
            .unwrap()
            .outline
            .vertices()
            .contains(&pinned)
    );
}

#[test]
fn every_curve_command_runs_undoes_and_compares() {
    type Setup = fn(&mut Session) -> Vec<(&'static str, Value)>;
    let cases: Vec<(&str, Setup)> = vec![
        ("pattern.bend_segment", |s| {
            bend_params(line_segment_piece(s), 0.5, dvec2(50.0, 30.0))
        }),
        ("pattern.scale_curvature", |s| {
            vec![
                ("segment", Value::Ref(Some(bezier_piece_segment(s)))),
                ("factor", Value::number(1.5)),
            ]
        }),
        ("pattern.smooth_corner", |s| {
            let piece = rect(s, DVec2::ZERO, dvec2(100.0, 50.0));
            vec![("point", Value::Ref(Some(vertex(s, piece, 1))))]
        }),
        ("pattern.reduce_points", |s| {
            dense_freehand_circle(s);
            vec![("mode", Value::Choice("tolerance".to_owned()))]
        }),
    ];
    for (id, setup) in cases {
        let mut s = pattern_session();
        let params = setup(&mut s);
        let before = snapshot(&s);
        let steps = undo_len(&s);
        run(&mut s, id, &params).unwrap();
        assert_eq!(undo_len(&s), steps + 1, "{id}");
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn locked_targets_refuse_every_curve_command() {
    let mut s = pattern_session();
    let segment = line_segment_piece(&mut s);
    lock(&mut s, segment);
    let before = snapshot(&s);
    let refused = run(
        &mut s,
        "pattern.bend_segment",
        &bend_params(segment, 0.5, dvec2(50.0, 30.0)),
    )
    .unwrap_err();
    assert_eq!(refused, failed(PatternError::Locked(segment)));
    let params = [
        ("segment", Value::Ref(Some(segment))),
        ("factor", Value::number(2.0)),
    ];
    let refused = run(&mut s, "pattern.scale_curvature", &params).unwrap_err();
    assert_eq!(refused, failed(PatternError::Locked(segment)));
    assert_eq!(snapshot(&s).content(), before.content());

    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let corner = vertex(&s, piece, 1);
    lock(&mut s, corner);
    let before = snapshot(&s);
    let params = [("point", Value::Ref(Some(corner)))];
    let refused = run(&mut s, "pattern.smooth_corner", &params).unwrap_err();
    assert_eq!(refused, failed(PatternError::Locked(corner)));
    assert_eq!(snapshot(&s).content(), before.content());

    let mut s = pattern_session();
    let piece = dense_freehand_circle(&mut s);
    lock(&mut s, piece);
    let before = snapshot(&s);
    let params = [("segments", Value::RefList(vec![piece]))];
    let refused = run(&mut s, "pattern.reduce_points", &params).unwrap_err();
    assert_eq!(refused, failed(PatternError::Locked(piece)));
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn the_suggested_ratio_keeps_the_points_the_tolerance_keeps() {
    let mut tolerance = pattern_session();
    let piece = dense_freehand_circle(&mut tolerance);
    let params = [
        ("mode", Value::Choice("tolerance".to_owned())),
        ("tolerance", Value::mm(0.2)),
    ];
    let mut suggesting = pattern_session();
    let other = dense_freehand_circle(&mut suggesting);
    let registry = builtin_registry().unwrap();
    let def = registry
        .command(&CommandId::parse("pattern.reduce_points").unwrap())
        .unwrap();
    let suggest = def.suggest.unwrap();
    let open = suggesting.active_document().unwrap();
    let values = suggest(
        open.editor().document(),
        open.selection(),
        &ParamValues::new(),
    )
    .unwrap();
    let ratio = values
        .get(&seamwright_doc::ParamName::new("ratio").unwrap())
        .unwrap()
        .clone();
    assert_eq!(values.len(), 2);
    run(&mut tolerance, "pattern.reduce_points", &params).unwrap();
    run(
        &mut suggesting,
        "pattern.reduce_points",
        &[
            ("mode", Value::Choice("ratio".to_owned())),
            ("ratio", ratio),
        ],
    )
    .unwrap();
    assert_eq!(
        vertex_count_of(&suggesting, other),
        vertex_count_of(&tolerance, piece)
    );
    let _ = selected_piece(&suggesting);
}
