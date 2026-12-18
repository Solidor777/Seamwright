// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view in the shell: where it opens, what a click selects, and what it shows
//! without a graphics adapter.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};

use crate::fixtures::{Shell, piece_bounds, shell_rect};

/// Adds the primitive of `kind` (`cube`, `sphere`, `cone`), puts it at `position` in millimetres
/// with the radius `radius` when given, and returns its id.
pub(super) fn add(shell: &mut Shell, kind: &str, position: DVec3, radius: Option<f64>) -> ObjectId {
    shell.run(&format!("scene.add_{kind}"), ParamValues::new());
    let id = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects()
        .last()
        .unwrap()
        .id();
    let mut params = ParamValues::new();
    params.insert(ParamName::new("objects").unwrap(), Value::RefList(vec![id]));
    params.insert(
        ParamName::new("position").unwrap(),
        Value::List(vec![Value::Point3(position)]),
    );
    if let Some(radius) = radius {
        params.insert(
            ParamName::new("radius").unwrap(),
            Value::List(vec![Value::mm(radius)]),
        );
    }
    shell.run("scene.transform", params);
    id
}

/// The ids selected in the active document.
pub(super) fn selected(shell: &Shell) -> Vec<ObjectId> {
    shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .selection()
        .ids()
        .to_vec()
}

/// A shell whose 3D view is the tab in front.
pub(super) fn shell_with_view() -> Shell {
    let mut shell = Shell::start();
    shell.show_panel("view3d.main");
    shell
}

/// A click at the world point `world` in millimetres, with Shift held when `shift` is set.
fn click_at(shell: &mut Shell, world: DVec3, shift: bool) {
    let at = shell.view3d_point(world);
    shell.click_view3d(at, shift);
}

/// A primitive's id after a click on the middle of its front face.
#[test]
fn clicking_a_primitive_selects_it() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[]);
    click_at(&mut shell, dvec3(0.0, 100.0, 100.0), false);
    assert_eq!(selected(&shell), vec![cube]);
}

/// A click on a point of the ground that no primitive covers empties the selection.
#[test]
fn clicking_empty_space_clears_the_selection() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[cube]);
    click_at(&mut shell, dvec3(-600.0, 0.0, 0.0), false);
    assert!(selected(&shell).is_empty());
}

/// Shift-click adds a primitive to the selection and removes a selected one.
#[test]
fn shift_click_adds_and_removes() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let sphere = add(&mut shell, "sphere", dvec3(500.0, 150.0, 0.0), None);
    shell.select(&[]);
    click_at(&mut shell, dvec3(0.0, 100.0, 100.0), false);
    click_at(&mut shell, dvec3(500.0, 150.0, 0.0), true);
    assert_eq!(selected(&shell), vec![cube, sphere]);
    click_at(&mut shell, dvec3(0.0, 100.0, 100.0), true);
    assert_eq!(selected(&shell), vec![sphere]);
}

/// Where two primitives project to the same point, a click selects the nearer one.
#[test]
fn the_nearer_primitive_wins_a_click() {
    let mut shell = shell_with_view();
    let _cube = add(&mut shell, "cube", DVec3::ZERO, None);
    // On the line from the eye through (0, 100, 100), at z = 600 mm: y = 1000 - 900 * 1400 / 1900.
    let sphere = add(
        &mut shell,
        "sphere",
        dvec3(0.0, 336.842, 600.0),
        Some(100.0),
    );
    shell.select(&[]);
    click_at(&mut shell, dvec3(0.0, 100.0, 100.0), false);
    assert_eq!(selected(&shell), vec![sphere]);
}

/// Locks the primitive `id` through `pattern.lock`.
pub(super) fn lock(shell: &mut Shell, id: ObjectId) {
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![id]))]);
}

/// A click on a locked primitive selects nothing and clears the selection.
#[test]
fn a_click_on_a_locked_primitive_selects_nothing() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let sphere = add(&mut shell, "sphere", dvec3(500.0, 150.0, 0.0), None);
    lock(&mut shell, cube);
    shell.select(&[sphere]);
    click_at(&mut shell, dvec3(0.0, 100.0, 100.0), false);
    assert!(selected(&shell).is_empty());
}

/// A click on a locked primitive picks the unlocked one behind it.
#[test]
fn a_click_picks_an_unlocked_primitive_behind_a_locked_one() {
    let mut shell = shell_with_view();
    let front = dvec3(0.0, 100.0, 400.0);
    let cube = add(&mut shell, "cube", dvec3(0.0, 0.0, 400.0), None);
    let eye = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active_pose()
        .eye;
    let behind = eye + (front - eye) * ((eye.z + 400.0) / (eye.z - 400.0));
    let sphere = add(&mut shell, "sphere", behind, None);
    let (a, b) = (shell.view3d_point(front), shell.view3d_point(behind));
    assert!((a - b).length() < 2.0, "{a:?} against {b:?}");
    lock(&mut shell, cube);
    shell.select(&[]);
    shell.click_view3d(a, false);
    assert_eq!(selected(&shell), vec![sphere]);
}

/// The test shell has no graphics adapter, so the view says so.
#[test]
fn without_a_gpu_the_view_shows_its_message() {
    let shell = shell_with_view();
    assert!(shell.has("The 3D view needs a graphics adapter, and none is available."));
}

/// A selection of a piece and a primitive still draws the canvas, and the transform panel
/// reads the piece's bounds.
#[test]
fn a_selection_holding_a_primitive_still_draws_the_2d_canvas() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    let cone = add(&mut shell, "cone", DVec3::ZERO, None);
    shell.select(&[piece, cone]);
    shell.show_panel("canvas.pattern");
    shell.show_panel("canvas.transform");
    let status = shell
        .app()
        .canvas_status()
        .expect("the canvas drew a frame");
    assert_eq!(status.drawn_pieces, 1);
    assert_eq!(shell.field_number("X"), Some(50.0));
    assert_eq!(piece_bounds(&shell, piece).max, dvec2(100.0, 50.0));
}
