// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of the key panel: which panel a shortcut limited to a panel acts in, and how
//! Space switches Simulate or goes to the control that has the keyboard focus.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::dvec2;
use seamwright_cmd::{CheckKind, CommandId};

use crate::canvas::CanvasMode;
use crate::fixtures::{LimitedMod, Shell, object_ids, shell_rect};

/// The side of the square piece, in millimetres.
const SQUARE_MM: f64 = 500.0;

/// A shell with the 3D view shown, a square piece and a cube, both made by command.
fn square_over_a_cube() -> Shell {
    let mut shell = Shell::start();
    shell.show_panel("view3d.main");
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(SQUARE_MM, SQUARE_MM));
    shell.run_command("scene.add_cube");
    shell
}

/// Whether Simulate is on in the active document.
fn simulate_on(shell: &Shell) -> bool {
    let command = CommandId::parse("sim.simulate").unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
}

/// The number of objects in the active document.
fn object_count(shell: &Shell) -> usize {
    object_ids(shell).len()
}

/// Presses Tab until the control named `label` has the keyboard focus. Fails the test after 300
/// presses.
fn focus_by_tab(shell: &mut Shell, label: &str) {
    for _ in 0..300 {
        if shell.focused_label().as_deref() == Some(label) {
            return;
        }
        shell.press("Tab");
    }
    panic!("Tab did not reach {label}");
}

/// The mode of the pattern canvas.
fn canvas_mode(shell: &Shell) -> Option<CanvasMode> {
    shell.app().canvas_status().map(|status| status.mode)
}

/// A shell with the mod whose shortcut W is limited to its panel, the panel shown, and the count
/// of that command's runs.
fn limited_shell() -> (Shell, Arc<AtomicUsize>) {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut shell = Shell::start_owned(|c| c.with_mod(Box::new(LimitedMod { runs: runs.clone() })));
    shell.show_panel("limited.view");
    (shell, runs)
}

/// Space switches Simulate over either view, and after a click on a grid button.
#[test]
fn space_switches_simulate_over_either_view_and_after_a_grid_click() {
    let mut shell = square_over_a_cube();
    shell.press_over("view3d.main", "Space");
    assert!(simulate_on(&shell));
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "Space");
    assert!(!simulate_on(&shell));
    shell.show_panel("view3d.main");
    let reset = shell.view3d_button("Reset Cloth", false).center();
    shell.click_view3d(reset, false);
    assert_eq!(
        shell.focused_label(),
        None,
        "the click gave the button the keyboard focus"
    );
    shell.press("Space");
    assert!(simulate_on(&shell));
    shell.press("Space");
    assert!(!simulate_on(&shell));
}

/// Asserts that the next plain Space switches Simulate, then switches it back.
fn space_switches_simulate(shell: &mut Shell, after: &str) {
    let before = simulate_on(shell);
    shell.press("Space");
    assert_eq!(
        simulate_on(shell),
        !before,
        "Space did not switch Simulate after {after}; the focus is on {:?}",
        shell.focused_label()
    );
    shell.press("Space");
    assert_eq!(simulate_on(shell), before);
}

/// After a click on a check box, a choice in a combo box, a click on an object list row, a drag
/// on a number field and a click on the 2D canvas, the next plain Space switches Simulate.
#[test]
fn space_switches_simulate_after_each_mouse_action_on_a_widget() {
    let mut shell = square_over_a_cube();
    let cube = *object_ids(&shell).last().unwrap();
    shell.select(&[cube]);
    let snap = shell.is_checked("Snap Moves");
    assert!(snap.is_some(), "Snap Moves is a check box");
    shell.click("Snap Moves");
    assert_ne!(shell.is_checked("Snap Moves"), snap);
    space_switches_simulate(&mut shell, "a click on a check box");
    let shown = shell.control_value("Projection");
    shell.choose("Projection", "Orthographic");
    assert_ne!(
        shell.control_value("Projection"),
        shown,
        "a choice was made"
    );
    space_switches_simulate(&mut shell, "a choice in a combo box");
    shell.click("Piece 1");
    space_switches_simulate(&mut shell, "a click on an object list row");
    shell.select(&[cube]);
    let width = shell.field_number("Width");
    shell.drag("Width", 40.0, 4);
    assert_ne!(
        shell.field_number("Width"),
        width,
        "the drag changed the field"
    );
    space_switches_simulate(&mut shell, "a drag on a number field");
    shell.show_panel("canvas.pattern");
    shell.canvas_click(dvec2(SQUARE_MM * 0.5, SQUARE_MM * 0.5));
    space_switches_simulate(&mut shell, "a click on the 2D canvas");
}

/// Space presses a button that Tab focused, and does not switch Simulate.
#[test]
fn space_presses_a_button_focused_by_tab() {
    let mut shell = square_over_a_cube();
    let before = object_count(&shell);
    focus_by_tab(&mut shell, "Add Cube");
    shell.press("Space");
    assert_eq!(object_count(&shell), before + 1);
    assert!(!simulate_on(&shell));
}

/// A click elsewhere takes the focus from a button Tab reached, so Space switches Simulate again.
#[test]
fn space_after_tab_and_a_click_elsewhere_switches_simulate() {
    let mut shell = square_over_a_cube();
    focus_by_tab(&mut shell, "Add Cube");
    let empty = shell.app().view3d_rect().unwrap().left_top() + egui::vec2(20.0, 20.0);
    shell.click_view3d(empty, false);
    assert_eq!(shell.focused_label(), None);
    shell.press("Space");
    assert!(simulate_on(&shell));
}

/// Space typed into a text field goes to the field.
#[test]
fn space_in_a_text_field_does_not_switch_simulate() {
    let mut shell = square_over_a_cube();
    let cube = *object_ids(&shell).last().unwrap();
    shell.select(&[cube]);
    shell.click("Width");
    shell.press("Space");
    assert!(!simulate_on(&shell));
}

/// A limited shortcut acts over its panel and nowhere else, where an unlimited one on the same
/// chord acts instead.
#[test]
fn a_limited_shortcut_acts_only_over_its_panel() {
    let (mut shell, runs) = limited_shell();
    shell.press_over("limited.view", "W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_ne!(canvas_mode(&shell), Some(CanvasMode::Walk));
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(canvas_mode(&shell), Some(CanvasMode::Walk));
}

/// With the pointer over no pane, a limited shortcut follows the panel that has the panel focus.
#[test]
fn a_limited_shortcut_follows_the_focused_panel_when_the_pointer_is_over_no_pane() {
    let (mut shell, runs) = limited_shell();
    shell.click_panel("limited.view");
    assert_eq!(
        shell.app().focused_panel().map(|panel| panel.to_string()),
        Some("limited.view".to_owned())
    );
    let menu_bar = shell.rect_of("Edit").center();
    shell.hover(menu_bar);
    shell.press("W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
