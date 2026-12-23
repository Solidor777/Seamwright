// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solver settings.

use super::{SimMode, SolverSettings};
use crate::solver::TIME_STEP_S;

#[test]
fn fitting_runs_newton_to_convergence_with_a_tight_conjugate_gradient_stop() {
    assert_eq!(
        SolverSettings::FITTING,
        SolverSettings {
            time_step_s: 1.0 / 240.0,
            max_newton_iterations: 40,
            cg_tolerance: 1e-6,
            cg_max_iterations: 400,
        }
    );
}

#[test]
fn normal_is_four_newton_solves_with_a_loose_conjugate_gradient_stop() {
    assert_eq!(
        SolverSettings::NORMAL,
        SolverSettings {
            time_step_s: TIME_STEP_S,
            max_newton_iterations: 4,
            cg_tolerance: 3e-2,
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

#[test]
fn each_mode_maps_to_its_settings() {
    assert_eq!(SimMode::Normal.settings(), SolverSettings::NORMAL);
    assert_eq!(SimMode::Fitting.settings(), SolverSettings::FITTING);
    assert_eq!(SimMode::Animation.settings(), SolverSettings::ANIMATION);
    assert_eq!(SimMode::default(), SimMode::Normal);
    assert_eq!(
        SimMode::ALL,
        [SimMode::Normal, SimMode::Fitting, SimMode::Animation]
    );
}

#[test]
fn animation_halves_the_time_step_of_fitting() {
    assert_eq!(
        SolverSettings::ANIMATION,
        SolverSettings {
            time_step_s: SolverSettings::FITTING.time_step_s / 2.0,
            ..SolverSettings::FITTING
        }
    );
}
