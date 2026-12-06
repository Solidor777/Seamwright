// SPDX-License-Identifier: GPL-3.0-only
//! The commands of the 3D view's settings: the seven cameras, the projection of the Free camera,
//! the display mode, the pivot mode, the gizmo axes and the snap toggles and steps.
//!
//! The camera, projection and display commands change the active document's saved view through
//! `CommandContext::set_view_state`, so they add no undo step and never mark the document
//! modified. The pivot, axes and snap commands post requests to the shared canvas settings.

use std::f64::consts::{FRAC_PI_4, PI};

use seamwright_cmd::{
    CheckKind, CommandContext, CommandDef, CommandError, InterfaceSettings, KeyChord, MessageDef,
    OpenDocument, Registrar, RegistryError, Session,
};
use seamwright_doc::scene::solid_of;
use seamwright_doc::view::{CameraPose, DisplayMode, Projection, ViewCamera};
use seamwright_doc::{
    ParamDef, ParamName, ParamSchema, ParamType, ParamValues, QualifiedName, SchemaError, Unit,
    Value,
};
use seamwright_render::view3d::{GizmoAxes, PivotMode, bounding_sphere, side_camera};

use super::View3dShared;
use crate::canvas::{
    CanvasRequest, CanvasShared, SETTING_MOVE_STEP, SETTING_SCALE_STEP, SETTING_TURN_STEP,
    command_id,
};

/// The id of the command that makes the Free camera active.
pub(crate) const CMD_CAMERA_FREE: &str = "view3d.camera_free";

/// The id of the command that makes the Top camera active.
pub(crate) const CMD_CAMERA_TOP: &str = "view3d.camera_top";

/// The id of the command that makes the Bottom camera active.
pub(crate) const CMD_CAMERA_BOTTOM: &str = "view3d.camera_bottom";

/// The id of the command that makes the Front camera active.
pub(crate) const CMD_CAMERA_FRONT: &str = "view3d.camera_front";

/// The id of the command that makes the Back camera active.
pub(crate) const CMD_CAMERA_BACK: &str = "view3d.camera_back";

/// The id of the command that makes the Left camera active.
pub(crate) const CMD_CAMERA_LEFT: &str = "view3d.camera_left";

/// The id of the command that makes the Right camera active.
pub(crate) const CMD_CAMERA_RIGHT: &str = "view3d.camera_right";

/// The id of the command that gives the Free camera a perspective projection.
pub(crate) const CMD_PROJECTION_PERSPECTIVE: &str = "view3d.projection_perspective";

/// The id of the command that gives the Free camera an orthographic projection.
pub(crate) const CMD_PROJECTION_ORTHOGRAPHIC: &str = "view3d.projection_orthographic";

/// The id of the command that draws the scene as edges only.
pub(crate) const CMD_DISPLAY_WIREFRAME: &str = "view3d.display_wireframe";

/// The id of the command that draws the scene in plain colours with no light.
pub(crate) const CMD_DISPLAY_SHADED: &str = "view3d.display_shaded";

/// The id of the command that draws the scene with diffuse light from the camera.
pub(crate) const CMD_DISPLAY_LIT: &str = "view3d.display_lit";

/// The id of the command that makes the camera orbit the world origin.
pub(crate) const CMD_PIVOT_ORIGIN: &str = "view3d.pivot_origin";

/// The id of the command that makes the camera orbit the centre of the selection.
pub(crate) const CMD_PIVOT_SELECTION: &str = "view3d.pivot_selection";

/// The id of the command that makes the camera orbit the point under the view centre.
pub(crate) const CMD_PIVOT_SMART: &str = "view3d.pivot_smart";

/// The id of the command that makes the gizmo use the world axes.
pub(crate) const CMD_AXES_WORLD: &str = "view3d.axes_world";

/// The id of the command that makes the gizmo use the object's own axes.
pub(crate) const CMD_AXES_RELATIVE: &str = "view3d.axes_relative";

/// The id of the command that switches snapping of gizmo moves on and off.
pub(crate) const CMD_TOGGLE_MOVE_SNAP: &str = "view3d.toggle_move_snap";

/// The id of the command that switches snapping of gizmo turns on and off.
pub(crate) const CMD_TOGGLE_TURN_SNAP: &str = "view3d.toggle_turn_snap";

/// The id of the command that switches snapping of gizmo scaling on and off.
pub(crate) const CMD_TOGGLE_SCALE_SNAP: &str = "view3d.toggle_scale_snap";

/// The id of the command that sets the step of a snapped gizmo move.
pub(crate) const CMD_SET_MOVE_STEP: &str = "view3d.set_move_step";

/// The id of the command that sets the step of a snapped gizmo turn.
pub(crate) const CMD_SET_TURN_STEP: &str = "view3d.set_turn_step";

/// The id of the command that sets the step of a snapped gizmo scaling.
pub(crate) const CMD_SET_SCALE_STEP: &str = "view3d.set_scale_step";

/// The key of the message that says only the Free camera can change its projection.
const MSG_FREE_ONLY: &str = "view3d.free_only";

/// The name of the one parameter of a step command.
const PARAM_STEP: &str = "step";

/// The id of the command that makes `camera` active.
pub(crate) const fn camera_command(camera: ViewCamera) -> &'static str {
    match camera {
        ViewCamera::Free => CMD_CAMERA_FREE,
        ViewCamera::Top => CMD_CAMERA_TOP,
        ViewCamera::Bottom => CMD_CAMERA_BOTTOM,
        ViewCamera::Front => CMD_CAMERA_FRONT,
        ViewCamera::Back => CMD_CAMERA_BACK,
        ViewCamera::Left => CMD_CAMERA_LEFT,
        ViewCamera::Right => CMD_CAMERA_RIGHT,
    }
}

/// The cameras with their labels and default shortcuts, in the order of the camera list.
const CAMERAS: [(ViewCamera, &str, &str); 7] = [
    (ViewCamera::Free, "Free Camera", "0"),
    (ViewCamera::Top, "Top", "5"),
    (ViewCamera::Bottom, "Bottom", "6"),
    (ViewCamera::Front, "Front", "1"),
    (ViewCamera::Back, "Back", "2"),
    (ViewCamera::Left, "Left", "3"),
    (ViewCamera::Right, "Right", "4"),
];

/// One snap toggle: command id, label, request and the reader of the setting it flips.
type SnapToggle = (
    &'static str,
    &'static str,
    CanvasRequest,
    fn(&crate::canvas::CanvasSettings) -> bool,
);

/// The three snap toggles.
const SNAP_TOGGLES: [SnapToggle; 3] = [
    (
        CMD_TOGGLE_MOVE_SNAP,
        "Snap Moves",
        CanvasRequest::ToggleMoveSnap,
        |settings| settings.move_snap,
    ),
    (
        CMD_TOGGLE_TURN_SNAP,
        "Snap Turns",
        CanvasRequest::ToggleTurnSnap,
        |settings| settings.turn_snap,
    ),
    (
        CMD_TOGGLE_SCALE_SNAP,
        "Snap Scaling",
        CanvasRequest::ToggleScaleSnap,
        |settings| settings.scale_snap,
    ),
];

/// The vertical field of view a perspective camera takes when it replaces an orthographic one,
/// in radians.
const SWITCH_FOV_Y: f64 = FRAC_PI_4;

/// `pose` with the projection kind changed to perspective when `perspective` is set and to
/// orthographic otherwise, keeping the height the view shows at the target.
///
/// A pinhole camera at distance `d` from a plane sees a height of `2 d tan(fov_y / 2)` on it, so
/// the orthographic height equals that at the target's depth, and the perspective eye moves along
/// the view direction to the depth that shows the orthographic height at a field of view of
/// 45 degrees. The pivot does not move. A pose already in the requested projection is unchanged.
fn with_projection(pose: CameraPose, perspective: bool) -> CameraPose {
    let view = pose.target - pose.eye;
    match pose.projection {
        Projection::Perspective { fov_y } if !perspective => CameraPose {
            projection: Projection::Orthographic {
                height: 2.0 * view.length() * (fov_y / 2.0).tan(),
            },
            ..pose
        },
        Projection::Orthographic { height } if perspective => {
            let depth = height / (2.0 * (SWITCH_FOV_Y / 2.0).tan());
            CameraPose {
                eye: pose.target - view.normalize() * depth,
                projection: Projection::Perspective {
                    fov_y: SWITCH_FOV_Y,
                },
                ..pose
            }
        }
        _ => pose,
    }
}

/// The pose of the side camera `camera` framed on every primitive of `open`, orbiting the middle
/// of the scene. `aspect` is the width over the height of the view. `None` for the Free camera.
fn framed_pose(open: &OpenDocument, camera: ViewCamera, aspect: f64) -> Option<CameraPose> {
    let solids: Vec<_> = open
        .editor()
        .document()
        .objects()
        .filter_map(solid_of)
        .collect();
    let (centre, radius) = bounding_sphere(&solids);
    let framed = side_camera(camera, centre, radius, aspect)?;
    Some(framed.to_pose(centre))
}

/// Makes `camera` the active camera of the active document at its pose. A side camera used for
/// the first time is framed on the scene. With no document open nothing changes.
fn use_camera(
    context: &mut CommandContext<'_>,
    camera: ViewCamera,
    shared: &View3dShared,
) -> Result<(), CommandError> {
    let Some(open) = context.session().active_document() else {
        return Ok(());
    };
    let mut state = open.view_state().clone();
    let aspect = shared
        .rect()
        .map_or(1.0, |rect| f64::from(rect.width() / rect.height()));
    let pose = state
        .pose(camera)
        .copied()
        .or_else(|| framed_pose(open, camera, aspect));
    let Some(pose) = pose else {
        return Ok(());
    };
    state.set_active(camera, pose);
    context.set_view_state(state);
    Ok(())
}

/// The command that makes `camera` active, labelled `label`, with the shortcut `chord`.
fn camera_def(camera: ViewCamera, label: &str, chord: &str, shared: &View3dShared) -> CommandDef {
    let shared = shared.clone();
    let chord = KeyChord::parse(chord).expect("the shortcuts of this module are chord text");
    CommandDef::new(
        command_id(camera_command(camera)),
        label,
        move |context, _params| use_camera(context, camera, &shared),
    )
    .with_shortcut(chord)
    .with_checked(CheckKind::Choice, move |session| {
        session
            .active_document()
            .is_some_and(|open| open.view_state().active() == camera)
    })
}

/// Whether the active document's active camera is the Free camera.
fn free_is_active(session: &Session) -> bool {
    session
        .active_document()
        .is_some_and(|open| open.view_state().active() == ViewCamera::Free)
}

/// The command `id` labelled `label` that gives the Free camera the projection kind `perspective`
/// names. It is disabled unless the Free camera is active.
fn projection_def(id: &str, label: &str, perspective: bool) -> CommandDef {
    let reason = QualifiedName::parse(MSG_FREE_ONLY).expect("the message key is qualified");
    CommandDef::new(command_id(id), label, move |context, _params| {
        let Some(open) = context.session().active_document() else {
            return Ok(());
        };
        let mut state = open.view_state().clone();
        if state.active() != ViewCamera::Free {
            return Ok(());
        }
        let pose = with_projection(*state.active_pose(), perspective);
        state.set_pose(ViewCamera::Free, pose);
        context.set_view_state(state);
        Ok(())
    })
    .with_enabled_because(free_is_active, reason)
    .with_checked(CheckKind::Choice, move |session| {
        session.active_document().is_some_and(|open| {
            let is_perspective = matches!(
                open.view_state().active_pose().projection,
                Projection::Perspective { .. }
            );
            is_perspective == perspective
        })
    })
}

/// The command `id` labelled `label` that sets the display mode of the active document to
/// `mode`.
fn display_def(id: &str, label: &str, mode: DisplayMode) -> CommandDef {
    CommandDef::new(command_id(id), label, move |context, _params| {
        let Some(open) = context.session().active_document() else {
            return Ok(());
        };
        let mut state = open.view_state().clone();
        state.set_display(mode);
        context.set_view_state(state);
        Ok(())
    })
    .with_checked(CheckKind::Choice, move |session| {
        session
            .active_document()
            .is_some_and(|open| open.view_state().display() == mode)
    })
}

/// The command `id` labelled `label` that posts `request` and is marked while `is_current` holds
/// for the canvas settings.
fn setting_choice_def(
    id: &str,
    label: &str,
    canvas: &CanvasShared,
    request: CanvasRequest,
    is_current: impl Fn(&crate::canvas::CanvasSettings) -> bool + Send + Sync + 'static,
) -> CommandDef {
    let (poster, reader) = (canvas.clone(), canvas.clone());
    CommandDef::new(command_id(id), label, move |_context, _params| {
        poster.post(request.clone());
        Ok(())
    })
    .with_checked(CheckKind::Choice, move |_session| {
        is_current(&reader.settings())
    })
}

/// The refusal for a step parameter that is missing or not a number.
fn missing_step() -> CommandError {
    CommandError::Params(SchemaError::MissingParam {
        name: ParamName::new(PARAM_STEP).expect("the parameter name is valid"),
    })
}

/// The command `id` labelled `label` whose one parameter `step` has type `ty`, and whose run
/// posts the request `request` builds from the step. `start` presets the prompt's field.
fn step_def(
    id: &str,
    label: &str,
    ty: ParamType,
    canvas: &CanvasShared,
    request: fn(f64) -> CanvasRequest,
    start: fn(&Session, &InterfaceSettings) -> ParamValues,
) -> CommandDef {
    let shared = canvas.clone();
    let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
        let name = ParamName::new(PARAM_STEP).expect("the parameter name is valid");
        let Some(Value::Number { value, .. }) = params.get(&name) else {
            return Err(missing_step());
        };
        shared.post(request(*value));
        Ok(())
    };
    let def = ParamDef {
        name: ParamName::new(PARAM_STEP).expect("the parameter name is valid"),
        label: "Step".to_owned(),
        ty,
        default: None,
    };
    let schema = ParamSchema::new(vec![def])
        .expect("one parameter cannot repeat a name")
        .grouped_as_options();
    CommandDef::new(command_id(id), label, run)
        .with_params(schema)
        .with_start(start)
}

/// The values a step prompt opens with: the step field shows the value of the interface setting
/// `setting`.
fn step_start(interface: &InterfaceSettings, setting: &str) -> ParamValues {
    let mut values = ParamValues::new();
    if let Some(value) = interface.get(setting) {
        let name = ParamName::new(PARAM_STEP).expect("the parameter name is valid");
        values.insert(name, value.clone());
    }
    values
}

/// Registers the commands of this module and the message that explains why a projection command
/// is disabled.
pub(super) fn register(
    shared: &View3dShared,
    canvas: &CanvasShared,
    registrar: &mut Registrar<'_>,
) -> Result<(), RegistryError> {
    for (camera, label, chord) in CAMERAS {
        registrar.command(camera_def(camera, label, chord, shared))?;
    }
    let free_only = QualifiedName::parse(MSG_FREE_ONLY).expect("the message key is qualified");
    registrar.message(MessageDef::new(
        free_only,
        "Only the Free camera can change its projection.",
    ))?;
    registrar.command(projection_def(
        CMD_PROJECTION_PERSPECTIVE,
        "Perspective",
        true,
    ))?;
    registrar.command(projection_def(
        CMD_PROJECTION_ORTHOGRAPHIC,
        "Orthographic",
        false,
    ))?;
    let displays = [
        (CMD_DISPLAY_WIREFRAME, "Wireframe", DisplayMode::Wireframe),
        (CMD_DISPLAY_SHADED, "Shaded", DisplayMode::Shaded),
        (CMD_DISPLAY_LIT, "Lit", DisplayMode::Lit),
    ];
    for (id, label, mode) in displays {
        registrar.command(display_def(id, label, mode))?;
    }
    let pivots = [
        (CMD_PIVOT_ORIGIN, "Origin Pivot", PivotMode::Origin),
        (CMD_PIVOT_SELECTION, "Selection Pivot", PivotMode::Selection),
        (CMD_PIVOT_SMART, "Smart Pivot", PivotMode::Smart),
    ];
    for (id, label, mode) in pivots {
        let request = CanvasRequest::SetPivotMode(mode);
        let current = move |settings: &crate::canvas::CanvasSettings| settings.pivot_mode == mode;
        registrar.command(setting_choice_def(id, label, canvas, request, current))?;
    }
    let axes = [
        (CMD_AXES_WORLD, "World Axes", GizmoAxes::World),
        (CMD_AXES_RELATIVE, "Relative Axes", GizmoAxes::Relative),
    ];
    for (id, label, choice) in axes {
        let request = CanvasRequest::SetGizmoAxes(choice);
        let current = move |settings: &crate::canvas::CanvasSettings| settings.gizmo_axes == choice;
        registrar.command(setting_choice_def(id, label, canvas, request, current))?;
    }
    for (id, label, request, reader) in SNAP_TOGGLES {
        let (poster, checker) = (canvas.clone(), canvas.clone());
        let def = CommandDef::new(command_id(id), label, move |_context, _params| {
            poster.post(request.clone());
            Ok(())
        });
        registrar.command(def.with_checked(CheckKind::Toggle, move |_session| {
            reader(&checker.settings())
        }))?;
    }
    let number = |unit, min, max| ParamType::Number { unit, min, max };
    registrar.command(step_def(
        CMD_SET_MOVE_STEP,
        "Move Snap Step…",
        number(Unit::Millimetre, 0.001, 1000.0),
        canvas,
        CanvasRequest::SetMoveStep,
        |_session, interface| step_start(interface, SETTING_MOVE_STEP),
    ))?;
    registrar.command(step_def(
        CMD_SET_TURN_STEP,
        "Turn Snap Step…",
        number(Unit::Radian, 0.1_f64.to_radians(), PI),
        canvas,
        CanvasRequest::SetTurnStep,
        |_session, interface| step_start(interface, SETTING_TURN_STEP),
    ))?;
    registrar.command(step_def(
        CMD_SET_SCALE_STEP,
        "Scale Snap Step…",
        number(Unit::Dimensionless, 0.1, 1000.0),
        canvas,
        CanvasRequest::SetScaleStep,
        |_session, interface| step_start(interface, SETTING_SCALE_STEP),
    ))
}
