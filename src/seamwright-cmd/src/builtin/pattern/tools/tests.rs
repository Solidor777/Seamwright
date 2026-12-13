// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the drawing tools.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{PatternError, PatternGeometry, SegmentShape};
use seamwright_doc::{ParamName, ParamValues, Value};
use seamwright_geom::ParamCurve;

use super::{PREVIEW_TOLERANCE_MM, TOOL_ELLIPSE, TOOL_FREEHAND, TOOL_POLYGON, TOOL_RECTANGLE};
use crate::builtin::pattern::fixtures::{
    geometry, internal_bounds, last_internal, outline_segment, pattern_session, piece_200x100,
    point_at, run, set_selected, vertex,
};
use crate::{
    KeyChord, Modifiers, PointerInput, PreviewShape, Session, ToolError, ToolId, ToolInput,
    ToolProgress,
};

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
    ToolInput::Pointer(stroke_pointer(points))
}

/// The gesture of a drag through `points`, with every point a sample.
fn stroke_pointer(points: &[DVec2]) -> PointerInput {
    PointerInput {
        press: points[0],
        release: points[points.len() - 1],
        samples: points.to_vec(),
        dragged: true,
        modifiers: Modifiers::default(),
        tolerance: TOLERANCE_MM,
    }
}

/// A gesture with the button held from `press` to `release` and `modifiers` held.
fn held(press: DVec2, release: DVec2, modifiers: Modifiers) -> PointerInput {
    PointerInput {
        press,
        release,
        samples: Vec::new(),
        dragged: true,
        modifiers,
        tolerance: TOLERANCE_MM,
    }
}

/// The cursor at `at` with `modifiers` held and no button down.
fn cursor(at: DVec2, modifiers: Modifiers) -> PointerInput {
    let mut pointer = PointerInput::click(at, TOLERANCE_MM);
    pointer.modifiers = modifiers;
    pointer
}

/// Every combination of Shift and Alt.
fn modifier_sets() -> [Modifiers; 4] {
    [(false, false), (true, false), (false, true), (true, true)].map(|(shift, alt)| Modifiers {
        shift,
        alt,
        ..Modifiers::default()
    })
}

/// The polylines of the running tool's preview of `pointer`, each with whether it closes.
fn preview_lines(session: &Session, pointer: &PointerInput) -> Vec<(Vec<DVec2>, bool)> {
    session
        .tool_preview(pointer)
        .unwrap()
        .shapes
        .into_iter()
        .filter_map(|shape| match shape {
            PreviewShape::Polyline { points, closed } => Some((points, closed)),
            PreviewShape::Point(_) => None,
        })
        .collect()
}

/// The outline of the first piece of `session`, flattened as a preview is.
fn created_outline(session: &Session) -> Vec<DVec2> {
    pieces_of(session).pieces()[0]
        .outline
        .path
        .flatten(PREVIEW_TOLERANCE_MM)
}

/// Asserts that `preview` and `outline` hold the same points, in any order, within a micron.
fn assert_same_outline(preview: &[DVec2], outline: &[DVec2]) {
    assert_eq!(preview.len(), outline.len());
    assert_on_outline(preview, outline);
}

/// Asserts that every point of `preview` lies within a micron of a point of `outline`.
fn assert_on_outline(preview: &[DVec2], outline: &[DVec2]) {
    for point in preview {
        assert!(
            outline.iter().any(|other| other.distance(*point) < 1e-3),
            "{point} is not on the created outline"
        );
    }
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

/// A rectangle or ellipse held in a drag previews the outline that releasing creates, for each
/// combination of Shift and Alt.
#[test]
fn a_held_shape_drag_previews_the_outline_its_release_creates() {
    for id in [TOOL_RECTANGLE, TOOL_ELLIPSE] {
        for modifiers in modifier_sets() {
            let mut s = started(id);
            let pointer = held(dvec2(10.0, 10.0), dvec2(110.0, 60.0), modifiers);
            let lines = preview_lines(&s, &pointer);
            assert_eq!(lines.len(), 1, "{id} {modifiers:?}");
            assert!(lines[0].1);
            s.tool_input(ToolInput::Pointer(pointer)).unwrap();
            assert_same_outline(&lines[0].0, &created_outline(&s));
        }
    }
}

/// A rectangle or ellipse with its first corner clicked previews the outline that the second click
/// creates, for each combination of Shift and Alt.
#[test]
fn a_shape_between_clicks_previews_the_outline_the_second_click_creates() {
    for id in [TOOL_RECTANGLE, TOOL_ELLIPSE] {
        for modifiers in modifier_sets() {
            let mut s = started(id);
            assert!(preview_lines(&s, &cursor(dvec2(5.0, 5.0), modifiers)).is_empty());
            s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
            let pointer = cursor(dvec2(30.0, 50.0), modifiers);
            let lines = preview_lines(&s, &pointer);
            assert_eq!(lines.len(), 1, "{id} {modifiers:?}");
            s.tool_input(ToolInput::Pointer(pointer)).unwrap();
            assert_same_outline(&lines[0].0, &created_outline(&s));
        }
    }
}

/// The internal rectangle and ellipse previews are the shapes the release adds, with Shift and
/// Alt.
#[test]
fn a_held_internal_shape_previews_the_contour_its_release_adds() {
    for id in ["pattern.internal_rectangle", "pattern.internal_ellipse"] {
        for modifiers in modifier_sets() {
            let mut s = pattern_session();
            let piece = piece_200x100(&mut s);
            s.start_tool(&tool(id), &ParamValues::new()).unwrap();
            let pointer = held(dvec2(80.0, 30.0), dvec2(110.0, 50.0), modifiers);
            let lines = preview_lines(&s, &pointer);
            assert_eq!(lines.len(), 1, "{id} {modifiers:?}");
            s.tool_input(ToolInput::Pointer(pointer)).unwrap();
            let created = last_internal(&s, piece).path.flatten(PREVIEW_TOLERANCE_MM);
            assert_same_outline(&lines[0].0, &created);
        }
    }
}

/// A polygon drag previews the segment to the new vertex as the curve its handle makes, and the
/// handle arm; the curve lies on the outline that the finished polygon holds.
#[test]
fn a_held_polygon_drag_previews_the_curve_its_release_creates() {
    let mut s = started(TOOL_POLYGON);
    for at in [dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0)] {
        s.tool_input(click(at)).unwrap();
    }
    let pointer = held(dvec2(0.0, 100.0), dvec2(-30.0, 100.0), Modifiers::default());
    let lines = preview_lines(&s, &pointer);
    assert_eq!(lines.len(), 2);
    let (chain, arm) = (&lines[0].0, &lines[1].0);
    assert!(lines[0].1);
    assert_eq!(arm, &[dvec2(0.0, 100.0), dvec2(-30.0, 100.0)]);
    s.tool_input(ToolInput::Pointer(pointer)).unwrap();
    assert_eq!(
        s.tool_input(click(dvec2(0.2, 0.1))).unwrap(),
        ToolProgress::Finished
    );
    let outline = created_outline(&s);
    assert!(chain.len() > 4, "the last segment is drawn as a curve");
    assert_same_outline(chain, &outline);
}

/// A polygon between clicks previews the corner or the Alt curve point a click places, and the
/// closing click previews the closed outline it creates.
#[test]
fn a_polygon_between_clicks_previews_the_vertex_a_click_places() {
    let mut s = started(TOOL_POLYGON);
    assert!(preview_lines(&s, &cursor(dvec2(5.0, 5.0), Modifiers::default())).is_empty());
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(100.0, 0.0))).unwrap();
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let curved = preview_lines(&s, &cursor(dvec2(120.0, 50.0), alt));
    assert_eq!(curved.len(), 1);
    assert!(curved[0].1, "three vertices preview the closed outline");
    s.tool_input(click_with(dvec2(120.0, 50.0), alt)).unwrap();
    s.tool_input(click(dvec2(100.0, 100.0))).unwrap();
    let closing = cursor(dvec2(0.2, 0.1), Modifiers::default());
    let lines = preview_lines(&s, &closing);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].1);
    s.tool_input(ToolInput::Pointer(closing)).unwrap();
    assert_same_outline(&lines[0].0, &created_outline(&s));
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

/// A freehand stroke previews the outline its command fits through the samples so far.
#[test]
fn a_held_freehand_stroke_previews_the_outline_its_release_creates() {
    let mut s = started(TOOL_FREEHAND);
    let ring: Vec<DVec2> = (0..120)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 120.0;
            dvec2(40.0 * a.cos(), 40.0 * a.sin())
        })
        .collect();
    let pointer = stroke_pointer(&ring);
    let lines = preview_lines(&s, &pointer);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].1);
    s.tool_input(ToolInput::Pointer(pointer)).unwrap();
    assert_same_outline(&lines[0].0, &created_outline(&s));
    let short = started(TOOL_FREEHAND);
    assert!(preview_lines(&short, &stroke_pointer(&ring[..2])).is_empty());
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
    use crate::builtin::pattern::fixtures::{snapshot, undo};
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

/// The internal rectangle tool recreates the shape that was drawn inside the piece it started in.
#[test]
fn the_internal_rectangle_tool_recreates_the_drawn_shape() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    s.start_tool(&tool("pattern.internal_rectangle"), &ParamValues::new())
        .unwrap();
    let shape = drag(dvec2(30.0, 20.0), dvec2(70.0, 60.0), Modifiers::default());
    s.tool_input(shape).unwrap();
    let b = internal_bounds(&s, piece)[0];
    assert_point_close(b.min, dvec2(30.0, 20.0), 1e-9);
    assert_point_close(b.max, dvec2(70.0, 60.0), 1e-9);
}

/// The internal ellipse tool adds to the piece under the first click, not the selected one.
#[test]
fn the_internal_ellipse_tool_uses_the_piece_under_the_first_click() {
    let mut s = pattern_session();
    let first = piece_200x100(&mut s);
    let size = [("width", Value::mm(50.0)), ("height", Value::mm(50.0))];
    let corner = ("corner", Value::Point(dvec2(300.0, 0.0)));
    run(
        &mut s,
        "pattern.create_rectangle",
        &[size[0].clone(), size[1].clone(), corner],
    )
    .unwrap();
    s.start_tool(&tool("pattern.internal_ellipse"), &ParamValues::new())
        .unwrap();
    let shape = drag(dvec2(10.0, 10.0), dvec2(40.0, 30.0), Modifiers::default());
    s.tool_input(shape).unwrap();
    assert_eq!(internal_bounds(&s, first).len(), 1);
}

/// A click that is on no piece is refused when nothing is selected, and the tool keeps running.
#[test]
fn an_internal_shape_outside_every_piece_is_refused() {
    let mut s = pattern_session();
    piece_200x100(&mut s);
    set_selected(&mut s, &[]);
    s.start_tool(&tool("pattern.internal_rectangle"), &ParamValues::new())
        .unwrap();
    let shape = drag(dvec2(500.0, 20.0), dvec2(540.0, 60.0), Modifiers::default());
    assert!(matches!(s.tool_input(shape), Err(ToolError::Rejected(_))));
    assert!(s.active_tool().is_some());
}

/// With a piece selected, a first press just outside every piece (within the 0.01 mm outline
/// tolerance of the command) adds the internal shape to the selected piece.
#[test]
fn an_internal_shape_outside_every_piece_goes_to_the_selected_piece() {
    for id in ["pattern.internal_rectangle", "pattern.internal_ellipse"] {
        let mut s = pattern_session();
        let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
        run(&mut s, "pattern.create_ellipse", &size).unwrap();
        let piece = s.active_document().unwrap().selection().primary().unwrap();
        let outline = pieces_of(&s).piece(piece).unwrap().outline.path.bounds();
        let centre = (outline.min + outline.max) / 2.0;
        let press = centre + dvec2(-50.004, -0.25);
        s.start_tool(&tool(id), &ParamValues::new()).unwrap();
        let shape = drag(press, centre + dvec2(-20.0, 0.25), Modifiers::default());
        assert_eq!(s.tool_input(shape).unwrap(), ToolProgress::Finished, "{id}");
        assert_eq!(internal_bounds(&s, piece).len(), 1, "{id}");
    }
}

/// With nothing selected, the same press is refused with `NoPiece`.
#[test]
fn an_internal_shape_outside_every_piece_with_nothing_selected_has_no_piece() {
    for id in ["pattern.internal_rectangle", "pattern.internal_ellipse"] {
        let mut s = pattern_session();
        piece_200x100(&mut s);
        set_selected(&mut s, &[]);
        s.start_tool(&tool(id), &ParamValues::new()).unwrap();
        let shape = drag(dvec2(500.0, 20.0), dvec2(540.0, 60.0), Modifiers::default());
        assert_eq!(
            s.tool_input(shape),
            Err(ToolError::Rejected(PatternError::NoPiece.message())),
            "{id}"
        );
    }
}

/// A press inside a piece uses that piece even when another piece is selected.
#[test]
fn an_internal_shape_pressed_inside_a_piece_ignores_the_selection() {
    let mut s = pattern_session();
    let first = piece_200x100(&mut s);
    let size = [("width", Value::mm(50.0)), ("height", Value::mm(50.0))];
    let corner = ("corner", Value::Point(dvec2(300.0, 0.0)));
    run(
        &mut s,
        "pattern.create_rectangle",
        &[size[0].clone(), size[1].clone(), corner],
    )
    .unwrap();
    let second = pieces_of(&s).pieces()[1].id;
    set_selected(&mut s, &[second]);
    s.start_tool(&tool("pattern.internal_rectangle"), &ParamValues::new())
        .unwrap();
    let shape = drag(dvec2(30.0, 20.0), dvec2(70.0, 60.0), Modifiers::default());
    assert_eq!(s.tool_input(shape).unwrap(), ToolProgress::Finished);
    assert_eq!(internal_bounds(&s, first).len(), 1);
    assert!(internal_bounds(&s, second).is_empty());
}

/// The internal polygon tool adds to the selected piece when its first click is just outside
/// every piece.
#[test]
fn an_internal_polygon_outside_every_piece_goes_to_the_selected_piece() {
    let mut s = pattern_session();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    run(&mut s, "pattern.create_ellipse", &size).unwrap();
    let piece = s.active_document().unwrap().selection().primary().unwrap();
    let outline = pieces_of(&s).piece(piece).unwrap().outline.path.bounds();
    let centre = (outline.min + outline.max) / 2.0;
    s.start_tool(&tool("pattern.internal_polygon"), &ParamValues::new())
        .unwrap();
    s.tool_input(click(centre + dvec2(-50.004, 0.0))).unwrap();
    s.tool_input(click(centre + dvec2(-20.0, 0.0))).unwrap();
    s.tool_input(click(centre + dvec2(-20.0, 10.0))).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm).unwrap(),
        ToolProgress::Finished
    );
    assert_eq!(internal_bounds(&s, piece).len(), 1);
}

/// A refused press outside every piece does not fix the piece: the next drag inside a piece adds
/// its shape there.
#[test]
fn an_internal_shape_retries_after_a_press_outside_every_piece() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    set_selected(&mut s, &[]);
    s.start_tool(&tool("pattern.internal_rectangle"), &ParamValues::new())
        .unwrap();
    let outside = drag(dvec2(500.0, 20.0), dvec2(540.0, 60.0), Modifiers::default());
    assert!(matches!(s.tool_input(outside), Err(ToolError::Rejected(_))));
    let inside = drag(dvec2(30.0, 20.0), dvec2(70.0, 60.0), Modifiers::default());
    assert_eq!(s.tool_input(inside).unwrap(), ToolProgress::Finished);
    assert_eq!(internal_bounds(&s, piece).len(), 1);
}

/// A refused zero-size attempt inside one piece does not keep that piece for the next attempt.
#[test]
fn an_internal_shape_after_a_refused_attempt_goes_to_the_piece_under_its_own_press() {
    let mut s = pattern_session();
    let first = piece_200x100(&mut s);
    let size = [("width", Value::mm(50.0)), ("height", Value::mm(50.0))];
    let corner = ("corner", Value::Point(dvec2(300.0, 0.0)));
    run(
        &mut s,
        "pattern.create_rectangle",
        &[size[0].clone(), size[1].clone(), corner],
    )
    .unwrap();
    let second = pieces_of(&s).pieces()[1].id;
    s.start_tool(&tool("pattern.internal_ellipse"), &ParamValues::new())
        .unwrap();
    let flat = drag(dvec2(10.0, 10.0), dvec2(60.0, 10.0), Modifiers::default());
    assert!(matches!(s.tool_input(flat), Err(ToolError::Rejected(_))));
    let shape = drag(dvec2(310.0, 10.0), dvec2(340.0, 30.0), Modifiers::default());
    assert_eq!(s.tool_input(shape).unwrap(), ToolProgress::Finished);
    assert_eq!(internal_bounds(&s, second).len(), 1);
    assert!(internal_bounds(&s, first).is_empty());
}

/// An open internal line finishes on Confirm with two vertices, and a click on the first vertex
/// does not close it.
#[test]
fn an_open_internal_line_finishes_on_confirm() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let options: ParamValues = [(pn("closed"), Value::Bool(false))].into();
    s.start_tool(&tool("pattern.internal_polygon"), &options)
        .unwrap();
    s.tool_input(click(dvec2(20.0, 20.0))).unwrap();
    s.tool_input(click(dvec2(80.0, 40.0))).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm).unwrap(),
        ToolProgress::Finished
    );
    assert!(!last_internal(&s, piece).closed);
}

/// A click on the first vertex closes a closed internal polygon only.
#[test]
fn clicking_the_first_vertex_closes_a_closed_internal_polygon() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    s.start_tool(&tool("pattern.internal_polygon"), &ParamValues::new())
        .unwrap();
    for at in [dvec2(20.0, 20.0), dvec2(80.0, 20.0), dvec2(50.0, 60.0)] {
        s.tool_input(click(at)).unwrap();
    }
    let closing = click(dvec2(20.2, 20.1));
    assert_eq!(s.tool_input(closing).unwrap(), ToolProgress::Finished);
    assert!(last_internal(&s, piece).closed);
}

/// The perpendicular line tool takes a source, then an end segment or Confirm.
#[test]
fn the_perpendicular_tool_finishes_on_an_end_segment_or_confirm() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let bottom = outline_segment(&s, piece, 0);
    let top = outline_segment(&s, piece, 2);
    let start = || tool("pattern.perpendicular_line");
    s.start_tool(&start(), &ParamValues::new()).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm),
        Err(ToolError::UnexpectedInput)
    );
    s.tool_input(ToolInput::Object(bottom)).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Object(top)).unwrap(),
        ToolProgress::Finished
    );
    assert_point_close(
        last_internal(&s, piece).path.curves()[0].end(),
        dvec2(100.0, 100.0),
        1e-9,
    );
    s.start_tool(&start(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Object(bottom)).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm).unwrap(),
        ToolProgress::Finished
    );
    assert_point_close(
        last_internal(&s, piece).path.curves()[0].end(),
        dvec2(100.0, 50.0),
        1e-9,
    );
}

/// The round corner tool takes a corner, then a typed length or a click that sets the length.
#[test]
fn the_round_corner_tool_uses_the_typed_length() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let corner = vertex(&s, piece, 1);
    let start = || tool("pattern.round_corner");
    s.start_tool(&start(), &ParamValues::new()).unwrap();
    assert_eq!(
        s.tool_input(click(dvec2(0.0, 0.0))),
        Err(ToolError::UnexpectedInput)
    );
    s.tool_input(ToolInput::Object(corner)).unwrap();
    let typed = ToolInput::Value {
        name: pn("length"),
        value: Value::mm(20.0),
    };
    assert_eq!(s.tool_input(typed).unwrap(), ToolProgress::Finished);
    let built = geometry(&s);
    let vertices = built.piece(piece).unwrap().outline.vertices();
    assert_eq!(vertices.len(), 5);
    let positions: Vec<DVec2> = vertices.iter().map(|v| point_at(&s, *v)).collect();
    for expected in [dvec2(180.0, 0.0), dvec2(200.0, 20.0)] {
        assert!(positions.iter().any(|p| p.distance(expected) < 1e-9));
    }
    s.start_tool(&start(), &ParamValues::new()).unwrap();
    let corner = vertex(&s, piece, 0);
    s.tool_input(ToolInput::Object(corner)).unwrap();
    assert_eq!(
        s.tool_input(click(dvec2(0.0, 15.0))).unwrap(),
        ToolProgress::Finished
    );
    assert_eq!(
        geometry(&s).piece(piece).unwrap().outline.vertices().len(),
        6
    );
}

/// The round corner tool previews the Bezier its length would join the cuts with, and nothing for a
/// length the command refuses.
#[test]
fn the_round_corner_preview_is_the_curve_the_click_creates() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let corner = vertex(&s, piece, 1);
    s.start_tool(&tool("pattern.round_corner"), &ParamValues::new())
        .unwrap();
    s.tool_input(ToolInput::Object(corner)).unwrap();
    let at = point_at(&s, corner);
    let pointer = cursor(at + dvec2(0.0, 20.0), Modifiers::default());
    let lines = preview_lines(&s, &pointer);
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].1);
    assert!(lines[0].0.len() > 2);
    assert!(preview_lines(&s, &cursor(at + dvec2(0.0, 500.0), Modifiers::default())).is_empty());
    s.tool_input(ToolInput::Pointer(pointer)).unwrap();
    let outline = geometry(&s)
        .piece(piece)
        .unwrap()
        .outline
        .path
        .flatten(PREVIEW_TOLERANCE_MM);
    assert_on_outline(&lines[0].0, &outline);
}

/// The Freehand Piece tool's default shortcut is Shift+F, so that F is free for the view focus
/// command.
#[test]
fn freehand_piece_is_on_shift_f() {
    let session = pattern_session();
    let def = session.registry().tool(&tool(TOOL_FREEHAND)).unwrap();
    assert_eq!(
        def.default_shortcut,
        Some(KeyChord::parse("Shift+F").unwrap())
    );
}

/// The tool options that make `count` copies, `interval` millimetres apart along the x axis.
fn copies(count: i64, interval: f64) -> ParamValues {
    let mut options = ParamValues::new();
    options.insert(pn("count"), Value::Int(count));
    options.insert(pn("interval"), Value::mm(interval));
    options
}

/// The outlines of every piece of `session`, in creation order, flattened as a preview is.
fn created_outlines(session: &Session) -> Vec<Vec<DVec2>> {
    pieces_of(session)
        .pieces()
        .iter()
        .map(|piece| piece.outline.path.flatten(PREVIEW_TOLERANCE_MM))
        .collect()
}

/// A rectangle or ellipse tool with a copy count above one previews every copy its release
/// creates, where it creates them.
#[test]
fn a_shape_drag_previews_every_copy_its_release_creates() {
    for id in [TOOL_RECTANGLE, TOOL_ELLIPSE] {
        let mut s = pattern_session();
        s.start_tool(&tool(id), &copies(3, 15.0)).unwrap();
        let pointer = held(dvec2(10.0, 10.0), dvec2(60.0, 40.0), Modifiers::default());
        let lines = preview_lines(&s, &pointer);
        assert_eq!(lines.len(), 3, "{id}");
        s.tool_input(ToolInput::Pointer(pointer)).unwrap();
        let created = created_outlines(&s);
        assert_eq!(created.len(), 3, "{id}");
        for (line, outline) in lines.iter().zip(&created) {
            assert!(line.1);
            assert_same_outline(&line.0, outline);
        }
    }
}

/// The internal rectangle and ellipse tools with a copy count above one preview every copy their
/// release adds.
#[test]
fn an_internal_shape_drag_previews_every_copy_its_release_adds() {
    for id in ["pattern.internal_rectangle", "pattern.internal_ellipse"] {
        let mut s = pattern_session();
        let piece = piece_200x100(&mut s);
        s.start_tool(&tool(id), &copies(3, 5.0)).unwrap();
        let pointer = held(dvec2(20.0, 30.0), dvec2(40.0, 50.0), Modifiers::default());
        let lines = preview_lines(&s, &pointer);
        assert_eq!(lines.len(), 3, "{id}");
        s.tool_input(ToolInput::Pointer(pointer)).unwrap();
        let geometry = pieces_of(&s);
        let internals = &geometry.piece(piece).unwrap().internals;
        assert_eq!(internals.len(), 3, "{id}");
        for (line, contour) in lines.iter().zip(internals) {
            assert_same_outline(&line.0, &contour.path.flatten(PREVIEW_TOLERANCE_MM));
        }
    }
}

/// The options of a polygon tool that mirrors across the horizontal line through its first
/// vertex.
fn mirrored_x() -> ParamValues {
    let mut options = ParamValues::new();
    options.insert(pn("mirror"), Value::Choice("x_axis".to_owned()));
    options
}

/// An open polygon with a mirror option previews the outline finishing creates, mirrored half
/// included, and with too few vertices to finish previews the drawn half and its reflection.
#[test]
fn an_open_polygon_previews_the_mirrored_outline_finishing_creates() {
    let mut s = pattern_session();
    s.start_tool(&tool(TOOL_POLYGON), &mirrored_x()).unwrap();
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    let few = preview_lines(&s, &cursor(dvec2(50.0, 30.0), Modifiers::default()));
    assert_eq!(few.len(), 1);
    assert!(
        few[0].0.iter().any(|point| point.y < -29.0),
        "the reflection is drawn"
    );
    s.tool_input(click(dvec2(50.0, 30.0))).unwrap();
    let pointer = cursor(dvec2(100.0, 0.0), Modifiers::default());
    let lines = preview_lines(&s, &pointer);
    s.tool_input(ToolInput::Pointer(pointer)).unwrap();
    s.tool_input(ToolInput::Confirm).unwrap();
    let shape: Vec<_> = lines.iter().filter(|line| line.0.len() > 2).collect();
    assert_eq!(shape.len(), 1);
    assert!(shape[0].1);
    assert_same_outline(&shape[0].0, &created_outline(&s));
}

/// A polygon whose first or last vertex is an Alt-click curve point previews the closed outline
/// that finishing creates, not corners at those vertices.
#[test]
fn a_polygon_with_curve_points_at_its_ends_previews_the_curve_finishing_creates() {
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let mut s = started(TOOL_POLYGON);
    s.tool_input(click_with(dvec2(0.0, 0.0), alt)).unwrap();
    s.tool_input(click(dvec2(100.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(100.0, 100.0))).unwrap();
    let pointer = cursor(dvec2(0.0, 100.0), alt);
    let lines = preview_lines(&s, &pointer);
    let shape: Vec<_> = lines.iter().filter(|line| line.0.len() > 2).collect();
    assert_eq!(shape.len(), 1);
    assert!(shape[0].1);
    s.tool_input(ToolInput::Pointer(pointer)).unwrap();
    s.tool_input(ToolInput::Confirm).unwrap();
    assert_same_outline(&shape[0].0, &created_outline(&s));
}
