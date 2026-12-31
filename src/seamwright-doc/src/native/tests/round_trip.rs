// SPDX-License-Identifier: GPL-3.0-only
//! Tests that a document and its history come back from the native container unchanged.

use std::path::PathBuf;

use glam::{DVec2, DVec3};

use super::{entries_of, json_of, non_utf8_path, sample_editor, zip_of};
use crate::fixtures::{geo_catalog, msg, note, p, shape};
use crate::{
    Catalog, Document, Editor, KindId, KindSchema, Namespace, ParamDef, ParamSchema, ParamType,
    ParamValues, ReadErrorKind, SectionSchema, Unit, Value, WriteError, native,
};

/// An empty document is one manifest entry and loads as an empty document.
#[test]
fn empty_document_round_trips() {
    let bytes = native::write(&Document::new(), None, None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), Document::new().content());
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(loaded.warnings.is_empty());
    assert_eq!(
        entries_of(&bytes).keys().cloned().collect::<Vec<_>>(),
        vec!["manifest.json".to_owned()]
    );
}

/// Every value type survives a save and a load.
#[test]
fn objects_and_every_value_kind_round_trip() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), None, None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
}

/// A list is stored as one `list` member holding each item in its own encoding, and reads back
/// equal.
#[test]
fn list_values_round_trip_through_the_native_format() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), None, None, &geo_catalog()).unwrap();
    let section = json_of(&entries_of(&bytes)["sections/geo.json"]);
    assert_eq!(
        section["objects"][1]["values"]["vertices"],
        serde_json::json!({"list": [
            {"point_mm": [0.0, 0.0]},
            {"point_mm": [100.0, 0.0]},
            {"point_mm": [0.0, 50.5]},
        ]})
    );
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
}

/// A reopened history undoes and redoes step for step like the one saved.
#[test]
fn history_round_trips_and_undo_works_after_load() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
    assert_eq!(loaded.history.redo_len(), editor.history().redo_len());
    assert_eq!(loaded.history.undo_label(), editor.history().undo_label());
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, geo_catalog());
    assert!(!reopened.is_modified());
    let mut original = editor.clone();
    assert_eq!(reopened.redo(), Ok(true));
    assert_eq!(original.redo(), Ok(true));
    assert_eq!(reopened.document().content(), original.document().content());
    while original.undo().unwrap() {
        assert_eq!(reopened.undo(), Ok(true));
        assert_eq!(reopened.document().content(), original.document().content());
    }
}

/// The same document and history always give the same bytes.
#[test]
fn writing_twice_gives_identical_bytes() {
    let editor = sample_editor();
    let a = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let b = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    assert_eq!(a, b);
}

/// An id handed out after a reload is not one the saved document ever used.
#[test]
fn next_object_id_survives_round_trip() {
    let editor = sample_editor();
    let highest = editor.document().next_object_id();
    let bytes = native::write(editor.document(), None, None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, geo_catalog());
    let id = reopened
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(&note(), ParamValues::new())
        })
        .unwrap();
    assert!(id >= highest);
}

/// The container holds a manifest, one JSON entry per section, blob entries and the history, each
/// readable with ordinary zip and JSON tools.
#[test]
fn container_layout_is_inspectable() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let entries = entries_of(&bytes);
    assert!(entries.contains_key("sections/geo.json"));
    assert!(entries.contains_key("blobs/geo/0.bin"));
    assert!(entries.contains_key("history.json"));
    assert_eq!(
        entries.get("blobs/geo/0.bin").map(Vec::as_slice),
        Some(&[0u8, 1, 2, 255][..])
    );
    let manifest = json_of(&entries["manifest.json"]);
    assert_eq!(manifest["format"], "seamwright");
    assert_eq!(manifest["format_version"], 1);
    assert_eq!(manifest["sections"][0]["namespace"], "geo");
    assert_eq!(manifest["sections"][0]["version"], 1);
    assert_eq!(manifest["sections"][0]["entry"], "sections/geo.json");
    assert_eq!(
        manifest["sections"][0]["blobs"],
        serde_json::json!(["blobs/geo/0.bin"])
    );
    assert_eq!(
        manifest["history"],
        serde_json::json!({"entry": "history.json", "blobs": []})
    );
    let section = json_of(&entries["sections/geo.json"]);
    assert_eq!(
        section["objects"][0]["values"]["width"],
        serde_json::json!({"mm": 40.0})
    );
    assert_eq!(
        section["objects"][0]["values"]["text"],
        serde_json::json!({"text": "Front"})
    );
    assert_eq!(
        section["objects"][1]["values"]["origin"]["point_mm"],
        serde_json::json!([12.5, -3.0])
    );
    assert_eq!(
        section["objects"][1]["values"]["mesh"],
        serde_json::json!({"blob": "blobs/geo/0.bin"})
    );
    let history = json_of(&entries["history.json"]);
    assert_eq!(
        history["undo"][0]["label"],
        serde_json::json!({"key": "geo.add_note", "args": {"text": {"text": "Front"}}})
    );
    assert_eq!(
        history["undo"][1]["label"],
        serde_json::json!({"key": "geo.add", "args": {}})
    );
    assert_eq!(
        entries.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "blobs/geo/0.bin",
            "history.json",
            "manifest.json",
            "sections/geo.json"
        ]
    );
}

/// A blob held only by the history goes to the history's own blob folder.
#[test]
fn blob_held_only_by_the_history_gets_a_history_entry() {
    let mut editor = sample_editor();
    let shape_id = editor
        .document()
        .objects_of_kind(&shape())
        .next()
        .map(|o| o.id())
        .unwrap();
    editor
        .edit(&msg("geo.delete"), None, |tx| tx.remove(shape_id))
        .unwrap();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let entries = entries_of(&bytes);
    assert_eq!(
        entries.get("history/blobs/0.bin").map(Vec::as_slice),
        Some(&[0u8, 1, 2, 255][..])
    );
    assert!(!entries.contains_key("blobs/geo/0.bin"));
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, geo_catalog());
    assert_eq!(reopened.undo(), Ok(true));
    let mut original = editor.clone();
    original.undo().unwrap();
    assert_eq!(reopened.document().content(), original.document().content());
}

/// A label keeps the arguments JSON can hold and drops the ones it cannot.
#[test]
fn label_arguments_the_file_cannot_hold_are_left_out() {
    let mut editor = Editor::new(geo_catalog());
    let label = msg("geo.resize")
        .with_arg(p("width"), Value::mm(f64::NAN))
        .with_arg(p("at"), Value::Point(DVec2::new(f64::INFINITY, 0.0)))
        .with_arg(p("source"), Value::Path(non_utf8_path()))
        .with_arg(p("count"), Value::Int(3));
    editor
        .edit(&label, None, |tx| tx.insert(&note(), ParamValues::new()))
        .unwrap();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(
        loaded.history.undo_label(),
        Some(&msg("geo.resize").with_arg(p("count"), Value::Int(3)))
    );
}

/// Text and paths outside ASCII come back unchanged.
#[test]
fn unicode_text_and_paths_round_trip() {
    let mut editor = Editor::new(geo_catalog());
    let text = "Côté devant 前身頃 \u{1F9F5}";
    editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(
                &note(),
                ParamValues::from([(p("text"), Value::Text(text.into()))]),
            )
        })
        .unwrap();
    editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(
                &shape(),
                ParamValues::from([(
                    p("source"),
                    Value::Path(PathBuf::from("Ünïcode").join("ドレス.seamwright")),
                )]),
            )
        })
        .unwrap();
    let bytes = native::write(editor.document(), None, None, &geo_catalog()).unwrap();
    assert_eq!(
        native::read(&bytes, &geo_catalog())
            .unwrap()
            .document
            .content(),
        editor.document().content()
    );
}

/// A path that is not valid Unicode cannot be written, and the error names where it is.
#[test]
fn write_rejects_non_utf8_path() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(
                &shape(),
                ParamValues::from([(p("source"), Value::Path(non_utf8_path()))]),
            )
        })
        .unwrap();
    assert_eq!(
        native::write(editor.document(), None, None, &geo_catalog()),
        Err(WriteError::NonUtf8Path {
            object: id,
            param: p("source")
        })
    );
}

/// An object whose kind has no section in the catalog cannot be written.
#[test]
fn write_needs_a_section_for_every_object() {
    let editor = sample_editor();
    let empty = Catalog::new();
    assert!(matches!(
        native::write(editor.document(), None, None, &empty),
        Err(WriteError::UnknownSection(_))
    ));
}

/// Bytes that are not a zip, and a zip with no manifest, are refused with a located error.
#[test]
fn input_that_is_not_a_container_is_refused() {
    let err = native::read(b"plain text", &geo_catalog()).unwrap_err();
    assert!(matches!(err.kind, ReadErrorKind::NotAContainer { .. }));
    assert_eq!(err.location.entry, None);
    let err = native::read(&zip_of(&[("other.txt", b"x")]), &geo_catalog()).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::MissingEntry);
    assert_eq!(err.location.entry.as_deref(), Some("manifest.json"));
    let err = native::read(
        &zip_of(&[("manifest.json", b"{\n  \"format\": }")]),
        &geo_catalog(),
    )
    .unwrap_err();
    assert!(matches!(err.kind, ReadErrorKind::Json { .. }));
    assert_eq!(err.location.line, Some(2));
    let err = native::read(&zip_of(&[("manifest.json", b"[]")]), &geo_catalog()).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::Shape { expected: "object" });
    assert_eq!(err.location.pointer, None);
}

/// The id of the kind that has a 3D point and a rotation parameter.
fn body() -> KindId {
    KindId::parse("geo.body").unwrap()
}

/// A catalog with the kind `geo.body`, which has a 3D point and a rotation parameter.
fn body_catalog() -> std::sync::Arc<Catalog> {
    let def = |name: &str, ty, default| ParamDef {
        name: p(name),
        label: name.to_owned(),
        tip: String::new(),
        ty,
        default: Some(default),
    };
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1))
        .unwrap();
    catalog
        .add_kind(KindSchema {
            id: body(),
            label: "Body".to_owned(),
            params: ParamSchema::new(vec![
                def("at", ParamType::Point3, Value::Point3(DVec3::ZERO)),
                def("turn", ParamType::Rotation, Value::Rotation(DVec3::ZERO)),
                def(
                    "pull",
                    ParamType::Number {
                        unit: Unit::NewtonPerMetre,
                        min: 0.0,
                        max: 1000.0,
                    },
                    Value::Number {
                        value: 1.0,
                        unit: Unit::NewtonPerMetre,
                    },
                ),
            ])
            .unwrap(),
        })
        .unwrap();
    std::sync::Arc::new(catalog)
}

/// A 3D point and a rotation are stored as one-key objects of three numbers and read back equal.
#[test]
fn point3_and_rotation_values_round_trip() {
    let mut editor = Editor::new(body_catalog());
    let values = ParamValues::from([
        (p("at"), Value::Point3(DVec3::new(1.5, -2.0, 300.25))),
        (p("turn"), Value::Rotation(DVec3::new(0.1, -1.2, 3.0))),
    ]);
    editor
        .edit(&msg("geo.add"), None, |tx| tx.insert(&body(), values))
        .unwrap();
    let bytes = native::write(editor.document(), None, None, &body_catalog()).unwrap();
    let section = json_of(&entries_of(&bytes)["sections/geo.json"]);
    assert_eq!(
        section["objects"][0]["values"]["at"],
        serde_json::json!({"point3_mm": [1.5, -2.0, 300.25]})
    );
    assert_eq!(
        section["objects"][0]["values"]["turn"],
        serde_json::json!({"rotation_rad": [0.1, -1.2, 3.0]})
    );
    let loaded = native::read(&bytes, &body_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
}

/// A number in newtons per metre is stored as an `n_per_m` one-key object and read back equal.
#[test]
fn a_newton_per_metre_number_round_trips_as_n_per_m() {
    let mut editor = Editor::new(body_catalog());
    let pull = Value::Number {
        value: 250.0,
        unit: Unit::NewtonPerMetre,
    };
    let values = ParamValues::from([(p("pull"), pull)]);
    editor
        .edit(&msg("geo.add"), None, |tx| tx.insert(&body(), values))
        .unwrap();
    let bytes = native::write(editor.document(), None, None, &body_catalog()).unwrap();
    let section = json_of(&entries_of(&bytes)["sections/geo.json"]);
    assert_eq!(
        section["objects"][0]["values"]["pull"],
        serde_json::json!({"n_per_m": 250.0})
    );
    let loaded = native::read(&bytes, &body_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
}

/// Every value kind but a blob has a JSON form that reads back equal; a blob is written as its
/// byte count and refused on reading.
#[test]
fn every_value_kind_but_a_blob_round_trips_through_json() {
    let id = crate::ObjectId::from_raw(3).unwrap();
    let values = [
        Value::Bool(true),
        Value::Int(-7),
        Value::Number {
            value: 0.5,
            unit: Unit::Dimensionless,
        },
        Value::mm(25.0),
        Value::rad(1.5),
        Value::Number {
            value: 80.0,
            unit: Unit::NewtonPerMetre,
        },
        Value::Text("hem".into()),
        Value::Choice("solid".into()),
        Value::Point(DVec2::new(1.0, 2.0)),
        Value::Point3(DVec3::new(1.0, 2.0, 3.0)),
        Value::Rotation(DVec3::new(0.1, 0.2, 0.3)),
        Value::Ref(Some(id)),
        Value::Ref(None),
        Value::RefList(vec![id]),
        Value::Path(PathBuf::from("a.swp")),
        Value::List(vec![Value::Int(1), Value::Int(2)]),
    ];
    for value in values {
        assert_eq!(Value::from_json(&value.to_json()).unwrap(), value);
    }
    let blob = Value::Blob(crate::Blob::new(vec![1, 2, 3]));
    assert_eq!(blob.to_json(), serde_json::json!({ "blob": "3 bytes" }));
    assert!(Value::from_json(&blob.to_json()).is_err());
}
