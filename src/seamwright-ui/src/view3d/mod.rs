// SPDX-License-Identifier: GPL-3.0-only
//! The 3D view: the centre panel that draws the active document's primitives, picks them
//! with a click and moves, turns and resizes them with the transform gizmo while the Transform
//! tool is on.
//!
//! The view builds the solids from the document each frame, draws them with a GPU paint
//! callback through the renderer of `seamwright-render`, and turns a primary click into a
//! selection through the same `PanelContext::set_selection` as the pattern canvas, so every
//! panel sees one selection. Picking and the gizmo's hit tests and drags run on the CPU and do
//! not need a GPU. The Transform tool is a toggle command and its mode a choice among three
//! commands; both are kept in `View3dShared`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use seamwright_cmd::builtin::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_DELETE_VIEW, CMD_RENAME_VIEW,
    CMD_SAVE_VIEW, CMD_UPDATE_VIEW,
};
use seamwright_cmd::{
    CheckKind, CommandContext, CommandDef, CommandError, CommandId, DockSide, KeyChord, MessageDef,
    Mod, PanelContent, PanelDef, PanelId, Registrar, RegistryError, Session,
};
use seamwright_doc::scene::{KIND_VIEW, view_of};
use seamwright_doc::view::ViewCamera;
use seamwright_doc::{
    KindId, Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues,
    QualifiedName, Value,
};
#[cfg(test)]
use seamwright_render::view3d::View3dScene;
use seamwright_render::view3d::{GizmoMode, RenderLink};
#[cfg(test)]
use seamwright_sim::Snapshot;
use seamwright_sim::{
    CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_MODE_NORMAL, CMD_RESET, CMD_SIMULATE, SimControl,
};

use crate::canvas::CanvasShared;
use crate::view_mod::CMD_FOCUS;
use crate::{BarEntries, BarEntry, BarGroup, Icon, PanelEdge, UiMod, UiRegistrar, UiRegistryError};

mod cloth;
mod commands;
mod grab;
mod paint;
mod pins;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use cloth::ClothLayer;
pub(crate) use commands::{
    CMD_AXES_RELATIVE, CMD_AXES_WORLD, CMD_DISPLAY_LIT, CMD_DISPLAY_SHADED, CMD_DISPLAY_WIREFRAME,
    CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, CMD_PROJECTION_ORTHOGRAPHIC,
    CMD_PROJECTION_PERSPECTIVE, CMD_SET_MOVE_STEP, CMD_SET_SCALE_STEP, CMD_SET_TURN_STEP,
    CMD_TOGGLE_MOVE_SNAP, CMD_TOGGLE_SCALE_SNAP, CMD_TOGGLE_TURN_SNAP, camera_command,
};
use view::View3dView;

/// The next number of `next_number`.
static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

/// A number no earlier call in this process returned, starting at 1. Scene generations and the
/// change numbers of a scene's parts come from this one count, so two of them are equal only
/// when they name the same thing.
fn next_number() -> u64 {
    NEXT_NUMBER.fetch_add(1, Ordering::Relaxed)
}

/// The id of the 3D view panel.
pub(crate) const PANEL_VIEW3D: &str = "view3d.main";

/// The id of the command that turns the Transform tool on and off.
pub(crate) const CMD_TRANSFORM_TOOL: &str = "view3d.transform_tool";

/// The id of the command that turns the pin tool on and off.
pub(crate) const CMD_PIN_TOOL: &str = "view3d.pin_tool";

/// The id of the command that makes the gizmo move the selection.
pub(crate) const CMD_GIZMO_MOVE: &str = "view3d.gizmo_move";

/// The id of the command that makes the gizmo turn the selection.
pub(crate) const CMD_GIZMO_ROTATE: &str = "view3d.gizmo_rotate";

/// The id of the command that makes the gizmo resize the selection.
pub(crate) const CMD_GIZMO_SCALE: &str = "view3d.gizmo_scale";

/// The id of the internal command that makes a named view's camera active at the view's pose.
pub(crate) const CMD_APPLY_VIEW: &str = "view3d.apply_view";

/// The key of the message for an object that is not a named view.
const MSG_NOT_A_VIEW: &str = "view3d.not_a_view";

/// The name of the parameter of the apply command that holds the named view.
const PARAM_VIEW: &str = "view";

/// What the commands and the view of the 3D view share: the screen rectangle the view last drew
/// in, in points, the gizmo mode and whether the Transform tool is on.
#[derive(Debug)]
struct State {
    /// The rectangle of the last frame, or `None` before the first frame.
    rect: Option<egui::Rect>,
    /// The window layer the view drew in last.
    layer: Option<egui::LayerId>,
    /// The number of the pass that drew the view last, from `egui::Context::cumulative_pass_nr`.
    frame: u64,
    /// What the gizmo does to the selection.
    mode: GizmoMode,
    /// Whether the Transform tool is on, which is when the gizmo shows.
    tool_on: bool,
    /// Whether the pin tool is on. It and the Transform tool are never both on.
    pin_on: bool,
    /// The link to the render thread, or `None` in a window without a GPU.
    render: Option<RenderLink>,
    /// Whether the scene counts as not published whatever the render thread says. It stands in
    /// for a render thread that has not published, which a window without a GPU never has.
    #[cfg(test)]
    held: bool,
    /// The last scene the view built and the snapshot it drew running cloth from.
    #[cfg(test)]
    drawn: Option<(Arc<View3dScene>, Option<Arc<Snapshot>>)>,
    /// Whether the view holds a cloth grab.
    #[cfg(test)]
    grab_held: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            rect: None,
            layer: None,
            frame: 0,
            mode: GizmoMode::Move,
            tool_on: false,
            pin_on: false,
            render: None,
            #[cfg(test)]
            held: false,
            #[cfg(test)]
            drawn: None,
            #[cfg(test)]
            grab_held: false,
        }
    }
}

/// What the 3D view and its commands share. Copies share one state.
#[derive(Clone, Debug, Default)]
pub(crate) struct View3dShared(Arc<Mutex<State>>);

impl View3dShared {
    /// The state. A lock poisoned by a panic elsewhere is still used: the state is plain
    /// values that a panic cannot leave half changed.
    fn inner(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records the screen rectangle the view drew in, in points, the window layer it drew in and
    /// the number of the drawing pass.
    pub(crate) fn set_shown(&self, rect: egui::Rect, layer: egui::LayerId, frame: u64) {
        let mut state = self.inner();
        state.rect = Some(rect);
        state.layer = Some(layer);
        state.frame = frame;
    }

    /// The rectangle, window layer and pass number of the view's last drawing, or `None` before
    /// its first frame.
    pub(crate) fn shown(&self) -> Option<(egui::Rect, egui::LayerId, u64)> {
        let state = self.inner();
        Some((state.rect?, state.layer?, state.frame))
    }

    /// The rectangle of the last frame, or `None` before the first frame.
    pub(crate) fn rect(&self) -> Option<egui::Rect> {
        self.inner().rect
    }

    /// Records the scene the view built and the snapshot it drew running cloth from.
    #[cfg(test)]
    pub(crate) fn set_drawn(&self, scene: Arc<View3dScene>, snapshot: Option<Arc<Snapshot>>) {
        self.inner().drawn = Some((scene, snapshot));
    }

    /// The last scene the view built and the snapshot it drew running cloth from.
    #[cfg(test)]
    pub(crate) fn drawn(&self) -> Option<(Arc<View3dScene>, Option<Arc<Snapshot>>)> {
        self.inner().drawn.clone()
    }

    /// Records whether the view holds a cloth grab.
    #[cfg(test)]
    pub(crate) fn set_grab_held(&self, held: bool) {
        self.inner().grab_held = held;
    }

    /// Whether the view held a cloth grab in the last frame.
    #[cfg(test)]
    pub(crate) fn grab_held(&self) -> bool {
        self.inner().grab_held
    }

    /// Sets the link to the render thread; `None` for a window without a GPU.
    pub(crate) fn set_render(&self, link: Option<RenderLink>) {
        self.inner().render = link;
    }

    /// The link to the render thread, or `None` in a window without a GPU.
    pub(crate) fn render(&self) -> Option<RenderLink> {
        self.inner().render.clone()
    }

    /// Whether the set of buffers the view draws was made from the newest scene the view built:
    /// true without a render thread, else when the thread has published every scene handed to
    /// it.
    pub(crate) fn scene_ready(&self) -> bool {
        let state = self.inner();
        #[cfg(test)]
        if state.held {
            return false;
        }
        state.render.as_ref().is_none_or(RenderLink::caught_up)
    }

    /// Makes `scene_ready` answer false while `held` is true.
    #[cfg(test)]
    pub(crate) fn hold_scene(&self, held: bool) {
        self.inner().held = held;
    }

    /// What the gizmo does to the selection.
    pub(crate) fn mode(&self) -> GizmoMode {
        self.inner().mode
    }

    /// Whether the Transform tool is on.
    pub(crate) fn tool_on(&self) -> bool {
        self.inner().tool_on
    }

    /// Whether the pin tool is on.
    pub(crate) fn pin_on(&self) -> bool {
        self.inner().pin_on
    }

    /// Sets what the gizmo does to the selection and turns the Transform tool on and the pin tool
    /// off.
    fn select_mode(&self, mode: GizmoMode) {
        let mut state = self.inner();
        state.mode = mode;
        state.tool_on = true;
        state.pin_on = false;
    }

    /// Turns the Transform tool off when it is on and on when it is off; turning it on turns the
    /// pin tool off.
    fn toggle_tool(&self) {
        let mut state = self.inner();
        state.tool_on = !state.tool_on;
        if state.tool_on {
            state.pin_on = false;
        }
    }

    /// Turns the pin tool off when it is on and on when it is off; turning it on turns the
    /// Transform tool off.
    fn toggle_pin(&self) {
        let mut state = self.inner();
        state.pin_on = !state.pin_on;
        if state.pin_on {
            state.tool_on = false;
        }
    }
}

/// Makes the camera of the named view in the parameter `view` the active camera at the view's pose
/// and the view the applied view. The document is not edited. A reference to an object that is not
/// a named view is refused.
fn apply_view(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let target = match params.get(&ParamName::new(PARAM_VIEW).expect("the parameter name is valid"))
    {
        Some(Value::Ref(target)) => *target,
        _ => None,
    };
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let found = target.and_then(|id| {
        let view = view_of(open.editor().document().object(id)?)?;
        Some((id, view))
    });
    let Some((id, view)) = found else {
        let key = QualifiedName::parse(MSG_NOT_A_VIEW).expect("the message key is qualified");
        return Err(CommandError::Failed(Message::new(key)));
    };
    let mut state = open.view_state().clone();
    state.set_active(view.camera, view.pose);
    context.set_view_state(state);
    context.set_applied_view(Some(id));
    Ok(())
}

/// The parameter table of the apply command: one reference to a named view.
fn apply_view_params() -> ParamSchema {
    let view = KindId::parse(KIND_VIEW).expect("the view kind constant is a qualified name");
    ParamSchema::new(vec![ParamDef {
        name: ParamName::new(PARAM_VIEW).expect("the parameter name is valid"),
        label: "View".to_owned(),
        ty: ParamType::Ref {
            kinds: vec![view],
            optional: false,
        },
        default: None,
    }])
    .expect("the apply parameters have distinct names")
    .grouped_as_options()
}

/// The selection after a click on `hit`, given the selection before it. Without `toggle` the
/// hit alone is selected, or nothing when the click hit nothing. With `toggle` the hit is
/// added to the selection or, when it is already selected, removed from it, and a click that
/// hit nothing keeps the selection.
pub(crate) fn after_click(
    selection: &[ObjectId],
    hit: Option<ObjectId>,
    toggle: bool,
) -> Vec<ObjectId> {
    let Some(id) = hit else {
        return if toggle {
            selection.to_vec()
        } else {
            Vec::new()
        };
    };
    if !toggle {
        return vec![id];
    }
    if selection.contains(&id) {
        selection
            .iter()
            .copied()
            .filter(|other| *other != id)
            .collect()
    } else {
        selection.iter().copied().chain([id]).collect()
    }
}

/// The engine mod of the namespace `view3d`: the Transform tool and gizmo mode commands, the
/// camera, projection, display, pivot, axes and snap commands, the internal command that applies
/// a named view, and the 3D view panel.
#[derive(Debug)]
pub(crate) struct View3dMod {
    /// The state the mode commands set and the view reads.
    shared: View3dShared,
    /// Where the pivot, axes and snap commands post their requests.
    canvas: CanvasShared,
}

impl View3dMod {
    /// The mod whose mode commands set the mode in `shared` and whose setting commands post to
    /// `canvas`.
    pub(crate) fn new(shared: View3dShared, canvas: CanvasShared) -> View3dMod {
        View3dMod { shared, canvas }
    }

    /// The command `id` labelled `label` with the default shortcut `chord`: it sets the gizmo
    /// mode to `mode`, turns the Transform tool on, and is marked while that mode is the current
    /// one.
    fn mode_command(&self, id: &str, label: &str, chord: &str, mode: GizmoMode) -> CommandDef {
        let (setter, reader) = (self.shared.clone(), self.shared.clone());
        let id = CommandId::parse(id).expect("the command id constants are qualified names");
        let chord = KeyChord::parse(chord).expect("the shortcuts of this module are chord text");
        CommandDef::new(id, label, move |_context, _params| {
            setter.select_mode(mode);
            Ok(())
        })
        .with_shortcut(chord)
        .with_checked(CheckKind::Choice, move |_session| reader.mode() == mode)
    }
}

impl Mod for View3dMod {
    fn namespace(&self) -> &str {
        "view3d"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let toggler = self.shared.clone();
        let reader = self.shared.clone();
        let tool = CommandId::parse(CMD_TRANSFORM_TOOL)
            .expect("the command id constants are qualified names");
        registrar.command(
            CommandDef::new(tool, "Transform Tool", move |_context, _params| {
                toggler.toggle_tool();
                Ok(())
            })
            .as_tool_mode()
            .with_checked(CheckKind::Toggle, move |_session| reader.tool_on()),
        )?;
        let (pin_toggler, pin_reader) = (self.shared.clone(), self.shared.clone());
        let pin =
            CommandId::parse(CMD_PIN_TOOL).expect("the command id constants are qualified names");
        registrar.command(
            CommandDef::new(pin, "Pin Tool", move |_context, _params| {
                pin_toggler.toggle_pin();
                Ok(())
            })
            .as_tool_mode()
            .with_checked(CheckKind::Toggle, move |_session| pin_reader.pin_on()),
        )?;
        let apply =
            CommandId::parse(CMD_APPLY_VIEW).expect("the command id constants are qualified names");
        registrar.command(
            CommandDef::new(apply, "Apply Named View", apply_view)
                .with_params(apply_view_params())
                .internal(),
        )?;
        let not_a_view =
            QualifiedName::parse(MSG_NOT_A_VIEW).expect("the message key is qualified");
        registrar.message(MessageDef::new(
            not_a_view,
            "That object is not a named view.",
        ))?;
        commands::register(&self.shared, &self.canvas, registrar)?;
        let modes = [
            (CMD_GIZMO_MOVE, "Move Gizmo", "G", GizmoMode::Move),
            (CMD_GIZMO_ROTATE, "Rotate Gizmo", "T", GizmoMode::Rotate),
            (CMD_GIZMO_SCALE, "Scale Gizmo", "S", GizmoMode::Scale),
        ];
        for (id, label, chord, mode) in modes {
            registrar.command(self.mode_command(id, label, chord, mode))?;
        }
        let id = PanelId::parse(PANEL_VIEW3D).expect("the panel id constant is a qualified name");
        registrar.panel(PanelDef {
            id,
            label: "3D View".to_owned(),
            default_dock: DockSide::Center,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })
    }
}

/// The entries of the camera list: the seven cameras, the named views of the active document and
/// the four named-view commands. With no named view the views and their separator are left out.
fn camera_entries(session: &Session) -> Vec<BarEntry> {
    let run = |command: &str, params: ParamValues, label: Option<String>| BarEntry::Run {
        command: CommandId::parse(command).expect("the command id constants are qualified names"),
        params,
        label,
    };
    let mut entries: Vec<BarEntry> = ViewCamera::ALL
        .into_iter()
        .map(|camera| run(camera_command(camera), ParamValues::new(), None))
        .collect();
    let kind = KindId::parse(KIND_VIEW).expect("the view kind constant is a qualified name");
    let views: Vec<(ObjectId, String)> = session
        .active_document()
        .map(|open| {
            let document = open.editor().document();
            let named = document.objects_of_kind(&kind);
            let named = named.filter_map(|object| Some((object.id(), view_of(object)?.name)));
            named.collect()
        })
        .unwrap_or_default();
    if !views.is_empty() {
        entries.push(BarEntry::Separator);
        let view = ParamName::new(PARAM_VIEW).expect("the parameter name is valid");
        for (id, name) in views {
            let params = ParamValues::from([(view.clone(), Value::Ref(Some(id)))]);
            entries.push(run(CMD_APPLY_VIEW, params, Some(name)));
        }
    }
    entries.push(BarEntry::Separator);
    for command in [
        CMD_SAVE_VIEW,
        CMD_UPDATE_VIEW,
        CMD_RENAME_VIEW,
        CMD_DELETE_VIEW,
    ] {
        entries.push(BarEntry::Invoke {
            command: CommandId::parse(command)
                .expect("the command id constants are qualified names"),
            label: None,
        });
    }
    entries
}

/// The interface mod of the namespace `view3d`: the 3D view.
pub(crate) struct View3dUiMod {
    /// Where the views report what they drew.
    shared: View3dShared,
    /// The settings the views read the gizmo's axes and snap steps from.
    canvas: CanvasShared,
    /// The cloth runs the views read snapshots from.
    sim: SimControl,
}

impl View3dUiMod {
    /// The interface mod whose views report through `shared`, read their settings from `canvas`
    /// and read the snapshots of running cloth from `sim`.
    pub(crate) fn new(shared: View3dShared, canvas: CanvasShared, sim: SimControl) -> View3dUiMod {
        View3dUiMod {
            shared,
            canvas,
            sim,
        }
    }
}

impl UiMod for View3dUiMod {
    fn namespace(&self) -> &str {
        "view3d"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let panel =
            PanelId::parse(PANEL_VIEW3D).expect("the panel id constant is a qualified name");
        let (shared, canvas, sim) = (self.shared.clone(), self.canvas.clone(), self.sim.clone());
        let factory = Arc::new(move || {
            Box::new(View3dView::new(shared.clone(), canvas.clone(), sim.clone())) as _
        });
        registrar.panel_view(&panel, factory)?;
        registrar.panel_toolbar_edge(&panel, PanelEdge::Left)?;
        let parse =
            |id: &str| CommandId::parse(id).expect("the command id constants are qualified names");
        let primitives = [
            (CMD_ADD_CUBE, Icon::CUBE),
            (CMD_ADD_SPHERE, Icon::SPHERE),
            (CMD_ADD_CAPSULE, Icon::CAPSULE),
            (CMD_ADD_CONE, Icon::CONE),
        ]
        .map(|(id, icon)| (parse(id), icon));
        registrar.panel_toolbar_slot(&panel, &primitives)?;
        let tool = parse(CMD_TRANSFORM_TOOL);
        registrar.panel_toolbar_item(&panel, &tool, Icon::TRANSFORM)?;
        let modes = [CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE].map(parse);
        registrar.toolbar_dropdown(&tool, &modes)?;
        let simulate = parse(CMD_SIMULATE);
        registrar.panel_toolbar_item(&panel, &simulate, Icon::PLAY)?;
        let sim_modes = [
            (CMD_MODE_NORMAL, Icon::PLAY),
            (CMD_MODE_FITTING, Icon::SHIRT),
            (CMD_MODE_ANIMATION, Icon::PERSON_WALKING),
        ]
        .map(|(id, icon)| (parse(id), icon));
        registrar.toolbar_hold_choices(&simulate, &sim_modes)?;
        registrar.panel_toolbar_item(&panel, &parse(CMD_RESET), Icon::ARROW_ROTATE_LEFT)?;
        registrar.panel_toolbar_item(&panel, &parse(CMD_PIN_TOOL), Icon::THUMBTACK)?;
        let dropdown = |name: &str| QualifiedName::parse(name).expect("the bar name is qualified");
        let camera = BarEntries::Built(Arc::new(camera_entries));
        registrar.bar_dropdown(
            &panel,
            BarGroup::Start,
            &dropdown("view3d.camera"),
            "Camera",
            camera,
        )?;
        let fixed = |ids: &[&str]| BarEntries::Fixed(ids.iter().map(|id| parse(id)).collect());
        let projection = fixed(&[CMD_PROJECTION_PERSPECTIVE, CMD_PROJECTION_ORTHOGRAPHIC]);
        let name = dropdown("view3d.projection");
        registrar.bar_dropdown(&panel, BarGroup::Start, &name, "Projection", projection)?;
        let display = fixed(&[CMD_DISPLAY_WIREFRAME, CMD_DISPLAY_SHADED, CMD_DISPLAY_LIT]);
        let name = dropdown("view3d.display");
        registrar.bar_dropdown(&panel, BarGroup::Start, &name, "Display", display)?;
        let pivot = fixed(&[CMD_PIVOT_ORIGIN, CMD_PIVOT_SELECTION, CMD_PIVOT_SMART]);
        let name = dropdown("view3d.pivot");
        registrar.bar_dropdown(&panel, BarGroup::End, &name, "Pivot", pivot)?;
        let axes = fixed(&[CMD_AXES_WORLD, CMD_AXES_RELATIVE]);
        let name = dropdown("view3d.axes");
        registrar.bar_dropdown(&panel, BarGroup::End, &name, "Axes", axes)?;
        let snaps = [
            (
                CMD_TOGGLE_MOVE_SNAP,
                Icon::ARROWS_UP_DOWN_LEFT_RIGHT,
                CMD_SET_MOVE_STEP,
            ),
            (CMD_TOGGLE_TURN_SNAP, Icon::ROTATE, CMD_SET_TURN_STEP),
            (
                CMD_TOGGLE_SCALE_SNAP,
                Icon::UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER,
                CMD_SET_SCALE_STEP,
            ),
        ];
        for (toggle, icon, step) in snaps {
            registrar.bar_toggle(&panel, BarGroup::End, &parse(toggle), icon)?;
            registrar.bar_number(&panel, BarGroup::End, &parse(step))?;
        }
        registrar.bar_button(&panel, BarGroup::End, &parse(CMD_FOCUS), Icon::EXPAND)?;
        Ok(())
    }
}
