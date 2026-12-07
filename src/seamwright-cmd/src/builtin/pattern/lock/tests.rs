// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the unlock command.

use seamwright_doc::scene::is_locked;
use seamwright_doc::{ObjectId, Value};

use crate::Session;
use crate::builtin::pattern::fixtures::{
    document, geometry, pattern_session, run, selected, snapshot, undo, undo_len,
};

/// The piece id of the only piece of the active document, and that session, after creating one
/// rectangle.
fn one_piece() -> (Session, ObjectId) {
    let mut s = pattern_session();
    let size = [("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    run(&mut s, "pattern.create_rectangle", &size).unwrap();
    let id = geometry(&s).pieces()[0].id;
    (s, id)
}

/// Locks `id` through the property command.
fn lock(s: &mut Session, id: ObjectId) {
    let params = [
        ("objects", Value::RefList(vec![id])),
        ("param", Value::Text("locked".to_owned())),
        ("value", Value::Bool(true)),
        ("component", Value::Choice("whole".to_owned())),
    ];
    run(s, "seamwright.set_param", &params).unwrap();
}

/// Unlocking a locked piece clears the flag, is one undo step, and undo restores the lock.
#[test]
fn unlock_clears_the_flag_in_one_undo_step() {
    let (mut s, id) = one_piece();
    lock(&mut s, id);
    assert!(geometry(&s).is_locked(id));
    let locked = snapshot(&s);
    run(
        &mut s,
        "pattern.unlock",
        &[("objects", Value::RefList(vec![id]))],
    )
    .unwrap();
    assert!(!geometry(&s).is_locked(id));
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), locked.content());
}

/// An empty list records no undo step.
#[test]
fn unlock_of_nothing_records_nothing() {
    let (mut s, _) = one_piece();
    let before = snapshot(&s);
    let undo_len = s.active_document().unwrap().editor().history().undo_len();
    run(
        &mut s,
        "pattern.unlock",
        &[("objects", Value::RefList(Vec::new()))],
    )
    .unwrap();
    assert_eq!(snapshot(&s).content(), before.content());
    let now = s.active_document().unwrap().editor().history().undo_len();
    assert_eq!(now, undo_len);
}

/// An object that is not in the document refuses the run and changes nothing.
#[test]
fn unlock_of_an_unknown_object_is_refused() {
    let (mut s, _) = one_piece();
    let before = snapshot(&s);
    let unknown = ObjectId::from_raw(9_999).unwrap();
    let result = run(
        &mut s,
        "pattern.unlock",
        &[("objects", Value::RefList(vec![unknown]))],
    );
    assert!(result.is_err());
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Lock and unlock take a primitive, each as one undo step.
#[test]
fn lock_and_unlock_take_a_primitive() {
    let mut s = pattern_session();
    run(&mut s, "scene.add_sphere", &[]).unwrap();
    let sphere = selected(&s)[0];
    let objects = [("objects", Value::RefList(vec![sphere]))];
    let steps = undo_len(&s);
    run(&mut s, "pattern.lock", &objects).unwrap();
    assert!(is_locked(document(&s).object(sphere).unwrap()));
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, "pattern.unlock", &objects).unwrap();
    assert!(!is_locked(document(&s).object(sphere).unwrap()));
    assert_eq!(undo_len(&s), steps + 2);
}
