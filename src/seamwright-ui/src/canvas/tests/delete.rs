// SPDX-License-Identifier: GPL-3.0-only
//! Tests of deleting objects with the Delete key and of the question about curves.

use glam::dvec2;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::SegmentShape;
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};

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

/// Records that the vertex `point` passes smoothly, as dragging a smooth handle there would.
fn mark_smooth(shell: &mut Shell, point: ObjectId) {
    let params = ParamValues::from([
        (
            ParamName::new("objects").unwrap(),
            Value::RefList(vec![point]),
        ),
        (
            ParamName::new("param").unwrap(),
            Value::Text("smooth".into()),
        ),
        (ParamName::new("value").unwrap(), Value::Bool(true)),
    ]);
    shell.run("seamwright.set_param", params);
}

/// Opens the options of the Curves field of the open prompt.
fn open_curve_options(shell: &mut Shell) {
    assert!(shell.prompt_open());
    shell.click("Curves");
}

/// Deleting a sharp corner where a spline meets a line offers only changing the curve, and that
/// answer runs the delete.
#[test]
fn deleting_a_sharp_corner_offers_only_changing_the_curve() {
    let mut shell = Shell::start();
    let (_, corner, _) = spline_piece(&mut shell);
    select(&mut shell, vec![corner]);
    shell.press("Delete");
    open_curve_options(&mut shell);
    assert!(shell.has("Change the curve"));
    assert!(!shell.has("Keep the shape"));
    shell.click("Change the curve");
    shell.click("Run");
    assert!(!exists(&shell, corner));
}

/// Cancelling the question about a sharp corner changes nothing.
#[test]
fn cancelling_the_question_about_a_sharp_corner_changes_nothing() {
    let mut shell = Shell::start();
    let (_, corner, _) = spline_piece(&mut shell);
    select(&mut shell, vec![corner]);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(shell.prompt_open());
    shell.click("Cancel");
    assert!(exists(&shell, corner));
    assert_eq!(undo_len(&shell), steps);
}

/// Deleting a smooth vertex beside a curve offers both answers, and so does deleting a curve
/// point.
#[test]
fn deleting_a_smooth_vertex_or_a_curve_point_offers_both_answers() {
    let mut shell = Shell::start();
    let (vias, joint, _) = spline_piece(&mut shell);
    mark_smooth(&mut shell, joint);
    select(&mut shell, vec![joint]);
    shell.press("Delete");
    open_curve_options(&mut shell);
    assert!(shell.has("Change the curve") && shell.has("Keep the shape"));
    shell.click("Change the curve");
    shell.click("Cancel");
    select(&mut shell, vec![vias[0]]);
    shell.press("Delete");
    open_curve_options(&mut shell);
    assert!(shell.has("Change the curve") && shell.has("Keep the shape"));
}

/// A delete that holds a sharp corner and a smooth vertex shares one answer, so it offers only
/// changing the curve.
#[test]
fn a_delete_of_sharp_and_smooth_vertices_offers_only_changing_the_curve() {
    let mut shell = Shell::start();
    let (vias, corner, _) = spline_piece(&mut shell);
    select(&mut shell, vec![vias[0], corner]);
    shell.press("Delete");
    open_curve_options(&mut shell);
    assert!(shell.has("Change the curve"));
    assert!(!shell.has("Keep the shape"));
}
