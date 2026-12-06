// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the Focus command in the 3D view: which view it acts on, what it frames and where it
//! puts the pivot.

use egui::{Event, Pos2};
use glam::{DVec3, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::scene::solid_of;
use seamwright_doc::view::{CameraPose, Projection, ViewCamera};
use seamwright_geom::Solid;
use seamwright_render::view3d::{Camera, bounding_sphere, frame};

use super::picking::{add, shell_with_view};
use crate::fixtures::Shell;
use crate::shell_mod::CMD_FOCUS_NEXT_PANEL;
use crate::view3d::{CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, camera_command};

/// The pose of the active camera of the active document.
fn pose(shell: &Shell) -> CameraPose {
    let open = shell.app().session().active_document().unwrap();
    *open.view_state().active_pose()
}

/// The middle of the 3D view's last frame.
fn middle(shell: &Shell) -> Pos2 {
    shell.app().view3d_rect().unwrap().center()
}

/// A point in the menu bar, over no pane.
fn over_no_pane() -> Pos2 {
    Pos2::new(2.0, 2.0)
}

/// The camera that framing the sphere (`centre`, `radius`) gives from `before`, with the aspect
/// of the 3D view's last frame.
fn framed(shell: &Shell, before: &CameraPose, centre: DVec3, radius: f64) -> Camera {
    let rect = shell.app().view3d_rect().unwrap();
    let aspect = f64::from(rect.width() / rect.height());
    frame(&Camera::from_pose(before), centre, radius, aspect)
}

/// Whether `pose` is at the eye and target of `camera`.
fn matches(pose: &CameraPose, camera: &Camera) -> bool {
    pose.eye.distance(camera.eye) < 1e-6 && pose.target.distance(camera.target) < 1e-6
}

/// The sphere that bounds every primitive of the active document.
fn all_bounds(shell: &Shell) -> (DVec3, f64) {
    let open = shell.app().session().active_document().unwrap();
    let solids: Vec<Solid> = open
        .editor()
        .document()
        .objects()
        .filter_map(solid_of)
        .collect();
    bounding_sphere(&solids)
}

/// The centre of a sphere primitive added by [`far_sphere`], in millimetres.
const FAR_CENTRE: DVec3 = dvec3(1000.0, 150.0, 0.0);

/// The radius of the sphere that bounds a sphere primitive of radius 150 mm.
fn far_radius() -> f64 {
    150.0 * 3.0_f64.sqrt()
}

/// Adds a cube at the origin and a sphere of radius 150 mm at [`FAR_CENTRE`], and returns the
/// sphere's id.
fn far_sphere(shell: &mut Shell) -> ObjectId {
    add(shell, "cube", DVec3::ZERO, None);
    add(shell, "sphere", FAR_CENTRE, Some(150.0))
}

/// F with the pointer over the 3D view frames the selected primitive and keeps the projection.
#[test]
fn f_frames_the_selected_primitive_in_the_3d_view_under_the_pointer() {
    let mut shell = shell_with_view();
    let sphere = far_sphere(&mut shell);
    shell.select(&[sphere]);
    let before = pose(&shell);
    let at = middle(&shell);
    shell.move_view3d(at);
    shell.press("F");
    let after = pose(&shell);
    let expected = framed(&shell, &before, FAR_CENTRE, far_radius());
    assert!(matches(&after, &expected), "{after:?} against {expected:?}");
    assert_eq!(after.projection, before.projection);
}

/// F with nothing selected frames every primitive.
#[test]
fn f_with_nothing_selected_frames_every_primitive() {
    let mut shell = shell_with_view();
    far_sphere(&mut shell);
    shell.select(&[]);
    let before = pose(&shell);
    let at = middle(&shell);
    shell.move_view3d(at);
    shell.press("F");
    let (centre, radius) = all_bounds(&shell);
    let expected = framed(&shell, &before, centre, radius);
    assert!(matches(&pose(&shell), &expected));
}

/// Focus in a side camera frames the selection and the camera stays orthographic.
#[test]
fn focus_in_a_side_camera_stays_orthographic() {
    let mut shell = shell_with_view();
    let sphere = far_sphere(&mut shell);
    shell.run_command(camera_command(ViewCamera::Top));
    shell.select(&[sphere]);
    let at = middle(&shell);
    shell.move_view3d(at);
    shell.press("F");
    let after = pose(&shell);
    assert!(matches!(after.projection, Projection::Orthographic { .. }));
    assert!(
        after.target.distance(FAR_CENTRE) < 1e-6,
        "{:?}",
        after.target
    );
}

/// Focus puts the pivot at the middle of what it frames in Selection and Smart modes and leaves
/// it at the origin in Origin mode.
#[test]
fn focus_moves_the_pivot_in_selection_and_smart_modes_and_not_in_origin_mode() {
    let mut shell = shell_with_view();
    let sphere = far_sphere(&mut shell);
    shell.select(&[sphere]);
    let at = middle(&shell);
    shell.move_view3d(at);
    for mode in [
        CMD_PIVOT_SELECTION,
        CMD_PIVOT_ORIGIN,
        CMD_PIVOT_SMART,
        CMD_PIVOT_ORIGIN,
    ] {
        shell.run_command(mode);
        shell.press("F");
        let pivot = pose(&shell).pivot;
        let expected = if mode == CMD_PIVOT_ORIGIN {
            DVec3::ZERO
        } else {
            FAR_CENTRE
        };
        assert!(pivot.distance(expected) < 1e-6, "{mode}: {pivot:?}");
    }
}

/// F with the pointer over no pane acts on the focused view.
#[test]
fn f_with_the_pointer_over_neither_view_acts_on_the_focused_view() {
    let mut shell = shell_with_view();
    let at = middle(&shell);
    shell.click_view3d(at, false);
    let sphere = far_sphere(&mut shell);
    shell.select(&[sphere]);
    assert_eq!(
        shell.app().focused_panel().unwrap().to_string(),
        "view3d.main"
    );
    shell.send(Event::PointerMoved(over_no_pane()));
    let before = pose(&shell);
    shell.press("F");
    let expected = framed(&shell, &before, FAR_CENTRE, far_radius());
    assert!(matches(&pose(&shell), &expected));
}

/// F with the pointer over no pane and a focused panel that is not a view changes no camera.
#[test]
fn f_does_nothing_when_the_focused_panel_is_not_a_view() {
    let mut shell = shell_with_view();
    let sphere = far_sphere(&mut shell);
    shell.select(&[sphere]);
    for _ in 0..16 {
        let focused = shell.app().focused_panel().map(|panel| panel.to_string());
        if focused.as_deref() == Some("scene.objects") {
            break;
        }
        shell.run_command(CMD_FOCUS_NEXT_PANEL);
    }
    let focused = shell.app().focused_panel().map(|panel| panel.to_string());
    assert_eq!(focused.as_deref(), Some("scene.objects"));
    shell.send(Event::PointerMoved(over_no_pane()));
    let before = pose(&shell);
    shell.press("F");
    assert_eq!(pose(&shell), before);
}

/// The Focus button at the end of the 3D bar frames the 3D view.
#[test]
fn the_focus_button_on_the_3d_bar_frames_the_3d_view() {
    let mut shell = shell_with_view();
    let sphere = far_sphere(&mut shell);
    shell.select(&[sphere]);
    let before = pose(&shell);
    shell.click("Focus");
    let expected = framed(&shell, &before, FAR_CENTRE, far_radius());
    assert!(matches(&pose(&shell), &expected));
}
