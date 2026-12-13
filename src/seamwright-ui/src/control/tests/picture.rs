// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pictures of the window.

use egui::{Color32, ColorImage, Rect, pos2};
use seamwright_cmd::control::{ControlError, ControlRequest};

use super::call;
use crate::control::picture::crop;
use crate::fixtures::Shell;

/// A panel's picture is the part of the window image its rectangle covers, in image pixels.
#[test]
fn a_panel_picture_is_the_panels_part_of_the_window() {
    let image = ColorImage::filled([800, 400], Color32::RED);
    let rect = Rect::from_min_max(pos2(50.0, 20.0), pos2(150.0, 70.0));
    let crop = crop(&image, rect, 2.0);
    assert_eq!((crop.width(), crop.height()), (200, 100));
}

/// A rectangle that reaches past the image is cut at its edge.
#[test]
fn a_panel_picture_ends_at_the_window_edge() {
    let image = ColorImage::filled([100, 100], Color32::RED);
    let rect = Rect::from_min_max(pos2(50.0, 50.0), pos2(500.0, 500.0));
    let crop = crop(&image, rect, 1.0);
    assert_eq!((crop.width(), crop.height()), (50, 50));
}

/// The harness has no renderer, so the window cannot be drawn into an image and the call is
/// refused once the wait for the picture runs out.
#[test]
fn a_picture_that_cannot_be_drawn_is_refused() {
    let mut shell = Shell::start();
    let refused = call(&mut shell, ControlRequest::Picture { panel: None });
    assert!(matches!(refused, Err(ControlError::Refused(_))));
}
