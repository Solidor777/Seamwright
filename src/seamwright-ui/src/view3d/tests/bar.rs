// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view's top bar: its items, the camera list and the projection list.

use seamwright_cmd::{Action, CommandId, PanelId};
use seamwright_doc::scene::KIND_VIEW;
use seamwright_doc::view::ViewCamera;
use seamwright_doc::{KindId, ObjectId, Value};

use super::picking::shell_with_view;
use crate::fixtures::Shell;
use crate::view3d::{CMD_APPLY_VIEW, CMD_PROJECTION_PERSPECTIVE, camera_command, camera_entries};
use crate::{BarEntry, BarGroup, BarItem};

/// What `item` is, as the kind followed by the dropdown name or the command id.
fn describe(item: &BarItem) -> String {
    match item {
        BarItem::Button { command, .. } => format!("button {command}"),
        BarItem::Toggle { command, .. } => format!("toggle {command}"),
        BarItem::Dropdown { name, .. } => format!("dropdown {name}"),
        BarItem::Number { command } => format!("number {command}"),
    }
}

/// The description of each item of the 3D bar's `group`.
fn items(shell: &Shell, group: BarGroup) -> Vec<String> {
    let panel = PanelId::parse("view3d.main").unwrap();
    let registry = shell.app().ui_registry();
    registry
        .bar_items(&panel, group)
        .iter()
        .map(describe)
        .collect()
}

/// The ids of the named views of the active document, in id order.
fn view_ids(shell: &Shell) -> Vec<ObjectId> {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    let open = shell.app().session().active_document().unwrap();
    let objects = open.editor().document().objects_of_kind(&kind);
    objects.map(|object| object.id()).collect()
}

/// The start group holds the camera, projection and display lists and the Reset Cloth button, and the end group the pivot and
/// axes lists the three snap toggles with their steps and the Focus button last.
#[test]
fn the_3d_bar_holds_its_items_in_order() {
    let shell = shell_with_view();
    let start = [
        "dropdown view3d.camera",
        "dropdown view3d.projection",
        "dropdown view3d.display",
        "button sim.reset",
    ];
    assert_eq!(items(&shell, BarGroup::Start), start);
    let end = [
        "dropdown view3d.pivot",
        "dropdown view3d.axes",
        "toggle view3d.toggle_move_snap",
        "number view3d.set_move_step",
        "toggle view3d.toggle_turn_snap",
        "number view3d.set_turn_step",
        "toggle view3d.toggle_scale_snap",
        "number view3d.set_scale_step",
        "button view.focus",
    ];
    assert_eq!(items(&shell, BarGroup::End), end);
}

/// After a view saved from Front is applied, the camera list reads Front.
#[test]
fn the_camera_list_shows_the_active_camera() {
    let mut shell = shell_with_view();
    shell.run_command(camera_command(ViewCamera::Front));
    shell.run_command("scene.save_view");
    shell.run_command(camera_command(ViewCamera::Free));
    assert_eq!(
        shell.control_value("Camera").as_deref(),
        Some("Free Camera")
    );
    let view = view_ids(&shell)[0];
    shell.run_pattern(CMD_APPLY_VIEW, &[("view", Value::Ref(Some(view)))]);
    assert_eq!(shell.control_value("Camera").as_deref(), Some("Front"));
}

/// The camera list lists each named view by name, and a click on one applies it.
#[test]
fn the_camera_list_lists_named_views_and_applies_one() {
    let mut shell = shell_with_view();
    shell.run_command("scene.save_view");
    shell.run_command(camera_command(ViewCamera::Right));
    shell.run_command("scene.save_view");
    shell.run_command(camera_command(ViewCamera::Free));
    shell.click("Camera");
    assert!(shell.has("View 1") && shell.has("View 2"));
    shell.click("View 2");
    let views = view_ids(&shell);
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.applied_view(), Some(views[1]));
    assert_eq!(open.view_state().active(), ViewCamera::Right);
}

/// With no named view the list is the seven cameras, a separator and the four view commands; a
/// named view adds a row between two separators.
#[test]
fn the_camera_list_leaves_out_the_views_when_there_are_none() {
    let mut shell = shell_with_view();
    let kinds = |shell: &Shell| -> Vec<bool> {
        let entries = camera_entries(shell.app().session());
        entries
            .iter()
            .map(|entry| matches!(entry, BarEntry::Separator))
            .collect()
    };
    let none = kinds(&shell);
    assert_eq!(none.len(), 12);
    assert_eq!(none.iter().filter(|separator| **separator).count(), 1);
    assert!(none[7]);
    shell.run_command("scene.save_view");
    let one = kinds(&shell);
    assert_eq!(one.len(), 14);
    assert!(one[7] && one[9]);
    assert_eq!(one.iter().filter(|separator| **separator).count(), 2);
}

/// Update, Rename and Delete are disabled in the camera list until a view is applied.
#[test]
fn update_rename_and_delete_are_disabled_in_the_camera_list_with_no_applied_view() {
    let mut shell = shell_with_view();
    shell.run_command("scene.save_view");
    let acting = ["Update View", "Rename View…", "Delete View"];
    shell.click("Camera");
    assert!(shell.is_enabled("Save View"));
    for label in acting {
        assert!(!shell.is_enabled(label), "{label}");
    }
    shell.click("Camera");
    let view = view_ids(&shell)[0];
    shell.run_pattern(CMD_APPLY_VIEW, &[("view", Value::Ref(Some(view)))]);
    shell.click("Camera");
    for label in acting {
        assert!(shell.is_enabled(label), "{label}");
    }
}

/// The projection list is enabled while Free is active and disabled while a side camera is.
#[test]
fn the_projection_list_is_disabled_unless_free_is_active() {
    let mut shell = shell_with_view();
    assert!(shell.is_enabled("Projection"));
    shell.run_command(camera_command(ViewCamera::Top));
    assert!(!shell.is_enabled("Projection"));
    shell.run_command(camera_command(ViewCamera::Free));
    assert!(shell.is_enabled("Projection"));
    let perspective = CommandId::parse(CMD_PROJECTION_PERSPECTIVE).unwrap();
    assert!(shell.app().session().is_enabled(&perspective));
}

/// The grid along the left edge holds the Add Primitive slot (the four Add Primitive commands
/// share one slot, listed by its first member), the Select tool, the slot of the Move, Rotate and
/// Scale tools (listed by Move), the Pin tool, Simulate and Reset Cloth only.
#[test]
fn the_left_grid_keeps_only_its_tools() {
    let shell = shell_with_view();
    let panel = PanelId::parse("view3d.main").unwrap();
    let items = shell.app().ui_registry().panel_toolbar_items(&panel);
    let commands: Vec<String> = items
        .iter()
        .map(|(action, _)| match action {
            Action::Command(id) => id.to_string(),
            Action::Tool(id) => id.to_string(),
        })
        .collect();
    let expected = [
        "view3d.select_tool",
        "view3d.gizmo_move",
        "view3d.pin_tool",
        "scene.add_cube",
        "sim.simulate",
        "sim.reset",
    ];
    assert_eq!(commands, expected);
}
