// SPDX-License-Identifier: GPL-3.0-only
//! Tests of guides on the canvas: placing one from a ruler, dragging one, and snapping to one.

use egui::Modifiers;
use glam::{DVec2, dvec2};
use seamwright_doc::Value;
use seamwright_doc::pattern::GuideView;

use super::assert_close;
use crate::fixtures::{Shell, pattern_geometry, undo_len};

/// The guides of the active document.
fn guides(shell: &Shell) -> Vec<GuideView> {
    pattern_geometry(shell).guides().to_vec()
}

/// The pattern position that lies at the canvas-local point `x`, `y` in points.
fn at_local(shell: &Shell, x: f64, y: f64) -> DVec2 {
    let view = shell.app().canvas_status().unwrap().view;
    view.to_world(dvec2(x, y))
}

/// Adds a horizontal guide at `y` millimetres.
fn add_horizontal(shell: &mut Shell, y: f64) {
    shell.run_pattern(
        "pattern.add_guide",
        &[("origin", Value::Point(dvec2(0.0, y)))],
    );
}

/// A drag from the top ruler into the canvas places a horizontal guide at the release height, in
/// one undo step.
#[test]
fn dragging_from_the_top_ruler_adds_a_horizontal_guide() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 500.0);
    let before = (guides(&shell).len(), undo_len(&shell));
    let from = at_local(&shell, 120.0, 10.0);
    let to = at_local(&shell, 120.0, 200.0);
    shell.canvas_drag(from, to, Modifiers::default());
    let all = guides(&shell);
    assert_eq!(all.len(), before.0 + 1);
    let placed = all.iter().max_by_key(|guide| guide.id).unwrap();
    assert_close(placed.angle, 0.0, 1e-12);
    assert_close(placed.origin.y, to.y, 1e-6);
    assert_eq!(undo_len(&shell), before.1 + 1);
}

/// A drag from the left ruler places a vertical guide, and a release back on the ruler places
/// none.
#[test]
fn the_left_ruler_places_vertical_guides_and_a_release_on_a_ruler_places_none() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 500.0);
    let before = guides(&shell).len();
    let from = at_local(&shell, 10.0, 120.0);
    let to = at_local(&shell, 220.0, 120.0);
    shell.canvas_drag(from, to, Modifiers::default());
    let placed = guides(&shell)
        .into_iter()
        .max_by_key(|guide| guide.id)
        .unwrap();
    assert_close(placed.angle, std::f64::consts::FRAC_PI_2, 1e-12);
    assert_close(placed.origin.x, to.x, 1e-6);
    let count = guides(&shell).len();
    let back = at_local(&shell, 10.0, 300.0);
    shell.canvas_drag(from, back, Modifiers::default());
    assert_eq!(guides(&shell).len(), count);
    assert_eq!(count, before + 1);
}

/// With Shift the placed guide lands on a ruler tick.
#[test]
fn shift_places_a_guide_on_a_ruler_tick() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 500.0);
    let from = at_local(&shell, 120.0, 10.0);
    let to = at_local(&shell, 120.0, 203.0);
    shell.canvas_drag(from, to, Modifiers::SHIFT);
    let placed = guides(&shell)
        .into_iter()
        .max_by_key(|guide| guide.id)
        .unwrap();
    let ticks = placed.origin.y / 10.0;
    assert_close(ticks, ticks.round(), 1e-9);
    assert!((placed.origin.y - to.y).abs() <= 10.0);
}

/// The height of the guide that a Shift drag from the top ruler places, in millimetres.
fn shifted_guide_height(shell: &mut Shell) -> f64 {
    let from = at_local(shell, 120.0, 10.0);
    let to = at_local(shell, 120.0, 203.0);
    shell.canvas_drag(from, to, Modifiers::SHIFT);
    guides(shell)
        .into_iter()
        .max_by_key(|guide| guide.id)
        .unwrap()
        .origin
        .y
}

/// Dragging the corner square moves the ruler origin, which the ticks a guide snaps to count
/// from, and double-clicking the square returns it to the pattern origin.
#[test]
fn the_corner_square_sets_and_resets_the_ruler_origin() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 500.0);
    let corner = at_local(&shell, 10.0, 10.0);
    let origin = at_local(&shell, 200.0, 313.0);
    assert!((origin.y / 10.0).fract().abs() > 0.05);
    shell.canvas_drag(corner, origin, Modifiers::default());
    let moved = shifted_guide_height(&mut shell);
    assert_close(
        (moved - origin.y) / 10.0,
        ((moved - origin.y) / 10.0).round(),
        1e-9,
    );
    shell.canvas_double_click(corner);
    let reset = shifted_guide_height(&mut shell);
    assert_close(reset / 10.0, (reset / 10.0).round(), 1e-9);
}

/// Releasing a dragged guide over a ruler cancels the drag and deletes the guide, in one undo
/// step.
#[test]
fn dragging_a_guide_off_the_canvas_deletes_it() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 40.0);
    let before = undo_len(&shell);
    let from = dvec2(60.0, 40.0);
    let to = at_local(&shell, 300.0, 10.0);
    shell.canvas_drag(from, to, Modifiers::default());
    assert!(guides(&shell).is_empty());
    assert_eq!(undo_len(&shell), before + 1);
}

/// An unlocked guide follows a drag along its normal in one undo step; a locked guide ignores
/// the same drag.
#[test]
fn locked_guides_refuse_drags() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 40.0);
    let before = undo_len(&shell);
    shell.canvas_drag(dvec2(60.0, 40.0), dvec2(90.0, 70.0), Modifiers::default());
    assert_close(guides(&shell)[0].origin.y, 70.0, 1e-6);
    assert_eq!(undo_len(&shell), before + 1);
    let guide = guides(&shell)[0].id;
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![guide]))]);
    let locked = undo_len(&shell);
    shell.canvas_drag(dvec2(60.0, 70.0), dvec2(90.0, 100.0), Modifiers::default());
    assert_close(guides(&shell)[0].origin.y, 70.0, 1e-9);
    assert_eq!(undo_len(&shell), locked);
}

/// With only guide snapping on, the first click of a polygon 1 mm from a guide lands on it.
#[test]
fn guides_snap_tool_clicks() {
    let mut shell = Shell::start();
    add_horizontal(&mut shell, 30.0);
    let settings = shell.app().canvas_settings();
    for (on, command) in [
        (settings.snap_grid, "canvas.toggle_grid_snap"),
        (settings.smart_guides, "canvas.toggle_smart_guides"),
        (!settings.snap_guides, "canvas.toggle_guide_snap"),
    ] {
        if on {
            shell.run_pattern(command, &[]);
        }
    }
    shell.press("P");
    shell.canvas_click(dvec2(20.0, 31.0));
    shell.canvas_click(dvec2(60.0, 10.0));
    shell.canvas_click(dvec2(40.0, -10.0));
    shell.press("Enter");
    let geometry = pattern_geometry(&shell);
    let polygon = geometry.pieces().first().unwrap();
    let first = geometry.point(polygon.outline.vertices()[0]).unwrap();
    assert_close(first.x, 20.0, 1e-6);
    assert_close(first.y, 30.0, 1e-6);
}
