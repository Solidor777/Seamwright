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

/// CIE 1976 L* of an opaque colour, from its relative luminance Y (CIE 15:2004).
fn lightness(colour: Rgba) -> f64 {
    let y = luminance(colour);
    if y > 216.0 / 24389.0 {
        116.0 * y.cbrt() - 16.0
    } else {
        y * 24389.0 / 27.0
    }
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

/// Both palettes fill a piece at least 20 lightness units away from the background.
#[test]
fn the_piece_fill_stands_apart_from_the_background() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        let gap = (lightness(palette.piece_fill) - lightness(palette.background)).abs();
        assert!(gap >= 20.0, "{name}: {gap}");
    }
}

/// Every colour drawn on a piece keeps a contrast of at least 3 to 1 against the piece fill.
#[test]
fn colours_drawn_on_a_piece_contrast_with_its_fill() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        for (role, colour) in [
            ("outline", palette.outline),
            ("internal", palette.internal),
            ("hole", palette.hole),
            ("selection", palette.selection),
            ("hover", palette.hover),
            ("handle", palette.handle),
            ("text", palette.text),
            ("locked", palette.locked),
            ("warning", palette.warning),
            ("guide", palette.guide),
            ("snap", palette.snap),
        ] {
            let ratio = contrast(colour, palette.piece_fill);
            assert!(ratio >= 3.0, "{name} {role}: {ratio}");
        }
    }
}
