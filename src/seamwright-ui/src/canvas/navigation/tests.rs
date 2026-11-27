// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the canvas navigation maths.

use egui::{Rect, pos2, vec2};

use super::{ACTUAL_ZOOM, WheelUnit, autopan_delta, wheel_factor, wheel_pan};

/// Asserts that `a` and `b` differ by at most `tolerance`.
fn assert_close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} differs from {b}");
}

/// A notch gives 1.2, a smooth scroll of 100 points gives exp(0.25) and a page gives three
/// notches.
#[test]
fn wheel_factors_by_unit() {
    assert_close(wheel_factor(WheelUnit::Line, 1.0), 1.2, 1e-12);
    assert_close(wheel_factor(WheelUnit::Point, 100.0), 0.25f64.exp(), 1e-12);
    assert_close(wheel_factor(WheelUnit::Page, 1.0), 1.2f64.powi(3), 1e-12);
    assert_close(wheel_factor(WheelUnit::Line, -1.0), 1.0 / 1.2, 1e-12);
}

/// A panning wheel moves a point unit as given, a line unit by 40 points and a page by the
/// page height.
#[test]
fn a_panning_wheel_scrolls_by_unit() {
    let delta = vec2(0.0, 2.0);
    assert_eq!(wheel_pan(WheelUnit::Point, delta, 500.0), vec2(0.0, 2.0));
    assert_eq!(wheel_pan(WheelUnit::Line, delta, 500.0), vec2(0.0, 80.0));
    assert_eq!(wheel_pan(WheelUnit::Page, delta, 500.0), vec2(0.0, 1000.0));
}

/// The actual size is 96 points per 25.4 millimetres.
#[test]
fn actual_zoom_is_96_points_per_inch() {
    assert_close(ACTUAL_ZOOM * 25.4, 96.0, 1e-12);
}

/// The speed is zero 25 points inside, 6 points per frame 12 points from the top edge, and the
/// signs move the content away from the nearest edge.
#[test]
fn autopan_speed_grows_toward_the_edge() {
    let rect = Rect::from_min_max(pos2(100.0, 50.0), pos2(500.0, 350.0));
    assert_eq!(autopan_delta(rect, pos2(300.0, 75.0)), vec2(0.0, 0.0));
    assert_eq!(autopan_delta(rect, pos2(300.0, 62.0)), vec2(0.0, 6.0));
    assert_eq!(autopan_delta(rect, pos2(300.0, 338.0)), vec2(0.0, -6.0));
    assert_eq!(autopan_delta(rect, pos2(112.0, 200.0)), vec2(6.0, 0.0));
    assert_eq!(autopan_delta(rect, pos2(488.0, 200.0)), vec2(-6.0, 0.0));
    assert_eq!(autopan_delta(rect, pos2(112.0, 62.0)), vec2(6.0, 6.0));
}

/// A pointer outside the rectangle pans at the speed of the edge and no faster.
#[test]
fn autopan_speed_is_capped_at_the_edge() {
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
    assert_eq!(autopan_delta(rect, pos2(200.0, -500.0)), vec2(0.0, 12.0));
    assert_eq!(autopan_delta(rect, pos2(200.0, 0.0)), vec2(0.0, 12.0));
}
