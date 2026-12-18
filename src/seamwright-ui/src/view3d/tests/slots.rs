// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the tool slots in the 3D view's grid: the primitive slot's face, its menu and the
//! members run by other routes.

use seamwright_doc::KindId;

use super::picking::shell_with_view;
use crate::button_row::HOLD_SECONDS;
use crate::fixtures::Shell;

/// The number of objects of the kind `kind` in the active document.
fn count_of(shell: &Shell, kind: &str) -> usize {
    let open = shell.app().session().active_document().unwrap();
    let kind = KindId::parse(kind).unwrap();
    open.editor().document().objects_of_kind(&kind).count()
}

/// Presses the button labelled `label` for longer than the hold time and lets go.
pub(super) fn hold(shell: &mut Shell, label: &str) {
    let at = shell.rect_of(label).center();
    shell.press_view3d(at, false);
    shell.advance(HOLD_SECONDS + 0.1);
    shell.release_view3d(at);
}

/// A click runs the active member, a hold lists every member with the active one marked and runs
/// nothing, and choosing a row runs that member and makes it the face.
#[test]
fn the_primitive_slot_adds_its_active_member() {
    let mut shell = shell_with_view();
    shell.click("Add Cube");
    assert_eq!(count_of(&shell, "scene.cube"), 1);
    hold(&mut shell, "Add Cube");
    for label in ["Add Cube", "Add Sphere", "Add Capsule", "Add Cone"] {
        assert!(shell.has_in_menu(label), "{label}");
    }
    assert!(shell.is_marked_in_menu("Add Cube"));
    assert_eq!(
        count_of(&shell, "scene.cube"),
        1,
        "the release of the hold added nothing"
    );
    shell.click("Add Sphere");
    assert_eq!(count_of(&shell, "scene.sphere"), 1);
    assert!(shell.has("Add Sphere") && !shell.has("Add Cube"));
    shell.click("Add Sphere");
    assert_eq!(count_of(&shell, "scene.sphere"), 2);
}

/// A secondary click opens the slot's menu and runs nothing.
#[test]
fn a_secondary_click_opens_the_slot_menu() {
    let mut shell = shell_with_view();
    shell.secondary_click("Add Cube");
    assert!(shell.has_in_menu("Add Cone"));
    assert_eq!(count_of(&shell, "scene.cube"), 0);
}

/// A member run from the command palette becomes the face of its slot.
#[test]
fn a_member_run_from_the_command_palette_becomes_the_face() {
    let mut shell = shell_with_view();
    shell.press("Mod+Shift+P");
    shell.type_text("Add Capsule");
    shell.press("Enter");
    assert_eq!(count_of(&shell, "scene.capsule"), 1);
    assert!(shell.has("Add Capsule") && !shell.has("Add Cube"));
}
