// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the shell mod: what it registers, and what its commands and panels do.

use seamwright_cmd::{CommandError, Selection};
use seamwright_doc::{Message, ParamName, ParamValues, QualifiedName, Value};

use super::*;
use crate::fixtures::PadMod;

/// A session over the built-in mods and the shell mod, with one new document, and the bus the
/// shell commands post to.
fn shell_session() -> (Session, ShellBus) {
    let bus = ShellBus::default();
    let (registry, _) = assemble_registry(
        &[],
        &bus,
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap();
    let mut session = Session::new(Arc::new(registry));
    run(&mut session, "seamwright.new");
    (session, bus)
}

/// Runs the command `id` with no parameters.
fn run(session: &mut Session, id: &str) {
    let id = CommandId::parse(id).unwrap();
    session.run(&id, &ParamValues::new(), None).unwrap();
}

/// The shell mod registers its commands, then one show-or-hide command for each panel outside the
/// centre, and its two panels, in order.
#[test]
fn shell_commands_and_panels_register_through_the_shell_mod() {
    let (s, _) = shell_session();
    let ids: Vec<String> = s
        .registry()
        .commands()
        .filter(|c| c.id.namespace().as_str() == "shell")
        .map(|c| c.id.to_string())
        .collect();
    let objects_toggle =
        toggle_panel_command(&PanelId::parse("scene.objects").unwrap()).to_string();
    let toggle = toggle_panel_command(&PanelId::parse(PANEL_PROPERTIES).unwrap()).to_string();
    let transform_toggle =
        toggle_panel_command(&PanelId::parse("canvas.transform").unwrap()).to_string();
    assert_eq!(
        ids,
        [
            CMD_COMMAND_PALETTE,
            CMD_PREFERENCES,
            CMD_QUIT,
            CMD_NEXT_DOCUMENT,
            CMD_PREVIOUS_DOCUMENT,
            CMD_ACTIVATE_DOCUMENT,
            CMD_RESET_LAYOUT,
            CMD_SAVE_LAYOUT,
            CMD_USE_LAYOUT,
            CMD_FOCUS_NEXT_PANEL,
            objects_toggle.as_str(),
            toggle.as_str(),
            transform_toggle.as_str()
        ]
    );
    let panels: Vec<(String, DockSide)> = s
        .registry()
        .panels()
        .filter(|p| p.id.namespace().as_str() == "shell")
        .map(|p| (p.id.to_string(), p.default_dock))
        .collect();
    assert_eq!(
        panels,
        [
            (PANEL_DOCUMENT.to_string(), DockSide::Center),
            (PANEL_PROPERTIES.to_string(), DockSide::Right)
        ]
    );
}

/// The activate-document command is internal and posts the position it is given.
#[test]
fn activate_document_is_internal_and_posts_its_position() {
    let (mut session, bus) = shell_session();
    let id = CommandId::parse(CMD_ACTIVATE_DOCUMENT).unwrap();
    assert!(session.registry().command(&id).unwrap().internal);
    let params = ParamValues::from([(ParamName::new("position").unwrap(), Value::Int(1))]);
    session.run(&id, &params, None).unwrap();
    assert_eq!(bus.drain(), [ShellRequest::ActivateDocument(1)]);
}

/// Each shell command posts one request, changes no object and adds no undo step.
#[test]
fn shell_commands_post_their_request_and_leave_the_document_alone() {
    let (mut s, bus) = shell_session();
    run(&mut s, "seamwright.new");
    let before = s.active_document().unwrap().editor().document().clone();
    for (id, request) in [
        (CMD_QUIT, ShellRequest::Quit),
        (CMD_NEXT_DOCUMENT, ShellRequest::NextDocument),
        (CMD_PREVIOUS_DOCUMENT, ShellRequest::PreviousDocument),
    ] {
        run(&mut s, id);
        assert_eq!(bus.drain(), [request]);
        let editor = s.active_document().unwrap().editor();
        assert_eq!(editor.document().content(), before.content());
        assert_eq!(editor.history().undo_len(), 0);
    }
    assert!(bus.drain().is_empty());
}

/// The palette command posts the open-palette request and leaves the document alone.
#[test]
fn the_palette_command_posts_its_request_and_leaves_the_document_alone() {
    let (mut s, bus) = shell_session();
    let before = s.active_document().unwrap().editor().document().clone();
    run(&mut s, CMD_COMMAND_PALETTE);
    assert_eq!(bus.drain(), [ShellRequest::OpenPalette]);
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().content(), before.content());
    assert_eq!(editor.history().undo_len(), 0);
}

/// The preferences command posts the open-preferences request, leaves the document alone, is
/// always enabled and is bound to the command key with the comma.
#[test]
fn the_preferences_command_posts_its_request_and_leaves_the_document_alone() {
    let (mut s, bus) = shell_session();
    let before = s.active_document().unwrap().editor().document().clone();
    let id = CommandId::parse(CMD_PREFERENCES).unwrap();
    assert!(s.is_enabled(&id));
    assert_eq!(
        s.registry().command(&id).unwrap().default_shortcut,
        Some(KeyChord::parse("Mod+Comma").unwrap())
    );
    run(&mut s, CMD_PREFERENCES);
    assert_eq!(bus.drain(), [ShellRequest::OpenPreferences]);
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().content(), before.content());
    assert_eq!(editor.history().undo_len(), 0);
}

/// Each panel outside the centre has one show-or-hide command, whose id depends only on the
/// panel's id.
#[test]
fn every_non_central_panel_gets_one_stable_toggle_command() {
    let (registry, toggles) = assemble_registry(
        &[&PadMod],
        &ShellBus::default(),
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap();
    let expected: BTreeMap<CommandId, PanelId> = [
        "pad.notes",
        "scene.objects",
        "shell.properties",
        "canvas.transform",
    ]
    .iter()
    .map(|id| {
        let panel = PanelId::parse(id).unwrap();
        (toggle_panel_command(&panel), panel)
    })
    .collect();
    assert_eq!(toggles, expected);
    for command in toggles.keys() {
        assert!(registry.command(command).is_some());
        assert_eq!(command.to_string().len(), "shell.toggle_panel_".len() + 16);
    }
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    let notes = PanelId::parse("pad.notes").unwrap();
    assert_eq!(toggle_panel_command(&notes), toggle_panel_command(&notes));
    let labels: Vec<&str> = toggles
        .keys()
        .map(|command| registry.command(command).unwrap().label.as_str())
        .collect();
    assert!(labels.contains(&"Show or Hide Notes"), "{labels:?}");
    assert!(labels.contains(&"Show or Hide Properties"), "{labels:?}");
    assert!(labels.contains(&"Show or Hide Transform"), "{labels:?}");
}

/// The layout and focus commands post their requests and leave the document alone. A layout
/// name is trimmed, and an empty one is refused.
#[test]
fn layout_and_focus_commands_post_their_requests() {
    let bus = ShellBus::default();
    let (registry, toggles) = assemble_registry(
        &[],
        &bus,
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap();
    let mut s = Session::new(Arc::new(registry));
    run(&mut s, "seamwright.new");
    let name =
        |n: &str| ParamValues::from([(ParamName::new("name").unwrap(), Value::Text(n.into()))]);
    let properties = PanelId::parse(PANEL_PROPERTIES).unwrap();
    let toggle = toggle_panel_command(&properties).to_string();
    assert!(toggles.contains_key(&toggle_panel_command(&properties)));
    let cases = [
        (
            CMD_RESET_LAYOUT,
            ParamValues::new(),
            ShellRequest::ResetLayout,
        ),
        (
            CMD_SAVE_LAYOUT,
            name("  Cutting "),
            ShellRequest::SaveLayout("Cutting".into()),
        ),
        (
            CMD_USE_LAYOUT,
            name("Cutting"),
            ShellRequest::UseLayout("Cutting".into()),
        ),
        (
            CMD_FOCUS_NEXT_PANEL,
            ParamValues::new(),
            ShellRequest::FocusNextPanel,
        ),
        (
            toggle.as_str(),
            ParamValues::new(),
            ShellRequest::TogglePanel(properties),
        ),
    ];
    for (id, params, request) in cases {
        s.run(&CommandId::parse(id).unwrap(), &params, None)
            .unwrap();
        assert_eq!(bus.drain(), [request]);
        let editor = s.active_document().unwrap().editor();
        assert_eq!(editor.history().undo_len(), 0);
    }
    let save = CommandId::parse(CMD_SAVE_LAYOUT).unwrap();
    assert_eq!(
        s.run(&save, &name("   "), None),
        Err(CommandError::Failed(
            Message::parse("shell.layout_needs_name").unwrap()
        ))
    );
    let key = QualifiedName::parse("shell.layout_needs_name").unwrap();
    assert!(s.registry().message(&key).is_some());
    assert!(bus.drain().is_empty());
}

/// The focus command's default shortcut is the sixth function key with no modifier.
#[test]
fn the_focus_command_is_bound_to_a_function_key() {
    let (s, _) = shell_session();
    let focus = CommandId::parse(CMD_FOCUS_NEXT_PANEL).unwrap();
    let chord = s.registry().command(&focus).unwrap().default_shortcut;
    let expected = KeyChord::new(Key::Function(6), Modifiers::default()).unwrap();
    assert_eq!(chord, Some(expected));
}

/// Going to another document is enabled only when there is another document.
#[test]
fn document_cycling_needs_two_documents() {
    let (mut s, _) = shell_session();
    assert!(!s.is_enabled(&CommandId::parse(CMD_NEXT_DOCUMENT).unwrap()));
    assert!(!s.is_enabled(&CommandId::parse(CMD_PREVIOUS_DOCUMENT).unwrap()));
    assert!(s.is_enabled(&CommandId::parse(CMD_QUIT).unwrap()));
    run(&mut s, "seamwright.new");
    assert!(s.is_enabled(&CommandId::parse(CMD_NEXT_DOCUMENT).unwrap()));
    assert!(s.is_enabled(&CommandId::parse(CMD_PREVIOUS_DOCUMENT).unwrap()));
}

/// With nothing selected, and with no document, the properties panel has no items.
#[test]
fn the_properties_panel_content_is_empty_without_a_selection() {
    let (mut s, _) = shell_session();
    let properties = PanelId::parse(PANEL_PROPERTIES).unwrap();
    assert!(s.panel_content(&properties).unwrap().items.is_empty());
    let active = s.active().unwrap();
    assert!(s.set_selection(active, Selection::new()));
    assert!(s.panel_content(&properties).unwrap().items.is_empty());
    let discard = [(
        seamwright_doc::ParamName::new("discard").unwrap(),
        seamwright_doc::Value::Bool(true),
    )];
    let close = CommandId::parse("seamwright.close").unwrap();
    s.run(&close, &ParamValues::from(discard), None).unwrap();
    assert!(s.panel_content(&properties).unwrap().items.is_empty());
    let document = PanelId::parse(PANEL_DOCUMENT).unwrap();
    assert!(s.panel_content(&document).unwrap().items.is_empty());
}

/// Requests come out of the bus oldest first, and copies of a bus share one queue.
#[test]
fn the_bus_keeps_request_order_across_copies() {
    let bus = ShellBus::default();
    let copy = bus.clone();
    bus.push(ShellRequest::NextDocument);
    copy.push(ShellRequest::Quit);
    assert_eq!(
        bus.drain(),
        [ShellRequest::NextDocument, ShellRequest::Quit]
    );
    assert!(copy.drain().is_empty());
}

/// With one document open, next and previous document give the no-other-document reason.
#[test]
fn next_and_previous_document_say_no_other_document_is_open() {
    let (session, _) = shell_session();
    for id in [CMD_NEXT_DOCUMENT, CMD_PREVIOUS_DOCUMENT] {
        let reason = session.disabled_reason(&CommandId::parse(id).unwrap());
        let key = reason.map(|m| m.key().to_string());
        assert_eq!(key.as_deref(), Some("shell.no_other_document"), "{id}");
    }
}
