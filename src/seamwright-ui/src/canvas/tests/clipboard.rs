// SPDX-License-Identifier: GPL-3.0-only
//! Tests of copying and pasting pieces on the canvas.

use glam::dvec2;

use super::assert_point_close;
use crate::fixtures::{Shell, pattern_geometry, piece_bounds, shell_rect};

/// The number of pieces in the active document.
fn piece_count(shell: &Shell) -> usize {
    pattern_geometry(shell).pieces().len()
}

/// Mod+C copies the selected piece, and Mod+V in a new document pastes it there.
#[test]
fn copy_and_paste_by_keyboard_between_two_documents() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.press("Mod+C");
    shell.press("Mod+N");
    assert_eq!(piece_count(&shell), 0);
    shell.press("Mod+V");
    assert_eq!(piece_count(&shell), 1);
}

/// The paste tool puts the copy's centre at the click.
#[test]
fn paste_here_places_the_copy_at_the_click() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.run_command("pattern.copy");
    shell.click("Paste Here");
    shell.canvas_click(dvec2(120.0, 20.0));
    let geometry = pattern_geometry(&shell);
    assert_eq!(geometry.pieces().len(), 2);
    let pasted = geometry.pieces()[1].id;
    assert_point_close(
        piece_bounds(&shell, pasted).centre(),
        dvec2(120.0, 20.0),
        1e-3,
    );
}
