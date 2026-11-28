// SPDX-License-Identifier: GPL-3.0-only
//! Helpers the pattern command tests share: sessions, command runs, snapshots and the common
//! test pieces.

use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourGeom, ContourRole, GuideView, PatternGeometry, PatternKinds, SegmentView,
};
use seamwright_doc::{Document, Message, ObjectId, ParamName, ParamValues, Value};
use seamwright_geom::{Aabb, Path};

use super::ops::{ContourDesc, EdgeDesc, NodeDesc, PieceDesc, insert_piece};
use crate::builtin::{CMD_SET_PARAM, CMD_UNDO, builtin_registry};
use crate::{CommandError, CommandId, Selection, Session};

/// A session over the built-in registry with one new document active.
pub(crate) fn pattern_session() -> Session {
    let registry = Arc::new(builtin_registry().unwrap());
    let mut session = Session::new(registry);
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// Runs the command `id` with `params`, as one run with its own gesture.
pub(crate) fn run(
    session: &mut Session,
    id: &str,
    params: &[(&str, Value)],
) -> Result<(), CommandError> {
    let values: ParamValues = params
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect();
    session.run(&CommandId::parse(id).unwrap(), &values, None)
}

/// The geometry of the active document.
pub(crate) fn geometry(session: &Session) -> PatternGeometry {
    PatternGeometry::build(session.active_document().unwrap().editor().document())
}

/// A copy of the active document, compared through its content.
pub(crate) fn snapshot(session: &Session) -> Document {
    session
        .active_document()
        .unwrap()
        .editor()
        .document()
        .clone()
}

/// Undoes the last step of the active document.
pub(crate) fn undo(session: &mut Session) {
    run(session, CMD_UNDO, &[]).unwrap();
}

/// Asserts that `actual` is within `tolerance` of `expected`, both in millimetres.
pub(crate) fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// A list of points from `(x, y)` pairs in millimetres.
pub(crate) fn points(pairs: &[(f64, f64)]) -> Value {
    Value::List(
        pairs
            .iter()
            .map(|(x, y)| Value::Point(DVec2::new(*x, *y)))
            .collect(),
    )
}

/// A list of choices from option ids.
pub(crate) fn choices(ids: &[&str]) -> Value {
    Value::List(
        ids.iter()
            .map(|id| Value::Choice((*id).to_owned()))
            .collect(),
    )
}

/// Asserts that `actual` is within `tolerance` millimetres of `expected` in both coordinates.
pub(crate) fn assert_point_close(actual: DVec2, expected: DVec2, tolerance: f64) {
    assert!(
        (actual - expected).abs().max_element() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// Creates a 200 mm by 100 mm rectangle piece with its lower-left corner at the origin and
/// returns the piece, which the command leaves selected.
pub(crate) fn piece_200x100(session: &mut Session) -> ObjectId {
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    run(session, "pattern.create_rectangle", &size).unwrap();
    session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap()
}

/// The bounds in millimetres of each internal contour of `piece`, in the piece's order.
pub(crate) fn internal_bounds(session: &Session, piece: ObjectId) -> Vec<Aabb> {
    geometry(session)
        .piece(piece)
        .unwrap()
        .internals
        .iter()
        .map(|contour| contour.path.bounds())
        .collect()
}

/// The segment object at `index` along the outline of `piece`.
pub(crate) fn outline_segment(session: &Session, piece: ObjectId, index: usize) -> ObjectId {
    geometry(session).piece(piece).unwrap().outline.edges[index].segment
}

/// The last internal contour of `piece`.
pub(crate) fn last_internal(session: &Session, piece: ObjectId) -> ContourGeom {
    geometry(session)
        .piece(piece)
        .unwrap()
        .internals
        .last()
        .unwrap()
        .clone()
}

/// Sets the locked flag of `id` through the document's own parameter command.
pub(crate) fn lock(session: &mut Session, id: ObjectId) {
    let params = [
        ("objects", Value::RefList(vec![id])),
        ("param", Value::Text("locked".to_owned())),
        ("value", Value::Bool(true)),
    ];
    run(session, CMD_SET_PARAM, &params).unwrap();
}

/// Creates three 10 mm squares named `names` and returns their piece ids in creation order.
pub(crate) fn three_pieces_named(
    session: &mut Session,
    names: [&str; 3],
) -> (ObjectId, ObjectId, ObjectId) {
    let mut ids = Vec::new();
    for name in names {
        let params = [
            ("width", Value::mm(10.0)),
            ("height", Value::mm(10.0)),
            ("name", Value::Text(name.to_owned())),
        ];
        run(session, "pattern.create_rectangle", &params).unwrap();
        ids.push(
            session
                .active_document()
                .unwrap()
                .selection()
                .primary()
                .unwrap(),
        );
    }
    (ids[0], ids[1], ids[2])
}

/// Creates three 10 mm squares and returns their piece ids in creation order.
pub(crate) fn three_pieces(session: &mut Session) -> (ObjectId, ObjectId, ObjectId) {
    three_pieces_named(session, ["A", "B", "C"])
}

/// The selected ids of the active document in ascending order.
pub(crate) fn selected(session: &Session) -> Vec<ObjectId> {
    let mut ids = session
        .active_document()
        .unwrap()
        .selection()
        .ids()
        .to_vec();
    ids.sort();
    ids
}

/// Selects `ids` through the session; the last id is the primary. Every id must be unlocked.
pub(crate) fn set_selected(session: &mut Session, ids: &[ObjectId]) {
    let locked = geometry(session);
    assert!(
        ids.iter().all(|&id| !locked.is_locked(id)),
        "set_selected is given a locked object"
    );
    set_selected_unchecked(session, ids);
}

/// Selects `ids` through the session, locked objects included; the last id is the primary.
pub(crate) fn set_selected_unchecked(session: &mut Session, ids: &[ObjectId]) {
    let handle = session.active().unwrap();
    let selection = Selection::from_ids(ids.iter().copied());
    assert!(session.set_selection(handle, selection));
}

/// Whether the locked flag of `id` is set on the object itself.
pub(crate) fn piece_locked(session: &Session, id: ObjectId) -> bool {
    session
        .active_document()
        .unwrap()
        .editor()
        .document()
        .object(id)
        .and_then(|object| object.value(&ParamName::new("locked").unwrap()))
        .is_some_and(|value| *value == Value::Bool(true))
}

/// The number of undo steps of the active document.
pub(crate) fn undo_len(session: &Session) -> usize {
    session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len()
}

/// A parameter name from text.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// Creates a selected triangle through (0, 0), (100, 0) and (30, 100) millimetres whose first
/// segment is a Bezier with `handle_start` (10, 20) and `handle_end` (-10, 10), and returns the
/// piece and that segment.
pub(crate) fn bezier_triangle(session: &mut Session) -> (ObjectId, ObjectId) {
    let node = |x: f64, y: f64, edge: EdgeDesc| NodeDesc {
        at: DVec2::new(x, y),
        smooth: false,
        edge,
    };
    let bezier = EdgeDesc::Bezier {
        handle_start: DVec2::new(10.0, 20.0),
        handle_end: DVec2::new(-10.0, 10.0),
    };
    let desc = PieceDesc {
        name: String::new(),
        outline: ContourDesc {
            role: ContourRole::Outline,
            closed: true,
            nodes: vec![
                node(0.0, 0.0, bezier),
                node(100.0, 0.0, EdgeDesc::Line),
                node(30.0, 100.0, EdgeDesc::Line),
            ],
        },
        internals: Vec::new(),
    };
    let piece = insert_desc(session, &desc);
    (piece, outline_segment(session, piece, 0))
}

/// Inserts the piece `desc` in one edit, selects it and returns it.
pub(crate) fn insert_desc(session: &mut Session, desc: &PieceDesc) -> ObjectId {
    let label = Message::parse("pattern.create_polygon").unwrap();
    let piece = session
        .active_document_mut()
        .unwrap()
        .editor_mut()
        .edit(&label, None, |tx| insert_piece(tx, desc))
        .unwrap();
    set_selected(session, &[piece]);
    piece
}

/// Creates a rectangle piece of `size` millimetres with its lower-left corner at `min`, which
/// the command leaves selected, and returns it.
pub(crate) fn rect(session: &mut Session, min: DVec2, size: DVec2) -> ObjectId {
    let params = [
        ("corner", Value::Point(min)),
        ("width", Value::mm(size.x)),
        ("height", Value::mm(size.y)),
    ];
    run(session, "pattern.create_rectangle", &params).unwrap();
    session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap()
}

/// The length in millimetres of the outline of `piece`.
pub(crate) fn outline_length(session: &Session, piece: ObjectId) -> f64 {
    geometry(session)
        .piece(piece)
        .unwrap()
        .outline
        .path
        .length()
}

/// The `handle_start` offset in millimetres of the segment `segment`.
pub(crate) fn handle_start(session: &Session, segment: ObjectId) -> DVec2 {
    let object = snapshot(session);
    SegmentView::read(object.object(segment).unwrap())
        .unwrap()
        .handle_start
}

/// Adds a guide through `origin` millimetres at `angle` radians and returns it.
pub(crate) fn add_guide(session: &mut Session, origin: DVec2, angle: f64) -> ObjectId {
    let kinds = PatternKinds::new();
    let values = ParamValues::from([
        (pn("origin"), Value::Point(origin)),
        (pn("angle"), Value::rad(angle)),
    ]);
    let label = Message::parse("pattern.create_polygon").unwrap();
    session
        .active_document_mut()
        .unwrap()
        .editor_mut()
        .edit(&label, None, |tx| tx.insert(&kinds.guide, values))
        .unwrap()
}

/// The angle in radians of the guide `guide`.
pub(crate) fn guide_angle(session: &Session, guide: ObjectId) -> f64 {
    let document = snapshot(session);
    GuideView::read(document.object(guide).unwrap())
        .unwrap()
        .angle
}

/// The vertex of the outline of `piece` at `index`, in outline order.
pub(crate) fn vertex(session: &Session, piece: ObjectId, index: usize) -> ObjectId {
    geometry(session).piece(piece).unwrap().outline.vertices()[index]
}

/// The first segment of the outline of `piece`.
pub(crate) fn first_segment(session: &Session, piece: ObjectId) -> ObjectId {
    outline_segment(session, piece, 0)
}

/// The number of internal contours of `piece`.
pub(crate) fn internals_len(session: &Session, piece: ObjectId) -> usize {
    geometry(session).piece(piece).unwrap().internals.len()
}

/// The position in millimetres of the point `point`.
pub(crate) fn point_at(session: &Session, point: ObjectId) -> DVec2 {
    geometry(session).point(point).unwrap()
}

/// The exact bounds of the object `id` in millimetres.
pub(crate) fn bounds(session: &Session, id: ObjectId) -> Aabb {
    super::ops::objects_bounds(&geometry(session), &[id]).unwrap()
}

/// The primary selection of the active document, which a creation command leaves on its piece.
pub(crate) fn selected_piece(session: &Session) -> ObjectId {
    session
        .active_document()
        .unwrap()
        .selection()
        .primary()
        .unwrap()
}

/// Creates a closed piece from the polygon vertices `vertices`, their `kinds` and their out-handles
/// and returns the first segment of its outline.
pub(crate) fn polygon_piece(
    session: &mut Session,
    vertices: &[(f64, f64)],
    kinds: &[&str],
    handles: &[(f64, f64)],
) -> ObjectId {
    let params = [
        ("vertices", points(vertices)),
        ("kinds", choices(kinds)),
        ("handles", points(handles)),
    ];
    run(session, "pattern.create_polygon", &params).unwrap();
    let piece = selected_piece(session);
    first_segment(session, piece)
}

/// Creates a piece whose first segment is a cubic Bezier from (0, 0) to (100, 0) that bulges above
/// the x axis, and returns that segment.
pub(crate) fn bezier_piece_segment(session: &mut Session) -> ObjectId {
    let vertices = [(0.0, 0.0), (100.0, 0.0), (100.0, -50.0), (0.0, -50.0)];
    let kinds = ["bezier", "bezier", "corner", "corner"];
    let handles = [(20.0, 40.0), (20.0, -40.0), (0.0, 0.0), (0.0, 0.0)];
    polygon_piece(session, &vertices, &kinds, &handles)
}

/// Creates a 100 mm by 50 mm rectangle piece and returns its first segment, a 100 mm line from the
/// lower-left corner.
pub(crate) fn line_segment_piece(session: &mut Session) -> ObjectId {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    run(session, "pattern.create_rectangle", &size).unwrap();
    let piece = selected_piece(session);
    first_segment(session, piece)
}

/// Creates a piece whose first segment is a conic from (0, 0) to (100, 0) with control point
/// (50, 50) and weight 0.8, and returns that segment.
pub(crate) fn conic_piece_segment(session: &mut Session) -> ObjectId {
    let node = |x: f64, y: f64, edge: EdgeDesc| NodeDesc {
        at: DVec2::new(x, y),
        smooth: false,
        edge,
    };
    let conic = EdgeDesc::Conic {
        control: DVec2::new(50.0, 50.0),
        weight: 0.8,
    };
    let desc = PieceDesc {
        name: String::new(),
        outline: ContourDesc {
            role: ContourRole::Outline,
            closed: true,
            nodes: vec![
                node(0.0, 0.0, conic),
                node(100.0, 0.0, EdgeDesc::Line),
                node(100.0, -50.0, EdgeDesc::Line),
                node(0.0, -50.0, EdgeDesc::Line),
            ],
        },
        internals: Vec::new(),
    };
    let piece = insert_desc(session, &desc);
    first_segment(session, piece)
}

/// Creates a freehand circle piece of radius 50 mm fitted to 360 samples with a tolerance of
/// 0.01 mm, which gives it many vertices, and returns the piece.
pub(crate) fn dense_freehand_circle(session: &mut Session) -> ObjectId {
    let samples: Vec<(f64, f64)> = (0..360)
        .map(|i| {
            let a = f64::from(i).to_radians();
            (50.0 * a.cos(), 50.0 * a.sin())
        })
        .collect();
    let params = [
        ("samples", points(&samples)),
        ("tolerance", Value::mm(0.01)),
    ];
    run(session, "pattern.create_freehand", &params).unwrap();
    selected_piece(session)
}

/// The curves of the segment `segment` as an open path.
pub(crate) fn segment_path(session: &Session, segment: ObjectId) -> Path {
    let geometry = geometry(session);
    let contour = geometry.owner(segment).unwrap().contour.unwrap();
    let contour = geometry.contour(contour).unwrap();
    let edge = geometry.edge(segment).unwrap();
    Path::new(contour.path.curves()[edge.curves.clone()].to_vec(), false).unwrap()
}

/// The typed values of the segment `segment`.
pub(crate) fn segment_view(session: &Session, segment: ObjectId) -> SegmentView {
    let open = session.active_document().unwrap();
    SegmentView::read(open.editor().document().object(segment).unwrap()).unwrap()
}

/// The outline of `piece` as a closed path.
pub(crate) fn outline_path(session: &Session, piece: ObjectId) -> Path {
    geometry(session).piece(piece).unwrap().outline.path.clone()
}

/// The number of vertices of the outline of `piece`.
pub(crate) fn vertex_count_of(session: &Session, piece: ObjectId) -> usize {
    geometry(session)
        .piece(piece)
        .unwrap()
        .outline
        .vertices()
        .len()
}

/// The curve points of a gentle spline from (0, 0) to (100, 0), in millimetres.
pub(crate) const GENTLE: [(f64, f64); 2] = [(30.0, 5.0), (70.0, 5.0)];

/// The curve points of a medium spline from (0, 0) to (100, 0), in millimetres.
pub(crate) const MEDIUM: [(f64, f64); 2] = [(30.0, 40.0), (70.0, 40.0)];

/// The curve points of a tight spline from (0, 0) to (100, 0), in millimetres.
pub(crate) const TIGHT: [(f64, f64); 5] = [
    (20.0, 30.0),
    (35.0, -25.0),
    (50.0, 30.0),
    (65.0, -25.0),
    (80.0, 30.0),
];

/// Creates a closed piece whose first segment is the spline from (0, 0) to (100, 0) through the
/// curve points `vias`, and returns that segment.
pub(crate) fn spline_piece(session: &mut Session, vias: &[(f64, f64)]) -> ObjectId {
    let mut vertices = vec![(0.0, 0.0)];
    vertices.extend_from_slice(vias);
    vertices.extend([(100.0, 0.0), (100.0, -50.0), (0.0, -50.0)]);
    let mut kinds = vec!["corner"];
    kinds.extend(vias.iter().map(|_| "curve"));
    kinds.extend(["corner", "corner", "corner"]);
    polygon_piece(session, &vertices, &kinds, &[])
}

/// Creates a closed piece whose first segment is the medium spline and returns that segment.
pub(crate) fn spline_piece_segment(session: &mut Session) -> ObjectId {
    spline_piece(session, &MEDIUM)
}
