// SPDX-License-Identifier: GPL-3.0-only
//! The shell's own interface mod: where the built-in commands sit in the menus, and the views
//! of the shell's panels.

use std::sync::Arc;

use seamwright_cmd::builtin::{
    CMD_CLOSE, CMD_NEW, CMD_OPEN, CMD_REDO, CMD_SAVE, CMD_SAVE_AS, CMD_UNDO,
};
use seamwright_cmd::{CommandId, PanelId};

use crate::document_area::DocumentAreaView;
use crate::properties::PropertiesView;
use crate::shell_mod::{
    CMD_COMMAND_PALETTE, CMD_FOCUS_NEXT_PANEL, CMD_NEXT_DOCUMENT, CMD_PREFERENCES,
    CMD_PREVIOUS_DOCUMENT, CMD_QUIT, CMD_RESET_LAYOUT, CMD_SAVE_LAYOUT, CMD_USE_LAYOUT,
    PANEL_DOCUMENT, PANEL_PROPERTIES,
};
use crate::{Icon, Menu, UiMod, UiRegistrar, UiRegistryError};

/// The built-in commands of each menu, top to bottom.
const PLACEMENTS: [(Menu, &[&str]); 4] = [
    (
        Menu::File,
        &[
            CMD_NEW,
            CMD_OPEN,
            CMD_SAVE,
            CMD_SAVE_AS,
            CMD_CLOSE,
            CMD_QUIT,
        ],
    ),
    (Menu::Edit, &[CMD_UNDO, CMD_REDO, CMD_PREFERENCES]),
    (
        Menu::View,
        &[
            CMD_COMMAND_PALETTE,
            CMD_SAVE_LAYOUT,
            CMD_USE_LAYOUT,
            CMD_RESET_LAYOUT,
            CMD_FOCUS_NEXT_PANEL,
        ],
    ),
    (Menu::Window, &[CMD_NEXT_DOCUMENT, CMD_PREVIOUS_DOCUMENT]),
];

/// The toolbar buttons, left to right.
const TOOLBAR: [(&str, Icon); 7] = [
    (CMD_NEW, Icon::NEW),
    (CMD_OPEN, Icon::OPEN),
    (CMD_SAVE, Icon::SAVE),
    (CMD_UNDO, Icon::UNDO),
    (CMD_REDO, Icon::REDO),
    (CMD_COMMAND_PALETTE, Icon::PALETTE),
    (CMD_PREFERENCES, Icon::PREFERENCES),
];

/// The interface mod of the namespace `shell`.
pub(crate) struct ShellUiMod;

impl UiMod for ShellUiMod {
    fn namespace(&self) -> &str {
        "shell"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        for (menu, commands) in PLACEMENTS {
            for id in commands {
                let id =
                    CommandId::parse(id).expect("the built-in command ids are qualified names");
                registrar.menu_item(menu, &id)?;
            }
        }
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
