// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the docked panels: the view menu, tab menus, named layouts, the layouts file and
//! the panel focus.

use seamwright_cmd::PanelId;
use seamwright_doc::{ParamName, ParamValues, Value};

use crate::dock::LAYOUTS_FILE;
use crate::fixtures::Shell;
use crate::shell_mod::toggle_panel_command;

/// The id text of the command that shows or hides the panel `panel`.
fn toggle_of(panel: &str) -> String {
    toggle_panel_command(&PanelId::parse(panel).unwrap()).to_string()
}

/// The parameters of a layout command for the layout `name`.
fn named(name: &str) -> ParamValues {
    ParamValues::from([(ParamName::new("name").unwrap(), Value::Text(name.into()))])
}

/// Whether the notes panel of the shell is shown.
fn notes_shown(shell: &Shell) -> bool {
    let notes = PanelId::parse("pad.notes").unwrap();
    shell.app().visible_panels().contains(&notes)
}

/// The window menu holds the layouts submenu and the panel focus command, the layouts submenu
/// holds the layout commands but not the command that picks a layout, and the panels submenu of
/// the view menu lists the show-or-hide command of each side panel.
#[test]
fn the_menus_list_panels_layouts_and_layout_commands() {
    let mut shell = Shell::start();
    shell.click("Window");
    for item in ["Layouts", "Focus Next Panel"] {
        assert!(shell.has(item), "{item}");
    }
    shell.click("Layouts");
    assert!(shell.has("Save Layout…"));
    assert!(shell.has("Reset Layout"));
    assert!(!shell.has("Use Layout…"));
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Panels");
    assert!(shell.has_in_menu("Notes"));
    assert!(shell.has_in_menu("Properties"));
}

/// With no saved layout the layouts submenu says so, in an entry that cannot be chosen.
#[test]
fn the_layouts_menu_says_when_there_are_none() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    assert!(!shell.is_enabled("No saved layouts"));
}

/// A secondary click on a tab opens a menu whose first entry hides the tab's panel.
#[test]
fn hiding_a_panel_from_its_tab_menu_runs_its_toggle() {
    let mut shell = Shell::start();
    shell.secondary_click("Notes");
    assert!(shell.has("Reset Layout"));
    shell.click("Show or Hide Notes");
    assert!(!notes_shown(&shell));
}

/// The 3D view opens in the tab group of the pattern canvas.
#[test]
fn the_3d_view_opens_as_a_tab_beside_the_canvas() {
    let shell = Shell::start();
    let panel = |id: &str| PanelId::parse(id).unwrap();
    assert!(
        shell
            .app()
            .dock
            .same_tab_group(&panel("view3d.main"), &panel("canvas.pattern"))
    );
}

/// The tab menu of a centre panel offers the reset command and no show-or-hide command.
#[test]
fn the_tab_menu_of_a_centre_panel_has_no_toggle() {
    let mut shell = Shell::start();
    shell.secondary_click("Pattern");
    assert!(shell.has("Reset Layout"));
    assert!(!shell.has("Show or Hide Pattern"));
    shell.click("Reset Layout");
    assert_eq!(shell.status(), "");
}

/// A saved layout is listed in the layouts submenu, and choosing it applies it.
#[test]
fn a_saved_layout_is_offered_in_the_layouts_menu_and_applies() {
    let mut shell = Shell::start();
    shell.run(&toggle_of("pad.notes"), ParamValues::new());
    shell.run("shell.save_layout", named("Cutting"));
    assert!(shell.status().contains("Cutting"));
    shell.run("shell.reset_layout", ParamValues::new());
    assert!(notes_shown(&shell));
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Cutting");
    assert!(!notes_shown(&shell));
}

/// Asking for a layout that was never saved says so in the status bar and changes nothing.
#[test]
fn an_unknown_layout_is_reported() {
    let mut shell = Shell::start();
    shell.run("shell.use_layout", named("Ghost"));
    assert_eq!(shell.status(), "No layout named Ghost");
    assert!(notes_shown(&shell));
}

/// Quitting writes the layout, and the next start reads it.
#[test]
fn the_layout_survives_a_restart() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    shell.run(&toggle_of("pad.notes"), ParamValues::new());
    shell.click("File");
    shell.click("Quit");
    let shell = Shell::start_at(&root, |c| c);
    assert!(!notes_shown(&shell));
    assert_eq!(shell.status(), "");
}

/// A unit picked for a property is kept by the layout across a restart.
#[test]
fn unit_overrides_survive_a_restart() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    shell.run("scene.add_cone", ParamValues::new());
    shell.select_all();
    let height_mm = shell.field_number("Height").unwrap();
    shell.choose("Shape units", "cm");
    shell.click("File");
    shell.click("Quit");
    shell.click("Quit Without Saving");
    let mut shell = Shell::start_at(&root, |c| c);
    shell.run("scene.add_cone", ParamValues::new());
    shell.select_all();
    shell.step();
    let shown = shell.field_number("Height").unwrap();
    assert!((shown - height_mm / 10.0).abs() < 1e-9, "{shown}");
}

/// A layouts file that cannot be used is named in the status bar and is still there, byte for
/// byte, after the shell quits.
#[test]
fn an_unusable_layouts_file_is_reported_and_kept() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    shell.click("File");
    shell.click("Quit");
    let found = find_file(&root, LAYOUTS_FILE).expect("quitting writes the layouts file");
    std::fs::write(&found, b"not json").unwrap();
    let mut shell = Shell::start_at(&root, |c| c);
    assert!(shell.status().contains(LAYOUTS_FILE), "{}", shell.status());
    assert!(notes_shown(&shell));
    shell.click("File");
    shell.click("Quit");
    assert_eq!(std::fs::read(&found).unwrap(), b"not json");
}

/// Saving a layout while the layouts file is unusable shows the unusable-file message, not the
/// saved message, and leaves the file as it was.
#[test]
fn saving_a_layout_over_an_unusable_file_reports_it() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    shell.click("File");
    shell.click("Quit");
    let found = find_file(&root, LAYOUTS_FILE).expect("quitting writes the layouts file");
    std::fs::write(&found, b"not json").unwrap();
    let mut shell = Shell::start_at(&root, |c| c);
    shell.run("shell.save_layout", named("Cutting"));
    assert!(shell.status().contains(LAYOUTS_FILE), "{}", shell.status());
    assert!(!shell.status().contains("Saved layout"));
    assert_eq!(std::fs::read(&found).unwrap(), b"not json");
}

/// The first file named `name` under `folder`, searching its subfolders.
fn find_file(folder: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|file| file == name) {
            return Some(path);
        }
    }
    None
}

/// A panel with no registered view shows its content: the heading, the text and a button that
/// runs its command.
#[test]
fn panels_without_a_view_draw_their_content() {
    let mut shell = Shell::start();
    shell.click("Notes");
    assert!(shell.has("Note list"));
    assert!(shell.has("Objects: 0"));
    shell.click("Add Pin");
    assert!(shell.has("Objects: 1"));
}

/// The focus command gives the panel focus to the first panel of the layout.
#[test]
fn the_focus_command_outlines_the_next_panel() {
    let mut shell = Shell::start();
    assert_eq!(shell.app().focused_panel(), None);
    shell.run("shell.focus_next_panel", ParamValues::new());
    let objects = PanelId::parse("scene.objects").unwrap();
    assert_eq!(shell.app().focused_panel(), Some(objects));
}

/// A press inside a pane gives that pane the panel focus.
#[test]
fn a_press_in_a_pane_focuses_its_panel() {
    let mut shell = Shell::start();
    shell.click("Notes");
    assert_eq!(shell.app().focused_panel(), None);
    shell.click("Add Pin");
    let notes = PanelId::parse("pad.notes").unwrap();
    assert_eq!(shell.app().focused_panel(), Some(notes));
}
