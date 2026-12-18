// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the shared row of icon buttons under the menu bar.

use crate::fixtures::Shell;

/// The shared row has a button for each of the seven shared commands and none for a panel's
/// commands, a disabled command's button is greyed out, and a click on a button runs its command.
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
    ] {
        assert!(shell.has(label), "{label}");
    }
    for label in [
        "Add Cone",
        "Add Cube",
        "Add Capsule",
        "Add Sphere",
        "Select Tool",
        "Move Tool",
    ] {
        assert!(!shell.has(label), "{label}");
    }
    assert!(!shell.is_enabled("Undo"));
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
}
