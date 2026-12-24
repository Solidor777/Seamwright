// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin springs against central finite differences.

use glam::{DMat3, DVec3, dvec3};

use super::{ClothPull, ClothSpot, PinSpring, PullStep};

/// The finite difference step, metres.
const H: f64 = 1.0e-6;

/// A point inside a triangle of the vertices 3, 4 and 5.
fn interior() -> ClothSpot {
    ClothSpot {
        vertices: [3, 4, 5],
        weights: dvec3(0.5, 0.3, 0.2),
    }
}

/// The blocks `blocks` as a dense symmetric matrix over `n` vertices.
fn dense_matrix(blocks: &[(u32, u32, DMat3)], n: usize) -> Vec<Vec<DMat3>> {
    let mut matrix = vec![vec![DMat3::ZERO; n]; n];
    for &(row, column, block) in blocks {
        let (row, column) = (row as usize, column as usize);
        matrix[row][column] += block;
        if row != column {
            matrix[column][row] += block.transpose();
        }
    }
    matrix
}

/// The gradient of `spring` at `x` summed per vertex, newtons.
fn spring_gradient(spring: &PinSpring, x: &[DVec3], place: DVec3) -> Vec<DVec3> {
    let mut dense = vec![DVec3::ZERO; x.len()];
    for (vertex, share) in spring.gradient(x, place) {
        dense[vertex as usize] += share;
    }
    dense
}

#[test]
fn pin_spring_gradient_and_hessian_match_finite_differences_at_an_interior_point() {
    let spring = PinSpring {
        held: interior(),
        strength_n_m: 1000.0,
    };
    let x = positions();
    let held = spring.held.point(&x);
    // The place 0.5 mm and 300 mm from the held point.
    for offset in [dvec3(0.0003, -0.0004, 0.0), dvec3(0.18, 0.24, 0.0)] {
        let place = held + offset;
        let gradient = spring_gradient(&spring, &x, place);
        let matrix = dense_matrix(&spring.hessian(), x.len());
        for vertex in 0..x.len() {
            for axis in 0..3 {
                let mut step = DVec3::ZERO;
                step[axis] = H;
                let (mut plus, mut minus) = (x.clone(), x.clone());
                plus[vertex] += step;
                minus[vertex] -= step;
                let numeric =
                    (spring.energy(&plus, place) - spring.energy(&minus, place)) / (2.0 * H);
                let analytic = gradient[vertex][axis];
                assert!(
                    (numeric - analytic).abs() < 1e-6 * (1.0 + analytic.abs()),
                    "vertex {vertex} axis {axis}: {numeric} vs {analytic}"
                );
                let up = spring_gradient(&spring, &plus, place);
                let down = spring_gradient(&spring, &minus, place);
                for (other, (a, b)) in up.iter().zip(&down).enumerate() {
                    let column = (*a - *b) / (2.0 * H);
                    let analytic = matrix[other][vertex].col(axis);
                    assert!(
                        (column - analytic).length() < 1e-5 * spring.strength_n_m,
                        "blocks ({other}, {vertex}) axis {axis}: {column} vs {analytic}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_pin_energy_is_half_the_strength_times_the_squared_distance() {
    let spring = PinSpring {
        held: interior(),
        strength_n_m: 200.0,
    };
    let x = positions();
    let e = spring.energy(&x, spring.held.point(&x) + dvec3(0.0, 0.0, 0.1));
    assert!((e - 1.0).abs() < 1e-12);
}

/// The positions of six vertices, metres: the corners of a tilted triangle about 10 cm across, then
/// the corners of a smaller triangle in front of its middle.
fn positions() -> Vec<DVec3> {
    vec![
        dvec3(0.01, 0.02, 0.03),
        dvec3(0.11, 0.03, -0.02),
        dvec3(0.02, 0.12, 0.04),
        dvec3(0.04, 0.05, 0.06),
        dvec3(0.07, 0.04, 0.05),
        dvec3(0.03, 0.08, 0.07),
    ]
}

/// A pull with the held point `held` and the target point in the triangle of vertices 0, 1 and 2.
fn pull(held: ClothSpot, held_n_m: f64, target_n_m: f64, thickness_m: f64) -> ClothPull {
    ClothPull {
        held,
        target: ClothSpot {
            vertices: [0, 1, 2],
            weights: dvec3(0.2, 0.3, 0.5),
        },
        held_n_m,
        target_n_m,
        thickness_m,
        side: 1.0,
    }
}

/// The held points under test: inside a triangle apart from the target's, on a vertex of one,
/// inside a triangle that shares two vertices with the target's, and inside the target triangle.
fn held_spots() -> [ClothSpot; 4] {
    let spot = |vertices, weights| ClothSpot { vertices, weights };
    [
        interior(),
        spot([3, 4, 5], DVec3::X),
        spot([1, 2, 3], dvec3(0.3, 0.4, 0.3)),
        spot([0, 1, 2], dvec3(0.6, 0.1, 0.3)),
    ]
}

/// The goals of a step that started 2 mm from `x` along every axis.
fn step_of(pull: &ClothPull, x: &[DVec3]) -> PullStep {
    let start: Vec<DVec3> = x.iter().map(|p| *p + DVec3::splat(0.002)).collect();
    pull.step(dvec3(0.05, 0.04, 0.07), &start)
}

/// The gradient of `pull` at `x` summed per vertex, newtons.
fn dense_gradient(pull: &ClothPull, x: &[DVec3], step: &PullStep) -> Vec<DVec3> {
    let mut dense = vec![DVec3::ZERO; x.len()];
    for (vertex, share) in pull.gradient(x, step) {
        dense[vertex as usize] += share;
    }
    dense
}

/// The pulls under test: each held point of `held_spots` with each ordering of the strengths.
fn cases() -> Vec<ClothPull> {
    let mut cases = Vec::new();
    for held in held_spots() {
        for (held_n_m, target_n_m) in [(700.0, 300.0), (300.0, 700.0), (500.0, 500.0), (0.0, 400.0)]
        {
            cases.push(pull(held, held_n_m, target_n_m, 0.002));
        }
    }
    cases
}

#[test]
fn the_cloth_pull_gradient_matches_finite_differences_also_with_shared_vertices() {
    let x = positions();
    for pull in cases() {
        let step = step_of(&pull, &x);
        let gradient = dense_gradient(&pull, &x, &step);
        for vertex in 0..x.len() {
            for axis in 0..3 {
                let mut offset = DVec3::ZERO;
                offset[axis] = H;
                let (mut plus, mut minus) = (x.clone(), x.clone());
                plus[vertex] += offset;
                minus[vertex] -= offset;
                let numeric = (pull.energy(&plus, &step) - pull.energy(&minus, &step)) / (2.0 * H);
                let analytic = gradient[vertex][axis];
                assert!(
                    (numeric - analytic).abs() < 1e-6 * (1.0 + analytic.abs()),
                    "held {:?} strengths {} {} vertex {vertex} axis {axis}: {numeric} vs {analytic}",
                    pull.held.vertices,
                    pull.held_n_m,
                    pull.target_n_m
                );
            }
        }
    }
}

#[test]
fn with_equal_strengths_the_forces_on_the_vertices_sum_to_zero_and_so_do_their_moments() {
    let x = positions();
    for held in held_spots() {
        let pull = pull(held, 800.0, 800.0, 0.002);
        let step = step_of(&pull, &x);
        let forces = pull.gradient(&x, &step);
        let force: DVec3 = forces.iter().map(|(_, share)| -*share).sum();
        let moment: DVec3 = forces
            .iter()
            .map(|(vertex, share)| x[*vertex as usize].cross(-*share))
            .sum();
        let scale: f64 = forces.iter().map(|(_, share)| share.length()).sum();
        assert!(force.length() < 1e-12 * scale, "force {force} of {scale}");
        assert!(
            moment.length() < 1e-12 * scale,
            "moment {moment} of {scale}"
        );
    }
}

#[test]
fn the_cloth_pull_matrix_is_the_derivative_of_the_gradient_when_the_gap_is_linear() {
    // With no offset along the normal the gap is linear in the positions, so the Gauss-Newton
    // matrix and the matrices of the two excess springs are the exact derivative of the gradient,
    // also with unequal strengths.
    let x = positions();
    let strengths = [(600.0, 600.0), (700.0, 300.0), (300.0, 700.0)];
    let cases = held_spots().map(|held| strengths.map(|(h, t)| pull(held, h, t, 0.0)));
    for pull in cases.into_iter().flatten() {
        let step = step_of(&pull, &x);
        let n = x.len();
        let matrix = dense_matrix(&pull.hessian(&x), n);
        for vertex in 0..n {
            for axis in 0..3 {
                let mut offset = DVec3::ZERO;
                offset[axis] = H;
                let (mut plus, mut minus) = (x.clone(), x.clone());
                plus[vertex] += offset;
                minus[vertex] -= offset;
                let difference: Vec<DVec3> = dense_gradient(&pull, &plus, &step)
                    .iter()
                    .zip(dense_gradient(&pull, &minus, &step))
                    .map(|(a, b)| (*a - b) / (2.0 * H))
                    .collect();
                for (other, column) in difference.iter().enumerate() {
                    let analytic = matrix[other][vertex].col(axis);
                    assert!(
                        (*column - analytic).length() < 1e-5 * pull.held_n_m.min(pull.target_n_m),
                        "held {:?} strengths {} {} blocks ({other}, {vertex}) axis {axis}: {column} vs {analytic}",
                        pull.held.vertices,
                        pull.held_n_m,
                        pull.target_n_m
                    );
                }
            }
        }
    }
}
