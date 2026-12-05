// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the grid of icon buttons along the left edge of the 3D view's pane.

use seamwright_cmd::{CheckKind, CommandId};

use super::picking::shell_with_view;
use crate::fixtures::Shell;
use crate::view3d::{CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_TRANSFORM_TOOL};

/// The check state of the command `id`.
fn check_of(shell: &Shell, id: &str) -> Option<(CheckKind, bool)> {
    let command = CommandId::parse(id).unwrap();
    shell.app().session().check_state(&command)
}

/// The number of objects in the active document.
fn object_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().objects().count()
}

/// The 3D view's grid lies along the left edge of its pane, left of the view's own area.
#[test]
fn the_grid_is_on_the_left_edge_of_the_view() {
    let shell = shell_with_view();
    let view = shell
        .app()
        .view3d_rect()
        .expect("the 3D view has drawn a frame");
    let button = shell.rect_of("Add Cube");
    assert!(button.max.x <= view.min.x, "{button:?} {view:?}");
}

/// With the 3D view in front its pane shows the four Add Primitive buttons, the Transform Tool
/// button and the button that opens its modes.
#[test]
fn the_view_shows_its_own_row_of_buttons() {
    let shell = shell_with_view();
    for label in [
        "Add Cone",
        "Add Cube",
        "Add Capsule",
        "Add Sphere",
        "Transform Tool",
        "Transform Tool choices",
    ] {
        assert!(shell.has(label), "{label}");
    }
}

/// A click on an Add Primitive button runs its command.
#[test]
fn a_click_on_an_add_button_adds_the_primitive() {
    let mut shell = shell_with_view();
    let before = object_count(&shell);
    shell.click("Add Cube");
    assert_eq!(object_count(&shell), before + 1);
}

/// A click on the Transform Tool button turns the tool on, and a second click turns it off.
#[test]
fn the_transform_button_toggles_the_tool() {
    let mut shell = shell_with_view();
    assert_eq!(
        check_of(&shell, CMD_TRANSFORM_TOOL),
        Some((CheckKind::Toggle, false))
    );
    shell.click("Transform Tool");
    assert_eq!(
        check_of(&shell, CMD_TRANSFORM_TOOL),
        Some((CheckKind::Toggle, true))
    );
    shell.click("Transform Tool");
    assert_eq!(
        check_of(&shell, CMD_TRANSFORM_TOOL),
        Some((CheckKind::Toggle, false))
    );
}

/// The Transform Tool button is pressed while the tool is on: G turns it on and Escape turns it off.
#[test]
fn the_transform_button_shows_whether_the_tool_is_on() {
    let mut shell = shell_with_view();
    assert!(!shell.is_selected("Transform Tool"));
    shell.press("G");
    assert!(shell.is_selected("Transform Tool"));
    shell.press("Escape");
    assert!(!shell.is_selected("Transform Tool"));
}

/// The dropdown lists the three modes; choosing one sets that mode and turns the tool on.
#[test]
fn the_dropdown_chooses_a_mode_and_turns_the_tool_on() {
    let mut shell = shell_with_view();
    shell.click("Transform Tool choices");
    assert!(shell.has("Move Gizmo") && shell.has("Rotate Gizmo") && shell.has("Scale Gizmo"));
    shell.click("Rotate Gizmo");
    assert_eq!(
        check_of(&shell, CMD_GIZMO_ROTATE),
        Some((CheckKind::Choice, true))
    );
    assert_eq!(
        check_of(&shell, CMD_GIZMO_MOVE),
        Some((CheckKind::Choice, false))
    );
    assert_eq!(
        check_of(&shell, CMD_TRANSFORM_TOOL),
        Some((CheckKind::Toggle, true))
    );
}
