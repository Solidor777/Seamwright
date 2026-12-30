// SPDX-License-Identifier: GPL-3.0-only
//! Seams as ties between the edges of pieces.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_geom::{Solid, SolidShape};

use super::{cube_on_the_ground, piece, rectangle, steps_to_settle};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{SimPiece, SimScene, SimSeam, SimTie, Solver, TieEnd};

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
        sewn: false,
        pulls_n: Vec::new(),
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

/// Whether the sewing of every seam is over.
fn all_sewn(solver: &Solver) -> bool {
    solver.seam_runs().iter().all(|run| run.sewn)
}

/// Steps `solver` until it has covered `time_s` seconds of the run.
fn run_until(solver: &mut Solver, time_s: f64) {
    while solver.time_s() < time_s {
        solver.step();
    }
}

/// Two 300 mm squares in one upright plane, 100 mm apart, the upper pinned at its two top corners
/// and its bottom edge sewn to the top edge of the lower.
fn hanging_squares() -> SimScene {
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

/// Two 300 mm panels on both sides of a post 800 mm round, which they cannot close about.
fn belt() -> SimScene {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let front = piece(&mesh, |p| dvec3(p.x - 150.0, 400.0 + p.y, 120.0), |_| false);
    let back = piece(
        &mesh,
        |p| dvec3(150.0 - p.x, 400.0 + p.y, -120.0),
        |_| false,
    );
    let pieces = vec![front, back];
    let seams = side_seams(&pieces, 300.0, 300.0);
    let shape = SolidShape::Cuboid {
        width: 200.0,
        height: 1000.0,
        depth: 200.0,
    };
    let post = Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    scene(pieces, vec![post], seams)
}

#[test]
fn a_seam_between_hanging_squares_closes_and_stays_closed() {
    // Pass: after 3 s every tie is shorter than 0.5 mm and the seam is sewn, and 2 s later the
    // ties are still that short.
    let scene = hanging_squares();
    let mut solver = normal(&scene);
    run_until(&mut solver, 3.0);
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
    assert!(all_sewn(&solver));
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
fn two_flat_panels_close_into_a_tube_round_a_cone() {
    // Pass: within 3 s the seams are sewn and every tie is shorter than 0.5 mm.
    let scene = panels_round_a_cone();
    let mut solver = normal(&scene);
    while solver.time_s() < 3.0 && !(all_sewn(&solver) && widest_mm(&solver, &scene) < CLOSED_MM) {
        solver.step();
    }
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
    assert!(all_sewn(&solver));
}

#[test]
fn a_belt_too_short_for_its_post_gets_its_gravity_back() {
    // Pass: within 3 s the seams are sewn while a tie is still longer than 50 mm.
    let scene = belt();
    let mut solver = normal(&scene);
    while solver.time_s() < 3.0 && !all_sewn(&solver) {
        solver.step();
    }
    assert!(all_sewn(&solver));
    let widest = widest_mm(&solver, &scene);
    assert!(widest > 50.0, "the widest tie is {widest} mm long");
}

/// Two level 300 mm squares 800 mm above the floor, 100 mm apart, each clamped along its outer
/// edge, their facing edges sewn: the seam cannot close.
fn squares_held_apart() -> SimScene {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let left = piece(
        &mesh,
        |p| dvec3(p.x - 350.0, 800.0, 150.0 - p.y),
        |p| p.x < 0.001,
    );
    let right = piece(
        &mesh,
        |p| dvec3(p.x + 50.0, 800.0, 150.0 - p.y),
        |p| p.x > 299.999,
    );
    let pieces = vec![left, right];
    let seam = sew(
        &pieces,
        1,
        Edge(0, dvec2(300.0, 0.0), dvec2(300.0, 300.0)),
        Edge(1, dvec2(0.0, 0.0), dvec2(0.0, 300.0)),
    );
    scene(pieces, Vec::new(), vec![seam])
}

#[test]
fn a_seam_that_cannot_close_lets_its_cloth_fall() {
    // Pass: within 3 s the seam is sewn while a tie is still longer than 50 mm. The run is then
    // not at rest, and 0.25 s later the lowest vertex is more than 10 mm lower.
    let scene = squares_held_apart();
    let mut solver = normal(&scene);
    while solver.time_s() < 3.0 && !all_sewn(&solver) {
        solver.step();
    }
    assert!(all_sewn(&solver));
    let widest = widest_mm(&solver, &scene);
    assert!(widest > 50.0, "the widest tie is {widest} mm long");
    assert!(!solver.is_settled(), "at rest as gravity returns");
    let lowest_mm = |solver: &Solver| {
        let positions = solver.positions_mm();
        let heights = positions.iter().flatten().map(|p| p.y);
        heights.fold(f64::INFINITY, f64::min)
    };
    let (before, time_s) = (lowest_mm(&solver), solver.time_s());
    run_until(&mut solver, time_s + 0.25);
    let fallen = before - lowest_mm(&solver);
    assert!(fallen > 10.0, "the cloth fell {fallen} mm");
}

#[test]
fn a_seam_that_was_sewn_starts_with_gravity() {
    // Pass: a run that starts from the belt's finished run keeps each open tie's pull within 5
    // percent through its first step. Taken off the post, which holds the cloth by friction, it
    // drops the middle of its bottom edge in that step as far as the same cloth with no seam does.
    let mut scene = belt();
    let mut finished = normal(&scene);
    while finished.time_s() < 3.0 && !all_sewn(&finished) {
        finished.step();
    }
    assert!(all_sewn(&finished));
    for (piece, positions) in scene.pieces.iter_mut().zip(finished.positions_mm()) {
        piece.positions = positions;
    }
    let runs = finished.seam_runs();
    for (seam, run) in scene.seams.iter_mut().zip(&runs) {
        (seam.sewn, seam.pulls_n) = (run.sewn, run.pulls_n.clone());
    }

    let mut resumed = normal(&scene);
    let lengths_mm = tie_lengths_mm(&resumed, &scene);
    resumed.step();
    let given = runs.iter().flat_map(|run| &run.pulls_n);
    let after = resumed.seam_runs();
    let after = after.iter().flat_map(|run| &run.pulls_n);
    let mut open = 0;
    for ((&given, &after), length_mm) in given.zip(after).zip(lengths_mm) {
        if length_mm > 50.0 {
            open += 1;
            assert!(given > 0.0, "an open tie was given no pull");
            assert!(
                (after - given).abs() < 0.05 * given,
                "{given} N became {after} N"
            );
        }
    }
    assert!(open > 0, "no tie was left open");

    scene.solids.clear();
    let bare = SimScene {
        seams: Vec::new(),
        ..scene.clone()
    };
    let fall_mm = |scene: &SimScene| {
        let edge_y = |solver: &Solver| -> f64 {
            let positions = solver.positions_mm();
            let ys: Vec<f64> = (scene.pieces[0].rest.iter().zip(&positions[0]))
                .filter(|(r, _)| r.y < 1e-6 && (100.0..=200.0).contains(&r.x))
                .map(|(_, p)| p.y)
                .collect();
            ys.iter().sum::<f64>() / ys.len() as f64
        };
        let mut solver = normal(scene);
        let before = edge_y(&solver);
        solver.step();
        before - edge_y(&solver)
    };
    let (with_seam, without) = (fall_mm(&scene), fall_mm(&bare));
    // Gravity alone moves cloth at rest 0.17 mm in one step of 1/240 s.
    assert!(without > 0.1, "the edge fell {without} mm with no seam");
    assert!(
        (with_seam - without).abs() < 0.05 * without,
        "the edge fell {with_seam} mm, and {without} mm with no seam"
    );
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
