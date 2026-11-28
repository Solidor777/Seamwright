// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the copy, paste and mirror paste commands.

use glam::{DVec2, dvec2};
use seamwright_doc::Value;
use seamwright_doc::pattern::PatternError;

use crate::CommandError;
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, bezier_triangle, bounds, first_segment, handle_start,
    internals_len, lock, pattern_session, rect, run, selected, set_selected,
    set_selected_unchecked, snapshot, undo, undo_len,
};

/// Copying then pasting puts an offset copy of the piece in the selection.
#[test]
fn copy_then_paste_offsets_the_copy_and_selects_it() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert_eq!(undo_len(&s), 1);
    run(&mut s, "pattern.paste", &[]).unwrap();
    let sel = selected(&s);
    assert_eq!(sel.len(), 1);
    assert_ne!(sel[0], piece);
    assert_point_close(bounds(&s, sel[0]).min, dvec2(10.0, -10.0), 1e-9);
}

/// Count and interval place copies side by side, the first centred on the point.
#[test]
fn paste_repeats_with_count_and_interval_at_a_point() {
    let mut s = pattern_session();
    rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    run(&mut s, "pattern.copy", &[]).unwrap();
    let params = [
        ("placement", Value::Choice("at_point".into())),
        ("at", Value::Point(dvec2(500.0, 0.0))),
        ("count", Value::Int(3)),
        ("interval", Value::mm(10.0)),
    ];
    run(&mut s, "pattern.paste", &params).unwrap();
    let xs: Vec<f64> = selected(&s)
        .iter()
        .map(|id| bounds(&s, *id).centre().x)
        .collect();
    assert_eq!(xs.len(), 3);
    for (x, want) in xs.iter().zip([500.0, 610.0, 720.0]) {
        assert_close(*x, want, 1e-9);
    }
}

/// A mirror paste reflects the copy in place and reflects its handles.
#[test]
fn mirror_paste_reflects_each_copy_in_place() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let h = handle_start(&s, seg);
    run(&mut s, "pattern.copy", &[]).unwrap();
    run(&mut s, "pattern.mirror_paste", &[]).unwrap();
    let copy = selected(&s)[0];
    let expected = bounds(&s, piece).min + dvec2(10.0, -10.0);
    assert_point_close(bounds(&s, copy).min, expected, 1e-9);
    let copied_seg = first_segment(&s, copy);
    assert_point_close(handle_start(&s, copied_seg), dvec2(-h.x, h.y), 1e-9);
}

/// A vertical mirror reflects y and keeps x.
#[test]
fn a_vertical_mirror_paste_reflects_the_handles_in_y() {
    let mut s = pattern_session();
    let (_, seg) = bezier_triangle(&mut s);
    let h = handle_start(&s, seg);
    run(&mut s, "pattern.copy", &[]).unwrap();
    let axis = [("axis", Value::Choice("vertical".into()))];
    run(&mut s, "pattern.mirror_paste", &axis).unwrap();
    let copy = selected(&s)[0];
    let copied_seg = first_segment(&s, copy);
    assert_point_close(handle_start(&s, copied_seg), dvec2(h.x, -h.y), 1e-9);
}

/// Flip and Mirror Paste with the same axis value reflect the handles the same way.
#[test]
fn flip_and_mirror_paste_reflect_the_same_way_for_each_axis() {
    for axis in ["horizontal", "vertical"] {
        let params = [("axis", Value::Choice(axis.into()))];
        let mut pasted = pattern_session();
        let (_, seg) = bezier_triangle(&mut pasted);
        run(&mut pasted, "pattern.copy", &[]).unwrap();
        run(&mut pasted, "pattern.mirror_paste", &params).unwrap();
        let copy = selected(&pasted)[0];
        let mirrored = handle_start(&pasted, first_segment(&pasted, copy));
        let mut flipped = pattern_session();
        let (_, seg_flipped) = bezier_triangle(&mut flipped);
        run(&mut flipped, "pattern.flip", &params).unwrap();
        let reflected = handle_start(&flipped, seg_flipped);
        assert_ne!(
            mirrored,
            handle_start(&pasted, seg),
            "{axis} reflects nothing"
        );
        assert_point_close(mirrored, reflected, 1e-9);
    }
}

/// A copied internal shape pastes into the piece that owns the selection.
#[test]
fn internal_shapes_paste_into_the_selected_piece() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let circle = [("size", Value::mm(10.0)), ("piece", Value::Ref(Some(a)))];
    run(&mut s, "pattern.add_internal_circle", &circle).unwrap();
    run(&mut s, "pattern.copy", &[]).unwrap();
    let b = rect(&mut s, dvec2(300.0, 0.0), dvec2(200.0, 100.0));
    let params = [
        ("placement", Value::Choice("at_point".into())),
        ("at", Value::Point(dvec2(400.0, 50.0))),
    ];
    run(&mut s, "pattern.paste", &params).unwrap();
    assert_eq!(internals_len(&s, b), 1);
}

/// A pasted internal shape that would land outside its piece is refused and changes nothing.
#[test]
fn a_pasted_internal_shape_outside_the_piece_is_refused() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let circle = [("size", Value::mm(10.0)), ("piece", Value::Ref(Some(a)))];
    run(&mut s, "pattern.add_internal_circle", &circle).unwrap();
    run(&mut s, "pattern.copy", &[]).unwrap();
    set_selected(&mut s, &[a]);
    let before = snapshot(&s);
    let params = [
        ("placement", Value::Choice("at_point".into())),
        ("at", Value::Point(dvec2(900.0, 50.0))),
    ];
    let error = run(&mut s, "pattern.paste", &params).unwrap_err();
    assert!(matches!(error, CommandError::Failed(_)));
    assert_eq!(snapshot(&s).content(), before.content());
}

/// An empty clipboard is refused.
#[test]
fn an_empty_clipboard_is_refused() {
    let mut s = pattern_session();
    assert_eq!(
        run(&mut s, "pattern.paste", &[]).unwrap_err(),
        CommandError::Failed(PatternError::ClipboardEmpty.message())
    );
}

/// Copy with nothing suitable selected is refused.
#[test]
fn copy_without_a_selection_is_refused() {
    let mut s = pattern_session();
    assert_eq!(
        run(&mut s, "pattern.copy", &[]).unwrap_err(),
        CommandError::Failed(PatternError::NothingSelected.message())
    );
}

/// A paste and a mirror paste each undo to the original document.
#[test]
fn paste_and_mirror_paste_undo_to_the_original() {
    for command in ["pattern.paste", "pattern.mirror_paste"] {
        let mut s = pattern_session();
        bezier_triangle(&mut s);
        run(&mut s, "pattern.copy", &[]).unwrap();
        let before = snapshot(&s);
        run(&mut s, command, &[("count", Value::Int(2))]).unwrap();
        assert_ne!(snapshot(&s).content(), before.content());
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content());
    }
}

/// Copy changes no document content and records no undo step.
#[test]
fn copy_records_no_undo_step() {
    let mut s = pattern_session();
    rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let before = snapshot(&s);
    let steps = undo_len(&s);
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert_eq!(undo_len(&s), steps);
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(s.clipboard_serial(), 1);
}

/// A locked piece is still copied, and pasting into a locked piece is refused.
#[test]
fn pasting_internal_shapes_into_a_locked_piece_is_refused() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let circle = [("size", Value::mm(10.0)), ("piece", Value::Ref(Some(a)))];
    run(&mut s, "pattern.add_internal_circle", &circle).unwrap();
    run(&mut s, "pattern.copy", &[]).unwrap();
    lock(&mut s, a);
    set_selected_unchecked(&mut s, &[a]);
    let before = snapshot(&s);
    let error = run(&mut s, "pattern.paste", &[]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::Locked(a).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}
