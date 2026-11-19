// SPDX-License-Identifier: GPL-3.0-only
//! The menu bar, and the one way a menu entry is drawn.
//!
//! The entries of a menu are worked out as data first and drawn second, so what a menu holds
//! does not depend on which menu is open.

use seamwright_cmd::builtin::{CMD_REDO, CMD_UNDO};
use seamwright_cmd::{Action, CommandDef, CommandId};
use seamwright_doc::Namespace;

use crate::panel_context::PanelEnv;
use crate::{Menu, Text, UiRegistry, labels};

/// The menus of the bar, left to right, each with the text of its title.
const MENUS: [(Menu, Text); 5] = [
    (Menu::File, Text::MenuFile),
    (Menu::Edit, Text::MenuEdit),
    (Menu::View, Text::MenuView),
    (Menu::Tools, Text::MenuTools),
    (Menu::Window, Text::MenuWindow),
];

/// Draws one menu entry and returns whether it was clicked.
///
/// The entry shows `text`, with `shortcut` weak at the right edge. Its accessible name is
/// `text` alone, and the shortcut is reported as the node's keyboard shortcut, so a screen
/// reader and a test find the entry by its name.
pub(crate) fn entry(ui: &mut egui::Ui, text: &str, shortcut: Option<&str>, enabled: bool) -> bool {
    let mut button = egui::Button::new(text);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(shortcut);
    }
    let response = ui.add_enabled(enabled, button).accessible_name(text);
    if let Some(shortcut) = shortcut {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(shortcut));
    }
    response.clicked()
}

/// One line of a menu.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MenuEntry {
    /// An entry that starts a command or a tool.
    Item {
        /// What a click starts.
        action: Action,
        /// The entry's text.
        text: String,
        /// The first chord that starts the action, as the platform shows it.
        shortcut: Option<String>,
        /// Whether the entry can be chosen now.
        enabled: bool,
    },
    /// A submenu.
    Group {
        /// The submenu's text.
        label: String,
        /// The entries of the submenu.
        entries: Vec<MenuEntry>,
    },
}

/// The menu bar of one frame: what it reads to work out and draw its menus.
#[derive(Clone, Copy)]
pub(crate) struct MenuBar<'a> {
    /// The session and the user's settings.
    pub(crate) env: PanelEnv<'a>,
    /// Where each command sits in the menus.
    pub(crate) placements: &'a UiRegistry,
}

impl MenuBar<'_> {
    /// Draws the bar into `ui` and returns the actions of the entries clicked this frame.
    ///
    /// The menus stand in the order of `MENUS`. A menu with no entries is not drawn.
    pub(crate) fn show(&self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut chosen = Vec::new();
        egui::MenuBar::new().ui(ui, |ui| {
            for (menu, title) in MENUS {
                let entries = self.entries(menu);
                if !entries.is_empty() {
                    let title = self.env.strings.text(title);
                    ui.menu_button(title, |ui| draw(ui, &entries, &mut chosen));
                }
            }
        });
        chosen
    }

    /// The entries of `menu`, top to bottom.
    ///
    /// They are the commands placed in the menu, in the order placed. The tools menu then lists
    /// every tool, and then one submenu for each namespace that has commands no mod placed.
    pub(crate) fn entries(&self, menu: Menu) -> Vec<MenuEntry> {
        let placed = self.placements.menu_items(menu).iter();
        let mut entries: Vec<MenuEntry> = placed.filter_map(|id| self.command(id)).collect();
        if menu == Menu::Tools {
            let registry = self.env.session.registry();
            entries.extend(registry.tools().map(|tool| {
                let action = Action::Tool(tool.id.clone());
                MenuEntry::Item {
                    text: self.env.strings.tool_label(tool),
                    shortcut: self.shortcut(&action),
                    enabled: true,
                    action,
                }
            }));
            let groups = registry.namespaces().filter_map(|name| self.unplaced(name));
            entries.extend(groups);
        }
        entries
    }

    /// The first chord that starts `action`, as the platform shows it.
    fn shortcut(&self, action: &Action) -> Option<String> {
        labels::shortcut_text(self.env.session, action, self.env.platform)
    }

    /// The entry of the command `id`. `None` for a command no mod registered, and for an
    /// internal command, which no menu shows.
    fn command(&self, id: &CommandId) -> Option<MenuEntry> {
        let def = self.env.session.registry().command(id)?;
        if def.internal {
            return None;
        }
        let action = Action::Command(id.clone());
        Some(MenuEntry::Item {
            text: self.command_text(def),
            shortcut: self.shortcut(&action),
            enabled: self.env.session.is_enabled(id),
            action,
        })
    }

    /// The text of the entry of `def`. Undo and redo name the step they would revert or
    /// repeat, when the active document has one.
    fn command_text(&self, def: &CommandDef) -> String {
        let env = &self.env;
        let registry = env.session.registry();
        let history = env
            .session
            .active_document()
            .map(|open| open.editor().history());
        let named = match def.id.to_string().as_str() {
            CMD_UNDO => {
                history.and_then(|history| Some((Text::MenuUndoNamed, history.undo_label()?)))
            }
            CMD_REDO => {
                history.and_then(|history| Some((Text::MenuRedoNamed, history.redo_label()?)))
            }
            _ => None,
        };
        match named {
            Some((text, label)) => {
                let label = env.strings.message(registry, label, env.units);
                env.strings.format(text, &[("label", &label)])
            }
            None => labels::command_text(env.strings, registry, env.toggles, def),
        }
    }

    /// The submenu of the commands of `namespace` that sit in no menu: those that are neither
    /// placed, internal nor the show-or-hide command of a panel. `None` when there are none.
    fn unplaced(&self, namespace: &Namespace) -> Option<MenuEntry> {
        let commands = self.env.session.registry().commands();
        let loose = commands.filter(|def| {
            def.id.namespace() == namespace
                && !self.placements.is_placed(&def.id)
                && !self.env.toggles.contains_key(&def.id)
        });
        let entries: Vec<MenuEntry> = loose.filter_map(|def| self.command(&def.id)).collect();
        (!entries.is_empty()).then(|| MenuEntry::Group {
            label: self.env.strings.namespace_label(namespace),
            entries,
        })
    }
}

/// Draws `entries` into the open menu `ui`, and adds the action of each clicked entry to
/// `chosen`.
fn draw(ui: &mut egui::Ui, entries: &[MenuEntry], chosen: &mut Vec<Action>) {
    for menu_entry in entries {
        match menu_entry {
            MenuEntry::Item {
                action,
                text,
                shortcut,
                enabled,
            } => {
                if entry(ui, text, shortcut.as_deref(), *enabled) {
                    chosen.push(action.clone());
                }
            }
            MenuEntry::Group { label, entries } => {
                ui.menu_button(label.as_str(), |ui| draw(ui, entries, chosen));
            }
        }
    }
}
