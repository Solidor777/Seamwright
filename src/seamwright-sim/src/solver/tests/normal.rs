// SPDX-License-Identifier: GPL-3.0-only
//! Drapes in the Normal settings settle and keep the cloth out of the solid.

use glam::dvec3;
use seamwright_geom::{Solid, SolidShape};

use super::{
    cube_on_the_ground, horizontal_square_with, min_signed_distance,
    min_signed_distance_in_triangles, piece, rectangle, steps_to_settle,
};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{SimScene, Solver};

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

#[test]
fn normal_drape_of_a_10_mm_mesh_over_the_cube_settles_outside_the_solid() {
    // Pass: a 500 mm square meshed at 10 mm, dropped from 100 mm above the cube with its centre
    // 3 mm off the cube's axis, settles within 1800 steps (7.5 s) and every sampled point of every
    // triangle has signed distance >= 0 mm. Measured: settled at step 1267; with two Newton
    // iterations and a conjugate gradient tolerance of 1e-2 the same drape settles at step 2025.
    let cube = cube_on_the_ground();
    let mesh = rectangle(500.0, 500.0, 10.0);
    let square = piece(
        &mesh,
        |p| dvec3(p.x - 247.0, 300.0, -(p.y - 250.0)),
        |_| false,
    );
    let mut solver = Solver::with_settings(
        SimScene {
            pieces: vec![square],
            solids: vec![cube],
            fabric: COTTON,
            seams: Vec::new(),
        },
        SolverSettings::NORMAL,
    );
    let steps = steps_to_settle(&mut solver, 1800);
    assert!(steps.is_some(), "not settled in 1800 steps");
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance_in_triangles(&cube, now, &mesh.triangles, 8);
    assert!(min >= 0.0, "a triangle point is {min} mm inside the cube");
}
