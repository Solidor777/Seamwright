// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the creation commands, and the helpers they share.

use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{Document, ParamName, ParamValues, Value};

use crate::builtin::{CMD_UNDO, builtin_registry};
use crate::{CommandError, CommandId, Session};

mod freehand;
mod polygon;
mod round_trip;
mod shapes;
mod spiral;

/// A session over the built-in registry with one new document active.
pub(in crate::builtin::pattern) fn pattern_session() -> Session {
    let registry = Arc::new(builtin_registry().unwrap());
    let mut session = Session::new(registry);
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// Runs the command `id` with `params`, as one run with its own gesture.
pub(in crate::builtin::pattern) fn run(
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
pub(in crate::builtin::pattern) fn geometry(session: &Session) -> PatternGeometry {
    PatternGeometry::build(session.active_document().unwrap().editor().document())
}

/// A copy of the active document, compared through its content.
pub(in crate::builtin::pattern) fn snapshot(session: &Session) -> Document {
    session
        .active_document()
        .unwrap()
        .editor()
        .document()
        .clone()
}

/// Undoes the last step of the active document.
pub(in crate::builtin::pattern) fn undo(session: &mut Session) {
    run(session, CMD_UNDO, &[]).unwrap();
}

/// Asserts that `actual` is within `tolerance` of `expected`, both in millimetres.
fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// A list of points from `(x, y)` pairs in millimetres.
fn points(pairs: &[(f64, f64)]) -> Value {
    Value::List(
        pairs
            .iter()
            .map(|(x, y)| Value::Point(DVec2::new(*x, *y)))
            .collect(),
    )
}

/// A list of choices from option ids.
fn choices(ids: &[&str]) -> Value {
    Value::List(
        ids.iter()
            .map(|id| Value::Choice((*id).to_owned()))
            .collect(),
    )
}

/// Asserts that `actual` is within `tolerance` millimetres of `expected` in both coordinates.
fn assert_point_close(actual: DVec2, expected: DVec2, tolerance: f64) {
    assert!(
        (actual - expected).abs().max_element() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}
