// SPDX-License-Identifier: GPL-3.0-only
//! Cloth over cloth: whether the pair search finds pairs where cloth lies near cloth and none where
//! it does not, the barrier holding one piece above another, the swept check cutting Newton moves
//! short and the steps that run on while it does, and the barrier stiffness next to a pin to cloth.

use glam::{DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;

use super::{
    CLAMP_N_M, assert_clean_step, cube_on_the_ground, level_piece, min_signed_distance,
    nearest_vertex, piece, rectangle, scene_solver, vertex_pin,
};
use crate::cloth_contact::ActivePair;
use crate::fabric::COTTON;
use crate::place::locate;
use crate::settings::SolverSettings;
use crate::solver::{Grab, PinGoal, SimScene, Solver};

#[test]
fn flat_cloth_at_the_finest_particle_distance_finds_no_pair_in_free_fall() {
    // Pass: one flat 200 mm square meshed at 5 mm (the smallest particle distance), placed 1 m up
    // and stepped 60 times in Normal, has no pair of elements within reach after any step.
    let mesh = rectangle(200.0, 200.0, 5.0);
    let mut solver = Solver::with_settings(
        SimScene {
            pieces: vec![piece(&mesh, |p| dvec3(p.x, 1000.0, -p.y), |_| false)],
            solids: vec![],
            fabric: COTTON,
            seams: Vec::new(),
        },
        SolverSettings::NORMAL,
    );
    for step in 0..60 {
        solver.step();
        assert_eq!(solver.most_pairs(), 0, "step {step}");
    }
}

#[test]
fn two_sheets_within_reach_find_pairs_in_their_first_step() {
    // Pass: two copies of the 200 mm square mesh at 5 mm, the second 1.5 mm above the first, give
    // more than zero pairs in the first step, so the search runs in a scene with cloth near cloth.
    let mesh = rectangle(200.0, 200.0, 5.0);
    let lower = piece(&mesh, |p| dvec3(p.x, 1000.0, -p.y), |_| false);
    let mut upper = piece(&mesh, |p| dvec3(p.x, 1001.5, -p.y), |_| false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = Solver::with_settings(
        SimScene {
            pieces: vec![lower, upper],
            solids: vec![],
            fabric: COTTON,
            seams: Vec::new(),
        },
        SolverSettings::NORMAL,
    );
    solver.step();
    assert!(solver.most_pairs() > 0);
}

#[test]
fn a_piece_resting_within_reach_of_another_is_held_above_it() {
    // Pass: the scan of the start positions leaves no pair out of contact; after each of 60 Fitting
    // steps, the upper piece's lowest vertex is at least 1 mm above
    // the lower piece's highest vertex, and after the last step it is at most 3 mm above it.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 11.5, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    assert_eq!(solver.marked_pairs(), 0);
    let mut gap_mm = f64::NAN;
    for step in 0..60 {
        solver.step();
        let positions = solver.positions_mm();
        let top = positions[0]
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let bottom = positions[1]
            .iter()
            .map(|p| p.y)
            .fold(f64::INFINITY, f64::min);
        gap_mm = bottom - top;
        assert!(gap_mm >= 1.0, "after step {step} the gap is {gap_mm} mm");
    }
    assert!(gap_mm <= 3.0, "after the last step the gap is {gap_mm} mm");
}

#[test]
fn a_piece_dropped_on_a_piece_on_the_floor_settles_on_it_in_fitting() {
    // Pass: no crossing and no Newton iteration without a safe move at any step; settles within
    // 2400 steps; then the upper piece's lowest vertex is at least 0.9 mm and its highest vertex at
    // most 5 mm above the lower piece's highest vertex.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, false);
    let mut upper = level_piece(200.0, 40.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    let mut settled_at = None;
    for step in 1..=2400 {
        solver.step();
        assert_clean_step(&solver);
        if solver.is_settled() {
            settled_at = Some(step);
            break;
        }
    }
    assert!(settled_at.is_some(), "not settled within 2400 steps");
    let positions = solver.positions_mm();
    let lower_highest_mm = positions[0]
        .iter()
        .map(|p| p.y)
        .fold(f64::NEG_INFINITY, f64::max);
    let upper_lowest_mm = positions[1]
        .iter()
        .map(|p| p.y)
        .fold(f64::INFINITY, f64::min);
    let upper_highest_mm = positions[1]
        .iter()
        .map(|p| p.y)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        upper_lowest_mm >= lower_highest_mm + 0.9,
        "{upper_lowest_mm} against {lower_highest_mm}"
    );
    assert!(
        upper_highest_mm <= lower_highest_mm + 5.0,
        "{upper_highest_mm} against {lower_highest_mm}"
    );
}

#[test]
fn a_grab_pulling_cloth_through_cloth_has_its_moves_cut_short() {
    // Pass: a 100 mm piece 3 mm above a clamped 300 mm piece, its vertex nearest the centre grabbed
    // toward the floor point below it, has no crossing and no Newton iteration without a
    // safe move after any of 20 Fitting steps, and the swept check cuts at least one Newton move.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 13.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    let start = solver.positions_mm();
    let centre = (0..start[1].len())
        .min_by(|&a, &b| {
            let (da, db) = (
                start[1][a].x.hypot(start[1][a].z),
                start[1][b].x.hypot(start[1][b].z),
            );
            da.total_cmp(&db)
        })
        .unwrap();
    solver.set_grab(Some(Grab {
        piece: 1,
        vertex: centre as u32,
        target: dvec3(start[1][centre].x, 0.0, start[1][centre].z),
    }));
    for _ in 0..20 {
        solver.step();
        assert_clean_step(&solver);
    }
    assert!(solver.cut_iterations() > 0, "no Newton move was cut");
}

#[test]
fn a_step_pressing_cloth_through_cloth_runs_on_while_its_moves_are_cut_short() {
    // Pass: a 100 mm piece 3 mm above a clamped 300 mm piece, every vertex of it pinned at
    // 100,000 N/m to the floor point below it, has at least one Newton move cut by the swept check
    // in each of its first two Fitting steps, and each of those steps runs to the Fitting limit of
    // 40 Newton iterations or ends on an iteration whose move the check does not allow at all.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 13.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mesh = rectangle(100.0, 100.0, 20.0);
    upper.pins = upper
        .positions
        .iter()
        .enumerate()
        .map(|(v, p)| {
            let goal = PinGoal::Point(dvec3(p.x, 0.0, p.z));
            let mut pin = vertex_pin(&mesh, v as u32, goal, CLAMP_N_M);
            // The pull of a clamp pin stretched over the 11 mm down to the floor's thickness, so
            // the pin is closed and presses at full strength from the first step.
            pin.pull_n = CLAMP_N_M * 0.011;
            pin
        })
        .collect();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    for step in 1..=2 {
        let (cut, held) = (solver.cut_iterations(), solver.held_iterations());
        let report = solver.step();
        assert!(
            solver.cut_iterations() > cut,
            "no Newton move of step {step} was cut"
        );
        assert!(
            report.newton_iterations == SolverSettings::FITTING.max_newton_iterations
                || solver.held_iterations() > held,
            "step {step} ended after {} Newton iterations, {} of them cut",
            report.newton_iterations,
            solver.cut_iterations() - cut
        );
    }
}

#[test]
fn a_grab_far_outside_the_scene_keeps_positions_finite() {
    // Pass: a 100 mm piece 3 mm above a 300 mm piece, its first vertex grabbed toward a point
    // 100 m to the side of the scene and 100 m up, has only finite positions after each of 60
    // Normal steps.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, false);
    let mut upper = level_piece(100.0, 13.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::NORMAL);
    solver.set_grab(Some(Grab {
        piece: 1,
        vertex: 0,
        target: dvec3(100_000.0, 100_000.0, 0.0),
    }));
    for step in 0..60 {
        solver.step();
        let finite = solver
            .positions_mm()
            .iter()
            .flatten()
            .all(|p| p.is_finite());
        assert!(finite, "a position is not finite after step {step}");
    }
}

/// The vertices of each pair the search finds at the solver's positions, with the barrier
/// stiffness the assembly works out for it at those positions (newtons per metre), in the
/// search's order.
fn pair_stiffnesses(solver: &mut Solver) -> Vec<(Vec<u32>, f64)> {
    let x = solver.x.clone();
    let mut data = solver.step_data();
    data.pairs = solver
        .contact
        .find_pairs(&x)
        .into_iter()
        .map(|pair| ActivePair {
            pair,
            stiffness: 0.0,
            friction: None,
        })
        .collect();
    solver.assemble(&x, &mut data);
    data.pairs
        .iter()
        .map(|active| {
            let count = active.pair.count;
            (active.pair.vertices[..count].to_vec(), active.stiffness)
        })
        .collect()
}

#[test]
fn a_pair_next_to_a_stiff_cloth_pin_gets_a_larger_stiffness_than_without_the_pin() {
    // Pass: a 40 mm square 1.5 mm above a 100 mm square, its vertex nearest its centre pinned to
    // the centre of the lower square at 100,000 N/m, gives every pair that holds the
    // pinned vertex a larger barrier stiffness than the same pair in the same scene with no pin,
    // and at least one such pair exists.
    let scene = |pinned: bool| {
        let lower = level_piece(100.0, 100.0, 0.0, 0.0, false);
        let mut upper = level_piece(40.0, 101.5, 0.0, 0.0, false);
        upper.piece = ObjectId::from_raw(2).unwrap();
        if pinned {
            let (corners, weights) = locate(&rectangle(100.0, 100.0, 20.0), dvec2(50.0, 50.0));
            let mesh = rectangle(40.0, 40.0, 20.0);
            let goal = PinGoal::Cloth {
                piece: 0,
                corners,
                weights,
            };
            let middle = nearest_vertex(&mesh, dvec2(20.0, 20.0));
            upper.pins.push(vertex_pin(&mesh, middle, goal, CLAMP_N_M));
        }
        scene_solver(vec![lower, upper], vec![], SolverSettings::NORMAL)
    };
    let mut with_pin = scene(true);
    let middle = nearest_vertex(&rectangle(40.0, 40.0, 20.0), dvec2(20.0, 20.0));
    let held = with_pin.ranges[1].start as u32 + middle;
    let pinned = pair_stiffnesses(&mut with_pin);
    let unpinned = pair_stiffnesses(&mut scene(false));
    assert_eq!(
        pinned.iter().map(|(v, _)| v).collect::<Vec<_>>(),
        unpinned.iter().map(|(v, _)| v).collect::<Vec<_>>(),
        "the two scenes find different pairs"
    );
    let mut compared = 0;
    for ((vertices, with), (_, without)) in pinned.iter().zip(&unpinned) {
        if vertices.contains(&held) {
            compared += 1;
            assert!(
                with > without,
                "pair {vertices:?}: {with} N/m with the pin, {without} N/m without"
            );
        }
    }
    assert!(compared > 0, "no pair holds the pinned vertex");
}

/// Steps `solver` until it reports settled, at most `limit` steps, asserting after each step that
/// it is clean. Gives the step count at which it settled and the most pairs of cloth elements any
/// step found.
fn clean_steps_to_settle(solver: &mut Solver, limit: usize) -> (Option<usize>, usize) {
    let mut most_pairs = 0;
    for step in 1..=limit {
        solver.step();
        assert_clean_step(solver);
        most_pairs = most_pairs.max(solver.most_pairs());
        if solver.is_settled() {
            return (Some(step), most_pairs);
        }
    }
    (None, most_pairs)
}

/// The distance, seen from above, from `p` to the outline that `edges` (vertex pairs of
/// `positions`) make, millimetres, positive inside the outline and negative outside it.
fn depth_inside(p: DVec3, positions: &[DVec3], edges: &[(u32, u32)]) -> f64 {
    let q = dvec2(p.x, p.z);
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for &(i, j) in edges {
        let (a, b) = (positions[i as usize], positions[j as usize]);
        let (a, b) = (dvec2(a.x, a.z), dvec2(b.x, b.z));
        let along = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        nearest = nearest.min(q.distance(a + (b - a) * along));
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    if inside { nearest } else { -nearest }
}

#[test]
fn a_stack_of_five_pieces_keeps_its_order() {
    // Pass: no crossing and no iteration without a safe move at any step; settles within 3600
    // Fitting steps; then each vertex of a piece that lies over the piece below it (more than 20 mm
    // inside that piece's edges, seen from above) is at least 0.9 mm above the vertex of that piece
    // nearest to it seen from above.
    let pieces: Vec<_> = (0u32..5)
        .map(|k| {
            let at = f64::from(k);
            let mut piece = level_piece(200.0, 10.0 + 20.0 * at, 7.0 * at, 5.0 * at, false);
            piece.piece = ObjectId::from_raw(u64::from(k) + 1).unwrap();
            piece
        })
        .collect();
    // The pieces share one mesh, so the edges of one triangle only are the outline of each.
    let mut edges: Vec<(u32, u32)> = pieces[0]
        .triangles
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    edges.sort_unstable();
    let outline: Vec<(u32, u32)> = edges
        .chunk_by(|a, b| a == b)
        .filter(|same| same.len() == 1)
        .map(|same| same[0])
        .collect();
    let mut solver = scene_solver(pieces, vec![], SolverSettings::FITTING);
    let (settled, _) = clean_steps_to_settle(&mut solver, 3600);
    assert!(settled.is_some(), "not settled within 3600 steps");
    let positions = solver.positions_mm();
    for k in 1..5 {
        let below = &positions[k - 1];
        let mut over = 0;
        for (i, &p) in positions[k].iter().enumerate() {
            if depth_inside(p, below, &outline) <= 20.0 {
                continue;
            }
            over += 1;
            let seen = |q: &DVec3| (q.x - p.x).hypot(q.z - p.z);
            let nearest = below
                .iter()
                .min_by(|a, b| seen(a).total_cmp(&seen(b)))
                .unwrap();
            let above_mm = p.y - nearest.y;
            assert!(
                above_mm >= 0.9,
                "piece {k} vertex {i} is {above_mm} mm above piece {}",
                k - 1
            );
        }
        assert!(over > 0, "no vertex of piece {k} lies over the piece below");
    }
}

/// A solver stepping with `settings` over a free 600 mm square 300 mm up whose centre is over the
/// top corner of the cube on the ground at x = 100 mm, z = 100 mm.
fn sheet_over_a_cube_corner(settings: SolverSettings) -> Solver {
    let sheet = level_piece(600.0, 300.0, 100.0, 100.0, false);
    scene_solver(vec![sheet], vec![cube_on_the_ground()], settings)
}

/// Asserts that the sheet over the cube corner, stepped with `settings`, folds onto itself
/// cleanly, settles and stays out of the cube.
fn assert_sheet_folds_over_a_cube_corner(settings: SolverSettings) {
    let mut solver = sheet_over_a_cube_corner(settings);
    let (settled, most_pairs) = clean_steps_to_settle(&mut solver, 4800);
    assert!(
        most_pairs > 0,
        "no step brought cloth near cloth, so the scene does not test contact"
    );
    assert!(settled.is_some(), "not settled in 4800 steps");
    let positions = solver.positions_mm();
    assert!(min_signed_distance(&cube_on_the_ground(), &positions[0]) >= -0.5);
}

#[test]
fn a_sheet_over_a_cube_corner_folds_without_crossing_in_fitting() {
    // Pass: no crossing and no iteration without a safe move at any step; some step finds cloth
    // pairs; settles within 4800 steps; no vertex ends more than 0.5 mm inside the cube.
    assert_sheet_folds_over_a_cube_corner(SolverSettings::FITTING);
}

#[test]
fn a_sheet_over_a_cube_corner_folds_without_crossing_in_normal() {
    // Pass: no crossing and no iteration without a safe move at any step; some step finds cloth
    // pairs; settles within 4800 steps; no vertex ends more than 0.5 mm inside the cube.
    assert_sheet_folds_over_a_cube_corner(SolverSettings::NORMAL);
}

#[test]
fn two_layers_dropped_on_a_cube_settle_without_crossing() {
    // Pass: no crossing and no iteration without a safe move at any step; settles within 4800
    // Fitting steps; no vertex more than 0.5 mm inside the cube.
    let lower = level_piece(500.0, 260.0, 0.0, 0.0, false);
    let mut upper = level_piece(500.0, 290.0, 20.0, 10.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(
        vec![lower, upper],
        vec![cube_on_the_ground()],
        SolverSettings::FITTING,
    );
    let (settled, _) = clean_steps_to_settle(&mut solver, 4800);
    assert!(settled.is_some(), "not settled within 4800 steps");
    let cube = cube_on_the_ground();
    for positions in solver.positions_mm() {
        assert!(min_signed_distance(&cube, &positions) >= -0.5);
    }
}

#[test]
fn changing_the_mode_while_cloth_lies_on_cloth_keeps_it_apart() {
    // Pass: no crossing and no iteration without a safe move in 240 Fitting steps, then 240 Normal
    // steps, then 240 Fitting steps of a piece resting on another.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, false);
    let mut upper = level_piece(200.0, 40.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    for settings in [
        SolverSettings::FITTING,
        SolverSettings::NORMAL,
        SolverSettings::FITTING,
    ] {
        solver.set_settings(settings);
        for _ in 0..240 {
            solver.step();
            assert_clean_step(&solver);
        }
    }
}
