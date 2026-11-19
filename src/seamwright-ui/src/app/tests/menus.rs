// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the menu bar and the status bar.

use seamwright_doc::ParamValues;

use crate::fixtures::Shell;

/// The number of objects in the shell's active document.
fn object_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().len()
}

/// The menus with entries are in the bar, the one without is not, and the file menu lists the
/// document commands.
#[test]
fn the_file_menu_lists_the_document_commands() {
    let mut shell = Shell::start();
    for menu in ["File", "Edit", "Tools", "Window"] {
        assert!(shell.has(menu), "{menu}");
    }
    assert!(!shell.has("View"));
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
    assert!(shell.has("Stamp"));
    shell.click("pad");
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
