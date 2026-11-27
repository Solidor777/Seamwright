// SPDX-License-Identifier: GPL-3.0-only
//! Shared test fixtures: pattern documents built through the editor, and tolerance comparisons.

use std::sync::Arc;

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{
    ContourRole, NAMESPACE, PatternGeometry, PatternKinds, SECTION_VERSION, kind_schemas,
};
use seamwright_doc::{
    Catalog, EditError, Editor, Message, Namespace, ObjectId, ParamName, ParamValues,
    SectionSchema, Transaction, Value,
};

use crate::canvas::CanvasScene;

/// A parameter name known to be valid.
fn name(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// Asserts that `a` and `b` differ by at most `tol`.
pub(crate) fn assert_close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// Asserts that every coordinate of `a` and `b` differs by at most `tol`.
pub(crate) fn assert_point_close(a: DVec2, b: DVec2, tol: f64) {
    assert!(
        (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// The geometry of the document that `build` fills in one edit, over the pattern kinds.
pub(crate) fn geometry_of(build: impl FnOnce(&mut Transaction<'_>)) -> PatternGeometry {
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
    let mut editor = Editor::new(Arc::new(catalog));
    let label = Message::parse("pattern.edit").unwrap();
    editor
        .edit(&label, None, |tx| {
            build(tx);
            Ok::<(), EditError>(())
        })
        .unwrap();
    PatternGeometry::build(editor.document())
}

/// Inserts a closed contour with the role `role` through the points `corners`, joined by line
/// segments, and returns its id.
fn polygon_contour(tx: &mut Transaction<'_>, corners: &[DVec2], role: ContourRole) -> ObjectId {
    let kinds = PatternKinds::new();
    let points: Vec<ObjectId> = corners
        .iter()
        .map(|c| {
            tx.insert(
                &kinds.point,
                ParamValues::from([(name("at"), Value::Point(*c))]),
            )
            .unwrap()
        })
        .collect();
    let segments: Vec<ObjectId> = (0..points.len())
        .map(|i| {
            let values = ParamValues::from([
                (name("start"), Value::Ref(Some(points[i]))),
                (
                    name("end"),
                    Value::Ref(Some(points[(i + 1) % points.len()])),
                ),
            ]);
            tx.insert(&kinds.segment, values).unwrap()
        })
        .collect();
    let values = ParamValues::from([
        (name("segments"), Value::RefList(segments)),
        (name("role"), Value::Choice(role.as_str().to_owned())),
    ]);
    tx.insert(&kinds.contour, values).unwrap()
}

/// The corners of the rectangle with the corner `min` and the size `size`, counter-clockwise.
fn rect_corners(min: DVec2, size: DVec2) -> [DVec2; 4] {
    [
        min,
        min + dvec2(size.x, 0.0),
        min + size,
        min + dvec2(0.0, size.y),
    ]
}

/// Inserts a piece whose outline passes through `corners` with line segments and returns it.
pub(crate) fn polygon_piece(tx: &mut Transaction<'_>, corners: &[DVec2]) -> ObjectId {
    let outline = polygon_contour(tx, corners, ContourRole::Outline);
    let values = ParamValues::from([(name("outline"), Value::Ref(Some(outline)))]);
    tx.insert(&PatternKinds::new().piece, values).unwrap()
}

/// Inserts a rectangular piece with the corner `min` and the size `size` in millimetres.
pub(crate) fn rect_piece(tx: &mut Transaction<'_>, min: DVec2, size: DVec2) -> ObjectId {
    polygon_piece(tx, &rect_corners(min, size))
}

/// Adds a rectangular hole contour with the corner `min` and the size `size` in millimetres to
/// `piece` and returns the contour.
pub(crate) fn rect_hole(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
) -> ObjectId {
    let hole = polygon_contour(tx, &rect_corners(min, size), ContourRole::Hole);
    tx.set(piece, &name("internals"), Value::RefList(vec![hole]))
        .unwrap();
    hole
}

/// The total area in square millimetres of the fill triangles of `scene`.
pub(crate) fn fill_area(scene: &CanvasScene) -> f64 {
    scene
        .fills
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let p = |i: usize| dvec2(f64::from(t[i].pos[0]), f64::from(t[i].pos[1]));
            let (a, b, c) = (p(0), p(1), p(2));
            ((b - a).perp_dot(c - a) / 2.0).abs()
        })
        .sum()
}
