// SPDX-License-Identifier: GPL-3.0-only
//! The floor: nothing simulated goes below height 0, whether or not the scene has solids.

use super::{horizontal_square_with, steps_to_settle};
use crate::settings::SolverSettings;

#[test]
fn a_piece_dropped_on_the_floor_rests_on_it() {
    // Pass: a 500 mm square level at y = 100 mm with no solids settles within 2400 steps (10 s)
    // with every vertex at a height between 1.5 and 2.5 mm (the 2 mm collision thickness).
    let (_, mut solver) = horizontal_square_with(SolverSettings::NORMAL, vec![], 500.0, 100.0);
    assert!(
        steps_to_settle(&mut solver, 2400).is_some(),
        "not settled in 2400 steps"
    );
    for p in &solver.positions_mm()[0] {
        assert!((1.5..=2.5).contains(&p.y), "vertex at y {} mm", p.y);
    }
}

#[test]
fn a_piece_starting_below_the_floor_rises_at_most_one_millimetre_a_step() {
    // Pass: a 500 mm square level at y = -20 mm with no solids: no vertex rises more than 1.05 mm
    // in any step before it settles (within 2400 steps), and every vertex is at least 1.5 mm high
    // once settled.
    let (_, mut solver) = horizontal_square_with(SolverSettings::NORMAL, vec![], 500.0, -20.0);
    let mut before = solver.positions_mm().remove(0);
    let mut settled = false;
    for _ in 0..2400 {
        solver.step();
        let now = solver.positions_mm().remove(0);
        for (a, b) in before.iter().zip(&now) {
            assert!(
                b.y - a.y <= 1.05,
                "a vertex rose {} mm in one step",
                b.y - a.y
            );
        }
        before = now;
        if solver.is_settled() {
            settled = true;
            break;
        }
    }
    assert!(settled, "not settled in 2400 steps");
    for p in &before {
        assert!(p.y >= 1.5, "vertex at y {} mm", p.y);
    }
}
