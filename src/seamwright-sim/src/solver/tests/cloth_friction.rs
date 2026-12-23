// SPDX-License-Identifier: GPL-3.0-only
//! Cloth resting on cloth on a slope.

use glam::{DVec2, DVec3, dvec3};

use super::{CLAMP_N_M, assert_clean_step, piece, rectangle, scene_solver, with_strength};
use crate::settings::SolverSettings;
use crate::solver::Solver;

/// The steps each scene runs: half a second in the Fitting mode.
const STEPS: usize = 120;

/// The unit vector down a slope of `angle_deg` degrees about the x axis.
fn down_slope(angle_deg: f64) -> DVec3 {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    dvec3(0.0, -sin, cos)
}

/// A free 100 mm square lying 1.8 mm over a 400 mm square that is clamped at every vertex, both
/// tilted `angle_deg` degrees about the x axis, with the upper square 100 mm up the slope.
fn on_a_slope(angle_deg: f64) -> Solver {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    // Pattern (x, y) of a square of side `side` in millimetres, moved `up` the slope and `off` it.
    let place = move |side: f64, up: f64, off: f64| {
        move |p: DVec2| {
            let (u, v) = (p.x - side / 2.0, p.y - side / 2.0 + up);
            dvec3(u, 500.0 + v * sin + off * cos, -v * cos + off * sin)
        }
    };
    let lower = piece(
        &rectangle(400.0, 400.0, 20.0),
        place(400.0, 0.0, 0.0),
        |_| true,
    );
    let upper = piece(
        &rectangle(100.0, 100.0, 20.0),
        place(100.0, 100.0, 1.8),
        |_| false,
    );
    scene_solver(
        vec![with_strength(lower, CLAMP_N_M), upper],
        vec![],
        SolverSettings::FITTING,
    )
}

/// The distance the upper square's centroid moves down the slope over `STEPS` steps,
/// millimetres. Each step is checked for crossings and for an iteration with no safe move.
fn slide_mm(angle_deg: f64) -> f64 {
    let centroid = |solver: &Solver| {
        let upper = &solver.positions_mm()[1];
        upper.iter().sum::<DVec3>() / upper.len() as f64
    };
    let mut solver = on_a_slope(angle_deg);
    let start = centroid(&solver);
    for _ in 0..STEPS {
        solver.step();
        assert_clean_step(&solver);
    }
    (centroid(&solver) - start).dot(down_slope(angle_deg))
}

#[test]
fn cloth_on_cloth_holds_on_a_slope_below_the_friction_angle() {
    // Pass: on a 15 degree slope (below the 22.3 degree friction angle of a coefficient of 0.41),
    // the upper piece's centroid moves less than 5 mm along the slope in 120 Fitting steps, with no
    // crossing and no iteration without a safe move.
    let slide = slide_mm(15.0);
    assert!(slide.abs() < 5.0, "the upper piece slid {slide} mm");
}

#[test]
fn cloth_on_cloth_slides_on_a_slope_above_the_friction_angle() {
    // Pass: on a 35 degree slope, the upper piece's centroid moves more than 50 mm down the slope
    // in 120 Fitting steps, with no crossing and no iteration without a safe move.
    let slide = slide_mm(35.0);
    assert!(slide > 50.0, "the upper piece slid {slide} mm");
}
