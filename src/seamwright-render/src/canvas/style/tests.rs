// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the palette and display options.

use super::{CanvasPalette, DisplayOptions, PieceStyle, Rgba, random_fill};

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

/// The eleven colours drawn on a piece, each with its role name.
fn drawn_colours(palette: &CanvasPalette) -> [(&'static str, Rgba); 11] {
    [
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
    ]
}

/// Every colour drawn on a piece keeps a contrast of at least 3 to 1 against the piece fill.
#[test]
fn colours_drawn_on_a_piece_contrast_with_its_fill() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        for (role, colour) in drawn_colours(&palette) {
            let ratio = contrast(colour, palette.piece_fill);
            assert!(ratio >= 3.0, "{name} {role}: {ratio}");
        }
    }
}

/// The monochrome fill is at least 20 lightness units away from the background.
#[test]
fn the_monochrome_fill_stands_apart_from_the_background() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        let gap = (lightness(palette.mono_fill) - lightness(palette.background)).abs();
        assert!(gap >= 20.0, "{name}: {gap}");
    }
}

/// The random colour fill of every hue is at least 20 lightness units away from the background.
#[test]
fn the_random_fill_of_every_hue_stands_apart_from_the_background() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        for hue in 0..360 {
            let fill = random_fill(hue, &palette);
            let gap = (lightness(fill) - lightness(palette.background)).abs();
            assert!(gap >= 20.0, "{name} hue {hue}: {gap}");
        }
    }
}

/// Every colour drawn on a piece keeps a contrast of at least 3 to 1 against the monochrome fill
/// and against the random colour fill of every hue.
#[test]
fn colours_drawn_on_a_piece_contrast_with_the_monochrome_and_random_fills() {
    for (name, palette) in [
        ("light", CanvasPalette::light()),
        ("dark", CanvasPalette::dark()),
    ] {
        for (role, colour) in drawn_colours(&palette) {
            let ratio = contrast(colour, palette.mono_fill);
            assert!(ratio >= 3.0, "{name} {role} on monochrome: {ratio}");
            for hue in 0..360 {
                let ratio = contrast(colour, random_fill(hue, &palette));
                assert!(ratio >= 3.0, "{name} {role} on hue {hue}: {ratio}");
            }
        }
    }
}

/// Hues 120 degrees apart give different fills, and a hue always gives the same fill.
#[test]
fn random_fills_of_distant_hues_differ() {
    for palette in [CanvasPalette::light(), CanvasPalette::dark()] {
        for hue in 0..240 {
            let fill = random_fill(hue, &palette);
            assert_ne!(fill, random_fill(hue + 120, &palette));
            assert_eq!(fill, random_fill(hue, &palette));
        }
    }
}
