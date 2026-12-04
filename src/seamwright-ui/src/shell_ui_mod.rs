// SPDX-License-Identifier: GPL-3.0-only
//! The shell's own interface mod: the built-in menu tree, the toolbar, and the views of the
//! shell's panels.

use std::sync::Arc;

use seamwright_cmd::builtin::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_NEW, CMD_OPEN, CMD_REDO,
    CMD_SAVE, CMD_UNDO,
};
use seamwright_cmd::{CommandId, PanelId};

use crate::builtin_tree::register_builtin_tree;
use crate::document_area::DocumentAreaView;
use crate::properties::PropertiesView;
use crate::shell_mod::{CMD_COMMAND_PALETTE, CMD_PREFERENCES, PANEL_DOCUMENT, PANEL_PROPERTIES};
use crate::{Icon, UiMod, UiRegistrar, UiRegistryError};

/// The toolbar buttons, left to right.
const TOOLBAR: [(&str, Icon); 11] = [
    (CMD_NEW, Icon::NEW),
    (CMD_OPEN, Icon::OPEN),
    (CMD_SAVE, Icon::SAVE),
    (CMD_UNDO, Icon::UNDO),
    (CMD_REDO, Icon::REDO),
    (CMD_COMMAND_PALETTE, Icon::PALETTE),
    (CMD_PREFERENCES, Icon::PREFERENCES),
    (CMD_ADD_CONE, Icon::CONE),
    (CMD_ADD_CUBE, Icon::CUBE),
    (CMD_ADD_CAPSULE, Icon::CAPSULE),
    (CMD_ADD_SPHERE, Icon::SPHERE),
];

/// The interface mod of the namespace `shell`.
pub(crate) struct ShellUiMod;

impl UiMod for ShellUiMod {
    fn namespace(&self) -> &str {
        "shell"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        register_builtin_tree(registrar)?;
        for (id, icon) in TOOLBAR {
            let id = CommandId::parse(id).expect("the built-in command ids are qualified names");
            registrar.toolbar_item(&id, icon)?;
        }
        let document = PanelId::parse(PANEL_DOCUMENT)
            .expect("the id constants of the shell are qualified names");
        registrar.panel_view(&document, Arc::new(|| Box::new(DocumentAreaView)))?;
        let properties = PanelId::parse(PANEL_PROPERTIES)
            .expect("the id constants of the shell are qualified names");
        registrar.panel_view(&properties, Arc::new(|| Box::new(PropertiesView)))
    }
}
