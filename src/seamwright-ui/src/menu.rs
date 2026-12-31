// SPDX-License-Identifier: GPL-3.0-only
//! The menu bar, and the one way a menu entry is drawn.
//!
//! The entries of a menu are worked out as data first and drawn second, so what a menu holds
//! does not depend on which menu is open.

use std::path::{Path, PathBuf};

use egui::containers::menu::{MenuButton, MenuConfig};
use seamwright_cmd::builtin::{CMD_OPEN, CMD_REDO, CMD_UNDO};
use seamwright_cmd::{Action, CheckKind, CommandDef, CommandId, PanelId, ToolDef};
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::icons::ICON_FAMILY;
use crate::menu_skeleton::{DynamicList, MENUS, SectionSpec, Slot};
use crate::panel_context::{PanelEffect, PanelEnv};
use crate::shell_mod::{
    CMD_ACTIVATE_DOCUMENT, CMD_USE_LAYOUT, PARAM_DOCUMENT_POSITION, PARAM_LAYOUT_NAME,
};
use crate::{Icon, Menu, Text, UiRegistry, labels, status};

/// What one menu entry shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EntryLook<'a> {
    /// The entry's text.
    pub(crate) text: &'a str,
    /// The first chord that starts the entry's action, as the platform shows it.
    pub(crate) shortcut: Option<&'a str>,
    /// Whether the entry can be chosen now.
    pub(crate) enabled: bool,
    /// The mark the entry carries and whether it is on; `None` for a plain entry.
    pub(crate) check: Option<(CheckKind, bool)>,
    /// Why the entry is off; shown as the hover text while the entry is disabled.
    pub(crate) reason: Option<&'a str>,
    /// The tooltip of what the entry stands for, shown when `reason` is not; empty for none.
    pub(crate) tip: &'a str,
    /// Whether a plain entry keeps the width of a mark free, so it lines up with the marked
    /// entries of its list. A marked entry ignores it.
    pub(crate) gutter: bool,
    /// The icon drawn before the text, in the icon font; `None` for a text-only entry.
    pub(crate) icon: Option<Icon>,
}

/// Draws one menu entry and returns whether it was clicked.
///
/// The entry shows `look.text`, with `look.shortcut` weak at the right edge, as
/// `egui::Button::shortcut_text` places it. A `CheckKind::Toggle` check is drawn as a check
/// box and a `CheckKind::Choice` check as a radio button. The accessible name is the text
/// alone, and the shortcut is reported as the node's keyboard shortcut, so a screen reader and a
/// test find the entry by its name.
pub(crate) fn entry(ui: &mut egui::Ui, look: &EntryLook<'_>) -> bool {
    entry_response(ui, look).clicked()
}

/// Draws the entry `look` describes, as `entry` does, and returns its response, so a caller can
/// give the entry the keyboard focus. An entry that has the keyboard focus carries the focus
/// outline of the theme.
pub(crate) fn entry_response(ui: &mut egui::Ui, look: &EntryLook<'_>) -> egui::Response {
    let mut atoms = egui::Atoms::new(());
    if look.gutter && look.check.is_none() {
        let width = ui.spacing().icon_width;
        atoms.push_right(egui::Atom::custom(
            egui::IdSalt::new("menu_mark_gutter"),
            egui::vec2(width, 0.0),
        ));
    }
    if let Some(icon) = look.icon {
        let family = egui::FontFamily::Name(ICON_FAMILY.into());
        atoms.push_right(egui::RichText::new(icon.0).family(family));
    }
    atoms.push_right(look.text);
    if let Some(shortcut) = look.shortcut {
        atoms.push_right(egui::Atom::grow());
        atoms.push_right(egui::RichText::new(shortcut).weak());
    }
    let response = match look.check {
        Some((CheckKind::Toggle, on)) => {
            let mut checked = on;
            ui.add_enabled(look.enabled, egui::Checkbox::new(&mut checked, atoms))
        }
        Some((CheckKind::Choice, on)) => {
            ui.add_enabled(look.enabled, egui::RadioButton::new(on, atoms))
        }
        None => ui.add_enabled(look.enabled, egui::Button::new(atoms)),
    };
    let response = match look.reason {
        Some(reason) if !look.enabled => response.on_disabled_hover_text(reason),
        _ => labels::tipped(response, look.tip),
    };
    let response = response.accessible_name(look.text);
    if let Some(shortcut) = look.shortcut {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(shortcut));
    }
    if response.has_focus() {
        // The toolkit draws no outline on a checked row, and only brighter text on the others, so
        // the entry with the keyboard focus gets the shell's focus outline (the stroke of the
        // `active` widget style) on every row alike. The stroke is read from the context's style
        // because the toolkit's menu style clears it in the `Ui` of a menu.
        let active = ui.ctx().global_style().visuals.widgets.active;
        ui.painter().rect_stroke(
            response.rect,
            active.corner_radius,
            active.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    response
}

#[cfg(test)]
mod tests;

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
        /// The mark the entry carries and whether it is on.
        check: Option<(CheckKind, bool)>,
        /// Why the entry is off, when it is off and the command says so.
        reason: Option<String>,
        /// The tooltip of the command or tool; empty for none.
        tip: String,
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
    /// An open document; a click makes it the active one.
    Document {
        /// The document's position, from 0, in the order the session lists them.
        position: usize,
        /// The entry's text.
        text: String,
        /// Whether the document is the active one.
        active: bool,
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
    /// The panels not hidden.
    pub(crate) visible: &'a [PanelId],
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
                    if spec.keep_open {
                        let behavior = egui::PopupCloseBehavior::CloseOnClickOutside;
                        let config = MenuConfig::new().close_behavior(behavior);
                        MenuButton::new(title)
                            .config(config)
                            .ui(ui, |ui| draw(ui, &entries, &mut chosen, effects));
                    } else {
                        ui.menu_button(title, |ui| draw(ui, &entries, &mut chosen, effects));
                    }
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
                Slot::Dynamic(DynamicList::Documents) => entries.extend(self.document_entries()),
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
    /// registered. Each entry reads as the panel's name and carries a check that is on while the
    /// panel is shown.
    fn panel_entries(&self) -> Vec<MenuEntry> {
        let registry = self.env.session.registry();
        let mut entries = Vec::new();
        for def in registry.commands() {
            let Some(panel_id) = self.env.toggles.get(&def.id) else {
                continue;
            };
            let Some(MenuEntry::Item {
                action,
                shortcut,
                enabled,
                reason,
                tip,
                ..
            }) = self.command(&def.id)
            else {
                continue;
            };
            let text = match registry.panel(panel_id) {
                Some(panel) => self.env.strings.panel_label(panel),
                None => panel_id.to_string(),
            };
            let check = Some((CheckKind::Toggle, self.visible.contains(panel_id)));
            entries.push(MenuEntry::Item {
                action,
                text,
                shortcut,
                enabled,
                check,
                reason,
                tip,
            });
        }
        entries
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

    /// One entry for each open document, in the session's order, read as its number from 1 and
    /// its title. The active document's entry is checked.
    fn document_entries(&self) -> Vec<MenuEntry> {
        let strings = self.env.strings;
        let session = self.env.session;
        let active = session.active();
        session
            .documents()
            .enumerate()
            .map(|(position, (handle, open))| {
                let index = (position + 1).to_string();
                let title = status::file_title(strings, open.path());
                let args = [("index", index.as_str()), ("title", title.as_str())];
                MenuEntry::Document {
                    position,
                    text: strings.format(Text::MenuDocumentEntry, &args),
                    active: Some(handle) == active,
                }
            })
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
        let running = self.env.session.active_tool() == Some(&tool.id);
        MenuEntry::Item {
            text: self.env.strings.tool_label(tool),
            shortcut: self.shortcut(&action),
            enabled: true,
            check: Some((CheckKind::Choice, running)),
            reason: None,
            tip: self.env.strings.tool_tip(tool).to_owned(),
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
        let session = self.env.session;
        let reason = session.disabled_reason(id).map(|message| {
            let registry = session.registry();
            self.env.strings.message(registry, &message, self.env.units)
        });
        Some(MenuEntry::Item {
            text: self.command_text(def),
            shortcut: self.shortcut(&action),
            enabled: session.is_enabled(id),
            check: session.check_state(id),
            reason,
            tip: labels::command_tip(self.env.strings, session.registry(), self.env.toggles, def)
                .to_owned(),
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
    /// internal command, the show-or-hide command of a panel, the use-layout command and a command
    /// that is a button in a panel's grid, or a choice of such a button's press-and-hold pop-up, are
    /// not listed: the first has no menu, the others are reached through the lists the skeleton has
    /// or through the grid.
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
                    && !self.placements.is_in_a_grid(&def.id)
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

/// The effect of a choice of the open document at `position`: a run of the activate-document
/// command with the position.
pub(crate) fn activate_document_effect(position: usize) -> PanelEffect {
    let param = ParamName::new(PARAM_DOCUMENT_POSITION)
        .expect("the parameter name constant is a parameter name");
    let command = CommandId::parse(CMD_ACTIVATE_DOCUMENT)
        .expect("the id constants of the shell are qualified names");
    let position = i64::try_from(position).expect("a document position fits a 64-bit integer");
    PanelEffect::Run {
        command,
        params: ParamValues::from([(param, Value::Int(position))]),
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
/// columns of `entries_per_column` entries each, so every entry stays on screen. When any entry
/// carries a mark, the plain entries keep the width of a mark free.
fn draw(
    ui: &mut egui::Ui,
    entries: &[MenuEntry],
    chosen: &mut Vec<Action>,
    effects: &mut Vec<PanelEffect>,
) {
    let gutter = entries.iter().any(|entry| match entry {
        MenuEntry::Item { check, .. } => check.is_some(),
        MenuEntry::Document { .. } => true,
        _ => false,
    });
    let per_column = entries_per_column(ui);
    if entries.len() <= per_column {
        draw_column(ui, entries, gutter, chosen, effects);
        return;
    }
    ui.horizontal_top(|ui| {
        for column in entries.chunks(per_column) {
            ui.vertical(|ui| draw_column(ui, column, gutter, chosen, effects));
        }
    });
}

/// Draws a plain entry of the open menu `ui` and returns whether it was clicked. A click closes
/// the menu.
pub(crate) fn plain_entry(ui: &mut egui::Ui, text: &str, enabled: bool, gutter: bool) -> bool {
    let look = EntryLook {
        text,
        shortcut: None,
        enabled,
        check: None,
        reason: None,
        tip: "",
        gutter,
        icon: None,
    };
    let clicked = entry(ui, &look);
    if clicked {
        ui.close();
    }
    clicked
}

/// Draws `entries` top to bottom in `ui`, as `draw` does for one column. `gutter` is whether
/// the plain entries keep the width of a mark free.
///
/// A click on an entry that carries no mark closes the menu; a click on a marked entry leaves it
/// open, so a held-open menu can change several settings in turn.
fn draw_column(
    ui: &mut egui::Ui,
    entries: &[MenuEntry],
    gutter: bool,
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
                check,
                reason,
                tip,
            } => {
                let look = EntryLook {
                    text,
                    shortcut: shortcut.as_deref(),
                    enabled: *enabled,
                    check: *check,
                    reason: reason.as_deref(),
                    tip,
                    gutter,
                    icon: None,
                };
                if entry(ui, &look) {
                    chosen.push(action.clone());
                    if check.is_none() {
                        ui.close();
                    }
                }
            }
            MenuEntry::Layout { name } => {
                if plain_entry(ui, name, true, gutter) {
                    effects.push(use_layout_effect(name));
                }
            }
            MenuEntry::Document {
                position,
                text,
                active,
            } => {
                let look = EntryLook {
                    text,
                    shortcut: None,
                    enabled: true,
                    check: Some((CheckKind::Toggle, *active)),
                    reason: None,
                    tip: "",
                    gutter,
                    icon: None,
                };
                if entry(ui, &look) {
                    effects.push(activate_document_effect(*position));
                    ui.close();
                }
            }
            MenuEntry::Recent { path, text } => {
                if plain_entry(ui, text, true, gutter) {
                    effects.push(open_recent_effect(path));
                }
            }
            MenuEntry::Note { text } => {
                plain_entry(ui, text, false, gutter);
            }
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Group { label, entries } => {
                group_button(ui, label, gutter, |ui| draw(ui, entries, chosen, effects));
            }
        }
    }
}

/// Draws the button of a submenu inside the open menu `ui` and shows `contents` in the submenu.
/// Like a plain entry, the button keeps the width of a mark free when `gutter` is set, so its
/// label lines up with the labels of the other entries. The accessible name is `label`.
fn group_button(
    ui: &mut egui::Ui,
    label: &str,
    gutter: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let mut atoms = egui::Atoms::new(());
    if gutter {
        let width = ui.spacing().icon_width;
        atoms.push_right(egui::Atom::custom(
            egui::IdSalt::new("menu_mark_gutter"),
            egui::vec2(width, 0.0),
        ));
    }
    atoms.push_right(label);
    let (response, _) = egui::containers::menu::SubMenuButton::new(atoms).ui(ui, contents);
    response.accessible_name(label);
}
