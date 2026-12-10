// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of the 2D and 3D right-click menus: pointer events, key presses and menu
//! clicks only, and a project saved and opened again with a locked primitive.

use egui::{Modifiers, vec2};
use glam::{DVec2, dvec2, dvec3};
use seamwright_doc::scene::is_locked;
use seamwright_doc::{ObjectId, Value};

use super::exit_cases::click_menu;
use super::primitives::save_close_open;
use crate::fixtures::{
    Shell, object_ids, pattern_geometry, piece_bounds, piece_count, triple, undo_len, value_of,
};

/// The offset in millimetres that Paste in Place gives a piece: 10 mm right and 10 mm down.
const PIECE_OFFSET: DVec2 = DVec2::new(10.0, -10.0);

/// The sizes, in the schema's parameter names, that make two cubes equal.
const CUBE_VALUES: [&str; 6] = ["position", "rotation", "scale", "width", "height", "depth"];

/// The ids selected in the active document.
fn selected(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// Whether the primitive `id` is locked.
fn locked(shell: &Shell, id: ObjectId) -> bool {
    let open = shell.app().session().active_document().unwrap();
    is_locked(open.editor().document().object(id).unwrap())
}

/// The placement and size values of the cube `id`.
fn cube_values(shell: &Shell, id: ObjectId) -> Vec<Value> {
    CUBE_VALUES
        .iter()
        .map(|name| value_of(shell, id, name))
        .collect()
}

/// The ids of the cubes of the active document in id order.
fn cube_ids(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.editor()
        .document()
        .objects()
        .filter(|object| object.kind().to_string() == "scene.cube")
        .map(|object| object.id())
        .collect()
}

/// Draws a 200 mm by 100 mm rectangle piece through the Piece menu and its prompt and returns
/// its id.
fn draw_rectangle(shell: &mut Shell) -> ObjectId {
    click_menu(shell, "pattern.create_rectangle");
    shell.answer_prompt(&[("Width", "200"), ("Height", "100")]);
    pattern_geometry(shell).pieces()[0].id
}

/// The pieces of the active document in id order.
fn piece_ids(shell: &Shell) -> Vec<ObjectId> {
    pattern_geometry(shell)
        .pieces()
        .iter()
        .map(|piece| piece.id)
        .collect()
}

/// The screen position of an empty point inside the 3D view.
fn on_space(shell: &Shell) -> egui::Pos2 {
    shell.app().view3d_rect().unwrap().min + vec2(30.0, 30.0)
}

/// The screen position of the middle of the cubes the tests add.
fn on_cubes(shell: &Shell) -> egui::Pos2 {
    shell.view3d_point(dvec3(0.0, 100.0, 0.0))
}

/// A cube copied and pasted from the 3D menu, locked and unlocked from it, saved with one cube
/// locked and opened again, then locked and unlocked in bulk from the Piece menu.
#[test]
fn the_3d_menu_copies_pastes_locks_and_unlocks_through_the_window() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    click_menu(&mut shell, "scene.add_cube");
    shell.show_panel("view3d.main");
    let first = object_ids(&shell)[0];

    let at = on_cubes(&shell);
    shell.right_click_view3d(at);
    assert_eq!(
        shell.menu_labels(),
        [
            "Copy",
            "Paste in Place",
            "Delete",
            "Lock Selected",
            "Focus",
            "Reset Cloth",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
    shell.click("Copy");

    let space = on_space(&shell);
    shell.right_click_view3d(space);
    assert_eq!(
        shell.menu_labels(),
        [
            "Paste in Place",
            "Reset Cloth",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
    shell.click("Paste in Place");
    let ids = object_ids(&shell);
    assert_eq!(ids.len(), 2);
    let second = ids[1];
    assert_eq!(cube_values(&shell, first), cube_values(&shell, second));
    assert_eq!(selected(&shell), vec![second]);

    shell.right_click_view3d(at);
    assert_eq!(selected(&shell), vec![first]);
    shell.click("Lock Selected");
    assert!(locked(&shell, first));
    assert!(!locked(&shell, second));
    assert!(selected(&shell).is_empty());

    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![second]);
    shell.right_click_view3d(at);
    assert_eq!(
        shell.menu_labels(),
        [
            "Copy",
            "Paste in Place",
            "Unlock",
            "Focus",
            "Reset Cloth",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
    assert_eq!(selected(&shell), vec![first]);
    shell.close_menus();

    let before = (
        triple(&shell, first, "position"),
        triple(&shell, second, "position"),
    );
    save_close_open(&mut shell, &dialogs, "cubes.seamwright");
    let reopened = object_ids(&shell);
    assert_eq!(reopened, ids);
    assert!(locked(&shell, first));
    assert!(!locked(&shell, second));
    assert_eq!(
        (
            triple(&shell, first, "position"),
            triple(&shell, second, "position")
        ),
        before
    );

    click_menu(&mut shell, "pattern.unlock_all");
    assert!(!locked(&shell, first) && !locked(&shell, second));
    click_menu(&mut shell, "pattern.lock_all");
    shell.answer_prompt(&[("Category", "Primitives")]);
    assert!(locked(&shell, first) && locked(&shell, second));
}

/// A locked cube copied from its own menu and pasted from the empty-space menu: the copy keeps the
/// original's values and its lock.
#[test]
fn a_locked_cube_is_copied_from_its_menu_and_pasted_with_its_values_and_lock() {
    let mut shell = Shell::start();
    click_menu(&mut shell, "scene.add_cube");
    shell.show_panel("view3d.main");
    let first = object_ids(&shell)[0];
    let at = on_cubes(&shell);
    shell.right_click_view3d(at);
    shell.click("Lock Selected");
    assert!(selected(&shell).is_empty());

    shell.right_click_view3d(at);
    assert_eq!(selected(&shell), vec![first]);
    shell.click("Copy");
    let space = on_space(&shell);
    shell.right_click_view3d(space);
    shell.click("Paste in Place");

    let cubes = cube_ids(&shell);
    assert_eq!(cubes.len(), 2);
    assert_eq!(cube_values(&shell, cubes[0]), cube_values(&shell, cubes[1]));
    assert!(locked(&shell, cubes[0]) && locked(&shell, cubes[1]));
}

/// Focus from the menu of a locked cube frames it.
#[test]
fn focus_from_the_menu_of_a_locked_cube_frames_it() {
    let mut shell = Shell::start();
    click_menu(&mut shell, "scene.add_cube");
    shell.show_panel("view3d.main");
    let at = on_cubes(&shell);
    shell.right_click_view3d(at);
    shell.click("Lock Selected");
    let before = *shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active_pose();

    shell.right_click_view3d(at);
    shell.click("Focus");
    let after = *shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active_pose();
    assert_ne!(after, before);
    assert!(
        after.target.distance(dvec3(0.0, 100.0, 0.0)) < 1e-6,
        "{:?}",
        after.target
    );
}

/// A piece copied, pasted, deleted, locked and unlocked from the 2D menu.
#[test]
fn the_2d_menu_copies_pastes_deletes_and_locks_through_the_window() {
    let mut shell = Shell::start();
    let first = draw_rectangle(&mut shell);
    shell.show_panel("canvas.pattern");
    let bounds = piece_bounds(&shell, first);
    let inside = (bounds.min + bounds.max) / 2.0;

    shell.canvas_right_click(inside);
    assert_eq!(
        shell.menu_labels(),
        [
            "Copy",
            "Paste in Place",
            "Delete",
            "Lock Selected",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
    shell.click("Copy");

    shell.canvas_right_click(dvec2(inside.x, bounds.max.y + 40.0));
    assert_eq!(
        shell.menu_labels(),
        ["Paste in Place", "New", "Open…", "Command Palette…"]
    );
    shell.click("Paste in Place");
    let pieces = piece_ids(&shell);
    assert_eq!(pieces.len(), 2);
    let second = pieces[1];
    let moved = piece_bounds(&shell, second);
    assert!((moved.min - (bounds.min + PIECE_OFFSET)).length() < 1e-6);
    assert!((moved.max - (bounds.max + PIECE_OFFSET)).length() < 1e-6);

    shell.canvas_right_click(dvec2(bounds.max.x + 5.0, inside.y));
    shell.click("Delete");
    assert_eq!(piece_ids(&shell), vec![first]);

    shell.canvas_right_click(inside);
    shell.click("Lock Selected");
    assert!(pattern_geometry(&shell).is_locked(first));
    shell.canvas_right_click(inside);
    assert!(shell.has_in_menu("Unlock"));
    assert!(!shell.has_in_menu("Copy"));
    shell.click("Unlock");
    assert!(!pattern_geometry(&shell).is_locked(first));
}

/// A locked cube selected from the object list stays when Delete is pressed or chosen from the
/// Edit menu, the status line says it is locked, and no undo step is added.
#[test]
fn delete_refuses_a_locked_cube_selected_from_the_object_list() {
    let mut shell = Shell::start();
    click_menu(&mut shell, "scene.add_cube");
    shell.show_panel("view3d.main");
    let cube = object_ids(&shell)[0];
    let at = on_cubes(&shell);
    shell.right_click_view3d(at);
    shell.click("Lock Selected");
    assert!(locked(&shell, cube));

    shell.click("Cube 1");
    assert_eq!(selected(&shell), vec![cube]);
    let undo = undo_len(&shell);
    shell.press("Delete");
    assert_eq!(object_ids(&shell), vec![cube]);
    assert_eq!(shell.status(), "Delete failed: This object is locked.");
    assert_eq!(undo_len(&shell), undo);

    click_menu(&mut shell, "seamwright.delete");
    assert_eq!(object_ids(&shell), vec![cube]);
    assert_eq!(shell.status(), "Delete failed: This object is locked.");
    assert_eq!(undo_len(&shell), undo);
}

/// A locked piece selected from the object list stays when Delete is pressed or chosen from the
/// Edit menu, the status line says it is locked, and no undo step is added.
#[test]
fn delete_refuses_a_locked_piece_selected_from_the_object_list() {
    let mut shell = Shell::start();
    let piece = draw_rectangle(&mut shell);
    shell.show_panel("canvas.pattern");
    let bounds = piece_bounds(&shell, piece);
    shell.canvas_right_click((bounds.min + bounds.max) / 2.0);
    shell.click("Lock Selected");
    assert!(pattern_geometry(&shell).is_locked(piece));

    shell.click("Piece 1");
    assert_eq!(selected(&shell), vec![piece]);
    let undo = undo_len(&shell);
    shell.press("Delete");
    assert_eq!(piece_ids(&shell), vec![piece]);
    assert_eq!(shell.status(), "Delete failed: This object is locked.");
    assert_eq!(undo_len(&shell), undo);

    click_menu(&mut shell, "seamwright.delete");
    assert_eq!(piece_ids(&shell), vec![piece]);
    assert_eq!(shell.status(), "Delete failed: This object is locked.");
    assert_eq!(undo_len(&shell), undo);
}

/// A piece and a cube copied together paste as a piece moved by the offset and a cube on its
/// original, and one undo removes both.
#[test]
fn a_piece_and_a_cube_copied_together_paste_the_piece_offset_and_the_cube_in_place() {
    let mut shell = Shell::start();
    let piece = draw_rectangle(&mut shell);
    click_menu(&mut shell, "scene.add_cube");
    let cube = *object_ids(&shell).last().unwrap();
    let objects = object_ids(&shell).len();
    let bounds = piece_bounds(&shell, piece);

    shell.click("Piece 1");
    shell.click_with("Cube 1", Modifiers::COMMAND);
    assert_eq!(selected(&shell).len(), 2);
    shell.press("Mod+C");
    let undo = undo_len(&shell);
    click_menu(&mut shell, "pattern.paste");
    assert_eq!(undo_len(&shell), undo + 1);

    let pieces = piece_ids(&shell);
    assert_eq!(pieces.len(), 2);
    let moved = piece_bounds(&shell, pieces[1]);
    assert!((moved.min - (bounds.min + PIECE_OFFSET)).length() < 1e-6);
    let cubes = cube_ids(&shell);
    assert_eq!(cubes.len(), 2);
    assert_eq!(cube_values(&shell, cubes[1]), cube_values(&shell, cube));

    shell.press("Mod+Z");
    assert_eq!(piece_count(&shell), 1);
    assert_eq!(cube_ids(&shell), vec![cube]);
    assert_eq!(object_ids(&shell).len(), objects);
}

/// Mod+V with only a cube on the clipboard pastes at once from the 3D view in front: a second
/// cube lands on the original in one undo step and no paste tool waits for a click.
#[test]
fn mod_v_pastes_a_copied_cube_at_once_with_the_3d_view_in_front() {
    let mut shell = Shell::start();
    click_menu(&mut shell, "scene.add_cube");
    shell.show_panel("view3d.main");
    let first = object_ids(&shell)[0];
    let at = on_cubes(&shell);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![first]);
    shell.press("Mod+C");

    let undo = undo_len(&shell);
    shell.press("Mod+V");

    assert!(shell.app().session().active_tool().is_none());
    let cubes = cube_ids(&shell);
    assert_eq!(cubes.len(), 2);
    assert_eq!(cube_values(&shell, cubes[1]), cube_values(&shell, first));
    assert_eq!(undo_len(&shell), undo + 1);
    shell.press("Mod+Z");
    assert_eq!(cube_ids(&shell), vec![first]);
}

/// Mod+V with a piece and a cube on the clipboard still starts the placing step: no cube is added
/// until the next canvas click, which places the piece and the cube in one undo step.
#[test]
fn mod_v_with_a_piece_and_a_cube_waits_for_the_placing_click() {
    let mut shell = Shell::start();
    draw_rectangle(&mut shell);
    click_menu(&mut shell, "scene.add_cube");
    shell.click("Piece 1");
    shell.click_with("Cube 1", Modifiers::COMMAND);
    assert_eq!(selected(&shell).len(), 2);
    shell.press("Mod+C");

    let undo = undo_len(&shell);
    shell.press("Mod+V");
    assert!(shell.app().session().active_tool().is_some());
    assert_eq!(piece_count(&shell), 1);
    assert_eq!(cube_ids(&shell).len(), 1);
    assert_eq!(undo_len(&shell), undo);

    shell.canvas_click(dvec2(120.0, 20.0));
    assert_eq!(piece_count(&shell), 2);
    assert_eq!(cube_ids(&shell).len(), 2);
    assert_eq!(undo_len(&shell), undo + 1);
}

/// A piece drawn through the Piece menu is cloth in the 3D view: a right click on it selects it
/// and offers Reset Cloth, and Reset Cloth is off once the piece is deleted.
#[test]
fn the_3d_menu_offers_reset_cloth_on_a_piece_through_the_window() {
    let mut shell = Shell::start();
    let piece = draw_rectangle(&mut shell);
    shell.show_panel("view3d.main");
    shell.select(&[]);
    let bounds = piece_bounds(&shell, piece);
    let middle = (bounds.min + bounds.max) / 2.0;
    let at = shell.view3d_point(dvec3(middle.x, middle.y, 300.0));
    shell.right_click_view3d(at);
    assert_eq!(selected(&shell), vec![piece]);
    assert!(shell.has_in_menu("Reset Cloth"));
    assert!(shell.is_enabled("Reset Cloth"));
    shell.click("Delete");
    let space = on_space(&shell);
    shell.right_click_view3d(space);
    assert!(shell.has_in_menu("Reset Cloth"));
    assert!(!shell.is_enabled("Reset Cloth"));
}
