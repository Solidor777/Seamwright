// SPDX-License-Identifier: GPL-3.0-only
//! The text the shell shows for a command, its shortcut and its failure.
//!
//! Menus, the toolbar, the palette and the status line all take a command's text from here, so
//! a command reads the same wherever it appears.

use std::collections::BTreeMap;

use seamwright_cmd::{
    Action, CommandDef, CommandError, CommandId, PanelId, Platform, Registry, Session, ToolError,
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
