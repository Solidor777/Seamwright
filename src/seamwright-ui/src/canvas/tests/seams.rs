// SPDX-License-Identifier: GPL-3.0-only
//! Tests of seams on the canvas: selecting one, its menu, dragging an end and hiding them.

use egui::Modifiers;
use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::SeamSide;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_render::canvas::{PickTarget, seam_point};

use crate::fixtures::{
    Shell, active_document, pattern_geometry, shell_first_edge, shell_rect, shell_sew, undo_len,
};

/// Two 100 mm squares, the second 200 mm to the right, with their bottom edges sewn, the view
/// fitted to them and nothing selected. Returns the shell, the two pieces and the seam.
fn sewn_squares() -> (Shell, [ObjectId; 2], ObjectId) {
    let mut shell = Shell::start();
    let pieces = [0.0, 200.0].map(|x| shell_rect(&mut shell, dvec2(x, 0.0), dvec2(100.0, 100.0)));
    let sides = pieces.map(|piece| shell_first_edge(&shell, piece));
    let seam = shell_sew(&mut shell, sides);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    (shell, pieces, seam)
}

/// The values of `seam` in the active document.
fn view_of(shell: &Shell, seam: ObjectId) -> SeamView {
    SeamView::read(active_document(shell).object(seam).unwrap()).unwrap()
}

/// Side 0 of `seam`.
fn first_side(shell: &Shell, seam: ObjectId) -> SeamSide {
    view_of(shell, seam).sides[0]
}

/// The pattern point of the line of side 0 of `seam` at `share` of the side.
fn on_line(shell: &Shell, seam: ObjectId, share: f64) -> DVec2 {
    let view = shell.app().canvas_status().unwrap().view;
    let geometry = pattern_geometry(shell);
    seam_point(&geometry, &first_side(shell, seam), share, &view).unwrap()
}

/// The pattern point `points` screen points above the first piece's bottom edge, a quarter of the
/// way along it, clear of the handles round a selected piece.
fn above_the_edge(shell: &Shell, points: f64) -> DVec2 {
    let zoom = shell.app().canvas_status().unwrap().view.zoom;
    dvec2(25.0, points / zoom)
}

/// The selection of the active document.
fn selection(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// The number of lines the canvas drew over the pieces in its last frame.
fn overlay_lines(shell: &Shell) -> usize {
    shell.app().canvas_status().unwrap().overlay_lines
}

#[test]
fn a_click_on_a_seam_selects_it_and_delete_removes_it() {
    let (mut shell, _, seam) = sewn_squares();
    shell.canvas_hover(dvec2(150.0, 50.0));
    let unlit = overlay_lines(&shell);
    let line = on_line(&shell, seam, 0.5);
    shell.canvas_hover(line);
    // A lit seam gains the four lines of a square at each end of each side.
    assert_eq!(overlay_lines(&shell), unlit + 16);
    shell.canvas_click(line);
    assert_eq!(selection(&shell), vec![seam]);
    shell.press("Delete");
    let document = active_document(&shell);
    assert_eq!(
        document.objects_of_kind(&SewingKinds::new().seam).count(),
        0
    );
    assert_eq!(pattern_geometry(&shell).pieces().len(), 2);
}

#[test]
fn a_right_click_on_a_seam_offers_to_reverse_and_delete_it() {
    let (mut shell, _, seam) = sewn_squares();
    let line = on_line(&shell, seam, 0.5);
    shell.canvas_right_click(line);
    assert_eq!(selection(&shell), vec![seam]);
    assert!(shell.has("Reverse Seam"));
    assert!(shell.has("Delete"));
    assert!(!shell.has("Lock Selected"));
}

#[test]
fn a_click_nearer_to_the_edge_selects_the_piece_than_the_seam() {
    let (mut shell, pieces, seam) = sewn_squares();
    // The seam's line runs 4 points above the edge, so both are within the 6 points of a pick.
    let near_edge = above_the_edge(&shell, 1.0);
    shell.canvas_click(near_edge);
    assert_eq!(selection(&shell), vec![pieces[0]]);
    let near_line = above_the_edge(&shell, 3.0);
    shell.canvas_click(near_line);
    assert_eq!(selection(&shell), vec![seam]);
    shell.run_command("canvas.mode_points");
    shell.canvas_click(near_edge);
    let segment = first_side(&shell, seam).from.segment;
    assert_eq!(selection(&shell), vec![segment]);
    let status = shell.app().canvas_status().unwrap();
    assert!(matches!(status.hover, Some(PickTarget::Segment { .. })));
}

#[test]
fn a_dragged_seam_end_moves_along_the_outline_in_one_undo_step() {
    let (mut shell, _, seam) = sewn_squares();
    let line = on_line(&shell, seam, 0.5);
    shell.canvas_click(line);
    let before = first_side(&shell, seam);
    let steps = undo_len(&shell);
    let start = on_line(&shell, seam, 0.0);
    shell.canvas_drag_path(&[start, dvec2(30.0, 0.0)], Modifiers::default());
    let moved = first_side(&shell, seam);
    assert_eq!(moved.from.segment, before.from.segment);
    assert!((moved.from.fraction - 0.3).abs() < 0.01, "{moved:?}");
    assert_eq!(moved.to, before.to);
    assert_eq!(undo_len(&shell), steps + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(first_side(&shell, seam), before);

    // Past the other end, up the next edge: the end stays where it was last short of it.
    let path = [start, dvec2(90.0, 0.0), dvec2(100.0, 30.0)];
    shell.canvas_drag_path(&path, Modifiers::default());
    let stopped = first_side(&shell, seam);
    assert_eq!(stopped.from.segment, before.from.segment);
    assert!(
        stopped.from.fraction >= 0.9 && stopped.from.fraction < 1.0,
        "{stopped:?}"
    );
    assert_eq!(stopped.to, before.to);

    // In points mode a point within the pick distance wins, so the end is taken 3 screen points
    // above it, where the corner point is out of reach.
    shell.run_command("seamwright.undo");
    shell.run_command("canvas.mode_points");
    shell.select(&[seam]);
    let zoom = shell.app().canvas_status().unwrap().view.zoom;
    let beside = start + dvec2(0.0, 3.0 / zoom);
    shell.canvas_drag_path(&[beside, dvec2(30.0, 0.0)], Modifiers::default());
    let fraction = first_side(&shell, seam).from.fraction;
    assert!((fraction - 0.3).abs() < 0.01, "{fraction}");
}

#[test]
fn hidden_seams_are_neither_drawn_nor_clicked() {
    let (mut shell, pieces, seam) = sewn_squares();
    let line = on_line(&shell, seam, 0.5);
    shell.canvas_hover(dvec2(150.0, 50.0));
    let shown = overlay_lines(&shell);
    shell.run_command("canvas.toggle_seams");
    // Each side has a line and a notch.
    assert_eq!(overlay_lines(&shell), shown - 4);
    shell.canvas_click(line);
    assert_eq!(selection(&shell), vec![pieces[0]]);
}
