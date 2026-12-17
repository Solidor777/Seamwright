// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view's context menu: when it opens, what it offers over a primitive, a locked
//! primitive and empty space, and what its entries do.

use std::time::{Duration, Instant};

use egui::{Pos2, vec2};
use glam::{DVec3, dvec3};
use seamwright_doc::scene::{is_locked, placement_values, solid_of};
use seamwright_doc::view::CameraPose;
use seamwright_doc::{ObjectId, ParamValues};

use super::cloth::{centre_of, drawn_cloths, shell_with_piece, the_piece};
use super::picking::{add, selected, shell_with_view};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::CMD_PIVOT_SELECTION;
use seamwright_sim::CMD_SIMULATE;

/// The cube's position in millimetres: its centre is at (0, 100, 0).
const CUBE_AT: DVec3 = DVec3::ZERO;

/// A shell whose 3D view holds a cube and a sphere, with nothing selected.
fn shell_with_two() -> (Shell, ObjectId, ObjectId) {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", CUBE_AT, None);
    let sphere = add(&mut shell, "sphere", dvec3(400.0, 150.0, 0.0), None);
    shell.select(&[]);
    (shell, cube, sphere)
}

/// The screen position of the cube's centre.
fn on_cube(shell: &Shell) -> Pos2 {
    shell.view3d_point(dvec3(0.0, 100.0, 0.0))
}

/// A screen position inside the view that no primitive covers.
fn on_space(shell: &Shell) -> Pos2 {
    shell.app().view3d_rect().unwrap().min + vec2(30.0, 30.0)
}

/// The pose of the active camera of the active document.
fn pose(shell: &Shell) -> CameraPose {
    *shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active_pose()
}

/// Whether the primitive `id` is locked.
fn locked(shell: &Shell, id: ObjectId) -> bool {
    let open = shell.app().session().active_document().unwrap();
    is_locked(open.editor().document().object(id).unwrap())
}

/// Whether the document holds the object `id`.
fn exists(shell: &Shell, id: ObjectId) -> bool {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().object(id).is_some()
}

/// The placement values of the primitive `id`.
fn placement(shell: &Shell, id: ObjectId) -> ParamValues {
    let open = shell.app().session().active_document().unwrap();
    placement_values(&solid_of(open.editor().document().object(id).unwrap()).unwrap())
}

/// A right click on a primitive offers its entries above the shared ones.
#[test]
fn a_right_click_on_a_primitive_offers_its_entries_in_order() {
    let (mut shell, _, _) = shell_with_two();
    let at = on_cube(&shell);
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
}

/// A right click on empty space offers Paste and the shared entries and leaves the selection.
#[test]
fn a_right_click_on_empty_space_offers_paste_and_the_shared_entries() {
    let (mut shell, _, sphere) = shell_with_two();
    shell.select(&[sphere]);
    let at = on_space(&shell);
    shell.right_click_view3d(at);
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
    assert_eq!(selected(&shell), vec![sphere]);
}

/// A right press that moves 3 points is a click that opens the menu; one that moves 5 points
/// orbits and opens none.
#[test]
fn a_right_drag_of_three_points_opens_the_menu_and_five_points_orbits_without_it() {
    let (mut shell, _, _) = shell_with_two();
    let before = pose(&shell);
    let from = on_cube(&shell);
    shell.right_drag_view3d(from, from + vec2(3.0, 0.0), 1);
    assert!(shell.has_in_menu("Copy"));
    assert_eq!(pose(&shell), before);
    shell.close_menus();
    shell.right_drag_view3d(from, from + vec2(5.0, 0.0), 1);
    assert!(!shell.has_in_menu("Copy"));
    assert_ne!(pose(&shell), before);
}

/// A right click on a primitive the selection does not hold selects it alone.
#[test]
fn a_right_click_selects_an_unselected_primitive() {
    let (mut shell, cube, sphere) = shell_with_two();
    shell.select(&[sphere]);
    let at = on_cube(&shell);
    shell.right_click_view3d(at);
    assert_eq!(selected(&shell), vec![cube]);
}

/// Delete acts on the right-clicked primitive, not on the selection it replaced.
#[test]
fn delete_from_the_menu_removes_only_the_right_clicked_primitive() {
    let (mut shell, cube, sphere) = shell_with_two();
    shell.select(&[sphere]);
    let undo = undo_len(&shell);
    let at = on_cube(&shell);
    shell.right_click_view3d(at);
    shell.click("Delete");
    assert!(!exists(&shell, cube));
    assert!(exists(&shell, sphere));
    assert_eq!(undo_len(&shell), undo + 1);
}

/// Copy on one primitive and Paste in Place on empty space put a second cube on the first.
#[test]
fn copy_then_paste_from_the_menu_puts_a_cube_on_its_original() {
    let (mut shell, cube, _) = shell_with_two();
    let at = on_cube(&shell);
    shell.right_click_view3d(at);
    shell.click("Copy");
    let undo = undo_len(&shell);
    let space = on_space(&shell);
    shell.right_click_view3d(space);
    shell.click("Paste in Place");
    let copy = selected(&shell);
    assert_eq!(copy.len(), 1);
    assert_ne!(copy[0], cube);
    assert_eq!(placement(&shell, copy[0]), placement(&shell, cube));
    assert_eq!(undo_len(&shell), undo + 1);
}

/// Lock Selected locks the primitive; afterwards a click skips it and a right click selects it and
/// offers Copy, Paste in Place, Unlock and Focus. Unlock clears the lock in one undo step.
#[test]
fn lock_from_the_menu_locks_the_primitive_and_offers_unlock() {
    let (mut shell, cube, _) = shell_with_two();
    let at = on_cube(&shell);
    let undo = undo_len(&shell);
    shell.right_click_view3d(at);
    shell.click("Lock Selected");
    assert!(locked(&shell, cube));
    assert!(selected(&shell).is_empty());
    assert_eq!(undo_len(&shell), undo + 1);
    shell.click_view3d(at, false);
    assert!(selected(&shell).is_empty());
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
    assert_eq!(selected(&shell), vec![cube]);
    shell.click("Unlock");
    assert!(!locked(&shell, cube));
    assert_eq!(undo_len(&shell), undo + 2);
}

/// Focus from the menu frames the 3D view even when the object list last had the panel focus.
#[test]
fn focus_from_the_menu_frames_the_3d_view_after_another_pane_had_the_focus() {
    let (mut shell, _, _) = shell_with_two();
    shell.run_command(CMD_PIVOT_SELECTION);
    shell.click("Cube 1");
    let before = pose(&shell);
    let at = on_cube(&shell);
    shell.right_click_view3d(at);
    shell.click("Focus");
    let after = pose(&shell);
    assert_ne!(after, before);
    assert!(
        after.target.distance(dvec3(0.0, 100.0, 0.0)) < 1e-6,
        "{:?}",
        after.target
    );
}

/// The longest a test waits for the worker, in seconds.
const WAIT_BOUND_S: u64 = 10;

/// A right click on a piece selects it and offers the selection entries and Reset Cloth.
#[test]
fn a_right_click_on_a_piece_selects_it_and_offers_reset_cloth() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[]);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.right_click_view3d(at);
    assert_eq!(selected(&shell), vec![piece]);
    assert!(shell.has_in_menu("Reset Cloth"));
    assert!(shell.is_enabled("Reset Cloth"));
}

/// Reset Cloth from the menu puts a draped piece back to flat at its placement.
#[test]
fn timed_reset_cloth_from_the_menu_flattens_a_draped_piece() {
    let mut shell = shell_with_piece();
    let flat = drawn_cloths(&shell)[0].positions().to_vec();
    shell.run_command(CMD_SIMULATE);
    let handle = shell.app().session().active().unwrap();
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    while !shell
        .app()
        .sim()
        .snapshot(handle)
        .is_some_and(|snapshot| snapshot.steps >= 24)
    {
        assert!(Instant::now() < bound, "no 24 steps within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.run_command(CMD_SIMULATE);
    shell.select(&[]);
    let draped = drawn_cloths(&shell)[0].positions().to_vec();
    assert_ne!(draped, flat);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.right_click_view3d(at);
    shell.click("Reset Cloth");
    assert_eq!(drawn_cloths(&shell)[0].positions(), flat);
}

/// With no piece in the document, Reset Cloth is in the menu but off.
#[test]
fn reset_cloth_is_off_in_a_document_with_no_piece() {
    let (mut shell, _, _) = shell_with_two();
    let space = on_space(&shell);
    shell.right_click_view3d(space);
    assert!(shell.has_in_menu("Reset Cloth"));
    assert!(!shell.is_enabled("Reset Cloth"));
}
