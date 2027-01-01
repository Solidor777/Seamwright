// SPDX-License-Identifier: GPL-3.0-only
//! Seams as ties between the edges of pieces.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;
use seamwright_geom::{Solid, SolidShape};

use super::{
    cube_on_the_ground, mass_centre_mm, nearest_vertex, piece, rectangle, steps_to_settle,
    vertex_pin,
};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{PinGoal, SimPiece, SimScene, SimSeam, SimTie, Solver, TieEnd};

/// The longest a closed tie may be, millimetres.
pub(super) const CLOSED_MM: f64 = 0.5;

/// One edge to sew: the index of its piece and its first and last pattern points, millimetres.
#[derive(Clone, Copy)]
struct Edge(usize, DVec2, DVec2);

/// The vertices of `piece` on the segment from `from` to `to`, each with its share of the segment,
/// in walking order.
fn on_edge(piece: &SimPiece, from: DVec2, to: DVec2) -> Vec<(u32, f64)> {
    let along = to - from;
    let mut found: Vec<(u32, f64)> = piece
        .rest
        .iter()
        .enumerate()
        .filter(|&(_, &p)| (along.perp_dot(p - from) / along.length()).abs() < 1e-6)
        .map(|(i, &p)| (i as u32, along.dot(p - from) / along.length_squared()))
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

/// The vertex `vertex` of the piece `index` as the end of a tie.
fn at_vertex(pieces: &[SimPiece], index: usize, vertex: u32) -> TieEnd {
    let corners = *pieces[index]
        .triangles
        .iter()
        .find(|triangle| triangle.contains(&vertex))
        .expect("the vertex is in a triangle");
    let weights = corners.map(|corner| f64::from(u8::from(corner == vertex)));
    TieEnd {
        piece: index,
        corners,
        weights: DVec3::from_array(weights),
    }
}

/// A seam of one tie for each vertex of two edges whose vertices match in number. The first edge is
/// the side whose length the ties share.
fn sew(pieces: &[SimPiece], id: u64, a: Edge, b: Edge) -> SimSeam {
    let first = on_edge(&pieces[a.0], a.1, a.2);
    let second = on_edge(&pieces[b.0], b.1, b.2);
    assert_eq!(
        first.len(),
        second.len(),
        "the edges' vertices differ in number"
    );
    let length_mm = a.1.distance(a.2);
    let ties = (0..first.len())
        .map(|i| {
            let before = first[i].1 - first[i.saturating_sub(1)].1;
            let after = first[(i + 1).min(first.len() - 1)].1 - first[i].1;
            SimTie {
                ends: [
                    at_vertex(pieces, a.0, first[i].0),
                    at_vertex(pieces, b.0, second[i].0),
                ],
                length_mm: 0.5 * (before + after) * length_mm,
            }
        })
        .collect();
    SimSeam {
        seam: ObjectId::from_raw(id).unwrap(),
        ties,
    }
}

/// The scene of `pieces`, `solids` and `seams` in cotton.
fn scene(pieces: Vec<SimPiece>, solids: Vec<Solid>, seams: Vec<SimSeam>) -> SimScene {
    SimScene {
        pieces,
        solids,
        fabric: COTTON,
        seams,
    }
}

/// A Normal solver over `scene`.
fn normal(scene: &SimScene) -> Solver {
    Solver::with_settings(scene.clone(), SolverSettings::NORMAL)
}

/// The length of every tie of `scene` in `solver`, millimetres.
fn tie_lengths_mm(solver: &Solver, scene: &SimScene) -> Vec<f64> {
    let positions = solver.positions_mm();
    let at = |end: &TieEnd| -> DVec3 {
        let weights = end.weights.to_array();
        (0..3)
            .map(|k| weights[k] * positions[end.piece][end.corners[k] as usize])
            .sum()
    };
    let ties = scene.seams.iter().flat_map(|seam| &seam.ties);
    ties.map(|tie| at(&tie.ends[0]).distance(at(&tie.ends[1])))
        .collect()
}

/// The longest tie of `scene` in `solver`, millimetres.
pub(super) fn widest_mm(solver: &Solver, scene: &SimScene) -> f64 {
    tie_lengths_mm(solver, scene)
        .into_iter()
        .fold(0.0, f64::max)
}

/// Steps `solver` until it has covered `time_s` seconds of the run.
fn run_until(solver: &mut Solver, time_s: f64) {
    while solver.time_s() < time_s {
        solver.step();
    }
}

/// Two 300 mm squares in one upright plane, 100 mm apart, the upper pinned at its two top corners
/// and its bottom edge sewn to the top edge of the lower.
pub(super) fn hanging_squares() -> SimScene {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let upper = piece(
        &mesh,
        |p| dvec3(p.x - 150.0, 800.0 + p.y, 0.0),
        |p| p.y > 299.999 && (p.x < 0.001 || p.x > 299.999),
    );
    let lower = piece(&mesh, |p| dvec3(p.x - 150.0, 400.0 + p.y, 0.0), |_| false);
    let pieces = vec![upper, lower];
    let seam = sew(
        &pieces,
        1,
        Edge(0, dvec2(0.0, 0.0), dvec2(300.0, 0.0)),
        Edge(1, dvec2(0.0, 300.0), dvec2(300.0, 300.0)),
    );
    scene(pieces, Vec::new(), vec![seam])
}

/// Two level 300 mm squares 300 mm above the floor, 100 mm apart over the cube, their facing edges
/// sewn.
pub(super) fn squares_over_the_cube() -> SimScene {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let left = piece(&mesh, |p| dvec3(p.x - 350.0, 300.0, 150.0 - p.y), |_| false);
    let right = piece(&mesh, |p| dvec3(p.x + 50.0, 300.0, 150.0 - p.y), |_| false);
    let pieces = vec![left, right];
    let seam = sew(
        &pieces,
        1,
        Edge(0, dvec2(300.0, 0.0), dvec2(300.0, 300.0)),
        Edge(1, dvec2(0.0, 0.0), dvec2(0.0, 300.0)),
    );
    scene(pieces, vec![cube_on_the_ground()], vec![seam])
}

/// The two seams that join the side edges of two pieces `width_mm` wide and `height_mm` high into a
/// ring.
fn side_seams(pieces: &[SimPiece], width_mm: f64, height_mm: f64) -> Vec<SimSeam> {
    let right = |i| Edge(i, dvec2(width_mm, 0.0), dvec2(width_mm, height_mm));
    let left = |i| Edge(i, dvec2(0.0, 0.0), dvec2(0.0, height_mm));
    vec![
        sew(pieces, 1, right(0), left(1)),
        sew(pieces, 2, right(1), left(0)),
    ]
}

/// Two upright panels of 450 by 400 mm at z = 140 and -140 mm, sewn at both sides, round a cone.
fn panels_round_a_cone() -> SimScene {
    let mesh = rectangle(450.0, 400.0, 20.0);
    let front = piece(&mesh, |p| dvec3(p.x - 225.0, 480.0 + p.y, 140.0), |_| false);
    let back = piece(
        &mesh,
        |p| dvec3(225.0 - p.x, 480.0 + p.y, -140.0),
        |_| false,
    );
    let pieces = vec![front, back];
    let seams = side_seams(&pieces, 450.0, 400.0);
    let shape = SolidShape::Cone {
        radius: 250.0,
        height: 1000.0,
    };
    let cone = Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    scene(pieces, vec![cone], seams)
}

/// Three upright 300 mm squares in one plane, one under the other and 50 mm apart, the top one
/// pinned at its two top corners and each bottom edge sewn to the top edge of the square below.
fn three_squares_in_a_row() -> SimScene {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let mut pieces = vec![piece(
        &mesh,
        |p| dvec3(p.x - 150.0, 1200.0 + p.y, 0.0),
        |p| p.y > 299.999 && (p.x < 0.001 || p.x > 299.999),
    )];
    for y in [850.0, 500.0] {
        pieces.push(piece(
            &mesh,
            |p| dvec3(p.x - 150.0, y + p.y, 0.0),
            |_| false,
        ));
    }
    let seams = (1..3)
        .map(|lower| {
            sew(
                &pieces,
                lower as u64,
                Edge(lower - 1, dvec2(0.0, 0.0), dvec2(300.0, 0.0)),
                Edge(lower, dvec2(0.0, 300.0), dvec2(300.0, 300.0)),
            )
        })
        .collect();
    scene(pieces, Vec::new(), seams)
}

#[test]
fn a_seam_closes_while_it_carries_the_pieces_sewn_below_it() {
    // Pass: after 1 s every tie of the row of three squares is shorter than 0.5 mm.
    let scene = three_squares_in_a_row();
    let mut solver = normal(&scene);
    run_until(&mut solver, 1.0);
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
}

#[test]
fn pins_on_a_small_piece_carry_the_garment_sewn_to_it() {
    // Pass: a 300 by 40 mm band, with a 300 mm square sewn under it and its two top corners pinned
    // to places 150 mm aside and 150 mm up, has each corner within 2 mm of its place and every tie
    // shorter than 0.5 mm after 3 s.
    let band = rectangle(300.0, 40.0, 20.0);
    let panel = rectangle(300.0, 300.0, 20.0);
    let mut upper = piece(&band, |p| dvec3(p.x - 150.0, 900.0 + p.y, 0.0), |_| false);
    let moved = dvec3(150.0, 150.0, 0.0);
    let held = [dvec2(0.0, 40.0), dvec2(300.0, 40.0)].map(|at| {
        let vertex = nearest_vertex(&band, at);
        (vertex, upper.positions[vertex as usize] + moved)
    });
    upper.pins = held
        .map(|(vertex, place)| {
            let goal = PinGoal::Point(place);
            vertex_pin(&band, vertex, goal, DEFAULT_PIN_STRENGTH_N_M)
        })
        .to_vec();
    let lower = piece(&panel, |p| dvec3(p.x - 150.0, 600.0 + p.y, 0.0), |_| false);
    let pieces = vec![upper, lower];
    let seam = sew(
        &pieces,
        1,
        Edge(0, dvec2(0.0, 0.0), dvec2(300.0, 0.0)),
        Edge(1, dvec2(0.0, 300.0), dvec2(300.0, 300.0)),
    );
    let scene = scene(pieces, Vec::new(), vec![seam]);
    let mut solver = normal(&scene);
    run_until(&mut solver, 3.0);
    for (vertex, place) in held {
        let gap = solver.positions_mm()[0][vertex as usize].distance(place);
        assert!(gap < 2.0, "a pin is {gap} mm open");
    }
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
}

#[test]
fn a_seam_between_hanging_squares_closes_and_stays_closed() {
    // Pass: after 3 s every tie is shorter than 0.5 mm, and 2 s later the ties are still that
    // short.
    let scene = hanging_squares();
    let mut solver = normal(&scene);
    run_until(&mut solver, 3.0);
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
    run_until(&mut solver, 5.0);
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie opened to {widest} mm");
}

#[test]
fn sewn_squares_come_to_rest_over_the_cube() {
    // Pass: the run settles within 20 s with every tie shorter than 0.5 mm.
    let scene = squares_over_the_cube();
    let mut solver = normal(&scene);
    let settled = steps_to_settle(&mut solver, 20 * 240);
    assert!(settled.is_some(), "not settled after {} s", solver.time_s());
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
}

#[test]
fn two_flat_panels_close_into_a_tube_round_a_cone_with_gravity_on() {
    // Pass: after 5 steps the centre of mass is more than 1.5 mm lower (free fall gives 2.5 mm);
    // after 0.5 s every tie is shorter than 2 mm, and after 3 s shorter than 0.5 mm.
    let scene = panels_round_a_cone();
    let mut solver = normal(&scene);
    let start = mass_centre_mm(&solver).y;
    for _ in 0..5 {
        solver.step();
    }
    let fallen = start - mass_centre_mm(&solver).y;
    assert!(fallen > 1.5, "the panels fell {fallen} mm");
    for (time_s, limit_mm) in [(0.5, 2.0), (3.0, CLOSED_MM)] {
        run_until(&mut solver, time_s);
        let widest = widest_mm(&solver, &scene);
        assert!(
            widest < limit_mm,
            "a tie is {widest} mm long after {time_s} s"
        );
    }
}

#[test]
fn three_pieces_close_at_a_shared_corner() {
    // Pass: seams from a to b and from b to c end at one corner of b; after 3 s the three
    // corners, those of a and c starting 30 mm apart, lie within 0.5 mm of each other.
    let apart = 30.0 / std::f64::consts::SQRT_2;
    let mesh = rectangle(200.0, 200.0, 20.0);
    let level = |x: f64, z: f64| piece(&mesh, move |p| dvec3(p.x + x, 300.0, z - p.y), |_| false);
    let pieces = vec![
        level(-200.0 - apart, 0.0),
        level(0.0, 0.0),
        level(0.0, -200.0 - apart),
    ];
    let seams = vec![
        sew(
            &pieces,
            1,
            Edge(0, dvec2(200.0, 0.0), dvec2(200.0, 200.0)),
            Edge(1, dvec2(0.0, 0.0), dvec2(0.0, 200.0)),
        ),
        sew(
            &pieces,
            2,
            Edge(1, dvec2(0.0, 200.0), dvec2(200.0, 200.0)),
            Edge(2, dvec2(0.0, 0.0), dvec2(200.0, 0.0)),
        ),
    ];
    let corner = |index: usize, at: DVec2| {
        let found = pieces[index]
            .rest
            .iter()
            .position(|r| r.distance(at) < 1e-6);
        (index, found.expect("the mesh has its corners"))
    };
    let corners = [
        corner(0, dvec2(200.0, 200.0)),
        corner(1, dvec2(0.0, 200.0)),
        corner(2, dvec2(0.0, 0.0)),
    ];
    let mut solver = normal(&scene(pieces.clone(), Vec::new(), seams));
    run_until(&mut solver, 3.0);
    let positions = solver.positions_mm();
    let [a, b, c] = corners.map(|(index, vertex)| positions[index][vertex]);
    for (first, second) in [(a, b), (b, c), (a, c)] {
        let distance = first.distance(second);
        assert!(distance < CLOSED_MM, "two corners are {distance} mm apart");
    }
}
