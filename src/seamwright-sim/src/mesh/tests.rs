// SPDX-License-Identifier: GPL-3.0-only
//! Tests of piece meshing.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DVec2, dvec2};
use seamwright_cmd::builtin::builtin_registry;
use seamwright_cmd::{CommandId, Session};
use seamwright_doc::pattern::{DEFAULT_PARTICLE_DISTANCE_MM, PatternGeometry, PieceGeom};
use seamwright_doc::{ParamName, ParamValues, Value};

use super::{MAX_AREA_FACTOR, MIN_ANGLE_DEG, PieceMesh, mesh_piece, mesh_rings, piece_rings};

/// A session over the built-in registry with one new document.
fn session() -> Session {
    let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    session.add_document(session.new_editor(), None, Vec::new());
    session
}

/// Runs the command `id` with `params`.
fn run(session: &mut Session, id: &str, params: &[(&str, Value)]) {
    let values: ParamValues = params
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect();
    session
        .run(&CommandId::parse(id).unwrap(), &values, None)
        .unwrap();
}

/// The points of a list value, in millimetres.
fn points(pairs: &[(f64, f64)]) -> Value {
    Value::List(
        pairs
            .iter()
            .map(|&(x, y)| Value::Point(dvec2(x, y)))
            .collect(),
    )
}

/// The first piece of the active document.
fn first_piece(session: &Session) -> PieceGeom {
    let document = session.active_document().unwrap().editor().document();
    PatternGeometry::build(document).pieces()[0].clone()
}

/// A session holding one square piece of 500 mm.
fn square_500() -> Session {
    let mut s = session();
    let size = [("width", Value::mm(500.0)), ("height", Value::mm(500.0))];
    run(&mut s, "pattern.create_rectangle", &size);
    s
}

/// The mesh of the first piece of `session`.
fn mesh_of(session: &Session) -> PieceMesh {
    mesh_piece(&first_piece(session), DEFAULT_PARTICLE_DISTANCE_MM).unwrap()
}

/// The three corner positions of triangle `t` of `mesh`.
fn corners(mesh: &PieceMesh, t: [u32; 3]) -> [DVec2; 3] {
    t.map(|v| mesh.vertices[v as usize])
}

/// The undirected edges of the triangles of `mesh`.
fn edges(mesh: &PieceMesh) -> BTreeSet<(u32, u32)> {
    let mut set = BTreeSet::new();
    for t in &mesh.triangles {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            set.insert((a.min(b), a.max(b)));
        }
    }
    set
}

/// The index of the vertex of `mesh` within 1e-9 mm of `p`.
fn vertex_at(mesh: &PieceMesh, p: DVec2) -> u32 {
    mesh.vertices
        .iter()
        .position(|v| v.distance(p) < 1e-9)
        .unwrap() as u32
}

/// The boundary of a square meshes with its outline as the first vertices, each at most one
/// particle distance from the next.
#[test]
fn a_square_meshes_with_its_outline_as_the_first_vertices() {
    let s = square_500();
    let piece = first_piece(&s);
    let rings = piece_rings(&piece, DEFAULT_PARTICLE_DISTANCE_MM);
    let mesh = mesh_of(&s);
    assert_eq!(mesh.boundary, 100);
    assert_eq!(&mesh.vertices[..100], &rings.outline[..]);
    for (i, p) in rings.outline.iter().enumerate() {
        let on_edge = p.x.abs() < 1e-9
            || (p.x - 500.0).abs() < 1e-9
            || p.y.abs() < 1e-9
            || (p.y - 500.0).abs() < 1e-9;
        assert!(on_edge, "vertex {i} at {p}");
        let next = rings.outline[(i + 1) % 100];
        assert!(p.distance(next) <= DEFAULT_PARTICLE_DISTANCE_MM + 1e-9);
        let (a, b) = (vertex_at(&mesh, *p), vertex_at(&mesh, next));
        assert!(edges(&mesh).contains(&(a.min(b), a.max(b))), "edge {i}");
    }
}

/// Asserts that `mesh` meets the particle distance everywhere: a mean interior edge of 17 to 23 mm,
/// no triangle above the refinement's area limit, no edge above 40 mm, counter-clockwise triangles,
/// and every angle at or above the minimum angle.
fn assert_meets_particle_distance(mesh: &PieceMesh) {
    let on_boundary = |v: u32| (v as usize) < mesh.boundary;
    let (mut sum, mut count) = (0.0, 0_usize);
    for (a, b) in edges(mesh) {
        if !(on_boundary(a) && on_boundary(b)) {
            sum += mesh.vertices[a as usize].distance(mesh.vertices[b as usize]);
            count += 1;
        }
    }
    let mean = sum / count as f64;
    assert!(
        (17.0..=23.0).contains(&mean),
        "mean interior edge {mean} mm over {count} edges, {} vertices",
        mesh.vertices.len()
    );
    let max_area = MAX_AREA_FACTOR * 3.0_f64.sqrt() / 4.0 * DEFAULT_PARTICLE_DISTANCE_MM.powi(2);
    for &t in &mesh.triangles {
        let c = corners(mesh, t);
        let area2 = (c[1] - c[0]).perp_dot(c[2] - c[0]);
        assert!(area2 > 0.0, "triangle {t:?} is not counter-clockwise");
        assert!(
            area2 / 2.0 <= max_area * (1.0 + 1e-9),
            "area of {t:?} {c:?}"
        );
        for i in 0..3 {
            let (p, q, r) = (c[i], c[(i + 1) % 3], c[(i + 2) % 3]);
            assert!(
                p.distance(q) <= 2.0 * DEFAULT_PARTICLE_DISTANCE_MM,
                "edge of {t:?} {c:?}"
            );
            let angle = (q - p).angle_to(r - p).abs().to_degrees();
            assert!(
                angle >= MIN_ANGLE_DEG - 1e-9,
                "angle {angle} of {t:?} {c:?}"
            );
        }
    }
}

/// Every angle, edge length, orientation and the vertex count of a square mesh are within bounds.
#[test]
fn a_square_mesh_meets_the_angle_and_size_bounds() {
    assert_meets_particle_distance(&mesh_of(&square_500()));
}

/// A closed internal shape of role internal is refined inside like the rest of the piece.
#[test]
fn a_closed_internal_shape_is_refined_inside() {
    let mut s = square_500();
    let shape = [
        ("width", Value::mm(200.0)),
        ("height", Value::mm(200.0)),
        ("horizontal_from", Value::Choice("centre".to_owned())),
        ("horizontal_distance", Value::mm(0.0)),
        ("vertical_from", Value::Choice("centre".to_owned())),
        ("vertical_distance", Value::mm(0.0)),
        ("role", Value::Choice("internal".to_owned())),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &shape);
    assert_meets_particle_distance(&mesh_of(&s));
}

/// An open internal line is refined on both sides like the rest of the piece.
#[test]
fn an_open_internal_line_is_refined_on_both_sides() {
    let mut s = square_500();
    let line = [
        (
            "vertices",
            points(&[(100.0, 100.0), (250.0, 330.0), (400.0, 120.0)]),
        ),
        ("closed", Value::Bool(false)),
    ];
    run(&mut s, "pattern.add_internal_polygon", &line);
    assert_meets_particle_distance(&mesh_of(&s));
}

/// An internal line that ends on the outline is refined on both sides like the rest of the piece.
#[test]
fn an_internal_line_ending_on_the_outline_is_refined() {
    let mut s = square_500();
    let line = [
        ("vertices", points(&[(0.0, 240.0), (250.0, 240.0)])),
        ("closed", Value::Bool(false)),
    ];
    run(&mut s, "pattern.add_internal_polygon", &line);
    assert_meets_particle_distance(&mesh_of(&s));
}

/// A piece with a hole is refined around the hole.
#[test]
fn a_piece_with_a_hole_is_refined() {
    let mut s = square_500();
    let hole = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("horizontal_from", Value::Choice("centre".to_owned())),
        ("horizontal_distance", Value::mm(0.0)),
        ("vertical_from", Value::Choice("centre".to_owned())),
        ("vertical_distance", Value::mm(0.0)),
        ("role", Value::Choice("hole".to_owned())),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &hole);
    assert_meets_particle_distance(&mesh_of(&s));
}

/// Two calls give equal meshes.
#[test]
fn meshing_is_deterministic() {
    let s = square_500();
    assert_eq!(mesh_of(&s), mesh_of(&s));
}

/// A hole has no triangle inside, and its ring edges are mesh edges.
#[test]
fn a_hole_has_no_triangle_inside() {
    let mut s = square_500();
    let hole = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("horizontal_from", Value::Choice("centre".to_owned())),
        ("horizontal_distance", Value::mm(0.0)),
        ("vertical_from", Value::Choice("centre".to_owned())),
        ("vertical_distance", Value::mm(0.0)),
        ("role", Value::Choice("hole".to_owned())),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &hole);
    let piece = first_piece(&s);
    let rings = piece_rings(&piece, DEFAULT_PARTICLE_DISTANCE_MM);
    assert_eq!(rings.holes.len(), 1);
    let mesh = mesh_of(&s);
    for &t in &mesh.triangles {
        let c = corners(&mesh, t);
        let centroid = (c[0] + c[1] + c[2]) / 3.0;
        let inside = (200.0..300.0).contains(&centroid.x) && (200.0..300.0).contains(&centroid.y);
        assert!(!inside, "triangle {t:?} lies in the hole");
    }
    let all = edges(&mesh);
    let ring = &rings.holes[0];
    for (i, p) in ring.iter().enumerate() {
        let (a, b) = (
            vertex_at(&mesh, *p),
            vertex_at(&mesh, ring[(i + 1) % ring.len()]),
        );
        assert!(all.contains(&(a.min(b), a.max(b))), "hole edge {i}");
    }
}

/// Consecutive samples of an internal line are edges of the mesh.
#[test]
fn an_internal_line_is_a_chain_of_mesh_edges() {
    let mut s = square_500();
    let line = [
        (
            "vertices",
            points(&[(100.0, 100.0), (250.0, 330.0), (400.0, 120.0)]),
        ),
        ("closed", Value::Bool(false)),
    ];
    run(&mut s, "pattern.add_internal_polygon", &line);
    let rings = piece_rings(&first_piece(&s), DEFAULT_PARTICLE_DISTANCE_MM);
    assert_eq!(rings.lines.len(), 1);
    let mesh = mesh_of(&s);
    let all = edges(&mesh);
    let samples = &rings.lines[0].points;
    assert!(samples.len() > 10);
    for pair in samples.windows(2) {
        let (a, b) = (vertex_at(&mesh, pair[0]), vertex_at(&mesh, pair[1]));
        assert!(all.contains(&(a.min(b), a.max(b))));
    }
}

/// Every boundary vertex of an ellipse piece lies on its outline path.
#[test]
fn curved_edges_are_sampled_on_the_curve() {
    let mut s = session();
    let size = [("width", Value::mm(300.0)), ("height", Value::mm(180.0))];
    run(&mut s, "pattern.create_ellipse", &size);
    let piece = first_piece(&s);
    let mesh = mesh_piece(&piece, DEFAULT_PARTICLE_DISTANCE_MM).unwrap();
    assert!(mesh.boundary > 20);
    for p in &mesh.vertices[..mesh.boundary] {
        let distance = piece.outline.path.closest(*p).distance;
        assert!(distance < 1e-6, "{p} is {distance} mm off the outline");
    }
}

/// A piece with a Bezier edge, as vertices, kinds and out-handles in millimetres, moved by
/// `angle` radians and `offset`.
fn bezier_piece(angle: f64, offset: DVec2) -> PieceGeom {
    let rotation = DVec2::from_angle(angle);
    let place = |(x, y): (f64, f64)| rotation.rotate(dvec2(x, y)) + offset;
    let turn = |(x, y): (f64, f64)| rotation.rotate(dvec2(x, y));
    let vertices = [(0.0, 0.0), (100.0, 0.0), (100.0, -50.0), (0.0, -50.0)];
    let handles = [(20.0, 40.0), (20.0, -40.0), (0.0, 0.0), (0.0, 0.0)];
    let mut s = session();
    let moved: Vec<(f64, f64)> = vertices.iter().map(|&v| place(v).into()).collect();
    let turned: Vec<(f64, f64)> = handles.iter().map(|&h| turn(h).into()).collect();
    let params = [
        ("vertices", points(&moved)),
        (
            "kinds",
            Value::List(
                ["bezier", "bezier", "corner", "corner"]
                    .iter()
                    .map(|k| Value::Choice((*k).to_owned()))
                    .collect(),
            ),
        ),
        ("handles", points(&turned)),
    ];
    run(&mut s, "pattern.create_polygon", &params);
    first_piece(&s)
}

/// Rotating a piece and moving it moves its boundary samples by the same motion.
#[test]
fn boundary_samples_follow_a_rigid_motion() {
    let angle = 30.0_f64.to_radians();
    let offset = dvec2(300.0, -40.0);
    let before = piece_rings(
        &bezier_piece(0.0, DVec2::ZERO),
        DEFAULT_PARTICLE_DISTANCE_MM,
    );
    let after = piece_rings(&bezier_piece(angle, offset), DEFAULT_PARTICLE_DISTANCE_MM);
    assert_eq!(before.outline.len(), after.outline.len());
    let rotation = DVec2::from_angle(angle);
    for (b, a) in before.outline.iter().zip(&after.outline) {
        let moved = rotation.rotate(*b) + offset;
        assert!(moved.distance(*a) < 1e-6, "{moved} differs from {a}");
    }
}

/// A piece smaller than the particle distance meshes to its boundary points.
#[test]
fn a_piece_smaller_than_the_particle_distance_meshes_to_its_boundary() {
    let mut s = session();
    let params = [
        ("vertices", points(&[(0.0, 0.0), (10.0, 0.0), (5.0, 8.0)])),
        (
            "kinds",
            Value::List(vec![Value::Choice("corner".to_owned()); 3]),
        ),
    ];
    run(&mut s, "pattern.create_polygon", &params);
    let mesh = mesh_of(&s);
    assert_eq!(mesh.boundary, 3);
    assert_eq!(mesh.triangles.len(), 1);
    assert_eq!(mesh.vertices.len(), 3);
}

/// An outline of two points is refused.
#[test]
fn an_outline_of_two_points_is_refused() {
    let rings = super::PieceRings {
        outline: vec![dvec2(0.0, 0.0), dvec2(1.0, 0.0)],
        holes: vec![],
        lines: vec![],
    };
    assert_eq!(
        mesh_rings(&rings, DEFAULT_PARTICLE_DISTANCE_MM),
        Err(super::MeshError::TooFewPoints)
    );
}
