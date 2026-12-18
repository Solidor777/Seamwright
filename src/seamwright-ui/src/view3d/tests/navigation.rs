// SPDX-License-Identifier: GPL-3.0-only
//! Tests of mouse navigation in the 3D view: right-drag orbit, middle-drag pan and the wheel.

use egui::{PointerButton, Pos2, vec2};
use glam::{DVec3, dvec3};
use seamwright_cmd::Modifiers;
use seamwright_doc::scene::solid_of;
use seamwright_doc::view::{CameraPose, Projection, ViewCamera};
use seamwright_geom::Solid;
use seamwright_render::view3d::{Camera, first_hit};

use super::picking::{add, shell_with_view};
use crate::fixtures::{Shell, centre_and_unit, triple, undo_len};
use crate::view3d::{CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, camera_command};
use crate::{DragGesture, PointerButton as GestureButton};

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

/// The camera that is active in the active document.
fn active(shell: &Shell) -> ViewCamera {
    shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .active()
}

/// The middle of the 3D view's last frame.
fn middle(shell: &Shell) -> Pos2 {
    shell.app().view3d_rect().unwrap().center()
}

/// A shell whose 3D view holds a cube at the origin.
fn shell_with_cube() -> Shell {
    let mut shell = shell_with_view();
    add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[]);
    shell
}

/// Turns on the preference that makes a side-camera orbit hand over to the Free camera.
fn switch_on(shell: &mut Shell) {
    shell
        .app_mut()
        .preferences_mut()
        .navigation
        .orbit_side_switches_free = true;
}

/// Maps the orbit gesture to the left button with no modifier and no key, and lets an orbit in a
/// side camera hand over to the Free camera so that it moves every camera.
pub(super) fn orbit_with_left_button(shell: &mut Shell) {
    let navigation = &mut shell.app_mut().preferences_mut().navigation;
    navigation.orbit = Some(DragGesture {
        button: GestureButton::Primary,
        modifiers: Modifiers::default(),
        held_key: None,
    });
    navigation.orbit_side_switches_free = true;
}

/// With orbit on the left button, a press on a gizmo handle and a drag orbits the camera and
/// leaves the object and the undo list alone.
#[test]
fn a_left_orbit_that_starts_on_a_handle_moves_only_the_camera() {
    let mut shell = shell_with_view();
    let cone = add(&mut shell, "cone", DVec3::ZERO, None);
    orbit_with_left_button(&mut shell);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let steps_before = undo_len(&shell);
    let before = pose(&shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    shell.drag_view3d(from, from + vec2(60.0, 0.0), false, 5);
    assert_ne!(pose(&shell), before);
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps_before);
}

/// A right drag of 60 points to the right turns the Free camera about the origin pivot: the eye
/// goes to negative X, its distance from the pivot is kept and the pose records the pivot.
#[test]
fn right_drag_orbits_the_free_camera() {
    let mut shell = shell_with_cube();
    shell.run_command(CMD_PIVOT_ORIGIN);
    let before = pose(&shell);
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(60.0, 0.0), 6);
    let after = pose(&shell);
    assert_eq!(active(&shell), ViewCamera::Free);
    assert!(after.eye.x < 0.0, "the eye is at {}", after.eye);
    assert!((after.eye.length() - before.eye.length()).abs() < 1e-6);
    assert_eq!(after.pivot, DVec3::ZERO);
}

/// A middle drag leaves the world point that was under the press under the release point.
#[test]
fn middle_drag_pans() {
    let mut shell = shell_with_cube();
    let from = shell.view3d_point(DVec3::ZERO);
    let to = from + vec2(40.0, 25.0);
    shell.middle_drag_view3d(from, to, 5);
    let under = shell.view3d_point(DVec3::ZERO);
    assert!(
        (under - to).length() < 0.5,
        "the point is at {under}, not {to}"
    );
}

/// One wheel turn of 100 points inward over a point of the cube keeps that point under the pointer and moves
/// the eye nearer to it.
#[test]
fn wheel_zooms_toward_the_pointer() {
    let mut shell = shell_with_cube();
    let hit = dvec3(50.0, 200.0, 50.0);
    let at = shell.view3d_point(hit);
    let before = pose(&shell);
    shell.wheel_view3d(at, 100.0);
    let after = pose(&shell);
    assert!(after.eye.distance(hit) < before.eye.distance(hit));
    let under = shell.view3d_point(hit);
    assert!(
        (under - at).length() < 1.0,
        "the point is at {under}, not {at}"
    );
}

/// A right press and release without movement leaves the camera alone.
#[test]
fn a_right_click_without_movement_leaves_the_camera() {
    let mut shell = shell_with_cube();
    let before = pose(&shell);
    let at = middle(&shell);
    shell.right_click_view3d(at);
    assert_eq!(pose(&shell), before);
}

/// A right press that moves 3 points before its release is a click, and the next one that moves 5
/// points orbits.
#[test]
fn a_right_drag_of_three_points_is_a_click_and_five_points_orbits() {
    let mut shell = shell_with_cube();
    let before = pose(&shell);
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(3.0, 0.0), 1);
    assert_eq!(pose(&shell), before);
    shell.right_drag_view3d(from, from + vec2(5.0, 0.0), 1);
    assert_ne!(pose(&shell), before);
}

/// With the preference off, a right drag in the Right camera changes nothing.
#[test]
fn orbit_in_a_side_camera_with_the_preference_off_does_nothing() {
    let mut shell = shell_with_cube();
    shell.run_command(camera_command(ViewCamera::Right));
    let before = pose(&shell);
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(60.0, 20.0), 6);
    assert_eq!(active(&shell), ViewCamera::Right);
    assert_eq!(pose(&shell), before);
}

/// With the preference on, a right drag in the Right camera makes the Free camera active with the
/// Right camera's orthographic height, and a drag that returns to its press point leaves the
/// Free camera exactly at the Right camera's eye and target.
#[test]
fn orbit_in_a_side_camera_with_the_preference_on_hands_free_the_exact_side_view() {
    let mut shell = shell_with_cube();
    switch_on(&mut shell);
    shell.run_command(camera_command(ViewCamera::Right));
    let right = pose(&shell);
    let Projection::Orthographic { height } = right.projection else {
        panic!("the Right camera is orthographic");
    };
    let from = middle(&shell);
    shell.press_button_view3d(from, PointerButton::Secondary);
    shell.move_view3d(from + vec2(5.0, 0.0));
    shell.move_view3d(from);
    let free = pose(&shell);
    assert_eq!(active(&shell), ViewCamera::Free);
    assert_eq!(free.projection, Projection::Orthographic { height });
    assert!(
        free.eye.distance(right.eye) < 1e-6,
        "{} {}",
        free.eye,
        right.eye
    );
    assert!(free.target.distance(right.target) < 1e-6);
    shell.move_view3d(from + vec2(60.0, 0.0));
    shell.release_button_view3d(from + vec2(60.0, 0.0), PointerButton::Secondary);
    assert_ne!(pose(&shell).eye, right.eye);
    let state = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .clone();
    assert_eq!(state.pose(ViewCamera::Right), Some(&right));
}

/// Under the Selection pivot the Free camera turns about the centre of the selected primitive.
#[test]
fn selection_pivot_turns_about_the_selection_centre() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", dvec3(500.0, 0.0, 0.0), None);
    shell.select(&[cube]);
    shell.run_command(CMD_PIVOT_SELECTION);
    let before = pose(&shell);
    let centre = dvec3(500.0, 100.0, 0.0);
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(60.0, 0.0), 6);
    let after = pose(&shell);
    assert!(after.pivot.distance(centre) < 1e-6, "{}", after.pivot);
    assert!((after.eye.distance(centre) - before.eye.distance(centre)).abs() < 1e-6);
    assert!((after.target.distance(centre) - before.target.distance(centre)).abs() < 1e-6);
}

/// Under the Smart pivot the Free camera turns about the point of the cube hit by the ray through
/// the middle of the view.
#[test]
fn smart_pivot_turns_about_the_hit_under_the_view_centre() {
    let mut shell = shell_with_cube();
    shell.run_command(CMD_PIVOT_SMART);
    let before = pose(&shell);
    let solids: Vec<Solid> = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects()
        .filter_map(solid_of)
        .collect();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = glam::dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let ray = Camera::from_pose(&before).ray(viewport / 2.0, viewport);
    let expected = first_hit(&solids, &ray).expect("the ray through the middle meets the cube");
    assert!(expected.length() > 1.0);
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(60.0, 0.0), 6);
    let after = pose(&shell);
    assert!(after.pivot.distance(expected) < 1e-6, "{}", after.pivot);
}

/// In the Top camera a middle drag moves the view and the wheel changes its height; the camera
/// stays the Top camera.
#[test]
fn pan_and_zoom_work_in_a_side_camera() {
    let mut shell = shell_with_cube();
    shell.run_command(camera_command(ViewCamera::Top));
    let before = pose(&shell);
    let from = middle(&shell);
    shell.middle_drag_view3d(from, from + vec2(40.0, 0.0), 4);
    let panned = pose(&shell);
    assert_ne!(panned.target, before.target);
    shell.wheel_view3d(from, 100.0);
    let zoomed = pose(&shell);
    let (Projection::Orthographic { height: wide }, Projection::Orthographic { height: near }) =
        (panned.projection, zoomed.projection)
    else {
        panic!("a side camera is orthographic");
    };
    assert!(near < wide);
    assert_eq!(active(&shell), ViewCamera::Top);
}

/// Orbiting, panning and zooming add no undo step and leave the document's modified state alone.
#[test]
fn mouse_navigation_leaves_the_document_unmodified() {
    let mut shell = shell_with_cube();
    let modified = |shell: &Shell| {
        shell
            .app()
            .session()
            .active_document()
            .unwrap()
            .editor()
            .is_modified()
    };
    let (steps, was) = (undo_len(&shell), modified(&shell));
    let from = middle(&shell);
    shell.right_drag_view3d(from, from + vec2(60.0, 10.0), 6);
    shell.middle_drag_view3d(from, from + vec2(30.0, 30.0), 3);
    shell.wheel_view3d(from, 200.0);
    assert_eq!(undo_len(&shell), steps);
    assert_eq!(modified(&shell), was);
}
