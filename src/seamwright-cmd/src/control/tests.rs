// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the control layer: reading calls from JSON, the changes between documents and the
//! channel that carries calls to the interface thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value as Json, json};

use super::json::{functions, request_from_json};
use super::{ControlError, ControlRequest, ObjectChanges, control_channel, object_changes};
use crate::fixtures::{geo_session, msg, pn};

/// One JSON example per function, in the order of functions().
fn examples() -> Vec<(&'static str, Json)> {
    vec![
        ("list_commands", json!({})),
        (
            "run_command",
            json!({ "command": "pattern.add_rect", "params": { "width": { "mm": 100.0 } } }),
        ),
        ("list_tools", json!({})),
        (
            "set_tool",
            json!({ "tool": "view3d.pin_tool", "on": true, "options": {} }),
        ),
        (
            "read_project",
            json!({ "objects": { "kind": "pattern.piece" } }),
        ),
        ("select", json!({ "project": 1, "objects": [2, 3] })),
        ("list_controls", json!({})),
        (
            "mouse",
            json!({ "click": { "at": [10, 20] }, "button": "primary", "modifiers": ["Shift"] }),
        ),
        ("keys", json!({ "press": "Mod+S" })),
        (
            "find_point",
            json!({ "cloth": { "piece": 2, "at": [5, 6] } }),
        ),
        ("picture", json!({ "panel": "canvas.pattern" })),
        ("wait", json!({ "until": "input_drawn", "limit_s": 5 })),
    ]
}

/// Every function in the list reads its own example, and every example names a function.
#[test]
fn every_function_reads_its_own_example() {
    let examples = examples();
    let names: Vec<&str> = functions().iter().map(|function| function.name).collect();
    assert_eq!(
        names,
        examples.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    for (name, example) in &examples {
        assert!(request_from_json(name, example).is_ok(), "{name}");
    }
}

/// A function that does not exist and a field that does not fit are named in the error.
#[test]
fn an_unknown_function_and_a_wrong_field_are_named() {
    assert_eq!(
        request_from_json("fly", &json!({})),
        Err(ControlError::UnknownFunction("fly".into()))
    );
    assert!(matches!(
        request_from_json("wait", &json!({"until": "input_drawn", "limit_s": 0})),
        Err(ControlError::BadRequest(m)) if m.contains("limit_s")
    ));
    assert!(matches!(
        request_from_json("list_tools", &json!({"extra": 1})),
        Err(ControlError::BadRequest(m)) if m.contains("extra")
    ));
}

/// Added, changed and removed objects are told apart by id and by value.
#[test]
fn object_changes_names_added_changed_and_removed() {
    let session = geo_session();
    let mut editor = session.new_editor();
    let note = seamwright_doc::KindId::parse("geo.note").unwrap();
    let values = |text: &str| {
        seamwright_doc::ParamValues::from([(pn("text"), seamwright_doc::Value::Text(text.into()))])
    };
    let label = msg("geo.add_note");
    let (a, b) = editor
        .edit(&label, None, |tx| {
            Ok::<_, seamwright_doc::EditError>((
                tx.insert(&note, values("a"))?,
                tx.insert(&note, values("b"))?,
            ))
        })
        .unwrap();
    let before = editor.document().clone();
    let c = editor
        .edit(&label, None, |tx| {
            tx.remove(a)?;
            tx.set(
                b,
                &pn("text"),
                seamwright_doc::Value::Text("changed".into()),
            )?;
            tx.insert(&note, values("c"))
        })
        .unwrap();
    assert_eq!(
        object_changes(&before, editor.document()),
        ObjectChanges {
            added: vec![c],
            changed: vec![b],
            removed: vec![a]
        }
    );
}

/// A send from another thread wakes the queue once per call and the calls come out oldest first.
#[test]
fn a_send_from_another_thread_wakes_the_queue_and_keeps_order() {
    let (handle, mut queue) = control_channel();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    queue.set_waker(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    std::thread::spawn(move || {
        handle.send(ControlRequest::ListTools, |_| {});
        handle.send(ControlRequest::ListCommands, |_| {});
    })
    .join()
    .unwrap();
    let taken: Vec<ControlRequest> = queue.take().into_iter().map(|call| call.request).collect();
    assert_eq!(
        (woken.load(Ordering::SeqCst), taken),
        (
            2,
            vec![ControlRequest::ListTools, ControlRequest::ListCommands]
        )
    );
    assert!(queue.take().is_empty());
}

/// Asking to release the held buttons and keys wakes the queue and is seen once.
#[test]
fn a_release_request_wakes_the_queue_and_is_seen_once() {
    let (handle, mut queue) = control_channel();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    queue.set_waker(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    assert!(!queue.take_release_held());
    handle.release_held();
    assert_eq!(woken.load(Ordering::SeqCst), 1);
    assert!(queue.take_release_held());
    assert!(!queue.take_release_held());
}
