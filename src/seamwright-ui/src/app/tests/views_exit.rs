// SPDX-License-Identifier: GPL-3.0-only
//! The exit check of the camera controls: a scene of primitives seen from every camera, a named
//! view saved and applied, and the project reopened on the same view.

use glam::DVec3;
use seamwright_doc::KindId;
use seamwright_doc::ObjectId;
use seamwright_doc::scene::{KIND_VIEW, view_of};
use seamwright_doc::view::{CameraPose, Projection, ViewCamera};

use super::exit_cases::click_menu;
use super::primitives::save_close_open;
use crate::fixtures::{Shell, object_ids, triple};

/// The label of each camera in the Camera list, with the direction the camera looks along in
/// world space.
const CAMERAS: [(ViewCamera, &str, DVec3); 7] = [
    (ViewCamera::Free, "Free Camera", DVec3::ZERO),
    (ViewCamera::Top, "Top", DVec3::NEG_Y),
    (ViewCamera::Bottom, "Bottom", DVec3::Y),
    (ViewCamera::Front, "Front", DVec3::NEG_Z),
    (ViewCamera::Back, "Back", DVec3::Z),
    (ViewCamera::Left, "Left", DVec3::X),
    (ViewCamera::Right, "Right", DVec3::NEG_X),
];

/// The active camera and its pose in the active document.
fn active(shell: &Shell) -> (ViewCamera, CameraPose) {
    let open = shell.app().session().active_document().unwrap();
    (open.view_state().active(), *open.view_state().active_pose())
}

/// The pose of every camera that has one, in the order of `ViewCamera::ALL`.
fn poses(shell: &Shell) -> Vec<(ViewCamera, CameraPose)> {
    let open = shell.app().session().active_document().unwrap();
    open.view_state()
        .cameras()
        .map(|(camera, pose)| (camera, *pose))
        .collect()
}

/// The screen point of the position of each of `ids`, in points.
fn screen_points(shell: &Shell, ids: &[ObjectId]) -> Vec<egui::Pos2> {
    ids.iter()
        .map(|id| shell.view3d_point(triple(shell, *id, "position")))
        .collect()
}

/// The number of named views of the active document.
fn view_count(shell: &Shell) -> usize {
    let kind = KindId::parse(KIND_VIEW).unwrap();
    let open = shell.app().session().active_document().unwrap();
    open.editor()
        .document()
        .objects_of_kind(&kind)
        .filter_map(view_of)
        .count()
}

/// Opens the Camera list of the 3D bar and clicks the entry `entry`.
fn choose(shell: &mut Shell, entry: &str) {
    shell.click("Camera");
    shell.click(entry);
}

/// A cube, a sphere and a cone seen from each of the seven cameras, a named view saved from the
/// Left camera and applied from the Free camera, and a save, close and open that bring back the
/// same cameras, display mode, named view and screen points.
#[test]
fn a_scene_seen_from_every_camera_reopens_on_the_same_named_view() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    click_menu(&mut shell, "scene.add_sphere");
    shell.enter_value("Position X", "400");
    click_menu(&mut shell, "scene.add_cone");
    shell.enter_value("Position X", "-400");
    let ids = object_ids(&shell);
    assert_eq!(ids.len(), 3);

    for (camera, label, direction) in CAMERAS {
        choose(&mut shell, label);
        let (now, pose) = active(&shell);
        assert_eq!(now, camera);
        if camera.is_side() {
            let view = (pose.target - pose.eye).normalize();
            assert!(view.dot(direction) > 0.999, "{label} looks along {view}");
            assert!(matches!(pose.projection, Projection::Orthographic { .. }));
        }
        let rect = shell.app().view3d_rect().unwrap();
        for point in screen_points(&shell, &ids) {
            assert!(rect.contains(point), "{label}: {point} is outside {rect}");
        }
    }

    choose(&mut shell, "Left");
    let left = active(&shell);
    choose(&mut shell, "Save Current View");
    assert_eq!(view_count(&shell), 1);
    choose(&mut shell, "Free Camera");
    assert_eq!(active(&shell).0, ViewCamera::Free);
    choose(&mut shell, "View 1");
    assert_eq!(active(&shell), left);

    let display = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .view_state()
        .display();
    let cameras = poses(&shell);
    let points = screen_points(&shell, &ids);

    save_close_open(&mut shell, &dialogs, "views.seamwright");
    shell.step();
    assert_eq!(active(&shell), left);
    assert_eq!(poses(&shell), cameras);
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.view_state().display(), display);
    assert_eq!(view_count(&shell), 1);
    for (after, before) in screen_points(&shell, &ids).iter().zip(&points) {
        assert!(
            (*after - *before).length() < 0.5,
            "{after} against {before}"
        );
    }
}
