// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the scene commands.

use glam::DVec3;
use seamwright_doc::scene::{KIND_VIEW, NamedView, view_of};
use seamwright_doc::view::{CameraPose, Projection, ViewCamera, ViewState};
use seamwright_doc::{KindId, ObjectId, Value};

use super::{Before, Case, added, objects_toggle, only_panel_toggled};
use crate::fixtures::Shell;
use crate::view3d::CMD_APPLY_VIEW;

/// Whether the command added one object of the kind `kind` and one undo step, and left that
/// object as the whole selection.
fn one_primitive_added(shell: &Shell, before: &Before, kind: &str) -> bool {
    let open = shell.app().session().active_document().unwrap();
    let newest = open.editor().document().objects().last().map(|o| o.id());
    added(shell, before, kind, None)
        && open.selection().ids() == newest.as_slice()
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The named views of the active document with their ids, in id order.
fn views(shell: &Shell) -> Vec<(ObjectId, NamedView)> {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let all = document.objects_of_kind(&kind);
    all.map(|object| (object.id(), view_of(object).unwrap()))
        .collect()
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

/// Saves the starting free camera as a view, applies it and moves the free camera.
fn applied_view_then_moved_camera(shell: &mut Shell) {
    shell.run_command("scene.save_view");
    let view = views(shell)[0].0;
    shell.run_pattern(CMD_APPLY_VIEW, &[("view", Value::Ref(Some(view)))]);
    let handle = shell.app().session().active().unwrap();
    let mut state = ViewState::new();
    state.set_active(ViewCamera::Free, moved_pose());
    assert!(shell.app_mut().session_mut().set_view_state(handle, state));
}

/// Whether the only named view is the free camera at the moved pose, and one undo step was added.
fn view_updated(shell: &Shell, before: &Before) -> bool {
    let saved = views(shell);
    let one_step = Before::of(shell).undo_len == before.undo_len.map(|n| n + 1);
    one_step
        && matches!(saved.as_slice(), [(_, view)]
            if view.camera == ViewCamera::Free && view.pose == moved_pose())
}

/// Whether the only named view is named "Front detail", and one undo step was added.
fn view_renamed(shell: &Shell, before: &Before) -> bool {
    let saved = views(shell);
    let one_step = Before::of(shell).undo_len == before.undo_len.map(|n| n + 1);
    one_step && matches!(saved.as_slice(), [(_, view)] if view.name == "Front detail")
}

/// Whether no named view is left, nothing is applied and one undo step was added.
fn view_deleted(shell: &Shell, before: &Before) -> bool {
    let open = shell.app().session().active_document().unwrap();
    let one_step = Before::of(shell).undo_len == before.undo_len.map(|n| n + 1);
    one_step && views(shell).is_empty() && open.applied_view().is_none()
}

/// The rows of the scene commands that are not internal, in registry order.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("scene.add_cone").check(|s, b| one_primitive_added(s, b, "scene.cone")),
        Case::new("scene.add_cube").check(|s, b| one_primitive_added(s, b, "scene.cube")),
        Case::new("scene.add_capsule").check(|s, b| one_primitive_added(s, b, "scene.capsule")),
        Case::new("scene.add_sphere").check(|s, b| one_primitive_added(s, b, "scene.sphere")),
        Case::new("scene.save_view").check(|shell, before| {
            let saved = views(shell);
            let one_step = Before::of(shell).undo_len == before.undo_len.map(|n| n + 1);
            one_step && saved.len() == 1
        }),
        Case::new("scene.update_view")
            .setup(|shell, _| applied_view_then_moved_camera(shell))
            .check(view_updated),
        Case::new("scene.rename_view")
            .setup(|shell, _| applied_view_then_moved_camera(shell))
            .values(&[("Name", "Front detail")])
            .check(view_renamed),
        Case::new("scene.delete_view")
            .setup(|shell, _| applied_view_then_moved_camera(shell))
            .check(view_deleted),
        Case::new(&objects_toggle()).check(|s, b| only_panel_toggled(s, b, "scene.objects")),
    ]
}
