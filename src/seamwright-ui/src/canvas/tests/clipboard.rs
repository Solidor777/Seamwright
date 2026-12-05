// SPDX-License-Identifier: GPL-3.0-only
//! Tests of copying and pasting pieces on the canvas.

use glam::dvec2;

use super::assert_point_close;
use crate::fixtures::{Shell, pattern_geometry, piece_bounds, piece_count, shell_rect, undo_len};

/// Mod+C copies the selected piece, and Mod+V in a new document, with the pointer over the
/// canvas, pastes it there at the pointer in one undo step.
#[test]
fn the_paste_shortcut_places_the_copy_at_the_pointer() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.press("Mod+C");
    shell.press("Mod+N");
    assert_eq!(piece_count(&shell), 0);
    shell.canvas_hover(dvec2(120.0, 20.0));
    shell.press("Mod+V");
    assert_eq!(piece_count(&shell), 1);
    assert_eq!(undo_len(&shell), 1);
    let geometry = pattern_geometry(&shell);
    let centre = piece_bounds(&shell, geometry.pieces()[0].id).centre();
    // The prompt bar of the running tool changes the canvas height by a few points while the
    // tool runs, which moves the view's centre vertically, so only x is exact.
    assert!((centre.x - 120.0).abs() < 1.0, "{centre}");
    assert!((centre.y - 20.0).abs() < 20.0, "{centre}");
    assert_eq!(shell.app().session().active_tool(), None);
}

/// Mod+V with the pointer off the canvas starts the placing step, and the next canvas click
/// places the copy, in one undo step.
#[test]
fn the_paste_shortcut_off_the_canvas_places_at_the_next_click() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.run_command("pattern.copy");
    let before = undo_len(&shell);
    shell.press("Mod+V");
    assert_eq!(piece_count(&shell), 1);
    assert!(shell.app().session().active_tool().is_some());
    shell.canvas_click(dvec2(120.0, 20.0));
    assert_eq!(piece_count(&shell), 2);
    assert_eq!(undo_len(&shell), before + 1);
}

/// Edit > Paste starts the placing step, and the next canvas click puts the copy's centre
/// there, in one undo step.
#[test]
fn the_paste_menu_entry_places_the_copy_at_the_next_click() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.run_command("pattern.copy");
    let before = undo_len(&shell);
    shell.click("Edit");
    shell.click("Paste");
    assert_eq!(piece_count(&shell), 1);
    shell.canvas_click(dvec2(120.0, 20.0));
    let geometry = pattern_geometry(&shell);
    assert_eq!(geometry.pieces().len(), 2);
    assert_eq!(undo_len(&shell), before + 1);
    let pasted = geometry.pieces()[1].id;
    assert_point_close(
        piece_bounds(&shell, pasted).centre(),
        dvec2(120.0, 20.0),
        1e-3,
    );
}
