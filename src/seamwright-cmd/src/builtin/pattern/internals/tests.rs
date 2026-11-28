// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the internal shape, internal line and hole commands.

use glam::dvec2;
use seamwright_doc::pattern::{ContourRole, PatternError};
use seamwright_doc::{ObjectId, Value};
use seamwright_geom::Aabb;

use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, geometry, internal_bounds, lock, pattern_session,
    piece_200x100, points, run, snapshot, undo,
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
