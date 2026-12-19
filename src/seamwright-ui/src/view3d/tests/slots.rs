// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the tool slots in the 3D view's grid: the primitive slot's face, its menu and the
//! members run by other routes.

use seamwright_doc::KindId;

use super::picking::shell_with_view;
use super::sim_modes::shell_with_square;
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

/// Alt+Down on the focused slot opens its menu with the row of the active member focused, and no
/// other button takes the focus.
#[test]
fn alt_down_on_the_focused_slot_opens_its_menu_on_the_active_member() {
    let mut shell = shell_with_view();
    shell.secondary_click("Add Cube");
    shell.click("Add Sphere");
    shell.focus("Add Sphere");
    shell.press("Alt+Down");
    assert!(shell.has_in_menu("Add Cube") && shell.has_in_menu("Add Cone"));
    assert!(shell.is_marked_in_menu("Add Sphere"));
    assert_eq!(shell.focused_label().as_deref(), Some("Add Sphere"));
    assert!(shell.focused_in_menu());
}

/// A Down arrow moves the focus to the next row and Enter runs that row's command and makes it the
/// face of the slot.
#[test]
fn down_then_enter_in_the_slot_menu_chooses_the_next_member() {
    let mut shell = shell_with_view();
    shell.focus("Add Cube");
    shell.press("Alt+Down");
    assert_eq!(shell.focused_label().as_deref(), Some("Add Cube"));
    shell.press("Down");
    assert_eq!(shell.focused_label().as_deref(), Some("Add Sphere"));
    shell.press("Enter");
    assert_eq!(count_of(&shell, "scene.sphere"), 1);
    assert_eq!(count_of(&shell, "scene.cube"), 0);
    assert!(!shell.has_in_menu("Add Cube"));
    assert!(shell.has("Add Sphere") && !shell.has("Add Cube"));
}

/// Escape closes the menu, runs nothing and gives the focus back to the button.
#[test]
fn escape_closes_the_slot_menu_and_returns_the_focus_to_the_button() {
    let mut shell = shell_with_view();
    shell.focus("Add Cube");
    shell.press("Alt+Down");
    assert!(shell.has_in_menu("Add Sphere"));
    shell.press("Escape");
    assert!(!shell.has_in_menu("Add Sphere"));
    assert_eq!(count_of(&shell, "scene.cube"), 0);
    assert!(!shell.focused_in_menu());
    assert_eq!(shell.focused_label().as_deref(), Some("Add Cube"));
}

/// Alt+Down on the focused Simulate button opens its hold choices with the first row focused.
#[test]
fn alt_down_on_the_focused_simulate_button_opens_its_choices() {
    let mut shell = shell_with_square();
    shell.focus("Simulate");
    shell.press("Alt+Down");
    assert!(shell.has_in_menu("Animation"));
    assert!(shell.focused_in_menu());
    assert_eq!(shell.focused_label().as_deref(), Some("Normal"));
}
