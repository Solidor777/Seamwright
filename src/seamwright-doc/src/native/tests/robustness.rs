// SPDX-License-Identifier: GPL-3.0-only
//! Tests that damaged, hostile and oversized containers are refused with located errors, and
//! that a damaged history costs the history and never the document.

use super::{
    manifest_patched, sample_bytes, sample_editor, section_patched, with_entry, without_entry,
};
use crate::fixtures::geo_catalog;
use crate::native::ReadLimits;
use crate::{HistoryDiscardReason, LoadWarning, ReadErrorKind, SchemaError, native};

/// One hostile input, the error kind it must produce, and where.
struct Case {
    /// What the input is, for failure messages.
    name: &'static str,
    /// The input.
    bytes: Vec<u8>,
    /// Whether an error kind is the expected one.
    kind: fn(&ReadErrorKind) -> bool,
    /// The entry the error must name.
    entry: Option<&'static str>,
    /// The JSON pointer the error must name.
    pointer: Option<&'static str>,
}

/// Each malformed input gives its own error kind, at the entry and pointer of the fault.
#[test]
fn malformed_inputs_return_located_errors() {
    let good = sample_bytes();
    let section =
        |patch: fn(&mut serde_json::Value)| section_patched(&good, "sections/geo.json", patch);
    let cases = vec![
        Case {
            name: "empty input",
            bytes: vec![],
            kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }),
            entry: None,
            pointer: None,
        },
        Case {
            name: "not a zip",
            bytes: b"plain text".to_vec(),
            kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }),
            entry: None,
            pointer: None,
        },
        Case {
            name: "truncated",
            bytes: good[..good.len() / 2].to_vec(),
            kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }),
            entry: None,
            pointer: None,
        },
        Case {
            name: "no manifest",
            bytes: without_entry(&good, "manifest.json"),
            kind: |k| matches!(k, ReadErrorKind::MissingEntry),
            entry: Some("manifest.json"),
            pointer: None,
        },
        Case {
            name: "manifest syntax",
            bytes: with_entry(&good, "manifest.json", b"{"),
            kind: |k| matches!(k, ReadErrorKind::Json { .. }),
            entry: Some("manifest.json"),
            pointer: None,
        },
        Case {
            name: "wrong tag",
            bytes: manifest_patched(&good, |m| m["format"] = "other".into()),
            kind: |k| matches!(k, ReadErrorKind::WrongFormatTag { .. }),
            entry: Some("manifest.json"),
            pointer: Some("/format"),
        },
        Case {
            name: "missing section",
            bytes: without_entry(&good, "sections/geo.json"),
            kind: |k| matches!(k, ReadErrorKind::MissingEntry),
            entry: Some("sections/geo.json"),
            pointer: None,
        },
        Case {
            name: "missing blob",
            bytes: without_entry(&good, "blobs/geo/0.bin"),
            kind: |k| matches!(k, ReadErrorKind::MissingEntry),
            entry: Some("blobs/geo/0.bin"),
            pointer: None,
        },
        Case {
            name: "renamed section",
            bytes: manifest_patched(&good, |m| {
                m["sections"][0]["entry"] = "sections/other.json".into();
            }),
            kind: |k| matches!(k, ReadErrorKind::EntryNameMismatch { .. }),
            entry: Some("manifest.json"),
            pointer: Some("/sections/0/entry"),
        },
        Case {
            name: "misplaced blob",
            bytes: manifest_patched(&good, |m| {
                m["sections"][0]["blobs"][0] = "blobs/other/0.bin".into();
            }),
            kind: |k| matches!(k, ReadErrorKind::EntryNameMismatch { .. }),
            entry: Some("manifest.json"),
            pointer: Some("/sections/0/blobs/0"),
        },
        Case {
            name: "duplicate section",
            bytes: manifest_patched(&good, |m| {
                let copy = m["sections"][0].clone();
                m["sections"].as_array_mut().unwrap().push(copy);
            }),
            kind: |k| matches!(k, ReadErrorKind::DuplicateSection(_)),
            entry: Some("manifest.json"),
            pointer: Some("/sections/1/namespace"),
        },
        Case {
            name: "wrong value type",
            bytes: section(|s| {
                s["objects"][0]["values"]["width"] = serde_json::json!({"text": "x"});
            }),
            kind: |k| matches!(k, ReadErrorKind::Schema(SchemaError::TypeMismatch { .. })),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/values/width"),
        },
        Case {
            name: "null number",
            bytes: section(|s| {
                s["objects"][0]["values"]["width"] = serde_json::json!({"mm": null});
            }),
            kind: |k| matches!(k, ReadErrorKind::Shape { .. }),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/values/width/mm"),
        },
        Case {
            name: "unknown kind",
            bytes: section(|s| s["objects"][0]["kind"] = "geo.missing".into()),
            kind: |k| matches!(k, ReadErrorKind::UnknownKind(_)),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/kind"),
        },
        Case {
            name: "foreign kind",
            bytes: section(|s| s["objects"][0]["kind"] = "other.note".into()),
            kind: |k| matches!(k, ReadErrorKind::KindOutsideSection { .. }),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/kind"),
        },
        Case {
            name: "duplicate id",
            bytes: section(|s| s["objects"][1]["id"] = s["objects"][0]["id"].clone()),
            kind: |k| matches!(k, ReadErrorKind::DuplicateObject(_)),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/1/id"),
        },
        Case {
            name: "negative id",
            bytes: section(|s| s["objects"][0]["id"] = (-1).into()),
            kind: |k| matches!(k, ReadErrorKind::Shape { .. }),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/id"),
        },
        Case {
            name: "id past counter",
            bytes: manifest_patched(&good, |m| m["next_object_id"] = 1.into()),
            kind: |k| matches!(k, ReadErrorKind::IdBeyondCounter(_)),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/0/id"),
        },
        Case {
            name: "unlisted blob",
            bytes: section(|s| {
                s["objects"][1]["values"]["mesh"] = serde_json::json!({"blob": "blobs/geo/9.bin"});
            }),
            kind: |k| matches!(k, ReadErrorKind::BlobOutsideList),
            entry: Some("sections/geo.json"),
            pointer: Some("/objects/1/values/mesh"),
        },
        Case {
            name: "stray entry",
            bytes: with_entry(&good, "stray.txt", b"x"),
            kind: |k| matches!(k, ReadErrorKind::UnlistedEntry),
            entry: Some("stray.txt"),
            pointer: None,
        },
    ];
    for case in cases {
        let err = native::read(&case.bytes, &geo_catalog()).expect_err(case.name);
        assert!(
            (case.kind)(&err.kind),
            "{}: unexpected kind {:?}",
            case.name,
            err.kind
        );
        assert_eq!(err.location.entry.as_deref(), case.entry, "{}", case.name);
        assert_eq!(
            err.location.pointer.as_deref(),
            case.pointer,
            "{}",
            case.name
        );
    }
}

/// A 3D point or rotation that is not an array of three numbers is a shape error at the value.
#[test]
fn malformed_point3_and_rotation_values_are_refused_with_a_location() {
    let good = sample_bytes();
    let cases = [
        (
            serde_json::json!({"point3_mm": [1, 2]}),
            "point3_mm",
            "point3",
        ),
        (serde_json::json!({"point3_mm": "x"}), "point3_mm", "point3"),
        (
            serde_json::json!({"rotation_rad": 4}),
            "rotation_rad",
            "rotation",
        ),
        (
            serde_json::json!({"rotation_rad": [1, 2, "z"]}),
            "rotation_rad",
            "rotation",
        ),
    ];
    for (form, tail, expected) in cases {
        let bytes = section_patched(&good, "sections/geo.json", |s| {
            s["objects"][0]["values"]["width"] = form.clone();
        });
        let err = native::read(&bytes, &geo_catalog()).expect_err(tail);
        assert_eq!(err.kind, ReadErrorKind::Shape { expected }, "{tail}");
        assert_eq!(err.location.entry.as_deref(), Some("sections/geo.json"));
        assert_eq!(
            err.location.pointer.as_deref(),
            Some(format!("/objects/0/values/width/{tail}").as_str())
        );
    }
}

/// A syntax error in the manifest is located by line and column.
#[test]
fn manifest_syntax_error_reports_line_and_column() {
    let err = native::read(
        &with_entry(&sample_bytes(), "manifest.json", b"{\n  \"format\": }"),
        &geo_catalog(),
    )
    .unwrap_err();
    assert_eq!(
        (err.location.line, err.location.column.is_some()),
        (Some(2), true)
    );
}

/// A directory entry holds no data and is not an unlisted entry.
#[test]
fn directory_entries_are_ignored() {
    let bytes = with_entry(&sample_bytes(), "sections/", b"");
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(
        loaded.document.content(),
        sample_editor().document().content()
    );
    assert!(loaded.warnings.is_empty());
}

/// The reason the load gives for dropping the history, when it drops it.
fn discard_reason(bytes: &[u8]) -> Option<HistoryDiscardReason> {
    let loaded = native::read(bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), 0);
    assert_eq!(loaded.history.redo_len(), 0);
    assert_eq!(
        loaded.document.content(),
        sample_editor().document().content()
    );
    loaded.warnings.into_iter().find_map(|w| match w {
        LoadWarning::HistoryDiscarded { reason } => Some(reason),
        LoadWarning::OpaqueSection { .. }
        | LoadWarning::ViewStateDiscarded { .. }
        | LoadWarning::ClothDiscarded { .. } => None,
    })
}

/// A history entry with the wrong shape or an invalid name is dropped with the located fault,
/// and the document loads.
#[test]
fn broken_history_is_discarded_with_warning() {
    let bytes = with_entry(&sample_bytes(), "history.json", b"{\"undo\": 5}");
    let Some(HistoryDiscardReason::Unreadable { error }) = discard_reason(&bytes) else {
        panic!("the history is not reported unreadable");
    };
    assert_eq!(error.location.entry.as_deref(), Some("history.json"));
    assert_eq!(error.kind, ReadErrorKind::Shape { expected: "array" });
    let bad_key = with_entry(
        &sample_bytes(),
        "history.json",
        br#"{"undo": [{"label": {"key": "Not a key", "args": {}}, "ops": []}], "redo": []}"#,
    );
    let Some(HistoryDiscardReason::Unreadable { error }) = discard_reason(&bad_key) else {
        panic!("the history is not reported unreadable");
    };
    assert_eq!(error.location.pointer.as_deref(), Some("/undo/0/label/key"));
    assert!(matches!(error.kind, ReadErrorKind::InvalidName(_)));
}

/// A history whose entry is absent, or that names a blob no list holds, is dropped and the
/// document loads.
#[test]
fn history_with_missing_parts_is_discarded_with_warning() {
    let absent = without_entry(&sample_bytes(), "history.json");
    let Some(HistoryDiscardReason::Unreadable { error }) = discard_reason(&absent) else {
        panic!("the history is not reported unreadable");
    };
    assert_eq!(error.kind, ReadErrorKind::MissingEntry);
    assert_eq!(error.location.entry.as_deref(), Some("history.json"));
    let stray_blob = section_patched(&sample_bytes(), "history.json", |h| {
        h["undo"][1]["ops"][0]["insert"]["values"]["mesh"] =
            serde_json::json!({"blob": "blobs/geo/9.bin"});
    });
    let Some(HistoryDiscardReason::Unreadable { error }) = discard_reason(&stray_blob) else {
        panic!("the history is not reported unreadable");
    };
    assert_eq!(error.kind, ReadErrorKind::BlobOutsideList);
    assert_eq!(
        error.location.pointer.as_deref(),
        Some("/undo/1/ops/0/insert/values/mesh")
    );
}

/// A history that does not apply to the loaded document is dropped and the document loads.
#[test]
fn inconsistent_history_is_discarded_on_load() {
    let ghost = serde_json::json!({"undo": [{"label": {"key": "geo.remove", "args": {}}, "ops": [{"remove": {"id": 2, "kind": "geo.note", "values": {}}}]}], "redo": []});
    let bytes = with_entry(
        &sample_bytes(),
        "history.json",
        &serde_json::to_vec(&ghost).unwrap(),
    );
    assert_eq!(
        discard_reason(&bytes),
        Some(HistoryDiscardReason::Inconsistent)
    );
}

/// Entry count, entry size and total size are checked against the limits, and an entry larger
/// than the limit is refused by its declared size.
#[test]
fn oversized_entries_are_refused_before_reading() {
    let good = sample_bytes();
    let small = ReadLimits {
        max_entry_bytes: 64,
        ..ReadLimits::default()
    };
    let err = native::read_with_limits(&good, &geo_catalog(), &small).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::EntryTooLarge { limit: 64 });
    let bomb = with_entry(&good, "blobs/geo/0.bin", &vec![0u8; 8 << 20]);
    let mib = ReadLimits {
        max_entry_bytes: 1 << 20,
        ..ReadLimits::default()
    };
    let err = native::read_with_limits(&bomb, &geo_catalog(), &mib).unwrap_err();
    assert_eq!(
        (err.kind, err.location.entry.as_deref()),
        (
            ReadErrorKind::EntryTooLarge { limit: 1 << 20 },
            Some("blobs/geo/0.bin")
        )
    );
    let few = ReadLimits {
        max_entries: 2,
        ..ReadLimits::default()
    };
    assert_eq!(
        native::read_with_limits(&good, &geo_catalog(), &few)
            .unwrap_err()
            .kind,
        ReadErrorKind::TooManyEntries { limit: 2 }
    );
    let total = ReadLimits {
        max_total_bytes: 256,
        ..ReadLimits::default()
    };
    assert_eq!(
        native::read_with_limits(&good, &geo_catalog(), &total)
            .unwrap_err()
            .kind,
        ReadErrorKind::TotalTooLarge { limit: 256 }
    );
}

/// Two thousand files with flipped bytes or a cut end each load or are refused; none panics.
#[test]
fn mutated_files_never_panic() {
    let good = sample_bytes();
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut refused = 0;
    for _ in 0..2_000 {
        let mut bytes = good.clone();
        let len = bytes.len() as u64;
        if next() % 4 == 0 {
            bytes.truncate((next() % len) as usize);
        } else {
            for _ in 0..(1 + next() % 8) {
                let at = (next() % len) as usize;
                bytes[at] ^= (next() % 255 + 1) as u8;
            }
        }
        if native::read(&bytes, &geo_catalog()).is_err() {
            refused += 1;
        }
    }
    assert!(refused > 0);
}
