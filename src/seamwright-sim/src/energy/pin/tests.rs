// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin springs against central finite differences.

use glam::{DMat3, DVec3, dvec3};

use super::{ClothPull, ClothSpot, PinSpring, Reel};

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

/// The gradient shares `shares` summed per vertex of `n` vertices, newtons.
fn dense_gradient(shares: &[(u32, DVec3)], n: usize) -> Vec<DVec3> {
    let mut dense = vec![DVec3::ZERO; n];
    for &(vertex, share) in shares {
        dense[vertex as usize] += share;
    }
    dense
}

/// Asserts that `gradient` and `blocks`, taken at `x` (metres), match central differences of
/// `energy` and of `shares` (the gradient as a function of the positions), each block within
/// `limit` (newtons per metre).
fn assert_derivatives(
    x: &[DVec3],
    energy: impl Fn(&[DVec3]) -> f64,
    shares: impl Fn(&[DVec3]) -> Vec<(u32, DVec3)>,
    blocks: &[(u32, u32, DMat3)],
    limit: f64,
    case: &str,
) {
    let n = x.len();
    let gradient = dense_gradient(&shares(x), n);
    let matrix = dense_matrix(blocks, n);
    for vertex in 0..n {
        for axis in 0..3 {
            let mut offset = DVec3::ZERO;
            offset[axis] = H;
            let (mut plus, mut minus) = (x.to_vec(), x.to_vec());
            plus[vertex] += offset;
            minus[vertex] -= offset;
            let numeric = (energy(&plus) - energy(&minus)) / (2.0 * H);
            let analytic = gradient[vertex][axis];
            assert!(
                (numeric - analytic).abs() < 1e-6 * (1.0 + analytic.abs()),
                "{case} vertex {vertex} axis {axis}: {numeric} vs {analytic}"
            );
            let up = dense_gradient(&shares(&plus), n);
            let down = dense_gradient(&shares(&minus), n);
            for (other, (a, b)) in up.iter().zip(&down).enumerate() {
                let column = (*a - *b) / (2.0 * H);
                let analytic = matrix[other][vertex].col(axis);
                assert!(
                    (column - analytic).length() < limit,
                    "{case} blocks ({other}, {vertex}) axis {axis}: {column} vs {analytic}"
                );
            }
        }
    }
}

/// A spring on the point of `interior` to a place `offset` from it at `positions`, metres, with a
/// rest length of `rest` times that distance.
fn spring(offset: DVec3, rest: f64, strength_n_m: f64) -> PinSpring {
    let held = interior();
    PinSpring {
        place_m: held.point(&positions()) + offset,
        held,
        reel: Reel::fixed(strength_n_m, rest * offset.length()),
    }
}

/// Asserts the derivatives of `spring` at `positions`.
fn assert_spring_derivatives(spring: &PinSpring, limit: f64) {
    assert_derivatives(
        &positions(),
        |x| spring.energy(x),
        |x| spring.gradient(x).to_vec(),
        &spring.hessian(&positions()),
        limit,
        "spring",
    );
}

#[test]
fn pin_spring_gradient_and_hessian_match_finite_differences_at_an_interior_point() {
    // The place 0.5 mm and 300 mm from the held point.
    for offset in [dvec3(0.0003, -0.0004, 0.0), dvec3(0.18, 0.24, 0.0)] {
        assert_spring_derivatives(&spring(offset, 0.0, 1000.0), 1e-2);
    }
}

#[test]
fn the_pin_energy_is_half_the_strength_times_the_squared_distance() {
    let spring = spring(dvec3(0.0, 0.0, 0.1), 0.0, 200.0);
    let e = spring.energy(&positions());
    assert!((e - 1.0).abs() < 1e-12);
}

#[test]
fn a_spring_with_a_rest_length_has_the_derivatives_of_its_energy() {
    let spring = spring(dvec3(0.018, 0.024, 0.0), 0.5, 1000.0);
    assert_spring_derivatives(&spring, 1e-5 * 1000.0);
}

#[test]
fn a_spring_that_waits_pulls_with_its_limit_and_its_newton_step_ends_at_the_shortest_rest_length() {
    // Pass: over a 30 mm gap at 1,000 N/m, with a rest length that may go from 28 mm to 10 mm, a
    // limit of 5 N stops it at 25 mm, one of 1 N leaves it at 28 mm and the pull at 2 N, and one of
    // 50 N never stops it. The pull is the derivative of the energy in each. The matrix across the
    // gap is the derivative of the pull; along the gap it is the strength, except at 5 N, where the
    // step of the pull over it is the 20 mm to the shortest rest length.
    let gap = dvec3(0.018, 0.024, 0.0);
    let along = gap.normalize();
    for (limit_n, pull_n, along_n_m) in [
        (5.0, 5.0, 5.0 / 0.02),
        (1.0, 2.0, 1000.0),
        (50.0, 20.0, 1000.0),
    ] {
        let reel = Reel {
            strength_n_m: 1000.0,
            rest_m: 0.01,
            from_m: 0.028,
            limit_n,
        };
        let off = (reel.pull(gap) - pull_n * along).length();
        assert!(off < 1e-9, "limit {limit_n} N: the pull is off by {off} N");
        for axis in DVec3::AXES {
            let slope = (reel.energy(gap + H * axis) - reel.energy(gap - H * axis)) / (2.0 * H);
            let off = (slope - reel.pull(gap).dot(axis)).abs();
            assert!(off < 1e-6, "limit {limit_n} N, {axis}: off by {off} N");
        }
        let matrix = reel.matrix(gap);
        let off = (matrix * along - along_n_m * along).length();
        assert!(off < 1e-6, "limit {limit_n} N: along off by {off} N/m");
        for axis in [DVec3::Z, along.cross(DVec3::Z)] {
            let turned = (reel.pull(gap + H * axis) - reel.pull(gap - H * axis)) / (2.0 * H);
            let off = (matrix * axis - turned).length();
            assert!(off < 1e-2, "limit {limit_n} N, {axis}: off by {off} N/m");
        }
    }
}

#[test]
fn a_spring_shorter_than_its_rest_length_keeps_only_the_matrix_along_the_gap() {
    let k = 1000.0;
    let offset = dvec3(0.018, 0.024, 0.0);
    let spring = spring(offset, 2.0, k);
    let n = -offset.normalize();
    let along = DMat3::from_cols(n * n.x, n * n.y, n * n.z);
    let weights = spring.held.weights.to_array();
    for (row, column, block) in spring.hessian(&positions()) {
        let weight = |v: u32| weights[spring.held.vertices.iter().position(|&h| h == v).unwrap()];
        let want = along * (k * weight(row) * weight(column));
        for axis in 0..3 {
            let off = (block.col(axis) - want.col(axis)).length();
            assert!(
                off < 1e-9 * k,
                "({row}, {column}) axis {axis}: off by {off}"
            );
        }
    }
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

/// A pull with the held point `held` and the target point in the triangle of vertices 0, 1 and 2,
/// with an even split.
fn pull(held: ClothSpot, strength_n_m: f64, thickness_m: f64, rest_m: f64) -> ClothPull {
    ClothPull {
        held,
        target: ClothSpot {
            vertices: [0, 1, 2],
            weights: dvec3(0.2, 0.3, 0.5),
        },
        reel: Reel::fixed(strength_n_m, rest_m),
        thickness_m,
        side: 1.0,
        split: 0.5,
        uneven_limit_n: f64::INFINITY,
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

/// The pulls under test: each held point of `held_spots` at two strengths, with no rest length and
/// with one of 5 mm.
fn cases(thickness_m: f64) -> Vec<ClothPull> {
    let mut cases = Vec::new();
    for held in held_spots() {
        for (strength_n_m, rest_m) in [(700.0, 0.0), (300.0, 0.005)] {
            cases.push(pull(held, strength_n_m, thickness_m, rest_m));
        }
    }
    cases
}

#[test]
fn the_cloth_pull_gradient_matches_finite_differences_also_with_shared_vertices() {
    let x = positions();
    for pull in cases(0.002) {
        let gradient = dense_gradient(&pull.gradient(&x), x.len());
        for vertex in 0..x.len() {
            for axis in 0..3 {
                let mut offset = DVec3::ZERO;
                offset[axis] = H;
                let (mut plus, mut minus) = (x.clone(), x.clone());
                plus[vertex] += offset;
                minus[vertex] -= offset;
                let numeric = (pull.energy(&plus) - pull.energy(&minus)) / (2.0 * H);
                let analytic = gradient[vertex][axis];
                assert!(
                    (numeric - analytic).abs() < 1e-6 * (1.0 + analytic.abs()),
                    "held {:?} rest {} vertex {vertex} axis {axis}: {numeric} vs {analytic}",
                    pull.held.vertices,
                    pull.reel.rest_m
                );
            }
        }
    }
}

#[test]
fn the_pull_forces_on_the_vertices_sum_to_zero_and_so_do_their_moments() {
    let x = positions();
    for pull in cases(0.002) {
        let forces = pull.gradient(&x);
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
    // matrix is the exact derivative of the gradient while the gap is longer than the rest length.
    for pull in cases(0.0) {
        let x = positions();
        assert!(
            pull.gap(&x).length() > pull.reel.rest_m,
            "the gap is too short"
        );
        assert_derivatives(
            &x,
            |x| pull.energy(x),
            |x| pull.gradient(x),
            &pull.hessian(&x),
            1e-5 * pull.reel.strength_n_m,
            &format!("held {:?} rest {}", pull.held.vertices, pull.reel.rest_m),
        );
    }
}

/// The sum of `shares` over the vertices of `spot`, newtons.
fn spot_share(shares: &[(u32, DVec3)], spot: &ClothSpot) -> DVec3 {
    let of_spot = shares.iter().filter(|(v, _)| spot.vertices.contains(v));
    of_spot.map(|(_, share)| *share).sum()
}

#[test]
fn the_split_shares_the_pull_between_the_two_sides_in_a_sloping_direction() {
    // Pass: over a gap longer than 4 mm that is neither level nor upright, with F the force of the
    // spring, the spring and the uneven part together pull the held corners by 2 s F and the target
    // corners by 2 (1 - s) F the other way, at splits s of 1, 0.25 and 0.
    let x = positions();
    let mut pull = pull(interior(), 700.0, 0.002, 0.005);
    let gap = pull.gap(&x);
    let slope = gap.y.abs() / gap.length();
    assert!((0.1..0.9).contains(&slope), "the gap {gap} does not slope");
    let force = 700.0 * (gap - 0.005 * gap.normalize());
    for split in [1.0, 0.25, 0.0] {
        pull.split = split;
        let mut shares = pull.gradient(&x);
        shares.extend(pull.uneven(&x));
        let held = spot_share(&shares, &pull.held);
        let target = spot_share(&shares, &pull.target);
        let limit = 1e-12 * force.length();
        assert!(
            (held - 2.0 * split * force).length() < limit,
            "split {split}: the held side feels {held} of {force}"
        );
        assert!(
            (target + 2.0 * (1.0 - split) * force).length() < limit,
            "split {split}: the target side feels {target} of {force}"
        );
    }
}

#[test]
fn the_uneven_part_of_a_pull_is_gone_at_the_target() {
    // Pass: with no rest length and a split of 1, the held side's uneven part over its strength
    // times its distance from the aim is 0 at 1.99 mm, 0.5 at 3 mm and 1 at 4.01 mm.
    let mut pull = pull(interior(), 700.0, 0.002, 0.0);
    pull.split = 1.0;
    for (distance_m, want) in [(0.00199, 0.0), (0.003, 0.5), (0.00401, 1.0)] {
        let mut x = positions();
        let shift = distance_m * dvec3(0.6, 0.0, 0.8) - pull.gap(&x);
        for corner in pull.held.vertices {
            x[corner as usize] += shift;
        }
        let held = spot_share(&pull.uneven(&x), &pull.held).length();
        let share = held / (700.0 * distance_m);
        assert!((share - want).abs() < 1e-9, "{share} at {distance_m} m");
    }
}
