// SPDX-License-Identifier: GPL-3.0-only
//! The numerical settings of one solver run: the time step and the limits of the Newton and
//! conjugate gradient loops.
//!
//! Normal stops the conjugate gradient earlier, so a step costs less wall time; Fitting solves
//! closely enough for stiff pins between cloths; Animation steps half as far in time as the other
//! two, with fewer Newton iterations and a looser conjugate gradient stop than Fitting.

use crate::solver::TIME_STEP_S;

/// The settings of one solver run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverSettings {
    /// The time step, seconds.
    pub time_step_s: f64,
    /// The most Newton iterations of one step. The solver runs up to 40 in a step of a scene that
    /// holds a pin between cloths, whatever this limit is.
    pub max_newton_iterations: usize,
    /// The conjugate gradient stops when the free-row residual norm is at most this times the
    /// free-row right-hand-side norm, dimensionless.
    pub cg_tolerance: f64,
    /// The most conjugate gradient iterations of one solve.
    pub cg_max_iterations: usize,
}

impl SolverSettings {
    /// The fastest settings: at most four Newton iterations per step (40 in a scene that holds a
    /// pin between cloths) and a conjugate gradient tolerance of 5e-3.
    pub const NORMAL: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 4,
        cg_tolerance: 5e-3,
        cg_max_iterations: 400,
    };

    /// The settings of the drape-shape tests: at most 40 Newton iterations, a conjugate gradient
    /// tolerance of 1e-6 and at most 400 conjugate gradient iterations. A step stops as soon as it
    /// has converged: a 500 mm square draped over a 200 mm cube takes 4.1 to 6.3 iterations in its
    /// mean step at tolerances from 9e-7 to 1.1e-6. A 200 mm square in free fall with a pin of
    /// 100,000 N/m across it uses all 40 iterations in every step; in 200 steps it drifts 2.3 mm at
    /// a tolerance of 1e-4 and 1.8 mm at 1e-6.
    pub const FITTING: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 40,
        cg_tolerance: 1e-6,
        cg_max_iterations: 400,
    };

    /// A time step of 1/480 s, at most 8 Newton iterations, a conjugate gradient tolerance of 1e-3
    /// and at most 400 conjugate gradient iterations. Fitting's 40 iterations and 1e-6 at this time
    /// step take about five times the conjugate gradient iterations while a square lands on a cube
    /// (1,542 a step against 296, at 14 mm particle distance), slide it the same distance down a
    /// slope and do not bring it to rest more often. They hold a square thrown down at 3 m/s
    /// better: 0.98 mm into the cube against 1.35 mm.
    pub const ANIMATION: SolverSettings = SolverSettings {
        time_step_s: 1.0 / 480.0,
        max_newton_iterations: 8,
        cg_tolerance: 1e-3,
        cg_max_iterations: 400,
    };
}

/// The solver mode the user picks for Simulate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimMode {
    /// The fastest: `SolverSettings::NORMAL`.
    #[default]
    Normal,
    /// More accurate stretch, slower: `SolverSettings::FITTING`.
    Fitting,
    /// The smallest time step: `SolverSettings::ANIMATION`.
    Animation,
}

impl SimMode {
    /// Every mode, in the order the interface lists them.
    pub const ALL: [SimMode; 3] = [SimMode::Normal, SimMode::Fitting, SimMode::Animation];

    /// The solver settings of this mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{SimMode, SolverSettings};
    ///
    /// assert_eq!(SimMode::Fitting.settings(), SolverSettings::FITTING);
    /// ```
    pub fn settings(self) -> SolverSettings {
        match self {
            SimMode::Normal => SolverSettings::NORMAL,
            SimMode::Fitting => SolverSettings::FITTING,
            SimMode::Animation => SolverSettings::ANIMATION,
        }
    }
}

#[cfg(test)]
mod tests;
