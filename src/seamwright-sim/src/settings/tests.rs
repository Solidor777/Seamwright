// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solver settings.

use super::SolverSettings;
use crate::solver::TIME_STEP_S;

#[test]
fn fitting_keeps_the_values_the_drape_tests_were_tuned_with() {
    assert_eq!(
        SolverSettings::FITTING,
        SolverSettings {
            time_step_s: 1.0 / 240.0,
            max_newton_iterations: 4,
            cg_tolerance: 1e-4,
            cg_max_iterations: 400,
        }
    );
}

#[test]
fn normal_is_two_newton_solves_with_a_loose_conjugate_gradient_stop() {
    assert_eq!(
        SolverSettings::NORMAL,
        SolverSettings {
            time_step_s: TIME_STEP_S,
            max_newton_iterations: 2,
            cg_tolerance: 1e-2,
            cg_max_iterations: 400,
        }
    );
}

#[test]
fn animation_is_fitting_at_half_the_time_step() {
    assert_eq!(
        SolverSettings::ANIMATION,
        SolverSettings {
            time_step_s: 1.0 / 480.0,
            ..SolverSettings::FITTING
        }
    );
}
