// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the panel context: what each request queues, and what a menu entry does.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use seamwright_cmd::Registry;
use seamwright_cmd::builtin::builtin_mods;

use super::*;
use crate::builtin_tables;

/// The command `id`.
fn cmd(id: &str) -> CommandId {
    CommandId::parse(id).unwrap()
}

/// A session over the built-in mods with no document, so that nothing can be undone.
fn fresh_session() -> Session {
    let mods = builtin_mods();
    let registry = Registry::from_mods(mods.iter().map(|a_mod| a_mod.as_ref())).unwrap();
    Session::new(Arc::new(registry))
}

/// Calls `draw` with a context over `session`, on Windows, queueing into `effects`.
fn with_context(
    session: &Session,
    effects: &mut Vec<PanelEffect>,
    draw: impl FnOnce(&mut PanelContext<'_>),
) {
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let env = PanelEnv {
        session,
        strings: &strings,
        units: &DisplayUnits::default(),
        navigation: &NavigationMap::default(),
        toggles: &BTreeMap::new(),
        platform: Platform::Windows,
    };
    let panel = PanelId::parse("shell.document").unwrap();
    let mut context = PanelContext::new(env, &panel, PaneFocus::default(), effects);
    draw(&mut context);
}

/// A harness that draws the menu entries of the new-document and undo commands, and the queue
/// their clicks reach.
fn context_harness() -> (Harness<'static>, Rc<RefCell<Vec<PanelEffect>>>) {
    let effects = Rc::new(RefCell::new(Vec::new()));
    let queue = Rc::clone(&effects);
    let session = fresh_session();
    let harness = Harness::new_ui(move |ui| {
        with_context(&session, &mut queue.borrow_mut(), |context| {
            context.command_menu_item(ui, &cmd("seamwright.new"));
            context.command_menu_item(ui, &cmd("seamwright.undo"));
            context.command_menu_item(ui, &cmd("seamwright.ghost"));
        });
    });
    (harness, effects)
}

/// The effects of calling each requesting method once, in the order called.
fn queue_all_methods() -> Vec<PanelEffect> {
    let mut effects = Vec::new();
    with_context(&fresh_session(), &mut effects, |context| {
        context.run_command(cmd("seamwright.new"), ParamValues::new(), None);
        context.invoke(cmd("seamwright.new"));
        context.set_selection(Selection::new());
        context.tool_input(ToolInput::Confirm);
        context.cancel_tool();
    });
    effects
}

/// Each requesting method queues exactly one effect, of its own kind.
#[test]
fn each_context_method_queues_one_effect() {
    let effects = queue_all_methods();
    assert_eq!(effects.len(), 5);
    assert!(matches!(effects[0], PanelEffect::Run { .. }));
    assert!(matches!(effects[1], PanelEffect::Invoke(_)));
    assert!(matches!(effects[2], PanelEffect::SetSelection(_)));
    assert!(matches!(effects[3], PanelEffect::ToolInput(_)));
    assert!(matches!(effects[4], PanelEffect::CancelTool));
}

/// A click on an enabled entry queues its command, a click on a disabled one queues nothing,
/// and a command no mod registered has no entry.
#[test]
fn a_command_menu_item_invokes_its_command_only_when_enabled() {
    let (mut harness, effects) = context_harness();
    harness.run();
    assert_eq!(
        harness
            .query_all_by_role(egui::accesskit::Role::Button)
            .count(),
        2
    );
    harness.get_by_label("New").click();
    harness.run();
    assert_eq!(
        *effects.borrow(),
        [PanelEffect::Invoke(cmd("seamwright.new"))]
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(effects.borrow().len(), 1);
}

/// An entry is named by its command alone, and reports its shortcut, as the platform shows
/// it, as the node's keyboard shortcut.
#[test]
fn a_command_menu_item_reports_its_shortcut_apart_from_its_name() {
    let (mut harness, _) = context_harness();
    harness.run();
    let entry = harness.get_by_label("New");
    assert_eq!(
        entry.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+N")
    );
}

/// The focus request is true for one read, and the panel focus stays as given.
#[test]
fn the_focus_request_is_taken_once() {
    let session = fresh_session();
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let env = PanelEnv {
        session: &session,
        strings: &strings,
        units: &DisplayUnits::default(),
        navigation: &NavigationMap::default(),
        toggles: &BTreeMap::new(),
        platform: Platform::Linux,
    };
    let panel = PanelId::parse("shell.document").unwrap();
    let focus = PaneFocus {
        focused: true,
        requested: true,
    };
    let mut effects = Vec::new();
    let mut context = PanelContext::new(env, &panel, focus, &mut effects);
    assert_eq!(context.panel(), &panel);
    assert_eq!(context.platform(), Platform::Linux);
    assert!(context.has_panel_focus());
    assert!(context.take_focus_request());
    assert!(!context.take_focus_request());
    assert!(context.has_panel_focus());
}
