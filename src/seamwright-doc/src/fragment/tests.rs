// SPDX-License-Identifier: GPL-3.0-only
//! Tests for document fragments.

use super::*;
use crate::fixtures::{geo_catalog, insert_rect_piece, label, note, p, pattern_catalog};
use crate::pattern::PatternGeometry;
use crate::{Editor, History, ObjectId, ParamValues, Value};
use glam::{DVec2, dvec2};

/// Runs `build` as one edit on a fresh pattern document and returns the document with its result.
fn doc_with<R>(build: impl FnOnce(&mut Transaction<'_>) -> R) -> (Document, R) {
    let mut ed = Editor::new(pattern_catalog());
    let result = ed
        .edit(&label(), None, |tx| Ok::<_, EditError>(build(tx)))
        .unwrap();
    (ed.document().clone(), result)
}

/// The text of a fragment of two notes whose anchors point at each other.
const CYCLE: &str = r#"{"format": "seamwright-fragment", "version": 1, "roots": [1], "objects": [
    {"id": 1, "kind": "geo.note", "values": {"anchor": {"ref": 2}}},
    {"id": 2, "kind": "geo.note", "values": {"anchor": {"ref": 1}}}]}"#;

#[test]
fn a_fragment_holds_the_reference_closure() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P"));
    let f = Fragment::extract(&doc, &[piece]).unwrap();
    assert_eq!(f.roots(), &[piece]);
    assert_eq!(f.objects().len(), 1 + 1 + 4 + 4);
    let ids: Vec<ObjectId> = f.objects().iter().map(|object| object.id).collect();
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn roots_keep_their_order_without_duplicates() {
    let (doc, (a, b)) = doc_with(|tx| {
        (
            insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "A"),
            insert_rect_piece(tx, DVec2::ZERO, dvec2(5.0, 5.0), "B"),
        )
    });
    let f = Fragment::extract(&doc, &[b, a, b]).unwrap();
    assert_eq!(f.roots(), &[b, a]);
}

#[test]
fn an_unknown_root_is_refused() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(1.0, 1.0), "P"));
    let missing = ObjectId::from_raw(piece.raw() + 100).unwrap();
    assert_eq!(
        Fragment::extract(&doc, &[piece, missing]),
        Err(EditError::UnknownObject(missing))
    );
}

#[test]
fn fragments_round_trip_through_json_and_insert_with_new_ids() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P"));
    let cat = pattern_catalog();
    let f = Fragment::extract(&doc, &[piece]).unwrap();
    let back = Fragment::from_json(&f.to_json(), &cat).unwrap();
    assert_eq!(back, f);
    let mut ed = Editor::from_parts(doc.clone(), History::default(), cat.clone());
    let map = ed
        .edit(&label(), None, |tx| tx.insert_fragment(&back))
        .unwrap();
    let new_piece = map[&piece];
    assert_ne!(new_piece, piece);
    assert_eq!(map.len(), 10);
    let g = PatternGeometry::build(ed.document());
    assert_eq!(g.pieces().len(), 2);
    assert!(g.issues().is_empty());
}

#[test]
fn an_inserted_fragment_is_one_undo_step() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P"));
    let f = Fragment::extract(&doc, &[piece]).unwrap();
    let mut ed = Editor::from_parts(doc.clone(), History::default(), pattern_catalog());
    ed.edit(&label(), None, |tx| tx.insert_fragment(&f))
        .unwrap();
    assert_eq!(ed.document().len(), 20);
    assert_eq!(ed.undo(), Ok(true));
    assert_eq!(ed.document().content(), doc.content());
}

#[test]
fn references_are_rewritten_to_the_new_ids() {
    let cat = geo_catalog();
    let mut ed = Editor::new(cat.clone());
    let (target, holder) = ed
        .edit(&label(), None, |tx| {
            let target = tx.insert(&note(), ParamValues::new())?;
            let holder = tx.insert(
                &note(),
                ParamValues::from([(p("anchor"), Value::Ref(Some(target)))]),
            )?;
            Ok::<_, EditError>((target, holder))
        })
        .unwrap();
    let f = Fragment::extract(ed.document(), &[holder]).unwrap();
    assert_eq!(f.objects().len(), 2);
    let map = ed
        .edit(&label(), None, |tx| tx.insert_fragment(&f))
        .unwrap();
    let copy = ed.document().object(map[&holder]).unwrap();
    assert_eq!(
        copy.value(&p("anchor")),
        Some(&Value::Ref(Some(map[&target])))
    );
}

#[test]
fn a_reference_cycle_is_refused_and_changes_nothing() {
    let cat = geo_catalog();
    let f = Fragment::from_json(CYCLE, &cat).unwrap();
    let mut ed = Editor::new(cat);
    let err = ed
        .edit(&label(), None, |tx| tx.insert_fragment(&f))
        .unwrap_err();
    assert!(matches!(err, EditError::RefTarget { .. }));
    assert!(ed.document().is_empty());
}

#[test]
fn foreign_or_newer_fragments_are_refused() {
    let cat = pattern_catalog();
    for (text, kind) in [
        ("hello", "json"),
        (
            r#"{"format": "something-else", "version": 1, "roots": [], "objects": []}"#,
            "tag",
        ),
        (
            r#"{"format": "seamwright-fragment", "version": 2, "roots": [], "objects": []}"#,
            "version",
        ),
        (
            r#"{"format": "seamwright-fragment", "version": 1, "roots": [9], "objects": []}"#,
            "dangling",
        ),
    ] {
        let err = Fragment::from_json(text, &cat).unwrap_err();
        let ok = match kind {
            "json" => matches!(err.kind, ReadErrorKind::Json { .. }),
            "tag" => matches!(err.kind, ReadErrorKind::WrongFormatTag { .. }),
            "version" => matches!(err.kind, ReadErrorKind::UnsupportedFormatVersion { .. }),
            _ => matches!(err.kind, ReadErrorKind::DanglingReference(_)),
        };
        assert!(ok, "{kind}: {err}");
    }
    assert!(matches!(
        Fragment::from_json(&" ".repeat(MAX_FRAGMENT_BYTES + 1), &cat)
            .unwrap_err()
            .kind,
        ReadErrorKind::EntryTooLarge { .. }
    ));
}

#[test]
fn malformed_contents_are_refused_with_a_pointer() {
    let cat = geo_catalog();
    let cases = [
        (r#"[]"#, "", ReadErrorKind::Shape { expected: "object" }),
        (
            r#"{"format": "seamwright-fragment", "version": 1, "roots": [], "objects": [{"id": 1, "kind": "geo.nothing", "values": {}}]}"#,
            "/objects/0/kind",
            ReadErrorKind::UnknownKind(KindId::parse("geo.nothing").unwrap()),
        ),
        (
            r#"{"format": "seamwright-fragment", "version": 1, "roots": [], "objects": [{"id": 1, "kind": "geo.note", "values": {"width": {"text": "x"}}}]}"#,
            "/objects/0/values/width",
            ReadErrorKind::Schema(crate::SchemaError::TypeMismatch {
                name: p("width"),
                expected: "number",
                found: "text",
            }),
        ),
        (
            r#"{"format": "seamwright-fragment", "version": 1, "roots": [], "objects": [{"id": 1, "kind": "geo.note", "values": {}}, {"id": 1, "kind": "geo.note", "values": {}}]}"#,
            "/objects/1/id",
            ReadErrorKind::DuplicateObject(ObjectId::from_raw(1).unwrap()),
        ),
        (
            r#"{"format": "seamwright-fragment", "version": 1, "roots": [], "objects": [{"id": 1, "kind": "geo.note", "values": {"anchor": {"ref": 5}}}]}"#,
            "/objects/0/values/anchor",
            ReadErrorKind::DanglingReference(ObjectId::from_raw(5).unwrap()),
        ),
    ];
    for (text, pointer, kind) in cases {
        let err = Fragment::from_json(text, &cat).unwrap_err();
        assert_eq!(err.kind, kind, "{text}");
        assert_eq!(
            err.location.pointer.as_deref().unwrap_or(""),
            pointer,
            "{text}"
        );
    }
}
