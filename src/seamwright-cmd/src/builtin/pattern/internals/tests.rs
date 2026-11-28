// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the internal shape, internal line and hole commands.

use glam::dvec2;
use seamwright_doc::pattern::{ContourRole, PatternError};
use seamwright_doc::{ObjectId, Value};
use seamwright_geom::{Aabb, ParamCurve};

use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, geometry, internal_bounds, last_internal, lock,
    outline_segment, pattern_session, piece_200x100, points, run, snapshot, undo,
};
use crate::{CommandError, Selection};

/// A 20 mm by 10 mm size pair of the typed shape commands.
fn size_20_by_10() -> [(&'static str, Value); 2] {
    [("width", Value::mm(20.0)), ("height", Value::mm(10.0))]
}

/// A choice value.
fn pick(id: &str) -> Value {
    Value::Choice(id.to_owned())
}

/// Every shape and line command adds one internal contour, and undo restores the document.
#[test]
fn every_internal_command_runs_undoes_and_compares() {
    for (id, params) in [
        ("pattern.add_internal_rectangle", size_20_by_10().to_vec()),
        ("pattern.add_internal_ellipse", size_20_by_10().to_vec()),
        (
            "pattern.add_internal_circle",
            vec![("size", Value::mm(20.0))],
        ),
        (
            "pattern.add_internal_polygon",
            vec![
                ("vertices", points(&[(20.0, 20.0), (60.0, 20.0)])),
                ("closed", Value::Bool(false)),
            ],
        ),
    ] {
        let mut s = pattern_session();
        let piece = piece_200x100(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        assert_eq!(internal_bounds(&s, piece).len(), 1, "{id}");
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

/// The role command changes a contour to a hole, and undo restores the document.
#[test]
fn the_role_command_runs_undoes_and_compares() {
    let mut s = pattern_session();
    piece_200x100(&mut s);
    run(
        &mut s,
        "pattern.add_internal_circle",
        &[("size", Value::mm(20.0))],
    )
    .unwrap();
    let before = snapshot(&s);
    run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("hole"))],
    )
    .unwrap();
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// Distances measure from the left, centre or right and top, centre or bottom of the outline bounds.
#[test]
fn placement_measures_from_the_outline_bounds() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_rectangle", &size_20_by_10()).unwrap();
    let centred = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_from", pick("centre")),
        ("horizontal_distance", Value::mm(0.0)),
        ("vertical_from", pick("centre")),
        ("vertical_distance", Value::mm(0.0)),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &centred).unwrap();
    let corner = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_from", pick("right")),
        ("horizontal_distance", Value::mm(5.0)),
        ("vertical_from", pick("bottom")),
        ("vertical_distance", Value::mm(5.0)),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &corner).unwrap();
    let b = internal_bounds(&s, piece);
    assert_point_close(b[0].min, dvec2(10.0, 80.0), 1e-9);
    assert_point_close(b[1].centre(), dvec2(100.0, 50.0), 1e-9);
    assert_point_close(b[2].max, dvec2(195.0, 15.0), 1e-9);
}

/// Copies are spaced by the shape's width plus the interval, along the angle.
#[test]
fn replicated_internal_shapes_follow_the_interval() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let params = [
        ("size", Value::mm(20.0)),
        ("count", Value::Int(3)),
        ("interval", Value::mm(5.0)),
    ];
    run(&mut s, "pattern.add_internal_circle", &params).unwrap();
    let xs: Vec<f64> = internal_bounds(&s, piece)
        .iter()
        .map(|b: &Aabb| b.min.x)
        .collect();
    assert_eq!(xs.len(), 3);
    for (x, want) in xs.iter().zip([10.0, 35.0, 60.0]) {
        assert_close(*x, want, 1e-9);
    }
}

/// A hole that touches the outline is refused and records no undo step.
#[test]
fn holes_must_lie_strictly_inside() {
    let mut s = pattern_session();
    piece_200x100(&mut s);
    let params = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_distance", Value::mm(0.0)),
        ("role", pick("hole")),
    ];
    let err = run(&mut s, "pattern.add_internal_rectangle", &params).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_outside_outline"));
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        1
    );
}

/// An internal shape on the outline is accepted; one that crosses it is refused and changes nothing.
#[test]
fn an_internal_shape_may_touch_the_outline_but_not_cross_it() {
    let mut s = pattern_session();
    piece_200x100(&mut s);
    let touching = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_distance", Value::mm(0.0)),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &touching).unwrap();
    let crossing = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_distance", Value::mm(-5.0)),
    ];
    let before = snapshot(&s);
    let err = run(&mut s, "pattern.add_internal_rectangle", &crossing).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_outside_outline"));
    assert_eq!(snapshot(&s).content(), before.content());
}

/// The role command turns a closed shape into a hole and back, and refuses a hole for an open line.
#[test]
fn a_shape_becomes_a_hole_and_back() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_rectangle", &size_20_by_10()).unwrap();
    run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("hole"))],
    )
    .unwrap();
    assert_eq!(
        geometry(&s).piece(piece).unwrap().internals[0].role,
        ContourRole::Hole
    );
    run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("internal"))],
    )
    .unwrap();
    assert_eq!(
        geometry(&s).piece(piece).unwrap().internals[0].role,
        ContourRole::Internal
    );
    let line = [
        ("vertices", points(&[(20.0, 20.0), (60.0, 20.0)])),
        ("closed", Value::Bool(false)),
    ];
    run(&mut s, "pattern.add_internal_polygon", &line).unwrap();
    let err = run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("hole"))],
    )
    .unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_open_hole"));
}

/// The role command refuses an outline, a locked contour and a hole on the outline.
#[test]
fn the_role_command_refuses_outlines_locked_contours_and_shapes_touching_the_outline() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let outline = geometry(&s).piece(piece).unwrap().outline.id;
    let named = [
        ("contour", Value::Ref(Some(outline))),
        ("role", pick("hole")),
    ];
    let err = run(&mut s, "pattern.set_contour_role", &named).unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(
            PatternError::BadValue {
                object: outline,
                param: "role"
            }
            .message()
        )
    );
    let touching = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("horizontal_distance", Value::mm(0.0)),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &touching).unwrap();
    let err = run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("hole"))],
    )
    .unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_outside_outline"));
    let contour = geometry(&s).piece(piece).unwrap().internals[0].id;
    lock(&mut s, contour);
    let before = snapshot(&s);
    let err = run(
        &mut s,
        "pattern.set_contour_role",
        &[("role", pick("internal"))],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::Locked(contour).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// With no selection and no piece parameter the command has no piece, and a locked piece refuses.
#[test]
fn the_piece_comes_from_the_selection_and_locked_pieces_refuse() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let handle = s.active().unwrap();
    s.set_selection(handle, Selection::new());
    let err = run(
        &mut s,
        "pattern.add_internal_circle",
        &[("size", Value::mm(10.0))],
    )
    .unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_no_piece"));
    let named = [
        ("size", Value::mm(10.0)),
        ("piece", Value::Ref(Some(piece))),
    ];
    run(&mut s, "pattern.add_internal_circle", &named).unwrap();
    lock(&mut s, piece);
    let before = snapshot(&s);
    let err = run(&mut s, "pattern.add_internal_circle", &named).unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::Locked(piece).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A selected internal contour names its owning piece, so a second shape joins the same piece.
#[test]
fn the_piece_comes_from_a_selected_internal_contour() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(
        &mut s,
        "pattern.add_internal_circle",
        &[("size", Value::mm(10.0))],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.add_internal_circle",
        &[("size", Value::mm(10.0))],
    )
    .unwrap();
    assert_eq!(internal_bounds(&s, piece).len(), 2);
}

/// An open polygon is an open internal line, and the new contour is the selection.
#[test]
fn new_contours_are_selected_and_an_open_polygon_is_an_internal_line() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let params = [
        (
            "vertices",
            points(&[(20.0, 20.0), (60.0, 20.0), (60.0, 50.0)]),
        ),
        ("closed", Value::Bool(false)),
    ];
    run(&mut s, "pattern.add_internal_polygon", &params).unwrap();
    let g = geometry(&s);
    let line = &g.piece(piece).unwrap().internals[0];
    assert!(!line.closed);
    assert_eq!(line.role, ContourRole::Internal);
    assert_close(line.path.length(), 70.0, 1e-9);
    let selected: Vec<ObjectId> = s.active_document().unwrap().selection().ids().to_vec();
    assert_eq!(selected, vec![line.id]);
}

/// A perpendicular line from the middle of a segment runs along the rotated tangent.
#[test]
fn a_perpendicular_line_from_a_segment_middle() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let bottom = outline_segment(&s, piece, 0);
    let params = [
        ("source", Value::Ref(Some(bottom))),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].start(), dvec2(100.0, 0.0), 1e-9);
    assert_point_close(line.path.curves()[0].end(), dvec2(100.0, 30.0), 1e-9);
    assert!(!line.closed);
}

/// Both free ends reach the outline when the line extends on both sides.
#[test]
fn perpendicular_lines_extend_to_the_outline_on_both_sides() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let vertices = points(&[(50.0, 50.0), (150.0, 50.0)]);
    let open = [("vertices", vertices), ("closed", Value::Bool(false))];
    run(&mut s, "pattern.add_internal_polygon", &open).unwrap();
    let seg = last_internal(&s, piece).edges[0].segment;
    let params = [
        ("source", Value::Ref(Some(seg))),
        ("extend_to_outline", Value::Bool(true)),
        ("both_sides", Value::Bool(true)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    assert_close(last_internal(&s, piece).path.length(), 100.0, 1e-9);
}

/// The axis references ignore the segment direction, and a distance past the segment is refused.
#[test]
fn x_axis_reference_ignores_the_segment_direction() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let right = outline_segment(&s, piece, 1);
    let params = [
        ("source", Value::Ref(Some(right))),
        ("reference", pick("x_axis")),
        ("angle", Value::rad(std::f64::consts::PI)),
        ("length", Value::mm(40.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].end(), dvec2(160.0, 50.0), 1e-9);
    let far = [
        ("source", Value::Ref(Some(right))),
        ("at_middle", Value::Bool(false)),
        ("distance", Value::mm(500.0)),
    ];
    let err = run(&mut s, "pattern.add_perpendicular_line", &far).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_out_of_range"));
}

/// The end segment stops the line at its first crossing, passing other segments on the way.
#[test]
fn a_line_stops_at_the_chosen_end_segment() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let vertices = points(&[(0.0, 70.0), (200.0, 70.0)]);
    let open = [("vertices", vertices), ("closed", Value::Bool(false))];
    run(&mut s, "pattern.add_internal_polygon", &open).unwrap();
    let across = last_internal(&s, piece).edges[0].segment;
    let top = outline_segment(&s, piece, 2);
    let params = [
        ("source", Value::Ref(Some(outline_segment(&s, piece, 0)))),
        ("length", Value::mm(10.0)),
        ("end_at", Value::Ref(Some(top))),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].end(), dvec2(100.0, 100.0), 1e-9);
    let crossing = [
        ("source", Value::Ref(Some(outline_segment(&s, piece, 0)))),
        ("end_at", Value::Ref(Some(across))),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &crossing).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].end(), dvec2(100.0, 70.0), 1e-9);
}

/// An open internal line through `pairs`, added to the piece; returns its geometry.
fn open_line(
    s: &mut crate::Session,
    piece: ObjectId,
    pairs: &[(f64, f64)],
    kinds: &[&str],
) -> seamwright_doc::pattern::ContourGeom {
    let params = [
        ("vertices", points(pairs)),
        ("kinds", crate::builtin::pattern::fixtures::choices(kinds)),
        ("closed", Value::Bool(false)),
    ];
    run(s, "pattern.add_internal_polygon", &params).unwrap();
    last_internal(s, piece)
}

/// A vertex source takes the tangent of the segment that leaves it.
#[test]
fn a_vertex_source_uses_the_outgoing_segment() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let corner = geometry(&s).piece(piece).unwrap().outline.edges[0].start;
    let params = [
        ("source", Value::Ref(Some(corner))),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].start(), dvec2(0.0, 0.0), 1e-9);
    assert_point_close(line.path.curves()[0].end(), dvec2(0.0, 30.0), 1e-9);
}

/// The last vertex of an open contour has no outgoing segment, so it takes the end tangent of the
/// incoming one.
#[test]
fn the_last_vertex_of_an_open_contour_uses_the_incoming_segment() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let line = open_line(
        &mut s,
        piece,
        &[(50.0, 20.0), (150.0, 20.0)],
        &["corner", "corner"],
    );
    let last = line.edges[0].end;
    let params = [
        ("source", Value::Ref(Some(last))),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let made = last_internal(&s, piece);
    assert_point_close(made.path.curves()[0].start(), dvec2(150.0, 20.0), 1e-9);
    assert_point_close(made.path.curves()[0].end(), dvec2(150.0, 50.0), 1e-9);
}

/// A curve point takes the tangent of the curve through it.
#[test]
fn a_curve_point_source_uses_the_curve_tangent() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let line = open_line(
        &mut s,
        piece,
        &[(50.0, 20.0), (100.0, 50.0), (150.0, 20.0)],
        &["corner", "curve", "corner"],
    );
    let via = line.edges[0].via[0];
    let params = [
        ("source", Value::Ref(Some(via))),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let made = last_internal(&s, piece);
    assert_point_close(made.path.curves()[0].start(), dvec2(100.0, 50.0), 1e-9);
    assert_point_close(made.path.curves()[0].end(), dvec2(100.0, 80.0), 1e-6);
}

/// The y axis reference ignores the segment direction.
#[test]
fn y_axis_reference_ignores_the_segment_direction() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let right = outline_segment(&s, piece, 1);
    let params = [
        ("source", Value::Ref(Some(right))),
        ("reference", pick("y_axis")),
        ("angle", Value::rad(0.0)),
        ("length", Value::mm(40.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].start(), dvec2(200.0, 50.0), 1e-9);
    assert_point_close(line.path.curves()[0].end(), dvec2(200.0, 90.0), 1e-9);
}

/// Reverse turns the line to the other side of the source.
#[test]
fn reverse_turns_the_line_around() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let line = open_line(
        &mut s,
        piece,
        &[(50.0, 50.0), (150.0, 50.0)],
        &["corner", "corner"],
    );
    let source = Value::Ref(Some(line.edges[0].segment));
    let params = [
        ("source", source),
        ("reverse", Value::Bool(true)),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let made = last_internal(&s, piece);
    assert_point_close(made.path.curves()[0].end(), dvec2(100.0, 20.0), 1e-9);
}

/// Both sides with a fixed length runs that length to each side of the base point.
#[test]
fn both_sides_with_a_fixed_length_runs_to_each_side() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let line = open_line(
        &mut s,
        piece,
        &[(50.0, 50.0), (150.0, 50.0)],
        &["corner", "corner"],
    );
    let params = [
        ("source", Value::Ref(Some(line.edges[0].segment))),
        ("both_sides", Value::Bool(true)),
        ("length", Value::mm(30.0)),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let made = last_internal(&s, piece);
    assert_point_close(made.path.curves()[0].start(), dvec2(100.0, 20.0), 1e-9);
    assert_point_close(made.path.curves()[0].end(), dvec2(100.0, 80.0), 1e-9);
}

/// A segment of another piece cannot end the line.
#[test]
fn an_end_segment_of_another_piece_is_refused() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let size = [("width", Value::mm(50.0)), ("height", Value::mm(50.0))];
    let corner = ("corner", Value::Point(dvec2(300.0, 0.0)));
    run(
        &mut s,
        "pattern.create_rectangle",
        &[size[0].clone(), size[1].clone(), corner],
    )
    .unwrap();
    let other = geometry(&s).pieces()[1].outline.edges[0].segment;
    let params = [
        ("source", Value::Ref(Some(outline_segment(&s, piece, 0)))),
        ("end_at", Value::Ref(Some(other))),
    ];
    let err = run(&mut s, "pattern.add_perpendicular_line", &params).unwrap_err();
    let expected = PatternError::BadValue {
        object: other,
        param: "end_at",
    };
    assert_eq!(err, CommandError::Failed(expected.message()));
}

/// The end segment wins over extending to the outline.
#[test]
fn the_end_segment_takes_precedence_over_the_outline() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let across = open_line(
        &mut s,
        piece,
        &[(0.0, 70.0), (200.0, 70.0)],
        &["corner", "corner"],
    );
    let params = [
        ("source", Value::Ref(Some(outline_segment(&s, piece, 0)))),
        ("extend_to_outline", Value::Bool(true)),
        ("end_at", Value::Ref(Some(across.edges[0].segment))),
    ];
    run(&mut s, "pattern.add_perpendicular_line", &params).unwrap();
    let made = last_internal(&s, piece);
    assert_point_close(made.path.curves()[0].end(), dvec2(100.0, 70.0), 1e-9);
}

/// A ray that meets nothing is refused and changes nothing; the run undoes and compares.
#[test]
fn a_perpendicular_line_runs_undoes_and_refuses_without_a_crossing() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let bottom = outline_segment(&s, piece, 0);
    let before = snapshot(&s);
    let params = [
        ("source", Value::Ref(Some(bottom))),
        ("reverse", Value::Bool(true)),
        ("extend_to_outline", Value::Bool(true)),
    ];
    let err = run(&mut s, "pattern.add_perpendicular_line", &params).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_no_intersection"));
    assert_eq!(snapshot(&s).content(), before.content());
    run(
        &mut s,
        "pattern.add_perpendicular_line",
        &[("source", Value::Ref(Some(bottom)))],
    )
    .unwrap();
    assert_eq!(internal_bounds(&s, piece).len(), 1);
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A source owned by a locked piece is refused with nothing changed.
#[test]
fn a_locked_source_is_refused() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let bottom = outline_segment(&s, piece, 0);
    lock(&mut s, piece);
    let before = snapshot(&s);
    let params = [("source", Value::Ref(Some(bottom)))];
    let err = run(&mut s, "pattern.add_perpendicular_line", &params).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_locked"));
    assert_eq!(snapshot(&s).content(), before.content());
}

/// The rectangle and ellipse commands, drawn and internal, link width and height; no other
/// pattern command links a pair.
#[test]
fn shape_commands_link_width_and_height() {
    use seamwright_doc::ParamName;

    let session = pattern_session();
    let linked = |id: &str| {
        let command = session
            .registry()
            .command(&crate::CommandId::parse(id).unwrap())
            .unwrap();
        command.params.ratio_links().to_vec()
    };
    let pair = vec![(
        ParamName::new("width").unwrap(),
        ParamName::new("height").unwrap(),
    )];
    for id in [
        "pattern.create_rectangle",
        "pattern.create_ellipse",
        "pattern.add_internal_rectangle",
        "pattern.add_internal_ellipse",
    ] {
        assert_eq!(linked(id), pair, "{id}");
    }
    for id in ["pattern.create_circle", "pattern.create_spiral"] {
        assert!(linked(id).is_empty(), "{id}");
    }
}
