// SPDX-License-Identifier: GPL-3.0-only
//! Shared test fixtures: a catalog with one section and two kinds, and short constructors.

use std::f64::consts::TAU;
use std::sync::Arc;

use glam::DVec2;

use glam::dvec2;

use glam::DVec3;

use crate::cloth::ClothView;
use crate::pattern::{
    NAMESPACE, PatternKinds, PieceView, SECTION_VERSION, SegmentShape, SegmentView, kind_schemas,
};
use crate::{
    Blob, Catalog, ChoiceOption, Document, EditError, Editor, KindId, KindSchema, Message,
    Namespace, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, SectionSchema,
    Transaction, Unit, Value,
};

/// A parameter name known to be valid.
pub(crate) fn p(name: &str) -> ParamName {
    ParamName::new(name).unwrap()
}

/// A message with the key `key` and no arguments.
pub(crate) fn msg(key: &str) -> Message {
    Message::parse(key).unwrap()
}

/// The id of the note kind.
pub(crate) fn note() -> KindId {
    KindId::parse("geo.note").unwrap()
}

/// The id of the shape kind.
pub(crate) fn shape() -> KindId {
    KindId::parse("geo.shape").unwrap()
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

/// A choice option whose label is its id.
fn option(id: &str) -> ChoiceOption {
    ChoiceOption {
        id: id.to_owned(),
        label: id.to_owned(),
        tip: String::new(),
    }
}

/// The parameters of the note kind: a text, a width in millimetres and an optional reference to
/// another note.
fn note_params() -> ParamSchema {
    ParamSchema::new(vec![
        def(
            "text",
            ParamType::Text {
                multiline: false,
                max_chars: 200,
            },
            Value::Text(String::new()),
        ),
        def(
            "width",
            ParamType::Number {
                unit: Unit::Millimetre,
                min: 0.0,
                max: 10_000.0,
            },
            Value::mm(10.0),
        ),
        def(
            "anchor",
            ParamType::Ref {
                kinds: vec![note()],
                optional: true,
            },
            Value::Ref(None),
        ),
    ])
    .unwrap()
}

/// The parameters of the shape kind: one of every remaining value type, and a list of points.
fn shape_params() -> ParamSchema {
    ParamSchema::new(vec![
        def("closed", ParamType::Bool, Value::Bool(false)),
        def("count", ParamType::Int { min: 0, max: 1000 }, Value::Int(1)),
        def(
            "angle",
            ParamType::Number {
                unit: Unit::Radian,
                min: -TAU,
                max: TAU,
            },
            Value::rad(0.0),
        ),
        def(
            "scale",
            ParamType::Number {
                unit: Unit::Dimensionless,
                min: 0.0,
                max: 100.0,
            },
            Value::number(1.0),
        ),
        def(
            "style",
            ParamType::Choice {
                options: vec![option("solid"), option("dashed")],
            },
            Value::Choice("solid".to_owned()),
        ),
        def("origin", ParamType::Point, Value::Point(DVec2::ZERO)),
        def(
            "parts",
            ParamType::RefList { kinds: vec![] },
            Value::RefList(vec![]),
        ),
        def(
            "source",
            ParamType::FilePath {
                save: false,
                extensions: vec![],
            },
            Value::Path("".into()),
        ),
        def("mesh", ParamType::Blob, Value::Blob(Blob::new(Vec::new()))),
        def(
            "vertices",
            ParamType::List {
                item: Box::new(ParamType::Point),
                min_len: 0,
                max_len: 64,
            },
            Value::List(vec![]),
        ),
    ])
    .unwrap()
}

/// A catalog with the section `geo` at version 1 and the kinds `geo.note` and `geo.shape`.
pub(crate) fn geo_catalog() -> Arc<Catalog> {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1))
        .unwrap();
    for (id, label, params) in [
        ("geo.note", "Note", note_params()),
        ("geo.shape", "Shape", shape_params()),
    ] {
        catalog
            .add_kind(KindSchema {
                id: KindId::parse(id).unwrap(),
                label: label.to_owned(),
                params,
            })
            .unwrap();
    }
    Arc::new(catalog)
}

/// A message to label an edit.
pub(crate) fn label() -> Message {
    msg("pattern.edit")
}

/// A catalog with the pattern section at its current version and the five pattern kinds.
pub(crate) fn pattern_catalog() -> Arc<Catalog> {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(NAMESPACE).unwrap(),
            SECTION_VERSION,
        ))
        .unwrap();
    for kind in kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    Arc::new(catalog)
}

/// Inserts a point at `at` millimetres and returns its id.
pub(crate) fn insert_point(tx: &mut Transaction<'_>, at: DVec2) -> ObjectId {
    let values = ParamValues::from([(p("at"), Value::Point(at))]);
    tx.insert(&PatternKinds::new().point, values).unwrap()
}

/// Inserts a line segment from the point `a` to the point `b` and returns its id.
pub(crate) fn insert_line(tx: &mut Transaction<'_>, a: ObjectId, b: ObjectId) -> ObjectId {
    let values = ParamValues::from([
        (p("start"), Value::Ref(Some(a))),
        (p("end"), Value::Ref(Some(b))),
    ]);
    tx.insert(&PatternKinds::new().segment, values).unwrap()
}

/// Inserts a piece named `name` whose outline is the rectangle with the corner `min` and the
/// size `size`, both in millimetres. The four line segments run counter-clockwise from `min`.
pub(crate) fn insert_rect_piece(
    tx: &mut Transaction<'_>,
    min: DVec2,
    size: DVec2,
    name: &str,
) -> ObjectId {
    let corners = [
        min,
        min + dvec2(size.x, 0.0),
        min + size,
        min + dvec2(0.0, size.y),
    ];
    insert_polygon_piece(tx, &corners, name)
}

/// Inserts a piece named `name` whose outline has straight sides through `corners` (millimetres,
/// in order) and returns its id.
pub(crate) fn insert_polygon_piece(
    tx: &mut Transaction<'_>,
    corners: &[DVec2],
    name: &str,
) -> ObjectId {
    let kinds = PatternKinds::new();
    let points: Vec<ObjectId> = corners.iter().map(|c| insert_point(tx, *c)).collect();
    let segments: Vec<ObjectId> = (0..points.len())
        .map(|i| insert_line(tx, points[i], points[(i + 1) % points.len()]))
        .collect();
    let contour = tx
        .insert(
            &kinds.contour,
            ParamValues::from([(p("segments"), Value::RefList(segments))]),
        )
        .unwrap();
    let values = ParamValues::from([
        (p("name"), Value::Text(name.to_owned())),
        (p("outline"), Value::Ref(Some(contour))),
    ]);
    tx.insert(&kinds.piece, values).unwrap()
}

/// A segment view of the given shape from the object 1 to the object 2, with every other field at
/// its default.
pub(crate) fn segment_view(shape: SegmentShape) -> SegmentView {
    SegmentView {
        id: ObjectId::from_raw(3).unwrap(),
        start: ObjectId::from_raw(1).unwrap(),
        end: ObjectId::from_raw(2).unwrap(),
        shape,
        handle_start: DVec2::ZERO,
        handle_end: DVec2::ZERO,
        weight: 1.0,
        via: Vec::new(),
        locked: false,
    }
}

/// Asserts that `actual` is within `tolerance` of `expected`, both in millimetres.
pub(crate) fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// Asserts that `actual` is within `tolerance` millimetres of `expected`.
pub(crate) fn assert_point_close(actual: DVec2, expected: DVec2, tolerance: f64) {
    assert!(
        actual.distance(expected) <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// Runs `build` as one edit on a fresh pattern document and returns the document with the
/// closure's result.
pub(crate) fn doc_with<R>(build: impl FnOnce(&mut Transaction<'_>) -> R) -> (Document, R) {
    let mut ed = Editor::new(pattern_catalog());
    let result = ed
        .edit(&label(), None, |tx| Ok::<_, EditError>(build(tx)))
        .unwrap();
    (ed.document().clone(), result)
}

/// Inserts a closed rectangle contour with the corner `min`, the size `size` (both in
/// millimetres) and the role `role`, appends it to the internals of `piece` and returns its id.
pub(crate) fn insert_internal_rect(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
    role: &str,
) -> ObjectId {
    let corners = [
        min,
        min + dvec2(size.x, 0.0),
        min + size,
        min + dvec2(0.0, size.y),
    ];
    insert_internal_polygon(tx, piece, &corners, role)
}

/// Inserts a closed contour with straight sides through `corners` (millimetres, in order) and the
/// role `role`, appends it to the internals of `piece` and returns its id.
pub(crate) fn insert_internal_polygon(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    corners: &[DVec2],
    role: &str,
) -> ObjectId {
    let kinds = PatternKinds::new();
    let points: Vec<ObjectId> = corners.iter().map(|c| insert_point(tx, *c)).collect();
    let segments: Vec<ObjectId> = (0..points.len())
        .map(|i| insert_line(tx, points[i], points[(i + 1) % points.len()]))
        .collect();
    let contour = tx
        .insert(
            &kinds.contour,
            ParamValues::from([
                (p("segments"), Value::RefList(segments)),
                (p("role"), Value::Choice(role.to_owned())),
            ]),
        )
        .unwrap();
    let mut internals = PieceView::read(tx.document().object(piece).unwrap())
        .unwrap()
        .internals;
    internals.push(contour);
    tx.set(piece, &p("internals"), Value::RefList(internals))
        .unwrap();
    contour
}

/// A catalog with the pattern section and kinds, the scene section and kinds, and the simulation
/// section (with its migration) and kinds.
pub(crate) fn cloth_catalog() -> Arc<Catalog> {
    let mut catalog = (*pattern_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1))
        .unwrap();
    for kind in crate::scene::kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    catalog
        .add_section(SectionSchema {
            migrate: Some(Arc::new(crate::cloth::migrate_section)),
            ..SectionSchema::new(
                Namespace::new(crate::cloth::NAMESPACE).unwrap(),
                crate::cloth::SECTION_VERSION,
            )
        })
        .unwrap();
    for kind in crate::cloth::kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    Arc::new(catalog)
}

/// A cloth on a square piece with the corner `min` and the side `side` (millimetres) whose
/// boundary is the four corners and the four side midpoints, held flat 300 mm along +Z.
pub(crate) fn square_cloth(piece: ObjectId, min: DVec2, side: f64) -> ClothView {
    let half = side / 2.0;
    let vertices: Vec<DVec2> = [
        (0.0, 0.0),
        (side, 0.0),
        (side, side),
        (0.0, side),
        (half, 0.0),
        (side, half),
        (half, side),
        (0.0, half),
    ]
    .iter()
    .map(|(x, y)| min + dvec2(*x, *y))
    .collect();
    let positions = vertices
        .iter()
        .map(|v| DVec3::new(v.x, v.y, 300.0))
        .collect();
    ClothView {
        piece,
        triangles: (1..7).map(|k| [0, k, k + 1]).collect(),
        boundary: vertices.len(),
        vertices,
        positions,
        start: None,
    }
}
