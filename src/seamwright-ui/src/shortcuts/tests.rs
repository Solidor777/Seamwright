// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the reading of key events as chords and of shortcut dispatch.

use seamwright_cmd::{Action, CommandId, KeyChord, Modifiers, Platform, ToolId};
use seamwright_doc::ParamValues;

use super::chord_from_key;
use crate::fixtures::{Shell, all_keys, egui_key};

#[test]
fn every_key_round_trips_through_the_toolkit_key() {
    for key in all_keys() {
        let chord = chord_from_key(egui_key(key), egui::Modifiers::NONE, Platform::Linux);
        assert_eq!(
            chord,
            Some(KeyChord::new(key, Modifiers::default()).unwrap()),
            "{key:?}"
        );
    }
}

#[test]
fn the_command_modifier_follows_the_platform() {
    let ctrl = egui::Modifiers {
        ctrl: true,
        ..egui::Modifiers::NONE
    };
    let cmd = egui::Modifiers {
        mac_cmd: true,
        ..egui::Modifiers::NONE
    };
    let mod_s = KeyChord::parse("Mod+S").unwrap();
    assert_eq!(
        chord_from_key(egui::Key::S, ctrl, Platform::Windows),
        Some(mod_s)
    );
    assert_eq!(
        chord_from_key(egui::Key::S, ctrl, Platform::Linux),
        Some(mod_s)
    );
    assert_eq!(
        chord_from_key(egui::Key::S, cmd, Platform::MacOs),
        Some(mod_s)
    );
    let ctrl_s = KeyChord::parse("Ctrl+S").unwrap();
    assert_eq!(
        chord_from_key(egui::Key::S, ctrl, Platform::MacOs),
        Some(ctrl_s)
    );
    assert_ne!(ctrl_s, mod_s);
    let both = egui::Modifiers {
        ctrl: true,
        mac_cmd: true,
        ..egui::Modifiers::NONE
    };
    assert_eq!(
        chord_from_key(egui::Key::S, both, Platform::MacOs),
        KeyChord::parse("Mod+Ctrl+S").ok()
    );
    assert_eq!(
        chord_from_key(egui::Key::S, both, Platform::Windows),
        Some(mod_s)
    );
}

#[test]
fn a_key_the_keymap_has_no_name_for_gives_no_chord() {
    for key in [egui::Key::F25, egui::Key::Pipe, egui::Key::BrowserBack] {
        assert_eq!(
            chord_from_key(key, egui::Modifiers::NONE, Platform::Linux),
            None,
            "{key:?}"
        );
    }
}

#[test]
fn the_keymap_runs_the_bound_command_and_starts_bound_tools() {
    let mut shell = Shell::start();
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
    let tool = ToolId::parse("pad.stamp").unwrap();
    shell.app_mut().session_mut().keymap_mut().bind(
        KeyChord::parse("Mod+K").unwrap(),
        Action::Tool(tool.clone()),
    );
    shell.press("Mod+K");
    assert_eq!(shell.app().session().active_tool(), Some(&tool));
}

#[test]
fn shortcuts_do_not_fire_while_a_text_field_has_focus() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.select_all();
    shell.click("Title");
    shell.type_text("s");
    shell.press("Mod+N");
    shell.press("Mod+Z");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(
        shell
            .app()
            .session()
            .active_document()
            .unwrap()
            .editor()
            .document()
            .len(),
        1
    );
}

#[test]
fn shortcuts_still_fire_while_a_button_has_focus() {
    let mut shell = Shell::start();
    shell.focus("File");
    assert!(shell.is_focused("File"));
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
}

#[test]
fn a_held_key_runs_its_command_once() {
    let mut shell = Shell::start();
    shell.press_held("Mod+N", 3);
    assert_eq!(shell.app().session().documents().count(), 2);
}

#[test]
fn copy_cut_and_paste_events_reach_the_keymap() {
    let mut shell = Shell::start();
    let add = Action::Command(CommandId::parse("pad.add_note").unwrap());
    shell
        .app_mut()
        .session_mut()
        .keymap_mut()
        .bind(KeyChord::parse("Mod+C").unwrap(), add.clone());
    shell
        .app_mut()
        .session_mut()
        .keymap_mut()
        .bind(KeyChord::parse("Mod+V").unwrap(), add);
    let fragment = {
        let document = shell
            .app()
            .session()
            .active_document()
            .unwrap()
            .editor()
            .document();
        seamwright_doc::Fragment::extract(document, &[])
            .unwrap()
            .to_json()
    };
    shell.send(egui::Event::Copy);
    shell.send(egui::Event::Paste(fragment));
    shell.send(egui::Event::Cut);
    let document = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document();
    assert_eq!(document.len(), 2);
}

#[test]
fn shortcuts_wait_while_a_prompt_is_open() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
}
