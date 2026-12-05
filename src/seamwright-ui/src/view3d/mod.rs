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

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use seamwright_cmd::builtin::{CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE};
use seamwright_cmd::{
    CheckKind, CommandDef, CommandId, DockSide, KeyChord, Mod, PanelContent, PanelDef, PanelId,
    Registrar, RegistryError,
};
use seamwright_doc::ObjectId;
use seamwright_render::view3d::GizmoMode;

use crate::{Icon, PanelEdge, UiMod, UiRegistrar, UiRegistryError};

mod paint;
mod view;

#[cfg(test)]
mod tests;

use view::View3dView;

/// The id of the 3D view panel.
pub(crate) const PANEL_VIEW3D: &str = "view3d.main";

/// The id of the command that turns the Transform tool on and off.
pub(crate) const CMD_TRANSFORM_TOOL: &str = "view3d.transform_tool";

/// The id of the command that makes the gizmo move the selection.
pub(crate) const CMD_GIZMO_MOVE: &str = "view3d.gizmo_move";

/// The id of the command that makes the gizmo turn the selection.
pub(crate) const CMD_GIZMO_ROTATE: &str = "view3d.gizmo_rotate";

/// The id of the command that makes the gizmo resize the selection.
pub(crate) const CMD_GIZMO_SCALE: &str = "view3d.gizmo_scale";

/// What the commands and the view of the 3D view share: the screen rectangle the view last drew
/// in, in points, the gizmo mode and whether the Transform tool is on.
#[derive(Debug)]
struct State {
    /// The rectangle of the last frame, or `None` before the first frame.
    rect: Option<egui::Rect>,
    /// What the gizmo does to the selection.
    mode: GizmoMode,
    /// Whether the Transform tool is on, which is when the gizmo shows.
    tool_on: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            rect: None,
            mode: GizmoMode::Move,
            tool_on: false,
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

    /// Records the screen rectangle the view drew in, in points.
    pub(crate) fn set_rect(&self, rect: egui::Rect) {
        self.inner().rect = Some(rect);
    }

    /// The rectangle of the last frame, or `None` before the first frame.
    #[cfg(test)]
    pub(crate) fn rect(&self) -> Option<egui::Rect> {
        self.inner().rect
    }

    /// What the gizmo does to the selection.
    pub(crate) fn mode(&self) -> GizmoMode {
        self.inner().mode
    }

    /// Whether the Transform tool is on.
    pub(crate) fn tool_on(&self) -> bool {
        self.inner().tool_on
    }

    /// Sets what the gizmo does to the selection and turns the Transform tool on.
    fn select_mode(&self, mode: GizmoMode) {
        let mut state = self.inner();
        state.mode = mode;
        state.tool_on = true;
    }

    /// Turns the Transform tool off when it is on and on when it is off.
    fn toggle_tool(&self) {
        let mut state = self.inner();
        state.tool_on = !state.tool_on;
    }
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

/// The engine mod of the namespace `view3d`: the Transform tool and gizmo mode commands and the
/// 3D view panel.
#[derive(Debug)]
pub(crate) struct View3dMod {
    /// The state the mode commands set and the view reads.
    shared: View3dShared,
}

impl View3dMod {
    /// The mod whose mode commands set the mode in `shared`.
    pub(crate) fn new(shared: View3dShared) -> View3dMod {
        View3dMod { shared }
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
            .with_checked(CheckKind::Toggle, move |_session| reader.tool_on()),
        )?;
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

/// The interface mod of the namespace `view3d`: the 3D view.
pub(crate) struct View3dUiMod {
    /// Where the views report what they drew.
    shared: View3dShared,
}

impl View3dUiMod {
    /// The interface mod whose views report through `shared`.
    pub(crate) fn new(shared: View3dShared) -> View3dUiMod {
        View3dUiMod { shared }
    }
}

impl UiMod for View3dUiMod {
    fn namespace(&self) -> &str {
        "view3d"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let panel =
            PanelId::parse(PANEL_VIEW3D).expect("the panel id constant is a qualified name");
        let shared = self.shared.clone();
        let factory = Arc::new(move || Box::new(View3dView::new(shared.clone())) as _);
        registrar.panel_view(&panel, factory)?;
        registrar.panel_toolbar_edge(&panel, PanelEdge::Left)?;
        let parse =
            |id: &str| CommandId::parse(id).expect("the command id constants are qualified names");
        for (id, icon) in [
            (CMD_ADD_CONE, Icon::CONE),
            (CMD_ADD_CUBE, Icon::CUBE),
            (CMD_ADD_CAPSULE, Icon::CAPSULE),
            (CMD_ADD_SPHERE, Icon::SPHERE),
        ] {
            registrar.panel_toolbar_item(&panel, &parse(id), icon)?;
        }
        let tool = parse(CMD_TRANSFORM_TOOL);
        registrar.panel_toolbar_item(&panel, &tool, Icon::TRANSFORM)?;
        let modes = [CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE].map(parse);
        registrar.toolbar_dropdown(&tool, &modes)
    }
}
