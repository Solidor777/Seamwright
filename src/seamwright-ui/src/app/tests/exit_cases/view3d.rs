// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the 3D view commands.

use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::view::{DisplayMode, Projection, ViewCamera};
use seamwright_render::view3d::{GizmoAxes, PivotMode};

use super::{Before, Case};
use crate::canvas::CanvasSettings;
use crate::fixtures::Shell;
use crate::view3d::{
    CMD_AXES_RELATIVE, CMD_AXES_WORLD, CMD_DISPLAY_LIT, CMD_DISPLAY_SHADED, CMD_DISPLAY_WIREFRAME,
    CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM, CMD_PIN_TOOL,
    CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, CMD_PROJECTION_ORTHOGRAPHIC,
    CMD_PROJECTION_PERSPECTIVE, CMD_SELECT_TOOL, CMD_SET_MOVE_STEP, CMD_SET_SCALE_STEP,
    CMD_SET_TURN_STEP, CMD_TOGGLE_MOVE_SNAP, CMD_TOGGLE_SCALE_SNAP, CMD_TOGGLE_TURN_SNAP,
    camera_command,
};

/// The check state the session reports for `command`.
fn state_of(shell: &Shell, command: &str) -> Option<(CheckKind, bool)> {
    let command = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&command)
}

/// Whether the session marks the tool command `command` and no other choice tool command.
fn only_marked(shell: &Shell, command: &str) -> bool {
    let tools = [
        CMD_SELECT_TOOL,
        CMD_GIZMO_MOVE,
        CMD_GIZMO_ROTATE,
        CMD_GIZMO_SCALE,
        CMD_GIZMO_TRANSFORM,
    ];
    tools
        .into_iter()
        .all(|id| state_of(shell, id) == Some((CheckKind::Choice, id == command)))
}

/// The view state of the active document.
fn view_state(shell: &Shell) -> seamwright_doc::view::ViewState {
    let open = shell.app().session().active_document().unwrap();
    open.view_state().clone()
}

/// Whether `camera` is the active camera and its command is the only marked camera command.
fn only_camera(shell: &Shell, camera: ViewCamera) -> bool {
    let marks = ViewCamera::ALL.into_iter().all(|other| {
        state_of(shell, camera_command(other)) == Some((CheckKind::Choice, other == camera))
    });
    marks && view_state(shell).active() == camera
}

/// Makes the Front camera active, so a camera row starts from another camera.
fn from_front(shell: &mut Shell, _dialogs: &crate::fixtures::FakeDialogs) {
    shell.run_command(camera_command(ViewCamera::Front));
}

/// Makes the Free camera orthographic, so a projection row starts from the other projection.
fn from_orthographic(shell: &mut Shell, _dialogs: &crate::fixtures::FakeDialogs) {
    shell.run_command(CMD_PROJECTION_ORTHOGRAPHIC);
}

/// Whether the active camera has a perspective projection exactly when `perspective` is set, and
/// only its command is marked.
fn only_projection(shell: &Shell, perspective: bool) -> bool {
    let is_perspective = matches!(
        view_state(shell).active_pose().projection,
        Projection::Perspective { .. }
    );
    let marks = [
        (CMD_PROJECTION_PERSPECTIVE, perspective),
        (CMD_PROJECTION_ORTHOGRAPHIC, !perspective),
    ];
    let marked = marks
        .into_iter()
        .all(|(id, on)| state_of(shell, id) == Some((CheckKind::Choice, on)));
    marked && is_perspective == perspective
}

/// Whether the display mode is `mode` and only its command is marked.
fn only_display(shell: &Shell, mode: DisplayMode) -> bool {
    let commands = [
        (CMD_DISPLAY_WIREFRAME, DisplayMode::Wireframe),
        (CMD_DISPLAY_SHADED, DisplayMode::Shaded),
        (CMD_DISPLAY_LIT, DisplayMode::Lit),
    ];
    let marked = commands
        .into_iter()
        .all(|(id, own)| state_of(shell, id) == Some((CheckKind::Choice, own == mode)));
    marked && view_state(shell).display() == mode
}

/// Whether the canvas settings are `before` with `change` applied.
fn settings_changed(shell: &Shell, before: &Before, change: impl Fn(&mut CanvasSettings)) -> bool {
    let mut expected = before.settings.clone();
    change(&mut expected);
    shell.app().canvas_settings() == expected
}

/// The rows of the 3D view commands that are not internal, in registry order. Each row starts from
/// a state other than the one it sets.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new(CMD_SELECT_TOOL).check(|shell, _| only_marked(shell, CMD_SELECT_TOOL)),
        Case::new(CMD_GIZMO_MOVE)
            .setup(|shell, _| shell.run_command(CMD_GIZMO_ROTATE))
            .check(|shell, _| only_marked(shell, CMD_GIZMO_MOVE)),
        Case::new(CMD_GIZMO_ROTATE).check(|shell, _| only_marked(shell, CMD_GIZMO_ROTATE)),
        Case::new(CMD_GIZMO_SCALE).check(|shell, _| only_marked(shell, CMD_GIZMO_SCALE)),
        Case::new(CMD_GIZMO_TRANSFORM).check(|shell, _| only_marked(shell, CMD_GIZMO_TRANSFORM)),
        Case::new(CMD_PIN_TOOL).grid_only().check(|shell, _| {
            state_of(shell, CMD_PIN_TOOL) == Some((CheckKind::Toggle, true))
                && [
                    CMD_SELECT_TOOL,
                    CMD_GIZMO_MOVE,
                    CMD_GIZMO_ROTATE,
                    CMD_GIZMO_SCALE,
                    CMD_GIZMO_TRANSFORM,
                ]
                .into_iter()
                .all(|id| state_of(shell, id) == Some((CheckKind::Choice, false)))
        }),
        Case::new(camera_command(ViewCamera::Free))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Free)),
        Case::new(camera_command(ViewCamera::Top))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Top)),
        Case::new(camera_command(ViewCamera::Bottom))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Bottom)),
        Case::new(camera_command(ViewCamera::Front))
            .check(|shell, _| only_camera(shell, ViewCamera::Front)),
        Case::new(camera_command(ViewCamera::Back))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Back)),
        Case::new(camera_command(ViewCamera::Left))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Left)),
        Case::new(camera_command(ViewCamera::Right))
            .setup(from_front)
            .check(|shell, _| only_camera(shell, ViewCamera::Right)),
        Case::new(CMD_PROJECTION_PERSPECTIVE)
            .setup(from_orthographic)
            .check(|shell, _| only_projection(shell, true)),
        Case::new(CMD_PROJECTION_ORTHOGRAPHIC).check(|shell, _| only_projection(shell, false)),
        Case::new(CMD_DISPLAY_WIREFRAME)
            .check(|shell, _| only_display(shell, DisplayMode::Wireframe)),
        Case::new(CMD_DISPLAY_SHADED).check(|shell, _| only_display(shell, DisplayMode::Shaded)),
        Case::new(CMD_DISPLAY_LIT)
            .setup(|shell, _| shell.run_command(CMD_DISPLAY_WIREFRAME))
            .check(|shell, _| only_display(shell, DisplayMode::Lit)),
        Case::new(CMD_PIVOT_ORIGIN)
            .setup(|shell, _| shell.run_command(CMD_PIVOT_SMART))
            .check(|shell, before| {
                settings_changed(shell, before, |s| s.pivot_mode = PivotMode::Origin)
                    && state_of(shell, CMD_PIVOT_ORIGIN) == Some((CheckKind::Choice, true))
            }),
        Case::new(CMD_PIVOT_SELECTION).check(|shell, before| {
            settings_changed(shell, before, |s| s.pivot_mode = PivotMode::Selection)
                && state_of(shell, CMD_PIVOT_SELECTION) == Some((CheckKind::Choice, true))
        }),
        Case::new(CMD_PIVOT_SMART).check(|shell, before| {
            settings_changed(shell, before, |s| s.pivot_mode = PivotMode::Smart)
                && state_of(shell, CMD_PIVOT_SMART) == Some((CheckKind::Choice, true))
        }),
        Case::new(CMD_AXES_WORLD)
            .setup(|shell, _| shell.run_command(CMD_AXES_RELATIVE))
            .check(|shell, before| {
                settings_changed(shell, before, |s| s.gizmo_axes = GizmoAxes::World)
                    && state_of(shell, CMD_AXES_WORLD) == Some((CheckKind::Choice, true))
            }),
        Case::new(CMD_AXES_RELATIVE).check(|shell, before| {
            settings_changed(shell, before, |s| s.gizmo_axes = GizmoAxes::Relative)
                && state_of(shell, CMD_AXES_RELATIVE) == Some((CheckKind::Choice, true))
        }),
        Case::new(CMD_TOGGLE_MOVE_SNAP).check(|shell, before| {
            settings_changed(shell, before, |s| s.move_snap = !s.move_snap)
                && state_of(shell, CMD_TOGGLE_MOVE_SNAP) == Some((CheckKind::Toggle, true))
        }),
        Case::new(CMD_TOGGLE_TURN_SNAP).check(|shell, before| {
            settings_changed(shell, before, |s| s.turn_snap = !s.turn_snap)
                && state_of(shell, CMD_TOGGLE_TURN_SNAP) == Some((CheckKind::Toggle, true))
        }),
        Case::new(CMD_TOGGLE_SCALE_SNAP).check(|shell, before| {
            settings_changed(shell, before, |s| s.scale_snap = !s.scale_snap)
                && state_of(shell, CMD_TOGGLE_SCALE_SNAP) == Some((CheckKind::Toggle, true))
        }),
        Case::new(CMD_SET_MOVE_STEP)
            .values(&[("Step", "25")])
            .check(|shell, before| settings_changed(shell, before, |s| s.move_step = 25.0)),
        Case::new(CMD_SET_TURN_STEP)
            .values(&[("Step", "25")])
            .check(|shell, before| {
                settings_changed(shell, before, |s| s.turn_step = 25.0_f64.to_radians())
            }),
        Case::new(CMD_SET_SCALE_STEP)
            .values(&[("Step", "25")])
            .check(|shell, before| settings_changed(shell, before, |s| s.scale_step = 25.0)),
    ]
}
