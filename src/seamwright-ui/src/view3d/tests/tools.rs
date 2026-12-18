// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the six tools of the 3D view: the tool that is active at the start, the keys, the
//! slot that holds Move, Rotate, Scale and Transform, and how Pin and Escape change the active tool.

use glam::{DVec2, DVec3};
use seamwright_cmd::{CheckKind, CommandId, ToolId};
use seamwright_doc::{ObjectId, Value};
use seamwright_render::view3d::Camera;

use super::cloth::{centre_of, drawn_cloths, the_piece};
use super::picking::{selected, shell_with_view};
use super::slots::hold;
use crate::fixtures::{Shell, triple, undo_len};
use crate::view3d::{
    CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM, CMD_PIN_TOOL,
    CMD_SELECT_TOOL,
};

/// A shell with the 3D view shown and a 400 mm by 300 mm piece, selected.
fn piece_shell() -> (Shell, ObjectId) {
    let mut shell = shell_with_view();
    let size = [("width", Value::mm(400.0)), ("height", Value::mm(300.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    (shell, piece)
}

/// Whether the last scene the view drew has gizmo lines.
fn handles_drawn(shell: &Shell) -> bool {
    !shell.app().view3d_drawn().unwrap().0.gizmo.lines.is_empty()
}

/// Whether the command `id` is marked as the chosen one of its group.
fn chosen(shell: &Shell, id: &str) -> bool {
    let command = CommandId::parse(id).unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Choice, true))
}

/// Whether the Pin tool is on.
fn pin_on(shell: &Shell) -> bool {
    let command = CommandId::parse(CMD_PIN_TOOL).unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
}

/// The middle of the drawn cloth and the millimetres one point of the view stands for there.
fn centre_and_unit(shell: &Shell) -> (DVec3, f64) {
    let centre = centre_of(&drawn_cloths(shell)[0]);
    let open = shell.app().session().active_document().unwrap();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = DVec2::new(f64::from(rect.width()), f64::from(rect.height()));
    let camera = Camera::from_pose(open.view_state().active_pose());
    (centre, camera.pixel_size_at(centre, viewport))
}

/// The screen point of the middle of the piece's drawn cloth.
fn point_on(shell: &Shell) -> egui::Pos2 {
    shell.view3d_point(centre_and_unit(shell).0)
}

/// Drags the world Y ring of the piece's handles from 45 to 75 degrees.
fn drag_y_ring(shell: &mut Shell) {
    let (centre, unit) = centre_and_unit(shell);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let from = shell.view3d_point(on_ring(45.0));
    let to = shell.view3d_point(on_ring(75.0));
    shell.drag_view3d(from, to, false, 5);
}

/// The 3D rotation of the piece.
fn rotation_of(shell: &Shell, piece: ObjectId) -> DVec3 {
    triple(shell, piece, "rotation")
}

/// A selected piece shows Move handles at once.
#[test]
fn a_new_document_with_a_selected_piece_shows_move_handles() {
    let (shell, _) = piece_shell();
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    assert!(handles_drawn(&shell));
}

/// R over the 3D view chooses Rotate, the slot shows it and a drag on a ring turns the piece in
/// one undo step.
#[test]
fn r_over_the_3d_view_chooses_rotate_and_a_ring_drag_turns_the_piece() {
    let (mut shell, piece) = piece_shell();
    shell.press_over("view3d.main", "R");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
    assert!(handles_drawn(&shell));
    assert!(shell.has("Rotate Tool") && shell.is_selected("Rotate Tool"));
    let (steps, turned_from) = (undo_len(&shell), rotation_of(&shell, piece));
    drag_y_ring(&mut shell);
    assert_eq!(undo_len(&shell), steps + 1);
    assert_ne!(rotation_of(&shell, piece), turned_from);
}

/// R over the 2D view keeps its 2D meaning and leaves the 3D tool alone.
#[test]
fn r_over_the_2d_view_starts_rectangle_piece_and_keeps_the_3d_tool() {
    let (mut shell, _) = piece_shell();
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "R");
    let rectangle = ToolId::parse("pattern.rectangle").unwrap();
    assert_eq!(shell.app().session().active_tool(), Some(&rectangle));
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
}

/// T over the 2D view leaves the 3D tool alone; over the 3D view it chooses Transform, which the slot then shows.
#[test]
fn t_over_the_3d_view_chooses_transform_and_not_over_the_2d_view() {
    let (mut shell, _) = piece_shell();
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "T");
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    shell.show_panel("view3d.main");
    shell.press_over("view3d.main", "T");
    assert!(chosen(&shell, CMD_GIZMO_TRANSFORM));
    assert!(handles_drawn(&shell));
    assert!(shell.has("Transform Tool") && shell.is_selected("Transform Tool"));
}

/// The slot's menu lists the four tools with their keys, and a row makes its tool the face.
#[test]
fn the_transform_slot_menu_lists_four_tools_with_their_keys() {
    let (mut shell, _) = piece_shell();
    hold(&mut shell, "Move Tool");
    for (label, key) in [
        ("Move Tool", "W"),
        ("Rotate Tool", "R"),
        ("Scale Tool", "E"),
        ("Transform Tool", "T"),
    ] {
        assert!(shell.has_in_menu(label), "{label}");
        assert_eq!(shell.menu_shortcut(label).as_deref(), Some(key), "{label}");
    }
    shell.click("Transform Tool");
    assert!(chosen(&shell, CMD_GIZMO_TRANSFORM));
    assert!(shell.has("Transform Tool") && shell.is_selected("Transform Tool"));
}

/// A secondary click opens the slot's menu and leaves the tool as it was.
#[test]
fn a_secondary_click_opens_the_transform_slot_menu() {
    let (mut shell, _) = piece_shell();
    shell.secondary_click("Move Tool");
    assert!(shell.has_in_menu("Rotate Tool") && shell.has_in_menu("Scale Tool"));
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
}

/// Q hides the handles, and a click still selects.
#[test]
fn q_hides_the_handles_and_a_click_still_selects() {
    let (mut shell, piece) = piece_shell();
    shell.press_over("view3d.main", "Q");
    assert!(chosen(&shell, CMD_SELECT_TOOL));
    assert!(!handles_drawn(&shell));
    shell.select(&[]);
    let at = point_on(&shell);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![piece]);
}

/// W chooses Move with the pointer over the grid or the top bar of the 3D view.
#[test]
fn w_over_the_grid_or_the_top_bar_chooses_move() {
    let (mut shell, _) = piece_shell();
    for label in ["Pin Tool", "Projection"] {
        shell.run_command(CMD_SELECT_TOOL);
        shell.hover(shell.rect_of(label).center());
        shell.press("W");
        assert!(chosen(&shell, CMD_GIZMO_MOVE), "{label}");
    }
}

/// A click on the lit Pin button returns to the tool that was active before Pin.
#[test]
fn a_click_on_the_lit_pin_button_returns_to_the_tool_before() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "R");
    shell.click("Pin Tool");
    assert!(pin_on(&shell) && !chosen(&shell, CMD_GIZMO_ROTATE));
    shell.click("Pin Tool");
    assert!(!pin_on(&shell) && chosen(&shell, CMD_GIZMO_ROTATE));
}

/// Escape with Pin active and no pin started returns to the tool before Pin.
#[test]
fn escape_with_no_pin_started_returns_from_pin_to_the_tool_before() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "E");
    shell.click("Pin Tool");
    shell.press_over("view3d.main", "Escape");
    assert!(!pin_on(&shell) && chosen(&shell, CMD_GIZMO_SCALE));
}

/// Escape never changes a transform tool.
#[test]
fn escape_with_a_transform_tool_active_leaves_it_active() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "R");
    shell.press_over("view3d.main", "Escape");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
}

/// A tool chosen by its key becomes the face of the slot.
#[test]
fn a_key_chosen_tool_becomes_the_slot_face() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "E");
    assert!(shell.has("Scale Tool") && shell.is_selected("Scale Tool"));
    assert!(!shell.has("Move Tool"));
}

/// A shortcut set in Preferences for a tool keeps the tool's panel.
#[test]
fn a_rebound_tool_key_keeps_its_panel() {
    let (mut shell, _) = piece_shell();
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Keyboard");
    shell.enter_value("Filter", "Rotate Tool");
    shell.click("Add Shortcut for Rotate Tool");
    shell.press("Y");
    shell.press("Escape");
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "Y");
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    shell.show_panel("view3d.main");
    shell.press_over("view3d.main", "Y");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
}
