// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin tool of the 3D view: clicks on cloth and on pins, the exclusion with the
//! Transform tool, and deleting a selected pin.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandId;
use seamwright_doc::Value;
use seamwright_doc::cloth::{ClothKinds, PinView};

use super::cloth::{centre_of, drawn_cloths, in_front_of, lock_piece, shell_with_piece, the_piece};
use super::picking::{add, selected};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::{CMD_PIN_TOOL, CMD_TRANSFORM_TOOL};

/// The pins of the active document.
fn pins_of(shell: &Shell) -> Vec<PinView> {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let kinds = ClothKinds::new();
    let objects = document.objects_of_kind(&kinds.pin);
    objects
        .filter_map(|object| PinView::read(object).ok())
        .collect()
}

/// Whether `command` is marked as on.
fn is_on(shell: &Shell, command: &str) -> bool {
    let id = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&id).unwrap().1
}

/// Adds a pin on the piece at its flat vertex 0, pinned at `at`.
fn add_pin_at(shell: &mut Shell, at: DVec3) {
    let piece = the_piece(shell);
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("at", Value::Point3(at)),
    ];
    shell.run_pattern("sim.add_pin", &params);
}

/// With the pin tool on, a click on a locked piece adds no pin.
#[test]
fn the_pin_tool_skips_a_locked_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    lock_piece(&mut shell, piece);
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
}

/// With the pin tool on, a click where a sphere hides the cloth starts no pin, and two clicks on
/// cloth nothing hides add one.
#[test]
fn a_primitive_in_front_of_the_cloth_blocks_the_pin_click() {
    let mut shell = shell_with_piece();
    let hidden = DVec3::new(300.0, 300.0, 300.0);
    let blocker = in_front_of(&shell, hidden, 200.0);
    add(&mut shell, "sphere", blocker, Some(50.0));
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    shell.click_view3d(shell.view3d_point(hidden), false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
    shell.click_view3d(shell.view3d_point(DVec3::new(500.0, 100.0, 300.0)), false);
    assert!(pins_of(&shell).is_empty());
    shell.click_view3d(shell.view3d_point(DVec3::new(100.0, 100.0, 300.0)), false);
    assert_eq!(pins_of(&shell).len(), 1);
}

/// Turning one of the pin tool and the Transform tool on turns the other off.
#[test]
fn the_pin_tool_and_the_transform_tool_are_exclusive() {
    let mut shell = shell_with_piece();
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
    shell.run_command(CMD_PIN_TOOL);
    assert!(is_on(&shell, CMD_PIN_TOOL) && !is_on(&shell, CMD_TRANSFORM_TOOL));
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
}

/// A click with the Transform tool selects a pin, and Delete removes it in one undo step.
#[test]
fn delete_removes_a_selected_pin() {
    let mut shell = shell_with_piece();
    let held = centre_of(&drawn_cloths(&shell)[0]) + DVec3::Z * 20.0;
    add_pin_at(&mut shell, held);
    shell.run_command(CMD_TRANSFORM_TOOL);
    shell.click_view3d(shell.view3d_point(held), false);
    assert_eq!(selected(&shell).len(), 1);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps + 1);
}
