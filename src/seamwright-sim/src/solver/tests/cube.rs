// SPDX-License-Identifier: GPL-3.0-only
//! A square of fabric dropped over a cube on the ground comes to rest draped over it.

use glam::dvec3;

use super::{
    cube_on_the_ground, horizontal_square_over, horizontal_square_with, min_signed_distance,
    steps_to_settle,
};
use crate::settings::SolverSettings;

/// The farthest a vertex over the cube's top face may lie from the resting height, millimetres.
/// The folds at the cube's corners lift the cloth near the edges of the top face by an amount that
/// changes with the way it lands: over five drop heights from 298 to 302 mm at three solver
/// accuracies the highest vertex lies 6 to 10.2 mm above the resting height.
const TOP_BAND_MM: f64 = 12.0;

#[test]
fn square_drapes_over_a_cube_and_settles() {
    // Pass: settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm; every
    // vertex with |x| <= 80 mm and |z| <= 80 mm has y within `TOP_BAND_MM` of 202 mm (top face plus
    // the 2 mm collision thickness).
    let cube = cube_on_the_ground();
    let (_, mut solver) = horizontal_square_over(vec![cube], 500.0, 300.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance(&cube, now);
    assert!(min >= -0.5, "deepest vertex is {min} mm inside");
    let top: Vec<_> = now
        .iter()
        .filter(|p| p.x.abs() <= 80.0 && p.z.abs() <= 80.0)
        .collect();
    assert!(!top.is_empty(), "no vertex over the top face");
    for p in top {
        assert!(
            (p.y - 202.0).abs() <= TOP_BAND_MM,
            "top vertex y {} mm",
            p.y
        );
    }
}

#[test]
fn a_piece_starting_inside_a_cube_is_pushed_out_without_exploding() {
    // Pass: every position finite after every step; after 480 steps (2 s) every vertex has signed
    // distance >= -0.5 mm and lies within 1000 mm of the cube centre.
    let cube = cube_on_the_ground();
    let (_, mut solver) = horizontal_square_over(vec![cube], 300.0, 120.0);
    for step in 0..480 {
        solver.step();
        assert!(
            solver
                .positions_mm()
                .iter()
                .flatten()
                .all(|p| p.is_finite()),
            "non-finite position after step {step}"
        );
    }
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance(&cube, now);
    assert!(min >= -0.5, "deepest vertex is {min} mm inside");
    let centre = dvec3(0.0, 100.0, 0.0);
    let far = now.iter().map(|p| p.distance(centre)).fold(0.0, f64::max);
    assert!(
        far <= 1000.0,
        "farthest vertex {far} mm from the cube centre"
    );
}

#[test]
fn the_fitting_and_animation_modes_drape_the_square_over_the_cube() {
    // Pass: under Fitting settled within 2400 steps and under Animation within 4800 steps (the
    // same 10 s); each meets the depth and top-face checks of the Fitting drape above. Animation
    // drops the square from a second height, where element contacts that carry their whole push as
    // soon as they appear keep the cloth moving.
    for (settings, limit, height_mm) in [
        (SolverSettings::FITTING, 2400, 300.0),
        (SolverSettings::ANIMATION, 4800, 300.0),
        (SolverSettings::ANIMATION, 4800, 301.421),
    ] {
        let cube = cube_on_the_ground();
        let (_, mut solver) = horizontal_square_with(settings, vec![cube], 500.0, height_mm);
        let steps = steps_to_settle(&mut solver, limit);
        assert!(
            steps.is_some(),
            "not settled in {limit} steps from {height_mm} mm"
        );
        let now = &solver.positions_mm()[0];
        let min = min_signed_distance(&cube, now);
        assert!(min >= -0.5, "deepest vertex is {min} mm inside");
        for p in now
            .iter()
            .filter(|p| p.x.abs() <= 80.0 && p.z.abs() <= 80.0)
        {
            assert!(
                (p.y - 202.0).abs() <= TOP_BAND_MM,
                "top vertex y {} mm",
                p.y
            );
        }
    }
}
