// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the selection and lock commands.

use seamwright_doc::pattern::PatternError;
use seamwright_doc::scene::is_locked;
use seamwright_doc::{ObjectId, Value};

use crate::CommandError;
use crate::Session;
use crate::builtin::pattern::fixtures::{document, geometry, piece_200x100};
use crate::builtin::pattern::fixtures::{
    lock, pattern_session, piece_locked, run, selected, set_selected, set_selected_unchecked,
    snapshot, three_pieces, three_pieces_named, undo, undo_len,
};

/// Select all and invert skip locked pieces and record no undo step.
#[test]
fn select_all_and_invert_skip_locked_pieces() {
    let mut s = pattern_session();
    let (a, b, c) = three_pieces(&mut s);
    lock(&mut s, c);
    run(&mut s, "pattern.select_all_pieces", &[]).unwrap();
    assert_eq!(selected(&s), vec![a, b]);
    set_selected(&mut s, &[a]);
    run(&mut s, "pattern.invert_selection", &[]).unwrap();
    assert_eq!(selected(&s), vec![b]);
    assert_eq!(undo_len(&s), 4);
}

/// Select same matches the primary's value and refuses a parameter the kind lacks.
#[test]
fn select_same_matches_the_primary_value() {
    let mut s = pattern_session();
    let (a, b, c) = three_pieces_named(&mut s, ["Sleeve", "Back", "Sleeve"]);
    set_selected(&mut s, &[a]);
    run(
        &mut s,
        "pattern.select_same",
        &[("param", Value::Text("name".into()))],
    )
    .unwrap();
    assert_eq!(selected(&s), vec![a, c]);
    let err = run(
        &mut s,
        "pattern.select_same",
        &[("param", Value::Text("colour".into()))],
    )
    .unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_bad_value"));
    assert!(!selected(&s).contains(&b));
}

/// Select same with nothing selected is refused and changes nothing.
#[test]
fn select_same_without_a_primary_is_refused() {
    let mut s = pattern_session();
    three_pieces(&mut s);
    set_selected(&mut s, &[]);
    let err = run(
        &mut s,
        "pattern.select_same",
        &[("param", Value::Text("name".into()))],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::NothingSelected.message())
    );
}

/// A locked object in the selection refuses the whole lock command.
#[test]
fn locked_targets_refuse_the_whole_command() {
    let mut s = pattern_session();
    let (a, b, _) = three_pieces(&mut s);
    lock(&mut s, b);
    let before = snapshot(&s);
    set_selected_unchecked(&mut s, &[a, b]);
    let err = run(&mut s, "pattern.lock_selection", &[]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::Locked(b).message()));
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Locking the selection is one undo step that undo restores, and clears the selection.
#[test]
fn lock_selection_locks_and_clears() {
    let mut s = pattern_session();
    let (a, b, _) = three_pieces(&mut s);
    let before = snapshot(&s);
    set_selected(&mut s, &[a, b]);
    run(&mut s, "pattern.lock_selection", &[]).unwrap();
    assert!(piece_locked(&s, a) && piece_locked(&s, b));
    assert!(selected(&s).is_empty());
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Locking listed objects is one undo step.
#[test]
fn lock_locks_the_listed_objects() {
    let mut s = pattern_session();
    let (a, _, _) = three_pieces(&mut s);
    let before = snapshot(&s);
    run(
        &mut s,
        "pattern.lock",
        &[("objects", Value::RefList(vec![a]))],
    )
    .unwrap();
    assert!(piece_locked(&s, a));
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Lock all and unlock all work by category, and unlock all with nothing locked records nothing.
#[test]
fn lock_and_unlock_by_category() {
    let mut s = pattern_session();
    let (a, _, _) = three_pieces(&mut s);
    let before = snapshot(&s);
    run(
        &mut s,
        "pattern.lock_all",
        &[("category", Value::Choice("pieces".into()))],
    )
    .unwrap();
    assert!(piece_locked(&s, a));
    run(&mut s, "pattern.unlock_all", &[]).unwrap();
    assert!(!piece_locked(&s, a));
    assert_eq!(snapshot(&s).content(), before.content());
    let steps = undo_len(&s);
    run(&mut s, "pattern.unlock_all", &[]).unwrap();
    assert_eq!(undo_len(&s), steps);
}

/// Unlock all by category clears only that category.
#[test]
fn unlock_all_by_category_leaves_other_categories() {
    let mut s = pattern_session();
    let (a, _, _) = three_pieces(&mut s);
    run(
        &mut s,
        "pattern.lock_all",
        &[("category", Value::Choice("pieces".into()))],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.unlock_all",
        &[("category", Value::Choice("guides".into()))],
    )
    .unwrap();
    assert!(piece_locked(&s, a));
    run(
        &mut s,
        "pattern.unlock_all",
        &[("category", Value::Choice("pieces".into()))],
    )
    .unwrap();
    assert!(!piece_locked(&s, a));
}

/// Whether the primitive `id` carries the locked flag.
fn primitive_locked(s: &Session, id: ObjectId) -> bool {
    is_locked(document(s).object(id).unwrap())
}

/// Adds a primitive with the command `add` and returns it, selected.
fn add_primitive(s: &mut Session, add: &str) -> ObjectId {
    run(s, add, &[]).unwrap();
    selected(s)[0]
}

/// Lock selected locks a selected cube, clears the selection and is one undo step.
#[test]
fn lock_selected_locks_a_selected_cube_and_clears_the_selection() {
    let mut s = pattern_session();
    let cube = add_primitive(&mut s, "scene.add_cube");
    let steps = undo_len(&s);
    run(&mut s, "pattern.lock_selection", &[]).unwrap();
    assert!(primitive_locked(&s, cube));
    assert!(selected(&s).is_empty());
    assert_eq!(undo_len(&s), steps + 1);
    undo(&mut s);
    assert!(!primitive_locked(&s, cube));
}

/// Lock selected refuses a cube that is already locked and records nothing.
#[test]
fn lock_selected_refuses_a_locked_cube() {
    let mut s = pattern_session();
    let cube = add_primitive(&mut s, "scene.add_cube");
    run(
        &mut s,
        "pattern.lock",
        &[("objects", Value::RefList(vec![cube]))],
    )
    .unwrap();
    set_selected_unchecked(&mut s, &[cube]);
    let steps = undo_len(&s);
    let err = run(&mut s, "pattern.lock_selection", &[]).unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::Locked(cube).message())
    );
    assert_eq!(undo_len(&s), steps);
}

/// A piece, a cube and a capsule, in that order of creation.
fn piece_cube_capsule(s: &mut Session) -> (ObjectId, ObjectId, ObjectId) {
    let piece = piece_200x100(s);
    let cube = add_primitive(s, "scene.add_cube");
    let capsule = add_primitive(s, "scene.add_capsule");
    (piece, cube, capsule)
}

/// Lock all by the category primitives locks every primitive and no piece, in one undo step.
#[test]
fn lock_all_primitives_locks_every_primitive_and_no_piece() {
    let mut s = pattern_session();
    let (piece, cube, capsule) = piece_cube_capsule(&mut s);
    let steps = undo_len(&s);
    let category = [("category", Value::Choice("primitives".into()))];
    run(&mut s, "pattern.lock_all", &category).unwrap();
    assert!(primitive_locked(&s, cube) && primitive_locked(&s, capsule));
    assert!(!geometry(&s).is_locked(piece));
    assert_eq!(undo_len(&s), steps + 1);
}

/// Lock all by the category pieces leaves the primitives unlocked.
#[test]
fn lock_all_pieces_leaves_primitives_unlocked() {
    let mut s = pattern_session();
    let (piece, cube, capsule) = piece_cube_capsule(&mut s);
    let category = [("category", Value::Choice("pieces".into()))];
    run(&mut s, "pattern.lock_all", &category).unwrap();
    assert!(geometry(&s).is_locked(piece));
    assert!(!primitive_locked(&s, cube) && !primitive_locked(&s, capsule));
}

/// Unlock all by primitives clears only primitives; unlock all by all clears everything.
#[test]
fn unlock_all_primitives_and_all_unlock_primitives() {
    let mut s = pattern_session();
    let (piece, cube, capsule) = piece_cube_capsule(&mut s);
    let objects = [("objects", Value::RefList(vec![piece, cube, capsule]))];
    run(&mut s, "pattern.lock", &objects).unwrap();
    let primitives = [("category", Value::Choice("primitives".into()))];
    run(&mut s, "pattern.unlock_all", &primitives).unwrap();
    assert!(!primitive_locked(&s, cube) && !primitive_locked(&s, capsule));
    assert!(geometry(&s).is_locked(piece));
    run(&mut s, "pattern.lock_all", &primitives).unwrap();
    assert!(primitive_locked(&s, cube) && primitive_locked(&s, capsule));
    run(&mut s, "pattern.unlock_all", &[]).unwrap();
    assert!(!primitive_locked(&s, cube) && !primitive_locked(&s, capsule));
    assert!(!geometry(&s).is_locked(piece));
}
