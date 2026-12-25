// SPDX-License-Identifier: GPL-3.0-only
//! Contacts at the deepest point of mesh edges and triangles keep whole triangles out of a solid.

use std::sync::Arc;

use glam::{DVec3, dvec3};
use seamwright_geom::{Solid, SolidShape};

use super::{
    cube_on_the_ground, horizontal_square_with, min_signed_distance_in_triangles, steps_to_settle,
};
use crate::contact::gap;
use crate::linear::{BlockMatrix, BlockPattern, sorted_pairs};
use crate::settings::SolverSettings;
use crate::solver::elements::ElementContact;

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
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: settled at step 1126
    // with the lowest sampled point 1.41 mm outside. Vertex contacts alone leave the cube showing:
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
    // triangle (45 per triangle) has signed distance >= 0 mm. Measured: settled at step 490
    // with the lowest sampled point 1.74 mm outside. Vertex contacts alone leave the cone showing:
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

/// The collision thickness and the fade width, metres.
const THICKNESS_M: f64 = 2e-3;
const FADE_WIDTH_M: f64 = 5e-4;

/// The height of the top of both solids of the derivative test, metres.
const TOP_M: f64 = 0.2;

#[test]
fn the_gradient_and_matrix_of_an_element_contact_match_its_energy() {
    // Pass: for a point of an edge and of a triangle, inside the fade and beyond it, over the top of
    // a sphere and over the flat top face of a cube: the gradient at every vertex equals the central
    // difference of the energy to within a millionth of the gradient's length, and the
    // matrix is the Gauss-Newton matrix of the energy k phi^2 / 2, which holds for blocks (i, j)
    // the outer product of the gradients at i and j divided by twice the energy.
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 100.0 },
        dvec3(0.0, 100.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    // Each vertex: its place in the ground plane and its height over the top, millimetres.
    let at = |x: f64, z: f64, height: f64| dvec3(x * 1e-3, TOP_M + height * 1e-3, z * 1e-3);
    // The vertex order is not ascending, so blocks land on both sides of the matrix's diagonal.
    let edge = |h0: f64, h1: f64| {
        let positions = vec![at(4.0, 0.5, h1), DVec3::ZERO, at(-4.0, -0.5, h0)];
        ([2, 0, 0], 2, [0.5, 0.5, 0.0], [1.0, 0.0, 0.0], positions)
    };
    let triangle = |b: f64, c: f64| {
        let positions = vec![at(4.0, -2.0, b), at(0.0, 4.0, c), at(-4.0, -2.0, b)];
        ([2, 0, 1], 3, [1.0 / 3.0; 3], [0.5, 0.5, 0.0], positions)
    };
    let cases = [
        ("edge inside", edge(1.6, 1.2), true),
        ("edge beyond", edge(1.9, 0.1), false),
        ("triangle inside", triangle(1.6, 0.7), true),
        ("triangle beyond", triangle(1.9, -0.2), false),
    ];
    for solid in [sphere, cube_on_the_ground()] {
        let solids = [solid];
        for (name, (vertices, count, weights, boundary, x), inside) in &cases {
            let contact = ElementContact {
                vertices: *vertices,
                count: *count,
                weights: *weights,
                boundary: *boundary,
                solid: 0,
                target: THICKNESS_M,
                stiffness: 1e3,
                friction: None,
            };
            let along = |w: &[f64; 3]| -> DVec3 {
                (0..*count).map(|k| x[vertices[k] as usize] * w[k]).sum()
            };
            let distance = gap(&solids, 0, along(weights)).0;
            let excess = gap(&solids, 0, along(boundary)).0 - distance;
            assert!(distance < THICKNESS_M, "{name}: the point is not pushed");
            assert!(
                excess > 0.0 && (excess < FADE_WIDTH_M) == *inside,
                "{name}: the point is {excess} m deeper than the boundary"
            );

            let pattern = Arc::new(BlockPattern::new(
                3,
                sorted_pairs(&[(0, 1), (0, 2), (1, 2)]),
            ));
            let mut matrix = BlockMatrix::zeroed(&pattern);
            let mut gradient = vec![DVec3::ZERO; 3];
            contact.add_terms(&solids, x, &mut gradient, &mut matrix);
            let energy = contact.energy(&solids, x);
            let size = gradient.iter().map(|g| g.length()).fold(0.0, f64::max);
            for j in 0..3 {
                for axis in 0..3 {
                    let step = 1e-7;
                    let moved = |by: f64| {
                        let mut y = x.clone();
                        y[j][axis] += by;
                        contact.energy(&solids, &y)
                    };
                    let slope = (moved(step) - moved(-step)) / (2.0 * step);
                    assert!(
                        (slope - gradient[j][axis]).abs() <= 1e-6 * size,
                        "{name} {solid:?}: vertex {j} axis {axis}: {} against {slope}",
                        gradient[j][axis]
                    );
                    let mut unit = vec![DVec3::ZERO; 3];
                    unit[j][axis] = 1.0;
                    let mut column = vec![DVec3::ZERO; 3];
                    matrix.multiply(&unit, &mut column);
                    for i in 0..3 {
                        let expected = gradient[i] * gradient[j][axis] / (2.0 * energy);
                        assert!(
                            (column[i] - expected).length() <= 1e-9 * contact.stiffness,
                            "{name} {solid:?}: block ({i}, {j}) axis {axis}: {} against {expected}",
                            column[i]
                        );
                    }
                }
            }
        }
    }
}
