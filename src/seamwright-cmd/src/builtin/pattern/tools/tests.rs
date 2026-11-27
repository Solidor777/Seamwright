// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the drawing tools.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{PatternError, PatternGeometry, SegmentShape};
use seamwright_doc::{ParamName, ParamValues, Value};

use super::{TOOL_ELLIPSE, TOOL_FREEHAND, TOOL_POLYGON, TOOL_RECTANGLE};
use crate::builtin::pattern::create::tests::{geometry, pattern_session};
use crate::{Modifiers, PointerInput, Session, ToolError, ToolId, ToolInput, ToolProgress};

/// The pick distance of every gesture these tests send, in millimetres.
const TOLERANCE_MM: f64 = 1.0;

/// The tool id `text`.
fn tool(text: &str) -> ToolId {
    ToolId::parse(text).unwrap()
}

/// The parameter name `text`.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// A click at `at`, as a tool input.
fn click(at: DVec2) -> ToolInput {
    ToolInput::Pointer(PointerInput::click(at, TOLERANCE_MM))
}

/// A click at `at` with `modifiers` held.
fn click_with(at: DVec2, modifiers: Modifiers) -> ToolInput {
    let mut input = PointerInput::click(at, TOLERANCE_MM);
    input.modifiers = modifiers;
    ToolInput::Pointer(input)
}

/// A drag from `from` to `to` with `modifiers` held.
fn drag(from: DVec2, to: DVec2, modifiers: Modifiers) -> ToolInput {
    ToolInput::Pointer(PointerInput {
        press: from,
        release: to,
        samples: Vec::new(),
        dragged: true,
        modifiers,
        tolerance: TOLERANCE_MM,
    })
}

/// A drag through `points`, with every point a sample.
fn stroke(points: &[DVec2]) -> ToolInput {
    ToolInput::Pointer(PointerInput {
        press: points[0],
        release: points[points.len() - 1],
        samples: points.to_vec(),
        dragged: true,
        modifiers: Modifiers::default(),
        tolerance: TOLERANCE_MM,
    })
}

/// The geometry of the active document of `session`, for the tests that read pieces.
fn pieces_of(session: &Session) -> PatternGeometry {
    geometry(session)
}

/// Asserts that `actual` is within `tolerance` millimetres of `expected` in both coordinates.
fn assert_point_close(actual: DVec2, expected: DVec2, tolerance: f64) {
    assert!(
        (actual - expected).abs().max_element() <= tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

/// Starts the tool `id` with its default options on a fresh session.
fn started(id: &str) -> Session {
    let mut session = pattern_session();
    session.start_tool(&tool(id), &ParamValues::new()).unwrap();
    session
}

/// The polygon tool turns corners, an Alt-click and a drag into line, spline and bezier edges.
#[test]
fn the_polygon_tool_builds_corners_curves_and_bezier_vertices() {
    let mut s = started(TOOL_POLYGON);
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(100.0, 0.0))).unwrap();
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    s.tool_input(click_with(dvec2(120.0, 50.0), alt)).unwrap();
    s.tool_input(drag(
        dvec2(100.0, 100.0),
        dvec2(70.0, 100.0),
        Modifiers::default(),
    ))
    .unwrap();
    s.tool_input(click(dvec2(0.0, 100.0))).unwrap();
    assert_eq!(
        s.tool_input(click(dvec2(0.2, 0.1))).unwrap(),
        ToolProgress::Finished
    );
    let g = pieces_of(&s);
    let shapes: Vec<SegmentShape> = g.pieces()[0]
        .outline
        .edges
        .iter()
        .map(|e| e.shape)
        .collect();
    assert_eq!(
        shapes,
        [
            SegmentShape::Line,
            SegmentShape::Spline,
            SegmentShape::Bezier,
            SegmentShape::Line
        ]
    );
}

/// Back removes the last vertex, and a typed length puts the next vertex at that distance.
#[test]
fn back_removes_the_last_vertex_and_a_typed_length_places_the_next() {
    let mut s = started(TOOL_POLYGON);
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(5.0, 5.0))).unwrap();
    s.tool_input(ToolInput::Back).unwrap();
    s.tool_input(ToolInput::Value {
        name: pn("length"),
        value: Value::mm(80.0),
    })
    .unwrap();
    s.tool_input(click(dvec2(10.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(40.0, 60.0))).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm).unwrap(),
        ToolProgress::Finished
    );
    let g = pieces_of(&s);
    let v = g.pieces()[0].outline.vertices();
    assert_point_close(g.point(v[1]).unwrap(), dvec2(80.0, 0.0), 1e-9);
}

/// A typed length with the click on the last vertex has no direction and is refused.
#[test]
fn a_typed_length_with_no_direction_is_refused() {
    let mut s = started(TOOL_POLYGON);
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(ToolInput::Value {
        name: pn("length"),
        value: Value::mm(80.0),
    })
    .unwrap();
    let error = s.tool_input(click(dvec2(0.0, 0.0))).unwrap_err();
    assert_eq!(
        error,
        ToolError::Rejected(PatternError::OutOfRange { what: "length" }.message())
    );
}

/// A confirmation is taken only once the polygon has three vertices.
#[test]
fn the_polygon_confirms_only_with_three_vertices() {
    let mut s = started(TOOL_POLYGON);
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(10.0, 0.0))).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm),
        Err(ToolError::UnexpectedInput)
    );
}

/// The rectangle tool takes a drag, or two clicks with Shift and Alt on the second.
#[test]
fn rectangle_tool_drags_clicks_squares_and_centres() {
    let mut s = started(TOOL_RECTANGLE);
    s.tool_input(drag(
        dvec2(10.0, 10.0),
        dvec2(110.0, 60.0),
        Modifiers::default(),
    ))
    .unwrap();
    let mut s2 = started(TOOL_RECTANGLE);
    s2.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    let both = Modifiers {
        shift: true,
        alt: true,
        ..Modifiers::default()
    };
    s2.tool_input(click_with(dvec2(30.0, 50.0), both)).unwrap();
    let a = pieces_of(&s).pieces()[0].bounds;
    assert_point_close(a.min, dvec2(10.0, 10.0), 1e-12);
    assert_point_close(a.max, dvec2(110.0, 60.0), 1e-12);
    let b = pieces_of(&s2).pieces()[0].bounds;
    assert_point_close(b.min, dvec2(-50.0, -50.0), 1e-12);
    assert_point_close(b.max, dvec2(50.0, 50.0), 1e-12);
}

/// Shift keeps the sign of each side when it squares the shape.
#[test]
fn shift_keeps_the_direction_of_each_side() {
    let mut s = started(TOOL_RECTANGLE);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    s.tool_input(drag(dvec2(0.0, 0.0), dvec2(-20.0, 50.0), shift))
        .unwrap();
    let b = pieces_of(&s).pieces()[0].bounds;
    assert_point_close(b.min, dvec2(-50.0, 0.0), 1e-12);
    assert_point_close(b.max, dvec2(0.0, 50.0), 1e-12);
}

/// A shape with no width or height is refused and the tool waits for a new first corner.
#[test]
fn a_zero_size_shape_is_rejected_and_the_tool_continues() {
    let mut s = started(TOOL_ELLIPSE);
    let err = s
        .tool_input(drag(
            dvec2(10.0, 10.0),
            dvec2(60.0, 10.0),
            Modifiers::default(),
        ))
        .unwrap_err();
    assert_eq!(
        err,
        ToolError::Rejected(PatternError::OutOfRange { what: "size" }.message())
    );
    assert_eq!(s.active_tool(), Some(&tool(TOOL_ELLIPSE)));
    assert_eq!(
        s.tool_input(drag(
            dvec2(0.0, 0.0),
            dvec2(40.0, 20.0),
            Modifiers::default()
        ))
        .unwrap(),
        ToolProgress::Finished
    );
    let b = pieces_of(&s).pieces()[0].bounds;
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(40.0, 20.0), 1e-9);
}

/// The rectangle preview follows the cursor from the stored corner.
#[test]
fn the_shape_preview_runs_from_the_first_corner_to_the_cursor() {
    let mut s = started(TOOL_RECTANGLE);
    assert!(s.tool_preview(dvec2(5.0, 5.0)).unwrap().shapes.is_empty());
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    let preview = s.tool_preview(dvec2(30.0, 20.0)).unwrap();
    assert_eq!(preview.shapes.len(), 1);
}

/// The freehand tool finishes with its samples.
#[test]
fn the_freehand_tool_finishes_with_its_samples() {
    let mut s = started(TOOL_FREEHAND);
    let ring: Vec<DVec2> = (0..120)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 120.0;
            dvec2(40.0 * a.cos(), 40.0 * a.sin())
        })
        .collect();
    assert_eq!(s.tool_input(stroke(&ring)).unwrap(), ToolProgress::Finished);
    assert_eq!(pieces_of(&s).pieces().len(), 1);
}

/// A click or a short stroke is refused by the freehand tool, which keeps running.
#[test]
fn a_freehand_click_is_refused_for_too_few_points() {
    let mut s = started(TOOL_FREEHAND);
    let error = s.tool_input(click(dvec2(1.0, 1.0))).unwrap_err();
    assert_eq!(
        error,
        ToolError::Rejected(
            PatternError::TooFewPoints {
                needed: 3,
                found: 0
            }
            .message()
        )
    );
    assert_eq!(s.active_tool(), Some(&tool(TOOL_FREEHAND)));
}

/// Every drawing tool's command runs as one undo step that restores the document.
#[test]
fn a_tool_run_is_one_undo_step() {
    use crate::builtin::pattern::create::tests::{snapshot, undo};
    let mut s = started(TOOL_RECTANGLE);
    let before = snapshot(&s);
    s.tool_input(drag(
        dvec2(0.0, 0.0),
        dvec2(80.0, 40.0),
        Modifiers::default(),
    ))
    .unwrap();
    assert_eq!(pieces_of(&s).pieces().len(), 1);
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}
