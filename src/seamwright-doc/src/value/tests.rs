// SPDX-License-Identifier: GPL-3.0-only
//! Tests for values, units and blobs.

use super::*;

/// The 3D point and the rotation name their types.
#[test]
fn point3_and_rotation_have_their_type_names() {
    assert_eq!(Value::Point3(glam::DVec3::ZERO).type_name(), "point3");
    assert_eq!(Value::Rotation(glam::DVec3::ZERO).type_name(), "rotation");
}

/// The number constructors attach the unit their name states.
#[test]
fn constructors_carry_units() {
    assert_eq!(
        Value::mm(12.5),
        Value::Number {
            value: 12.5,
            unit: Unit::Millimetre
        }
    );
    assert_eq!(
        Value::rad(0.5),
        Value::Number {
            value: 0.5,
            unit: Unit::Radian
        }
    );
    assert_eq!(Value::number(2.0).type_name(), "number");
    assert_eq!(Unit::Millimetre.symbol(), "mm");
    assert_eq!(Unit::Dimensionless.symbol(), "");
}

/// The newton-per-metre unit names itself `N/m`.
#[test]
fn newton_per_metre_has_the_symbol_n_per_m() {
    assert_eq!(Unit::NewtonPerMetre.symbol(), "N/m");
}

/// Two blobs with the same bytes are equal, whichever allocation holds them.
#[test]
fn blobs_compare_by_content() {
    assert_eq!(Blob::new(vec![1, 2]), Blob::new(vec![1, 2]));
    assert_eq!(Blob::new(vec![1, 2]).bytes(), &[1, 2]);
    assert!(Blob::new(Vec::new()).is_empty());
}
