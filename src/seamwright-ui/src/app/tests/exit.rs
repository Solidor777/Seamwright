// SPDX-License-Identifier: GPL-3.0-only
//! The exit tests of the application shell: an empty document opens, saves and reloads, and
//! every command of the registry runs from the menu, from the command palette and from a
//! shortcut.
//!
//! The tests act only as a person does: positional pointer clicks on controls found in the
//! accessibility tree, typed text, and key presses. Each route runs in the default window and in
//! a small window. The shortcut route binds its spare chord for a command with no default chord
//! through the keymap API, not by a click or a key, so it does not show that a user can set a
//! chord. The routes touch menu entries, palette text, prompt fields and keys; they do
//! not check that a toolbar or panel control stays reachable in a small window. The one test of a
//! covered control is the probe at the end, which shows that a click on a toolbar button under a
//! dialog runs nothing, in both window sizes.

use std::collections::BTreeSet;

use seamwright_cmd::{Action, CommandId, Key, KeyChord, Keymap, Modifiers};

use super::exit_cases::{Before, Case, add_note, cases, click_menu};
use crate::button_row::HOLD_SECONDS;
use crate::fixtures::{FakeDialogs, Shell};

/// The window size, in logical pixels, of the small-window runs.
const SMALL_WINDOW: (f32, f32) = (800.0, 600.0);

/// A shell with file pickers, in a window of `size` logical pixels, or the default window.
fn start(size: Option<(f32, f32)>) -> (Shell, FakeDialogs) {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    if let Some((width, height)) = size {
        shell.resize(width, height);
    }
    (shell, dialogs)
}

/// Fills in the prompt the command opened, if one is open.
fn answer_if_prompted(shell: &mut Shell, case: &Case) {
    if shell.prompt_open() {
        shell.answer_prompt(case.values);
    }
}

/// Runs the command of every case from its menu entry, reached by clicks.
fn commands_run_from_the_menu(size: Option<(f32, f32)>) {
    for case in cases() {
        let (mut shell, dialogs) = start(size);
        (case.setup)(&mut shell, &dialogs);
        if case.grid_only {
            shell.show_panel("view3d.main");
        }
        let before = Before::of(&shell);
        if let Some(button) = &case.grid_hold {
            let button = shell.palette_label(button);
            let at = shell.rect_of(&button).center();
            shell.press_view3d(at, false);
            shell.advance(HOLD_SECONDS + 0.1);
            shell.release_view3d(at);
            let entry = shell.palette_label(&case.command);
            shell.click(&entry);
        } else if case.grid_only {
            let label = shell.palette_label(&case.command);
            let at = shell.view3d_button(&label, false).center();
            shell.click_view3d(at, false);
        } else {
            click_menu(&mut shell, &case.command);
        }
        answer_if_prompted(&mut shell, &case);
        assert!(
            case.passes(&shell, &before),
            "{} from the menu or grid in {size:?}",
            case.command
        );
    }
}

/// Runs the command of every case from the palette: open it with its shortcut, type the name,
/// press Enter.
fn commands_run_from_the_palette(size: Option<(f32, f32)>) {
    for case in cases() {
        let (mut shell, dialogs) = start(size);
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        let label = shell.palette_label(&case.command);
        shell.press("Mod+Shift+P");
        shell.type_text(&label);
        let top = shell.app().palette_labels().unwrap()[0].clone();
        assert_eq!(top, label, "{} in {size:?}", case.command);
        let typed = shell.app().palette_labels();
        shell.press("Enter");
        assert_ne!(
            shell.app().palette_labels(),
            typed,
            "Enter changed nothing for {} in {size:?}",
            case.command
        );
        answer_if_prompted(&mut shell, &case);
        assert!(
            case.passes(&shell, &before),
            "{} from the palette in {size:?}",
            case.command
        );
    }
}

/// Chords no command is bound to, at most `needed` of them, in a fixed order: the modifier sets
/// Mod+Alt+Shift, Mod+Alt, Alt+Shift and Alt, each with the letters, then the digits, then the
/// function keys 13 to 24. Chords the keymap already binds are skipped.
fn spare_chords(keymap: &Keymap, needed: usize) -> Vec<KeyChord> {
    let held = |command, alt, shift| Modifiers {
        command,
        alt,
        shift,
        ..Modifiers::default()
    };
    let modifier_sets = [
        held(true, true, true),
        held(true, true, false),
        held(false, true, true),
        held(false, true, false),
    ];
    let letters = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
    ];
    let digits = [
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    let keys: Vec<Key> = letters
        .into_iter()
        .chain(digits)
        .chain((13..=24).map(Key::Function))
        .collect();
    let mut chords = Vec::new();
    for modifiers in modifier_sets {
        for key in &keys {
            if chords.len() == needed {
                return chords;
            }
            let chord = KeyChord::new(*key, modifiers).unwrap();
            let taken = keymap
                .bindings()
                .any(|(bound, _)| *bound == chord.normalized(keymap.platform()));
            if !taken {
                chords.push(chord);
            }
        }
    }
    chords
}

/// Runs the command of every case from its shortcut. A command with no shortcut gets the next
/// spare chord first; the `k`-th such case gets spare chord `k`.
fn commands_run_from_a_shortcut(size: Option<(f32, f32)>) {
    let (probe, _) = start(size);
    let keymap = probe.app().session().keymap();
    let has_chord = |case: &Case| {
        let action = Action::Command(CommandId::parse(&case.command).unwrap());
        !keymap.chords_for(&action).is_empty()
    };
    let unbound = cases().iter().filter(|case| !has_chord(case)).count();
    let spare = spare_chords(keymap, unbound);
    assert_eq!(spare.len(), unbound, "the spare chord pool is too small");
    let mut next_spare = spare.into_iter();
    for case in cases() {
        let (mut shell, dialogs) = start(size);
        let id = CommandId::parse(&case.command).unwrap();
        let action = Action::Command(id);
        let chord = match shell.app().session().keymap().chords_for(&action).first() {
            Some(chord) => *chord,
            None => {
                let chord = next_spare.next().unwrap();
                let keymap = shell.app_mut().session_mut().keymap_mut();
                keymap.bind(chord, action.clone());
                chord
            }
        };
        (case.setup)(&mut shell, &dialogs);
        let limit = shell.app().session().keymap().limit_of(&action).cloned();
        if let Some(panel) = &limit {
            shell.show_panel(&panel.to_string());
        }
        let before = Before::of(&shell);
        match &limit {
            Some(panel) => shell.press_over(&panel.to_string(), &chord.to_string()),
            None => shell.press(&chord.to_string()),
        }
        answer_if_prompted(&mut shell, &case);
        assert!(
            case.passes(&shell, &before),
            "{} from {chord} in {size:?}",
            case.command
        );
    }
}

/// An empty document is saved by its shortcut and opened again by the File menu; the copy is
/// empty, has no warnings and is not modified.
fn empty_document_round_trips(size: Option<(f32, f32)>) {
    let (mut shell, dialogs) = start(size);
    let path = shell.root().join("empty.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    dialogs.answer_open(Some(path.clone()));
    click_menu(&mut shell, "seamwright.open");
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 2);
    let reopened = s.active_document().unwrap();
    assert!(reopened.editor().document().is_empty());
    assert!(reopened.load_warnings().is_empty());
    assert!(!reopened.editor().is_modified());
    assert_eq!(reopened.path(), Some(path.as_path()));
}

/// An empty document opens, saves and reloads in the default window.
#[test]
fn an_empty_document_opens_saves_and_reloads() {
    empty_document_round_trips(None);
}

/// An empty document opens, saves and reloads in the small window.
#[test]
fn an_empty_document_opens_saves_and_reloads_in_a_small_window() {
    empty_document_round_trips(Some(SMALL_WINDOW));
}

/// Every command that is not internal has a case, and no case names another command.
#[test]
fn every_listed_command_has_an_exit_case() {
    let (shell, _) = Shell::start_with_dialogs();
    let registry = shell.app().session().registry();
    let listed: BTreeSet<String> = registry
        .commands()
        .filter(|c| !c.internal)
        .map(|c| c.id.to_string())
        .collect();
    let covered: BTreeSet<String> = cases().into_iter().map(|c| c.command).collect();
    assert_eq!(listed, covered);
}

/// Every case has a check of its own, so no row passes without showing its command's effect.
#[test]
fn every_exit_case_has_a_check() {
    let unchecked: Vec<String> = cases()
        .into_iter()
        .filter(|case| !case.has_check())
        .map(|case| case.command)
        .collect();
    assert!(unchecked.is_empty(), "cases with no check: {unchecked:?}");
}

/// Every command runs from the menu in the default window.
#[test]
fn every_command_runs_from_the_menu() {
    commands_run_from_the_menu(None);
}

/// Every command runs from the menu in the small window.
#[test]
fn every_command_runs_from_the_menu_in_a_small_window() {
    commands_run_from_the_menu(Some(SMALL_WINDOW));
}

/// Every command runs from the palette in the default window.
#[test]
fn every_command_runs_from_the_palette() {
    commands_run_from_the_palette(None);
}

/// Every command runs from the palette in the small window.
#[test]
fn every_command_runs_from_the_palette_in_a_small_window() {
    commands_run_from_the_palette(Some(SMALL_WINDOW));
}

/// Every command runs from a shortcut in the default window.
#[test]
fn every_command_runs_from_a_shortcut() {
    commands_run_from_a_shortcut(None);
}

/// Every command runs from a shortcut in the small window.
#[test]
fn every_command_runs_from_a_shortcut_in_a_small_window() {
    commands_run_from_a_shortcut(Some(SMALL_WINDOW));
}

/// The harness can fail: a click on the New toolbar button adds a document, and the same click
/// with the quit dialog open lands on the dialog's backdrop and adds none.
fn covered_click_runs_nothing(size: Option<(f32, f32)>) {
    let (mut shell, _) = start(size);
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
    add_note(&mut shell);
    click_menu(&mut shell, "shell.quit");
    assert!(shell.app().quit_asked());
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
    assert!(shell.app().quit_asked());
}

/// A click on a control behind a dialog runs nothing in the default window.
#[test]
fn a_click_on_a_control_behind_a_dialog_runs_nothing() {
    covered_click_runs_nothing(None);
}

/// A click on a control behind a dialog runs nothing in the small window.
#[test]
fn a_click_on_a_control_behind_a_dialog_runs_nothing_in_a_small_window() {
    covered_click_runs_nothing(Some(SMALL_WINDOW));
}

/// The spare chord pool covers every command with no chord, binds nothing already bound, and is
/// large enough for a registry of about a hundred commands.
#[test]
fn the_spare_chord_pool_covers_every_unbound_command() {
    let (shell, _) = Shell::start_with_dialogs();
    let keymap = shell.app().session().keymap();
    let unbound = cases()
        .iter()
        .filter(|c| {
            let action = Action::Command(CommandId::parse(&c.command).unwrap());
            keymap.chords_for(&action).is_empty()
        })
        .count();
    let pool = spare_chords(keymap, unbound);
    assert_eq!(pool.len(), unbound);
    assert!(pool.iter().all(|c| keymap.lookup(c, None).is_none()));
    assert!(spare_chords(keymap, 10_000).len() >= 150);
}
