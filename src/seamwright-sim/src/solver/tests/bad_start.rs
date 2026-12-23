// SPDX-License-Identifier: GPL-3.0-only
//! Runs that start with cloth crossing cloth.

use glam::dvec3;
use seamwright_doc::ObjectId;

use super::{level_piece, mean_y, piece, rectangle, scene_solver};
use crate::settings::SolverSettings;
use crate::solver::Solver;

/// The steps each run takes: 2 s of simulated time at 1/240 s.
const STEPS: usize = 480;

/// How far the mean height of each piece drops in a run that is not frozen, millimetres. Every
/// piece starts at least 95 mm above the floor.
const FALL_MM: f64 = 50.0;

/// Asserts that `solver` marked pairs when it was built, runs it `STEPS` steps and asserts that
/// every position is finite, that no Newton iteration found no safe move and that each piece fell.
fn assert_runs_on(mut solver: Solver) {
    assert!(solver.marked_pairs() > 0);
    let start = solver.positions_mm();
    for _ in 0..STEPS {
        solver.step();
    }
    assert_eq!(
        solver.held_iterations(),
        0,
        "a Newton iteration found no safe move"
    );
    for (before, after) in start.iter().zip(solver.positions_mm()) {
        let fallen_mm = mean_y(before) - mean_y(&after);
        assert!(fallen_mm >= FALL_MM, "a piece fell only {fallen_mm} mm");
    }
    assert!(
        solver
            .positions_mm()
            .iter()
            .flatten()
            .all(|p| p.is_finite()),
        "a position is not finite"
    );
}

#[test]
fn two_pieces_overlapping_in_one_plane_run_on() {
    // Pass: the solver marks pairs; 480 steps end with every position finite, no Newton iteration
    // without a safe move and each piece's mean height at least 50 mm lower.
    let first = level_piece(300.0, 100.0, 0.0, 0.0, false);
    let mut second = level_piece(300.0, 100.0, 100.0, 0.0, false);
    second.piece = ObjectId::from_raw(2).unwrap();
    assert_runs_on(scene_solver(
        vec![first, second],
        vec![],
        SolverSettings::NORMAL,
    ));
}

#[test]
fn a_sheet_folded_through_itself_runs_on() {
    // Pass: the solver marks pairs; 480 steps end with every position finite, no Newton iteration
    // without a safe move and the strip's mean height at least 50 mm lower.
    let strip = piece(
        &rectangle(400.0, 100.0, 20.0),
        |p| {
            if p.x <= 200.0 {
                dvec3(p.x, 100.0, -p.y)
            } else {
                dvec3(400.0 - p.x, 95.0 + 0.1 * (p.x - 200.0), -p.y)
            }
        },
        |_| false,
    );
    assert_runs_on(scene_solver(vec![strip], vec![], SolverSettings::FITTING));
}
