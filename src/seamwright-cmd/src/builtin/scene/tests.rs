// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the scene mod: the add commands, the transform command, the delete rule and the file
//! round trip.

use std::sync::Arc;

use glam::DVec3;
use seamwright_doc::scene::{
    KIND_CAPSULE, KIND_CONE, KIND_CUBE, KIND_SPHERE, KIND_VIEW, NamedView, default_values, view_of,
};
use seamwright_doc::view::{CameraPose, Projection, ViewCamera, ViewState};
use seamwright_doc::{
    Document, KindId, Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues,
    Value,
};

use super::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_DELETE_VIEW, CMD_RENAME_VIEW,
    CMD_SAVE_VIEW, CMD_TRANSFORM, CMD_UPDATE_VIEW, PANEL_OBJECTS,
};
use crate::builtin::{CMD_DELETE, CMD_OPEN, CMD_REDO, CMD_SAVE_AS, CMD_UNDO, builtin_mods};
use crate::fixtures::{pn, scratch_dir};
use crate::{
    CommandDef, CommandError, CommandId, Mod, PanelId, Registrar, Registry, RegistryError,
    Selection, Session,
};

/// A mod with one command that makes the view in its `view` parameter the applied view, as the
/// interface's apply command does.
struct ApplyMod;

impl Mod for ApplyMod {
    fn namespace(&self) -> &str {
        "probe"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let view = ParamDef {
            name: pn("view"),
            label: "View".to_owned(),
            tip: String::new(),
            ty: ParamType::Ref {
                kinds: Vec::new(),
                optional: false,
            },
            default: None,
        };
        let params = ParamSchema::new(vec![view]).unwrap().grouped_as_options();
        registrar.command(
            CommandDef::new(
                CommandId::parse("probe.apply").unwrap(),
                "Apply",
                |context, params| {
                    let Some(Value::Ref(id)) = params.get(&pn("view")) else {
                        panic!("the view parameter is a reference");
                    };
                    context.set_applied_view(*id);
                    Ok(())
                },
            )
            .with_params(params),
        )
    }
}

/// A session over the built-in mods and the apply probe with one new document active.
fn scene_session() -> Session {
    let mods = builtin_mods();
    let probe = ApplyMod;
    let all = mods
        .iter()
        .map(|a_mod| a_mod.as_ref())
        .chain([&probe as &dyn Mod]);
    let registry = Arc::new(Registry::from_mods(all).unwrap());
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

/// An object that is neither a primitive nor a piece refuses the run and changes nothing.
#[test]
fn transform_still_refuses_a_point() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CONE, &[]).unwrap();
    add_rectangle(&mut session);
    let point = of_kind(&session, "pattern.point")[0];
    let cone = of_kind(&session, KIND_CONE)[0];
    let before = document(&session).clone();
    let params = [
        ("objects", Value::RefList(vec![cone, point])),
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

/// A rectangular piece through the pattern command; returns its id.
fn add_rectangle(session: &mut Session) -> ObjectId {
    let size = [("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    run(session, "pattern.create_rectangle", &size).unwrap();
    session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap()
}

/// A transform sets a piece's position and rotation, and undo restores the document.
#[test]
fn transform_moves_and_turns_a_piece_and_undo_restores_it() {
    let mut session = scene_session();
    let piece = add_rectangle(&mut session);
    let before = document(&session).clone();
    let params = [
        ("objects", Value::RefList(vec![piece])),
        ("position", vectors(&[(10.0, 20.0, 30.0)], Value::Point3)),
        ("rotation", vectors(&[(0.1, 0.2, 0.3)], Value::Rotation)),
    ];
    run(&mut session, CMD_TRANSFORM, &params).unwrap();
    assert_eq!(
        value(&session, piece, "position"),
        Value::Point3(DVec3::new(10.0, 20.0, 30.0))
    );
    assert_eq!(
        value(&session, piece, "rotation"),
        Value::Rotation(DVec3::new(0.1, 0.2, 0.3))
    );
    run(&mut session, CMD_UNDO, &[]).unwrap();
    assert_eq!(document(&session).content(), before.content());
}

/// A scale or size entry is skipped for a piece while a cube beside it takes it.
#[test]
fn transform_skips_scale_and_size_entries_for_a_piece() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    let piece = add_rectangle(&mut session);
    let cube = of_kind(&session, KIND_CUBE)[0];
    let piece_before = document(&session).object(piece).unwrap().clone();
    let params = [
        ("objects", Value::RefList(vec![cube, piece])),
        (
            "scale",
            Value::List(vec![Value::number(2.0), Value::number(2.0)]),
        ),
        ("width", lengths(&[50.0, 60.0])),
    ];
    run(&mut session, CMD_TRANSFORM, &params).unwrap();
    assert_eq!(value(&session, cube, "scale"), Value::number(2.0));
    assert_eq!(value(&session, cube, "width"), Value::mm(50.0));
    assert_eq!(*document(&session).object(piece).unwrap(), piece_before);
}

/// A locked primitive among the targets refuses the whole delete and removes nothing.
#[test]
fn delete_refuses_a_locked_primitive_and_removes_nothing() {
    let mut session = scene_session();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    run(&mut session, CMD_ADD_SPHERE, &[]).unwrap();
    let cube = of_kind(&session, KIND_CUBE)[0];
    let sphere = of_kind(&session, KIND_SPHERE)[0];
    run(
        &mut session,
        "pattern.lock",
        &[("objects", Value::RefList(vec![cube]))],
    )
    .unwrap();
    let handle = session.active().unwrap();
    assert!(session.set_selection(handle, Selection::from_ids([cube, sphere])));
    let steps = session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len();
    let error = run(&mut session, CMD_DELETE, &[]).unwrap_err();
    assert!(refused_with(&error, "scene.locked"));
    assert!(document(&session).object(cube).is_some());
    assert!(document(&session).object(sphere).is_some());
    let now = session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len();
    assert_eq!(now, steps);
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
    let registry = crate::builtin::builtin_registry().unwrap();
    let panel = registry
        .panel(&PanelId::parse(PANEL_OBJECTS).unwrap())
        .unwrap();
    assert_eq!(panel.default_dock, crate::DockSide::Left);
}

/// A top camera pose in orthographic projection.
fn top_pose() -> CameraPose {
    CameraPose {
        eye: DVec3::new(0.0, 5000.0, 0.0),
        target: DVec3::ZERO,
        up: DVec3::NEG_Z,
        pivot: DVec3::ZERO,
        projection: Projection::Orthographic { height: 3000.0 },
    }
}

/// A front camera pose in orthographic projection.
fn front_pose() -> CameraPose {
    CameraPose {
        eye: DVec3::new(0.0, 900.0, 5000.0),
        target: DVec3::new(0.0, 900.0, 0.0),
        up: DVec3::Y,
        pivot: DVec3::ZERO,
        projection: Projection::Orthographic { height: 2400.0 },
    }
}

/// A free camera pose in perspective projection.
fn free_pose() -> CameraPose {
    CameraPose {
        eye: DVec3::new(800.0, 600.0, 1200.0),
        target: DVec3::new(0.0, 300.0, 0.0),
        up: DVec3::Y,
        pivot: DVec3::new(0.0, 300.0, 0.0),
        projection: Projection::Perspective { fov_y: 0.7 },
    }
}

/// Makes `camera` at `pose` the active camera of the active document.
fn activate(session: &mut Session, camera: ViewCamera, pose: CameraPose) {
    let handle = session.active().unwrap();
    let mut state = ViewState::new();
    state.set_active(camera, pose);
    assert!(session.set_view_state(handle, state));
}

/// The named views of the active document with their ids, in id order.
fn views(session: &Session) -> Vec<(ObjectId, NamedView)> {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    document(session)
        .objects_of_kind(&kind)
        .map(|object| (object.id(), view_of(object).unwrap()))
        .collect()
}

/// The names of the named views of the active document, in id order.
fn view_names(session: &Session) -> Vec<String> {
    views(session)
        .into_iter()
        .map(|(_, view)| view.name)
        .collect()
}

/// Makes `view` the applied view of the active document.
fn apply(session: &mut Session, view: ObjectId) {
    run(session, "probe.apply", &[("view", Value::Ref(Some(view)))]).unwrap();
}

/// The applied view of the active document.
fn applied(session: &Session) -> Option<ObjectId> {
    session.active_document().unwrap().applied_view()
}

/// The number of steps the active document can undo.
fn undo_len(session: &Session) -> usize {
    session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len()
}

/// A session with a front view saved and applied, and the free camera active at another pose.
fn applied_front_view() -> (Session, ObjectId) {
    let mut session = scene_session();
    activate(&mut session, ViewCamera::Front, front_pose());
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    let view = views(&session)[0].0;
    apply(&mut session, view);
    activate(&mut session, ViewCamera::Free, free_pose());
    (session, view)
}

/// Saving stores the active camera and its pose as "View 1" in one undo step.
#[test]
fn save_view_adds_view_1_from_the_active_camera() {
    let mut session = scene_session();
    activate(&mut session, ViewCamera::Top, top_pose());
    let steps = undo_len(&session);
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    let saved = views(&session);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].1.name, "View 1");
    assert_eq!(
        (saved[0].1.camera, saved[0].1.pose),
        (ViewCamera::Top, top_pose())
    );
    assert_eq!(undo_len(&session), steps + 1);
}

/// The new name uses the smallest number no view's name has.
#[test]
fn save_view_takes_the_first_free_number() {
    let mut session = scene_session();
    for _ in 0..3 {
        run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    }
    let second = views(&session)[1].0;
    apply(&mut session, second);
    run(&mut session, CMD_DELETE_VIEW, &[]).unwrap();
    assert_eq!(view_names(&session), ["View 1", "View 3"]);
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    assert_eq!(view_names(&session), ["View 1", "View 3", "View 2"]);
}

/// Saving changes neither the applied view nor the selection.
#[test]
fn save_view_leaves_the_applied_view() {
    let (mut session, first) = applied_front_view();
    run(&mut session, CMD_ADD_CUBE, &[]).unwrap();
    let chosen = selected(&session);
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    assert_eq!(applied(&session), Some(first));
    assert_eq!(selected(&session), chosen);
}

/// Update writes the active camera and its pose into the applied view and keeps its name.
#[test]
fn update_view_writes_the_active_camera_into_the_applied_view() {
    let (mut session, view) = applied_front_view();
    run(&mut session, CMD_UPDATE_VIEW, &[]).unwrap();
    let (_, updated) = views(&session)
        .into_iter()
        .find(|(id, _)| *id == view)
        .unwrap();
    assert_eq!(
        (updated.camera, updated.pose),
        (ViewCamera::Free, free_pose())
    );
    assert_eq!(updated.name, "View 1");
}

/// Rename gives the applied view the typed name.
#[test]
fn rename_view_renames_the_applied_view() {
    let (mut session, _) = applied_front_view();
    let name = [("name", Value::Text("Back three quarter".to_owned()))];
    run(&mut session, CMD_RENAME_VIEW, &name).unwrap();
    assert_eq!(view_names(&session), ["Back three quarter"]);
}

/// Delete removes the applied view and clears it.
#[test]
fn delete_view_removes_the_applied_view_and_clears_it() {
    let (mut session, _) = applied_front_view();
    run(&mut session, CMD_DELETE_VIEW, &[]).unwrap();
    assert!(views(&session).is_empty());
    assert_eq!(applied(&session), None);
}

/// With no applied view the three commands are disabled and say why.
#[test]
fn update_rename_and_delete_are_disabled_with_no_applied_view() {
    let mut session = scene_session();
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    for command in [CMD_UPDATE_VIEW, CMD_RENAME_VIEW, CMD_DELETE_VIEW] {
        let id = CommandId::parse(command).unwrap();
        assert!(!session.is_enabled(&id), "{command}");
        let reason = session.disabled_reason(&id).unwrap();
        assert_eq!(reason, Message::parse("scene.no_applied_view").unwrap());
    }
    let first = views(&session)[0].0;
    apply(&mut session, first);
    for command in [CMD_UPDATE_VIEW, CMD_RENAME_VIEW, CMD_DELETE_VIEW] {
        assert!(
            session.is_enabled(&CommandId::parse(command).unwrap()),
            "{command}"
        );
    }
}

/// Undoing the save of the applied view removes it, so nothing is applied and the commands turn
/// off.
#[test]
fn undoing_the_save_of_the_applied_view_clears_the_applied_view() {
    let mut session = scene_session();
    run(&mut session, CMD_SAVE_VIEW, &[]).unwrap();
    let view = views(&session)[0].0;
    apply(&mut session, view);
    assert_eq!(applied(&session), Some(view));
    run(&mut session, CMD_UNDO, &[]).unwrap();
    assert_eq!(applied(&session), None);
    assert!(!session.is_enabled(&CommandId::parse(CMD_UPDATE_VIEW).unwrap()));
}

/// Each command is one undo step, and one undo restores the document.
#[test]
fn each_named_view_command_runs_undoes_and_compares() {
    let rename = [("name", Value::Text("Renamed".to_owned()))];
    let cases: [(&str, &[(&str, Value)]); 4] = [
        (CMD_SAVE_VIEW, &[]),
        (CMD_UPDATE_VIEW, &[]),
        (CMD_RENAME_VIEW, &rename),
        (CMD_DELETE_VIEW, &[]),
    ];
    for (command, params) in cases {
        let (mut session, _) = applied_front_view();
        let before = document(&session).clone();
        let steps = undo_len(&session);
        run(&mut session, command, params).unwrap();
        assert_ne!(document(&session).content(), before.content(), "{command}");
        assert_eq!(undo_len(&session), steps + 1, "{command}");
        run(&mut session, CMD_UNDO, &[]).unwrap();
        assert_eq!(document(&session).content(), before.content(), "{command}");
    }
}

/// Two open documents each keep their own applied view.
#[test]
fn each_open_document_keeps_its_own_applied_view() {
    let (mut session, view) = applied_front_view();
    let first = session.active().unwrap();
    let editor = session.new_editor();
    let second = session.add_document(editor, None, Vec::new());
    assert_eq!(applied(&session), None);
    assert!(!session.is_enabled(&CommandId::parse(CMD_DELETE_VIEW).unwrap()));
    session.set_active(first);
    assert_eq!(applied(&session), Some(view));
    session.set_active(second);
    assert_eq!(applied(&session), None);
}
