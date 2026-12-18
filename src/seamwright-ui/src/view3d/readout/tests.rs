// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the drag readout text.

use std::f64::consts::{FRAC_PI_4, FRAC_PI_6};

use seamwright_render::view3d::DragAmount;

use super::readout_text;
use crate::strings::{Strings, builtin_tables};
use crate::units::{AngleUnit, DisplayUnits, LengthUnit};

/// The English strings.
fn english() -> Strings {
    Strings::new(builtin_tables().unwrap(), "en").unwrap()
}

/// An arrow amount reads as a signed length.
#[test]
fn an_arrow_amount_reads_as_a_signed_length() {
    let (strings, units) = (english(), DisplayUnits::default());
    assert_eq!(
        readout_text(&strings, &units, DragAmount::Along(-125.0)),
        "-125.00 mm"
    );
}

/// An amount that shows as zero has no sign, however small and however it came to be negative; one
/// that shows a digit keeps it.
#[test]
fn a_zero_amount_has_no_sign() {
    let (strings, units) = (english(), DisplayUnits::default());
    for amount in [
        DragAmount::Along(-0.0),
        DragAmount::Along(-0.004),
        DragAmount::Moved(-0.0),
    ] {
        assert_eq!(readout_text(&strings, &units, amount), "0.00 mm");
    }
    for amount in [DragAmount::Turned(-0.0), DragAmount::Turned(-0.00001)] {
        assert_eq!(readout_text(&strings, &units, amount), "0.00 °");
    }
    assert_eq!(
        readout_text(&strings, &units, DragAmount::Along(-0.01)),
        "-0.01 mm"
    );
}

/// A plane amount reads as a length.
#[test]
fn a_plane_amount_reads_as_a_length() {
    let (strings, units) = (english(), DisplayUnits::default());
    assert_eq!(
        readout_text(&strings, &units, DragAmount::Moved(125.0)),
        "125.00 mm"
    );
}

/// A ring amount reads as degrees.
#[test]
fn a_ring_amount_reads_as_degrees() {
    let (strings, units) = (english(), DisplayUnits::default());
    assert_eq!(
        readout_text(&strings, &units, DragAmount::Turned(FRAC_PI_4)),
        "45.00 °"
    );
}

/// A scale amount reads as a factor.
#[test]
fn a_scale_amount_reads_as_a_factor() {
    let (strings, units) = (english(), DisplayUnits::default());
    assert_eq!(
        readout_text(&strings, &units, DragAmount::Factor(1.25)),
        "× 1.250"
    );
}

/// Lengths and angles follow the display units.
#[test]
fn the_readout_follows_the_display_units() {
    let (strings, other) = (
        english(),
        DisplayUnits {
            length: LengthUnit::Centimetre,
            angle: AngleUnit::Radian,
        },
    );
    assert_eq!(
        readout_text(&strings, &other, DragAmount::Along(50.0)),
        "5.000 cm"
    );
    assert_eq!(
        readout_text(&strings, &other, DragAmount::Turned(FRAC_PI_6)),
        "0.5236 rad"
    );
}
