// SPDX-License-Identifier: GPL-3.0-only
//! Tests of reading the project, choosing the selection and the order of calls around a paste.

use seamwright_cmd::CommandId;
use seamwright_cmd::control::{
    ControlAnswer, ControlError, ControlRequest, ObjectFilter, ProjectState, ToolOn,
};
use seamwright_doc::{KindId, ObjectId, ParamName, ParamValues, Value};

use super::{answer, begin, call, finish, press};
use crate::fixtures::{Shell, object_ids};

/// The state of the program as the shell reads it for `filter`.
fn read(shell: &mut Shell, filter: ObjectFilter) -> ProjectState {
    match answer(shell, ControlRequest::ReadProject { objects: filter }) {
        ControlAnswer::Project(state) => state,
        other => panic!("{other:?}"),
    }
}

/// The ids of the objects of `state`.
fn ids(state: &ProjectState) -> Vec<ObjectId> {
    state.objects.iter().map(|object| object.id()).collect()
}

/// The whole project, one kind and chosen ids are read, with the selection, the open dialog and
/// the status text.
#[test]
fn the_project_is_read_whole_by_kind_and_by_id() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    shell.run_command("pad.add_note");
    let all = object_ids(&shell);
    let (sphere, note) = (all[0], all[1]);
    shell.select(&[sphere]);
    let name = ParamValues::from([(ParamName::new("name").unwrap(), Value::Text("Ghost".into()))]);
    shell.run("shell.use_layout", name);
    shell.press("Mod+W");
    let whole = read(&mut shell, ObjectFilter::All);
    let by_kind = read(
        &mut shell,
        ObjectFilter::Kind(KindId::parse("scene.sphere").unwrap()),
    );
    let by_id = read(&mut shell, ObjectFilter::Ids(vec![note]));
    assert_eq!(ids(&whole), [sphere, note]);
    assert_eq!(ids(&by_kind), [sphere]);
    assert_eq!(ids(&by_id), [note]);
    assert_eq!(whole.selection, [sphere]);
    assert_eq!(
        whole.dialog.as_deref(),
        Some("Save changes to Untitled before closing?")
    );
    assert_eq!(whole.status, "No layout named Ghost");
}

/// Select makes the named project the active one and replaces its selection.
#[test]
fn select_sets_the_selection_and_the_active_project() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    shell.run_command("scene.add_sphere");
    let sphere = object_ids(&shell)[0];
    let first = shell.app().session().active().unwrap();
    shell.run_command("seamwright.new");
    assert_ne!(shell.app().session().active(), Some(first));
    let request = ControlRequest::Select {
        project: Some(first.raw()),
        objects: Some(vec![sphere]),
    };
    assert_eq!(answer(&mut shell, request), ControlAnswer::Done);
    let state = read(&mut shell, ObjectFilter::All);
    let active = state
        .projects
        .iter()
        .find(|project| project.active)
        .unwrap();
    assert_eq!(
        (state.selection, active.project),
        (vec![sphere], first.raw())
    );
}

/// A read sent right after a paste call sees the pasted objects, although the paste runs a frame
/// or two after the call is answered.
#[test]
fn a_read_after_a_paste_call_sees_the_pasted_objects() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    shell.run_command("pattern.copy");
    let pasted = begin(&shell, press("Mod+V"));
    let read = begin(
        &shell,
        ControlRequest::ReadProject {
            objects: ObjectFilter::All,
        },
    );
    finish(&mut shell, &pasted).unwrap();
    let Ok(ControlAnswer::Project(state)) = finish(&mut shell, &read) else {
        panic!("the read was refused");
    };
    assert_eq!(state.objects.len(), 2);
}

/// A read sent right after "next project" sees the project that call made the active one.
#[test]
fn a_read_after_next_project_sees_that_project() {
    let mut shell = Shell::start();
    shell.run_command("seamwright.new");
    let first = shell.app().session().documents().next().unwrap().0;
    let next = begin(
        &shell,
        ControlRequest::RunCommand {
            command: CommandId::parse("shell.next_document").unwrap(),
            params: ParamValues::new(),
        },
    );
    let read = begin(
        &shell,
        ControlRequest::ReadProject {
            objects: ObjectFilter::All,
        },
    );
    finish(&mut shell, &next).unwrap();
    let Ok(ControlAnswer::Project(state)) = finish(&mut shell, &read) else {
        panic!("the read was refused");
    };
    let active: Vec<u64> = state
        .projects
        .iter()
        .filter(|project| project.active)
        .map(|project| project.project)
        .collect();
    assert_eq!(active, [first.raw()]);
}

/// A view mode that is on is the tool the state reports, as the tool list does, and a mode has no
/// prompt.
#[test]
fn a_view_mode_that_is_on_is_reported_as_the_tool() {
    let mut shell = Shell::start();
    let before = read(&mut shell, ObjectFilter::All);
    assert_eq!(
        before.tool,
        Some(ToolOn {
            id: "view3d.gizmo_move".to_owned(),
            prompt: None
        })
    );
    shell.run_command("view3d.pin_tool");
    let state = read(&mut shell, ObjectFilter::All);
    assert_eq!(
        state.tool,
        Some(ToolOn {
            id: "view3d.pin_tool".to_owned(),
            prompt: None
        })
    );
}

/// An open parameter prompt and the open command palette give their titles as the dialog.
#[test]
fn an_open_prompt_and_the_palette_give_their_titles() {
    let mut shell = Shell::start();
    let rectangle = CommandId::parse("pattern.create_rectangle").unwrap();
    shell.app_mut().invoke(&rectangle);
    shell.step();
    let prompt = read(&mut shell, ObjectFilter::All).dialog;
    let name = shell.app().command_name(&rectangle);
    assert_eq!(prompt, Some(name));
    shell.press("Escape");
    shell.run_command("shell.command_palette");
    let palette = read(&mut shell, ObjectFilter::All).dialog;
    assert_eq!(palette.as_deref(), Some("Command Palette…"));
}

/// Select with an id that names no object is refused, names the id, and changes neither the
/// selection nor the active project.
#[test]
fn select_with_an_unknown_id_changes_nothing() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    let sphere = object_ids(&shell)[0];
    shell.select(&[sphere]);
    let first = shell.app().session().active().unwrap();
    shell.run_command("seamwright.new");
    let unknown = ObjectId::from_raw(9000).unwrap();
    let request = ControlRequest::Select {
        project: Some(first.raw()),
        objects: Some(vec![unknown]),
    };
    let refused = call(&mut shell, request);
    assert!(matches!(&refused, Err(ControlError::Refused(text)) if text.contains("9000")));
    let state = read(&mut shell, ObjectFilter::All);
    assert_ne!(shell.app().session().active(), Some(first));
    let selected = shell
        .app()
        .session()
        .document(first)
        .unwrap()
        .selection()
        .ids()
        .to_vec();
    assert_eq!((state.selection, selected), (Vec::new(), vec![sphere]));
}
