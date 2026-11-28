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
