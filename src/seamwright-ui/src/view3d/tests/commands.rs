// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the camera, projection, display, pivot, axes and snap commands of the 3D view.

use std::f64::consts::{FRAC_PI_4, FRAC_PI_8};

use glam::DVec3;
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState};
use seamwright_doc::{Message, Value};
use seamwright_render::view3d::{GizmoAxes, PivotMode};

use super::picking::shell_with_view;
use crate::fixtures::{Shell, undo_len};
use crate::view3d::commands::{CMD_CAMERA_FREE, CMD_SET_MOVE_STEP, CMD_SET_SCALE_STEP};
use crate::view3d::{
    CMD_AXES_RELATIVE, CMD_AXES_WORLD, CMD_DISPLAY_LIT, CMD_DISPLAY_SHADED, CMD_DISPLAY_WIREFRAME,
    CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, CMD_PROJECTION_ORTHOGRAPHIC,
    CMD_PROJECTION_PERSPECTIVE, CMD_SET_TURN_STEP, CMD_TOGGLE_MOVE_SNAP, CMD_TOGGLE_SCALE_SNAP,
    CMD_TOGGLE_TURN_SNAP, camera_command,
};

/// The saved view of the active document.
fn state_of(shell: &Shell) -> ViewState {
    let open = shell.app().session().active_document().unwrap();
    open.view_state().clone()
}

/// The check state of the command `id`.
fn check_of(shell: &Shell, id: &str) -> Option<(CheckKind, bool)> {
    let command = CommandId::parse(id).unwrap();
    shell.app().session().check_state(&command)
}

/// Replaces the saved view of the active document with `state`.
fn set_state(shell: &mut Shell, state: ViewState) {
    let handle = shell.app().session().active().unwrap();
    assert!(shell.app_mut().session_mut().set_view_state(handle, state));
}

/// The width over the height of the 3D view's last frame, or 1 before it drew.
fn aspect(shell: &Shell) -> f64 {
    shell
        .app()
        .view3d_rect()
        .map_or(1.0, |rect| f64::from(rect.width() / rect.height()))
}

/// Each camera command makes its camera active, and only its camera's command is marked.
#[test]
fn each_camera_command_makes_its_camera_active() {
    let mut shell = Shell::start();
    for camera in ViewCamera::ALL {
        shell.run_command(camera_command(camera));
        assert_eq!(state_of(&shell).active(), camera);
        for other in ViewCamera::ALL {
            let expected = Some((CheckKind::Choice, other == camera));
            assert_eq!(check_of(&shell, camera_command(other)), expected);
        }
    }
}

/// A side camera used for the first time is framed on the bounding sphere of the whole scene.
#[test]
fn a_side_camera_is_framed_on_the_scene_at_first_use() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    shell.run_command(camera_command(ViewCamera::Top));
    let state = state_of(&shell);
    let pose = state.pose(ViewCamera::Top).unwrap();
    let centre = DVec3::new(0.0, 150.0, 0.0);
    let radius = 150.0 * 3.0_f64.sqrt();
    assert!(pose.target.distance(centre) < 1e-9, "{:?}", pose.target);
    assert!(pose.pivot.distance(centre) < 1e-9, "{:?}", pose.pivot);
    let Projection::Orthographic { height } = pose.projection else {
        panic!("a side camera is orthographic");
    };
    let expected = 2.0 * radius * f64::max(1.0, 1.0 / aspect(&shell));
    assert!((height - expected).abs() < 1e-6, "{height} {expected}");
}

/// A side camera that has a pose keeps it when it is used again.
#[test]
fn a_side_camera_keeps_its_pose_when_used_again() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_cube");
    shell.run_command(camera_command(ViewCamera::Top));
    let mut state = state_of(&shell);
    let mut moved = *state.pose(ViewCamera::Top).unwrap();
    moved.eye += DVec3::new(30.0, 0.0, 0.0);
    moved.target += DVec3::new(30.0, 0.0, 0.0);
    state.set_pose(ViewCamera::Top, moved);
    set_state(&mut shell, state);
    shell.run_command(CMD_CAMERA_FREE);
    shell.run_command(camera_command(ViewCamera::Top));
    assert_eq!(state_of(&shell).pose(ViewCamera::Top), Some(&moved));
}

/// The digit keys choose the cameras: 0 Free, 1 Front, 2 Back, 3 Left, 4 Right, 5 Top, 6 Bottom.
#[test]
fn the_digit_keys_choose_the_cameras() {
    let mut shell = Shell::start();
    let keys = [
        ("1", ViewCamera::Front),
        ("2", ViewCamera::Back),
        ("3", ViewCamera::Left),
        ("4", ViewCamera::Right),
        ("5", ViewCamera::Top),
        ("6", ViewCamera::Bottom),
        ("0", ViewCamera::Free),
    ];
    for (key, camera) in keys {
        shell.press(key);
        assert_eq!(state_of(&shell).active(), camera, "key {key}");
    }
}

/// The projection commands are disabled with their reason while a side camera is active.
#[test]
fn projection_commands_are_disabled_unless_free_is_active() {
    let mut shell = Shell::start();
    let reason = Message::parse("view3d.free_only").unwrap();
    for id in [CMD_PROJECTION_PERSPECTIVE, CMD_PROJECTION_ORTHOGRAPHIC] {
        let command = CommandId::parse(id).unwrap();
        assert!(shell.app().session().is_enabled(&command));
        shell.run_command(camera_command(ViewCamera::Left));
        assert!(!shell.app().session().is_enabled(&command));
        assert_eq!(
            shell.app().session().disabled_reason(&command),
            Some(reason.clone())
        );
        shell.run_command(CMD_CAMERA_FREE);
    }
}

/// Free keeps the height it shows at the target when it changes projection, both ways.
#[test]
fn switching_free_projection_keeps_the_height_seen_at_the_target() {
    let mut shell = Shell::start();
    let mut pose = CameraPose::free_default();
    pose.projection = Projection::Perspective { fov_y: 0.5 };
    let mut state = ViewState::new();
    state.set_active(ViewCamera::Free, pose);
    set_state(&mut shell, state);
    shell.run_command(CMD_PROJECTION_ORTHOGRAPHIC);
    let ortho = *state_of(&shell).active_pose();
    let depth = (pose.target - pose.eye).length();
    let expected = 2.0 * depth * 0.25_f64.tan();
    assert_eq!(ortho.eye, pose.eye);
    let Projection::Orthographic { height } = ortho.projection else {
        panic!("the projection is orthographic");
    };
    assert!((height - expected).abs() < 1e-9, "{height} {expected}");
    shell.run_command(CMD_PROJECTION_PERSPECTIVE);
    let back = *state_of(&shell).active_pose();
    assert_eq!(
        back.projection,
        Projection::Perspective { fov_y: FRAC_PI_4 }
    );
    let depth_back = (back.target - back.eye).length();
    assert!((2.0 * depth_back * FRAC_PI_8.tan() - height).abs() < 1e-9);
    assert_eq!(back.target, pose.target);
    assert_eq!(back.pivot, pose.pivot);
    let along = (back.target - back.eye).normalize();
    assert!(along.distance((pose.target - pose.eye).normalize()) < 1e-12);
}

/// Each display command sets the display mode and is the only one marked.
#[test]
fn display_commands_set_the_display_mode() {
    let mut shell = Shell::start();
    let modes = [
        (CMD_DISPLAY_WIREFRAME, DisplayMode::Wireframe),
        (CMD_DISPLAY_SHADED, DisplayMode::Shaded),
        (CMD_DISPLAY_LIT, DisplayMode::Lit),
    ];
    for (id, mode) in modes {
        shell.run_command(id);
        assert_eq!(state_of(&shell).display(), mode);
        for (other, other_mode) in modes {
            let expected = Some((CheckKind::Choice, other_mode == mode));
            assert_eq!(check_of(&shell, other), expected);
        }
    }
}

/// Cameras, projection and display add no undo step and leave a saved document unmodified.
#[test]
fn view_commands_leave_the_document_unmodified() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(Some(shell.root().join("views.seamwright")));
    shell.press("Mod+S");
    let steps = undo_len(&shell);
    for id in [
        camera_command(ViewCamera::Back),
        CMD_CAMERA_FREE,
        CMD_PROJECTION_ORTHOGRAPHIC,
        CMD_PROJECTION_PERSPECTIVE,
        CMD_DISPLAY_WIREFRAME,
    ] {
        shell.run_command(id);
    }
    let open = shell.app().session().active_document().unwrap();
    assert!(!open.editor().is_modified());
    assert_eq!(undo_len(&shell), steps);
}

/// The pivot, axes and snap commands change the canvas settings and their marks.
#[test]
fn pivot_axes_and_snap_commands_change_the_canvas_settings() {
    let mut shell = Shell::start();
    for (id, mode) in [
        (CMD_PIVOT_SMART, PivotMode::Smart),
        (CMD_PIVOT_SELECTION, PivotMode::Selection),
        (CMD_PIVOT_ORIGIN, PivotMode::Origin),
    ] {
        shell.run_command(id);
        assert_eq!(shell.app().canvas_settings().pivot_mode, mode);
        assert_eq!(check_of(&shell, id), Some((CheckKind::Choice, true)));
    }
    shell.run_command(CMD_AXES_RELATIVE);
    assert_eq!(
        shell.app().canvas_settings().gizmo_axes,
        GizmoAxes::Relative
    );
    assert_eq!(
        check_of(&shell, CMD_AXES_WORLD),
        Some((CheckKind::Choice, false))
    );
    shell.run_command(CMD_AXES_WORLD);
    assert_eq!(shell.app().canvas_settings().gizmo_axes, GizmoAxes::World);
    let read = |shell: &Shell| {
        let settings = shell.app().canvas_settings();
        [settings.move_snap, settings.turn_snap, settings.scale_snap]
    };
    for (at, id) in [
        CMD_TOGGLE_MOVE_SNAP,
        CMD_TOGGLE_TURN_SNAP,
        CMD_TOGGLE_SCALE_SNAP,
    ]
    .into_iter()
    .enumerate()
    {
        shell.run_command(id);
        assert!(read(&shell)[at]);
        assert_eq!(check_of(&shell, id), Some((CheckKind::Toggle, true)));
        shell.run_command(id);
        assert!(!read(&shell)[at]);
    }
}

/// Each step command sets its step, and the prompt of each starts from the current value.
#[test]
fn step_commands_set_their_steps_and_start_from_the_current_value() {
    let mut shell = shell_with_view();
    shell.run_pattern(CMD_SET_MOVE_STEP, &[("step", Value::mm(25.0))]);
    shell.run_pattern(CMD_SET_TURN_STEP, &[("step", Value::rad(0.5))]);
    shell.run_pattern(CMD_SET_SCALE_STEP, &[("step", Value::number(50.0))]);
    let settings = shell.app().canvas_settings();
    assert_eq!(settings.move_step, 25.0);
    assert_eq!(settings.turn_step, 0.5);
    assert_eq!(settings.scale_step, 50.0);
    for (id, shown) in [
        (CMD_SET_MOVE_STEP, 25.0),
        (CMD_SET_TURN_STEP, 0.5_f64.to_degrees()),
        (CMD_SET_SCALE_STEP, 50.0),
    ] {
        shell.run_from_palette(id);
        let value = shell
            .field_number("Step")
            .expect("the prompt shows the step");
        assert!((value - shown).abs() < 1e-6, "{id}: {value} {shown}");
        shell.press("Escape");
    }
}
