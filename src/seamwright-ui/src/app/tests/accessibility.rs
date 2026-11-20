// SPDX-License-Identifier: GPL-3.0-only
//! Tests that every control has an accessible name, that the Tab key reaches every control, and
//! that every control lies inside the window where a click can hit it.

use std::collections::BTreeSet;

use seamwright_cmd::{Key, KeyChord, Modifiers, PanelId};
use seamwright_doc::ParamValues;

use crate::fixtures::Shell;

/// The window size, in logical pixels, of the small-window runs of the reach tests.
const SMALL_WINDOW: (f32, f32) = (800.0, 600.0);

/// The preferences pages, as their tabs are labelled.
const PREFERENCE_PAGES: [&str; 5] = ["Appearance", "Language", "Units", "Keyboard", "Navigation"];

/// Opens the preferences window from the Edit menu and shows its page `page`.
fn preferences_page(shell: &mut Shell, page: &str) {
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click(page);
}

/// Opens one menu of the menu bar.
fn menu(shell: &mut Shell, title: &str) {
    shell.click(title);
}

/// Opens the View menu and then its submenu `submenu`.
fn view_submenu(shell: &mut Shell, submenu: &str) {
    shell.click("View");
    shell.click(submenu);
}

/// Adds a note, which modifies the active document.
fn add_note(shell: &mut Shell) {
    shell.run("pad.add_note", ParamValues::new());
}

/// A named surface and the steps that open it on a fresh shell.
type Surface = (&'static str, fn(&mut Shell));

/// Every surface the shell can show, named, with the steps that open it on a fresh shell.
fn surfaces() -> Vec<Surface> {
    vec![
        ("main window", |_| {}),
        ("File menu", |s| menu(s, "File")),
        ("Edit menu", |s| menu(s, "Edit")),
        ("View menu", |s| menu(s, "View")),
        ("Tools menu", |s| menu(s, "Tools")),
        ("Window menu", |s| menu(s, "Window")),
        ("View, Panels", |s| view_submenu(s, "Panels")),
        ("View, Layouts", |s| view_submenu(s, "Layouts")),
        ("palette", |s| s.press("Mod+Shift+P")),
        ("Appearance page", |s| {
            preferences_page(s, PREFERENCE_PAGES[0])
        }),
        ("Language page", |s| {
            preferences_page(s, PREFERENCE_PAGES[1])
        }),
        ("Units page", |s| preferences_page(s, PREFERENCE_PAGES[2])),
        ("Keyboard page", |s| {
            preferences_page(s, PREFERENCE_PAGES[3])
        }),
        ("Navigation page", |s| {
            preferences_page(s, PREFERENCE_PAGES[4])
        }),
        ("Save Layout prompt", |s| {
            s.click("View");
            s.click("Save Layout…");
        }),
        ("quit dialog", |s| {
            add_note(s);
            s.run("shell.quit", ParamValues::new());
        }),
        ("close dialog", |s| {
            add_note(s);
            s.press("Mod+W");
        }),
        ("property panel", |s| {
            add_note(s);
            s.select_all();
        }),
        ("Stamp tool", |s| {
            s.click("Tools");
            s.click("Stamp");
        }),
        ("tab context menu", |s| s.secondary_click("Notes")),
        (
            "document area context menu",
            Shell::secondary_click_document_area,
        ),
        ("recovery dialog", |s| {
            let mut crashing = Shell::start_quick_at(s.root());
            add_note(&mut crashing);
            crashing.advance(1.5);
            let root = crashing.crash();
            *s = Shell::start_quick_at(&root);
        }),
    ]
}

/// Every interactive node has a non-empty accessible name on every surface.
#[test]
fn every_control_has_a_name_on_every_surface() {
    for (name, open) in surfaces() {
        let mut shell = Shell::start();
        open(&mut shell);
        let unnamed = shell.unnamed_controls();
        assert!(unnamed.is_empty(), "{name}: {unnamed:?}");
    }
}

/// Presses Tab until every interactive control of the main window, with one note selected, has
/// had the keyboard focus, and checks that the controls are inside the window and uncovered.
fn tab_reaches_every_control(shell: &mut Shell) {
    add_note(shell);
    shell.select_all();
    let out_of_reach = shell.controls_out_of_reach();
    assert!(out_of_reach.is_empty(), "out of reach: {out_of_reach:?}");
    let expected = shell.interactive_labels();
    let mut reached = BTreeSet::new();
    for _ in 0..(expected.len() * 3) {
        shell.press("Tab");
        if let Some(label) = shell.focused_label() {
            reached.insert(label);
        }
    }
    let missing: Vec<_> = expected.difference(&reached).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Tab reaches every control of the main window at the default size.
#[test]
fn tab_reaches_every_control_of_the_main_window() {
    tab_reaches_every_control(&mut Shell::start());
}

/// Tab reaches every control of the main window in a small window, and a click can hit each.
#[test]
fn tab_reaches_every_control_of_the_main_window_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    tab_reaches_every_control(&mut shell);
}

/// Starts the Stamp tool, which adds its option fields and its prompt line to the window.
fn start_stamp(shell: &mut Shell) {
    shell.click("Tools");
    shell.click("Stamp");
}

/// Tab reaches every control of the main window with the Stamp tool running, and a click can
/// hit each.
#[test]
fn tab_reaches_every_control_with_a_tool_running() {
    let mut shell = Shell::start();
    start_stamp(&mut shell);
    tab_reaches_every_control(&mut shell);
}

/// Tab reaches every control of the main window with the Stamp tool running in a small window,
/// and a click can hit each.
#[test]
fn tab_reaches_every_control_with_a_tool_running_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    start_stamp(&mut shell);
    tab_reaches_every_control(&mut shell);
}

/// The reach check reports the controls behind a dialog's backdrop.
#[test]
fn controls_behind_a_dialog_are_out_of_reach() {
    let mut shell = Shell::start();
    add_note(&mut shell);
    shell.run("shell.quit", ParamValues::new());
    let covered = shell.controls_out_of_reach();
    assert!(
        covered.iter().any(|control| control.contains("`New`")),
        "{covered:?}"
    );
}

/// Shift+Tab moves the keyboard focus back to the control Tab left.
#[test]
fn shift_tab_moves_the_focus_back() {
    let mut shell = Shell::start();
    shell.press("Tab");
    let first = shell.focused_label();
    shell.press("Tab");
    shell.press("Shift+Tab");
    assert!(first.is_some());
    assert_eq!(shell.focused_label(), first);
}

/// The panel focus command moves the keyboard focus into the panel.
#[test]
fn focus_next_panel_moves_keyboard_focus_into_the_panel() {
    let mut shell = Shell::start();
    add_note(&mut shell);
    shell.select_all();
    let sixth = KeyChord::new(Key::Function(6), Modifiers::default()).unwrap();
    let next = sixth.to_string();
    let properties = PanelId::parse("shell.properties").unwrap();
    for _ in 0..3 {
        shell.press(&next);
        if shell.app().focused_panel() == Some(properties.clone()) {
            break;
        }
    }
    assert_eq!(shell.app().focused_panel(), Some(properties));
    assert_eq!(shell.focused_label().as_deref(), Some("Width"));
}
