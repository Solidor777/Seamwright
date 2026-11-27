// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the pattern errors and their messages.

use super::*;
use crate::fixtures::p as pn;

/// One value of every variant, in variant order.
fn every_variant() -> Vec<PatternError> {
    let id = ObjectId::from_raw(7).unwrap();
    vec![
        PatternError::WrongKind {
            object: id,
            expected: "point",
        },
        PatternError::MissingObject(id),
        PatternError::BadValue {
            object: id,
            param: "at",
        },
        PatternError::BrokenChain {
            contour: id,
            index: 2,
        },
        PatternError::EmptyContour(id),
        PatternError::OpenOutline(id),
        PatternError::NotAnOutline(id),
        PatternError::OwnedTwice(id),
        PatternError::OpenHole(id),
        PatternError::OutsideOutline(id),
        PatternError::Geometry {
            object: id,
            error: GeomError::NonFinite,
        },
        PatternError::TooFewPoints {
            needed: 3,
            found: 2,
        },
        PatternError::ListLengthMismatch { param: "via" },
        PatternError::Locked(id),
        PatternError::NothingSelected,
        PatternError::NoPiece,
        PatternError::NoIntersection,
        PatternError::OutOfRange { what: "length" },
        PatternError::ConvertFirst(id),
        PatternError::NotCurved(id),
        PatternError::SpiralOverlap,
        PatternError::NotOnContour(id),
        PatternError::WouldDegenerate(id),
        PatternError::ClipboardEmpty,
    ]
}

/// A message carries a stable key and arguments named after the error's fields.
#[test]
fn pattern_error_messages_use_stable_keys() {
    let id = ObjectId::from_raw(7).unwrap();
    let m = PatternError::Locked(id).message();
    assert_eq!(m.key().to_string(), "pattern.error_locked");
    assert_eq!(m.args().get(&pn("object")), Some(&Value::Ref(Some(id))));
    assert_eq!(
        PatternError::TooFewPoints {
            needed: 3,
            found: 2
        }
        .message()
        .args()
        .get(&pn("needed")),
        Some(&Value::Int(3))
    );
    assert!(PatternError::english("error_locked").is_some());
}

/// A geometry error passes its display text as the detail argument.
#[test]
fn a_geometry_error_message_carries_the_detail_text() {
    let id = ObjectId::from_raw(7).unwrap();
    let error = GeomError::Degenerate {
        what: "zero_length",
    };
    let m = PatternError::Geometry {
        object: id,
        error: error.clone(),
    }
    .message();
    assert_eq!(
        m.args().get(&pn("detail")),
        Some(&Value::Text(error.to_string()))
    );
}

/// Every key has English text, the keys are distinct, and each variant's key is listed in order.
#[test]
fn every_error_key_has_english_text() {
    for key in ERROR_KEYS {
        assert!(PatternError::english(key).is_some(), "{key}");
    }
    let distinct: std::collections::BTreeSet<_> = ERROR_KEYS.iter().collect();
    assert_eq!(distinct.len(), ERROR_KEYS.len());
    let variants = every_variant();
    assert_eq!(variants.len(), ERROR_KEYS.len());
    for (error, key) in variants.iter().zip(ERROR_KEYS) {
        assert_eq!(error.key(), *key);
    }
    assert_eq!(PatternError::english("locked"), None);
}
