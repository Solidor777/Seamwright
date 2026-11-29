// SPDX-License-Identifier: GPL-3.0-only
//! Tests of measure mode and the internal distance display.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::measure::DistanceMode;

use super::assert_close;
use crate::canvas::CanvasSettings;
use crate::fixtures::{Shell, undo_len};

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
