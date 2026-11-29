// SPDX-License-Identifier: GPL-3.0-only
//! Tests of snapping on the canvas: tool clicks, dragged pieces, the Mod override and the toggles.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::{ObjectId, Value};

use crate::fixtures::{
    Shell, handle_world, pattern_geometry, piece_bounds, shell_bezier_triangle, shell_rect,
    undo_len,
};

/// A polygon whose first click is 1 mm from a rectangle corner starts exactly on that corner.
#[test]
fn polygon_clicks_snap_to_existing_vertices() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.press("P");
    shell.canvas_click(dvec2(-1.0, -1.0));
    shell.canvas_click(dvec2(50.0, -30.0));
    shell.canvas_click(dvec2(30.0, -60.0));
    shell.press("Enter");
    let geometry = pattern_geometry(&shell);
    let polygon = geometry
        .pieces()
        .iter()
        .max_by_key(|piece| piece.id)
        .unwrap();
    let first = geometry.point(polygon.outline.vertices()[0]).unwrap();
    assert_eq!(first, dvec2(0.0, 0.0));
}

/// Releasing a dragged piece with a corner 1 mm from another piece's corner makes the corners
/// coincide, in the one undo step of the drag.
#[test]
fn a_dragged_piece_snaps_on_release() {
    let mut shell = Shell::start();
    let moved = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(50.0, 50.0));
    shell_rect(&mut shell, dvec2(200.0, 0.0), dvec2(50.0, 50.0));
    let before = undo_len(&shell);
    shell.canvas_drag(dvec2(50.0, 0.0), dvec2(201.0, 1.0), Modifiers::default());
    let bounds = piece_bounds(&shell, moved);
    assert_eq!(bounds.max, dvec2(200.0, 50.0));
    assert_eq!(bounds.min, dvec2(150.0, 0.0));
    assert_eq!(undo_len(&shell), before + 1);
}

/// The id of the vertex of `piece` that sits at `at`.
fn vertex_at(shell: &Shell, piece: ObjectId, at: glam::DVec2) -> ObjectId {
    let geometry = pattern_geometry(shell);
    geometry
        .piece(piece)
        .unwrap()
        .outline
        .vertices()
        .into_iter()
        .find(|id| (geometry.point(*id).unwrap() - at).length() < 1e-6)
        .unwrap()
}

/// With grid snapping on and a 10 mm spacing, a dragged vertex released 2 mm from a grid node
/// lands on the node, not on the edges that meet at the vertex.
#[test]
fn a_dragged_point_snaps_to_the_grid() {
    let mut shell = Shell::start();
    shell.answer_command("canvas.set_grid_spacing", &[("Spacing", "10")]);
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.run_pattern("canvas.toggle_grid_snap", &[] as &[(&str, Value)]);
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(122.0, 68.0), Modifiers::default());
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert!((at - dvec2(120.0, 70.0)).length() < 1e-6, "{at}");
}

/// With the grid hidden, grid snapping still lands a dragged vertex on a node of the default
/// 25 mm spacing.
#[test]
fn grid_snap_works_with_the_grid_hidden() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.run_command("canvas.toggle_grid");
    shell.run_pattern("canvas.toggle_grid_snap", &[] as &[(&str, Value)]);
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(126.0, 73.0), Modifiers::default());
    assert!(!shell.app().canvas_settings().show_grid);
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert!((at - dvec2(125.0, 75.0)).length() < 1e-6, "{at}");
}

/// A dragged vertex released 3 mm from another piece's edge lands on that edge.
#[test]
fn a_dragged_point_snaps_to_another_pieces_edge() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell_rect(&mut shell, dvec2(200.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(203.0, 12.0), Modifiers::default());
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert!((at - dvec2(200.0, 12.0)).length() < 1e-6, "{at}");
}

/// With no other target near, a dragged vertex ends where the pointer put it.
#[test]
fn a_dragged_point_with_no_target_stays_at_the_pointer() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(130.0, 62.5), Modifiers::default());
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert!((at - dvec2(130.0, 62.5)).length() < 1e-6, "{at}");
}

/// Holding Mod during a drag leaves the release where the pointer is.
#[test]
fn mod_disables_snapping_for_one_drag() {
    let mut shell = Shell::start();
    let moved = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(50.0, 50.0));
    shell_rect(&mut shell, dvec2(200.0, 0.0), dvec2(50.0, 50.0));
    shell.canvas_drag(dvec2(50.0, 0.0), dvec2(201.0, 1.0), Modifiers::COMMAND);
    let bounds = piece_bounds(&shell, moved);
    assert_eq!(bounds.max, dvec2(201.0, 51.0));
}

/// With snapping to the pattern and the smart guides off, a click stays where the pointer is.
#[test]
fn a_toggled_off_snap_leaves_a_click_where_it_is() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.run_pattern("canvas.toggle_snap", &[]);
    shell.run_pattern("canvas.toggle_smart_guides", &[]);
    shell.press("P");
    shell.canvas_click(dvec2(-1.0, -1.0));
    shell.canvas_click(dvec2(50.0, -30.0));
    shell.canvas_click(dvec2(30.0, -60.0));
    shell.press("Enter");
    let geometry = pattern_geometry(&shell);
    let polygon = geometry
        .pieces()
        .iter()
        .max_by_key(|piece| piece.id)
        .unwrap();
    let first = geometry.point(polygon.outline.vertices()[0]).unwrap();
    assert!((first - dvec2(-1.0, -1.0)).length() < 1e-6, "{first}");
}

/// The four snap toggles flip their setting and record no undo step.
#[test]
fn snap_toggles_record_no_undo_step() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let before = undo_len(&shell);
    let settings = shell.app().canvas_settings();
    for command in [
        "canvas.toggle_snap",
        "canvas.toggle_grid_snap",
        "canvas.toggle_smart_guides",
        "canvas.toggle_guide_snap",
    ] {
        shell.run_pattern(command, &[] as &[(&str, Value)]);
    }
    let after = shell.app().canvas_settings();
    assert_eq!(after.snap_geometry, !settings.snap_geometry);
    assert_eq!(after.snap_grid, !settings.snap_grid);
    assert_eq!(after.smart_guides, !settings.smart_guides);
    assert_eq!(after.snap_guides, !settings.snap_guides);
    assert_eq!(undo_len(&shell), before);
}

/// A vertex pressed 1 mm off-centre and dropped near another vertex ends on it exactly: the
/// vertex's own position snaps, not the pointer.
#[test]
fn a_vertex_pressed_off_centre_lands_exactly_on_its_target() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell_rect(&mut shell, dvec2(200.0, 0.0), dvec2(50.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.press("D");
    shell.canvas_drag(dvec2(101.0, 51.0), dvec2(201.0, 1.0), Modifiers::default());
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert_eq!(at, dvec2(200.0, 0.0));
}

/// A handle pressed off-centre keeps its offset from the pointer and snaps by its own end: of two
/// vertices, the one nearer the handle wins even though the pointer is nearer the other.
#[test]
fn a_dragged_handle_snaps_by_its_own_end() {
    let mut shell = Shell::start();
    let (_, segment) = shell_bezier_triangle(&mut shell);
    let handle = handle_world(&shell, segment);
    let end = handle + dvec2(40.0, 30.0);
    shell_rect(&mut shell, end + dvec2(0.0, 2.0), dvec2(50.0, 50.0));
    shell_rect(&mut shell, end + dvec2(7.0, 0.0), dvec2(50.0, 50.0));
    shell.press("D");
    shell.select(&[segment]);
    shell.canvas_drag(
        handle + dvec2(5.0, 0.0),
        end + dvec2(5.0, 0.0),
        Modifiers::default(),
    );
    let at = handle_world(&shell, segment);
    assert!((at - (end + dvec2(0.0, 2.0))).length() < 1e-6, "{at}");
}
