// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin spring against central finite differences.

use glam::{DMat3, DVec3, dvec3};

use super::{ClothPull, PinSpring, PullStep};

/// The finite difference step, metres.
const H: f64 = 1.0e-6;

#[test]
fn pin_spring_gradient_and_hessian_match_finite_differences() {
    let spring = PinSpring {
        strength_n_m: 1000.0,
    };
    let place = dvec3(0.1, 0.2, -0.3);
    // 0.5 mm and 300 mm from the place.
    for offset in [dvec3(0.0003, -0.0004, 0.0), dvec3(0.18, 0.24, 0.0)] {
        let x = place + offset;
        let g = spring.gradient(x, place);
        let mut numeric = DVec3::ZERO;
        let mut hessian = glam::DMat3::ZERO;
        for axis in 0..3 {
            let mut step = DVec3::ZERO;
            step[axis] = H;
            numeric[axis] =
                (spring.energy(x + step, place) - spring.energy(x - step, place)) / (2.0 * H);
            *hessian.col_mut(axis) =
                (spring.gradient(x + step, place) - spring.gradient(x - step, place)) / (2.0 * H);
        }
        assert!(
            (numeric - g).length() < 1e-6 * (1.0 + g.length()),
            "{numeric} vs {g}"
        );
        let diff = (hessian - spring.hessian()).to_cols_array();
        assert!(diff.iter().all(|e| e.abs() < 1e-5 * spring.strength_n_m));
    }
}

#[test]
fn the_pin_energy_is_half_the_strength_times_the_squared_distance() {
    let spring = PinSpring {
        strength_n_m: 200.0,
    };
    let e = spring.energy(dvec3(0.0, 0.0, 0.1), DVec3::ZERO);
    assert!((e - 1.0).abs() < 1e-12);
}

/// The positions of four vertices, metres: the corners of a tilted triangle about 10 cm across and
/// a held vertex 3 cm in front of its middle.
fn positions() -> Vec<DVec3> {
    vec![
        dvec3(0.01, 0.02, 0.03),
        dvec3(0.11, 0.03, -0.02),
        dvec3(0.02, 0.12, 0.04),
        dvec3(0.04, 0.05, 0.06),
    ]
}

/// A pull with the held vertex `held` and the target triangle of vertices 0, 1 and 2.
fn pull(held: u32, held_n_m: f64, target_n_m: f64, thickness_m: f64) -> ClothPull {
    ClothPull {
        vertices: [held, 0, 1, 2],
        weights: dvec3(0.2, 0.3, 0.5),
        held_n_m,
        target_n_m,
        thickness_m,
        side: 1.0,
    }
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

/// The pulls under test: the held vertex a fifth vertex or one of the corners, and each ordering
/// of the strengths.
fn cases() -> Vec<ClothPull> {
    let mut cases = Vec::new();
    for held in [3, 1] {
        for (held_n_m, target_n_m) in [(700.0, 300.0), (300.0, 700.0), (500.0, 500.0), (0.0, 400.0)]
        {
            cases.push(pull(held, held_n_m, target_n_m, 0.002));
        }
    }
    cases
}

#[test]
fn the_cloth_pull_gradient_matches_finite_differences_including_a_corner_as_the_held_vertex() {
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
                    "held {} strengths {} {} vertex {vertex} axis {axis}: {numeric} vs {analytic}",
                    pull.vertices[0],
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
    for held in [3, 1] {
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
    // With no offset along the normal and equal strengths the gap is linear in the positions, so
    // the Gauss-Newton matrix is the exact derivative of the gradient.
    let x = positions();
    for held in [3, 1] {
        let pull = pull(held, 600.0, 600.0, 0.0);
        let step = step_of(&pull, &x);
        let n = x.len();
        let mut matrix = vec![vec![DMat3::ZERO; n]; n];
        for (row, column, block) in pull.hessian(&x) {
            let (row, column) = (row as usize, column as usize);
            if row == column {
                matrix[row][row] += block;
            } else {
                matrix[row][column] += block;
                matrix[column][row] += block.transpose();
            }
        }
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
                        (*column - analytic).length() < 1e-5 * 600.0,
                        "held {held} blocks ({other}, {vertex}) axis {axis}: {column} vs {analytic}"
                    );
                }
            }
        }
    }
}
