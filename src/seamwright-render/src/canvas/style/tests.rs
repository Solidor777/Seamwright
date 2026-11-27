// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the palette and display options.

use super::{CanvasPalette, DisplayOptions, PieceStyle, Rgba};

/// The relative luminance of an opaque colour (sRGB, Rec. 709 weights).
fn luminance(c: Rgba) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.0[0]) + 0.7152 * lin(c.0[1]) + 0.0722 * lin(c.0[2])
}

/// The contrast ratio of two opaque colours.
fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The outline and text colours read against the background in both palettes.
#[test]
fn outlines_contrast_with_the_background() {
    for palette in [CanvasPalette::light(), CanvasPalette::dark()] {
        assert!(contrast(palette.outline, palette.background) >= 4.5);
        assert!(contrast(palette.text, palette.background) >= 4.5);
    }
}

/// The default options show names only, with opaque fills.
#[test]
fn default_options_are_opaque_with_names() {
    let options = DisplayOptions::default();
    assert_eq!(options.style, PieceStyle::Opaque);
    assert!(!options.show_vertices && options.show_names && !options.show_lengths);
}
