// SPDX-License-Identifier: GPL-3.0-only
// Scenes where cloth meets cloth.
//! Cloth over cloth: whether the pair search finds pairs where cloth lies near cloth and none where
//! it does not, the barrier holding one piece above another, the swept check cutting Newton moves
//! short and the steps that run on while it does, and the barrier stiffness next to a pin to cloth.

use glam::{dvec2, dvec3};
use seamwright_doc::ObjectId;

use super::{CLAMP_N_M, assert_clean_step, level_piece, piece, rectangle, scene_solver};
use crate::cloth_contact::ActivePair;
use crate::fabric::COTTON;
use crate::place::locate;
use crate::scene::nearest_vertex;
use crate::settings::SolverSettings;
use crate::solver::{CONTACT_MAX_NEWTON_ITERATIONS, Grab, PinGoal, SimPin, SimScene, Solver};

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
        },
        SolverSettings::NORMAL,
    );
    solver.step();
    assert!(solver.most_pairs() > 0);
}

#[test]
fn a_piece_resting_within_reach_of_another_is_held_above_it() {
    // Pass: after each of 60 Fitting steps, the upper piece's lowest vertex is at least 1 mm above
    // the lower piece's highest vertex, and after the last step it is at most 3 mm above it.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 11.5, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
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
    assert_eq!(solver.marked_pairs(), 0);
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
    // toward a point 10 mm below the lower piece, has no crossing and no Newton iteration without a
    // safe move after any of 20 Fitting steps, and the swept check cuts at least one Newton move.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 13.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    let mut solver = scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING);
    assert_eq!(solver.marked_pairs(), 0);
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
    // in each of its first two Fitting steps, and each of those steps runs to the contact limit of
    // 40 Newton iterations or ends on an iteration whose move the check does not allow at all.
    let lower = level_piece(300.0, 10.0, 0.0, 0.0, true);
    let mut upper = level_piece(100.0, 13.0, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    upper.pins = upper
        .positions
        .iter()
        .enumerate()
        .map(|(v, p)| SimPin {
            vertex: v as u32,
            goal: PinGoal::Point(dvec3(p.x, 0.0, p.z)),
            strength_n_m: CLAMP_N_M,
            target_strength_n_m: CLAMP_N_M,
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
            report.newton_iterations == CONTACT_MAX_NEWTON_ITERATIONS
                || solver.held_iterations() > held,
            "step {step} ended after {} Newton iterations, {} of them cut",
            report.newton_iterations,
            solver.cut_iterations() - cut
        );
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
        })
        .collect();
    solver.assemble(&x, &mut data);
    data.pairs
        .iter()
        .map(|active| {
            let count = active.pair.count.min(4);
            (active.pair.vertices[..count].to_vec(), active.stiffness)
        })
        .collect()
}

#[test]
fn a_pair_next_to_a_stiff_cloth_pin_gets_a_larger_stiffness_than_without_the_pin() {
    // Pass: a 40 mm square 1.5 mm above a 100 mm square, its vertex nearest its centre pinned to
    // the centre of the lower square at 100,000 N/m on both sides, gives every pair that holds the
    // pinned vertex a larger barrier stiffness than the same pair in the same scene with no pin,
    // and at least one such pair exists.
    let scene = |pinned: bool| {
        let lower = level_piece(100.0, 100.0, 0.0, 0.0, false);
        let mut upper = level_piece(40.0, 101.5, 0.0, 0.0, false);
        upper.piece = ObjectId::from_raw(2).unwrap();
        if pinned {
            let (corners, weights) = locate(&rectangle(100.0, 100.0, 20.0), dvec2(50.0, 50.0));
            upper.pins.push(SimPin {
                vertex: nearest_vertex(&rectangle(40.0, 40.0, 20.0), dvec2(20.0, 20.0)),
                goal: PinGoal::Cloth {
                    piece: 0,
                    corners,
                    weights,
                },
                strength_n_m: CLAMP_N_M,
                target_strength_n_m: CLAMP_N_M,
            });
        }
        scene_solver(vec![lower, upper], vec![], SolverSettings::NORMAL)
    };
    let mut with_pin = scene(true);
    let held = with_pin.pins.last().unwrap().vertex as u32;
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
