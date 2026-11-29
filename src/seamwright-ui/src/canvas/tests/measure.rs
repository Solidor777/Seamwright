// SPDX-License-Identifier: GPL-3.0-only
//! Tests of measure mode and the internal distance display.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::measure::{DistanceMode, internal_distances};

use super::{assert_close, assert_point_close};
use crate::canvas::CanvasSettings;
use crate::canvas::measure::dimensions;
use crate::fixtures::{Shell, pattern_geometry, undo_len};

/// Creates a 100 by 50 millimetre rectangle piece, zooms to fit it and switches to measure mode.
fn measuring_a_rectangle() -> Shell {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command("canvas.zoom_fit");
    shell.press("M");
    shell
}

/// Two clicks on corners of a rectangle read the straight distance and both lengths along the
/// outline, and change nothing in the document.
#[test]
fn measure_mode_reads_distance_and_along_lengths() {
    let mut shell = measuring_a_rectangle();
    let undo = undo_len(&shell);
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(100.0, 0.0));
    let (distance, along) = shell.app().canvas_status().unwrap().measurement.unwrap();
    assert_close(distance, 100.0, 1e-6);
    let along = along.unwrap();
    let mut lengths = [along.forward, along.backward.unwrap()];
    lengths.sort_by(f64::total_cmp);
    assert_close(lengths[0], 100.0, 1e-6);
    assert_close(lengths[1], 200.0, 1e-6);
    assert_eq!(undo_len(&shell), undo);
}

/// A third click starts a new measurement and Escape forgets it.
#[test]
fn a_third_click_restarts_and_escape_clears() {
    let mut shell = measuring_a_rectangle();
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(100.0, 0.0));
    shell.canvas_click(dvec2(100.0, 50.0));
    assert!(shell.app().canvas_status().unwrap().measurement.is_none());
    shell.canvas_click(dvec2(0.0, 50.0));
    let (distance, _) = shell.app().canvas_status().unwrap().measurement.unwrap();
    assert_close(distance, 100.0, 1e-6);
    shell.press("Escape");
    assert!(shell.app().canvas_status().unwrap().measurement.is_none());
}

/// The internal distance command stores its mode in the settings and changes no document.
#[test]
fn the_internal_distance_display_is_a_setting() {
    let mut shell = measuring_a_rectangle();
    let undo = undo_len(&shell);
    shell.run_pattern(
        "canvas.set_distance_display",
        &[("mode", Value::Choice("centre".to_owned()))],
    );
    let expected = CanvasSettings {
        distance_display: Some(DistanceMode::ToCentre),
        ..CanvasSettings::default()
    };
    assert_eq!(shell.app().canvas_settings(), expected);
    assert_eq!(undo_len(&shell), undo);
}

/// Each drawn dimension line of an internal triangle starts at the extreme point of the triangle
/// on its side and has the length its label states. The outline is 200 by 100 millimetres and the
/// triangle has the vertices (30, 20), (90, 40) and (50, 70), so the left and bottom lines start
/// at (30, 20), the right line at (90, 40) and the top line at (50, 70).
#[test]
fn dimension_lines_start_at_the_extreme_points_and_have_their_labelled_length() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let vertices = Value::List(
        [(30.0, 20.0), (90.0, 40.0), (50.0, 70.0)]
            .iter()
            .map(|(x, y)| Value::Point(dvec2(*x, *y)))
            .collect(),
    );
    shell.run_pattern("pattern.add_internal_polygon", &[("vertices", vertices)]);
    let geometry = pattern_geometry(&shell);
    let triangle = geometry.pieces()[0].internals[0].id;
    let lines = dimensions(&geometry, &[triangle], DistanceMode::ToOutline);
    let expected = [
        (dvec2(30.0, 20.0), dvec2(0.0, 20.0), 30.0),
        (dvec2(90.0, 40.0), dvec2(200.0, 40.0), 110.0),
        (dvec2(50.0, 70.0), dvec2(50.0, 100.0), 30.0),
        (dvec2(30.0, 20.0), dvec2(30.0, 0.0), 20.0),
    ];
    assert_eq!(lines.len(), expected.len());
    for (line, (from, to, length)) in lines.iter().zip(expected) {
        assert_point_close(line.from, from, 1e-9);
        assert_point_close(line.to, to, 1e-9);
        assert_close(line.length, length, 1e-9);
    }
}

/// The vertices of a pentagon whose left and right walls are 4 millimetres tall, as a command
/// parameter.
fn pentagon_vertices() -> Value {
    Value::List(
        [
            (50.0, 30.0),
            (60.0, 30.0),
            (60.0, 34.0),
            (55.0, 40.0),
            (50.0, 34.0),
        ]
        .iter()
        .map(|(x, y)| Value::Point(dvec2(*x, *y)))
        .collect(),
    )
}

/// Each drawn dimension line of an internal pentagon starts where `internal_distances` starts
/// that side: at the middle of the wall on the left and right, at the middle of the bottom edge
/// and at the top vertex, and its far end lies on the outline.
#[test]
fn dimension_lines_of_a_flat_sided_shape_start_at_the_middle_of_the_edge() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_pattern(
        "pattern.add_internal_polygon",
        &[("vertices", pentagon_vertices())],
    );
    let geometry = pattern_geometry(&shell);
    let pentagon = geometry.pieces()[0].internals[0].id;
    let lines = dimensions(&geometry, &[pentagon], DistanceMode::ToOutline);
    let distances = internal_distances(&geometry, pentagon, DistanceMode::ToOutline).unwrap();
    let expected = [
        (dvec2(50.0, 32.0), dvec2(0.0, 32.0), distances.left),
        (dvec2(60.0, 32.0), dvec2(200.0, 32.0), distances.right),
        (dvec2(55.0, 40.0), dvec2(55.0, 100.0), distances.top),
        (dvec2(55.0, 30.0), dvec2(55.0, 0.0), distances.bottom),
    ];
    assert_eq!(lines.len(), expected.len());
    for (line, (from, to, length)) in lines.iter().zip(expected) {
        assert_point_close(line.from, from, 1e-9);
        assert_point_close(line.to, to, 1e-9);
        assert_close(line.length, length.unwrap(), 1e-9);
    }
}

/// Each drawn dimension line of an internal ellipse starts at the exact extreme of the ellipse on
/// its side and ends at the length `internal_distances` reports.
#[test]
fn dimension_lines_of_an_ellipse_start_at_its_extremes() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let ellipse = [("width", Value::mm(60.0)), ("height", Value::mm(30.0))];
    shell.run_pattern("pattern.add_internal_ellipse", &ellipse);
    let geometry = pattern_geometry(&shell);
    let id = geometry.pieces()[0].internals[0].id;
    let bounds = geometry.contour(id).unwrap().path.bounds();
    let centre = bounds.centre();
    let distances = internal_distances(&geometry, id, DistanceMode::ToOutline).unwrap();
    let lines = dimensions(&geometry, &[id], DistanceMode::ToOutline);
    let expected = [
        (dvec2(bounds.min.x, centre.y), distances.left),
        (dvec2(bounds.max.x, centre.y), distances.right),
        (dvec2(centre.x, bounds.max.y), distances.top),
        (dvec2(centre.x, bounds.min.y), distances.bottom),
    ];
    assert_eq!(lines.len(), expected.len());
    for (line, (from, length)) in lines.iter().zip(expected) {
        assert_point_close(line.from, from, 1e-4);
        assert_close(line.length, length.unwrap(), 1e-9);
    }
}
