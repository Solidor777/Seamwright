// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the document commands: each runs, is undone, and the document is compared.

use glam::{DVec2, DVec3};
use seamwright_doc::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState};
use seamwright_doc::{Document, GestureId, KindId, KindSchema, Namespace, ObjectId, QualifiedName};

use super::*;
use crate::builtin::builtin_registry;
use crate::fixtures::{GeoMod, kind_grouped, msg, pn, scratch_dir};
use crate::{Registry, ToolError, ToolId, ToolInput};

/// Runs the command `id` with `params` and no gesture.
fn run(s: &mut Session, id: &str, params: ParamValues) -> Result<(), CommandError> {
    s.run(&CommandId::parse(id).unwrap(), &params, None)
}

/// The parameters of a command that takes the file path `p`.
fn path_param(p: &Path) -> ParamValues {
    ParamValues::from([(pn(PATH), Value::Path(p.to_owned()))])
}

/// The parameters of the close command, allowing unsaved changes to be lost if `yes`.
fn discard(yes: bool) -> ParamValues {
    ParamValues::from([(pn(DISCARD), Value::Bool(yes))])
}

/// A copy of the active document.
fn content(s: &Session) -> Document {
    s.active_document().unwrap().editor().document().clone()
}

/// The names of the entries of the folder `dir`.
fn names_in(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).unwrap();
    let names = entries.map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
    names.collect()
}

/// A session with one new document holding one note, and the document before and after the
/// note was added.
fn session_with_note() -> (Session, Document, Document) {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod]).unwrap();
    let mut s = Session::new(Arc::new(registry));
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    let before = content(&s);
    run(&mut s, "geo.add_note", ParamValues::new()).unwrap();
    let after = content(&s);
    (s, before, after)
}

/// A session with one new document holding `n` markers, the markers' ids in order, and the
/// document after they were added. Marker `i` sits at (10 i, 100 + i) millimetres.
fn session_with_markers(n: usize) -> (Session, Vec<ObjectId>, Document) {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod]).unwrap();
    let mut s = Session::new(Arc::new(registry));
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    for i in 0..n {
        let at = DVec2::new(10.0 * i as f64, 100.0 + i as f64);
        let params = ParamValues::from([(pn("at"), Value::Point(at))]);
        run(&mut s, "geo.add_marker", params).unwrap();
    }
    let document = content(&s);
    let ids = document.objects().map(|object| object.id()).collect();
    (s, ids, document)
}

/// The parameters of the set-property command.
fn set_params(ids: &[ObjectId], param: &str, value: Value, component: &str) -> ParamValues {
    ParamValues::from([
        (pn(OBJECTS), Value::RefList(ids.to_vec())),
        (pn(PARAM), Value::Text(param.into())),
        (pn(VALUE), value),
        (pn(COMPONENT), Value::Choice(component.into())),
    ])
}

/// The value of the parameter `param` of the object `id` in the active document.
fn value_of(s: &Session, id: ObjectId, param: &str) -> Value {
    let document = s.active_document().unwrap().editor().document();
    document
        .object(id)
        .unwrap()
        .value(&pn(param))
        .unwrap()
        .clone()
}

/// The number of undo steps of the active document.
fn undo_len(s: &Session) -> usize {
    s.active_document().unwrap().editor().history().undo_len()
}

/// The fixture's add-marker command inserts one marker with its defaults, and undo removes it.
#[test]
fn add_marker_inserts_one_marker_that_undo_removes() {
    let (mut s, _, before) = session_with_markers(0);
    run(&mut s, "geo.add_marker", ParamValues::new()).unwrap();
    let id = content(&s).objects().next().unwrap().id();
    assert_eq!(value_of(&s, id, "at"), Value::Point(DVec2::ZERO));
    assert_eq!(value_of(&s, id, "size"), Value::mm(10.0));
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// One run sets the value on every listed object, and one undo takes it back from all of them.
#[test]
fn set_param_sets_every_object_in_one_undo_step() {
    let (mut s, ids, before) = session_with_markers(3);
    let steps = undo_len(&s);
    run(
        &mut s,
        CMD_SET_PARAM,
        set_params(&ids, "size", Value::mm(25.0), "whole"),
    )
    .unwrap();
    for id in &ids {
        assert_eq!(value_of(&s, *id, "size"), Value::mm(25.0));
    }
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// Editing one coordinate of a point sets it on each object and keeps the object's other one.
#[test]
fn component_edit_keeps_each_objects_other_coordinate() {
    let (mut s, ids, before) = session_with_markers(3);
    run(
        &mut s,
        CMD_SET_PARAM,
        set_params(&ids, "at", Value::mm(5.0), "x"),
    )
    .unwrap();
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            value_of(&s, *id, "at"),
            Value::Point(DVec2::new(5.0, 100.0 + i as f64))
        );
    }
    run(
        &mut s,
        CMD_SET_PARAM,
        set_params(&ids, "at", Value::mm(-2.0), "y"),
    )
    .unwrap();
    assert_eq!(
        value_of(&s, ids[1], "at"),
        Value::Point(DVec2::new(5.0, -2.0))
    );
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// A bad name, a coordinate edit of a non-point or with a non-length, and a value outside the
/// schema are each refused, with no change and no undo step.
#[test]
fn set_param_refuses_bad_input_and_leaves_the_document_unchanged() {
    let (mut s, ids, before) = session_with_markers(2);
    let steps = undo_len(&s);
    let bad = [
        set_params(&ids, "Not A Name", Value::mm(1.0), "whole"),
        set_params(&ids, "size", Value::mm(1.0), "x"),
        set_params(&ids, "at", Value::rad(1.0), "x"),
        set_params(&ids, "size", Value::Text("wide".into()), "whole"),
        set_params(&ids, "size", Value::mm(5000.0), "whole"),
    ];
    for params in bad {
        assert!(run(&mut s, CMD_SET_PARAM, params).is_err());
        assert_eq!(content(&s).content(), before.content());
        assert_eq!(undo_len(&s), steps);
    }
}

/// Each refusal of the set-property command carries a message the mod registered.
#[test]
fn set_param_failures_carry_registered_messages() {
    let (mut s, ids, _) = session_with_markers(1);
    let bad_name =
        msg("seamwright.set_param_bad_name").with_arg(pn("name"), Value::Text("Not A Name".into()));
    assert_eq!(
        run(
            &mut s,
            CMD_SET_PARAM,
            set_params(&ids, "Not A Name", Value::mm(1.0), "whole")
        ),
        Err(CommandError::Failed(bad_name))
    );
    assert_eq!(
        run(
            &mut s,
            CMD_SET_PARAM,
            set_params(&ids, "at", Value::rad(1.0), "x")
        ),
        Err(CommandError::Failed(msg(
            "seamwright.set_param_needs_length"
        )))
    );
    assert_eq!(
        run(
            &mut s,
            CMD_SET_PARAM,
            set_params(&ids, "size", Value::mm(1.0), "x")
        ),
        Err(CommandError::Failed(msg(
            "seamwright.set_param_needs_point"
        )))
    );
    let registry = s.registry();
    for key in [
        "seamwright.set_param_bad_name",
        "seamwright.set_param_needs_length",
        "seamwright.set_param_needs_point",
        "seamwright.set_param_no_z",
        "seamwright.set_param_needs_angle",
    ] {
        assert!(
            registry
                .message(&QualifiedName::parse(key).unwrap())
                .is_some(),
            "{key}"
        );
    }
}

/// With no objects listed the command succeeds and records no undo step.
#[test]
fn set_param_with_no_objects_records_nothing() {
    let (mut s, _, before) = session_with_markers(1);
    let steps = undo_len(&s);
    run(
        &mut s,
        CMD_SET_PARAM,
        set_params(&[], "size", Value::mm(1.0), "whole"),
    )
    .unwrap();
    assert_eq!(undo_len(&s), steps);
    assert_eq!(content(&s).content(), before.content());
}

/// Runs of the set-property command that share a gesture, as in a drag, undo together.
#[test]
fn set_param_runs_sharing_a_gesture_are_one_undo_step() {
    let (mut s, ids, before) = session_with_markers(2);
    let steps = undo_len(&s);
    let gesture = GestureId::fresh();
    for size in [11.0, 12.0, 13.0] {
        let params = set_params(&ids, "size", Value::mm(size), "whole");
        s.run(
            &CommandId::parse(CMD_SET_PARAM).unwrap(),
            &params,
            Some(gesture),
        )
        .unwrap();
    }
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// A recovered copy opens under the path of the file it stands in for, modified, with its
/// history.
#[test]
fn open_recovered_keeps_the_original_path_and_marks_the_document_modified() {
    let (mut s, before, after) = session_with_note();
    let dir = scratch_dir();
    let copy = dir.join("doc-1.seamwright");
    let original = dir.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&copy)).unwrap();
    let params = ParamValues::from([
        (pn("path"), Value::Path(copy)),
        (pn("original"), Value::Path(original.clone())),
    ]);
    run(&mut s, CMD_OPEN_RECOVERED, params).unwrap();
    assert_eq!(s.documents().count(), 2);
    assert_eq!(
        s.active_document().unwrap().path(),
        Some(original.as_path())
    );
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// A recovered copy of a document that was never saved opens with no path.
#[test]
fn open_recovered_without_an_original_has_no_path() {
    let (mut s, _, _) = session_with_note();
    let scratch = scratch_dir();
    let copy = scratch.join("doc-1.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&copy)).unwrap();
    run(&mut s, CMD_OPEN_RECOVERED, path_param(&copy)).unwrap();
    assert_eq!(s.active_document().unwrap().path(), None);
    assert!(s.active_document().unwrap().editor().is_modified());
}

/// The set-property, open-recovered, unlock, lock, sew, move-seam-end and transform-primitives
/// commands, and no others, are internal.
#[test]
fn only_the_editing_helpers_are_internal() {
    let registry = builtin_registry().unwrap();
    let internal: Vec<String> = registry
        .commands()
        .filter(|c| c.internal)
        .map(|c| c.id.to_string())
        .collect();
    assert_eq!(
        internal,
        [
            CMD_SET_PARAM,
            CMD_OPEN_RECOVERED,
            "pattern.unlock",
            "pattern.lock",
            "sewing.sew",
            "sewing.move_end",
            "scene.transform"
        ]
    );
}

/// The built-in registry holds the document commands in order, their labels and the
/// set-property refusals as messages, and the native format.
#[test]
fn every_document_command_and_the_native_format_register_through_the_mod() {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod]).unwrap();
    let ids: Vec<String> = registry.commands().map(|c| c.id.to_string()).collect();
    assert_eq!(
        ids,
        [
            CMD_NEW,
            CMD_OPEN,
            CMD_SAVE,
            CMD_SAVE_AS,
            CMD_CLOSE,
            CMD_UNDO,
            CMD_REDO,
            CMD_SET_PARAM,
            CMD_OPEN_RECOVERED,
            crate::builtin::CMD_DELETE
        ]
    );
    let native_format = registry
        .format(&FormatId::parse(FORMAT_NATIVE).unwrap())
        .unwrap();
    assert!(native_format.reader.is_some() && native_format.writer.is_some());
    assert_eq!(
        registry
            .namespaces()
            .map(Namespace::as_str)
            .collect::<Vec<_>>(),
        ["seamwright"]
    );
    let keys: Vec<String> = registry.messages().map(|m| m.key.to_string()).collect();
    assert_eq!(
        keys,
        [
            CMD_NEW,
            CMD_OPEN,
            CMD_SAVE,
            CMD_SAVE_AS,
            CMD_CLOSE,
            CMD_UNDO,
            CMD_REDO,
            CMD_SET_PARAM,
            CMD_OPEN_RECOVERED,
            "seamwright.no_document",
            "seamwright.nothing_to_undo",
            "seamwright.nothing_to_redo",
            "seamwright.redo_while_pending",
            "seamwright.set_param_bad_name",
            "seamwright.set_param_needs_length",
            "seamwright.set_param_needs_point",
            "seamwright.set_param_no_z",
            "seamwright.set_param_needs_angle",
            crate::builtin::CMD_DELETE,
            "seamwright.delete_no_rule"
        ]
    );
    assert_eq!(
        registry
            .message(&QualifiedName::parse(CMD_CLOSE).unwrap())
            .map(|m| m.english.as_str()),
        Some("Close")
    );
    let shortcuts: Vec<String> = registry
        .commands()
        .filter(|c| !c.internal)
        .map(|c| c.default_shortcut.unwrap().to_string())
        .collect();
    assert_eq!(
        shortcuts,
        [
            "Mod+N",
            "Mod+O",
            "Mod+S",
            "Mod+Shift+S",
            "Mod+W",
            "Mod+Z",
            "Mod+Shift+Z",
            "Delete"
        ]
    );
}

/// Undo and redo move the document between the states before and after an edit.
#[test]
fn undo_and_redo_commands_follow_the_history() {
    let (mut s, before, after) = session_with_note();
    assert!(!s.is_enabled(&CommandId::parse(CMD_REDO).unwrap()));
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    assert!(!s.is_enabled(&CommandId::parse(CMD_UNDO).unwrap()));
    run(&mut s, CMD_REDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// New adds an empty document with no history and does not change the others.
#[test]
fn new_adds_an_empty_active_document_and_leaves_the_other_untouched() {
    let (mut s, before, after) = session_with_note();
    let first = s.active().unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    assert_ne!(s.active(), Some(first));
    assert!(content(&s).is_empty());
    assert!(!s.is_enabled(&CommandId::parse(CMD_UNDO).unwrap()));
    assert_eq!(
        s.document(first).unwrap().editor().document().content(),
        after.content()
    );
    s.set_active(first);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// Save as writes the file, records its path, clears the modified mark and adds no undo step.
#[test]
fn save_as_writes_sets_the_path_and_adds_no_undo_step() {
    let (mut s, before, after) = session_with_note();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    assert!(path.is_file());
    assert_eq!(s.active_document().unwrap().path(), Some(path.as_path()));
    assert!(!s.active_document().unwrap().editor().is_modified());
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    assert!(s.active_document().unwrap().editor().is_modified());
}

/// Save needs a path, writes to it, clears the modified mark and adds no undo step.
#[test]
fn save_writes_to_the_existing_path_and_needs_one() {
    let (mut s, before, _) = session_with_note();
    assert_eq!(
        run(&mut s, CMD_SAVE, ParamValues::new()),
        Err(CommandError::NoPath)
    );
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    let first_save = fs::read(&path).unwrap();
    run(&mut s, "geo.add_note", ParamValues::new()).unwrap();
    run(&mut s, CMD_SAVE, ParamValues::new()).unwrap();
    assert_ne!(fs::read(&path).unwrap(), first_save);
    assert!(!s.active_document().unwrap().editor().is_modified());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// Opening a saved file gives the same document with a history that still undoes and redoes.
#[test]
fn open_restores_the_document_and_its_history() {
    let (mut s, before, after) = session_with_note();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    run(&mut s, CMD_OPEN, path_param(&path)).unwrap();
    assert_eq!(s.documents().count(), 2);
    assert_eq!(content(&s).content(), after.content());
    assert_eq!(s.active_document().unwrap().path(), Some(path.as_path()));
    assert!(!s.active_document().unwrap().editor().is_modified());
    assert!(s.active_document().unwrap().load_warnings().is_empty());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    run(&mut s, CMD_REDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), after.content());
}

/// A missing file, an extension no format reads, and a damaged file each give their error.
#[test]
fn open_reports_a_missing_file_an_unknown_extension_and_a_damaged_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    assert!(matches!(
        run(&mut s, CMD_OPEN, path_param(&dir.join("absent.seamwright"))),
        Err(CommandError::Io { .. })
    ));
    assert!(matches!(
        run(&mut s, CMD_OPEN, path_param(&dir.join("notes.txt"))),
        Err(CommandError::NoFormat { .. })
    ));
    let damaged = dir.join("damaged.seamwright");
    fs::write(&damaged, b"not a container").unwrap();
    assert!(matches!(
        run(&mut s, CMD_OPEN, path_param(&damaged)),
        Err(CommandError::Read { .. })
    ));
    assert_eq!(s.documents().count(), 1);
}

/// A save that fails leaves the document modified, its path as it was, and the old file whole.
#[test]
fn failed_save_keeps_the_previous_state() {
    let (mut s, _, after) = session_with_note();
    let dir = scratch_dir();
    let occupied = dir.join("taken.seamwright");
    fs::create_dir_all(&occupied).unwrap();
    assert!(matches!(
        run(&mut s, CMD_SAVE_AS, path_param(&occupied)),
        Err(CommandError::Io { .. })
    ));
    assert!(occupied.is_dir());
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_eq!(s.active_document().unwrap().path(), None);
    let path = dir.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    let saved = fs::read(&path).unwrap();
    run(&mut s, "geo.add_note", ParamValues::new()).unwrap();
    let missing_parent = dir.join("absent").join("front.seamwright");
    assert!(matches!(
        run(&mut s, CMD_SAVE_AS, path_param(&missing_parent)),
        Err(CommandError::Io { .. })
    ));
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_eq!(s.active_document().unwrap().path(), Some(path.as_path()));
    assert_ne!(content(&s).content(), after.content());
}

/// A save leaves only the saved file in its folder.
#[test]
fn save_leaves_no_temporary_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    run(
        &mut s,
        CMD_SAVE_AS,
        path_param(&dir.join("front.seamwright")),
    )
    .unwrap();
    assert_eq!(names_in(&dir), ["front.seamwright"]);
}

/// A save that fails after writing its temporary file moves that file out of the folder.
#[test]
fn failed_save_leaves_no_temporary_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    let occupied = dir.join("taken.seamwright");
    fs::create_dir_all(&occupied).unwrap();
    assert!(matches!(
        run(&mut s, CMD_SAVE_AS, path_param(&occupied)),
        Err(CommandError::Io { .. })
    ));
    assert_eq!(names_in(&dir), ["taken.seamwright"]);
}

/// Close refuses to lose changes unless told to, and a closed handle is never used again.
#[test]
fn close_refuses_unsaved_changes_until_told_to_discard_and_closes_the_last_document() {
    let (mut s, _, after) = session_with_note();
    let handle = s.active().unwrap();
    assert_eq!(
        run(&mut s, CMD_CLOSE, ParamValues::new()),
        Err(CommandError::UnsavedChanges)
    );
    assert_eq!(s.active(), Some(handle));
    assert_eq!(content(&s).content(), after.content());
    assert!(s.active_document().unwrap().editor().can_undo());
    run(&mut s, CMD_CLOSE, discard(true)).unwrap();
    assert_eq!(s.documents().count(), 0);
    assert_eq!(s.active(), None);
    assert!(s.document(handle).is_none());
    assert!(!s.set_active(handle));
    assert!(!s.is_enabled(&CommandId::parse(CMD_CLOSE).unwrap()));
    assert_eq!(
        run(&mut s, CMD_UNDO, ParamValues::new()),
        Err(CommandError::Disabled(CommandId::parse(CMD_UNDO).unwrap()))
    );
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    assert!(s.active().unwrap() > handle);
}

/// Closing activates the next document, else the previous one, and changes no other document.
#[test]
fn close_activates_the_next_document_and_leaves_the_others_untouched() {
    let (mut s, before, after) = session_with_note();
    let first = s.active().unwrap();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    let second = s.active().unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    let third = s.active().unwrap();
    assert!(s.set_active(second));
    run(&mut s, CMD_CLOSE, ParamValues::new()).unwrap();
    assert_eq!(s.active(), Some(third));
    run(&mut s, CMD_CLOSE, ParamValues::new()).unwrap();
    assert_eq!(s.active(), Some(first));
    assert_eq!(
        s.documents().map(|(h, _)| h).collect::<Vec<_>>(),
        vec![first]
    );
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// Closing a document ends the tool that was running on it.
#[test]
fn close_cancels_a_running_tool() {
    let (mut s, _, _) = session_with_note();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new())
        .unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    run(&mut s, CMD_CLOSE, discard(true)).unwrap();
    assert_eq!(s.active_tool(), None);
    assert_eq!(
        s.tool_input(ToolInput::Point(DVec2::ZERO)),
        Err(ToolError::NoActiveTool)
    );
}

/// The key of the message that says why the command `id` is disabled, if it is.
fn reason_key(session: &Session, id: &str) -> Option<String> {
    let reason = session.disabled_reason(&CommandId::parse(id).unwrap());
    reason.map(|m| m.key().to_string())
}

/// With no document open, save, save as and close each give the no-document reason.
#[test]
fn save_save_as_and_close_say_no_document_is_open() {
    let registry = Arc::new(builtin_registry().unwrap());
    let session = Session::new(registry.clone());
    for id in [CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE] {
        assert_eq!(
            reason_key(&session, id).as_deref(),
            Some("seamwright.no_document"),
            "{id}"
        );
    }
    let key = QualifiedName::parse("seamwright.no_document").unwrap();
    assert_eq!(
        registry.message(&key).unwrap().english,
        "No document is open."
    );
}

/// Undo and redo give their reasons while the history is empty and none once it has a step.
#[test]
fn undo_and_redo_say_there_is_nothing_to_undo_or_redo() {
    let registry = Arc::new(builtin_registry().unwrap());
    let mut session = Session::new(registry);
    run(&mut session, CMD_NEW, ParamValues::new()).unwrap();
    assert_eq!(
        reason_key(&session, CMD_UNDO).as_deref(),
        Some("seamwright.nothing_to_undo")
    );
    assert_eq!(
        reason_key(&session, CMD_REDO).as_deref(),
        Some("seamwright.nothing_to_redo")
    );
    let (mut edited, _, _) = session_with_note();
    assert_eq!(reason_key(&edited, CMD_UNDO), None);
    run(&mut edited, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(reason_key(&edited, CMD_REDO), None);
}

/// A mod of one kind of solid with a 3D point, a rotation and a 2D point, each defaulting to zero.
struct SolidMod;

/// The id of the kind of solid.
fn thing_kind() -> KindId {
    KindId::parse("solid.thing").unwrap()
}

impl Mod for SolidMod {
    fn namespace(&self) -> &str {
        "solid"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(2, None)?;
        let def = |param: &str, ty, default| ParamDef {
            name: pn(param),
            label: param.into(),
            tip: String::new(),
            ty,
            default: Some(default),
        };
        let params = ParamSchema::new(vec![
            def("at", ParamType::Point3, Value::Point3(DVec3::ZERO)),
            def("turn", ParamType::Rotation, Value::Rotation(DVec3::ZERO)),
            def("flat", ParamType::Point, Value::Point(DVec2::ZERO)),
        ])
        .unwrap();
        registrar.kind(KindSchema {
            id: thing_kind(),
            label: "Thing".into(),
            params: kind_grouped(params, &thing_kind(), "Thing"),
        })?;
        registrar.command(CommandDef::new(
            CommandId::parse("solid.add_thing").unwrap(),
            "Add thing",
            |context, _params| {
                context.edit_active(|tx| Ok(tx.insert(&thing_kind(), ParamValues::new())?))?;
                Ok(())
            },
        ))?;
        Ok(())
    }
}

/// A session with one new document holding `n` things at the origin, and the things' ids.
fn session_with_things(n: usize) -> (Session, Vec<ObjectId>) {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &SolidMod]).unwrap();
    let mut s = Session::new(Arc::new(registry));
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    for _ in 0..n {
        run(&mut s, "solid.add_thing", ParamValues::new()).unwrap();
    }
    let ids = content(&s).objects().map(|object| object.id()).collect();
    (s, ids)
}

/// Runs the set-property command on `ids` with a component edit.
fn set_component(
    s: &mut Session,
    ids: &[ObjectId],
    param: &str,
    value: Value,
    component: &str,
) -> Result<(), CommandError> {
    run(s, CMD_SET_PARAM, set_params(ids, param, value, component))
}

/// Gives every listed thing the 3D point `point` and the rotation `angles`.
fn place(s: &mut Session, ids: &[ObjectId], point: DVec3, angles: DVec3) {
    set_component(s, ids, "at", Value::Point3(point), "whole").unwrap();
    set_component(s, ids, "turn", Value::Rotation(angles), "whole").unwrap();
}

/// The z component edit sets only z of a 3D point, and undo restores the point.
#[test]
fn z_sets_only_the_z_of_a_point3_and_undo_restores_it() {
    let (mut s, ids) = session_with_things(1);
    place(&mut s, &ids, DVec3::new(1.0, 2.0, 3.0), DVec3::ZERO);
    set_component(&mut s, &ids, "at", Value::mm(30.0), "z").unwrap();
    assert_eq!(
        value_of(&s, ids[0], "at"),
        Value::Point3(DVec3::new(1.0, 2.0, 30.0))
    );
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(
        value_of(&s, ids[0], "at"),
        Value::Point3(DVec3::new(1.0, 2.0, 3.0))
    );
}

/// An angle component edit sets one angle of a rotation and keeps the other two.
#[test]
fn an_angle_component_sets_one_angle_of_a_rotation() {
    let (mut s, ids) = session_with_things(1);
    place(&mut s, &ids, DVec3::ZERO, DVec3::new(0.1, 0.2, 0.3));
    set_component(&mut s, &ids, "turn", Value::rad(1.0), "y").unwrap();
    assert_eq!(
        value_of(&s, ids[0], "turn"),
        Value::Rotation(DVec3::new(0.1, 1.0, 0.3))
    );
}

/// A z edit of a 2D point is refused with its own message and changes nothing.
#[test]
fn z_on_a_2d_point_is_refused_and_changes_nothing() {
    let (mut s, ids) = session_with_things(1);
    let before = content(&s);
    let steps = undo_len(&s);
    assert_eq!(
        set_component(&mut s, &ids, "flat", Value::mm(5.0), "z"),
        Err(CommandError::Failed(msg("seamwright.set_param_no_z")))
    );
    assert_eq!(content(&s).content(), before.content());
    assert_eq!(undo_len(&s), steps);
}

/// A length on a rotation and an angle on a point are each refused with the message for the
/// value that was expected.
#[test]
fn a_length_on_a_rotation_and_an_angle_on_a_point_are_refused() {
    let (mut s, ids) = session_with_things(1);
    assert_eq!(
        set_component(&mut s, &ids, "turn", Value::mm(5.0), "y"),
        Err(CommandError::Failed(msg(
            "seamwright.set_param_needs_angle"
        )))
    );
    assert_eq!(
        set_component(&mut s, &ids, "at", Value::rad(1.0), "x"),
        Err(CommandError::Failed(msg(
            "seamwright.set_param_needs_length"
        )))
    );
}

/// One component edit over two objects changes both and is one undo step.
#[test]
fn one_component_edit_over_two_objects_is_one_undo_step() {
    let (mut s, ids) = session_with_things(2);
    set_component(
        &mut s,
        &ids[..1],
        "at",
        Value::Point3(DVec3::new(1.0, 2.0, 3.0)),
        "whole",
    )
    .unwrap();
    set_component(
        &mut s,
        &ids[1..],
        "at",
        Value::Point3(DVec3::new(4.0, 5.0, 6.0)),
        "whole",
    )
    .unwrap();
    let before = content(&s);
    let steps = undo_len(&s);
    set_component(&mut s, &ids, "at", Value::mm(0.0), "x").unwrap();
    assert_eq!(
        value_of(&s, ids[0], "at"),
        Value::Point3(DVec3::new(0.0, 2.0, 3.0))
    );
    assert_eq!(
        value_of(&s, ids[1], "at"),
        Value::Point3(DVec3::new(0.0, 5.0, 6.0))
    );
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

/// A state with the right camera active and shaded display.
fn right_shaded() -> ViewState {
    let mut state = ViewState::new();
    let pose = CameraPose {
        projection: Projection::Orthographic { height: 2000.0 },
        ..CameraPose::free_default()
    };
    state.set_active(ViewCamera::Right, pose);
    state.set_display(DisplayMode::Shaded);
    state
}

/// The view state is written with the file, and opening the file gives it back with no warning.
#[test]
fn saving_writes_the_view_state_and_opening_restores_it() {
    let (mut s, _, _) = session_with_note();
    let handle = s.active().unwrap();
    assert!(s.set_view_state(handle, right_shaded()));
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    run(&mut s, CMD_OPEN, path_param(&path)).unwrap();
    let opened = s.active_document().unwrap();
    assert_eq!(opened.view_state(), &right_shaded());
    assert!(opened.load_warnings().is_empty());
    assert!(!opened.editor().is_modified());
}

/// A file that stores no view state opens with the default one.
#[test]
fn opening_a_file_without_a_view_state_gives_the_default_state() {
    let (mut s, _, _) = session_with_note();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    let editor = s.active_document().unwrap().editor();
    let bytes = seamwright_doc::native::write(
        editor.document(),
        Some(editor.history()),
        None,
        s.registry().catalog(),
    )
    .unwrap();
    fs::write(&path, bytes).unwrap();
    run(&mut s, CMD_OPEN, path_param(&path)).unwrap();
    assert_eq!(s.active_document().unwrap().view_state(), &ViewState::new());
}

/// A pending edit that inserts a note with the text `pending` as its own undo step.
fn pending_note() -> crate::PendingEditFn {
    Arc::new(|editor, _gesture| {
        let kind = KindId::parse("geo.note").unwrap();
        let values = ParamValues::from([(pn("text"), Value::Text("pending".into()))]);
        editor.edit(&msg("geo.pending"), Some(GestureId::fresh()), |tx| {
            tx.insert(&kind, values)
        })?;
        Ok(())
    })
}

/// Saving writes the pending edit first, so the file holds it and the saved document is
/// unmodified.
#[test]
fn save_writes_the_pending_edit_before_the_bytes() {
    let (mut s, _, _) = session_with_note();
    let handle = s.active().unwrap();
    assert!(s.set_pending_edit(handle, Some(pending_note())));
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    assert!(!s.active_document().unwrap().editor().is_modified());
    assert!(s.active_document().unwrap().has_pending_edit());
    run(&mut s, CMD_OPEN, path_param(&path)).unwrap();
    let opened = s.active_document().unwrap();
    assert_eq!(opened.editor().document().len(), 2);
    assert!(!opened.editor().is_modified());
}

/// Closing writes the pending edit first, so a saved document it changes counts as modified.
#[test]
fn closing_writes_the_pending_edit_so_unsaved_changes_are_reported() {
    let (mut s, _, _) = session_with_note();
    let scratch = scratch_dir();
    let path = scratch.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    let handle = s.active().unwrap();
    s.set_pending_edit(handle, Some(pending_note()));
    assert_eq!(
        run(&mut s, CMD_CLOSE, ParamValues::new()),
        Err(CommandError::UnsavedChanges)
    );
}
