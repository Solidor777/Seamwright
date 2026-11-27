// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the overlay scene.

use glam::{DVec2, dvec2};

use super::{OverlayInput, RubberBand, build_overlay};
use crate::canvas::{CanvasPalette, Viewport};
use crate::fixtures::{geometry_and, rect_piece};

/// An empty input draws nothing; a selected piece and a box band draw the outline, the box
/// outline and the box fill.
#[test]
fn the_overlay_highlights_selection_hover_and_rubber_band() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)));
    let v = Viewport::new(dvec2(200.0, 200.0));
    let empty = build_overlay(&g, &v, &OverlayInput::default(), &CanvasPalette::light());
    assert!(empty.lines.is_empty() && empty.fills.is_empty());
    let input = OverlayInput {
        selection: vec![piece],
        rubber_band: Some(RubberBand::Box {
            from: DVec2::ZERO,
            to: dvec2(5.0, 5.0),
        }),
        ..OverlayInput::default()
    };
    let o = build_overlay(&g, &v, &input, &CanvasPalette::light());
    assert_eq!(o.lines.len(), 8);
    assert_eq!(o.fills.len(), 6);
}
