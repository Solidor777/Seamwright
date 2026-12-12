// SPDX-License-Identifier: GPL-3.0-only
//! Tests for display units: conversion, round trips, decimals, suffixes and ids.

use super::*;

/// Lengths and angles convert both ways, and a plain number is left as it is.
#[test]
fn lengths_and_angles_convert_between_display_and_stored_units() {
    let inch = DisplayUnits {
        length: LengthUnit::Inch,
        angle: AngleUnit::Degree,
    };
    assert_eq!(inch.to_display(Unit::Millimetre, 25.4), 1.0);
    assert_eq!(inch.from_display(Unit::Millimetre, 2.0), 50.8);
    let cm = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Radian,
    };
    assert_eq!(cm.to_display(Unit::Millimetre, 123.0), 12.3);
    assert_eq!(cm.to_display(Unit::Radian, 1.5), 1.5);
    assert!((inch.to_display(Unit::Radian, std::f64::consts::PI) - 180.0).abs() < 1e-12);
    assert!((inch.from_display(Unit::Radian, 90.0) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(inch.to_display(Unit::Dimensionless, 0.5), 0.5);
}

/// Converting a stored length to each display unit and back gives the stored length.
#[test]
fn a_round_trip_through_display_units_keeps_the_stored_value() {
    for length in LengthUnit::ALL {
        let u = DisplayUnits {
            length,
            angle: AngleUnit::Degree,
        };
        for v in [0.1, 12.345678, 999.9] {
            let back = u.from_display(Unit::Millimetre, u.to_display(Unit::Millimetre, v));
            assert!((back - v).abs() < 1e-9);
        }
    }
}

/// The decimals and suffix follow the display unit, and an id reads back as its unit.
#[test]
fn decimals_suffixes_and_ids_follow_the_unit() {
    let mm = DisplayUnits::default();
    assert_eq!(
        (mm.decimals(Unit::Millimetre), mm.suffix(Unit::Millimetre)),
        (2, "mm")
    );
    assert_eq!(
        (mm.decimals(Unit::Radian), mm.suffix(Unit::Radian)),
        (2, "°")
    );
    assert_eq!(
        (
            mm.decimals(Unit::Dimensionless),
            mm.suffix(Unit::Dimensionless)
        ),
        (3, "")
    );
    let other = DisplayUnits {
        length: LengthUnit::Inch,
        angle: AngleUnit::Radian,
    };
    assert_eq!(
        (
            other.decimals(Unit::Millimetre),
            other.suffix(Unit::Millimetre)
        ),
        (4, "in")
    );
    assert_eq!(
        (other.decimals(Unit::Radian), other.suffix(Unit::Radian)),
        (4, "rad")
    );
    for unit in LengthUnit::ALL {
        assert_eq!(LengthUnit::from_id(unit.id()), Some(unit));
    }
    for unit in AngleUnit::ALL {
        assert_eq!(AngleUnit::from_id(unit.id()), Some(unit));
    }
    assert_eq!(AngleUnit::from_id("grad"), None);
}

/// A shown number has the unit's decimals, then a space and the suffix when there is one.
#[test]
fn display_number_shows_decimals_and_suffix() {
    let cm = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    assert_eq!(display_number(&cm, Unit::Millimetre, 123.4), "12.340 cm");
    assert_eq!(
        display_number(&cm, Unit::Radian, std::f64::consts::PI),
        "180.00 °"
    );
    assert_eq!(display_number(&cm, Unit::Dimensionless, 0.5), "0.500");
}

/// A strength in newtons per metre shows as it is stored, with its symbol and three decimals, under
/// every length and angle unit.
#[test]
fn a_newton_per_metre_value_shows_unconverted_with_its_symbol() {
    for length in LengthUnit::ALL {
        for angle in AngleUnit::ALL {
            let units = DisplayUnits { length, angle };
            assert_eq!(units.to_display(Unit::NewtonPerMetre, 250.0), 250.0);
            assert_eq!(units.from_display(Unit::NewtonPerMetre, 250.0), 250.0);
            assert_eq!(units.suffix(Unit::NewtonPerMetre), "N/m");
            assert_eq!(
                units.decimals(Unit::NewtonPerMetre),
                units.decimals(Unit::Dimensionless)
            );
            assert_eq!(
                crate::units::display_number(&units, Unit::NewtonPerMetre, 250.0),
                "250.000 N/m"
            );
        }
    }
}
