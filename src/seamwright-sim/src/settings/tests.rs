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
fn normal_does_no_more_work_per_step_than_fitting() {
    let (normal, fitting) = (SolverSettings::NORMAL, SolverSettings::FITTING);
    assert_eq!(normal.time_step_s, TIME_STEP_S);
    assert!(normal.max_newton_iterations <= fitting.max_newton_iterations);
    assert!(normal.cg_tolerance >= fitting.cg_tolerance);
    assert_eq!(normal.cg_max_iterations, 400);
}
