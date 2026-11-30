// SPDX-License-Identifier: GPL-3.0-only
//! Tests of snapping on the canvas: tool clicks, dragged pieces, the Mod override and the toggles.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::{ObjectId, Value};

use super::assert_close;
use crate::canvas::snapping::{parse_snap_step, snap_step_text};
use crate::canvas::{CanvasSettings, interface_settings};
use crate::fixtures::{
    Shell, handle_world, pattern_geometry, piece_bounds, shell_bezier_triangle, shell_rect,
    undo_len,
};
use crate::{DisplayUnits, LengthUnit};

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

/// With grid snapping on and a 10 mm snap step, a dragged vertex released 2 mm from a grid node
/// lands on the node, not on the edges that meet at the vertex.
#[test]
fn a_dragged_point_snaps_to_the_grid() {
    let mut shell = Shell::start();
    shell.answer_command("canvas.set_snap_step", &[("Snap step", "10")]);
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(&shell, piece, dvec2(100.0, 50.0));
    shell.run_pattern("canvas.toggle_grid_snap", &[] as &[(&str, Value)]);
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(122.0, 68.0), Modifiers::default());
    let at = pattern_geometry(&shell).point(corner).unwrap();
    assert!((at - dvec2(120.0, 70.0)).length() < 1e-6, "{at}");
}

/// With the grid hidden, grid snapping still lands a dragged vertex on a multiple of the default
/// 25 mm snap step.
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

/// Drags the corner of a 100 by 50 mm rectangle with grid snapping on to a point 1 mm and 2 mm
/// off the multiples of 25 mm, and returns where the corner lands.
fn grid_snapped_corner(shell: &mut Shell) -> glam::DVec2 {
    let piece = shell_rect(shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let corner = vertex_at(shell, piece, dvec2(100.0, 50.0));
    shell.run_pattern("canvas.toggle_grid_snap", &[] as &[(&str, Value)]);
    shell.press("D");
    shell.canvas_drag(dvec2(100.0, 50.0), dvec2(126.0, 73.0), Modifiers::default());
    pattern_geometry(shell).point(corner).unwrap()
}

/// A fresh canvas has a 25 mm snap step, and grid snapping lands on a multiple of it.
#[test]
fn grid_snap_lands_on_a_25_mm_multiple_by_default() {
    let mut shell = Shell::start();
    assert_close(shell.app().canvas_settings().snap_step, 25.0, 0.0);
    let at = grid_snapped_corner(&mut shell);
    assert!((at - dvec2(125.0, 75.0)).length() < 1e-6, "{at}");
}

/// Changing the grid size moves no grid snap result.
#[test]
fn changing_the_grid_size_does_not_change_where_snap_lands() {
    let mut shell = Shell::start();
    shell.answer_command("canvas.set_grid_spacing", &[("Spacing", "40")]);
    assert_close(shell.app().canvas_settings().grid_spacing, 40.0, 0.0);
    let at = grid_snapped_corner(&mut shell);
    assert!((at - dvec2(125.0, 75.0)).length() < 1e-6, "{at}");
}

/// Zooming out, where the drawn grid grows coarser, moves no grid snap result.
#[test]
fn zooming_does_not_change_where_snap_lands() {
    let mut shell = Shell::start();
    for _ in 0..4 {
        shell.run_command("canvas.zoom_out");
    }
    let at = grid_snapped_corner(&mut shell);
    assert!((at - dvec2(125.0, 75.0)).length() < 1e-6, "{at}");
}

/// A fraction typed in inches is that fraction of an inch.
#[test]
fn a_typed_fraction_of_an_inch_sets_the_snap_step() {
    let mut shell = Shell::start();
    shell.app_mut().preferences_mut().units.length = LengthUnit::Inch;
    shell.answer_command("canvas.set_snap_step", &[("Snap step", "1/4")]);
    assert_close(shell.app().canvas_settings().snap_step, 6.35, 1e-9);
}

/// A whole number and a fraction typed together add up, in the display unit.
#[test]
fn a_typed_mixed_number_sets_the_snap_step() {
    let mut shell = Shell::start();
    shell.answer_command("canvas.set_snap_step", &[("Snap step", "2 1/2")]);
    assert_close(shell.app().canvas_settings().snap_step, 2.5, 1e-12);
}

/// Text that is no length leaves the snap step as it was.
#[test]
fn text_that_is_no_length_leaves_the_snap_step_alone() {
    let mut shell = Shell::start();
    shell.answer_command("canvas.set_snap_step", &[("Snap step", "a quarter")]);
    assert_close(shell.app().canvas_settings().snap_step, 25.0, 0.0);
}

/// The step text reads plain numbers, fractions and a whole number with a fraction, and nothing
/// that is not a positive finite length.
#[test]
fn the_step_text_reads_numbers_and_fractions() {
    assert_eq!(parse_snap_step("25"), Some(25.0));
    assert_eq!(parse_snap_step(" 0.5 "), Some(0.5));
    assert_eq!(parse_snap_step("1/4"), Some(0.25));
    assert_eq!(parse_snap_step("3/8"), Some(0.375));
    assert_eq!(parse_snap_step("2 1/2"), Some(2.5));
    for refused in [
        "", "0", "-1", "1/0", "0/5", "1/", "/2", "1 2", "1/2/3", "2 -1/2", "inf", "1 1/2 in",
    ] {
        assert_eq!(parse_snap_step(refused), None, "{refused}");
    }
}

/// The snap step field opens with the current step, and shows the step just set the next time.
#[test]
fn the_snap_step_field_opens_with_the_current_step() {
    let mut shell = Shell::start();
    shell.run_from_palette("canvas.set_snap_step");
    assert_eq!(shell.field_text("Snap step").as_deref(), Some("25"));
    shell.answer_prompt(&[("Snap step", "2 1/2")]);
    shell.run_from_palette("canvas.set_snap_step");
    assert_eq!(shell.field_text("Snap step").as_deref(), Some("2.5"));
}

/// The field text is the step in the display unit, trimmed of trailing zeros, and reads back as
/// the same step.
#[test]
fn the_snap_step_text_is_in_the_display_unit() {
    let inches = DisplayUnits {
        length: LengthUnit::Inch,
        ..DisplayUnits::default()
    };
    let shown = |step_mm: f64, units: &DisplayUnits| {
        let settings = CanvasSettings {
            snap_step: step_mm,
            ..CanvasSettings::default()
        };
        let interface = interface_settings(&settings, units);
        let Some(Value::Number { value, .. }) = interface.get("canvas.snap_step") else {
            panic!("the shell publishes the snap step");
        };
        interface.to_display_length(*value)
    };
    assert_eq!(snap_step_text(shown(6.35, &inches)), "0.25");
    assert_eq!(snap_step_text(shown(25.4, &inches)), "1");
    assert_eq!(snap_step_text(shown(12.7, &inches)), "0.5");
    assert_eq!(
        snap_step_text(shown(100.0, &DisplayUnits::default())),
        "100"
    );
    let text = snap_step_text(shown(1.0 / 3.0, &DisplayUnits::default()));
    assert_close(parse_snap_step(&text).unwrap(), 1.0 / 3.0, 1e-6);
}

/// The inch is 25.4 millimetres, so a quarter inch is 6.35 millimetres.
#[test]
fn the_display_unit_converts_a_step_to_millimetres() {
    let units = DisplayUnits {
        length: LengthUnit::Inch,
        ..DisplayUnits::default()
    };
    let quarter = parse_snap_step("1/4").unwrap();
    assert_close(
        units.from_display(seamwright_doc::Unit::Millimetre, quarter),
        6.35,
        1e-12,
    );
}
