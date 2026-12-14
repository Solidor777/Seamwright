// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the panel context: what each request queues, and what a menu entry does.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use seamwright_cmd::Registry;
use seamwright_cmd::builtin::builtin_mods;

use super::*;
use crate::fixtures::Shell;
use crate::{PanelView, UiMod, UiRegistrar, UiRegistryError, builtin_tables};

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
        overrides: &UnitOverrides::default(),
        navigation: &NavigationMap::default(),
        toggles: &BTreeMap::new(),
        platform: Platform::Windows,
        gpu_available: false,
        keys_blocked: false,
        interface: &InterfaceSettings::new(1.0),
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
        context.start_tool(ToolId::parse("pad.trace").unwrap());
    });
    effects
}

/// Each requesting method queues exactly one effect, of its own kind.
#[test]
fn each_context_method_queues_one_effect() {
    let effects = queue_all_methods();
    assert_eq!(effects.len(), 6);
    assert!(matches!(effects[0], PanelEffect::Run { .. }));
    assert!(matches!(effects[1], PanelEffect::Invoke(_)));
    assert!(matches!(effects[2], PanelEffect::SetSelection(_)));
    assert!(matches!(effects[3], PanelEffect::ToolInput(_)));
    assert!(matches!(effects[4], PanelEffect::CancelTool));
    assert_eq!(
        effects[5],
        PanelEffect::StartTool(ToolId::parse("pad.trace").unwrap())
    );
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
        overrides: &UnitOverrides::default(),
        navigation: &NavigationMap::default(),
        toggles: &BTreeMap::new(),
        platform: Platform::Linux,
        gpu_available: false,
        keys_blocked: false,
        interface: &InterfaceSettings::new(1.0),
    };
    let panel = PanelId::parse("shell.document").unwrap();
    let focus = PaneFocus {
        focused: true,
        requested: true,
        frame: false,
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

/// A view of the notes panel that records what the context says about the GPU and, when asked,
/// starts a tool on its first frame.
struct Probe {
    /// Where the view writes what it saw.
    seen: Arc<Mutex<Option<bool>>>,
    /// The tool to start once, if any.
    start: Option<ToolId>,
}

impl PanelView for Probe {
    fn ui(&mut self, _ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        *self.seen.lock().unwrap() = Some(cx.gpu_available());
        if let Some(tool) = self.start.take() {
            cx.start_tool(tool);
        }
    }
}

/// The interface mod that gives the notes panel of the pad mod a `Probe` view.
struct ProbeUi {
    /// Where the view writes what it saw.
    seen: Arc<Mutex<Option<bool>>>,
    /// The tool the view starts, if any.
    start: Option<ToolId>,
}

impl UiMod for ProbeUi {
    fn namespace(&self) -> &str {
        "pad"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let seen = Arc::clone(&self.seen);
        let start = self.start.clone();
        let make = move || -> Box<dyn PanelView> {
            Box::new(Probe {
                seen: Arc::clone(&seen),
                start: start.clone(),
            })
        };
        registrar.panel_view(&PanelId::parse("pad.notes").unwrap(), Arc::new(make))
    }
}

/// A shell with a `Probe` view on the notes panel, whose tab is brought to the front of the left
/// panels.
fn shell_with_probe(start: Option<ToolId>) -> (Shell, Arc<Mutex<Option<bool>>>) {
    let seen = Arc::new(Mutex::new(None));
    let ui = ProbeUi {
        seen: Arc::clone(&seen),
        start,
    };
    let mut shell = Shell::start_owned(|config| config.with_ui_mod(Box::new(ui)));
    shell.click("Notes");
    (shell, seen)
}

/// A shell with no GPU shows panels that GPU drawing is off.
#[test]
fn panels_see_no_gpu_in_headless_runs() {
    let (_shell, seen) = shell_with_probe(None);
    assert_eq!(*seen.lock().unwrap(), Some(false));
}

/// A tool a view asks for starts after the frame.
#[test]
fn start_tool_starts_the_tool_after_the_frame() {
    let tool = ToolId::parse("pad.trace").unwrap();
    let (shell, _seen) = shell_with_probe(Some(tool.clone()));
    assert_eq!(shell.app().session().active_tool(), Some(&tool));
}

/// In a window too small for its rows, the transform panel, the object list and a panel drawn from
/// its content alone scroll to their last control.
#[test]
fn every_panel_of_rows_scrolls_to_its_last_control() {
    for (panel, last, height, cones) in [
        ("canvas.transform", "Keep ratio", 220.0, 0),
        ("pad.notes", "Add Pin", 180.0, 0),
        ("scene.objects", "Cone 20", 220.0, 20),
    ] {
        let mut shell = Shell::start();
        for _ in 0..cones {
            shell.run_command("scene.add_cone");
        }
        shell.show_panel(panel);
        shell.resize(420.0, height);
        let area = shell
            .app()
            .dock()
            .panel_rect(&PanelId::parse(panel).unwrap())
            .unwrap();
        let before = shell.rect_of(last);
        assert!(
            !area.contains_rect(before),
            "{panel}: {before:?} in {area:?}"
        );
        shell.send(egui::Event::PointerMoved(area.center()));
        shell.send(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-1000.0, -1000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        let after = shell.rect_of(last);
        assert!(
            after.max.y <= area.max.y && after.max.x <= area.max.x,
            "{panel}: {after:?} in {area:?}"
        );
    }
}
