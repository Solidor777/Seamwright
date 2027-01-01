// SPDX-License-Identifier: GPL-3.0-only
//! Pins as springs: a pin holds, crosses, sags, follows a primitive or a cloth, and loses to the
//! floor.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;
use seamwright_geom::{Solid, SolidShape};

use super::{nearest_vertex, piece, rectangle, steps_to_settle, vertex_pin};
use crate::cloth_contact::distance::point_triangle_distance_coeff_unclassified;
use crate::fabric::COTTON;
use crate::mesh::PieceMesh;
use crate::place::{cloth_point, goal_place, locate};
use crate::settings::SolverSettings;
use crate::solver::{GRAVITY_M_S2, PinGoal, SimPiece, SimPin, SimScene, Solver};

/// The strength of a weak pin, newtons per metre.
const WEAK_N_M: f64 = 5.0;

/// The height of the lowest edge of a hung square above the floor, millimetres. It keeps the
/// floor from touching the cloth.
const LIFT_MM: f64 = 600.0;

/// A Normal solver over `pieces` and `solids`.
fn solver_of(pieces: Vec<SimPiece>, solids: Vec<Solid>, settings: SolverSettings) -> Solver {
    Solver::with_settings(
        SimScene {
            pieces,
            solids,
            fabric: COTTON,
            seams: Vec::new(),
        },
        settings,
    )
}

/// A square piece with the object id `id`, hung in the XY plane at `z_mm` with its pattern y axis
/// up and its bottom edge `LIFT_MM` above the floor, with `pins`.
fn hung(mesh: &PieceMesh, id: u64, z_mm: f64, pins: Vec<SimPin>) -> SimPiece {
    let mut piece = piece(mesh, |p| dvec3(p.x, p.y + LIFT_MM, z_mm), |_| false);
    piece.piece = ObjectId::from_raw(id).unwrap();
    piece.pins = pins;
    piece
}

/// A pin of `strength_n_m` on the vertex `vertex` of `mesh` pulling toward the world point `place`.
fn point_pin(mesh: &PieceMesh, vertex: u32, place: DVec3, strength_n_m: f64) -> SimPin {
    let goal = PinGoal::Point(place);
    vertex_pin(mesh, vertex, goal, strength_n_m)
}

/// A solver over one `side_mm` square hung in the XY plane and held by one pin of `strength_n_m` at
/// the pattern point `at` (millimetres) toward that point's start position; returns it with the
/// held vertex and the place, millimetres.
fn hung_scene(
    side_mm: f64,
    at: DVec2,
    strength_n_m: f64,
    settings: SolverSettings,
) -> (Solver, usize, DVec3) {
    let mesh = rectangle(side_mm, side_mm, 20.0);
    let held = nearest_vertex(&mesh, at);
    let place = dvec3(at.x, at.y + LIFT_MM, 0.0);
    let pin = point_pin(&mesh, held, place, strength_n_m);
    let solver = solver_of(vec![hung(&mesh, 1, 0.0, vec![pin])], vec![], settings);
    (solver, held as usize, place)
}

/// The place of the pin of `diamond`, millimetres: high enough that the cloth never reaches the
/// floor.
const DIAMOND_PLACE_MM: DVec3 = dvec3(0.0, 1000.0, 0.0);

/// A 500 mm square hung in the plane z = 0 as a diamond: the corner at the pattern origin starts
/// at `DIAMOND_PLACE_MM` with the opposite corner straight below it, and one pin of the default
/// strength pulls it there. Returns the piece and the held vertex.
fn diamond() -> (SimPiece, usize) {
    let mesh = rectangle(500.0, 500.0, 20.0);
    let side = std::f64::consts::FRAC_1_SQRT_2;
    let held = nearest_vertex(&mesh, DVec2::ZERO);
    let mut square = piece(
        &mesh,
        |p| DIAMOND_PLACE_MM + dvec3((p.y - p.x) * side, -(p.x + p.y) * side, 0.0),
        |_| false,
    );
    square.pins = vec![point_pin(
        &mesh,
        held,
        DIAMOND_PLACE_MM,
        DEFAULT_PIN_STRENGTH_N_M,
    )];
    (square, held as usize)
}

#[test]
fn a_pin_holds_a_500_mm_square_within_half_a_millimetre() {
    // Pass: a 500 mm square hung as a diamond from one corner by a pin at the default strength
    // settles within 7200 steps (30 s) with the held vertex within 0.5 mm of its place.
    let (square, held) = diamond();
    let mut solver = solver_of(vec![square], vec![], SolverSettings::NORMAL);
    let steps = steps_to_settle(&mut solver, 7200);
    assert!(steps.is_some(), "not settled in 7200 steps");
    let offset = solver.positions_mm()[0][held].distance(DIAMOND_PLACE_MM);
    assert!(offset <= 0.5, "{offset} mm from its place");
}

#[test]
fn a_far_pin_brings_its_corner_across_and_the_cloth_settles() {
    // Pass: from the settled diamond, at rest, the pin's place moves 300 mm along +X: every
    // position is finite after every step, the cloth settles within 7200 steps (30 s) and the held
    // vertex is within 0.5 mm of the new place.
    let (square, held) = diamond();
    let mut hold = solver_of(vec![square.clone()], vec![], SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut hold, 7200).is_some(),
        "the diamond did not settle before its pin moved"
    );
    let place = DIAMOND_PLACE_MM + dvec3(300.0, 0.0, 0.0);
    let moved = SimPiece {
        positions: hold.positions_mm().remove(0),
        pins: vec![point_pin(
            &rectangle(500.0, 500.0, 20.0),
            held as u32,
            place,
            DEFAULT_PIN_STRENGTH_N_M,
        )],
        ..square
    };
    let mut solver = solver_of(vec![moved], vec![], SolverSettings::NORMAL);
    let mut settled = false;
    for step in 0..7200 {
        solver.step();
        assert!(
            solver.positions_mm()[0].iter().all(|p| p.is_finite()),
            "non-finite position after step {step}"
        );
        if solver.is_settled() {
            settled = true;
            break;
        }
    }
    assert!(settled, "not settled in 7200 steps");
    let offset = solver.positions_mm()[0][held].distance(place);
    assert!(offset <= 0.5, "{offset} mm from its new place");
}

#[test]
fn a_far_pin_closes_its_gap_at_about_a_metre_a_second() {
    // Pass: a free 200 mm square with a pin at its middle to a point 300 mm below it, where gravity helps the pin. Over
    // the steps that start with a gap above 50 mm the gap never shrinks faster than 1.5 m/s, and
    // it is below 50 mm within 240 steps (1 s).
    let mesh = rectangle(200.0, 200.0, 20.0);
    let middle = nearest_vertex(&mesh, dvec2(100.0, 100.0));
    let place = dvec3(0.0, LIFT_MM - 200.0, 0.0);
    let mut square = piece(&mesh, |p| dvec3(p.x - 100.0, p.y + LIFT_MM, 0.0), |_| false);
    square.pins = vec![point_pin(&mesh, middle, place, DEFAULT_PIN_STRENGTH_N_M)];
    let mut solver = solver_of(vec![square], vec![], SolverSettings::NORMAL);
    let mut gap_mm = 300.0;
    let mut fastest_m_s: f64 = 0.0;
    for _ in 0..240 {
        solver.step();
        let next_mm = solver.positions_mm()[0][middle as usize].distance(place);
        fastest_m_s = fastest_m_s.max((gap_mm - next_mm) / 1000.0 * 240.0);
        gap_mm = next_mm;
        if gap_mm <= 50.0 {
            break;
        }
    }
    assert!(gap_mm <= 50.0, "the gap is still {gap_mm} mm");
    assert!(fastest_m_s <= 1.5, "the gap shrank at {fastest_m_s} m/s");
}

#[test]
fn a_weak_pin_sags_by_the_load_over_its_strength() {
    // Pass: a 200 mm square hung from one corner by a pin of 5 N/m settles within 4800 steps
    // (20 s; the weak spring rings longer than a strong one) and the corner is within 10 percent
    // of weight / strength (about 9.4 mm) from its place.
    let (mut solver, corner, place) =
        hung_scene(200.0, dvec2(0.0, 200.0), WEAK_N_M, SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let sag = solver.positions_mm()[0][corner].distance(place);
    let weight_n = COTTON.density_kg_m2 * 0.2 * 0.2 * GRAVITY_M_S2;
    let expected = weight_n / WEAK_N_M * 1000.0;
    assert!(
        (sag - expected).abs() <= 0.1 * expected,
        "sag {sag} mm, expected {expected} mm"
    );
}

#[test]
fn a_pin_inside_a_triangle_holds_its_point_at_the_sag_of_the_load() {
    // Pass: a 200 mm square hung by a pin of 5 N/m at the centroid of the mesh triangle at
    // (93, 187), with every barycentric weight above 0.1, settles within 4800 steps (20 s) with that point
    // within 10 percent of weight / strength (about 9.4 mm) of the spot that far below the place.
    let mesh = rectangle(200.0, 200.0, 20.0);
    let (triangle, _) = locate(&mesh, dvec2(93.0, 187.0));
    let at = triangle
        .map(|v| mesh.vertices[v as usize])
        .iter()
        .sum::<DVec2>()
        / 3.0;
    let (corners, weights) = locate(&mesh, at);
    assert!(weights.min_element() > 0.1, "weights {weights}");
    let place = dvec3(at.x, at.y + LIFT_MM, 0.0);
    let pin = SimPin {
        corners,
        weights,
        goal: PinGoal::Point(place),
        strength_n_m: WEAK_N_M,
        split: 0.5,
    };
    let square = hung(&mesh, 1, 0.0, vec![pin]);
    let mut solver = solver_of(vec![square], vec![], SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let now = &solver.positions_mm()[0];
    let held = cloth_point(corners.map(|v| now[v as usize]), weights, 0.0);
    let weight_n = COTTON.density_kg_m2 * 0.2 * 0.2 * GRAVITY_M_S2;
    let sag = weight_n / WEAK_N_M * 1000.0;
    let offset = held.distance(place - dvec3(0.0, sag, 0.0));
    assert!(
        offset <= 0.1 * sag,
        "{offset} mm from {sag} mm below the place"
    );
}

#[test]
fn a_pin_on_a_sphere_holds_its_spot_one_thickness_off_the_surface() {
    // Pass: the middle of a 300 mm square dropped over a sphere of radius 100 mm is pinned to the
    // sphere top moved 2 mm out; the cloth settles within 4800 steps and the spot is within 1 mm
    // of that place.
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 100.0 },
        dvec3(0.0, 100.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    let mesh = rectangle(300.0, 300.0, 20.0);
    let middle = nearest_vertex(&mesh, dvec2(150.0, 150.0));
    let place = dvec3(0.0, 202.0, 0.0);
    let mut square = piece(
        &mesh,
        |p| dvec3(p.x - 150.0, 260.0, -(p.y - 150.0)),
        |_| false,
    );
    square.pins = vec![point_pin(&mesh, middle, place, DEFAULT_PIN_STRENGTH_N_M)];
    let mut solver = solver_of(vec![square], vec![sphere], SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let offset = solver.positions_mm()[0][middle as usize].distance(place);
    assert!(offset <= 1.0, "{offset} mm from its place");
}

/// A 200 mm square mesh and the pin of piece `held` from `vertex` to the point (100, 100) of the
/// piece `target` of the same mesh.
fn cloth_pin(mesh: &PieceMesh, vertex: u32, target: usize) -> SimPin {
    let (corners, weights) = locate(mesh, dvec2(100.0, 100.0));
    let goal = PinGoal::Cloth {
        piece: target,
        corners,
        weights,
    };
    vertex_pin(mesh, vertex, goal, DEFAULT_PIN_STRENGTH_N_M)
}

#[test]
fn a_cloth_pin_pulls_what_it_is_pinned_to() {
    // Pass: under Fitting for 240 steps, piece A hung from two space pins has a vertex at least
    // 1 mm from where it is without piece B pinned to it.
    let mesh = rectangle(200.0, 200.0, 20.0);
    let corners = [dvec2(0.0, 200.0), dvec2(200.0, 200.0)];
    let top_pins = |mesh: &PieceMesh| -> Vec<SimPin> {
        corners
            .iter()
            .map(|c| {
                let place = dvec3(c.x, c.y + LIFT_MM, 0.0);
                let vertex = nearest_vertex(mesh, *c);
                point_pin(mesh, vertex, place, DEFAULT_PIN_STRENGTH_N_M)
            })
            .collect()
    };
    let held = nearest_vertex(&mesh, dvec2(100.0, 100.0));
    let run = |pinned: bool| -> Vec<DVec3> {
        let a = hung(&mesh, 1, 0.0, top_pins(&mesh));
        let pins = if pinned {
            vec![cloth_pin(&mesh, held, 0)]
        } else {
            vec![]
        };
        let b = hung(&mesh, 2, 400.0, pins);
        let mut solver = solver_of(vec![a, b], vec![], SolverSettings::FITTING);
        for _ in 0..240 {
            solver.step();
        }
        solver.positions_mm().remove(0)
    };
    let (with, without) = (run(true), run(false));
    let worst = with
        .iter()
        .zip(&without)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max);
    assert!(worst >= 1.0, "piece A differs by only {worst} mm");
}

#[test]
fn a_spot_pinned_to_its_own_piece_settles() {
    // Pass: a 200 mm square hung from its two top corners has its bottom-right corner pinned to its
    // own bottom-left corner: the cloth settles within 4800 steps, the spot is within 1 mm of its
    // place, and every triangle that touches neither corner is farther than the collision thickness
    // from that place, so no other cloth lies at the goal.
    let mesh = rectangle(200.0, 200.0, 20.0);
    let spot = nearest_vertex(&mesh, dvec2(200.0, 0.0));
    let tops = [dvec2(0.0, 200.0), dvec2(200.0, 200.0)];
    let mut pins: Vec<SimPin> = tops
        .iter()
        .map(|c| {
            let place = dvec3(c.x, c.y + LIFT_MM, 0.0);
            let vertex = nearest_vertex(&mesh, *c);
            point_pin(&mesh, vertex, place, DEFAULT_PIN_STRENGTH_N_M)
        })
        .collect();
    let across = dvec2(0.0, 0.0);
    let (corners, weights) = locate(&mesh, across);
    let goal = PinGoal::Cloth {
        piece: 0,
        corners,
        weights,
    };
    pins.push(vertex_pin(&mesh, spot, goal, DEFAULT_PIN_STRENGTH_N_M));
    let mut solver = solver_of(
        vec![hung(&mesh, 1, 0.0, pins)],
        vec![],
        SolverSettings::NORMAL,
    );
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let now = &solver.positions_mm()[0];
    let side = solver.pins.iter().find_map(|pin| pin.pull()).unwrap().side;
    let target = goal_place(
        &goal,
        side,
        1.0,
        |_, v| now[v as usize],
        COTTON.thickness_m * 1000.0,
    );
    let offset = now[spot as usize].distance(target);
    assert!(offset <= 1.0, "{offset} mm from its place");
    let goal_corner = nearest_vertex(&mesh, across);
    let nearest = mesh
        .triangles
        .iter()
        .filter(|triangle| !triangle.contains(&spot) && !triangle.contains(&goal_corner))
        .map(|triangle| {
            let [a, b, c] = triangle.map(|v| now[v as usize]);
            let w = point_triangle_distance_coeff_unclassified(target, a, b, c);
            target.distance(a * w.x + b * w.y + c * w.z)
        })
        .fold(f64::MAX, f64::min);
    assert!(
        nearest > COTTON.thickness_m * 1000.0,
        "other cloth is {nearest} mm from the place"
    );
}

#[test]
fn two_pieces_pinned_to_each_other_settle() {
    // Pass: two 200 mm squares, each with a corner pinned to the middle of the other, fall and
    // settle within 4800 steps with every position finite after every step.
    let mesh = rectangle(200.0, 200.0, 20.0);
    let corner_a = nearest_vertex(&mesh, dvec2(200.0, 0.0));
    let corner_b = nearest_vertex(&mesh, dvec2(0.0, 0.0));
    let a = hung(&mesh, 1, 0.0, vec![cloth_pin(&mesh, corner_a, 1)]);
    let b = hung(&mesh, 2, 100.0, vec![cloth_pin(&mesh, corner_b, 0)]);
    let mut solver = solver_of(vec![a, b], vec![], SolverSettings::NORMAL);
    let mut settled = false;
    for step in 0..4800 {
        solver.step();
        assert!(
            solver
                .positions_mm()
                .iter()
                .flatten()
                .all(|p| p.is_finite()),
            "non-finite position after step {step}"
        );
        if solver.is_settled() {
            settled = true;
            break;
        }
    }
    assert!(settled, "not settled in 4800 steps");
}

#[test]
fn a_pin_below_the_floor_holds_its_spot_on_the_floor() {
    // Pass: the middle of a 200 mm square above the floor is pinned to (0, -50, 0): the cloth
    // settles within 2400 steps and the spot is within 1 mm of (0, 2, 0).
    let mesh = rectangle(200.0, 200.0, 20.0);
    let middle = nearest_vertex(&mesh, DVec2::new(100.0, 100.0));
    let mut square = piece(
        &mesh,
        |p| dvec3(p.x - 100.0, 100.0, -(p.y - 100.0)),
        |_| false,
    );
    square.pins = vec![point_pin(
        &mesh,
        middle,
        dvec3(0.0, -50.0, 0.0),
        DEFAULT_PIN_STRENGTH_N_M,
    )];
    let mut solver = solver_of(vec![square], vec![], SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 2400).is_some(),
        "not settled in 2400 steps"
    );
    let offset = solver.positions_mm()[0][middle as usize].distance(dvec3(0.0, 2.0, 0.0));
    assert!(offset <= 1.0, "{offset} mm from (0, 2, 0)");
}
