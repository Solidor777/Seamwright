// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the object list: the click rules and the panel in the shell.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::{ObjectId, Value};

use super::after_list_click;
use crate::fixtures::{Shell, object_ids, shell_first_edge, shell_rect, shell_sew};

/// The object with the raw id `raw`.
fn id(raw: u64) -> ObjectId {
    ObjectId::from_raw(raw).unwrap()
}

/// The ids of the two cones, the last two objects of the document.
fn cones(shell: &Shell) -> Vec<ObjectId> {
    let all = object_ids(shell);
    all[all.len() - 2..].to_vec()
}

/// The ids selected in the active document.
fn selected(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// A shell with a piece named `name` (none for an unnamed one) and two cones.
fn shell_with(name: Option<&str>, cones: usize) -> Shell {
    let mut shell = Shell::start();
    let mut params = vec![("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    if let Some(name) = name {
        params.push(("name", Value::Text(name.to_owned())));
    }
    shell.run_pattern("pattern.create_rectangle", &params);
    for _ in 0..cones {
        shell.run_command("scene.add_cone");
    }
    shell.select(&[]);
    shell
}

/// The labels in `wanted` ordered by their top edge in the window.
fn labels_in_order(shell: &Shell, wanted: &[&str]) -> Vec<String> {
    let mut found: Vec<(f32, String)> = wanted
        .iter()
        .map(|label| (shell.top_of(label), (*label).to_owned()))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

/// A named piece and two cones show under the two headings.
#[test]
fn the_list_shows_pieces_and_primitives_under_two_headings() {
    let shell = shell_with(Some("Front"), 2);
    let wanted = ["Pieces", "Front", "Primitives", "Cone 1", "Cone 2"];
    assert_eq!(
        labels_in_order(
            &shell,
            &["Cone 2", "Primitives", "Front", "Cone 1", "Pieces"]
        ),
        wanted
    );
}

/// A piece with an empty name shows its kind and number.
#[test]
fn an_unnamed_piece_is_named_by_kind_and_number() {
    let shell = shell_with(None, 0);
    assert!(shell.has("Piece 1"));
}

/// A click selects the row alone.
#[test]
fn a_click_selects_one_row() {
    let mut shell = shell_with(Some("Front"), 2);
    let cones = cones(&shell);
    shell.click("Cone 1");
    shell.click("Cone 2");
    assert_eq!(selected(&shell), vec![cones[1]]);
}

/// Ctrl-click adds a row and removes a selected one.
#[test]
fn ctrl_click_adds_and_removes_a_row() {
    let mut shell = shell_with(Some("Front"), 2);
    let cones = cones(&shell);
    shell.click("Cone 1");
    shell.click_with("Cone 2", Modifiers::COMMAND);
    assert_eq!(selected(&shell), vec![cones[0], cones[1]]);
    shell.click_with("Cone 1", Modifiers::COMMAND);
    assert_eq!(selected(&shell), vec![cones[1]]);
}

/// A Shift-click selects the rows from the anchor to the clicked row.
#[test]
fn shift_click_selects_the_range_from_the_anchor() {
    let rows = [id(1), id(2), id(3), id(4)];
    let (selection, anchor) = after_list_click(&rows, &[], None, rows[1], false, false);
    assert_eq!((selection.as_slice(), anchor), (&rows[1..2], Some(rows[1])));
    let (selection, anchor) = after_list_click(&rows, &selection, anchor, rows[3], false, true);
    assert_eq!((selection.as_slice(), anchor), (&rows[1..4], Some(rows[1])));
    let (selection, anchor) = after_list_click(&rows, &selection, anchor, rows[0], false, true);
    assert_eq!((selection.as_slice(), anchor), (&rows[0..2], Some(rows[1])));
}

/// A Shift-click with no anchor acts as a plain click.
#[test]
fn shift_click_without_an_anchor_selects_the_row() {
    let rows = [id(1), id(2)];
    let (selection, anchor) = after_list_click(&rows, &[], None, rows[1], false, true);
    assert_eq!((selection, anchor), (vec![rows[1]], Some(rows[1])));
}

/// A selection made in the 3D view shows in the list.
#[test]
fn a_selection_made_in_the_3d_view_shows_in_the_list() {
    let mut shell = Shell::start();
    shell.show_panel("view3d.main");
    shell.run_command("scene.add_cube");
    let cube = object_ids(&shell)[0];
    shell.select(&[]);
    assert!(!shell.is_selected("Cube 1"));
    let at = shell.view3d_point(glam::dvec3(0.0, 100.0, 100.0));
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cube]);
    assert!(shell.is_selected("Cube 1"));
}

#[test]
fn a_seam_has_a_row_in_the_object_list_that_selects_it() {
    let mut shell = Shell::start();
    let pieces = [0.0, 200.0].map(|x| shell_rect(&mut shell, dvec2(x, 0.0), dvec2(100.0, 100.0)));
    assert!(!shell.has("Seams"));
    let sides = pieces.map(|piece| shell_first_edge(&shell, piece));
    let seam = shell_sew(&mut shell, sides);
    assert!(shell.has("Seams"));
    shell.select(&[]);
    shell.click("Seam 1");
    assert_eq!(selected(&shell), vec![seam]);
}
