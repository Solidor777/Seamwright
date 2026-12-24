// SPDX-License-Identifier: GPL-3.0-only
//! The solver asks its linear solver for every Newton step's solve.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::DVec3;

use super::{horizontal_square_scene, horizontal_square_with};
use crate::linear::PcgReport;
use crate::settings::SolverSettings;
use crate::solver::{LinearSolver, ProcessorCg, SolveRequest, Solver};

/// Counts the solves it is asked for and hands each to `ProcessorCg`.
struct Counting(Arc<AtomicUsize>);

impl LinearSolver for Counting {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        self.0.fetch_add(1, Ordering::Relaxed);
        ProcessorCg.solve(request, x)
    }
}

#[test]
fn every_solve_of_a_step_goes_through_the_linear_solver() {
    let (_, mut plain) = horizontal_square_with(SolverSettings::NORMAL, vec![], 200.0, 5.0);
    let (_, scene) = horizontal_square_scene(vec![], 200.0, 5.0);
    let count = Arc::new(AtomicUsize::new(0));
    let linear = Box::new(Counting(Arc::clone(&count)));
    let mut counted = Solver::with_linear(scene, SolverSettings::NORMAL, linear);

    let mut newton = 0;
    for _ in 0..5 {
        plain.step();
        newton += counted.step().newton_iterations;
    }
    assert_eq!(count.load(Ordering::Relaxed), newton);
    assert_eq!(plain.positions_mm(), counted.positions_mm());
}
