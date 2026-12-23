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
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: settled at step 1473
    // with the lowest sampled point 1.83 mm outside. Vertex contacts alone leave the cube showing:
    // the lowest sampled point is 4.96 mm inside at two Newton iterations and a conjugate gradient
    // tolerance of 1e-2.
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
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: settled at step 544
    // with the lowest sampled point 1.84 mm outside. Vertex contacts alone leave the cone showing:
    // the lowest sampled point is 9.64 mm inside at two Newton iterations and a conjugate gradient
    // tolerance of 1e-2.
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
fn the_matrix_of_the_element_contacts_holds_the_weighted_blocks_of_the_points() {
    // Pass: one triangle held over the tip of a cone with its corners well outside the cone has
    // contacts at points inside its edges and inside the triangle. For every pair of vertices
    // (i, j) the 3 by 3 block the contacts add to the matrix is the sum, over the contacts that
    // hold both vertices, of w_i w_j times the contact's block, and the gradient they add to vertex
    // i is the sum of w_i times the contact's gradient, each to within 1e-9 relative.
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
    let (gradient_with, matrix_with) = solver.assemble(&x, &mut data);
    let contacts = std::mem::take(&mut data.elements);
    let (gradient_without, matrix_without) = solver.assemble(&x, &mut data);
    let terms: Vec<_> = contacts
        .iter()
        .map(|c| c.terms(&solver.solids, &x))
        .collect();
    // The weight of vertex i in contact c, zero when the contact does not hold it.
    let weight = |c: &super::super::ElementContact, i: u32| -> f64 {
        (0..c.count)
            .filter(|&k| c.vertices[k] == i)
            .map(|k| c.weights[k])
            .sum()
    };
    let close = |a: DVec3, b: DVec3| (a - b).length() <= 1e-9 * (a.length() + b.length());
    for i in 0..3_u32 {
        let expected: DVec3 = contacts
            .iter()
            .zip(&terms)
            .map(|(c, t)| weight(c, i) * t.gradient)
            .sum();
        let added = gradient_with[i as usize] - gradient_without[i as usize];
        assert!(
            close(added, expected),
            "vertex {i}: gradient {added}, expected {expected}"
        );
    }
    // Column j of the added matrix is the product of the matrices' difference with a unit vector
    // at vertex j.
    for j in 0..3_u32 {
        for axis in 0..3 {
            let mut unit = vec![DVec3::ZERO; 3];
            unit[j as usize][axis] = 1.0;
            let mut with = vec![DVec3::ZERO; 3];
            let mut without = vec![DVec3::ZERO; 3];
            matrix_with.multiply(&unit, &mut with);
            matrix_without.multiply(&unit, &mut without);
            for i in 0..3_u32 {
                let expected: DVec3 = contacts
                    .iter()
                    .zip(&terms)
                    .map(|(c, t)| t.hessian * (weight(c, i) * weight(c, j)) * DVec3::AXES[axis])
                    .sum();
                let added = with[i as usize] - without[i as usize];
                assert!(
                    close(added, expected),
                    "block ({i}, {j}) axis {axis}: {added}, expected {expected}"
                );
            }
        }
    }
}
