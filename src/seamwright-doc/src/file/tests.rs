// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the log text of file locations and read errors.

use super::*;

/// A location prints its entry, then a line and column or a pointer, and a read error leads with
/// its location.
#[test]
fn location_names_entry_position_and_pointer() {
    let at = Location {
        entry: Some("sections/geo.json".into()),
        pointer: Some("/objects/0/values/width".into()),
        line: None,
        column: None,
    };
    assert_eq!(
        at.to_string(),
        "sections/geo.json at /objects/0/values/width"
    );
    let syntax = Location {
        entry: Some("manifest.json".into()),
        pointer: None,
        line: Some(3),
        column: Some(7),
    };
    assert_eq!(syntax.to_string(), "manifest.json:3:7");
    assert_eq!(
        Location {
            entry: None,
            pointer: None,
            line: None,
            column: None
        }
        .to_string(),
        "container"
    );
    let err = ReadError {
        location: Box::new(at),
        kind: ReadErrorKind::MissingEntry,
    };
    assert!(
        err.to_string()
            .starts_with("sections/geo.json at /objects/0/values/width: ")
    );
}
