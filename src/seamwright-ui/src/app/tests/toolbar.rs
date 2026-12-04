// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the toolbar under the menu bar.

use crate::fixtures::Shell;

/// The toolbar has a button for each of its commands, a disabled command's button is greyed
/// out, and a click on a button runs its command.
#[test]
fn the_toolbar_names_and_runs_its_commands() {
    let mut shell = Shell::start();
    for label in [
        "New",
        "Open…",
        "Save",
        "Undo",
        "Redo",
        "Command Palette…",
        "Preferences…",
        "Add Cone",
        "Add Cube",
        "Add Capsule",
        "Add Sphere",
    ] {
        assert!(shell.has(label), "{label}");
    }
    assert!(!shell.is_enabled("Undo"));
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
}
