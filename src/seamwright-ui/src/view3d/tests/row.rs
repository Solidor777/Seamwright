// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the grid of icon buttons along the left edge of the 3D view's pane.

use super::picking::shell_with_view;
use crate::fixtures::Shell;

/// The number of objects in the active document.
fn object_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().objects().count()
}

/// The 3D view's grid lies along the left edge of its pane, left of the view's own area.
#[test]
fn the_grid_is_on_the_left_edge_of_the_view() {
    let shell = shell_with_view();
    let view = shell
        .app()
        .view3d_rect()
        .expect("the 3D view has drawn a frame");
    let button = shell.rect_of("Add Cube");
    assert!(button.max.x <= view.min.x, "{button:?} {view:?}");
}

/// With the 3D view in front its pane shows the tool buttons, the Add Primitive slot, Simulate and
/// Reset Cloth.
#[test]
fn the_view_shows_its_own_row_of_buttons() {
    let shell = shell_with_view();
    for label in [
        "Select Tool",
        "Move Tool",
        "Pin Tool",
        "Add Cube",
        "Simulate",
        "Reset Cloth",
    ] {
        assert!(shell.has(label), "{label}");
    }
}

/// A click on an Add Primitive button runs its command.
#[test]
fn a_click_on_an_add_button_adds_the_primitive() {
    let mut shell = shell_with_view();
    let before = object_count(&shell);
    shell.click("Add Cube");
    assert_eq!(object_count(&shell), before + 1);
}

/// The grid has two columns filled row by row: Select | Move slot, Pin | primitive slot, Simulate
/// | Reset Cloth.
#[test]
fn the_grid_places_the_tools_in_two_columns() {
    let shell = shell_with_view();
    let at = |label: &str| shell.rect_of(label).center();
    let (select, mover, pin, cube, simulate, reset) = (
        at("Select Tool"),
        at("Move Tool"),
        at("Pin Tool"),
        at("Add Cube"),
        at("Simulate"),
        shell.view3d_button("Reset Cloth", false).center(),
    );
    assert!(select.x < mover.x && (select.y - mover.y).abs() <= 1.0);
    assert!(pin.y > select.y && (pin.x - select.x).abs() <= 1.0);
    assert!(cube.y > mover.y && (cube.x - mover.x).abs() <= 1.0);
    assert!((pin.y - cube.y).abs() <= 1.0);
    assert!(simulate.y > pin.y && (simulate.x - pin.x).abs() <= 1.0);
    assert!(reset.y > cube.y && (reset.x - cube.x).abs() <= 1.0);
}
