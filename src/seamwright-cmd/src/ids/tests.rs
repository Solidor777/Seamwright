// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the registry id types.

use seamwright_doc::NameError;

use super::*;

/// Each id type parses a qualified name, prints it back and reports its namespace.
#[test]
fn ids_parse_qualified_names() {
    let id = CommandId::parse("seamwright.save").unwrap();
    assert_eq!(id.namespace().as_str(), "seamwright");
    assert_eq!(id.name().local(), "save");
    assert_eq!(id.to_string(), "seamwright.save");
    assert_eq!(ToolId::parse("geo"), Err(NameError::NotQualified));
    assert!(PanelId::parse("geo.notes").is_ok());
    assert!(FormatId::parse("seamwright.native").is_ok());
}

/// Ids order by namespace, then by local name, so tables keyed by id list in a stable order.
#[test]
fn ids_order_by_their_text() {
    assert!(ToolId::parse("geo.line").unwrap() < ToolId::parse("geo.point").unwrap());
    assert!(PanelId::parse("geo.notes").unwrap() < PanelId::parse("sew.seams").unwrap());
    assert_eq!(
        FormatId::parse("seamwright.native").unwrap().to_string(),
        "seamwright.native"
    );
}
