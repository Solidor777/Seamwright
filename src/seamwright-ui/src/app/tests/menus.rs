// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the menu bar and the status bar.

use glam::{DVec2, dvec2};
use seamwright_cmd::{Action, CommandId, PanelId};
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::canvas::CanvasSettings;
use crate::fixtures::{Shell, shell_rect};
use crate::menu::MenuEntry;
use crate::shell_mod::{CMD_TOGGLE_PANEL_PREFIX, CMD_USE_LAYOUT};
use crate::{Menu, UiMod, UiRegistrar, UiRegistryError, sections};

/// The eight menus in bar order.
const MENUS: [Menu; 8] = [
    Menu::File,
    Menu::Edit,
    Menu::View,
    Menu::Tools,
    Menu::Piece,
    Menu::Draft,
    Menu::Window,
    Menu::Help,
];

/// A mod of the namespace `placer` that places the pad command `pad.add_note` into the snapping
/// section of the View menu.
struct Placer;

impl UiMod for Placer {
    fn namespace(&self) -> &str {
        "placer"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let id = CommandId::parse("pad.add_note").unwrap();
        registrar.menu_item(sections::SNAP_TARGETS, &id)
    }
}

/// The text of each entry: an item's text, a layout's name, a recent file's text, a note's text
/// and a submenu's label; a separator is `---`.
fn texts(entries: &[MenuEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item { text, .. }
            | MenuEntry::Document { text, .. }
            | MenuEntry::Recent { text, .. }
            | MenuEntry::Note { text } => text.clone(),
            MenuEntry::Layout { name } => name.clone(),
            MenuEntry::Group { label, .. } => label.clone(),
            MenuEntry::Separator => "---".to_owned(),
        })
        .collect()
}

/// The submenu labelled `label` among `entries`, which must hold it.
fn group<'a>(entries: &'a [MenuEntry], label: &str) -> &'a [MenuEntry] {
    entries
        .iter()
        .find_map(|entry| match entry {
            MenuEntry::Group {
                label: found,
                entries,
            } if found == label => Some(entries.as_slice()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no submenu {label}"))
}

/// The ids of the commands that appear as items in `entries`, submenus included.
fn command_items(entries: &[MenuEntry], found: &mut Vec<CommandId>) {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action: Action::Command(id),
                ..
            } => found.push(id.clone()),
            MenuEntry::Group { entries, .. } => command_items(entries, found),
            _ => {}
        }
    }
}

/// Fails the test when `entries` lead or end with a separator or hold two in a row, and does the
/// same for every submenu; fails when a submenu holds a submenu.
fn check_separators(entries: &[MenuEntry], nested: bool) {
    assert!(!matches!(entries.first(), Some(MenuEntry::Separator)));
    assert!(!matches!(entries.last(), Some(MenuEntry::Separator)));
    for pair in entries.windows(2) {
        let both = matches!(pair, [MenuEntry::Separator, MenuEntry::Separator]);
        assert!(!both, "{:?}", texts(entries));
    }
    for entry in entries {
        if let MenuEntry::Group { entries, .. } = entry {
            assert!(!nested, "a submenu holds a submenu");
            check_separators(entries, true);
        }
    }
}

/// The number of objects in the shell's active document.
fn object_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().len()
}

/// Every menu is in the bar, and the file menu lists the document commands.
#[test]
fn the_file_menu_lists_the_document_commands() {
    let mut shell = Shell::start();
    for menu in [
        "File", "Edit", "View", "Tools", "Piece", "Draft", "Window", "Help",
    ] {
        assert!(shell.has(menu), "{menu}");
    }
    shell.click("File");
    for item in ["New", "Open…", "Save", "Save As…", "Close", "Quit"] {
        assert!(shell.has(item), "{item}");
    }
}

/// A click on a menu entry runs the entry's command.
#[test]
fn choosing_a_menu_entry_runs_its_command() {
    let mut shell = Shell::start();
    shell.click("File");
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
}

/// The tools menu lists the tools, then a submenu of each mod's commands that sit in no menu.
#[test]
fn tools_and_unplaced_commands_appear_under_tools() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    assert!(shell.has("Stamp"));
    assert!(shell.has("Fail"));
    shell.click("Add Note");
    assert_eq!(object_count(&shell), 1);
}

/// Internal commands are in no menu.
#[test]
fn internal_commands_are_not_listed() {
    let mut shell = Shell::start();
    shell.click("Tools");
    assert!(!shell.has("Seamwright"));
    assert!(!shell.has("Set property"));
}

/// A click on a tool's entry starts the tool.
#[test]
fn starting_a_tool_from_the_tools_menu_makes_it_active() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    let tool = shell.app().session().active_tool();
    assert_eq!(tool.map(ToString::to_string).as_deref(), Some("pad.stamp"));
}

/// The undo and redo entries name the step, and undo reverts it.
#[test]
fn undo_and_redo_name_the_step_they_revert() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.click("Edit");
    shell.click("Undo Add Note");
    assert_eq!(object_count(&shell), 0);
    shell.click("Edit");
    assert!(shell.has("Redo Add Note"));
}

/// A disabled entry is greyed out, and a click on it does nothing.
#[test]
fn a_disabled_entry_cannot_be_chosen() {
    let mut shell = Shell::start();
    shell.click("Edit");
    assert!(!shell.is_enabled("Undo"));
    shell.click("Undo");
    assert_eq!(shell.status(), "");
}

/// A command that fails says so in the status bar, in the words of its mod.
#[test]
fn a_failed_command_reports_in_the_status_bar() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Fail");
    assert_eq!(shell.status(), "Fail failed: The pad refused this");
    assert!(shell.has("Fail failed: The pad refused this"));
    assert!(!shell.has("Ready"));
}

/// A tool that cannot start says so in the status bar.
#[test]
fn a_tool_that_cannot_start_reports_in_the_status_bar() {
    let mut shell = Shell::start();
    shell.run("seamwright.close", ParamValues::new());
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    assert_eq!(shell.status(), "Stamp failed: no document is active");
}

/// The quit entry asks the window to close.
#[test]
fn quit_asks_the_window_to_close() {
    let mut shell = Shell::start();
    shell.click("File");
    shell.click("Quit");
    assert!(shell.app().should_close());
}

/// The window's own close button is taken as the quit command.
#[test]
fn a_window_close_request_is_taken_as_quit() {
    let mut shell = Shell::start();
    shell.request_close();
    assert!(shell.app().should_close());
}

/// The window menu's entries move the active document one step, wrapping round.
#[test]
fn next_and_previous_document_cycle_the_active_document() {
    let mut shell = Shell::start();
    let first = shell.app().session().active().unwrap();
    shell.run("seamwright.new", ParamValues::new());
    let second = shell.app().session().active().unwrap();
    shell.click("Window");
    shell.click("Next Document");
    assert_eq!(shell.app().session().active(), Some(first));
    shell.click("Window");
    shell.click("Previous Document");
    assert_eq!(shell.app().session().active(), Some(second));
}

/// The status bar names the active document, marks it when modified, and says which of the
/// open documents it is when there are several. With no document it names none.
#[test]
fn the_status_bar_names_the_active_document() {
    let mut shell = Shell::start();
    assert!(shell.has("Untitled"));
    shell.run("pad.add_note", ParamValues::new());
    assert!(shell.has("Untitled (modified)"));
    shell.run("seamwright.new", ParamValues::new());
    assert!(shell.has("Untitled (2 of 2)"));
    shell.click("Window");
    shell.click("Next Document");
    assert!(shell.has("Untitled (modified) (1 of 2)"));
    for _ in 0..2 {
        let discard = seamwright_doc::ParamName::new("discard").unwrap();
        let params = ParamValues::from([(discard, seamwright_doc::Value::Bool(true))]);
        shell.run("seamwright.close", params);
    }
    assert!(!shell.has("Untitled"));
    assert!(shell.has("Ready"));
}

/// The bar holds the eight menus, left to right.
#[test]
fn the_bar_holds_eight_menus_in_order() {
    let shell = Shell::start();
    let titles = [
        "File", "Edit", "View", "Tools", "Piece", "Draft", "Window", "Help",
    ];
    let edges: Vec<f32> = titles
        .iter()
        .map(|title| shell.right_edge_of(title))
        .collect();
    assert!(edges.windows(2).all(|pair| pair[0] < pair[1]), "{edges:?}");
}

/// The clipboard, delete and select-all commands sit one level deep in Edit.
#[test]
fn copy_paste_delete_and_select_all_are_one_level_deep_in_edit() {
    let shell = Shell::start();
    for (id, label) in [
        ("pattern.copy", "Copy"),
        ("pattern.paste", "Paste in Place"),
        ("pattern.mirror_paste", "Mirror Paste"),
        ("seamwright.delete", "Delete"),
        ("pattern.select_all_pieces", "Select All Pieces"),
    ] {
        assert_eq!(shell.menu_path(id), ["Edit", label]);
    }
}

/// Every built-in command and tool has a place: a section, or a list the shell builds.
#[test]
fn every_built_in_command_and_tool_has_a_place() {
    let shell = Shell::start();
    let registry = shell.app().session().registry();
    let ui = shell.app().ui_registry();
    for namespace in ["seamwright", "shell", "canvas", "pattern"] {
        for def in registry
            .commands()
            .filter(|def| def.id.namespace().as_str() == namespace)
        {
            let id = def.id.to_string();
            let listed = id == CMD_USE_LAYOUT || id.starts_with(CMD_TOGGLE_PANEL_PREFIX);
            assert!(def.internal || listed || ui.is_placed(&def.id), "{id}");
        }
        for tool in registry
            .tools()
            .filter(|tool| tool.id.namespace().as_str() == namespace)
        {
            assert!(ui.is_tool_placed(&tool.id), "{}", tool.id);
        }
    }
}

/// Only the test mod leaves commands or tools unplaced, so only it has an automatic submenu.
#[test]
fn only_the_test_mod_has_an_automatic_submenu() {
    let entries = Shell::start().app().menu_entries(Menu::Tools);
    let last = entries
        .iter()
        .rposition(|entry| *entry == MenuEntry::Separator)
        .unwrap();
    let automatic: Vec<String> = texts(&entries[last + 1..]);
    assert_eq!(automatic, ["pad"]);
}

/// No menu or submenu leads or ends with a separator or holds two in a row, and no submenu holds
/// a submenu.
#[test]
fn menus_have_no_stray_separators_and_no_nested_submenus() {
    let shell = Shell::start();
    for menu in MENUS {
        check_separators(&shell.app().menu_entries(menu), false);
    }
}

/// The File menu draws no separator for its sections that hold nothing.
#[test]
fn the_file_menu_draws_no_separator_for_its_empty_sections() {
    let entries = Shell::start().app().menu_entries(Menu::File);
    let expected = [
        "New",
        "Open…",
        "Open Recent",
        "---",
        "Save",
        "Save As…",
        "---",
        "Close",
        "---",
        "Quit",
    ];
    assert_eq!(texts(&entries), expected);
}

/// A command's menu entry reads as its palette entry, except the panel entries, which the menu
/// words without the palette's prefix.
#[test]
fn menu_text_equals_palette_text_for_every_command_but_the_panel_entries() {
    let shell = Shell::start();
    let mut ids = Vec::new();
    for menu in MENUS {
        command_items(&shell.app().menu_entries(menu), &mut ids);
    }
    assert!(!ids.is_empty());
    for id in ids {
        let id = id.to_string();
        if id.starts_with(CMD_TOGGLE_PANEL_PREFIX) {
            continue;
        }
        let path = shell.menu_path(&id);
        assert_eq!(path.last().unwrap(), &shell.palette_label(&id), "{id}");
    }
}

/// A mod's entry in a built-in submenu section follows the built-ins there, and the mod's
/// automatic submenu no longer lists it.
#[test]
fn a_mod_entry_placed_in_a_submenu_section_follows_the_built_ins() {
    let shell = Shell::start_owned(|config| config.with_ui_mod(Box::new(Placer)));
    assert_eq!(
        shell.menu_path("pad.add_note"),
        ["View", "Snapping", "Add Note"]
    );
    let view = shell.app().menu_entries(Menu::View);
    let snapping = group(&view, "Snapping");
    let end = snapping
        .iter()
        .position(|e| *e == MenuEntry::Separator)
        .unwrap();
    let first_section = texts(&snapping[..end]);
    let expected = [
        "Snap to Pattern",
        "Snap to Grid",
        "Snap to Guides",
        "Smart Guides",
        "Snap Moves",
        "Snap Turns",
        "Snap Scaling",
        "Add Note",
    ];
    assert_eq!(first_section, expected);
    let tools = shell.app().menu_entries(Menu::Tools);
    assert!(!texts(group(&tools, "pad")).contains(&"Add Note".to_owned()));
}

/// The use-layout command is reached through the entries of the saved layouts.
#[test]
fn the_saved_layouts_are_the_menu_route_of_use_layout() {
    let mut shell = Shell::start();
    let name = ParamName::new("name").unwrap();
    let params = ParamValues::from([(name, Value::Text("mine".to_owned()))]);
    shell.run("shell.save_layout", params);
    assert_eq!(
        shell.menu_path(CMD_USE_LAYOUT),
        ["Window", "Layouts", "mine"]
    );
}

/// A toggle entry of the menus: its text, the menus to open to reach it and the setting its mark
/// reads.
type ToggleEntry = (
    &'static str,
    &'static [&'static str],
    fn(&CanvasSettings) -> bool,
);

/// Every canvas toggle entry with the menus that hold it and the setting its mark follows.
const TOGGLE_ENTRIES: [ToggleEntry; 13] = [
    ("Pan at Edges While Dragging", &["View"], |s| s.autopan),
    ("Show Grid", &["View", "Show"], |s| s.show_grid),
    ("Grid Follows Zoom", &["View", "Show"], |s| s.grid_auto),
    ("Show Rulers", &["View", "Show"], |s| s.show_rulers),
    ("Show Guides", &["View", "Show"], |s| s.show_guides),
    ("Show Piece Names", &["View", "Show"], |s| s.show_names),
    ("Show Segment Lengths", &["View", "Show"], |s| {
        s.show_lengths
    }),
    (
        "Show Original Outline While Editing",
        &["View", "Show"],
        |s| s.show_reference_outline,
    ),
    ("Snap to Pattern", &["View", "Snapping"], |s| {
        s.snap_geometry
    }),
    ("Snap to Grid", &["View", "Snapping"], |s| s.snap_grid),
    ("Snap to Guides", &["View", "Snapping"], |s| s.snap_guides),
    ("Smart Guides", &["View", "Snapping"], |s| s.smart_guides),
    ("Lasso Selection", &["Tools"], |s| s.lasso),
];

/// Closes every open menu, then clicks each label of `path`.
fn open(shell: &mut Shell, path: &[&str]) {
    shell.close_menus();
    for label in path {
        shell.click(label);
    }
}

/// In a menu with marks, a submenu entry's label starts where the plain entries' labels start.
#[test]
fn a_submenu_entry_lines_up_with_the_plain_entries_of_a_menu_with_marks() {
    let mut shell = Shell::start();
    open(&mut shell, &["Window"]);
    assert_eq!(
        shell.text_left_of("Layouts"),
        shell.text_left_of("Next Document")
    );
}

/// In a menu with no marks, a submenu entry starts where the plain entries start.
#[test]
fn a_submenu_entry_stays_put_in_a_menu_without_marks() {
    let mut shell = Shell::start();
    open(&mut shell, &["File"]);
    let plain = shell.text_left_of("New");
    assert_eq!(shell.text_left_of("Open Recent"), plain);
}

/// The reason of the item with the text `text` among `entries`, submenus included. The outer
/// `Option` says whether the item exists.
fn find_reason(entries: &[MenuEntry], text: &str) -> Option<Option<String>> {
    entries.iter().find_map(|entry| match entry {
        MenuEntry::Item {
            text: found,
            reason,
            ..
        } if found == text => Some(reason.clone()),
        MenuEntry::Group { entries, .. } => find_reason(entries, text),
        _ => None,
    })
}

/// The reason of the item with the text `text` among `entries`, submenus included.
fn reason_of(entries: &[MenuEntry], text: &str) -> Option<String> {
    find_reason(entries, text).flatten()
}

/// Every canvas toggle's mark follows its setting after a click.
#[test]
fn every_canvas_toggle_mark_follows_its_setting_after_a_click() {
    for (label, path, field) in TOGGLE_ENTRIES {
        let mut shell = Shell::start();
        open(&mut shell, path);
        let before = field(&shell.app().canvas_settings());
        assert_eq!(shell.is_checked(label), Some(before), "{label}");
        shell.click(label);
        if !shell.has_in_menu(label) {
            open(&mut shell, path);
        }
        assert_eq!(field(&shell.app().canvas_settings()), !before, "{label}");
        assert_eq!(shell.is_checked(label), Some(!before), "{label}");
    }
}

/// The View menu stays open after a toggle and closes after a command.
#[test]
fn the_view_menu_stays_open_after_a_toggle_and_closes_after_a_command() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Show"]);
    shell.click("Show Grid");
    assert!(shell.has_in_menu("Show Rulers"));
    shell.click("Grid Spacing…");
    assert!(!shell.has_in_menu("Show Rulers"));
    assert!(shell.prompt_open());
}

/// Escape closes a menu held open by a toggle.
#[test]
fn escape_closes_a_held_open_menu() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Show"]);
    shell.click("Show Grid");
    shell.press("Escape");
    assert!(!shell.has_in_menu("Show Rulers"));
}

/// The radio mark follows the mode and the running tool.
#[test]
fn the_radio_mark_follows_the_mode_and_the_running_tool() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools"]);
    shell.click("Edit Points");
    open(&mut shell, &["Tools"]);
    assert_eq!(shell.is_checked("Edit Points"), Some(true));
    assert_eq!(shell.is_checked("Select Pieces"), Some(false));
    shell.click("Polygon Piece");
    open(&mut shell, &["Tools"]);
    assert_eq!(shell.is_checked("Polygon Piece"), Some(true));
    assert_eq!(shell.is_checked("Edit Points"), Some(false));
}

/// Paste takes the radio mark while its tool runs.
#[test]
fn paste_takes_the_radio_mark_while_it_runs() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.select(&[piece]);
    shell.run_command("pattern.copy");
    open(&mut shell, &["Edit"]);
    shell.click("Paste");
    open(&mut shell, &["Edit"]);
    assert_eq!(shell.is_checked("Paste"), Some(true));
}

/// A mod's tool started from its automatic submenu carries the radio mark there.
#[test]
fn a_running_mod_tool_takes_the_radio_mark_in_its_submenu() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools", "pad"]);
    shell.click("Stamp");
    open(&mut shell, &["Tools", "pad"]);
    assert_eq!(shell.is_checked("Stamp"), Some(true));
    assert_eq!(shell.is_checked("Select Pieces"), Some(false));
}

/// The walk toggles' marks follow the walk choices.
#[test]
fn the_walk_toggle_marks_follow_the_walk_choices() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools", "Walk"]);
    assert_eq!(shell.is_checked("Reverse Walk Direction"), Some(false));
    shell.click("Reverse Walk Direction");
    open(&mut shell, &["Tools", "Walk"]);
    assert_eq!(shell.is_checked("Reverse Walk Direction"), Some(true));
}

/// A panel entry reads as the panel's name and follows hide and show.
#[test]
fn panel_entries_are_named_after_their_panels_and_follow_hide_and_show() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Panels"]);
    assert_eq!(shell.is_checked("Notes"), Some(true));
    shell.click("Notes");
    assert_eq!(shell.is_checked("Notes"), Some(false));
    let notes = PanelId::parse("pad.notes").unwrap();
    assert!(!shell.app().visible_panels().contains(&notes));
}

/// A disabled entry carries the reason its command declares.
#[test]
fn a_disabled_entry_carries_its_reason() {
    let shell = Shell::start();
    let edit = shell.app().menu_entries(Menu::Edit);
    assert_eq!(
        reason_of(&edit, "Undo").as_deref(),
        Some("Nothing to undo.")
    );
}

/// With no document open, Save, Save As and Close say so.
#[test]
fn save_save_as_and_close_carry_their_reason_with_no_document_open() {
    let mut shell = Shell::start();
    shell.run("seamwright.close", ParamValues::new());
    let file = shell.app().menu_entries(Menu::File);
    for label in ["Save", "Save As…", "Close"] {
        let reason = reason_of(&file, label);
        assert_eq!(reason.as_deref(), Some("No document is open."), "{label}");
    }
}

/// A disabled command run by its shortcut puts its reason in the status line.
#[test]
fn a_disabled_command_run_by_its_shortcut_reports_its_reason() {
    let mut shell = Shell::start();
    shell.press("Mod+Z");
    assert_eq!(
        shell.status(),
        "Undo is not available now: Nothing to undo."
    );
}

/// The Window menu lists the open documents by number and title, and checks the active one.
#[test]
fn the_window_menu_lists_the_open_documents_and_marks_the_active_one() {
    let mut shell = Shell::start();
    shell.run("seamwright.new", ParamValues::new());
    shell.click("Window");
    assert_eq!(shell.is_checked("1. Untitled"), Some(false));
    assert_eq!(shell.is_checked("2. Untitled"), Some(true));
}

/// A click on a document's entry makes that document the active one.
#[test]
fn choosing_a_document_in_the_window_menu_makes_it_active() {
    let mut shell = Shell::start();
    let first = shell.app().session().active().unwrap();
    shell.run("seamwright.new", ParamValues::new());
    shell.click("Window");
    shell.click("1. Untitled");
    assert_eq!(shell.app().session().active(), Some(first));
}

/// With no document open the Window menu has no document entries.
#[test]
fn with_no_document_open_the_window_menu_lists_none() {
    let mut shell = Shell::start();
    shell.run("seamwright.close", ParamValues::new());
    shell.click("Window");
    assert!(shell.has_in_menu("Next Document"));
    assert!(!shell.has("1. Untitled"));
}

/// After a document closes, the list renumbers and each entry activates the document it names.
#[test]
fn the_document_list_follows_a_closed_document() {
    let mut shell = Shell::start();
    shell.run("seamwright.new", ParamValues::new());
    shell.run("seamwright.new", ParamValues::new());
    let third = shell.app().session().active().unwrap();
    shell.click("Window");
    shell.click("2. Untitled");
    let discard = ParamName::new("discard").unwrap();
    shell.run(
        "seamwright.close",
        ParamValues::from([(discard, Value::Bool(true))]),
    );
    shell.click("Window");
    assert!(shell.has("1. Untitled") && shell.has("2. Untitled") && !shell.has("3. Untitled"));
    shell.click("2. Untitled");
    assert_eq!(shell.app().session().active(), Some(third));
}
