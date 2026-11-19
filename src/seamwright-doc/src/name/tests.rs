// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the validated name types.

use super::*;

/// A namespace may hold lowercase letters, digits and underscores.
#[test]
fn namespace_accepts_lowercase_digits_and_underscore() {
    assert_eq!(
        Namespace::new("pattern_2").map(|n| n.as_str().to_owned()),
        Ok("pattern_2".to_owned())
    );
}

/// Each way a namespace can be malformed gives its own error.
#[test]
fn namespace_rejects_bad_text() {
    assert_eq!(Namespace::new(""), Err(NameError::Empty));
    assert_eq!(
        Namespace::new("Pattern"),
        Err(NameError::BadStart { found: 'P' })
    );
    assert_eq!(
        Namespace::new("9x"),
        Err(NameError::BadStart { found: '9' })
    );
    assert_eq!(
        Namespace::new("a-b"),
        Err(NameError::BadChar {
            index: 1,
            found: '-'
        })
    );
    assert_eq!(
        Namespace::new(&"a".repeat(65)),
        Err(NameError::TooLong { len: 65, max: 64 })
    );
}

/// A qualified name splits into its parts and prints as it was written.
#[test]
fn qualified_name_parses_and_displays() {
    let q = QualifiedName::parse("geo.note").unwrap();
    assert_eq!(q.namespace().as_str(), "geo");
    assert_eq!(q.local(), "note");
    assert_eq!(q.to_string(), "geo.note");
    assert_eq!(
        KindId::parse("geo.note").unwrap().namespace().as_str(),
        "geo"
    );
}

/// A qualified name has one separator, and the error index counts from the start of the input.
#[test]
fn qualified_name_needs_exactly_one_separator() {
    assert_eq!(QualifiedName::parse("geo"), Err(NameError::NotQualified));
    assert_eq!(
        QualifiedName::parse("geo.a.b"),
        Err(NameError::BadChar {
            index: 5,
            found: '.'
        })
    );
    assert_eq!(QualifiedName::parse(".a"), Err(NameError::Empty));
}

/// A name built from its parts equals the same name parsed from text.
#[test]
fn qualified_name_from_parts_matches_parsed_text() {
    let geo = Namespace::new("geo").unwrap();
    assert_eq!(
        QualifiedName::new(&geo, "note"),
        QualifiedName::parse("geo.note")
    );
    assert_eq!(QualifiedName::new(&geo, ""), Err(NameError::Empty));
    assert_eq!(
        QualifiedName::new(&geo, "a.b"),
        Err(NameError::BadChar {
            index: 1,
            found: '.'
        })
    );
}
