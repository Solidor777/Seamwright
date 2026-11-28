// SPDX-License-Identifier: GPL-3.0-only
//! Helpers the pattern command tests share: sessions, command runs, snapshots and the common
//! test pieces.

use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::{ContourGeom, PatternGeometry};
use seamwright_doc::{Document, ObjectId, ParamName, ParamValues, Value};
use seamwright_geom::Aabb;

use crate::builtin::{CMD_SET_PARAM, CMD_UNDO, builtin_registry};
use crate::{CommandError, CommandId, Session};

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
