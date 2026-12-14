// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of the camera controls, driven only by pointer events on the views and
//! bars, key presses and menu and preference clicks: mouse orbit, pan and zoom, the camera list,
//! the side-view preference, named views, Focus and a save that keeps the view state.

use egui::vec2;
use glam::{DVec3, dvec2};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::{KIND_VIEW, view_of};
use seamwright_doc::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState};
use seamwright_doc::{KindId, Value};

use super::exit_cases::click_menu;
use super::primitives::save_close_open;
use crate::fixtures::{FakeDialogs, Shell, undo_len};

/// The view state of the active document, cloned.
fn state(shell: &Shell) -> ViewState {
    let open = shell.app().session().active_document().unwrap();
    open.view_state().clone()
}

/// The pose of the active camera of the active document.
fn pose(shell: &Shell) -> CameraPose {
    *state(shell).active_pose()
}

/// Whether the active document has unsaved changes.
fn modified(shell: &Shell) -> bool {
    let open = shell.app().session().active_document().unwrap();
    open.editor().is_modified()
}

/// The named views of the active document, in id order.
fn named_views(shell: &Shell) -> Vec<seamwright_doc::scene::NamedView> {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    let open = shell.app().session().active_document().unwrap();
    let objects = open.editor().document().objects_of_kind(&kind);
    objects.filter_map(view_of).collect()
}

/// A shell showing the 3D view with one cube added from the Piece menu and the document saved, so
/// that it holds no unsaved change.
fn saved_shell_with_cube() -> (Shell, FakeDialogs) {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    dialogs.answer_save(Some(shell.root().join("camera.seamwright")));
    shell.press("Mod+S");
    assert!(!modified(&shell));
    (shell, dialogs)
}

/// Opens the Camera list of the 3D bar and clicks the entry `entry`.
pub(super) fn choose_camera_entry(shell: &mut Shell, entry: &str) {
    shell.click("Camera");
    shell.click(entry);
}

/// A right drag turns the Free camera about its pivot, a middle drag leaves the world point under
/// the press under the pointer, the wheel brings the eye nearer, and none of them modifies the
/// document or adds an undo step.
#[test]
fn orbit_pan_and_zoom_with_the_mouse() {
    let (mut shell, _dialogs) = saved_shell_with_cube();
    let steps = undo_len(&shell);
    let centre = DVec3::new(0.0, 100.0, 0.0);

    let before = pose(&shell);
    let from = shell.view3d_point(centre);
    shell.right_drag_view3d(from, from + vec2(60.0, 0.0), 6);
    let orbited = pose(&shell);
    assert_eq!(state(&shell).active(), ViewCamera::Free);
    assert!(orbited.eye.distance(before.eye) > 1.0, "{:?}", orbited.eye);
    let radius = before.eye.distance(orbited.pivot);
    assert!((orbited.eye.distance(orbited.pivot) - radius).abs() < 1e-6);
    assert!(!modified(&shell));

    let anchor = pose(&shell).target;
    let press = shell.view3d_point(anchor);
    let to = press + vec2(40.0, 25.0);
    shell.middle_drag_view3d(press, to, 5);
    let under = shell.view3d_point(anchor);
    assert!(
        (under - to).length() < 0.5,
        "the point is at {under}, not {to}"
    );
    assert!(!modified(&shell));

    let at = shell.view3d_point(centre);
    let panned = pose(&shell);
    shell.wheel_view3d(at, 100.0);
    assert!(pose(&shell).eye.distance(centre) < panned.eye.distance(centre));
    assert!(!modified(&shell));
    assert_eq!(undo_len(&shell), steps);
}

/// Choosing Top in the Camera list makes it the active camera looking down, and a middle drag of
/// 80 points to the right moves the origin's screen point 80 points to the right.
#[test]
fn switch_to_top_from_the_bar_and_pan() {
    let (mut shell, _dialogs) = saved_shell_with_cube();
    choose_camera_entry(&mut shell, "Top");
    assert_eq!(state(&shell).active(), ViewCamera::Top);
    let top = pose(&shell);
    let view = (top.eye - top.target).normalize();
    assert!(view.dot(DVec3::Y) > 0.999, "the view direction is {view}");
    assert!(matches!(top.projection, Projection::Orthographic { .. }));

    let origin = shell.view3d_point(DVec3::ZERO);
    shell.middle_drag_view3d(origin, origin + vec2(80.0, 0.0), 8);
    let moved = shell.view3d_point(DVec3::ZERO);
    assert!(
        (moved - (origin + vec2(80.0, 0.0))).length() < 0.5,
        "the origin is at {moved}, not {}",
        origin + vec2(80.0, 0.0)
    );
    assert_eq!(state(&shell).active(), ViewCamera::Top);
}

/// With the preference off a right drag in the Front camera changes nothing. With the Navigation
/// page's checkbox ticked, the same drag makes the Free camera active, orthographic and turned.
#[test]
fn orbit_in_a_side_camera_with_the_preference_off_and_on() {
    let (mut shell, _dialogs) = saved_shell_with_cube();
    choose_camera_entry(&mut shell, "Front");
    let front = pose(&shell);
    let from = shell.view3d_point(DVec3::new(0.0, 100.0, 0.0));
    shell.right_drag_view3d(from, from + vec2(60.0, 20.0), 6);
    assert_eq!(state(&shell).active(), ViewCamera::Front);
    assert_eq!(pose(&shell), front);

    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Navigation");
    shell.click("Orbiting a side view switches to the Free camera");
    shell.press("Escape");
    assert!(!shell.app().preferences_open());

    let from = shell.view3d_point(DVec3::new(0.0, 100.0, 0.0));
    shell.right_drag_view3d(from, from + vec2(60.0, 20.0), 6);
    let free = pose(&shell);
    assert_eq!(state(&shell).active(), ViewCamera::Free);
    assert!(matches!(free.projection, Projection::Orthographic { .. }));
    assert!(free.eye.distance(front.eye) > 1.0, "{:?}", free.eye);
    assert_eq!(state(&shell).pose(ViewCamera::Front), Some(&front));
}

/// A view saved from the Camera list is named "View 1", applies, is renamed through the prompt,
/// and applying it again from Front puts the saved camera and pose back.
#[test]
fn save_rename_switch_away_and_apply_a_named_view() {
    let (mut shell, _dialogs) = saved_shell_with_cube();
    let from = shell.view3d_point(DVec3::new(0.0, 100.0, 0.0));
    shell.right_drag_view3d(from, from + vec2(60.0, 0.0), 6);
    let saved = pose(&shell);

    choose_camera_entry(&mut shell, "Save Current View");
    let views = named_views(&shell);
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].name, "View 1");
    assert_eq!(views[0].camera, ViewCamera::Free);
    assert_eq!(views[0].pose, saved);

    choose_camera_entry(&mut shell, "View 1");
    let applied = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .applied_view();
    assert!(applied.is_some());

    choose_camera_entry(&mut shell, "Rename View…");
    assert!(shell.prompt_open(), "status: {}", shell.status());
    shell.answer_prompt(&[("Name", "Overview")]);
    assert_eq!(named_views(&shell)[0].name, "Overview");

    choose_camera_entry(&mut shell, "Front");
    assert_eq!(state(&shell).active(), ViewCamera::Front);
    assert_ne!(pose(&shell), saved);

    choose_camera_entry(&mut shell, "Overview");
    assert_eq!(state(&shell).active(), ViewCamera::Free);
    assert_eq!(pose(&shell), saved);
}

/// F with the pointer over the pattern canvas frames the selected piece there, and F with the
/// pointer over the 3D view puts the target at the centre of the selected sphere.
#[test]
fn f_frames_the_selection_in_each_view() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let far = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(200.0, 0.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let fitted = shell.app().canvas_status().unwrap().view.zoom;
    shell.canvas_click(dvec2(50.0, 50.0));
    let open = shell.app().session().active_document().unwrap();
    let piece = PatternGeometry::build(open.editor().document()).pieces()[0].id;
    assert_eq!(open.selection().ids(), [piece]);
    shell.canvas_hover(dvec2(50.0, 50.0));
    shell.press("F");
    let view = shell.app().canvas_status().unwrap().view;
    assert!(view.zoom > fitted, "{} against {fitted}", view.zoom);
    assert!(view.visible().max.x < 200.0, "{:?}", view.visible());

    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    click_menu(&mut shell, "scene.add_sphere");
    shell.enter_value("Position X", "800");
    let centre = DVec3::new(800.0, 150.0, 0.0);
    let cube_front = shell.view3d_point(DVec3::new(0.0, 100.0, 100.0));
    shell.click_view3d(cube_front, false);
    let sphere_centre = shell.view3d_point(centre);
    shell.click_view3d(sphere_centre, false);
    shell.move_view3d(sphere_centre);
    shell.press("F");
    let target = pose(&shell).target;
    assert!(target.distance(centre) < 1e-6, "the target is {target}");
}

/// The Right camera after a pan, the Wireframe display mode and one named view come back from a
/// save, a close and an open with the active camera, every pose, the display mode and the view
/// equal.
#[test]
fn save_reopen_and_find_the_same_camera_display_and_views() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    choose_camera_entry(&mut shell, "Right");
    let from = shell.view3d_point(DVec3::ZERO);
    shell.middle_drag_view3d(from, from + vec2(30.0, 10.0), 3);
    shell.click("Display");
    shell.click("Wireframe");
    choose_camera_entry(&mut shell, "Save Current View");

    let saved = state(&shell);
    assert_eq!(saved.active(), ViewCamera::Right);
    assert_eq!(saved.display(), DisplayMode::Wireframe);
    let saved_views = named_views(&shell);
    assert_eq!(saved_views.len(), 1);

    save_close_open(&mut shell, &dialogs, "camera.seamwright");
    let reopened = state(&shell);
    assert_eq!(reopened.active(), saved.active());
    assert_eq!(reopened.display(), saved.display());
    let poses = |state: &ViewState| -> Vec<(ViewCamera, CameraPose)> {
        state
            .cameras()
            .map(|(camera, pose)| (camera, *pose))
            .collect()
    };
    assert_eq!(poses(&reopened), poses(&saved));
    assert_eq!(named_views(&shell), saved_views);
}
