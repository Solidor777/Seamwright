// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the drape carried over to an edited pattern, through the pattern commands.

use glam::DVec2;
use seamwright_cmd::builtin::{CMD_OPEN, CMD_SAVE_AS};
use seamwright_cmd::{CommandId, Session};
use seamwright_doc::cloth::{ClothKinds, ClothView, PinView, cloth_fits};
use seamwright_doc::pattern::{PatternGeometry, PieceGeom};
use seamwright_doc::{GestureId, KindId, ObjectId, ParamName, ParamValues, Value};

use super::{move_mesh, wear};
use crate::fixtures::{
    add_rectangle, cloth_view, document, document_session, drape, draped_piece, draped_position,
    move_points, pin_view, run, scratch, select, set_particle_distance, snapshot, undo, undo_len,
    vertex_at,
};
use crate::mesh::PieceMesh;

/// The largest distance of a 2D vertex from its start, millimetres, that a long drag out and back
/// may leave: twice the 0.019 mm that sixty steps each way leave. Each step solves on the mesh the
/// step before it moved, so the way back differs slightly from the way out; the distance halves
/// when the steps are half as long.
const RETURN_LIMIT_MM: f64 = 0.038;

/// Whether every boundary vertex of `cloth` lies on its piece's contours as the pattern is now, and
/// every contour point has a vertex.
fn vertices_on_outline(session: &Session, cloth: &ClothView) -> bool {
    cloth_fits(&PatternGeometry::build(document(session)), cloth)
}

/// The geometry of `piece` as the pattern is now.
fn piece_geom(session: &Session, piece: ObjectId) -> PieceGeom {
    PatternGeometry::build(document(session))
        .piece(piece)
        .unwrap()
        .clone()
}

/// The 2D mesh of `cloth`.
fn mesh_of(cloth: &ClothView) -> PieceMesh {
    PieceMesh {
        vertices: cloth.vertices.clone(),
        triangles: cloth.triangles.clone(),
        boundary: cloth.boundary,
    }
}

/// The largest distance, millimetres, of a position of the first `count` vertices of `cloth` from
/// the drape of the fixtures at that vertex.
fn off_drape_mm(cloth: &ClothView, count: usize) -> f64 {
    cloth
        .vertices
        .iter()
        .zip(&cloth.positions)
        .take(count)
        .map(|(&vertex, position)| position.distance(draped_position(vertex)))
        .fold(0.0, f64::max)
}

/// Splits the segment `segment` at `ratio` of its length.
fn split(session: &mut Session, segment: ObjectId, ratio: f64) {
    run(
        session,
        "pattern.split_segment",
        &[
            ("segment", Value::Ref(Some(segment))),
            ("mode", Value::Choice("at_ratio".into())),
            ("ratio", Value::number(ratio)),
        ],
    );
}

/// The segment of the outline of `piece` whose two ends have y = 0.
fn lower_edge(session: &Session, piece: ObjectId) -> ObjectId {
    let geometry = PatternGeometry::build(document(session));
    let edges = &geometry.piece(piece).unwrap().outline.edges;
    edges
        .iter()
        .find(|edge| {
            [edge.start, edge.end]
                .iter()
                .all(|&end| geometry.point(end).unwrap().y.abs() < 1e-6)
        })
        .unwrap()
        .segment
}

/// A session with a draped 200 mm square piece with a 60 mm square hole in its middle. Returns the
/// session, the piece, the hole's contour and the cloth.
fn draped_piece_with_hole() -> (Session, ObjectId, ObjectId, ObjectId) {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 200.0, 200.0);
    run(
        &mut session,
        "pattern.add_internal_rectangle",
        &[
            ("piece", Value::Ref(Some(piece))),
            ("width", Value::mm(60.0)),
            ("height", Value::mm(60.0)),
            ("role", Value::Choice("hole".into())),
            ("horizontal_from", Value::Choice("centre".into())),
            ("horizontal_distance", Value::mm(0.0)),
            ("vertical_from", Value::Choice("centre".into())),
            ("vertical_distance", Value::mm(0.0)),
        ],
    );
    let hole = piece_geom(&session, piece).internals[0].id;
    let cloth = drape(&mut session, piece);
    (session, piece, hole, cloth)
}

#[test]
fn a_dragged_corner_leaves_every_world_position_alone() {
    // Pass: the 2D vertices move, the positions and triangles stay, the mesh fits the pattern, the
    // cloth object is the same, and one undo restores the document.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let old = cloth_view(&session, cloth);
    let corner = vertex_at(&session, piece, DVec2::ZERO);
    select(&mut session, &[corner]);
    let before = snapshot(&session);
    move_points(&mut session, &[corner], DVec2::new(-5.0, -3.0));
    let new = cloth_view(&session, cloth);
    assert_eq!(new.positions, old.positions);
    assert_eq!(new.triangles, old.triangles);
    assert_ne!(new.vertices, old.vertices);
    assert!(vertices_on_outline(&session, &new));
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn a_side_moved_out_stretches_the_mesh_evenly() {
    // Pass: with the side at x = 100 mm moved 20 mm out, every vertex has its x times 1.2.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let old = cloth_view(&session, cloth);
    let corners = [0.0, 60.0].map(|y| vertex_at(&session, piece, DVec2::new(100.0, y)));
    move_points(&mut session, &corners, DVec2::new(20.0, 0.0));
    let new = cloth_view(&session, cloth);
    assert_eq!(new.vertices.len(), old.vertices.len());
    for (new, old) in new.vertices.iter().zip(&old.vertices) {
        assert!(
            new.distance(DVec2::new(old.x * 1.2, old.y)) <= 1e-6,
            "{old} to {new}"
        );
    }
}

#[test]
fn a_long_drag_out_and_back_returns_the_mesh() {
    // Pass: after 60 steps out and 60 back in one gesture, no vertex is further than the limit
    // from its start and the positions are untouched; the gesture is one undo step, and one undo
    // restores the document.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let old = cloth_view(&session, cloth);
    let corner = vertex_at(&session, piece, DVec2::ZERO);
    select(&mut session, &[corner]);
    let (before, steps) = (snapshot(&session), undo_len(&session));
    let gesture = GestureId::fresh();
    let id = CommandId::parse("pattern.move").unwrap();
    for delta in [DVec2::new(-0.5, -0.4), DVec2::new(0.5, 0.4)] {
        let params: ParamValues = [(ParamName::new("delta").unwrap(), Value::Point(delta))]
            .into_iter()
            .collect();
        for _ in 0..60 {
            session.run(&id, &params, Some(gesture)).unwrap();
        }
    }
    let new = cloth_view(&session, cloth);
    assert_eq!(new.positions, old.positions);
    let drift_mm = new
        .vertices
        .iter()
        .zip(&old.vertices)
        .map(|(new, old)| new.distance(*old))
        .fold(0.0, f64::max);
    assert!(drift_mm < RETURN_LIMIT_MM, "{drift_mm} mm");
    assert_eq!(undo_len(&session), steps + 1);
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn a_split_edge_lays_the_new_mesh_on_the_old_drape() {
    // Pass: the mesh is made again, it fits the pattern and each position is the drape's at its
    // vertex.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let old = cloth_view(&session, cloth);
    let edge = lower_edge(&session, piece);
    split(&mut session, edge, 0.37);
    let new = cloth_view(&session, cloth);
    assert_ne!(new.vertices, old.vertices);
    let off_mm = off_drape_mm(&new, new.vertices.len());
    assert!(off_mm <= 1e-6, "{off_mm} mm off the drape");
    assert!(vertices_on_outline(&session, &new));
}

#[test]
fn a_new_particle_distance_lays_the_new_mesh_on_the_old_drape() {
    // Pass: at 10 mm the mesh has more vertices, each position is the drape's at its vertex, the
    // pin keeps its anchor and its pull, and undo restores the document.
    let (mut session, piece, cloth, pin) = draped_piece();
    let pulling = PinView {
        pull_n: 0.5,
        ..pin_view(&session, pin)
    };
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![pin])),
            ("param", Value::Text("pull".into())),
            (
                "value",
                pulling.values()[&ParamName::new("pull").unwrap()].clone(),
            ),
        ],
    );
    let old_pin = pin_view(&session, pin);
    let old = cloth_view(&session, cloth);
    let before = snapshot(&session);
    set_particle_distance(&mut session, piece, 10.0);
    let new = cloth_view(&session, cloth);
    assert!(new.vertices.len() > old.vertices.len());
    let off_mm = off_drape_mm(&new, new.vertices.len());
    assert!(off_mm <= 1e-6, "{off_mm} mm off the drape");
    assert!(vertices_on_outline(&session, &new));
    let new_pin = pin_view(&session, pin);
    assert!(
        new_pin.anchor.distance(old_pin.anchor) <= 1e-6,
        "{}",
        new_pin.anchor
    );
    assert_eq!(new_pin.pull_n, old_pin.pull_n);
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn a_filled_hole_is_spanned_by_the_cloth_round_it() {
    // Pass: a vertex lies inside the former hole and every position is within 0.01 mm of the drape,
    // since the smooth fill of a linear drape is linear.
    let (mut session, _piece, hole, cloth) = draped_piece_with_hole();
    run(
        &mut session,
        "pattern.set_contour_role",
        &[
            ("contour", Value::Ref(Some(hole))),
            ("role", Value::Choice("internal".into())),
        ],
    );
    let new = cloth_view(&session, cloth);
    let inside = |v: &DVec2| v.x > 71.0 && v.x < 129.0 && v.y > 71.0 && v.y < 129.0;
    assert!(new.vertices.iter().any(inside));
    let off_mm = off_drape_mm(&new, new.vertices.len());
    assert!(off_mm <= 0.01, "{off_mm} mm off the drape");
}

#[test]
fn a_curved_edge_split_keeps_its_edge_on_the_old_edge() {
    // Pass: each boundary vertex of the new mesh is within 5 mm, a quarter of the particle
    // distance, of the drape at that vertex.
    let mut session = document_session();
    run(
        &mut session,
        "pattern.create_circle",
        &[
            ("size_by", Value::Choice("diameter".into())),
            ("size", Value::mm(200.0)),
        ],
    );
    let piece = document(&session)
        .objects_of_kind(&KindId::parse("pattern.piece").unwrap())
        .next()
        .unwrap()
        .id();
    let cloth = drape(&mut session, piece);
    let old = cloth_view(&session, cloth);
    let edge = piece_geom(&session, piece).outline.edges[0].segment;
    split(&mut session, edge, 0.37);
    let new = cloth_view(&session, cloth);
    assert_ne!(new.vertices, old.vertices);
    let off_mm = off_drape_mm(&new, new.boundary);
    assert!(off_mm <= 5.0, "{off_mm} mm off the drape");
}

#[test]
fn a_dragged_point_of_a_curved_piece_keeps_the_triangles() {
    // Pass: a circle has the same triangles after ten moves of one of its points, and its mesh fits
    // the pattern.
    let mut session = document_session();
    run(
        &mut session,
        "pattern.create_circle",
        &[
            ("size_by", Value::Choice("diameter".into())),
            ("size", Value::mm(200.0)),
        ],
    );
    let piece = document(&session)
        .objects_of_kind(&KindId::parse("pattern.piece").unwrap())
        .next()
        .unwrap()
        .id();
    let cloth = drape(&mut session, piece);
    let old = cloth_view(&session, cloth);
    let point = piece_geom(&session, piece).outline.vertices()[0];
    for _ in 0..10 {
        move_points(&mut session, &[point], DVec2::new(1.0, 1.0));
    }
    let new = cloth_view(&session, cloth);
    assert_ne!(new.vertices, old.vertices);
    assert_eq!(new.triangles, old.triangles);
    assert!(vertices_on_outline(&session, &new));
}

#[test]
fn a_piece_with_a_sharp_corner_keeps_its_mesh_through_a_drag() {
    // Pass: a triangle with a 6 degree corner, whose fresh mesh already scores as worn, has the
    // same triangles after ten moves of another corner.
    let mut session = document_session();
    let angle = 6.0_f64.to_radians();
    let far = DVec2::new(300.0, 0.0);
    let corners = [DVec2::ZERO, far, 300.0 * DVec2::from_angle(angle)];
    run(
        &mut session,
        "pattern.create_polygon",
        &[(
            "vertices",
            Value::List(corners.into_iter().map(Value::Point).collect()),
        )],
    );
    let piece = document(&session)
        .objects_of_kind(&KindId::parse("pattern.piece").unwrap())
        .next()
        .unwrap()
        .id();
    let cloth = drape(&mut session, piece);
    let old = cloth_view(&session, cloth);
    let score = wear(&mesh_of(&old), 20.0).score();
    assert!(score > 1.0, "the fresh mesh scores {score}");
    let corner = vertex_at(&session, piece, far);
    for _ in 0..10 {
        move_points(&mut session, &[corner], DVec2::new(1.0, 0.0));
    }
    let new = cloth_view(&session, cloth);
    assert_ne!(new.vertices, old.vertices);
    assert_eq!(new.triangles, old.triangles);
}

#[test]
fn a_piece_pressed_very_narrow_gets_a_new_mesh() {
    // Pass: the triangles differ, the mesh fits the pattern, and its wear score is at most three
    // quarters of the score of the old mesh moved to the narrow outline.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let old = cloth_view(&session, cloth);
    let was = piece_geom(&session, piece);
    run(
        &mut session,
        "pattern.scale",
        &[("x", Value::number(0.05)), ("y", Value::number(1.0))],
    );
    let moved = move_mesh(&was, &piece_geom(&session, piece), &mesh_of(&old));
    let new = cloth_view(&session, cloth);
    assert_ne!(new.triangles, old.triangles);
    assert!(vertices_on_outline(&session, &new));
    let (new_score, moved_score) = (
        wear(&mesh_of(&new), 20.0).score(),
        wear(&moved, 20.0).score(),
    );
    assert!(
        new_score <= 0.75 * moved_score,
        "{new_score} against {moved_score}"
    );
}

#[test]
fn an_outline_pulled_across_a_hole_makes_the_piece_flat() {
    // Pass: with a corner dragged into the hole there is no cloth object, and undo restores the
    // document.
    let (mut session, piece, _hole, cloth) = draped_piece_with_hole();
    let corner = vertex_at(&session, piece, DVec2::ZERO);
    select(&mut session, &[corner]);
    let before = snapshot(&session);
    move_points(&mut session, &[corner], DVec2::new(110.0, 110.0));
    assert!(document(&session).object(cloth).is_none());
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn a_changed_cloth_survives_save_and_open() {
    // Pass: the cloth carried over a moved corner and a split edge is opened in a second session
    // with the vertices and positions it was saved with.
    let (mut session, piece, cloth, _pin) = draped_piece();
    let corner = vertex_at(&session, piece, DVec2::ZERO);
    move_points(&mut session, &[corner], DVec2::new(-5.0, -3.0));
    let edge = piece_geom(&session, piece).outline.edges[0].segment;
    split(&mut session, edge, 0.37);
    let saved = cloth_view(&session, cloth);
    let folder = scratch();
    let path = folder.0.join("carried.seamwright");
    run(
        &mut session,
        CMD_SAVE_AS,
        &[("path", Value::Path(path.clone()))],
    );
    let mut other = document_session();
    run(&mut other, CMD_OPEN, &[("path", Value::Path(path))]);
    let opened: Vec<ClothView> = document(&other)
        .objects_of_kind(&ClothKinds::new().cloth)
        .map(|object| ClothView::read(object).unwrap())
        .collect();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].vertices, saved.vertices);
    assert_eq!(opened[0].positions, saved.positions);
}
