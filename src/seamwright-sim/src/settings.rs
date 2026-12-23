// SPDX-License-Identifier: GPL-3.0-only
//! The numerical settings of one solver run: the time step and the limits of the Newton and
//! conjugate gradient loops.
//!
//! Normal stops the conjugate gradient earlier, so a step costs less wall time; Fitting solves
//! closely enough for stiff pins between cloths; Animation is Fitting at half the time step.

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
    /// pin between cloths) and a conjugate gradient tolerance of 5e-3. More short solves bring a
    /// cloth that rests on contacts inside its edges and triangles to rest sooner than fewer long
    /// ones: over twelve start positions of a 10 mm mesh on a cube all settle within 1600 steps,
    /// where two iterations at 1e-2 leave some moving after 2400. Measured in a release build on a
    /// 637-vertex piece: a step takes about half the time of a step at a tolerance of 1e-4 and longer
    /// than the 1/240 s it simulates. At 3e-2 a spot pinned to its own piece and a square hung by
    /// one pin with a second pin across it do not come to rest.
    pub const NORMAL: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 4,
        cg_tolerance: 5e-3,
        cg_max_iterations: 400,
    };

    /// The settings of the drape-shape tests: at most 40 Newton iterations, a conjugate gradient
    /// tolerance of 1e-6 and at most 400 conjugate gradient iterations. A step stops as soon as it
    /// has converged, which takes 2 to 8 iterations in a mean step of the measured drapes. A limit
    /// of four ends a step early when an edge or a triangle gains or loses its contact with a
    /// solid, and the error keeps the hanging parts of a sheet on a cube swaying: at tolerances
    /// from 9e-7 to 1.1e-6 it is still moving after 4800 steps, and with 40 it settles within 1313.
    /// A 200 mm square in free fall with a pin of 100,000 N/m across it uses all 40 iterations in
    /// every step; in 200 steps it drifts 2.3 mm at a tolerance of 1e-4 and 1.8 mm at 1e-6.
    pub const FITTING: SolverSettings = SolverSettings {
        time_step_s: TIME_STEP_S,
        max_newton_iterations: 40,
        cg_tolerance: 1e-6,
        cg_max_iterations: 400,
    };

    /// Fitting at a time step of 1/480 s.
    pub const ANIMATION: SolverSettings = SolverSettings {
        time_step_s: 1.0 / 480.0,
        ..SolverSettings::FITTING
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
    /// The most stable, smallest time step, slowest: `SolverSettings::ANIMATION`.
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
