// SPDX-License-Identifier: GPL-3.0-only
use glam::{DVec2, dvec2};
use seamwright_doc::pattern::SideGeom;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};

use super::{TOOL_FREE_SEW, TOOL_SEW};
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, geometry, lock, pattern_session, points, rect, run,
};
use crate::{PointerInput, Preview, Session, ToolError, ToolId, ToolInput, ToolProgress};

/// The pick distance of the clicks, millimetres.
const TOLERANCE_MM: f64 = 2.0;

/// A session with two 100 mm by 50 mm rectangles, 100 mm apart, and the tool `tool` running.
fn started(tool: &str) -> (Session, ObjectId, ObjectId) {
    let mut session = pattern_session();
    let a = rect(&mut session, DVec2::ZERO, dvec2(100.0, 50.0));
    let b = rect(&mut session, dvec2(200.0, 0.0), dvec2(100.0, 50.0));
    start(&mut session, tool);
    (session, a, b)
}

/// Starts the tool `tool`.
fn start(session: &mut Session, tool: &str) {
    let id = ToolId::parse(tool).unwrap();
    session.start_tool(&id, &ParamValues::new()).unwrap();
}

/// Clicks at (`x`, `y`), millimetres.
fn click(session: &mut Session, x: f64, y: f64) -> Result<ToolProgress, ToolError> {
    let pointer = PointerInput::click(dvec2(x, y), TOLERANCE_MM);
    session.tool_input(ToolInput::Pointer(pointer))
}

/// Clicks each place in turn; every click is taken.
fn clicks(session: &mut Session, places: &[(f64, f64)]) -> ToolProgress {
    let mut progress = ToolProgress::Continue;
    for &(x, y) in places {
        progress = click(session, x, y).unwrap();
    }
    progress
}

/// What the running tool shows with the pointer at (`x`, `y`).
fn preview(session: &Session, x: f64, y: f64) -> Preview {
    let pointer = PointerInput::click(dvec2(x, y), TOLERANCE_MM);
    session.tool_preview(&pointer).unwrap()
}

/// The start, end and length of both sides of the one seam.
fn sides(session: &Session) -> [(DVec2, DVec2, f64); 2] {
    let document = session.active_document().unwrap().editor().document();
    let kinds = SewingKinds::new();
    let mut seams = document.objects_of_kind(&kinds.seam);
    let seam = SeamView::read(seams.next().unwrap()).unwrap();
    assert!(seams.next().is_none());
    let geometry = geometry(session);
    seam.sides.map(|side| {
        let side = SideGeom::read(&geometry, &side).unwrap();
        (side.at(0.0).point, side.at(1.0).point, side.length_mm())
    })
}

/// Asserts that a side runs from `from` to `to`.
fn assert_runs(side: (DVec2, DVec2, f64), from: (f64, f64), to: (f64, f64)) {
    assert_point_close(side.0, dvec2(from.0, from.1), 1e-6);
    assert_point_close(side.1, dvec2(to.0, to.1), 1e-6);
}

/// The key of the message an input was refused with.
fn rejected(result: Result<ToolProgress, ToolError>) -> String {
    match result {
        Err(ToolError::Rejected(message)) => message.key().to_string(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Whether the running tool's prompt takes a step back.
fn takes_back(session: &Session) -> bool {
    let prompt = session.tool_prompt().unwrap();
    prompt.accepts.contains(&crate::PickKind::Back)
}

#[test]
fn clicks_near_matching_ends_sew_without_a_twist() {
    let (mut session, _, _) = started(TOOL_SEW);
    let done = clicks(&mut session, &[(100.0, 40.0), (200.0, 40.0)]);
    assert_eq!(done, ToolProgress::Finished);
    let [a, b] = sides(&session);
    assert_runs(a, (100.0, 50.0), (100.0, 0.0));
    assert_runs(b, (200.0, 50.0), (200.0, 0.0));

    let (mut session, _, _) = started(TOOL_SEW);
    clicks(&mut session, &[(100.0, 40.0), (200.0, 10.0)]);
    let [_, b] = sides(&session);
    assert_runs(b, (200.0, 0.0), (200.0, 50.0));
}

#[test]
fn the_first_edge_again_is_refused() {
    let (mut session, _, _) = started(TOOL_SEW);
    clicks(&mut session, &[(100.0, 40.0)]);
    // The pointer has not left the edge just chosen.
    assert_eq!(preview(&session, 100.0, 10.0).refused, None);
    assert_eq!(
        rejected(click(&mut session, 100.0, 10.0)),
        "sewing.same_edge"
    );
    assert!(takes_back(&session));
    assert_eq!(
        clicks(&mut session, &[(200.0, 40.0)]),
        ToolProgress::Finished
    );
}

#[test]
fn an_edge_is_sewn_to_an_inner_line() {
    let (mut session, a, _) = started(TOOL_SEW);
    let line = [
        ("vertices", points(&[(20.0, 25.0), (80.0, 25.0)])),
        ("closed", Value::Bool(false)),
        ("piece", Value::Ref(Some(a))),
    ];
    run(&mut session, "pattern.add_internal_polygon", &line).unwrap();
    start(&mut session, TOOL_SEW);
    let done = clicks(&mut session, &[(70.0, 25.0), (200.0, 40.0)]);
    assert_eq!(done, ToolProgress::Finished);
    let [inner, edge] = sides(&session);
    assert_runs(inner, (80.0, 25.0), (20.0, 25.0));
    assert_runs(edge, (200.0, 50.0), (200.0, 0.0));
}

#[test]
fn back_takes_back_one_click() {
    let (mut session, _, _) = started(TOOL_SEW);
    assert!(!takes_back(&session));
    clicks(&mut session, &[(100.0, 40.0)]);
    session.tool_input(ToolInput::Back).unwrap();
    assert!(!takes_back(&session));
    clicks(&mut session, &[(200.0, 40.0), (100.0, 40.0)]);
    let [a, _] = sides(&session);
    assert_runs(a, (200.0, 50.0), (200.0, 0.0));

    let (mut session, _, _) = started(TOOL_FREE_SEW);
    clicks(&mut session, &[(100.0, 10.0), (100.0, 40.0), (200.0, 5.0)]);
    session.tool_input(ToolInput::Back).unwrap();
    session.tool_input(ToolInput::Back).unwrap();
    clicks(&mut session, &[(100.0, 30.0), (200.0, 10.0), (200.0, 40.0)]);
    let [a, b] = sides(&session);
    assert_runs(a, (100.0, 10.0), (100.0, 30.0));
    assert_runs(b, (200.0, 10.0), (200.0, 40.0));
}

#[test]
fn four_clicks_sew_two_stretches() {
    for locked in [false, true] {
        let (mut session, a, b) = started(TOOL_FREE_SEW);
        if locked {
            lock(&mut session, a);
            lock(&mut session, b);
            start(&mut session, TOOL_FREE_SEW);
        }
        let places = [(100.0, 10.0), (100.0, 40.0), (200.0, 10.0), (200.0, 45.0)];
        for (index, &(x, y)) in places[..3].iter().enumerate() {
            clicks(&mut session, &[(x, y)]);
            // The pointer has not left the start just clicked.
            if index != 1 {
                assert_eq!(preview(&session, x, y).refused, None);
                assert_eq!(rejected(click(&mut session, x, y)), "sewing.no_length");
            }
        }
        assert_eq!(clicks(&mut session, &places[3..]), ToolProgress::Finished);
        let [first, second] = sides(&session);
        assert_runs(first, (100.0, 10.0), (100.0, 40.0));
        assert_runs(second, (200.0, 10.0), (200.0, 45.0));
    }
}

#[test]
fn the_fourth_click_snaps_to_the_first_length() {
    for (y, length) in [(36.0, 30.0), (44.0, 39.0)] {
        let (mut session, _, _) = started(TOOL_FREE_SEW);
        let places = [(100.0, 10.0), (100.0, 40.0), (200.0, 5.0), (200.0, y)];
        clicks(&mut session, &places);
        let [_, b] = sides(&session);
        assert_close(b.2, length, 1e-6);
    }
}

#[test]
fn a_typed_length_needs_only_a_direction() {
    let (mut session, _, _) = started(TOOL_FREE_SEW);
    clicks(&mut session, &[(100.0, 10.0), (100.0, 40.0), (200.0, 5.0)]);
    let length = ToolInput::Value {
        name: ParamName::new("length").unwrap(),
        value: Value::mm(40.0),
    };
    session.tool_input(length).unwrap();
    assert_eq!(preview(&session, 200.0, 5.0).refused, None);
    assert_eq!(
        clicks(&mut session, &[(200.0, 11.0)]),
        ToolProgress::Finished
    );
    let [_, b] = sides(&session);
    assert_runs(b, (200.0, 5.0), (200.0, 45.0));
}
