// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the Simulate button's modes: a click toggles Simulate, a press and hold opens the
//! modes, the button shows the chosen mode and the mode is remembered by the next window.

use glam::DVec3;
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::Value;
use seamwright_sim::{CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_SIMULATE, SimMode};

use super::picking::shell_with_view;
use crate::AppDirs;
use crate::Icon;
use crate::button_row::{HOLD_SECONDS, checked_icon};
use crate::fixtures::{Shell, scratch_dir};
use crate::prefs::PREFERENCES_FILE;

/// A shell whose 3D view is in front and whose document holds a 500 mm square piece lying level
/// 400 mm above a cube.
fn shell_with_square() -> Shell {
    square_over_cube(shell_with_view())
}

/// `shell` with a 500 mm square piece lying level 400 mm above a cube.
fn square_over_cube(mut shell: Shell) -> Shell {
    let size = [("width", Value::mm(500.0)), ("height", Value::mm(500.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command("scene.add_cube");
    let piece = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects_of_kind(&seamwright_doc::KindId::parse("pattern.piece").unwrap())
        .next()
        .unwrap()
        .id();
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(-250.0, 400.0, 250.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(
                -std::f64::consts::FRAC_PI_2,
                0.0,
                0.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &placement);
    shell
}

/// Whether Simulate is checked.
fn simulate_on(shell: &Shell) -> bool {
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
}

/// The icon the Simulate button shows.
fn shown_icon(shell: &Shell) -> Option<Icon> {
    let ui = shell.app().ui_registry();
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    checked_icon(shell.app().session(), ui.toolbar_hold_choices(&command))
}

/// Presses the Simulate button, keeps it down for `seconds` of input time and returns where it
/// is, with the button still down.
fn press_simulate(shell: &mut Shell, seconds: f64) -> egui::Pos2 {
    let at = shell.rect_of("Simulate").center();
    shell.press_view3d(at, false);
    shell.advance(seconds);
    at
}

/// Presses the Simulate button for longer than the hold time, so the pop-up opens, and lets go.
fn hold_simulate(shell: &mut Shell) {
    let at = press_simulate(shell, HOLD_SECONDS + 0.1);
    shell.release_view3d(at);
}

/// A click on Simulate turns it on, and a second click turns it off.
#[test]
fn a_click_on_simulate_toggles_it() {
    let mut shell = shell_with_square();
    let at = shell.rect_of("Simulate").center();
    shell.click_view3d(at, false);
    assert!(simulate_on(&shell));
    let at = shell.rect_of("Simulate").center();
    shell.click_view3d(at, false);
    assert!(!simulate_on(&shell));
}

/// Holding the button lists the modes in order with Normal marked; the release runs nothing.
#[test]
fn holding_simulate_opens_the_three_modes_without_toggling() {
    let mut shell = shell_with_square();
    let at = press_simulate(&mut shell, HOLD_SECONDS + 0.1);
    assert!(shell.has_in_menu("Normal"));
    assert!(shell.has_in_menu("Fitting"));
    assert!(shell.has_in_menu("Animation"));
    let labels = shell.menu_labels();
    let position = |label: &str| labels.iter().position(|l| l == label).unwrap();
    assert!(position("Normal") < position("Fitting"));
    assert!(position("Fitting") < position("Animation"));
    assert!(shell.is_selected("Normal"));
    shell.release_view3d(at);
    assert!(shell.has_in_menu("Normal"), "the pop-up closed on release");
    assert!(!simulate_on(&shell));
}

/// A press released before the hold time opens no pop-up.
#[test]
fn a_short_press_opens_no_pop_up() {
    let mut shell = Shell::start_real_rate();
    shell.show_panel("view3d.main");
    let mut shell = square_over_cube(shell);
    let at = press_simulate(&mut shell, HOLD_SECONDS / 4.0);
    shell.release_view3d(at);
    assert!(!shell.has_in_menu("Fitting"));
    assert!(simulate_on(&shell));
}

/// A held secondary press on the button opens no pop-up and runs nothing.
#[test]
fn a_held_secondary_press_opens_no_pop_up() {
    let mut shell = shell_with_square();
    let at = shell.rect_of("Simulate").center();
    shell.press_button_view3d(at, egui::PointerButton::Secondary);
    shell.advance(HOLD_SECONDS + 0.1);
    assert!(!shell.has_in_menu("Fitting"));
    shell.release_button_view3d(at, egui::PointerButton::Secondary);
    assert!(!shell.has_in_menu("Fitting"));
    assert!(!simulate_on(&shell));
}

/// A held press on a disabled Simulate button (no piece to simulate) opens no pop-up.
#[test]
fn a_held_press_on_a_disabled_simulate_opens_no_pop_up() {
    let mut shell = shell_with_view();
    let at = press_simulate(&mut shell, HOLD_SECONDS + 0.1);
    assert!(!shell.has_in_menu("Fitting"));
    shell.release_view3d(at);
    assert!(!shell.has_in_menu("Fitting"));
    assert!(!simulate_on(&shell));
}

/// Picking a mode from the pop-up changes the icon the button shows.
#[test]
fn picking_a_mode_changes_the_button_icon() {
    let mut shell = shell_with_square();
    assert_eq!(shown_icon(&shell), Some(Icon::PLAY));
    hold_simulate(&mut shell);
    shell.click("Fitting");
    assert_eq!(shell.app().sim().mode(), SimMode::Fitting);
    assert_eq!(shown_icon(&shell), Some(Icon::SHIRT));
    assert!(!shell.has_in_menu("Fitting"), "the pop-up stayed open");
    hold_simulate(&mut shell);
    shell.click("Animation");
    assert_eq!(shown_icon(&shell), Some(Icon::PERSON_WALKING));
    hold_simulate(&mut shell);
    shell.click("Normal");
    assert_eq!(shown_icon(&shell), Some(Icon::PLAY));
}

/// Escape closes the pop-up and picks nothing.
#[test]
fn escape_closes_the_mode_pop_up() {
    let mut shell = shell_with_square();
    hold_simulate(&mut shell);
    assert!(shell.has_in_menu("Fitting"));
    shell.press("Escape");
    assert!(!shell.has_in_menu("Fitting"));
    assert_eq!(shell.app().sim().mode(), SimMode::Normal);
    assert!(!simulate_on(&shell));
}

/// The picked mode is written to the preferences file and read by a new window over the same
/// folders.
#[test]
fn the_chosen_mode_is_saved_and_read_by_the_next_window() {
    let scratch = scratch_dir();
    let mut shell = Shell::start_at(&scratch, |config| config);
    shell.show_panel("view3d.main");
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(100.0)), ("height", Value::mm(100.0))],
    );
    hold_simulate(&mut shell);
    shell.click("Fitting");
    let command = CommandId::parse(CMD_MODE_FITTING).unwrap();
    assert_eq!(
        shell.app().session().check_state(&command),
        Some((CheckKind::Choice, true))
    );
    let root = shell.quit();
    let file = AppDirs::at(&root).config.join(PREFERENCES_FILE);
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains("\"simulation_mode\": \"fitting\""), "{text}");
    let next = Shell::start_at(&root, |config| config);
    assert_eq!(next.app().sim().mode(), SimMode::Fitting);
    let animation = CommandId::parse(CMD_MODE_ANIMATION).unwrap();
    assert_eq!(
        next.app().session().check_state(&animation),
        Some((CheckKind::Choice, false))
    );
}
