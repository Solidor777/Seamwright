// SPDX-License-Identifier: GPL-3.0-only
//! Tests of drawing on the canvas: the tool gestures and the Shift constraint.

use egui::Modifiers;
use glam::{DVec2, dvec2};

use super::{assert_close, assert_point_close};
use seamwright_cmd::builtin::{TOOL_FREE_SEW, TOOL_SEW};
use seamwright_doc::Value;
use seamwright_doc::pattern::SideGeom;
use seamwright_doc::sewing::{SeamView, SewingKinds};

use crate::fixtures::{Shell, pattern_geometry, undo_len};

/// Two rectangles 100 x 50 mm, with their lower left corners at (-150, 0) and (50, 0).
fn two_rectangles(shell: &mut Shell) {
    for x in [-150.0, 50.0] {
        let params = [
            ("corner", Value::Point(dvec2(x, 0.0))),
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
        ];
        shell.run_pattern("pattern.create_rectangle", &params);
    }
}

/// Where each side of the active document's one seam starts and ends, in pattern millimetres.
fn seam_ends(shell: &Shell) -> [[DVec2; 2]; 2] {
    let open = shell.app().session().active_document().unwrap();
    let kind = SewingKinds::new().seam;
    let object = open.editor().document().objects_of_kind(&kind).next();
    let seam = SeamView::read(object.expect("there is a seam")).unwrap();
    let geometry = pattern_geometry(shell);
    seam.sides.map(|side| {
        let side = SideGeom::read(&geometry, &side).unwrap();
        [side.at(0.0).point, side.at(1.0).point]
    })
}

/// Asserts that the seam's two sides start and end at the points `ends`.
fn assert_seam(shell: &Shell, ends: [[DVec2; 2]; 2]) {
    for (side, wanted) in seam_ends(shell).into_iter().zip(ends) {
        for (point, wanted) in side.into_iter().zip(wanted) {
            assert_point_close(point, wanted, 0.01);
        }
    }
}

/// Sew takes the edge under the pointer 1 mm below a corner, not the edge that starts at the
/// corner, lights it before the click, and starts each side at that corner.
#[test]
fn sew_clicks_next_to_a_corner_take_the_edge_under_the_pointer() {
    let mut shell = Shell::start();
    two_rectangles(&mut shell);
    shell.start_tool(TOOL_SEW);
    shell.canvas_hover(dvec2(-50.0, 49.0));
    let lit = shell.app().canvas_status().unwrap().preview_lines;
    assert!(
        lit[0].0.iter().all(|point| (point.x + 50.0).abs() < 1e-6),
        "the preview lights {:?}",
        lit[0].0
    );
    shell.canvas_click(dvec2(-50.0, 49.0));
    shell.canvas_click(dvec2(50.0, 49.0));
    assert_seam(
        &shell,
        [
            [dvec2(-50.0, 50.0), dvec2(-50.0, 0.0)],
            [dvec2(50.0, 50.0), dvec2(50.0, 0.0)],
        ],
    );
}

/// A Free Sew click next to a corner starts the stretch at the corner, and the next click gives
/// the direction: along the top edge, though the first click was on a side edge.
#[test]
fn free_sew_clicks_next_to_a_corner_start_the_stretches_there() {
    let mut shell = Shell::start();
    two_rectangles(&mut shell);
    shell.start_tool(TOOL_FREE_SEW);
    shell.canvas_click(dvec2(-50.0, 49.0));
    shell.canvas_click(dvec2(-80.0, 50.0));
    shell.canvas_click(dvec2(50.0, 49.0));
    shell.canvas_click(dvec2(80.0, 50.0));
    assert_seam(
        &shell,
        [
            [dvec2(-50.0, 50.0), dvec2(-80.0, 50.0)],
            [dvec2(50.0, 50.0), dvec2(80.0, 50.0)],
        ],
    );
}

/// A drag with the rectangle tool makes one piece in one undo step.
#[test]
fn drawing_a_rectangle_on_the_canvas_creates_one_undo_step() {
    let mut shell = Shell::start();
    shell.press("R");
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(80.0, 40.0), Modifiers::default());
    assert_eq!(undo_len(&shell), 1);
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

/// While a rectangle is dragged, the overlay holds the rectangle the release creates and no
/// straight line from the press to the pointer.
#[test]
fn a_rectangle_drag_shows_the_rectangle_and_no_diagonal_before_release() {
    let mut shell = Shell::start();
    shell.press("R");
    let lines = shell.canvas_drag_inspect(dvec2(0.0, 0.0), dvec2(80.0, 40.0), |shell| {
        shell.app().canvas_status().unwrap().preview_lines
    });
    let rectangles: Vec<_> = lines.iter().filter(|(_, closed)| *closed).collect();
    assert_eq!(rectangles.len(), 1);
    assert_eq!(rectangles[0].0.len(), 4);
    for corner in [
        dvec2(0.0, 0.0),
        dvec2(80.0, 0.0),
        dvec2(80.0, 40.0),
        dvec2(0.0, 40.0),
    ] {
        assert!(
            rectangles[0]
                .0
                .iter()
                .any(|point| point.distance(corner) < 1e-6)
        );
    }
    assert!(
        lines
            .iter()
            .all(|(points, closed)| *closed || points.len() != 2)
    );
}

/// Shift snaps a polygon edge to the nearest 45 degree direction from the previous vertex.
#[test]
fn shift_constrains_polygon_edges_to_45_degrees() {
    let mut shell = Shell::start();
    shell.press("P");
    shell.canvas_click(dvec2(0.0, 0.0));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    shell.canvas_click_with(dvec2(50.0, 47.0), shift);
    shell.canvas_click(dvec2(60.0, 0.0));
    shell.press("Enter");
    let g = pattern_geometry(&shell);
    let v = g.pieces()[0].outline.vertices();
    let p = g.point(v[1]).unwrap();
    assert_close(p.x, p.y, 1e-6);
}

/// A length typed in the status bar's "Edge length" field and applied sets the distance of the
/// next polygon vertex from the last one, toward the click.
#[test]
fn a_typed_edge_length_places_the_next_polygon_vertex() {
    let mut shell = Shell::start();
    shell.press("P");
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.type_into("Edge length", "80");
    shell.click("Apply");
    shell.canvas_click(dvec2(30.0, 40.0));
    shell.canvas_click(dvec2(100.0, 0.0));
    shell.press("Enter");
    let g = pattern_geometry(&shell);
    let v = g.pieces()[0].outline.vertices();
    let p = g.point(v[1]).unwrap();
    assert_close(p.x, 48.0, 1e-6);
    assert_close(p.y, 64.0, 1e-6);
}

/// A length applied once, then a different length typed and applied with one click, sets the next
/// vertex by the second length.
#[test]
fn a_second_typed_edge_length_replaces_the_first() {
    let mut shell = Shell::start();
    shell.press("P");
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.type_into("Edge length", "80");
    shell.click("Apply");
    shell.canvas_click(dvec2(30.0, 40.0));
    shell.type_into("Edge length", "50");
    shell.click("Apply");
    shell.canvas_click(dvec2(100.0, 0.0));
    shell.press("Enter");
    let g = pattern_geometry(&shell);
    let v = g.pieces()[0].outline.vertices();
    let p = g.point(v[2]).unwrap();
    let q = g.point(v[1]).unwrap();
    assert_close((p - q).length(), 50.0, 1e-6);
}

/// A shape with no height is refused in the status line and no piece or undo step results.
#[test]
fn a_refused_drag_shows_its_message_and_changes_nothing() {
    let mut shell = Shell::start();
    shell.press("E");
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(80.0, 0.0), Modifiers::default());
    assert!(shell.status().contains("outside its allowed range"));
    assert_eq!(undo_len(&shell), 0);
    assert!(shell.app().session().active_tool().is_some());
}

/// A drag with the freehand tool samples the stroke and makes one piece.
#[test]
fn a_freehand_drag_on_the_canvas_draws_a_piece() {
    let mut shell = Shell::start();
    shell.click("Freehand Piece");
    shell.canvas_drag(dvec2(-40.0, -30.0), dvec2(40.0, 30.0), Modifiers::default());
    assert_eq!(undo_len(&shell), 1);
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
    assert!(shell.app().session().active_tool().is_none());
}

/// The first corner of a rectangle is the pattern point that was pressed, also when the drag
/// pans the view at the edge of the canvas.
#[test]
fn a_rectangle_drag_into_the_autopan_band_keeps_its_first_corner() {
    let mut shell = Shell::start();
    shell.run_command("canvas.zoom_fit");
    let visible = shell.app().canvas_status().unwrap().view.visible();
    let press = dvec2(visible.max.x - 10.0, 30.0);
    shell.press("R");
    shell.canvas_drag_holding(
        press,
        dvec2(visible.max.x - 0.5, 70.0),
        Modifiers::default(),
        40,
    );
    let geometry = pattern_geometry(&shell);
    let bounds = geometry.pieces()[0].bounds;
    assert_close(bounds.min.x, press.x, 1e-3);
    assert_close(bounds.min.y, press.y, 1e-3);
}

/// A click on a segment with the perpendicular line tool picks it as the source, and confirming
/// adds the line to its piece.
#[test]
fn the_perpendicular_tool_picks_a_segment_on_the_canvas() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.click("Perpendicular Line");
    shell.canvas_click(dvec2(100.0, 0.0));
    shell.click("Confirm");
    let geometry = pattern_geometry(&shell);
    assert_eq!(geometry.pieces()[0].internals.len(), 1);
    assert_eq!(undo_len(&shell), 2);
}

/// A click that finds no segment sends nothing, so the perpendicular tool keeps waiting.
#[test]
fn a_missed_pick_leaves_the_perpendicular_tool_waiting() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.click("Perpendicular Line");
    shell.canvas_click(dvec2(100.0, 50.0));
    assert!(shell.app().session().active_tool().is_some());
    assert!(!shell.has("Confirm"));
}
