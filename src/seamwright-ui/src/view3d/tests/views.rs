// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the internal command that applies a named view.

use glam::DVec3;
use seamwright_cmd::{CommandError, CommandId};
use seamwright_doc::scene::{KIND_VIEW, view_of};
use seamwright_doc::view::{CameraPose, Projection, ViewCamera, ViewState};
use seamwright_doc::{KindId, Message, ObjectId, ParamName, ParamValues, Value};

use crate::fixtures::{Shell, undo_len};
use crate::view3d::CMD_APPLY_VIEW;

/// The id of the newest named view of the active document.
fn newest_view(shell: &Shell) -> ObjectId {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    let open = shell.app().session().active_document().unwrap();
    open.editor()
        .document()
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// Makes the free camera of the active document sit at `pose`.
fn move_free_camera(shell: &mut Shell, pose: CameraPose) {
    let handle = shell.app().session().active().unwrap();
    let mut state = ViewState::new();
    state.set_active(ViewCamera::Free, pose);
    assert!(shell.app_mut().session_mut().set_view_state(handle, state));
}

/// The pose of the active camera of the active document.
fn active_pose(shell: &Shell) -> CameraPose {
    let open = shell.app().session().active_document().unwrap();
    *open.view_state().active_pose()
}

/// A free camera pose that is not the starting one.
fn moved_pose() -> CameraPose {
    CameraPose {
        eye: DVec3::new(-700.0, 400.0, 900.0),
        target: DVec3::new(0.0, 200.0, 0.0),
        up: DVec3::Y,
        pivot: DVec3::new(0.0, 200.0, 0.0),
        projection: Projection::Perspective { fov_y: 0.5 },
    }
}

/// Applying a view puts its camera at its saved pose and makes it the applied view.
#[test]
fn applying_a_view_makes_its_camera_active_at_its_pose() {
    let mut shell = Shell::start();
    let saved = active_pose(&shell);
    shell.run_command("scene.save_view");
    let view = newest_view(&shell);
    move_free_camera(&mut shell, moved_pose());
    assert_ne!(active_pose(&shell), saved);
    shell.run_pattern(CMD_APPLY_VIEW, &[("view", Value::Ref(Some(view)))]);
    assert_eq!(active_pose(&shell), saved);
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.view_state().active(), ViewCamera::Free);
    assert_eq!(open.applied_view(), Some(view));
    let stored = view_of(open.editor().document().object(view).unwrap()).unwrap();
    assert_eq!(stored.pose, saved);
}

/// Applying a view adds no undo step and leaves a saved document unmodified.
#[test]
fn applying_a_view_leaves_the_document_unmodified() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run_command("scene.save_view");
    let view = newest_view(&shell);
    dialogs.answer_save(Some(shell.root().join("views.seamwright")));
    shell.press("Mod+S");
    let editor = || shell.app().session().active_document().unwrap().editor();
    assert!(!editor().is_modified());
    let steps = undo_len(&shell);
    move_free_camera(&mut shell, moved_pose());
    shell.run_pattern(CMD_APPLY_VIEW, &[("view", Value::Ref(Some(view)))]);
    let editor = shell.app().session().active_document().unwrap().editor();
    assert!(!editor.is_modified());
    assert_eq!(undo_len(&shell), steps);
}

/// An object that is not a named view is refused with its message and nothing changes.
#[test]
fn applying_another_object_fails_with_not_a_view() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_cube");
    let open = shell.app().session().active_document().unwrap();
    let cube = open.editor().document().objects().last().unwrap().id();
    let before = active_pose(&shell);
    let params = ParamValues::from([(ParamName::new("view").unwrap(), Value::Ref(Some(cube)))]);
    let session = shell.app_mut().session_mut();
    let result = session.run(&CommandId::parse(CMD_APPLY_VIEW).unwrap(), &params, None);
    let expected = CommandError::Failed(Message::parse("view3d.not_a_view").unwrap());
    assert_eq!(result, Err(expected));
    assert_eq!(active_pose(&shell), before);
    assert_eq!(
        shell
            .app()
            .session()
            .active_document()
            .unwrap()
            .applied_view(),
        None
    );
}
