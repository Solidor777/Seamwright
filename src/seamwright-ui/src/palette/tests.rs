// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the command palette: the scoring and ranking of its entries, and the palette
//! driven through the shell.

use seamwright_cmd::PanelId;
use seamwright_doc::{ParamName, ParamValues, Value};

use super::*;
use crate::fixtures::{Shell, value_of};

/// The layout-saving parameters for a layout called `name`.
fn named(name: &str) -> ParamValues {
    let param = ParamName::new("name").unwrap();
    ParamValues::from([(param, Value::Text(name.into()))])
}

/// The number of objects in the shell's active document.
fn object_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().len()
}

#[test]
fn fuzzy_score_prefers_word_starts_and_runs() {
    assert_eq!(fuzzy_score("", "Save"), Some(0));
    assert_eq!(fuzzy_score("save", "Save"), Some(18));
    assert_eq!(fuzzy_score("sa", "Save As…"), Some(10));
    assert_eq!(fuzzy_score("sa", "Reset Layout"), Some(2));
    assert_eq!(fuzzy_score("SL", "Save Layout…"), Some(12));
    assert_eq!(fuzzy_score("s l", "Save Layout…"), Some(12));
    assert_eq!(fuzzy_score("xyz", "Save"), None);
}

#[test]
fn ranking_orders_by_score_and_keeps_input_order_on_ties() {
    let labels = ["Reset Layout", "Save As…", "Save", "Quit"];
    assert_eq!(rank(&labels, "sa"), [1, 2, 0]);
    assert_eq!(
        rank(&["Save As…", "Save Layout…", "Save"], "save"),
        [2, 0, 1]
    );
    assert_eq!(rank(&["B", "A"], ""), [0, 1]);
}

#[test]
fn the_palette_lists_every_listed_command_tool_and_layout() {
    let mut shell = Shell::start();
    shell.run("shell.save_layout", named("Cutting"));
    shell.press("Mod+Shift+P");
    let labels = shell.app().palette_labels().unwrap();
    for expected in [
        "New",
        "Open…",
        "Save",
        "Quit",
        "Command Palette…",
        "Show or Hide Notes",
        "Add Note",
        "Stamp",
        "Layout: Cutting",
    ] {
        assert!(
            labels.iter().any(|l| l == expected),
            "{expected} in {labels:?}"
        );
    }
    assert!(
        !labels
            .iter()
            .any(|l| l == "Set property" || l == "Open recovered copy")
    );
}

#[test]
fn typing_filters_and_enter_runs_the_top_entry() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("add no");
    assert_eq!(shell.app().palette_labels().unwrap()[0], "Add Note");
    shell.press("Enter");
    assert_eq!(object_count(&shell), 1);
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn arrow_keys_move_the_choice_and_escape_closes() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    assert_eq!(shell.app().palette_choice(), Some(0));
    shell.press("Down");
    shell.press("Down");
    shell.press("Up");
    assert_eq!(shell.app().palette_choice(), Some(1));
    shell.press("Escape");
    assert_eq!(shell.app().palette_labels(), None);
    assert_eq!(shell.app().session().documents().count(), 1);
}

#[test]
fn a_disabled_entry_is_shown_and_does_not_run() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("undo");
    assert_eq!(shell.app().palette_labels().unwrap()[0], "Undo");
    shell.press("Enter");
    assert_eq!(
        shell.status(),
        "Undo is not available now: Nothing to undo."
    );
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn the_document_area_context_menu_offers_new_open_and_the_palette() {
    let mut shell = Shell::start();
    shell.secondary_click_document_area();
    for item in ["New", "Open…", "Command Palette…"] {
        assert!(shell.has(item), "{item}");
    }
    shell.click("Command Palette…");
    assert!(shell.app().palette_labels().is_some());
}

#[test]
fn a_click_on_an_entry_runs_it_and_closes_the_palette() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("add note");
    shell.click("Add Note");
    assert_eq!(object_count(&shell), 1);
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn choosing_a_tool_starts_it() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("stamp");
    shell.press("Enter");
    let tool = shell.app().session().active_tool();
    assert_eq!(tool.map(ToString::to_string).as_deref(), Some("pad.stamp"));
}

#[test]
fn choosing_a_layout_makes_it_the_current_one() {
    let mut shell = Shell::start();
    shell.run("shell.save_layout", named("Cutting"));
    shell.press("Mod+Alt+1");
    let properties = PanelId::parse("shell.properties").unwrap();
    assert!(!shell.app().visible_panels().contains(&properties));
    shell.press("Mod+Shift+P");
    shell.type_text("layout: cutting");
    shell.press("Enter");
    assert!(shell.app().visible_panels().contains(&properties));
}

#[test]
fn shortcuts_do_not_run_while_the_palette_is_open_and_focused() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert!(shell.app().palette_labels().is_some());
}

#[test]
fn a_click_outside_closes_the_palette() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    assert!(shell.app().palette_labels().is_some());
    shell.primary_click_document_area();
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn enter_in_a_property_field_after_the_palette_closed_runs_no_entry() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.select_all();
    shell.press("Mod+Shift+P");
    shell.primary_click_document_area();
    assert_eq!(shell.app().palette_labels(), None);
    shell.select_all();
    shell.enter_value("Title", "Hem");
    assert_eq!(shell.app().session().documents().count(), 1);
    let ids = shell.select_all();
    assert_eq!(value_of(&shell, ids[0], "title"), Value::Text("Hem".into()));
}

#[test]
fn shortcuts_run_again_after_the_palette_closed() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.primary_click_document_area();
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
}
