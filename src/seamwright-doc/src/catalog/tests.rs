// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the schema catalog.

use super::*;
use crate::{Namespace, ParamSchema};

/// A kind needs its namespace's section first, and neither a section nor a kind registers twice.
#[test]
fn kinds_need_their_section_and_names_are_unique() {
    let geo = Namespace::new("geo").unwrap();
    let note = KindSchema {
        id: KindId::parse("geo.note").unwrap(),
        label: "Note".into(),
        params: ParamSchema::empty(),
    };
    let mut catalog = Catalog::new();
    assert_eq!(
        catalog.add_kind(note.clone()),
        Err(CatalogError::SectionMissing(note.id.clone()))
    );
    assert_eq!(
        catalog.add_section(SectionSchema::new(geo.clone(), 0)),
        Err(CatalogError::ZeroVersion(geo.clone()))
    );
    assert_eq!(
        catalog.add_section(SectionSchema::new(geo.clone(), 1)),
        Ok(())
    );
    assert_eq!(
        catalog.add_section(SectionSchema::new(geo.clone(), 1)),
        Err(CatalogError::DuplicateSection(geo.clone()))
    );
    assert_eq!(catalog.add_kind(note.clone()), Ok(()));
    assert_eq!(
        catalog.add_kind(note.clone()),
        Err(CatalogError::DuplicateKind(note.id.clone()))
    );
    assert_eq!(
        catalog.kind(&note.id).map(|k| k.label.as_str()),
        Some("Note")
    );
    assert_eq!(catalog.section(&geo).map(|s| s.version), Some(1));
    assert_eq!(catalog.sections().count(), 1);
    assert_eq!(
        catalog.kinds().map(|k| &k.id).collect::<Vec<_>>(),
        [&note.id]
    );
}
