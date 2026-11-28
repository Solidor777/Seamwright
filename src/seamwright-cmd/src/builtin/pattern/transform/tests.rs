// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the move, rotate, scale and flip commands.

use glam::{DVec2, dvec2};
use seamwright_doc::Value;
use seamwright_doc::pattern::PatternError;

use crate::CommandError;
use crate::builtin::pattern::fixtures::{
    add_guide, assert_close, assert_point_close, bezier_triangle, bounds, geometry, guide_angle,
    handle_start, lock, outline_length, pattern_session, point_at, rect, run, set_selected,
    set_selected_unchecked, snapshot, undo, vertex,
};

/// Every transform command runs, undoes and leaves the document content as it was.
#[test]
fn every_transform_runs_undoes_and_compares() {
    for (id, params) in [
        (
            "pattern.move",
            vec![("delta", Value::Point(dvec2(5.0, -3.0)))],
        ),
        ("pattern.rotate", vec![("angle", Value::rad(0.3))]),
        (
            "pattern.scale",
            vec![("x", Value::number(2.0)), ("y", Value::number(0.5))],
        ),
        (
            "pattern.flip",
            vec![("axis", Value::Choice("horizontal".into()))],
        ),
    ] {
        let mut s = pattern_session();
        bezier_triangle(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        assert_ne!(
            snapshot(&s).content(),
            before.content(),
            "{id} changed nothing"
        );
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

/// A rotation about the centre keeps lengths and turns every handle by the same angle.
#[test]
fn rotation_about_the_centre_keeps_lengths_and_turns_handles() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let len = outline_length(&s, piece);
    let h = handle_start(&s, seg);
    let angle = std::f64::consts::FRAC_PI_2;
    run(&mut s, "pattern.rotate", &[("angle", Value::rad(angle))]).unwrap();
    assert_close(outline_length(&s, piece), len, 1e-9);
    assert_point_close(handle_start(&s, seg), dvec2(-h.y, h.x), 1e-9);
}

/// Scaling about a point of the pivot parameter keeps that point fixed.
#[test]
fn scale_about_a_pivot_point() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(10.0, 10.0), dvec2(20.0, 10.0));
    let params = [
        ("x", Value::number(2.0)),
        ("y", Value::number(3.0)),
        ("pivot_mode", Value::Choice("point".into())),
        ("pivot", Value::Point(dvec2(10.0, 10.0))),
    ];
    run(&mut s, "pattern.scale", &params).unwrap();
    let b = geometry(&s).piece(piece).unwrap().bounds;
    assert_point_close(b.min, dvec2(10.0, 10.0), 1e-9);
    assert_point_close(b.max, dvec2(50.0, 40.0), 1e-9);
}

/// A flip mirrors points, handles and the angles of guides.
#[test]
fn flip_mirrors_points_handles_and_guides() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let guide = add_guide(&mut s, DVec2::ZERO, 0.25);
    let h = handle_start(&s, seg);
    let c = geometry(&s).piece(piece).unwrap().bounds.centre();
    set_selected(&mut s, &[piece, guide]);
    let params = [
        ("axis", Value::Choice("horizontal".into())),
        ("pivot_mode", Value::Choice("point".into())),
        ("pivot", Value::Point(c)),
    ];
    run(&mut s, "pattern.flip", &params).unwrap();
    assert_point_close(handle_start(&s, seg), dvec2(-h.x, h.y), 1e-9);
    assert_close(guide_angle(&s, guide), std::f64::consts::PI - 0.25, 1e-12);
}

/// A selection of a piece and one of its own points moves the point once.
#[test]
fn a_piece_and_its_own_point_move_once() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let corner = vertex(&s, piece, 0);
    set_selected(&mut s, &[piece, corner]);
    let delta = [("delta", Value::Point(dvec2(5.0, 0.0)))];
    run(&mut s, "pattern.move", &delta).unwrap();
    assert_point_close(point_at(&s, corner), dvec2(5.0, 0.0), 0.0);
}

/// A locked piece in the selection refuses the whole command and changes nothing.
#[test]
fn transforms_refuse_a_selection_with_a_locked_piece() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(20.0, 0.0), dvec2(10.0, 10.0));
    lock(&mut s, b);
    let before = snapshot(&s);
    set_selected_unchecked(&mut s, &[a, b]);
    let delta = [("delta", Value::Point(dvec2(1.0, 0.0)))];
    let err = run(&mut s, "pattern.move", &delta).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::Locked(b).message()));
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Align left to the selection and top to the primary object.
#[test]
fn align_left_to_the_selection_and_to_the_primary() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(10.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(40.0, 30.0), dvec2(20.0, 10.0));
    set_selected(&mut s, &[a, b]);
    run(
        &mut s,
        "pattern.align",
        &[("mode", Value::Choice("left".into()))],
    )
    .unwrap();
    assert_close(bounds(&s, b).min.x, 10.0, 1e-9);
    let params = [
        ("mode", Value::Choice("top".into())),
        ("reference", Value::Choice("primary".into())),
    ];
    run(&mut s, "pattern.align", &params).unwrap();
    assert_close(bounds(&s, a).max.y, 40.0, 1e-9);
}

/// Distribute spaces centres evenly, and in gaps mode makes the gaps equal even when the outer
/// objects differ in width, and refuses two objects.
#[test]
fn distribute_centres_and_gaps() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(0.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(15.0, 0.0), dvec2(30.0, 10.0));
    let c = rect(&mut s, dvec2(90.0, 0.0), dvec2(30.0, 10.0));
    set_selected(&mut s, &[a, b, c]);
    let gaps = [
        ("axis", Value::Choice("x".into())),
        ("mode", Value::Choice("gaps".into())),
    ];
    run(&mut s, "pattern.distribute", &gaps).unwrap();
    assert_close(bounds(&s, b).min.x, 35.0, 1e-9);
    assert_close(bounds(&s, b).min.x - bounds(&s, a).max.x, 25.0, 1e-9);
    assert_close(bounds(&s, c).min.x - bounds(&s, b).max.x, 25.0, 1e-9);
    run(
        &mut s,
        "pattern.distribute",
        &[("axis", Value::Choice("x".into()))],
    )
    .unwrap();
    assert_close(bounds(&s, b).centre().x, 55.0, 1e-9);
    set_selected(&mut s, &[a, b]);
    let refused = run(
        &mut s,
        "pattern.distribute",
        &[("axis", Value::Choice("x".into()))],
    );
    assert!(matches!(refused, Err(CommandError::Failed(_))));
}

/// Aligning a selection that holds a piece and one of its own points moves the piece whole.
#[test]
fn align_moves_a_piece_and_its_own_point_once() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(10.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(40.0, 30.0), dvec2(20.0, 10.0));
    let corner = vertex(&s, a, 0);
    set_selected(&mut s, &[corner, a, b]);
    run(
        &mut s,
        "pattern.align",
        &[("mode", Value::Choice("left".into()))],
    )
    .unwrap();
    assert_close(bounds(&s, a).size().x, 10.0, 1e-9);
    assert_close(bounds(&s, b).min.x, 10.0, 1e-9);
}

/// Align and distribute run, undo and compare, and refuse a locked or too small selection with
/// nothing changed.
#[test]
fn align_and_distribute_undo_and_refuse_bad_selections() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(0.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(15.0, 20.0), dvec2(30.0, 10.0));
    let c = rect(&mut s, dvec2(90.0, 5.0), dvec2(10.0, 10.0));
    set_selected(&mut s, &[a, b, c]);
    let before = snapshot(&s);
    let align = [("mode", Value::Choice("centre_y".into()))];
    let distribute = [("axis", Value::Choice("y".into()))];
    for (id, params) in [
        ("pattern.align", &align),
        ("pattern.distribute", &distribute),
    ] {
        run(&mut s, id, params).unwrap();
        assert_ne!(snapshot(&s).content(), before.content(), "{id}");
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
    set_selected(&mut s, &[a]);
    assert!(run(&mut s, "pattern.align", &align).is_err());
    set_selected(&mut s, &[a, b, c]);
    lock(&mut s, b);
    let locked = snapshot(&s);
    assert!(run(&mut s, "pattern.align", &align).is_err());
    assert!(run(&mut s, "pattern.distribute", &distribute).is_err());
    assert_eq!(snapshot(&s).content(), locked.content());
}
