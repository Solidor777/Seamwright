// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the format version, section versions and section migrations.

use std::sync::Arc;

use super::{
    entries_of, geo_v2_catalog, manifest_patched, sample_bytes, sample_editor_notes_only,
    section_patched,
};
use crate::fixtures::{geo_catalog, label, msg, p};
use crate::scene::{SceneKinds, default_values, is_locked, kind_schemas};
use crate::{
    Catalog, EditError, Editor, HistoryDiscardReason, LoadWarning, Namespace, ReadErrorKind,
    SectionMigration, SectionSchema, Value, native,
};

/// A container at a format version above the one this build writes is refused.
#[test]
fn newer_format_version_is_rejected() {
    let bytes = manifest_patched(&sample_bytes(), |m| m["format_version"] = 2.into());
    let err = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert_eq!(
        err.kind,
        ReadErrorKind::UnsupportedFormatVersion {
            found: 2,
            supported: 1
        }
    );
    assert_eq!(err.location.entry.as_deref(), Some("manifest.json"));
    assert_eq!(err.location.pointer.as_deref(), Some("/format_version"));
    let bytes = manifest_patched(&sample_bytes(), |m| m["format_version"] = 0.into());
    let err = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert_eq!(
        err.kind,
        ReadErrorKind::UnsupportedFormatVersion {
            found: 0,
            supported: 1
        }
    );
}

/// A section stored at a version above the loaded mod's is refused, and the error points at the
/// version in the manifest.
#[test]
fn newer_section_version_is_rejected() {
    let bytes = manifest_patched(&sample_bytes(), |m| {
        m["sections"][0]["version"] = 2.into();
    });
    let err = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert_eq!(
        err.kind,
        ReadErrorKind::NewerSectionVersion {
            found: 2,
            supported: 1
        }
    );
    assert_eq!(err.location.entry.as_deref(), Some("manifest.json"));
    assert_eq!(err.location.pointer.as_deref(), Some("/sections/0/version"));
}

/// A section stored at an older version goes through its mod's migration, and the stored history
/// is dropped because its operations fit the old layout.
#[test]
fn older_section_version_runs_its_migration() {
    let rename: SectionMigration = Arc::new(|from, mut json| {
        if from != 1 {
            return Err(msg("geo.no_migration").with_arg(p("version"), Value::Int(i64::from(from))));
        }
        for object in json["objects"].as_array_mut().into_iter().flatten() {
            if let Some(text) = object["values"]
                .as_object_mut()
                .and_then(|v| v.remove("text"))
            {
                object["values"]["caption"] = text;
            }
        }
        Ok(json)
    });
    let editor = sample_editor_notes_only();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &geo_v2_catalog(Some(rename))).unwrap();
    let caption = loaded
        .document
        .objects()
        .next()
        .and_then(|o| o.value(&p("caption")).cloned());
    assert_eq!(caption, Some(Value::Text("Front".into())));
    assert_eq!(loaded.history.undo_len(), 0);
    let geo = Namespace::new("geo").unwrap();
    assert_eq!(
        loaded.warnings,
        vec![LoadWarning::HistoryDiscarded {
            reason: HistoryDiscardReason::SectionMigrated { namespace: geo }
        }]
    );
}

/// An older section with no migration, and one whose migration refuses, are errors located at
/// the section's entry.
#[test]
fn missing_or_failing_migration_names_the_section() {
    let bytes = native::write(
        sample_editor_notes_only().document(),
        None,
        None,
        &geo_catalog(),
    )
    .unwrap();
    let err = native::read(&bytes, &geo_v2_catalog(None)).unwrap_err();
    assert_eq!(
        err.kind,
        ReadErrorKind::MissingMigration {
            found: 1,
            supported: 2
        }
    );
    assert_eq!(err.location.entry.as_deref(), Some("sections/geo.json"));
    let failing: SectionMigration = Arc::new(|_, _| Err(msg("geo.refused")));
    let err = native::read(&bytes, &geo_v2_catalog(Some(failing))).unwrap_err();
    assert_eq!(
        err.kind,
        ReadErrorKind::MigrationFailed {
            message: msg("geo.refused")
        }
    );
    assert_eq!(err.location.entry.as_deref(), Some("sections/geo.json"));
}

/// A primitive stored without a locked member opens unlocked with its history intact.
#[test]
fn a_primitive_saved_without_its_locked_flag_opens_unlocked() {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1))
        .unwrap();
    for kind in kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    let catalog = Arc::new(catalog);
    let cube = SceneKinds::new().cube;
    let mut editor = Editor::new(Arc::clone(&catalog));
    let id = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(tx.insert(&cube, default_values(&cube).unwrap()).unwrap())
        })
        .unwrap();
    let bytes = native::write(editor.document(), Some(editor.history()), None, &catalog).unwrap();
    let patched = section_patched(&bytes, "sections/scene.json", |section| {
        for object in section["objects"].as_array_mut().unwrap() {
            object["values"].as_object_mut().unwrap().remove("locked");
        }
    });
    let stored = String::from_utf8(entries_of(&patched)["sections/scene.json"].clone()).unwrap();
    assert!(!stored.contains("locked"));
    let loaded = native::read(&patched, &catalog).unwrap();
    assert!(loaded.warnings.is_empty());
    let object = loaded.document.object(id).unwrap();
    assert_eq!(object.value(&p("locked")), Some(&Value::Bool(false)));
    assert!(!is_locked(object));
    assert_eq!(loaded.history.undo_len(), 1);
}
