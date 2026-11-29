// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the system clipboard bridge.

use glam::{DVec2, dvec2};

use crate::fixtures::{Shell, piece_count, shell_rect};

/// Mod+C puts the fragment's JSON text in the system clipboard output.
#[test]
fn copying_writes_the_fragment_text_to_the_system_clipboard() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    assert!(text.contains("\"seamwright-fragment\""));
}

/// Fragment text copied in one shell pastes into another shell that never copied.
#[test]
fn pasting_fragment_text_from_another_instance_inserts_it() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    let mut other = Shell::start();
    other.paste_text(&text);
    assert_eq!(piece_count(&other), 1);
}

/// Edit > Paste reads the system clipboard: text from another program pastes nothing, even
/// though the session still holds the last copied piece.
#[test]
fn menu_paste_after_foreign_text_pastes_nothing() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    shell.set_system_clipboard("plain words from a mail program");
    let before = piece_count(&shell);
    shell.click_menu_entry("pattern.paste");
    assert_eq!(piece_count(&shell), before);
    assert!(shell.has("The clipboard holds no pattern pieces."));
}

/// Edit > Paste pastes the fragment text the system clipboard holds, in a shell whose session
/// clipboard is empty.
#[test]
fn menu_paste_inserts_the_fragment_in_the_system_clipboard() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    let mut other = Shell::start();
    other.set_system_clipboard(&text);
    other.click_menu_entry("pattern.paste");
    assert_eq!(piece_count(&other), 1);
}

/// Mirror Paste from the command palette reads the system clipboard: with a fragment there and an
/// empty session clipboard it pastes, and with foreign text it pastes nothing.
#[test]
fn palette_mirror_paste_reads_the_system_clipboard() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    let mut other = Shell::start();
    other.set_system_clipboard(&text);
    other.run_from_palette("pattern.mirror_paste");
    assert_eq!(piece_count(&other), 1);
    other.set_system_clipboard("plain words from a mail program");
    other.run_from_palette("pattern.mirror_paste");
    assert_eq!(piece_count(&other), 1);
    assert!(other.has("The clipboard holds no pattern pieces."));
}

/// Mod+Shift+V reads the system clipboard too.
#[test]
fn mod_shift_v_after_foreign_text_pastes_nothing() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    shell.set_system_clipboard("plain words from a mail program");
    let before = piece_count(&shell);
    shell.press("Mod+Shift+V");
    assert_eq!(piece_count(&shell), before);
    assert!(shell.has("The clipboard holds no pattern pieces."));
}

/// Text that is not a fragment pastes nothing, even when an in-app copy exists, and the status
/// line says so.
#[test]
fn foreign_clipboard_text_pastes_nothing() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let before = piece_count(&shell);
    shell.paste_text("plain words from a mail program");
    assert_eq!(piece_count(&shell), before);
    assert!(shell.has("The clipboard holds no pattern pieces."));
}
