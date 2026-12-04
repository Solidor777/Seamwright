// SPDX-License-Identifier: GPL-3.0-only
//! Pins the menu size rule: in an 800 by 600 window no menu or submenu spills into columns, and
//! the menu bar fits.

use crate::fixtures::Shell;
use crate::menu::MenuEntry;
use crate::menu_skeleton::MENUS;

/// The label paths that open every menu and every submenu at the top level of a menu: the menu's
/// title, then the title and the submenu's label.
fn every_menu_and_submenu_path(shell: &Shell) -> Vec<Vec<String>> {
    let mut paths = Vec::new();
    for spec in &MENUS {
        let title = shell.app().strings().text(spec.title).to_string();
        paths.push(vec![title.clone()]);
        for entry in shell.app().menu_entries(spec.menu) {
            if let MenuEntry::Group { label, .. } = entry {
                paths.push(vec![title.clone(), label]);
            }
        }
    }
    paths
}

/// Every menu and submenu draws its entries in one column.
#[test]
fn no_menu_or_submenu_spills_into_columns_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(800.0, 600.0);
    for path in every_menu_and_submenu_path(&shell) {
        shell.close_menus();
        for label in &path {
            shell.click(label);
        }
        let columns = shell.open_menu_columns();
        assert!(
            !columns.is_empty() && columns.iter().all(|count| *count == 1),
            "{path:?}: {columns:?}"
        );
    }
}

/// The last title of the bar ends inside the window.
#[test]
fn the_menu_bar_fits_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(800.0, 600.0);
    assert!(shell.right_edge_of("Help") <= 800.0);
}
