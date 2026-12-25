// SPDX-License-Identifier: GPL-3.0-only
//! Cloth on a tilted cuboid: how far it slides, and whether friction holds it.

use glam::{DVec3, dvec3};
use seamwright_geom::{Solid, SolidShape};

use super::{piece, rectangle, scene_solver};
use crate::settings::SolverSettings;
use crate::solver::Solver;

/// The unit vector up a slope of `angle_deg` degrees about the z axis.
fn up_slope(angle_deg: f64) -> DVec3 {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    dvec3(cos, sin, 0.0)
}

/// A 200 mm square of 14 mm particle distance lying on the top face of a 1600 by 100 by
/// 600 mm cuboid tilted `angle_deg` degrees about the z axis, its middle 300 mm up the slope from
/// the middle of the face. "Lying" is one collision thickness, 2 mm, off the face.
fn on_a_tilted_cuboid(angle_deg: f64, settings: SolverSettings) -> Solver {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let up = up_slope(angle_deg);
    let out = dvec3(-sin, cos, 0.0);
    let base = dvec3(0.0, 600.0, 0.0);
    let shape = SolidShape::Cuboid {
        width: 1600.0,
        height: 100.0,
        depth: 600.0,
    };
    let turn = dvec3(0.0, 0.0, angle_deg.to_radians());
    let cuboid = Solid::new(shape, base, turn, 1.0).unwrap();
    let start = base + out * 102.0;
    assert!((cuboid.signed_distance(start).distance - 2.0).abs() < 1e-9);
    let square = piece(
        &rectangle(200.0, 200.0, 14.0),
        |p| base + up * (p.x - 100.0 + 300.0) + out * 102.0 + dvec3(0.0, 0.0, -(p.y - 100.0)),
        |_| false,
    );
    scene_solver(vec![square], vec![cuboid], settings)
}

/// The distance the square's centroid moves down the slope in 1 s from rest, millimetres.
fn slide_mm(angle_deg: f64, settings: SolverSettings) -> f64 {
    let centroid = |solver: &Solver| {
        let square = &solver.positions_mm()[0];
        square.iter().sum::<DVec3>() / square.len() as f64
    };
    let mut solver = on_a_tilted_cuboid(angle_deg, settings);
    let start = centroid(&solver);
    while solver.time_s() < 1.0 - 1e-9 {
        solver.step();
    }
    (start - centroid(&solver)).dot(up_slope(angle_deg))
}

#[test]
fn a_square_slides_down_a_slope_as_far_as_a_rigid_block() {
    // Pass: on a 30 degree slope the centroid moves within 3 percent of a rigid block's distance in
    // 1 s from rest, in Animation and in Normal.
    // The block: a = g (sin 30 - 0.41 cos 30) = 9.81 x 0.14493 = 1.4218 m/s2. The solver damps the
    // velocity at k = 1/s, so dv/dt = a - k v and x(t) = a/k (t - (1 - exp(-k t))/k), which at
    // t = 1 s is a exp(-1) = 523 mm.
    for settings in [SolverSettings::ANIMATION, SolverSettings::NORMAL] {
        let slide = slide_mm(30.0, settings);
        assert!(
            (slide - 523.0).abs() <= 0.03 * 523.0,
            "slid {slide} mm in steps of {} s",
            settings.time_step_s
        );
    }
}

#[test]
fn a_square_holds_on_a_slope_below_the_friction_angle() {
    // Pass: on a 20 degree slope (below the 22.3 degree friction angle of a coefficient of 0.41) the
    // centroid moves less than 2 mm in 1 s, in Animation and in Normal. The smoothing of friction
    // near rest lets the cloth creep by less than 1 mm in that time.
    for settings in [SolverSettings::ANIMATION, SolverSettings::NORMAL] {
        let slide = slide_mm(20.0, settings);
        assert!(
            slide.abs() < 2.0,
            "slid {slide} mm in steps of {} s",
            settings.time_step_s
        );
    }
}
