// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the scene mod: the add commands, the transform command, the delete rule and the file
//! round trip.

use std::sync::Arc;

use glam::DVec3;
use seamwright_doc::scene::{KIND_CAPSULE, KIND_CONE, KIND_CUBE, KIND_SPHERE, default_values};
use seamwright_doc::{Document, KindId, Message, ObjectId, ParamName, ParamValues, Value};

use super::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_TRANSFORM, PANEL_OBJECTS,
};
use crate::builtin::{CMD_DELETE, CMD_OPEN, CMD_REDO, CMD_SAVE_AS, CMD_UNDO, builtin_registry};
use crate::fixtures::scratch_dir;
use crate::{CommandError, CommandId, PanelId, Selection, Session};

/// A session over the built-in registry with one new document active.
fn scene_session() -> Session {
    let registry = Arc::new(builtin_registry().unwrap());
    let mut session = Session::new(registry);
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// Runs the command `id` with `params`.
fn run(session: &mut Session, id: &str, params: &[(&str, Value)]) -> Result<(), CommandError> {
    let values: ParamValues = params
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect();
    session.run(&CommandId::parse(id).unwrap(), &values, None)
}

/// The active document.
fn document(session: &Session) -> &Document {
    session.active_document().unwrap().editor().document()
}

/// The ids of the objects of `kind` in the active document, ascending.
fn of_kind(session: &Session, kind: &str) -> Vec<ObjectId> {
    let kind = KindId::parse(kind).unwrap();
    document(session)
        .objects_of_kind(&kind)
        .map(|object| object.id())
        .collect()
}

/// The value of the parameter `name` of `id`.
fn value(session: &Session, id: ObjectId, name: &str) -> Value {
    document(session)
        .object(id)
        .unwrap()
        .value(&ParamName::new(name).unwrap())
        .unwrap()
        .clone()
}

/// The selected ids of the active document.
fn selected(session: &Session) -> Vec<ObjectId> {
    session
        .active_document()
        .unwrap()
        .selection()
        .ids()
        .to_vec()
}

/// A list of 3D values.
fn vectors(items: &[(f64, f64, f64)], make: fn(DVec3) -> Value) -> Value {
    Value::List(
        items
            .iter()
            .map(|(x, y, z)| make(DVec3::new(*x, *y, *z)))
            .collect(),
    )
}

/// A list of lengths in millimetres.
fn lengths(items: &[f64]) -> Value {
    Value::List(items.iter().map(|size| Value::mm(*size)).collect())
}

/// Adds one object of each kind in the order cone, cube, capsule, sphere and returns the ids.
fn add_all(session: &mut Session) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    for (command, kind) in [
        (CMD_ADD_CONE, KIND_CONE),
        (CMD_ADD_CUBE, KIND_CUBE),
        (CMD_ADD_CAPSULE, KIND_CAPSULE),
        (CMD_ADD_SPHERE, KIND_SPHERE),
    ] {
        run(session, command, &[]).unwrap();
        ids.push(of_kind(session, kind)[0]);
    }
    ids
}

/// Whether `error` is a refusal with the message key `key`.
fn refused_with(error: &CommandError, key: &str) -> bool {
    matches!(error, CommandError::Failed(message) if *message == Message::parse(key).unwrap())
}

/// Each add command inserts one object of its kind with the default values and selects it alone.
#[test]
fn each_add_command_adds_its_kind_at_the_origin_and_selects_it() {
    for (command, kind) in [
        (CMD_ADD_CONE, KIND_CONE),
        (CMD_ADD_CUBE, KIND_CUBE),
        (CMD_ADD_CAPSULE, KIND_CAPSULE),
        (CMD_ADD_SPHERE, KIND_SPHERE),
    ] {
        let mut session = scene_session();
        run(&mut session, command, &[]).unwrap();
        let added = of_kind(&session, kind);
        assert_eq!(added.len(), 1, "{command}");
        assert_eq!(document(&session).objects().count(), 1, "{command}");
        let expected = default_values(&KindId::parse(kind).unwrap()).unwrap();
        for (name, expected) in &expected {
            let found = document(&session)
                .object(added[0])
                .unwrap()
                .value(name)
                .unwrap();
            assert_eq!(found, expected, "{command} {name}");
        }
        assert_eq!(selected(&session), added, "{command}");
    }
}

/// An add runs, undoes to the document before it and redoes to the document after it.
#[test]
fn an_add_runs_undoes_and_redoes() {
    let mut session = scene_session();
    let before = document(&session).clone();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    let after = document(&session).clone();
    assert_ne!(after.content(), before.content());
    run(&mut session, CMD_UNDO, &[]).unwrap();
    assert_eq!(document(&session).content(), before.content());
    run(&mut session, CMD_REDO, &[]).unwrap();
    assert_eq!(document(&session).content(), after.content());
}

/// One transform sets the placement of every listed object, and one undo restores them all.
#[test]
fn transform_sets_every_listed_value_in_one_undo_step() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    run(&mut session, CMD_ADD_SPHERE, &[]).unwrap();
    let cone = of_kind(&session, KIND_CONE)[0];
    let sphere = of_kind(&session, KIND_SPHERE)[0];
    let before = document(&session).clone();
    let params = [
        ("objects", Value::RefList(vec![cone, sphere])),
        (
            "position",
            vectors(&[(10.0, 0.0, 0.0), (0.0, 0.0, 10.0)], Value::Point3),
        ),
        (
            "rotation",
            vectors(&[(0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], Value::Rotation),
        ),
        (
            "scale",
            Value::List(vec![Value::number(2.0), Value::number(3.0)]),
        ),
    ];
    run(&mut session, CMD_TRANSFORM, &params).unwrap();
    assert_eq!(
        value(&session, cone, "position"),
        Value::Point3(DVec3::new(10.0, 0.0, 0.0))
    );
    assert_eq!(
        value(&session, sphere, "position"),
        Value::Point3(DVec3::new(0.0, 0.0, 10.0))
    );
    assert_eq!(
        value(&session, cone, "rotation"),
        Value::Rotation(DVec3::new(0.0, 1.0, 0.0))
    );
    assert_eq!(
        value(&session, sphere, "rotation"),
        Value::Rotation(DVec3::new(0.0, 0.0, 1.0))
    );
    assert_eq!(value(&session, cone, "scale"), Value::number(2.0));
    assert_eq!(value(&session, sphere, "scale"), Value::number(3.0));
    run(&mut session, CMD_UNDO, &[]).unwrap();
    assert_eq!(document(&session).content(), before.content());
}

/// A size entry changes only an object whose kind has that size.
#[test]
fn transform_sets_a_size_only_on_kinds_that_have_it() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    let cone = of_kind(&session, KIND_CONE)[0];
    let cube = of_kind(&session, KIND_CUBE)[0];
    let cone_before = document(&session).object(cone).unwrap().clone();
    let params = [
        ("objects", Value::RefList(vec![cone, cube])),
        ("width", lengths(&[50.0, 60.0])),
    ];
    run(&mut session, CMD_TRANSFORM, &params).unwrap();
    assert_eq!(value(&session, cube, "width"), Value::mm(60.0));
    assert_eq!(*document(&session).object(cone).unwrap(), cone_before);
}

/// A list that is neither empty nor one entry per object refuses the run and changes nothing.
#[test]
fn transform_refuses_lists_of_the_wrong_length() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    let ids = [
        of_kind(&session, KIND_CONE)[0],
        of_kind(&session, KIND_CUBE)[0],
    ];
    let before = document(&session).clone();
    let params = [
        ("objects", Value::RefList(ids.to_vec())),
        ("scale", Value::List(vec![Value::number(2.0)])),
    ];
    let error = run(&mut session, CMD_TRANSFORM, &params).unwrap_err();
    assert!(refused_with(&error, "scene.transform_count"), "{error:?}");
    assert_eq!(document(&session).content(), before.content());
}

/// An object that is not a primitive refuses the run and changes nothing.
#[test]
fn transform_refuses_an_object_that_is_not_a_primitive() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    let size = [("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    run(&mut session, "pattern.create_rectangle", &size).unwrap();
    let piece = session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap();
    let cone = of_kind(&session, KIND_CONE)[0];
    let before = document(&session).clone();
    let params = [
        ("objects", Value::RefList(vec![cone, piece])),
        (
            "scale",
            Value::List(vec![Value::number(2.0), Value::number(2.0)]),
        ),
    ];
    let error = run(&mut session, CMD_TRANSFORM, &params).unwrap_err();
    assert!(
        refused_with(&error, "scene.transform_not_primitive"),
        "{error:?}"
    );
    assert_eq!(document(&session).content(), before.content());
}

/// One delete removes a piece and a primitive, and one undo brings both back.
#[test]
fn delete_removes_a_piece_and_a_primitive_in_one_undo_step() {
    let mut session = scene_session();
    let size = [("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    run(&mut session, "pattern.create_rectangle", &size).unwrap();
    let piece = session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    let cone = of_kind(&session, KIND_CONE)[0];
    let handle = session.active().unwrap();
    assert!(session.set_selection(handle, Selection::from_ids([piece, cone])));
    let before = document(&session).clone();
    run(&mut session, CMD_DELETE, &[]).unwrap();
    assert_eq!(document(&session).objects().count(), 0);
    run(&mut session, CMD_UNDO, &[]).unwrap();
    assert_eq!(document(&session).content(), before.content());
}

/// A document with one of each primitive at distinct placements saves and reopens equal.
#[test]
fn a_document_with_one_of_each_primitive_saves_and_reopens_equal() {
    let mut session = scene_session();
    let ids = add_all(&mut session);
    let params = [
        ("objects", Value::RefList(ids)),
        (
            "position",
            vectors(
                &[
                    (1.0, 2.0, 3.0),
                    (4.0, 5.0, 6.0),
                    (7.0, 8.0, 9.0),
                    (10.0, 11.0, 12.0),
                ],
                Value::Point3,
            ),
        ),
        (
            "rotation",
            vectors(
                &[
                    (0.1, 0.2, 0.3),
                    (0.4, 0.5, 0.6),
                    (0.7, 0.8, 0.9),
                    (1.0, 1.1, 1.2),
                ],
                Value::Rotation,
            ),
        ),
        (
            "scale",
            Value::List([1.5, 2.5, 0.5, 4.0].map(Value::number).to_vec()),
        ),
        ("radius", lengths(&[11.0, 12.0, 13.0, 14.0])),
        ("height", lengths(&[21.0, 22.0, 23.0, 24.0])),
    ];
    run(&mut session, CMD_TRANSFORM, &params).unwrap();
    let saved = document(&session).clone();
    let scratch = scratch_dir();
    let path = scratch.join("primitives.seamwright");
    run(
        &mut session,
        CMD_SAVE_AS,
        &[("path", Value::Path(path.clone()))],
    )
    .unwrap();
    run(&mut session, CMD_OPEN, &[("path", Value::Path(path))]).unwrap();
    assert_eq!(session.documents().count(), 2);
    assert_eq!(document(&session).content(), saved.content());
}

/// The mod registers its objects panel on the left.
#[test]
fn the_objects_panel_docks_left() {
    let registry = builtin_registry().unwrap();
    let panel = registry
        .panel(&PanelId::parse(PANEL_OBJECTS).unwrap())
        .unwrap();
    assert_eq!(panel.default_dock, crate::DockSide::Left);
}
