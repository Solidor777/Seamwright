// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the text of commands, shortcuts and failures.

use std::sync::Arc;

use seamwright_cmd::KeyChord;
use seamwright_doc::{Message, ParamValues};

use super::*;
use crate::builtin_tables;
use crate::canvas::CanvasShared;
use seamwright_sim::SimControl;

use crate::shell_mod::{PANEL_PROPERTIES, ShellBus, assemble_registry};
use crate::view3d::View3dShared;

/// A session over the built-in mods and the shell mod, with one new document.
fn labels_session() -> Session {
    let (registry, _) = assemble_registry(
        &[],
        &ShellBus::default(),
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap();
    let mut session = Session::new(Arc::new(registry));
    let new = CommandId::parse("seamwright.new").unwrap();
    session.run(&new, &ParamValues::new(), None).unwrap();
    session
}

/// The built-in tables with English active.
fn english() -> Strings {
    Strings::new(builtin_tables().unwrap(), "en").unwrap()
}

/// A command paired with a panel is named after the panel, another command by its own name,
/// and a shortcut reads as the platform shows it.
#[test]
fn toggle_commands_name_their_panel_and_others_use_their_label() {
    let s = labels_session();
    let strings = english();
    let new_id = CommandId::parse("seamwright.new").unwrap();
    let new = s.registry().command(&new_id).unwrap();
    assert_eq!(
        command_text(&strings, s.registry(), &BTreeMap::new(), new),
        "New"
    );
    let toggles = BTreeMap::from([(new_id.clone(), PanelId::parse(PANEL_PROPERTIES).unwrap())]);
    assert_eq!(
        command_text(&strings, s.registry(), &toggles, new),
        "Show or Hide Properties"
    );
    let ghost = BTreeMap::from([(new_id, PanelId::parse("ghost.panel").unwrap())]);
    assert_eq!(
        command_text(&strings, s.registry(), &ghost, new),
        "Show or Hide ghost.panel"
    );
    let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    let chord = KeyChord::parse("Mod+S").unwrap();
    assert_eq!(
        shortcut_text(&s, &save, Platform::Windows),
        Some(chord.label(Platform::Windows))
    );
    let unbound = Action::Command(CommandId::parse("seamwright.set_param").unwrap());
    assert_eq!(shortcut_text(&s, &unbound, Platform::Windows), None);
}

/// An action is named after its command or tool, and an id no mod registered names itself.
#[test]
fn an_action_is_named_after_its_command_or_tool() {
    let s = labels_session();
    let strings = english();
    let toggles = BTreeMap::new();
    let name = |action| action_text(&strings, s.registry(), &toggles, &action);
    let new = CommandId::parse("seamwright.new").unwrap();
    assert_eq!(name(Action::Command(new)), "New");
    let ghost_command = CommandId::parse("ghost.run").unwrap();
    assert_eq!(name(Action::Command(ghost_command)), "ghost.run");
    let ghost_tool = ToolId::parse("ghost.draw").unwrap();
    assert_eq!(name(Action::Tool(ghost_tool)), "ghost.draw");
}

/// A mod's failure message is translated, a tool's wrapped command failure reads as the
/// command's, and an engine failure reads as the engine words it.
#[test]
fn error_text_renders_a_failure_message_and_wraps_tool_errors() {
    let s = labels_session();
    let strings = english();
    let units = DisplayUnits::default();
    let failed = CommandError::Failed(Message::parse("seamwright.set_param_needs_point").unwrap());
    assert_eq!(
        command_error_text(&strings, s.registry(), &units, &failed),
        "A component edit needs a point or rotation parameter"
    );
    let wrapped = ToolError::Command(failed.clone());
    assert_eq!(
        tool_error_text(&strings, s.registry(), &units, &wrapped),
        "A component edit needs a point or rotation parameter"
    );
    let rejected =
        ToolError::Rejected(Message::parse("seamwright.set_param_needs_length").unwrap());
    assert_eq!(
        tool_error_text(&strings, s.registry(), &units, &rejected),
        "A coordinate edit needs a length in millimetres"
    );
    assert_eq!(
        command_error_text(&strings, s.registry(), &units, &CommandError::NoPath),
        CommandError::NoPath.to_string()
    );
    assert_eq!(
        tool_error_text(&strings, s.registry(), &units, &ToolError::NoActiveTool),
        ToolError::NoActiveTool.to_string()
    );
}
