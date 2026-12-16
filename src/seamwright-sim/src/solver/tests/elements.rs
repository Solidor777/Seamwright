// SPDX-License-Identifier: GPL-3.0-only
//! Contacts at the deepest point of mesh edges and triangles keep whole triangles out of a solid.

use glam::{DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_geom::{Solid, SolidShape};

use super::{
    cube_on_the_ground, horizontal_square_with, min_signed_distance_in_triangles, steps_to_settle,
};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{SimPiece, SimScene, Solver};

/// Divisions per triangle side of the sampling grid: 45 points in each triangle.
const SAMPLES: usize = 8;

/// A cone of radius 100 mm and height 200 mm standing on the ground at the origin.
fn cone_on_the_ground() -> Solid {
    Solid::new(
        SolidShape::Cone {
            radius: 100.0,
            height: 200.0,
        },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap()
}

#[test]
fn no_point_of_a_triangle_is_inside_the_cube_after_a_normal_drape() {
    // Pass: settled within 2400 steps (10 s) in Normal mode and every sampled point of every
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: with vertex contacts alone
    // the lowest sampled point is 4.96 mm inside the cube; with element contacts the drape settles
    // at step 1215 and the lowest sampled point is 1.95 mm outside.
    let cube = cube_on_the_ground();
    let (mesh, mut solver) =
        horizontal_square_with(SolverSettings::NORMAL, vec![cube], 500.0, 300.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance_in_triangles(&cube, now, &mesh.triangles, SAMPLES);
    assert!(min >= 0.0, "a triangle point is {min} mm inside the cube");
}

#[test]
fn no_point_of_a_triangle_is_inside_the_cone_after_a_normal_drape() {
    // Pass: settled within 2400 steps (10 s) in Normal mode and every sampled point of every
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: with vertex contacts alone
    // the lowest sampled point is 9.64 mm inside the cone; with element contacts the drape settles
    // at step 1077 and the lowest sampled point is 1.88 mm outside.
    let cone = cone_on_the_ground();
    let (mesh, mut solver) =
        horizontal_square_with(SolverSettings::NORMAL, vec![cone], 500.0, 300.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance_in_triangles(&cone, now, &mesh.triangles, SAMPLES);
    assert!(min >= 0.0, "a triangle point is {min} mm inside the cone");
}

#[test]
fn the_vertex_forces_of_the_element_contacts_add_up_to_the_force_at_the_points() {
    // Pass: one triangle held over the tip of a cone with its corners well outside the cone has a
    // contact at a point inside the triangle, and the gradient the contacts add to the vertices
    // sums to the gradient of the penalty at those points to within 1e-9 relative.
    let cone = cone_on_the_ground();
    let piece = SimPiece {
        piece: ObjectId::from_raw(1).unwrap(),
        rest: vec![dvec2(0.0, 0.0), dvec2(60.0, 0.0), dvec2(30.0, 70.0)],
        triangles: vec![[0, 1, 2]],
        positions: vec![
            dvec3(-30.0, 199.0, -30.0),
            dvec3(30.0, 199.0, -30.0),
            dvec3(0.0, 199.0, 40.0),
        ],
        pins: vec![],
    };
    let mut solver = Solver::new(SimScene {
        pieces: vec![piece],
        solids: vec![cone],
        fabric: COTTON,
    });
    let mut data = solver.step_data();
    let x = data.predicted.clone();
    data.elements = solver.element_contacts(&x, &data.start);
    assert!(
        data.elements.iter().any(|c| c.count == 3),
        "no contact inside the triangle"
    );
    let expected: DVec3 = data
        .elements
        .iter()
        .map(|c| c.terms(&solver.solids, &x).gradient)
        .sum();
    let (with, _) = solver.assemble(&x, &data);
    data.elements.clear();
    let (without, _) = solver.assemble(&x, &data);
    let added: DVec3 = with.iter().zip(&without).map(|(a, b)| *a - *b).sum();
    assert!(expected.length() > 0.0);
    assert!(
        (added - expected).length() <= 1e-9 * expected.length(),
        "vertex forces sum to {added}, point force {expected}"
    );
}
