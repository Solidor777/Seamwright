// SPDX-License-Identifier: GPL-3.0-only
//! Drapes in the Normal settings settle and keep the cloth out of the solid.

use glam::dvec3;
use seamwright_geom::{Solid, SolidShape};

use super::{cube_on_the_ground, horizontal_square_with, min_signed_distance, steps_to_settle};
use crate::settings::SolverSettings;

#[test]
fn normal_drape_over_the_cube_settles_outside_the_solid() {
    // Pass: settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm.
    let cube = cube_on_the_ground();
    let (_, mut solver) = horizontal_square_with(SolverSettings::NORMAL, vec![cube], 500.0, 300.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let min = min_signed_distance(&cube, &solver.positions_mm()[0]);
    assert!(min >= -0.5, "deepest vertex is {min} mm inside");
}

#[test]
fn normal_drape_over_the_sphere_settles_outside_the_solid() {
    // Pass: settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm.
    let ball = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        dvec3(0.0, 150.0, 0.0),
        dvec3(0.0, 0.0, 0.0),
        1.0,
    )
    .unwrap();
    let (_, mut solver) = horizontal_square_with(SolverSettings::NORMAL, vec![ball], 500.0, 400.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let min = min_signed_distance(&ball, &solver.positions_mm()[0]);
    assert!(min >= -0.5, "deepest vertex is {min} mm inside");
}
