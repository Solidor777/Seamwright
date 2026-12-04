// SPDX-License-Identifier: GPL-3.0-only
//! The menu bar, and the one way a menu entry is drawn.
//!
//! The entries of a menu are worked out as data first and drawn second, so what a menu holds
//! does not depend on which menu is open.

use std::path::{Path, PathBuf};

use seamwright_cmd::builtin::{CMD_OPEN, CMD_REDO, CMD_UNDO};
use seamwright_cmd::{Action, CommandDef, CommandId, ToolDef};
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::menu_skeleton::{DynamicList, MENUS, SectionSpec, Slot};
use crate::panel_context::{PanelEffect, PanelEnv};
use crate::shell_mod::{CMD_USE_LAYOUT, PARAM_LAYOUT_NAME};
use crate::{Menu, Text, UiRegistry, labels};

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
    /// The name of a saved layout; a click makes the layout the current one.
    Layout {
        /// The layout's name.
        name: String,
    },
    /// A recent file; a click opens it.
    Recent {
        /// The file.
        path: PathBuf,
        /// The entry's text.
        text: String,
    },
    /// A greyed-out line of text.
    Note {
        /// The line's text.
        text: String,
    },
    /// A line drawn between two sections.
    Separator,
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
    /// The names of the saved layouts, sorted.
    pub(crate) layouts: &'a [String],
    /// The recent files, newest first.
    pub(crate) recent: &'a [PathBuf],
}

impl MenuBar<'_> {
    /// Draws the bar into `ui` and returns the actions of the entries clicked this frame. A
    /// click on a layout name adds the run of the use-layout command to `effects`.
    ///
    /// The menus stand in the order of `MENUS`. A menu with no entries is not drawn.
    pub(crate) fn show(&self, ui: &mut egui::Ui, effects: &mut Vec<PanelEffect>) -> Vec<Action> {
        let mut chosen = Vec::new();
        egui::MenuBar::new().ui(ui, |ui| {
            for spec in &MENUS {
                let entries = self.entries(spec.menu);
                if !entries.is_empty() {
                    let title = self.env.strings.text(spec.title);
                    ui.menu_button(title, |ui| draw(ui, &entries, &mut chosen, effects));
                }
            }
        });
        chosen
    }

    /// The entries of `menu`, top to bottom.
    ///
    /// Each section of the menu's skeleton holds the entries mods placed in it, the submenus
    /// and the lists the shell builds. A section or submenu with no entries is dropped, and one
    /// separator stands between consecutive sections that hold entries. The tools menu ends
    /// with one submenu for each namespace that has commands or tools no mod placed.
    pub(crate) fn entries(&self, menu: Menu) -> Vec<MenuEntry> {
        let Some(spec) = MENUS.iter().find(|spec| spec.menu == menu) else {
            return Vec::new();
        };
        let mut sections = self.section_entries(spec.sections);
        if menu == Menu::Tools {
            sections.push(self.unplaced_groups());
        }
        join_sections(sections)
    }

    /// The entries of each of `sections`, one list for each section.
    fn section_entries(&self, sections: &[SectionSpec]) -> Vec<Vec<MenuEntry>> {
        sections
            .iter()
            .map(|section| self.section(section))
            .collect()
    }

    /// The entries of one section, top to bottom.
    fn section(&self, section: &SectionSpec) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        for slot in section.slots {
            match slot {
                Slot::Placed => {
                    for id in section.id.iter() {
                        entries.extend(self.placed(self.placements.menu_items(*id)));
                    }
                }
                Slot::Submenu(sub) => {
                    let inner = join_sections(self.section_entries(sub.sections));
                    if !inner.is_empty() {
                        entries.push(MenuEntry::Group {
                            label: self.env.strings.text(sub.title).to_owned(),
                            entries: inner,
                        });
                    }
                }
                Slot::Dynamic(DynamicList::Recent) => entries.extend(self.recent_entries()),
                Slot::Dynamic(DynamicList::Panels) => entries.extend(self.panel_entries()),
                Slot::Dynamic(DynamicList::Layouts) => entries.extend(self.layout_entries()),
            }
        }
        entries
    }

    /// The entries of the placed `actions`; an action no registry knows or an internal command
    /// has none.
    fn placed(&self, actions: &[Action]) -> Vec<MenuEntry> {
        let registry = self.env.session.registry();
        let mut entries = Vec::new();
        for action in actions {
            match action {
                Action::Command(id) => entries.extend(self.command(id)),
                Action::Tool(id) => {
                    entries.extend(registry.tool(id).map(|tool| self.tool_entry(tool)));
                }
            }
        }
        entries
    }

    /// The labels to click to reach the entry that starts `action`: the menu title, the titles of
    /// the submenus, then the entry. `None` when no menu holds it. The use-layout command is
    /// reached through the first saved layout.
    #[cfg(test)]
    pub(crate) fn path_to(&self, action: &Action) -> Option<Vec<String>> {
        MENUS.iter().find_map(|spec| {
            let mut path = vec![self.env.strings.text(spec.title).to_owned()];
            path.extend(Self::find(&self.entries(spec.menu), action)?);
            Some(path)
        })
    }

    /// The labels to click within `entries` to reach the entry that starts `action`.
    #[cfg(test)]
    fn find(entries: &[MenuEntry], action: &Action) -> Option<Vec<String>> {
        entries.iter().find_map(|entry| match entry {
            MenuEntry::Item {
                action: found,
                text,
                ..
            } if found == action => Some(vec![text.clone()]),
            MenuEntry::Layout { name } if is_use_layout(action) => Some(vec![name.clone()]),
            MenuEntry::Group { label, entries } => {
                let mut path = vec![label.clone()];
                path.extend(Self::find(entries, action)?);
                Some(path)
            }
            _ => None,
        })
    }

    /// The show-or-hide command of every panel that can be hidden, in the order the commands
    /// registered.
    fn panel_entries(&self) -> Vec<MenuEntry> {
        let commands = self.env.session.registry().commands();
        let toggles = commands.filter(|def| self.env.toggles.contains_key(&def.id));
        toggles.filter_map(|def| self.command(&def.id)).collect()
    }

    /// One entry for each saved layout, or a greyed-out note when there are none.
    fn layout_entries(&self) -> Vec<MenuEntry> {
        if self.layouts.is_empty() {
            let text = self.env.strings.text(Text::MenuNoLayouts).to_owned();
            return vec![MenuEntry::Note { text }];
        }
        let layouts = self.layouts.iter();
        layouts
            .map(|name| MenuEntry::Layout { name: name.clone() })
            .collect()
    }

    /// One entry for each recent file, or a greyed-out note when there are none.
    fn recent_entries(&self) -> Vec<MenuEntry> {
        let strings = self.env.strings;
        if self.recent.is_empty() {
            let text = strings.text(Text::MenuNoRecent).to_owned();
            return vec![MenuEntry::Note { text }];
        }
        self.recent
            .iter()
            .map(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let folder = path.parent().unwrap_or(path).display().to_string();
                let args = [("name", name.as_ref()), ("folder", folder.as_str())];
                MenuEntry::Recent {
                    path: path.clone(),
                    text: strings.format(Text::MenuRecentEntry, &args),
                }
            })
            .collect()
    }

    /// The first chord that starts `action`, as the platform shows it.
    fn shortcut(&self, action: &Action) -> Option<String> {
        labels::shortcut_text(self.env.session, action, self.env.platform)
    }

    /// The entry that starts `tool`.
    fn tool_entry(&self, tool: &ToolDef) -> MenuEntry {
        let action = Action::Tool(tool.id.clone());
        MenuEntry::Item {
            text: self.env.strings.tool_label(tool),
            shortcut: self.shortcut(&action),
            enabled: true,
            action,
        }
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

    /// One submenu for each namespace that has tools or commands no mod placed, in namespace
    /// order: its unplaced tools, then its unplaced commands, each in registration order. An
    /// internal command, the show-or-hide command of a panel and the use-layout command are not
    /// listed: the first has no menu, the others are reached through the lists the skeleton has.
    fn unplaced_groups(&self) -> Vec<MenuEntry> {
        let registry = self.env.session.registry();
        let mut groups = Vec::new();
        for namespace in registry.namespaces() {
            let tools = registry.tools().filter(|tool| {
                tool.id.namespace() == namespace && !self.placements.is_tool_placed(&tool.id)
            });
            let commands = registry.commands().filter(|def| {
                def.id.namespace() == namespace
                    && !self.placements.is_placed(&def.id)
                    && !self.env.toggles.contains_key(&def.id)
                    && !is_use_layout(&Action::Command(def.id.clone()))
            });
            let mut entries: Vec<MenuEntry> = tools.map(|tool| self.tool_entry(tool)).collect();
            entries.extend(commands.filter_map(|def| self.command(&def.id)));
            if !entries.is_empty() {
                groups.push(MenuEntry::Group {
                    label: self.env.strings.namespace_label(namespace),
                    entries,
                });
            }
        }
        groups
    }
}

/// Whether `action` runs the use-layout command.
fn is_use_layout(action: &Action) -> bool {
    matches!(action, Action::Command(id) if id.to_string() == CMD_USE_LAYOUT)
}

/// The entries of `sections` as one list: empty sections are dropped and one separator stands
/// between consecutive sections.
fn join_sections(sections: Vec<Vec<MenuEntry>>) -> Vec<MenuEntry> {
    let mut joined = Vec::new();
    for section in sections.into_iter().filter(|section| !section.is_empty()) {
        if !joined.is_empty() {
            joined.push(MenuEntry::Separator);
        }
        joined.extend(section);
    }
    joined
}

/// The effect of a click on the layout `name`: a run of the use-layout command with the name.
pub(crate) fn use_layout_effect(name: &str) -> PanelEffect {
    let param = ParamName::new(PARAM_LAYOUT_NAME).expect("the parameter name constant is valid");
    let command = CommandId::parse(CMD_USE_LAYOUT)
        .expect("the id constants of the shell are qualified names");
    PanelEffect::Run {
        command,
        params: ParamValues::from([(param, Value::Text(name.to_owned()))]),
        gesture: None,
    }
}

/// The effect of a choice of the recent file `path`: a run of the open command with the path.
pub(crate) fn open_recent_effect(path: &Path) -> PanelEffect {
    let param = ParamName::new("path").expect("the parameter name is valid");
    let command = CommandId::parse(CMD_OPEN).expect("the built-in command ids are qualified names");
    PanelEffect::Run {
        command,
        params: ParamValues::from([(param, Value::Path(path.to_path_buf()))]),
        gesture: None,
    }
}

/// Space, in logical pixels, that `entries_per_column` keeps free above and below a menu column
/// so a full column stays inside the window. The value was set by measuring menus in a small
/// window; it is not read from the toolkit.
const POPUP_EDGE_GAP: f32 = 8.0;

/// How many entries fit in one column of the open menu `ui` without the menu growing taller than
/// the window. At least 1.
///
/// A menu is a popup that egui moves to fit the window but does not scroll or clip, so an entry
/// past the window's bottom edge cannot be clicked; a menu taller than the window is laid out in
/// several columns instead of one.
fn entries_per_column(ui: &egui::Ui) -> usize {
    let spacing = ui.spacing();
    let frame = spacing.menu_margin.sum().y + 2.0 * ui.visuals().window_stroke.width;
    let room = ui.ctx().content_rect().height() - frame - 2.0 * POPUP_EDGE_GAP;
    let pitch = spacing.interact_size.y + spacing.item_spacing.y;
    ((room / pitch).floor() as usize).max(1)
}

/// Draws `entries` into the open menu `ui`, and adds the action of each clicked entry to
/// `chosen`. A clicked layout name adds the run of the use-layout command to `effects`, and a
/// clicked recent file the run of the open command.
///
/// Entries that would not fit the window's height in one column are split over side-by-side
/// columns of `entries_per_column` entries each, so every entry stays on screen.
fn draw(
    ui: &mut egui::Ui,
    entries: &[MenuEntry],
    chosen: &mut Vec<Action>,
    effects: &mut Vec<PanelEffect>,
) {
    let per_column = entries_per_column(ui);
    if entries.len() <= per_column {
        draw_column(ui, entries, chosen, effects);
        return;
    }
    ui.horizontal_top(|ui| {
        for column in entries.chunks(per_column) {
            ui.vertical(|ui| draw_column(ui, column, chosen, effects));
        }
    });
}

/// Draws `entries` top to bottom in `ui`, as `draw` does for one column.
fn draw_column(
    ui: &mut egui::Ui,
    entries: &[MenuEntry],
    chosen: &mut Vec<Action>,
    effects: &mut Vec<PanelEffect>,
) {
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
            MenuEntry::Layout { name } => {
                if entry(ui, name, None, true) {
                    effects.push(use_layout_effect(name));
                }
            }
            MenuEntry::Recent { path, text } => {
                if entry(ui, text, None, true) {
                    effects.push(open_recent_effect(path));
                }
            }
            MenuEntry::Note { text } => {
                entry(ui, text, None, false);
            }
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Group { label, entries } => {
                ui.menu_button(label.as_str(), |ui| draw(ui, entries, chosen, effects));
            }
        }
    }
}
