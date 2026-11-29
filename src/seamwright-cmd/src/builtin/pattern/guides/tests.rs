// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the guide commands.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::GuideView;
use seamwright_doc::{ObjectId, Value};

use crate::Session;
use crate::builtin::pattern::fixtures::{
    add_guide, assert_close, assert_point_close, first_segment, geometry, lock, pattern_session,
    point_at, rect, run, selected, set_selected, snapshot, undo, undo_len, vertex,
};

/// The guides of the active document, in ascending id order.
fn guides(s: &Session) -> Vec<GuideView> {
    geometry(s).guides().to_vec()
}

/// The guide `id` of the active document.
fn guide(s: &Session, id: ObjectId) -> GuideView {
    guides(s).into_iter().find(|g| g.id == id).unwrap()
}

/// A reference value naming `id`.
fn reference(id: ObjectId) -> Value {
    Value::Ref(Some(id))
}

/// Runs `command` with `params`, undoes it and checks that the content is the original again.
fn run_and_undo(s: &mut Session, command: &str, params: &[(&str, Value)]) {
    let before = snapshot(s);
    run(s, command, params).unwrap();
    assert_ne!(
        snapshot(s).content(),
        before.content(),
        "{command} changed nothing"
    );
    undo(s);
    assert_eq!(
        snapshot(s).content(),
        before.content(),
        "{command} left a trace after undo"
    );
}

/// Every command runs as one undo step and undoes to the original content.
#[test]
fn every_guide_command_undoes_to_the_original() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let g = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    run_and_undo(
        &mut s,
        "pattern.add_guide",
        &[
            ("origin", Value::Point(dvec2(5.0, 6.0))),
            ("angle", Value::rad(1.0)),
        ],
    );
    let segment = first_segment(&s, piece);
    run_and_undo(
        &mut s,
        "pattern.add_guide_along_segment",
        &[("segment", reference(segment))],
    );
    let (a, b) = (vertex(&s, piece, 0), vertex(&s, piece, 1));
    run_and_undo(
        &mut s,
        "pattern.add_guide_through_points",
        &[("first", reference(a)), ("second", reference(b))],
    );
    run_and_undo(
        &mut s,
        "pattern.move_guide",
        &[("guide", reference(g)), ("distance", Value::mm(5.0))],
    );
    run_and_undo(&mut s, "pattern.flip_guide", &[("guide", reference(g))]);
    run_and_undo(
        &mut s,
        "pattern.offset_guides",
        &[
            ("guide", reference(g)),
            ("interval", Value::mm(10.0)),
            ("count", Value::Int(2)),
        ],
    );
    run_and_undo(&mut s, "pattern.delete_all_guides", &[]);
}

/// A new guide is the selection, and a run is one undo step.
#[test]
fn add_guide_selects_the_new_guide_in_one_step() {
    let mut s = pattern_session();
    let steps = undo_len(&s);
    let params = [("origin", Value::Point(dvec2(0.0, 10.0)))];
    run(&mut s, "pattern.add_guide", &params).unwrap();
    assert_eq!(undo_len(&s), steps + 1);
    let all = guides(&s);
    assert_eq!(all.len(), 1);
    assert_eq!(selected(&s), vec![all[0].id]);
    assert_point_close(all[0].origin, dvec2(0.0, 10.0), 1e-12);
    assert_close(all[0].angle, 0.0, 1e-12);
}

/// An angle of a half turn is the same line as an angle of zero and is stored as zero.
#[test]
fn a_half_turn_is_stored_as_zero() {
    let mut s = pattern_session();
    let params = [
        ("origin", Value::Point(DVec2::ZERO)),
        ("angle", Value::rad(PI)),
    ];
    run(&mut s, "pattern.add_guide", &params).unwrap();
    assert_close(guides(&s)[0].angle, 0.0, 1e-12);
}

/// A horizontal guide at y = 10 moved by 5 is at y = 15, a flip makes it vertical, and an offset of
/// 10 mm three times adds guides at 25, 35 and 45.
#[test]
fn guides_move_flip_and_offset() {
    let mut s = pattern_session();
    let g = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    run(
        &mut s,
        "pattern.move_guide",
        &[("guide", reference(g)), ("distance", Value::mm(5.0))],
    )
    .unwrap();
    assert_point_close(guide(&s, g).origin, dvec2(0.0, 15.0), 1e-12);
    let offsets = [
        ("guide", reference(g)),
        ("interval", Value::mm(10.0)),
        ("count", Value::Int(3)),
    ];
    run(&mut s, "pattern.offset_guides", &offsets).unwrap();
    let ys: Vec<f64> = guides(&s)
        .iter()
        .filter(|x| x.id != g)
        .map(|x| x.origin.y)
        .collect();
    assert_eq!(ys.len(), 3);
    for (y, wanted) in ys.iter().zip([25.0, 35.0, 45.0]) {
        assert_close(*y, wanted, 1e-12);
    }
    assert_eq!(selected(&s).len(), 3);
    run(&mut s, "pattern.flip_guide", &[("guide", reference(g))]).unwrap();
    assert_close(guide(&s, g).angle, FRAC_PI_2, 1e-12);
    assert_point_close(guide(&s, g).origin, dvec2(0.0, 15.0), 1e-12);
    run(&mut s, "pattern.flip_guide", &[("guide", reference(g))]).unwrap();
    assert_close(guide(&s, g).angle, 0.0, 1e-12);
}

/// A move runs along the left normal of the direction: a guide at 45 degrees moves up and left.
#[test]
fn a_move_follows_the_left_normal() {
    let mut s = pattern_session();
    let g = add_guide(&mut s, DVec2::ZERO, FRAC_PI_4);
    let params = [
        ("guide", reference(g)),
        ("distance", Value::mm(2.0_f64.sqrt())),
    ];
    run(&mut s, "pattern.move_guide", &params).unwrap();
    assert_point_close(guide(&s, g).origin, dvec2(-1.0, 1.0), 1e-12);
}

/// The commands take the primary guide of the selection when no guide is named.
#[test]
fn the_selection_supplies_the_default_guide() {
    let mut s = pattern_session();
    let first = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    let second = add_guide(&mut s, dvec2(0.0, 20.0), 0.0);
    set_selected(&mut s, &[first, second]);
    run(
        &mut s,
        "pattern.move_guide",
        &[("distance", Value::mm(1.0))],
    )
    .unwrap();
    assert_close(guide(&s, second).origin.y, 21.0, 1e-12);
    assert_close(guide(&s, first).origin.y, 10.0, 1e-12);
}

/// With no guide named and none selected a command is refused.
#[test]
fn no_guide_is_refused() {
    let mut s = pattern_session();
    let before = snapshot(&s);
    let result = run(&mut s, "pattern.flip_guide", &[]);
    assert!(result.is_err());
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Guides along a segment and through two points take their origin and angle from the points.
#[test]
fn guides_through_points_and_along_segments() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let segment = first_segment(&s, piece);
    let edge = geometry(&s).edge(segment).unwrap().clone();
    let (start, end) = (point_at(&s, edge.start), point_at(&s, edge.end));
    run(
        &mut s,
        "pattern.add_guide_along_segment",
        &[("segment", reference(segment))],
    )
    .unwrap();
    let along = guides(&s).pop().unwrap();
    assert_point_close(along.origin, start, 1e-12);
    assert_close(along.angle, (end - start).to_angle().rem_euclid(PI), 1e-12);

    let diagonal = [
        ("first", reference(vertex(&s, piece, 0))),
        ("second", reference(vertex(&s, piece, 2))),
    ];
    run(&mut s, "pattern.add_guide_through_points", &diagonal).unwrap();
    let through = guides(&s).pop().unwrap();
    let (p, q) = (
        point_at(&s, vertex(&s, piece, 0)),
        point_at(&s, vertex(&s, piece, 2)),
    );
    assert_point_close(through.origin, p, 1e-12);
    assert_close(through.angle, (q - p).to_angle().rem_euclid(PI), 1e-12);
}

/// Without named points the last two selected points give the guide, and the second is the last.
#[test]
fn the_last_two_selected_points_are_the_default() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let (a, b) = (vertex(&s, piece, 0), vertex(&s, piece, 1));
    set_selected(&mut s, &[piece, a, b]);
    run(&mut s, "pattern.add_guide_through_points", &[]).unwrap();
    let made = guides(&s).pop().unwrap();
    assert_point_close(made.origin, point_at(&s, a), 1e-12);
    let direction = point_at(&s, b) - point_at(&s, a);
    assert_close(made.angle, direction.to_angle().rem_euclid(PI), 1e-12);
}

/// Two points at one position, and fewer than two points, are refused and change nothing.
#[test]
fn coincident_or_missing_points_are_refused() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let a = vertex(&s, piece, 0);
    let before = snapshot(&s);
    let same = [("first", reference(a)), ("second", reference(a))];
    assert!(run(&mut s, "pattern.add_guide_through_points", &same).is_err());
    set_selected(&mut s, &[a]);
    assert!(run(&mut s, "pattern.add_guide_through_points", &[]).is_err());
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Delete all removes every unlocked guide in one step and leaves a locked one.
#[test]
fn delete_all_guides_skips_locked_ones() {
    let mut s = pattern_session();
    let kept = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    add_guide(&mut s, dvec2(0.0, 20.0), 0.0);
    add_guide(&mut s, dvec2(5.0, 0.0), FRAC_PI_2);
    lock(&mut s, kept);
    let steps = undo_len(&s);
    run(&mut s, "pattern.delete_all_guides", &[]).unwrap();
    assert_eq!(undo_len(&s), steps + 1);
    let left: Vec<ObjectId> = guides(&s).iter().map(|g| g.id).collect();
    assert_eq!(left, vec![kept]);
}

/// With nothing to delete the command records no undo step and leaves the content equal.
#[test]
fn delete_all_guides_with_none_records_nothing() {
    let mut s = pattern_session();
    let locked = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    lock(&mut s, locked);
    let before = snapshot(&s);
    let steps = undo_len(&s);
    run(&mut s, "pattern.delete_all_guides", &[]).unwrap();
    assert_eq!(undo_len(&s), steps);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A locked guide refuses a move, a flip and an offset, and nothing changes.
#[test]
fn locked_guides_refuse_every_change() {
    let mut s = pattern_session();
    let g = add_guide(&mut s, dvec2(0.0, 10.0), 0.0);
    lock(&mut s, g);
    let before = snapshot(&s);
    let steps = undo_len(&s);
    let named = ("guide", reference(g));
    assert!(
        run(
            &mut s,
            "pattern.move_guide",
            &[named.clone(), ("distance", Value::mm(5.0))]
        )
        .is_err()
    );
    assert!(run(&mut s, "pattern.flip_guide", std::slice::from_ref(&named)).is_err());
    let offsets = [
        named,
        ("interval", Value::mm(5.0)),
        ("count", Value::Int(2)),
    ];
    assert!(run(&mut s, "pattern.offset_guides", &offsets).is_err());
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(undo_len(&s), steps);
}
