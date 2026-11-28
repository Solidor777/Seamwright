// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the selection and lock commands.

use seamwright_doc::Value;
use seamwright_doc::pattern::PatternError;

use crate::CommandError;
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
