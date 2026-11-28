// SPDX-License-Identifier: GPL-3.0-only
//! Tests of deleting objects with the Delete key and of the question about curves.

use glam::dvec2;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::SegmentShape;
use seamwright_doc::{ObjectId, Value};

use crate::fixtures::{Shell, pattern_geometry, piece_count, shell_rect, undo_len};

/// Creates a piece whose first outline edge is a spline through two curve points, the other edges
/// are lines, and returns the ids of its two curve points, of its vertex at (100, 0) where the spline meets a line
/// and of its vertex at (100, -50) between two lines.
fn spline_piece(shell: &mut Shell) -> (Vec<ObjectId>, ObjectId, ObjectId) {
    let corners = [
        (0.0, 0.0),
        (30.0, 40.0),
        (70.0, 40.0),
        (100.0, 0.0),
        (100.0, -50.0),
        (0.0, -50.0),
    ];
    let vertices = Value::List(
        corners
            .iter()
            .map(|(x, y)| Value::Point(dvec2(*x, *y)))
            .collect(),
    );
    let kinds = ["corner", "curve", "curve", "corner", "corner", "corner"]
        .iter()
        .map(|kind| Value::Choice((*kind).to_owned()))
        .collect();
    let params = [("vertices", vertices), ("kinds", Value::List(kinds))];
    shell.run_pattern("pattern.create_polygon", &params);
    let geometry = pattern_geometry(shell);
    let outline = &geometry.pieces()[0].outline;
    let vertices = outline.vertices();
    (outline.edges[0].via.clone(), vertices[1], vertices[2])
}

/// Replaces the selection with `ids`.
fn select(shell: &mut Shell, ids: Vec<ObjectId>) {
    let handle = shell.app().session().active().unwrap();
    shell
        .app_mut()
        .session_mut()
        .set_selection(handle, Selection::from_ids(ids));
}

/// Whether the active document still holds the object `id`.
fn exists(shell: &Shell, id: ObjectId) -> bool {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().object(id).is_some()
}

/// The Delete key deletes the selected piece without asking anything.
#[test]
fn the_delete_key_deletes_the_selected_piece() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(!shell.prompt_open());
    assert_eq!(piece_count(&shell), 0);
    assert_eq!(undo_len(&shell), steps + 1);
}

/// Deleting a vertex between two lines changes no curve, so it asks nothing.
#[test]
fn deleting_a_vertex_between_lines_asks_nothing() {
    let mut shell = Shell::start();
    let (_, _, between_lines) = spline_piece(&mut shell);
    select(&mut shell, vec![between_lines]);
    shell.press("Delete");
    assert!(!shell.prompt_open());
    assert!(!exists(&shell, between_lines));
}

/// Deleting a curve point asks how to treat the curve, and keeping the shape runs the delete.
#[test]
fn deleting_a_curve_point_asks_and_keeping_the_shape_runs() {
    let mut shell = Shell::start();
    let (vias, _, _) = spline_piece(&mut shell);
    select(&mut shell, vec![vias[0]]);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(shell.prompt_open());
    assert_eq!(undo_len(&shell), steps);
    shell.answer_prompt(&[("Curves", "Keep the shape")]);
    assert!(!shell.prompt_open());
    assert!(!exists(&shell, vias[0]));
    assert_eq!(undo_len(&shell), steps + 1);
    let geometry = pattern_geometry(&shell);
    assert_eq!(
        geometry.pieces()[0].outline.edges[0].shape,
        SegmentShape::Spline
    );
}

/// Cancelling the question changes nothing and leaves no undo step.
#[test]
fn cancelling_the_curve_question_changes_nothing() {
    let mut shell = Shell::start();
    let (vias, _, _) = spline_piece(&mut shell);
    select(&mut shell, vec![vias[0]]);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(shell.prompt_open());
    shell.click("Cancel");
    assert!(!shell.prompt_open());
    assert!(exists(&shell, vias[0]));
    assert_eq!(undo_len(&shell), steps);
}

/// Deleting the vertex where a spline meets a line asks, and changing the curve runs the delete.
#[test]
fn deleting_a_vertex_beside_a_curve_asks_and_changing_the_curve_runs() {
    let mut shell = Shell::start();
    let (_, joint, _) = spline_piece(&mut shell);
    select(&mut shell, vec![joint]);
    shell.press("Delete");
    assert!(shell.prompt_open());
    shell.answer_prompt(&[("Curves", "Change the curve")]);
    assert!(!exists(&shell, joint));
}
