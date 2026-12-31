// SPDX-License-Identifier: GPL-3.0-only
//! Shared fixtures for the native container suites.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use glam::DVec2;

use crate::fixtures::{geo_catalog, msg, note, p, shape};
use crate::{
    Blob, Catalog, Editor, GestureId, KindId, KindSchema, Namespace, ParamDef, ParamSchema,
    ParamType, ParamValues, SectionMigration, SectionSchema, Unit, Value, native,
};

mod cloth;
mod defaults;
mod opaque;
mod robustness;
mod round_trip;
mod versions;
mod view_state;

/// The id of the tag kind of the `extra` section.
pub(crate) fn tag() -> KindId {
    KindId::parse("extra.tag").unwrap()
}

/// A parameter definition with a default.
fn def(name: &str, ty: ParamType, default: Value) -> ParamDef {
    ParamDef {
        name: p(name),
        label: name.to_owned(),
        tip: String::new(),
        ty,
        default: Some(default),
    }
}

/// A single-line text type of at most `max_chars` characters.
fn text(max_chars: usize) -> ParamType {
    ParamType::Text {
        multiline: false,
        max_chars,
    }
}

/// The catalog of `geo_catalog` plus the section `extra` at version 1 with the kind `extra.tag`,
/// which holds a name and a blob.
pub(crate) fn extra_catalog() -> Arc<Catalog> {
    let mut catalog = (*geo_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(Namespace::new("extra").unwrap(), 1))
        .unwrap();
    let params = ParamSchema::new(vec![
        def("name", text(50), Value::Text(String::new())),
        def("mesh", ParamType::Blob, Value::Blob(Blob::new(Vec::new()))),
    ])
    .unwrap();
    catalog
        .add_kind(KindSchema {
            id: tag(),
            label: "Tag".to_owned(),
            params,
        })
        .unwrap();
    Arc::new(catalog)
}

/// An editor on `extra_catalog` holding one note and one tag with a blob. Its history inserts
/// both and then renames the tag, so it touches the `extra` section.
pub(crate) fn extra_editor() -> Editor {
    let mut editor = Editor::new(extra_catalog());
    editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(&note(), ParamValues::new())
        })
        .unwrap();
    let values = ParamValues::from([
        (p("name"), Value::Text("tag".into())),
        (p("mesh"), Value::Blob(Blob::new(vec![9, 9]))),
    ]);
    let id = editor
        .edit(&msg("extra.add"), None, |tx| tx.insert(&tag(), values))
        .unwrap();
    editor
        .edit(&msg("extra.rename"), None, |tx| {
            tx.set(id, &p("name"), Value::Text("renamed".into()))
        })
        .unwrap();
    editor
}

/// A catalog with the section `geo` at version 2 and the kind `geo.note`, whose text parameter
/// is named `caption` where version 1 names it `text`.
pub(crate) fn geo_v2_catalog(migrate: Option<SectionMigration>) -> Arc<Catalog> {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema {
            migrate,
            ..SectionSchema::new(Namespace::new("geo").unwrap(), 2)
        })
        .unwrap();
    let width = ParamType::Number {
        unit: Unit::Millimetre,
        min: 0.0,
        max: 10_000.0,
    };
    let anchor = ParamType::Ref {
        kinds: vec![note()],
        optional: true,
    };
    let params = ParamSchema::new(vec![
        def("caption", text(200), Value::Text(String::new())),
        def("width", width, Value::mm(10.0)),
        def("anchor", anchor, Value::Ref(None)),
    ])
    .unwrap();
    catalog
        .add_kind(KindSchema {
            id: note(),
            label: "Note".to_owned(),
            params,
        })
        .unwrap();
    Arc::new(catalog)
}

/// The container of `sample_editor`, written with its history.
pub(crate) fn sample_bytes() -> Vec<u8> {
    let editor = sample_editor();
    native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &geo_catalog(),
    )
    .unwrap()
}

/// An editor on `geo_catalog` holding one note with the text `Front`.
pub(crate) fn sample_editor_notes_only() -> Editor {
    let mut editor = Editor::new(geo_catalog());
    let values = ParamValues::from([(p("text"), Value::Text("Front".into()))]);
    editor
        .edit(&msg("geo.add"), None, |tx| tx.insert(&note(), values))
        .unwrap();
    editor
}

/// The zip `bytes` with the entry `name` replaced by `content`, or added when absent.
pub(crate) fn with_entry(bytes: &[u8], name: &str, content: &[u8]) -> Vec<u8> {
    let mut entries = entries_of(bytes);
    entries.insert(name.to_owned(), content.to_vec());
    let listed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_slice()))
        .collect();
    zip_of(&listed)
}

/// The zip `bytes` without the entry `name`.
pub(crate) fn without_entry(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut entries = entries_of(bytes);
    entries.remove(name);
    let listed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_slice()))
        .collect();
    zip_of(&listed)
}

/// The zip `bytes` with the JSON entry `entry` changed by `patch`.
pub(crate) fn section_patched(
    bytes: &[u8],
    entry: &str,
    patch: impl FnOnce(&mut serde_json::Value),
) -> Vec<u8> {
    let mut json = json_of(&entries_of(bytes)[entry]);
    patch(&mut json);
    with_entry(bytes, entry, &serde_json::to_vec(&json).unwrap())
}

/// The zip `bytes` with its manifest changed by `patch`.
pub(crate) fn manifest_patched(
    bytes: &[u8],
    patch: impl FnOnce(&mut serde_json::Value),
) -> Vec<u8> {
    section_patched(bytes, "manifest.json", patch)
}

/// An editor whose document holds a note and a shape that together use every value type, with a
/// labelled history, one merged gesture step and one step to redo.
pub(crate) fn sample_editor() -> Editor {
    let mut editor = Editor::new(geo_catalog());
    let front = msg("geo.add_note").with_arg(p("text"), Value::Text("Front".into()));
    let note_values = ParamValues::from([
        (p("text"), Value::Text("Front".into())),
        (p("width"), Value::mm(25.0)),
    ]);
    let note_id = editor
        .edit(&front, None, |tx| tx.insert(&note(), note_values))
        .unwrap();
    let shape_values = ParamValues::from([
        (p("closed"), Value::Bool(true)),
        (p("count"), Value::Int(4)),
        (p("angle"), Value::rad(0.5)),
        (p("scale"), Value::number(2.0)),
        (p("style"), Value::Choice("dashed".into())),
        (p("origin"), Value::Point(DVec2::new(12.5, -3.0))),
        (p("parts"), Value::RefList(vec![note_id])),
        (
            p("source"),
            Value::Path(PathBuf::from("patterns").join("front.seamwright")),
        ),
        (p("mesh"), Value::Blob(Blob::new(vec![0, 1, 2, 255]))),
        (
            p("vertices"),
            Value::List(vec![
                Value::Point(DVec2::new(0.0, 0.0)),
                Value::Point(DVec2::new(100.0, 0.0)),
                Value::Point(DVec2::new(0.0, 50.5)),
            ]),
        ),
    ]);
    editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(&shape(), shape_values)
        })
        .unwrap();
    editor
        .edit(&msg("geo.anchor"), None, |tx| {
            tx.set(note_id, &p("anchor"), Value::Ref(Some(note_id)))
        })
        .unwrap();
    let drag = GestureId::fresh();
    for width_mm in [30.0, 35.0, 40.0] {
        let label = msg("geo.resize").with_arg(p("width"), Value::mm(width_mm));
        editor
            .edit(&label, Some(drag), |tx| {
                tx.set(note_id, &p("width"), Value::mm(width_mm))
            })
            .unwrap();
    }
    editor
        .edit(&msg("geo.add"), None, |tx| {
            tx.insert(&note(), ParamValues::new())
        })
        .unwrap();
    editor.undo().unwrap();
    editor
}

/// Every entry of a zip, by name.
pub(crate) fn entries_of(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entries = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        entries.insert(name, content);
    }
    entries
}

/// A zip holding `entries` in the given order.
pub(crate) fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The JSON tree of an entry.
pub(crate) fn json_of(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap()
}

/// A path that is not valid Unicode: the byte 0x80 is not valid UTF-8.
#[cfg(unix)]
pub(crate) fn non_utf8_path() -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(&[0x66, 0x80]))
}

/// A path that is not valid Unicode: 0xD800 is a lone surrogate.
#[cfg(windows)]
pub(crate) fn non_utf8_path() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(std::ffi::OsString::from_wide(&[0x66, 0xD800]))
}
