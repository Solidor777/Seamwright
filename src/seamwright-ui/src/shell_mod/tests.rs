// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the shell mod: what it registers, and what its commands and panels do.

use seamwright_cmd::builtin::builtin_mods;
use seamwright_cmd::{Registry, Selection};
use seamwright_doc::ParamValues;

use super::*;

/// A session over the built-in mods and the shell mod, with one new document, and the bus the
/// shell commands post to.
fn shell_session() -> (Session, ShellBus) {
    let bus = ShellBus::default();
    let mut mods = builtin_mods();
    mods.push(Box::new(ShellMod::new(bus.clone())));
    let registry = Registry::from_mods(mods.iter().map(|a_mod| a_mod.as_ref())).unwrap();
    let mut session = Session::new(Arc::new(registry));
    run(&mut session, "seamwright.new");
    (session, bus)
}

/// Runs the command `id` with no parameters.
fn run(session: &mut Session, id: &str) {
    let id = CommandId::parse(id).unwrap();
    session.run(&id, &ParamValues::new(), None).unwrap();
}

/// The shell mod registers its three commands and two panels, in order.
#[test]
fn shell_commands_and_panels_register_through_the_shell_mod() {
    let (s, _) = shell_session();
    let ids: Vec<String> = s
        .registry()
        .commands()
        .filter(|c| c.id.namespace().as_str() == "shell")
        .map(|c| c.id.to_string())
        .collect();
    assert_eq!(ids, [CMD_QUIT, CMD_NEXT_DOCUMENT, CMD_PREVIOUS_DOCUMENT]);
    let panels: Vec<(String, DockSide)> = s
        .registry()
        .panels()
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
