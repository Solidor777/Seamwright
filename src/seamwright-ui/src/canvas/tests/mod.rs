// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pattern canvas: its panel, its view commands, its navigation and its settings.

use glam::DVec2;

mod at_pointer;
mod bar;
mod bodice;
mod checks;
mod clipboard;
mod curves;
mod delete;
mod exit;
mod explain;
mod grid;
mod guides;
mod measure;
mod navigation;
mod points;
mod seams;
mod selection;
mod snapping;
mod stays;
mod tools;
mod transform;
mod transform_panel;
mod view;
mod walk;

/// Asserts that `a` and `b` differ by at most `tolerance`.
fn assert_close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} differs from {b}");
}

/// Asserts that every coordinate of `a` and `b` differs by at most `tolerance`.
fn assert_point_close(a: DVec2, b: DVec2, tolerance: f64) {
    assert!(a.abs_diff_eq(b, tolerance), "{a} differs from {b}");
}
