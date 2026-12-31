// SPDX-License-Identifier: GPL-3.0-only
//! The text the shell shows for a command, its shortcut and its failure.
//!
//! Menus, the toolbar, the palette and the status line all take a command's text from here, so
//! a command reads the same wherever it appears.

use std::collections::BTreeMap;

use seamwright_cmd::{
    Action, CommandDef, CommandError, CommandId, PanelId, Platform, Registry, Session, ToolError,
    ToolId,
};

use crate::{DisplayUnits, Strings, Text};

#[cfg(test)]
mod tests;

/// The name of the command `def`.
///
/// A command that `toggles` pairs with a panel shows or hides that panel, and is named after
/// the panel's translated name. Any other command has its own translated name.
pub(crate) fn command_text(
    strings: &Strings,
    registry: &Registry,
    toggles: &BTreeMap<CommandId, PanelId>,
    def: &CommandDef,
) -> String {
    let Some(panel) = toggles.get(&def.id) else {
        return strings.command_label(def);
    };
    let name = match registry.panel(panel) {
        Some(panel) => strings.panel_label(panel),
        None => panel.to_string(),
    };
    strings.format(Text::LabelTogglePanel, &[("panel", &name)])
}

/// The name of the command `command` as menus show it, or the id's text for a command no mod
/// registered.
pub(crate) fn command_name(
    strings: &Strings,
    registry: &Registry,
    toggles: &BTreeMap<CommandId, PanelId>,
    command: &CommandId,
) -> String {
    match registry.command(command) {
        Some(def) => command_text(strings, registry, toggles, def),
        None => command.to_string(),
    }
}

/// The tooltip of the command `def`: that of the panel it shows or hides when `toggles` pairs it
/// with one, else its own. Empty for none.
pub(crate) fn command_tip<'a>(
    strings: &'a Strings,
    registry: &'a Registry,
    toggles: &BTreeMap<CommandId, PanelId>,
    def: &'a CommandDef,
) -> &'a str {
    match toggles.get(&def.id) {
        Some(panel) => registry
            .panel(panel)
            .map_or("", |panel| strings.panel_tip(panel)),
        None => strings.command_tip(def),
    }
}

/// Why the command `command` is off, translated, or `None` while it is on or gives no reason.
pub(crate) fn disabled_reason(
    strings: &Strings,
    session: &Session,
    units: &DisplayUnits,
    command: &CommandId,
) -> Option<String> {
    let message = session.disabled_reason(command)?;
    Some(strings.message(session.registry(), &message, units))
}

/// Shows `tip` while the pointer rests on `response`, whether the control is enabled or not.
/// An empty tip shows nothing.
pub(crate) fn tipped(response: egui::Response, tip: &str) -> egui::Response {
    if tip.is_empty() {
        return response;
    }
    response.on_hover_text(tip).on_disabled_hover_text(tip)
}

/// The name of the tool `tool`, or the id's text for a tool no mod registered.
pub(crate) fn tool_name(strings: &Strings, registry: &Registry, tool: &ToolId) -> String {
    match registry.tool(tool) {
        Some(def) => strings.tool_label(def),
        None => tool.to_string(),
    }
}

/// The name of `action`: that of its command or its tool.
pub(crate) fn action_text(
    strings: &Strings,
    registry: &Registry,
    toggles: &BTreeMap<CommandId, PanelId>,
    action: &Action,
) -> String {
    match action {
        Action::Command(command) => command_name(strings, registry, toggles, command),
        Action::Tool(tool) => tool_name(strings, registry, tool),
    }
}

/// The first chord that starts `action`, as `platform` shows it, or `None` when no chord does.
pub(crate) fn shortcut_text(
    session: &Session,
    action: &Action,
    platform: Platform,
) -> Option<String> {
    let chords = session.keymap().chords_for(action);
    chords.first().map(|chord| chord.label(platform))
}

/// The text of a command's failure.
///
/// A failure of the command's own is its mod's message, translated. Every other failure is the
/// engine's English description of it.
// TODO: translate the engine's own failures from their fields.
pub(crate) fn command_error_text(
    strings: &Strings,
    registry: &Registry,
    units: &DisplayUnits,
    error: &CommandError,
) -> String {
    match error {
        CommandError::Failed(message) => strings.message(registry, message, units),
        other => other.to_string(),
    }
}

/// The text of a tool's failure.
///
/// A refusal of the tool's own is its mod's message, translated, and a failure of the command
/// the tool issued reads as that command's failure. Every other failure is the engine's English
/// description of it.
pub(crate) fn tool_error_text(
    strings: &Strings,
    registry: &Registry,
    units: &DisplayUnits,
    error: &ToolError,
) -> String {
    match error {
        ToolError::Rejected(message) => strings.message(registry, message, units),
        ToolError::Command(error) => command_error_text(strings, registry, units, error),
        other => other.to_string(),
    }
}
