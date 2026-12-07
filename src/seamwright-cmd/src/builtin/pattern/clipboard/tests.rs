// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the copy, paste and mirror paste commands.

use glam::{DVec2, DVec3, dvec2};
use seamwright_doc::pattern::PatternError;
use seamwright_doc::scene::SceneKinds;
use seamwright_doc::{ObjectId, Value};

use crate::builtin::pattern::fixtures::piece_200x100;
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, bezier_triangle, bounds, first_segment, handle_start,
    internals_len, lock, pattern_session, rect, run, selected, set_selected,
    set_selected_unchecked, snapshot, undo, undo_len,
};
use crate::{CommandError, Session, ToolId};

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

/// Adds a cube placed at (300, 100, -50) mm, rotated 0.4 rad about y, and returns it.
fn placed_cube(s: &mut crate::Session) -> ObjectId {
    run(s, "scene.add_cube", &[]).unwrap();
    let cube = s.active_document().unwrap().selection().primary().unwrap();
    let params = [
        ("objects", Value::RefList(vec![cube])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(300.0, 100.0, -50.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(0.0, 0.4, 0.0))]),
        ),
    ];
    run(s, "scene.transform", &params).unwrap();
    cube
}

/// Every cube of the active document except those in `skip`.
fn other_cubes(s: &crate::Session, skip: &[ObjectId]) -> Vec<ObjectId> {
    let cube = SceneKinds::new().cube;
    let mut found: Vec<ObjectId> = s
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects()
        .filter(|object| *object.kind() == cube && !skip.contains(&object.id()))
        .map(|object| object.id())
        .collect();
    found.sort();
    found
}

/// The parameter values of the object `id`.
fn values_of(s: &crate::Session, id: ObjectId) -> seamwright_doc::ParamValues {
    s.active_document()
        .unwrap()
        .editor()
        .document()
        .object(id)
        .unwrap()
        .values()
        .clone()
}

/// A pasted cube has the values of its original and is the selection.
#[test]
fn a_pasted_cube_lands_on_its_original_and_is_selected() {
    let mut s = pattern_session();
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    let steps = undo_len(&s);
    run(&mut s, "pattern.paste", &[]).unwrap();
    assert_eq!(undo_len(&s), steps + 1);
    let copies = other_cubes(&s, &[cube]);
    assert_eq!(copies.len(), 1);
    assert_eq!(values_of(&s, copies[0]), values_of(&s, cube));
    assert_eq!(selected(&s), copies);
}

/// A piece moves 10 mm right and 10 mm down while the cube stays on its original, in one step.
#[test]
fn a_piece_and_a_cube_paste_together_in_one_undo_step() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[piece, cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    let before = snapshot(&s);
    let steps = undo_len(&s);
    run(&mut s, "pattern.paste", &[]).unwrap();
    assert_eq!(undo_len(&s), steps + 1);
    let chosen = selected(&s);
    assert_eq!(chosen.len(), 2);
    let copy_cube = other_cubes(&s, &[cube])[0];
    assert_eq!(values_of(&s, copy_cube), values_of(&s, cube));
    let copy_piece = *chosen.iter().find(|&&id| id != copy_cube).unwrap();
    assert_point_close(
        bounds(&s, copy_piece).min,
        bounds(&s, piece).min + dvec2(10.0, -10.0),
        1e-9,
    );
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Count, interval and angle never move a primitive.
#[test]
fn every_copy_of_a_primitive_lands_on_its_original() {
    let mut s = pattern_session();
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    let params = [
        ("count", Value::Int(3)),
        ("interval", Value::mm(50.0)),
        ("angle", Value::rad(0.0)),
    ];
    run(&mut s, "pattern.paste", &params).unwrap();
    let copies = other_cubes(&s, &[cube]);
    assert_eq!(copies.len(), 3);
    for copy in copies {
        assert_eq!(
            values_of(&s, copy).get(&seamwright_doc::ParamName::new("position").unwrap()),
            Some(&Value::Point3(DVec3::new(300.0, 100.0, -50.0)))
        );
    }
}

/// A selected primitive takes the place of selected internal contours in a copy.
#[test]
fn copy_takes_primitives_before_internal_contours() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let circle = [("size", Value::mm(10.0)), ("piece", Value::Ref(Some(a)))];
    run(&mut s, "pattern.add_internal_circle", &circle).unwrap();
    let internal = selected(&s)[0];
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[internal, cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert_eq!(s.clipboard().unwrap().roots(), [cube]);
}

/// A locked cube pastes locked.
#[test]
fn a_locked_cube_pastes_locked() {
    let mut s = pattern_session();
    let cube = placed_cube(&mut s);
    lock(&mut s, cube);
    set_selected_unchecked(&mut s, &[cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    run(&mut s, "pattern.paste", &[]).unwrap();
    let copy = other_cubes(&s, &[cube])[0];
    assert_eq!(
        values_of(&s, copy).get(&seamwright_doc::ParamName::new("locked").unwrap()),
        Some(&Value::Bool(true))
    );
}

/// A mirror paste of a cube is refused and changes nothing.
#[test]
fn mirror_paste_of_a_cube_is_refused() {
    let mut s = pattern_session();
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    let before = snapshot(&s);
    let steps = undo_len(&s);
    let error = run(&mut s, "pattern.mirror_paste", &[]).unwrap_err();
    let wrong = PatternError::WrongKind {
        object: cube,
        expected: "piece",
    };
    assert_eq!(error, CommandError::Failed(wrong.message()));
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(undo_len(&s), steps);
}

/// Whether the paste tool says it can finish without a click for the session's clipboard.
fn paste_finishes_without_click(s: &Session) -> bool {
    let id = ToolId::parse("pattern.paste_here").unwrap();
    let def = s.registry().tool(&id).unwrap();
    (def.finishes_without_click)(s)
}

/// The paste tool finishes without a click for a clipboard of only primitives, and waits for one
/// for an empty clipboard, a piece, or a piece and a cube together.
#[test]
fn the_paste_tool_finishes_without_a_click_only_for_a_clipboard_of_primitives() {
    let mut s = pattern_session();
    assert!(!paste_finishes_without_click(&s));
    let piece = piece_200x100(&mut s);
    let cube = placed_cube(&mut s);
    set_selected(&mut s, &[cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert!(paste_finishes_without_click(&s));
    set_selected(&mut s, &[piece]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert!(!paste_finishes_without_click(&s));
    set_selected(&mut s, &[piece, cube]);
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert!(!paste_finishes_without_click(&s));
}
