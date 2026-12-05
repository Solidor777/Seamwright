// SPDX-License-Identifier: GPL-3.0-only
//! The interface mod of the namespace `scene`: the view of the object list panel.

use std::sync::Arc;

use seamwright_cmd::PanelId;
use seamwright_cmd::builtin::PANEL_OBJECTS;

use crate::object_list::ObjectListView;
use crate::ui_registry::{UiMod, UiRegistrar, UiRegistryError};

/// The interface mod of the namespace `scene`: registers the object list for `scene.objects`.
pub(crate) struct SceneUiMod;

impl UiMod for SceneUiMod {
    fn namespace(&self) -> &str {
        "scene"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let panel =
            PanelId::parse(PANEL_OBJECTS).expect("the panel id constant is a qualified name");
        registrar.panel_view(&panel, Arc::new(|| Box::new(ObjectListView::new()) as _))
    }
}
