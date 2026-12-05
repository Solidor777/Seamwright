// SPDX-License-Identifier: GPL-3.0-only
//! The 3D view: the centre panel that draws the active document's primitives and picks them
//! with a click.
//!
//! The view builds the solids from the document each frame, draws them with a GPU paint
//! callback through the renderer of `seamwright-render`, and turns a primary click into a
//! selection through the same `PanelContext::set_selection` as the pattern canvas, so every
//! panel sees one selection. Picking runs on the CPU and does not need a GPU.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use seamwright_cmd::{DockSide, Mod, PanelContent, PanelDef, PanelId, Registrar, RegistryError};
use seamwright_doc::ObjectId;

use crate::{UiMod, UiRegistrar, UiRegistryError};

mod paint;
mod view;

#[cfg(test)]
mod tests;

use view::View3dView;

/// The id of the 3D view panel.
pub(crate) const PANEL_VIEW3D: &str = "view3d.main";

/// What the 3D view reports to the shell: the screen rectangle it last drew in, in points.
/// Copies share one state.
#[derive(Clone, Debug, Default)]
pub(crate) struct View3dShared(Arc<Mutex<Option<egui::Rect>>>);

impl View3dShared {
    /// The recorded rectangle. A lock poisoned by a panic elsewhere is still used: the state
    /// is one plain value that a panic cannot leave half changed.
    fn inner(&self) -> MutexGuard<'_, Option<egui::Rect>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records the screen rectangle the view drew in, in points.
    pub(crate) fn set_rect(&self, rect: egui::Rect) {
        *self.inner() = Some(rect);
    }

    /// The rectangle of the last frame, or `None` before the first frame.
    #[cfg(test)]
    pub(crate) fn rect(&self) -> Option<egui::Rect> {
        *self.inner()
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

/// The engine mod of the namespace `view3d`: the 3D view panel.
#[derive(Debug)]
pub(crate) struct View3dMod;

impl Mod for View3dMod {
    fn namespace(&self) -> &str {
        "view3d"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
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
        registrar.panel_view(&panel, factory)
    }
}
