// SPDX-License-Identifier: GPL-3.0-only
//! Tests that every control has an accessible name, that the Tab key reaches every control and
//! keeps the focused one in view, and that every control lies inside the window where a click can
//! hit it.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui_kittest::Harness;
use glam::dvec2;
use seamwright_cmd::{
    CommandDef, CommandId, Key, KeyChord, Mod, Modifiers, PanelId, Registrar, RegistryError,
};
use seamwright_doc::{ParamValues, Value};

use crate::fixtures::{INTERACTIVE, Shell, out_of_reach_under, scratch_dir, unnamed_under};
use crate::{Icon, UiMod, UiRegistrar, UiRegistryError};

/// The window size, in logical pixels, of the small-window runs of the reach tests.
const SMALL_WINDOW: (f32, f32) = (800.0, 600.0);

/// The window size, in logical pixels, of the run in which the properties panel has to scroll.
const SHORT_WINDOW: (f32, f32) = (800.0, 200.0);

/// The number of toolbar buttons a mod adds in the wrapping test; enough to pass 800 logical
/// pixels with the built-in buttons.
const EXTRA_BUTTONS: usize = 30;

/// The preferences pages, as their tabs are labelled.
const PREFERENCE_PAGES: [&str; 5] = ["Appearance", "Language", "Units", "Keyboard", "Navigation"];

/// Opens the preferences window from the Edit menu and shows its page `page`.
fn preferences_page(shell: &mut Shell, page: &str) {
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click(page);
}

/// Opens the menu `menu` and then each submenu of `path` in turn.
fn submenu(shell: &mut Shell, menu: &str, path: &[&str]) {
    shell.click(menu);
    for label in path {
        shell.click(label);
    }
}

/// Adds a note, which modifies the active document.
fn add_note(shell: &mut Shell) {
    shell.run("pad.add_note", ParamValues::new());
}

/// A named surface, the steps that open it on a fresh shell, and the sign that it is open: a
/// check that is false on a fresh shell and true once the steps ran.
type Surface = (&'static str, fn(&mut Shell), fn(&Shell) -> bool);

/// Every surface the shell can show, named, with the steps that open it on a fresh shell and the
/// sign that it opened. Without a sign, steps that silently fail would leave the main window and
/// pass as a surface.
fn surfaces() -> Vec<Surface> {
    vec![
        ("main window", |_| {}, |s| s.has("File")),
        (
            "File menu",
            |s| s.click("File"),
            |s| s.has_in_menu("Save As…"),
        ),
        (
            "Edit menu",
            |s| s.click("Edit"),
            |s| s.has_in_menu("Preferences…"),
        ),
        (
            "View menu",
            |s| s.click("View"),
            |s| s.has_in_menu("Zoom In"),
        ),
        (
            "Tools menu",
            |s| s.click("Tools"),
            |s| s.has_in_menu("Select Pieces"),
        ),
        (
            "Piece menu",
            |s| s.click("Piece"),
            |s| s.has_in_menu("Move…"),
        ),
        (
            "Draft menu",
            |s| s.click("Draft"),
            |s| s.has_in_menu("Add Point…"),
        ),
        (
            "Window menu",
            |s| s.click("Window"),
            |s| s.has_in_menu("Next Document"),
        ),
        (
            "Help menu",
            |s| s.click("Help"),
            |s| s.has_in_menu("Command Palette…"),
        ),
        (
            "View, Panels",
            |s| submenu(s, "View", &["Panels"]),
            |s| s.has_in_menu("Show or Hide Properties"),
        ),
        (
            "View, Show",
            |s| submenu(s, "View", &["Show"]),
            |s| s.has_in_menu("Show Grid"),
        ),
        (
            "View, Snapping",
            |s| submenu(s, "View", &["Snapping"]),
            |s| s.has_in_menu("Snap to Grid"),
        ),
        (
            "Window, Layouts",
            |s| submenu(s, "Window", &["Layouts"]),
            |s| s.has_in_menu("No saved layouts"),
        ),
        (
            "Tools, Walk",
            |s| submenu(s, "Tools", &["Walk"]),
            |s| s.has_in_menu("Walk Forward"),
        ),
        (
            "Tools, pad",
            |s| submenu(s, "Tools", &["pad"]),
            |s| s.has_in_menu("Stamp"),
        ),
        (
            "Piece, New Piece",
            |s| submenu(s, "Piece", &["New Piece"]),
            |s| s.has_in_menu("New Rectangle Piece…"),
        ),
        (
            "Piece, Internal",
            |s| submenu(s, "Piece", &["Internal"]),
            |s| s.has_in_menu("Add Internal Rectangle…"),
        ),
        (
            "Piece, Nudge",
            |s| submenu(s, "Piece", &["Nudge"]),
            |s| s.has_in_menu("Nudge Left"),
        ),
        (
            "Draft, Guides",
            |s| submenu(s, "Draft", &["Guides"]),
            |s| s.has_in_menu("Add Guide…"),
        ),
        (
            "palette",
            |s| s.press("Mod+Shift+P"),
            |s| s.app().palette_labels().is_some(),
        ),
        (
            "Appearance page",
            |s| preferences_page(s, PREFERENCE_PAGES[0]),
            |s| s.has("Follow System"),
        ),
        (
            "Language page",
            |s| preferences_page(s, PREFERENCE_PAGES[1]),
            |s| s.has("English"),
        ),
        (
            "Units page",
            |s| preferences_page(s, PREFERENCE_PAGES[2]),
            |s| s.has("Length"),
        ),
        (
            "Keyboard page",
            |s| preferences_page(s, PREFERENCE_PAGES[3]),
            |s| s.has("Reset All Shortcuts"),
        ),
        (
            "Navigation page",
            |s| preferences_page(s, PREFERENCE_PAGES[4]),
            |s| s.has("Mouse Wheel"),
        ),
        (
            "Save Layout prompt",
            |s| {
                submenu(s, "Window", &["Layouts"]);
                s.click("Save Layout…");
            },
            |s| s.has("Run") && s.has("Name"),
        ),
        (
            "quit dialog",
            |s| {
                add_note(s);
                s.run("shell.quit", ParamValues::new());
            },
            |s| s.app().quit_asked(),
        ),
        (
            "close dialog",
            |s| {
                add_note(s);
                s.press("Mod+W");
            },
            |s| s.app().close_asked(),
        ),
        (
            "property panel",
            |s| {
                add_note(s);
                s.select_all();
            },
            |s| s.has("Width"),
        ),
        (
            "Stamp tool",
            |s| {
                submenu(s, "Tools", &["pad"]);
                s.click("Stamp");
            },
            |s| s.has("Cancel Tool"),
        ),
        (
            "tab context menu",
            |s| s.secondary_click("Notes"),
            |s| s.has_in_menu("Reset Layout"),
        ),
        (
            "pattern canvas context menu",
            |s| {
                let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
                s.run_pattern("pattern.create_rectangle", &size);
                s.canvas_right_click(dvec2(50.0, 50.0));
            },
            |s| s.has_in_menu("Command Palette…"),
        ),
        (
            "recovery dialog",
            |s| {
                let scratch = scratch_dir();
                let mut crashing = Shell::start_quick_at(&scratch);
                add_note(&mut crashing);
                crashing.advance(1.5);
                let root = crashing.crash();
                *s = Shell::start_quick_at(&root).keeping(scratch);
            },
            |s| s.app().recovery_offered(),
        ),
    ]
}

/// Every surface shows its sign after its steps ran, and every interactive node on it has a
/// name. A surface whose steps did nothing fails by name.
#[test]
fn every_control_has_a_name_on_every_surface() {
    let mut failures = Vec::new();
    for (name, open, sign) in surfaces() {
        let mut shell = Shell::start();
        open(&mut shell);
        if !sign(&shell) {
            failures.push(format!("{name}: the surface did not open"));
            continue;
        }
        let unnamed = shell.unnamed_controls();
        if !unnamed.is_empty() {
            failures.push(format!("{name}: {unnamed:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// No surface other than the main window shows its sign on a fresh shell, so a sign that holds
/// proves the steps opened the surface.
#[test]
fn no_sign_holds_before_its_surface_opens() {
    for (name, _open, sign) in surfaces().into_iter().skip(1) {
        assert!(
            !sign(&Shell::start()),
            "{name}: the sign holds on a fresh shell"
        );
    }
}

/// Presses Tab until every interactive control of the main window, with one note selected, has
/// had the keyboard focus, and checks that the controls are inside the window and uncovered and
/// that each focused control is inside the window and uncovered. Controls are told apart by
/// identity, not label.
fn tab_reaches_every_control(shell: &mut Shell) {
    add_note(shell);
    shell.select_all();
    let out_of_reach = shell.controls_out_of_reach();
    assert!(out_of_reach.is_empty(), "out of reach: {out_of_reach:?}");
    let labels = shell.interactive_labels();
    assert!(
        labels.contains("File") && labels.contains("Width"),
        "{labels:?}"
    );
    let expected = shell.interactive_controls();
    let mut reached = BTreeSet::new();
    for _ in 0..(expected.len() * 3) {
        shell.press("Tab");
        if let Some((id, _)) = shell.focused_control() {
            reached.insert(id);
        }
        let hidden = shell.focused_out_of_reach();
        assert!(
            hidden.is_none(),
            "the focused control is not visible: {hidden:?}"
        );
    }
    let missing: Vec<_> = expected
        .iter()
        .filter(|(id, _)| !reached.contains(id))
        .map(|(_, label)| label)
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Tab reaches every control of the main window at the default size.
#[test]
fn tab_reaches_every_control_of_the_main_window() {
    tab_reaches_every_control(&mut Shell::start());
}

/// Tab reaches every control of the main window in a small window, and a click can hit each.
#[test]
fn tab_reaches_every_control_of_the_main_window_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    tab_reaches_every_control(&mut shell);
}

/// Starts the Stamp tool, which adds its option fields and its prompt line to the window.
fn start_stamp(shell: &mut Shell) {
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
}

/// Tab reaches every control of the main window with the Stamp tool running, and a click can
/// hit each.
#[test]
fn tab_reaches_every_control_with_a_tool_running() {
    let mut shell = Shell::start();
    start_stamp(&mut shell);
    tab_reaches_every_control(&mut shell);
}

/// Tab reaches every control of the main window with the Stamp tool running in a small window,
/// and a click can hit each.
#[test]
fn tab_reaches_every_control_with_a_tool_running_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    start_stamp(&mut shell);
    tab_reaches_every_control(&mut shell);
}

/// The Stamp option Count and the Note parameter Count are two controls, so one cannot stand in
/// for the other in the reach check.
#[test]
fn two_controls_named_count_are_tracked_apart() {
    let mut shell = Shell::start();
    start_stamp(&mut shell);
    add_note(&mut shell);
    shell.select_all();
    let counts = shell
        .interactive_controls()
        .into_values()
        .filter(|label| label == "Count")
        .count();
    assert_eq!(counts, 2);
}

/// In a window too short for the properties panel, Tab keeps each focused control inside the
/// window and uncovered, so the panel scrolls the focused field into view.
#[test]
fn tab_keeps_the_focused_control_in_view_in_a_short_window() {
    let mut shell = Shell::start();
    shell.resize(SHORT_WINDOW.0, SHORT_WINDOW.1);
    add_note(&mut shell);
    shell.select_all();
    let expected = shell.interactive_controls().len();
    for _ in 0..(expected * 3) {
        shell.press("Tab");
        let hidden = shell.focused_out_of_reach();
        assert!(
            hidden.is_none(),
            "the focused control is not visible: {hidden:?}"
        );
    }
}

/// The reach check reports the controls behind a dialog's backdrop.
#[test]
fn controls_behind_a_dialog_are_out_of_reach() {
    let mut shell = Shell::start();
    add_note(&mut shell);
    shell.run("shell.quit", ParamValues::new());
    let covered = shell.controls_out_of_reach();
    assert!(
        covered.iter().any(|control| control.contains("`New`")),
        "{covered:?}"
    );
}

/// The reach check reports a control placed past the window's edge and leaves a control inside
/// the window alone.
#[test]
fn a_control_past_the_window_edge_is_out_of_reach() {
    let harness = Harness::builder()
        .with_size(egui::vec2(SMALL_WINDOW.0, SMALL_WINDOW.1))
        .build_ui(|ui| {
            let size = egui::vec2(80.0, 24.0);
            let near = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), size);
            let far = egui::Rect::from_min_size(egui::pos2(SMALL_WINDOW.0 + 100.0, 10.0), size);
            ui.put(near, egui::Button::new("Near"));
            ui.put(far, egui::Button::new("Far"));
            let straddling = egui::pos2(SMALL_WINDOW.0 - 60.0, 50.0);
            ui.put(
                egui::Rect::from_min_size(straddling, size),
                egui::Button::new("Edge"),
            );
        });
    let hidden = out_of_reach_under(&harness.ctx, &harness.root());
    assert_eq!(hidden.len(), 2, "{hidden:?}");
    assert!(
        hidden.iter().any(|control| control.contains("`Far`")),
        "{hidden:?}"
    );
    assert!(
        hidden.iter().any(|control| control.contains("`Edge`")),
        "{hidden:?}"
    );
}

/// The name check reports a control with no name and a control whose only text is an icon glyph,
/// and leaves a named control alone.
#[test]
fn an_unnamed_or_icon_only_control_is_reported() {
    let harness = Harness::builder()
        .with_size(egui::vec2(SMALL_WINDOW.0, SMALL_WINDOW.1))
        .with_accessibility_check(false)
        .with_context_setup(crate::icons::install_fonts)
        .build_ui(|ui| {
            let family = egui::FontFamily::Name(crate::icons::ICON_FAMILY.into());
            let glyph = egui::RichText::new(crate::Icon::NEW.0).family(family);
            ui.add(egui::Button::new(""));
            ui.add(egui::Button::new(glyph));
            ui.add(egui::Button::new("Named"));
        });
    let unnamed = unnamed_under(&harness.root());
    assert_eq!(unnamed.len(), 2, "{unnamed:?}");
}

/// The name check covers the other input roles egui has: a multiline text field and a slider
/// without names are reported.
#[test]
fn an_unnamed_multiline_field_and_slider_are_reported() {
    let mut text = String::new();
    let mut value = 0.5;
    let harness = Harness::builder()
        .with_size(egui::vec2(SMALL_WINDOW.0, SMALL_WINDOW.1))
        .with_accessibility_check(false)
        .build_ui(|ui| {
            ui.add(egui::TextEdit::multiline(&mut text));
            ui.add(egui::Slider::new(&mut value, 0.0..=1.0));
        });
    let unnamed = unnamed_under(&harness.root());
    let found = |role: &str| unnamed.iter().any(|control| control.starts_with(role));
    assert!(
        found("MultilineTextInput") && found("Slider"),
        "{unnamed:?}"
    );
}

/// The roles checked for names and reach include the multiline, slider, colour, link, switch and
/// splitter input roles.
#[test]
fn the_interactive_roles_include_the_mod_input_roles() {
    use egui::accesskit::Role;
    let input = [
        Role::MultilineTextInput,
        Role::Slider,
        Role::ColorWell,
        Role::Link,
        Role::Switch,
        Role::Splitter,
    ];
    for role in input {
        assert!(INTERACTIVE.contains(&role), "{role:?}");
    }
}

/// Shift+Tab moves the keyboard focus back to the control Tab left.
#[test]
fn shift_tab_moves_the_focus_back() {
    let mut shell = Shell::start();
    shell.press("Tab");
    let first = shell.focused_control();
    shell.press("Tab");
    shell.press("Shift+Tab");
    assert!(first.is_some());
    assert_eq!(shell.focused_control(), first);
}

/// The panel focus command moves the keyboard focus into the panel.
#[test]
fn focus_next_panel_moves_keyboard_focus_into_the_panel() {
    let mut shell = Shell::start();
    add_note(&mut shell);
    shell.select_all();
    let sixth = KeyChord::new(Key::Function(6), Modifiers::default()).unwrap();
    let next = sixth.to_string();
    let properties = PanelId::parse("shell.properties").unwrap();
    for _ in 0..3 {
        shell.press(&next);
        if shell.app().focused_panel() == Some(properties.clone()) {
            break;
        }
    }
    assert_eq!(shell.app().focused_panel(), Some(properties));
    assert_eq!(shell.focused_label().as_deref(), Some("Width"));
}

/// The id of toolbar slot `n`.
fn slot(n: usize) -> CommandId {
    CommandId::parse(&format!("bar.slot_{n:02}")).unwrap()
}

/// A mod of many commands; each records its number in `last` when it runs.
struct BarMod {
    /// The number plus one of the command that ran last, or 0 when none ran.
    last: Arc<AtomicUsize>,
}

impl Mod for BarMod {
    fn namespace(&self) -> &str {
        "bar"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        for n in 0..EXTRA_BUTTONS {
            let last = Arc::clone(&self.last);
            let label = format!("Slot {n:02}");
            registrar.command(CommandDef::new(
                slot(n),
                &label,
                move |_context, _params| {
                    last.store(n + 1, Ordering::Relaxed);
                    Ok(())
                },
            ))?;
        }
        Ok(())
    }
}

/// The interface mod that puts a toolbar button on each command of `BarMod`.
struct BarUi;

impl UiMod for BarUi {
    fn namespace(&self) -> &str {
        "bar"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        for n in 0..EXTRA_BUTTONS {
            registrar.toolbar_item(&slot(n), Icon::NEW)?;
        }
        Ok(())
    }
}

/// With a mod that adds enough toolbar buttons to pass the window's width, the buttons wrap onto
/// further rows: every button is inside the window, and a click at the last one runs its command.
#[test]
fn toolbar_buttons_wrap_instead_of_clipping() {
    let last = Arc::new(AtomicUsize::new(0));
    let mod_last = Arc::clone(&last);
    let mut shell = Shell::start_owned(|config| {
        let bar = BarMod { last: mod_last };
        config.with_mod(Box::new(bar)).with_ui_mod(Box::new(BarUi))
    });
    shell.resize(SMALL_WINDOW.0, SMALL_WINDOW.1);
    let hidden = shell.controls_out_of_reach();
    assert!(hidden.is_empty(), "{hidden:?}");
    shell.click(&format!("Slot {:02}", EXTRA_BUTTONS - 1));
    assert_eq!(last.load(Ordering::Relaxed), EXTRA_BUTTONS);
}
