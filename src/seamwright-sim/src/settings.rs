// SPDX-License-Identifier: GPL-3.0-only
//! The numerical settings of one solver run: the time step and the limits of the Newton and
//! conjugate gradient loops.
//!
//! Normal trades accuracy for speed so a step costs no more wall time than the simulated time it
//! covers; Fitting keeps the values the drape scenes were tuned with.

use crate::solver::TIME_STEP_S;

/// The settings of one solver run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverSettings {
    /// The time step, seconds.
    pub time_step_s: f64,
    /// The most Newton iterations of one step.
    pub max_newton_iterations: usize,
    /// The conjugate gradient stops when the free-row residual norm is at most this times the
    /// free-row right-hand-side norm, dimensionless.
    pub cg_tolerance: f64,
    /// The most conjugate gradient iterations of one solve.
    pub cg_max_iterations: usize,
}

impl SolverSettings {
    /// The settings of real-time stepping.
    pub const NORMAL: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 4,
        cg_tolerance: 1e-4,
        cg_max_iterations: 400,
    };

    /// The settings every drape scene was tuned with: four Newton iterations, a conjugate
    /// gradient tolerance of 1e-4 and at most 400 conjugate gradient iterations.
    pub const FITTING: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 4,
        cg_tolerance: 1e-4,
        cg_max_iterations: 400,
    };
}

#[cfg(test)]
mod tests;
