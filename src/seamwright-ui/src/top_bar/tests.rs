// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the top bars: each item kind registered by a mod, drawn in a panel's pane.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use seamwright_cmd::{
    CheckKind, CommandDef, CommandId, DockSide, Mod, PanelContent, PanelDef, PanelId, Registrar,
    RegistryError, Session,
};
use seamwright_doc::{
    ParamDef, ParamName, ParamSchema, ParamType, ParamValues, QualifiedName, Unit, Value,
};

use super::*;
use crate::fixtures::Shell;
use crate::{Icon, PanelContext, PanelView, UiMod, UiRegistrar, UiRegistryError};

/// A view that fills its pane below the bar with one area, so a test can read where the pane is.
struct PaneView;

impl PanelView for PaneView {
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut PanelContext<'_>) {
        let area = ui.allocate_response(ui.available_size(), egui::Sense::click());
        area.accessible_name(PANE_AREA);
    }
}

/// How many dropdowns the wide end group holds; together they are wider than `SMALL_WINDOW`.
const WIDE_DROPDOWNS: usize = 20;

/// The first centre panel of the test mod; the bars of most tests sit on it.
const FIRST: &str = "bartest.first";

/// The second centre panel of the test mod.
const SECOND: &str = "bartest.second";

/// The label of the full-width area the test views draw below their bar.
const PANE_AREA: &str = "Bar pane area";

/// The window size, in logical pixels, of the small-window run.
const SMALL_WINDOW: (f32, f32) = (800.0, 600.0);

/// What the commands of the test mod record, and what its dropdowns read.
#[derive(Default)]
struct Probe {
    /// How many times the button command ran.
    button_runs: AtomicUsize,
    /// Whether the toggle's check is on.
    toggle_on: AtomicBool,
    /// The chosen mode: 0 is Alpha, 1 is Beta.
    mode: AtomicUsize,
    /// How many extra entries the built dropdown lists.
    extra_entries: AtomicUsize,
    /// The slot of each run of the pick command.
    picked: Mutex<Vec<i64>>,
    /// How many times the locked command ran.
    locked_runs: AtomicUsize,
    /// Whether the locked command is enabled.
    unlocked: AtomicBool,
    /// The width in millimetres of each run of the width command.
    widths: Mutex<Vec<f64>>,
}

/// The command `bartest.<name>`.
fn command(name: &str) -> CommandId {
    CommandId::parse(&format!("bartest.{name}")).unwrap()
}

/// The parameter schema of one parameter `name` of type `ty`.
fn one_param(name: &str, ty: ParamType) -> ParamSchema {
    let def = ParamDef {
        name: ParamName::new(name).unwrap(),
        label: name.to_owned(),
        tip: String::new(),
        ty,
        default: None,
    };
    ParamSchema::new(vec![def]).unwrap().grouped_as_options()
}

/// The engine mod whose commands the bars run.
struct BarMod {
    /// What the commands record.
    probe: Arc<Probe>,
}

impl Mod for BarMod {
    fn namespace(&self) -> &str {
        "bartest"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        for (id, label) in [(FIRST, "Bar First"), (SECOND, "Bar Second")] {
            registrar.panel(PanelDef {
                id: PanelId::parse(id).unwrap(),
                label: label.to_owned(),
                tip: String::new(),
                default_dock: DockSide::Center,
                build: Arc::new(|_| PanelContent { items: Vec::new() }),
            })?;
        }
        let probe = &self.probe;
        let p = Arc::clone(probe);
        registrar.command(CommandDef::new(
            command("button"),
            "Bar Button",
            move |_, _| {
                p.button_runs.fetch_add(1, Ordering::Relaxed);
                Ok(())
            },
        ))?;
        let (run, check) = (Arc::clone(probe), Arc::clone(probe));
        let toggle = CommandDef::new(command("toggle"), "Bar Toggle", move |_, _| {
            run.toggle_on.fetch_xor(true, Ordering::Relaxed);
            Ok(())
        });
        registrar.command(toggle.with_checked(CheckKind::Toggle, move |_| {
            check.toggle_on.load(Ordering::Relaxed)
        }))?;
        for (id, label, mode) in [("alpha", "Alpha", 0), ("beta", "Beta", 1)] {
            let (run, check) = (Arc::clone(probe), Arc::clone(probe));
            let choice = CommandDef::new(command(id), label, move |_, _| {
                run.mode.store(mode, Ordering::Relaxed);
                Ok(())
            });
            registrar.command(choice.with_checked(CheckKind::Choice, move |_| {
                check.mode.load(Ordering::Relaxed) == mode
            }))?;
        }
        let p = Arc::clone(probe);
        let slot = ParamName::new("slot").unwrap();
        let pick = CommandDef::new(command("pick"), "Pick", move |_, params| {
            if let Some(Value::Int(slot)) = params.get(&slot) {
                p.picked.lock().unwrap().push(*slot);
            }
            Ok(())
        });
        let ty = ParamType::Int { min: 0, max: 1000 };
        registrar.command(pick.with_params(one_param("slot", ty)))?;
        let (run, enabled) = (Arc::clone(probe), Arc::clone(probe));
        let locked = CommandDef::new(command("locked"), "Locked", move |_, _| {
            run.locked_runs.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });
        registrar
            .command(locked.with_enabled(move |_| enabled.unlocked.load(Ordering::Relaxed)))?;
        let gone = CommandDef::new(command("gone"), "Gone", |_, _| Ok(()));
        registrar.command(
            gone.with_checked(CheckKind::Choice, |_| false)
                .with_enabled(|_| false),
        )?;
        let p = Arc::clone(probe);
        let width = ParamName::new("width").unwrap();
        let set_width = CommandDef::new(command("width"), "Bar Width", move |_, params| {
            if let Some(Value::Number { value, .. }) = params.get(&width) {
                p.widths.lock().unwrap().push(*value);
            }
            Ok(())
        });
        let ty = ParamType::Number {
            unit: Unit::Millimetre,
            min: 0.0,
            max: 1000.0,
        };
        let start = |_: &Session, _: &seamwright_cmd::InterfaceSettings| {
            ParamValues::from([(ParamName::new("width").unwrap(), Value::mm(25.0))])
        };
        registrar.command(
            set_width
                .with_params(one_param("width", ty))
                .with_start(start),
        )
    }
}

/// The test panels the bars sit on.
#[derive(Clone, Copy)]
enum Panes {
    /// The first panel's start group and the second panel's end group.
    Both,
    /// The first panel's start group only.
    First,
    /// The first panel's start group and one end button.
    Mixed,
    /// The first panel's start button and an end group of dropdowns wider than the small window.
    Wide,
}

/// The interface mod that puts one item of each kind on the bars.
struct BarUi {
    /// What the dropdowns read.
    probe: Arc<Probe>,
    /// Which panels get a bar.
    panes: Panes,
}

impl BarUi {
    /// Puts one item of each kind in `group` of the bar of `panel`.
    fn bar(
        &self,
        registrar: &mut UiRegistrar<'_>,
        panel: &str,
        group: BarGroup,
    ) -> Result<(), UiRegistryError> {
        let panel = PanelId::parse(panel).unwrap();
        registrar.bar_button(&panel, group, &command("button"), Icon::NEW)?;
        registrar.bar_toggle(&panel, group, &command("toggle"), Icon::NEW)?;
        let fixed = BarEntries::Fixed(vec![command("alpha"), command("beta")]);
        let mode = QualifiedName::parse("bartest.mode").unwrap();
        registrar.bar_dropdown(&panel, group, &mode, "Mode", fixed)?;
        let probe = Arc::clone(&self.probe);
        let built: BarEntriesFn = Arc::new(move |_session| {
            let run = |slot: i64, label: &str| BarEntry::Run {
                command: command("pick"),
                params: ParamValues::from([(ParamName::new("slot").unwrap(), Value::Int(slot))]),
                label: Some(label.to_owned()),
            };
            let mut entries = vec![run(7, "Seven"), BarEntry::Separator];
            entries.push(BarEntry::Run {
                command: command("locked"),
                params: ParamValues::new(),
                label: None,
            });
            entries.push(BarEntry::Invoke {
                command: command("pick"),
                label: Some("Ask".to_owned()),
            });
            for n in 0..probe.extra_entries.load(Ordering::Relaxed) {
                entries.push(run(100 + n as i64, &format!("Extra {n}")));
            }
            entries
        });
        let list = QualifiedName::parse("bartest.list").unwrap();
        registrar.bar_dropdown(&panel, group, &list, "List", BarEntries::Built(built))?;
        let off = QualifiedName::parse("bartest.off").unwrap();
        let none = BarEntries::Fixed(vec![command("gone")]);
        registrar.bar_dropdown(&panel, group, &off, "Off", none)?;
        registrar.bar_number(&panel, group, &command("width"))
    }
}

impl UiMod for BarUi {
    fn namespace(&self) -> &str {
        "bartest"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        if matches!(self.panes, Panes::Wide) {
            let panel = PanelId::parse(FIRST).unwrap();
            registrar.bar_button(&panel, BarGroup::Start, &command("button"), Icon::NEW)?;
            for n in 0..WIDE_DROPDOWNS {
                let name = QualifiedName::parse(&format!("bartest.wide{n}")).unwrap();
                let fixed = BarEntries::Fixed(vec![command("alpha"), command("beta")]);
                registrar.bar_dropdown(
                    &panel,
                    BarGroup::End,
                    &name,
                    &format!("Wide {n}"),
                    fixed,
                )?;
            }
        } else if matches!(self.panes, Panes::Mixed) {
            let panel = PanelId::parse(FIRST).unwrap();
            registrar.bar_button(&panel, BarGroup::Start, &command("button"), Icon::NEW)?;
            registrar.bar_button(&panel, BarGroup::End, &command("beta"), Icon::NEW)?;
        } else {
            self.bar(registrar, FIRST, BarGroup::Start)?;
        }
        if matches!(self.panes, Panes::Both) {
            self.bar(registrar, SECOND, BarGroup::End)?;
        }
        for id in [FIRST, SECOND] {
            let panel = PanelId::parse(id).unwrap();
            registrar.panel_view(&panel, Arc::new(|| Box::new(PaneView)))?;
        }
        Ok(())
    }
}

/// A shell whose bars hold the test mod's items on `panes`, and the probe the commands record in.
fn shell_with_bars(panes: Panes) -> (Shell, Arc<Probe>) {
    let probe = Arc::new(Probe::default());
    let (engine, ui) = (Arc::clone(&probe), Arc::clone(&probe));
    let shell = Shell::start_owned(|config| {
        config
            .with_mod(Box::new(BarMod { probe: engine }))
            .with_ui_mod(Box::new(BarUi { probe: ui, panes }))
    });
    (shell, probe)
}

/// A shell whose first panel shows the bar of `Panes::First`.
fn shell_in_first_panel() -> (Shell, Arc<Probe>) {
    let (mut shell, probe) = shell_with_bars(Panes::First);
    shell.show_panel(FIRST);
    (shell, probe)
}

/// The labels of the six items of one bar.
const ITEMS: [&str; 6] = [
    "Bar Button",
    "Bar Toggle",
    "Mode",
    "List",
    "Off",
    "Bar Width",
];

/// Every item is in the first panel's pane and in the second panel's pane. The two share the centre
/// tab group, so each is shown in turn.
#[test]
fn a_mod_adds_an_item_to_each_bar() {
    let (mut shell, _) = shell_with_bars(Panes::Both);
    for panel in [FIRST, SECOND] {
        shell.show_panel(panel);
        for label in ITEMS {
            assert!(shell.has(label), "{label} in {panel}");
        }
    }
}

/// A click on a bar button runs its command once.
#[test]
fn a_bar_button_runs_its_command() {
    let (mut shell, probe) = shell_in_first_panel();
    shell.click("Bar Button");
    assert_eq!(probe.button_runs.load(Ordering::Relaxed), 1);
}

/// A toggle is drawn pressed exactly while its check is on.
#[test]
fn a_bar_toggle_draws_pressed_while_its_check_is_on() {
    let (mut shell, probe) = shell_in_first_panel();
    assert!(!shell.is_selected("Bar Toggle"));
    shell.click("Bar Toggle");
    assert!(probe.toggle_on.load(Ordering::Relaxed));
    assert!(shell.is_selected("Bar Toggle"));
}

/// A fixed dropdown shows the entry whose check is on, and picking another entry runs it and
/// changes what the dropdown shows.
#[test]
fn a_fixed_dropdown_shows_the_checked_entry_and_runs_a_picked_entry() {
    let (mut shell, probe) = shell_in_first_panel();
    assert_eq!(shell.control_value("Mode").as_deref(), Some("Alpha"));
    shell.click("Mode");
    shell.click("Beta");
    assert_eq!(probe.mode.load(Ordering::Relaxed), 1);
    assert_eq!(shell.control_value("Mode").as_deref(), Some("Beta"));
}

/// A built dropdown calls its function each time it opens, so a later open lists a new entry.
#[test]
fn a_built_dropdown_lists_its_entries_each_time_it_opens() {
    let (mut shell, probe) = shell_in_first_panel();
    shell.click("List");
    assert!(shell.has("Seven"));
    assert!(!shell.has("Extra 0"));
    shell.click("List");
    assert!(!shell.has("Seven"), "menu not closed");
    probe.extra_entries.store(1, Ordering::Relaxed);
    shell.click("List");
    assert!(shell.has("Seven"), "menu not open");
    assert!(shell.has("Extra 0"));
}

/// A built entry runs its command with the parameters the entry holds.
#[test]
fn a_built_dropdown_entry_runs_its_command_with_its_parameters() {
    let (mut shell, probe) = shell_in_first_panel();
    shell.click("List");
    shell.click("Seven");
    assert_eq!(*probe.picked.lock().unwrap(), [7]);
}

/// An entry that names a command without parameters runs the way a menu entry does: the prompt
/// opens for the parameter it lacks, and the command runs once the prompt is answered.
#[test]
fn an_invoke_entry_opens_the_prompt_for_a_missing_parameter() {
    let (mut shell, probe) = shell_in_first_panel();
    shell.click("List");
    shell.click("Ask");
    assert!(shell.prompt_open());
    assert!(probe.picked.lock().unwrap().is_empty());
    shell.answer_prompt(&[("slot", "42")]);
    assert_eq!(*probe.picked.lock().unwrap(), [42]);
}

/// An entry whose command is disabled is drawn disabled and does not run; once the command is
/// enabled the same entry runs it.
#[test]
fn a_disabled_dropdown_entry_does_not_run() {
    let (mut shell, probe) = shell_in_first_panel();
    shell.click("List");
    assert!(!shell.is_enabled("Locked"));
    shell.click("Locked");
    assert_eq!(probe.locked_runs.load(Ordering::Relaxed), 0);
    shell.close_menus();
    probe.unlocked.store(true, Ordering::Relaxed);
    shell.click("List");
    assert!(shell.is_enabled("Locked"));
    shell.click("Locked");
    assert_eq!(probe.locked_runs.load(Ordering::Relaxed), 1);
}

/// A dropdown with no enabled entry draws its button disabled; one with an enabled entry does not.
#[test]
fn a_dropdown_whose_entries_are_all_disabled_is_disabled() {
    let (shell, _) = shell_in_first_panel();
    assert!(!shell.is_enabled("Off"));
    assert!(shell.is_enabled("Mode"));
}

/// The number field shows the value the start function gives, and a typed sum, committed with
/// Enter, runs the command with the result in millimetres.
#[test]
fn a_number_field_shows_the_current_value_and_runs_on_commit() {
    let (mut shell, probe) = shell_in_first_panel();
    assert_eq!(shell.field_number("Bar Width"), Some(25.0));
    shell.enter_value("Bar Width", "10+5");
    assert_eq!(*probe.widths.lock().unwrap(), [15.0]);
}

/// A number field of a length has the length unit list beside it.
#[test]
fn a_number_field_for_a_length_has_a_unit_list() {
    let (shell, _) = shell_in_first_panel();
    assert!(shell.has("Bar Width units"));
    let (field, list) = (shell.rect_of("Bar Width"), shell.rect_of("Bar Width units"));
    assert!((field.center().y - list.center().y).abs() < field.height());
    assert!(field.max.x <= list.min.x);
}

/// The view of a pane starts below every bar control.
#[test]
fn the_bar_takes_room_above_the_view() {
    let (shell, _) = shell_in_first_panel();
    let top = shell.top_of(PANE_AREA);
    for label in ITEMS {
        assert!(shell.rect_of(label).max.y <= top, "{label}");
    }
}

/// In a small window every bar control can be hit by a click.
#[test]
fn bar_controls_stay_in_reach_in_a_small_window() {
    let (mut shell, _) = shell_with_bars(Panes::Both);
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    for panel in [FIRST, SECOND] {
        shell.show_panel(panel);
        let hidden = shell.controls_out_of_reach();
        assert!(hidden.is_empty(), "{panel}: {hidden:?}");
    }
}

/// How far, in points, the end group's right edge may sit from the right edge of the pane.
const EDGE_SLACK: f32 = 16.0;

/// In a window wide enough for one row, the end group of a bar with both groups ends at the right
/// edge of the pane, on the row of the start group.
#[test]
fn the_end_group_sits_at_the_right_edge_on_the_row_of_the_start_group() {
    let (mut shell, _) = shell_with_bars(Panes::Mixed);
    shell.show_panel(FIRST);
    shell.step();
    shell.step();
    shell.step();
    let pane_right = shell.right_edge_of(PANE_AREA);
    let (start, end) = (shell.rect_of("Bar Button"), shell.rect_of("Beta"));
    assert!(
        pane_right - end.max.x <= EDGE_SLACK,
        "end {end:?} in pane {pane_right}"
    );
    assert!(
        (start.center().y - end.center().y).abs() < start.height(),
        "rows {start:?} {end:?}"
    );
}

/// A bar with only an end group ends at the right edge of the pane, on its first row.
#[test]
fn an_end_only_bar_sits_at_the_right_edge_on_its_first_row() {
    let (mut shell, _) = shell_with_bars(Panes::Both);
    shell.show_panel(SECOND);
    shell.step();
    let pane_right = shell.right_edge_of(PANE_AREA);
    let (first, last) = (
        shell.rect_of("Bar Button"),
        shell.rect_of("Bar Width units"),
    );
    assert!(
        pane_right - last.max.x <= EDGE_SLACK,
        "last {last:?} in pane {pane_right}"
    );
    assert!(
        (first.center().y - last.center().y).abs() < first.height(),
        "rows {first:?} {last:?}"
    );
}

/// An end group wider than the window settles (the frames run until idle) and wraps whole controls
/// onto further rows, so every control is in reach.
#[test]
fn an_end_group_wider_than_the_window_settles_and_stays_in_reach() {
    let (mut shell, _) = shell_with_bars(Panes::Wide);
    shell.show_panel(FIRST);
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    let hidden = shell.controls_out_of_reach();
    assert!(hidden.is_empty(), "{hidden:?}");
    for n in 0..WIDE_DROPDOWNS {
        let rect = shell.rect_of(&format!("Wide {n}"));
        assert!(
            rect.height() < 2.0 * rect.width().min(30.0),
            "Wide {n} squeezed: {rect:?}"
        );
    }
}
