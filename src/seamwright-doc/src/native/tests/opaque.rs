// SPDX-License-Identifier: GPL-3.0-only
//! Tests that the section of a mod that is not loaded survives a load and a save unchanged.

use super::{entries_of, extra_catalog, extra_editor, json_of, tag};
use crate::fixtures::geo_catalog;
use crate::{HistoryDiscardReason, LoadWarning, Namespace, WriteError, native};

/// The `extra` namespace.
fn extra() -> Namespace {
    Namespace::new("extra").unwrap()
}

/// A section the catalog does not define is reported, kept, written back with the same bytes,
/// and readable again once its mod is loaded.
#[test]
fn section_from_missing_mod_is_kept_byte_for_byte() {
    let editor = extra_editor();
    let first = native::write(editor.document(), None, None, &extra_catalog()).unwrap();
    let loaded = native::read(&first, &geo_catalog()).unwrap();
    assert!(
        loaded
            .warnings
            .contains(&LoadWarning::OpaqueSection { namespace: extra() })
    );
    assert_eq!(
        loaded
            .document
            .opaque_sections()
            .map(|s| s.namespace().as_str().to_owned())
            .collect::<Vec<_>>(),
        vec!["extra".to_owned()]
    );
    assert_eq!(loaded.document.len(), 1);
    let second = native::write(&loaded.document, None, None, &geo_catalog()).unwrap();
    let (a, b) = (entries_of(&first), entries_of(&second));
    assert!(a.contains_key("sections/extra.json"));
    assert!(a.contains_key("blobs/extra/0.bin"));
    assert_eq!(a.get("sections/extra.json"), b.get("sections/extra.json"));
    assert_eq!(a.get("blobs/extra/0.bin"), b.get("blobs/extra/0.bin"));
    let manifest = json_of(&b["manifest.json"]);
    assert_eq!(manifest["sections"][0]["namespace"], "extra");
    assert_eq!(manifest["sections"][0]["version"], 1);
    assert_eq!(
        manifest["sections"][0]["blobs"],
        serde_json::json!(["blobs/extra/0.bin"])
    );
    assert_eq!(manifest["sections"][1]["version"], 1);
    let restored = native::read(&second, &extra_catalog()).unwrap();
    assert!(restored.warnings.is_empty());
    assert_eq!(restored.document.content(), editor.document().content());
}

/// A history that inserts an object of a mod that is not loaded is dropped, and the load says so.
#[test]
fn history_touching_missing_mod_is_discarded_with_warning() {
    let editor = extra_editor();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &extra_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(loaded.warnings.contains(&LoadWarning::HistoryDiscarded {
        reason: HistoryDiscardReason::ForeignKind { kind: tag() }
    }));
}

/// A document that holds a namespace unread cannot be written with a catalog that defines it.
#[test]
fn known_namespace_held_as_opaque_is_a_write_conflict() {
    let editor = extra_editor();
    let bytes = native::write(editor.document(), None, None, &extra_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(
        native::write(&loaded.document, None, None, &extra_catalog()),
        Err(WriteError::SectionConflict(extra()))
    );
}
