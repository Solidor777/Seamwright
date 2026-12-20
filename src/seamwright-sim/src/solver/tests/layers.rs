// SPDX-License-Identifier: GPL-3.0-only
// Scenes where cloth meets cloth.
//! Cloth over cloth: whether the pair search finds pairs where cloth lies near cloth, and none
//! where it does not.

use glam::dvec3;
use seamwright_doc::ObjectId;

use super::{piece, rectangle};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{SimScene, Solver};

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
