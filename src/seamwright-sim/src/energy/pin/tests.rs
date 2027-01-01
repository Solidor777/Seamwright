// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin springs against central finite differences.

use glam::{DMat3, DVec3, dvec3};

use super::{ClothPull, ClothSpot, PinSpring, PullLaw};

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

/// A spring with no far pull on the point of `interior` to a place `offset` from it at
/// `positions`, metres.
fn spring(offset: DVec3, strength_n_m: f64) -> PinSpring {
    let held = interior();
    PinSpring {
        place_m: held.point(&positions()) + offset,
        held,
        law: PullLaw::plain(strength_n_m),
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
        assert_spring_derivatives(&spring(offset, 1000.0), 1e-2);
    }
}

#[test]
fn the_pin_energy_is_half_the_strength_times_the_squared_distance() {
    let spring = spring(dvec3(0.0, 0.0, 0.1), 200.0);
    let e = spring.energy(&positions());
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

/// A pull with the held point `held` and the target point in the triangle of vertices 0, 1 and 2,
/// with no far pull and an even split.
fn pull(held: ClothSpot, strength_n_m: f64, thickness_m: f64) -> ClothPull {
    ClothPull {
        held,
        target: ClothSpot {
            vertices: [0, 1, 2],
            weights: dvec3(0.2, 0.3, 0.5),
        },
        law: PullLaw::plain(strength_n_m),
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

/// The pulls under test: each held point of `held_spots` at two strengths, with the far pull
/// `far_n`, newtons.
fn cases(thickness_m: f64, far_n: f64) -> Vec<ClothPull> {
    let mut cases = Vec::new();
    for held in held_spots() {
        for strength_n_m in [700.0, 300.0] {
            let mut case = pull(held, strength_n_m, thickness_m);
            case.law.far_n = far_n;
            cases.push(case);
        }
    }
    cases
}

#[test]
fn the_cloth_pull_gradient_matches_finite_differences_also_with_shared_vertices() {
    let x = positions();
    for pull in [f64::INFINITY, 0.2]
        .into_iter()
        .flat_map(|far_n| cases(0.002, far_n))
    {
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
                    "held {:?} strength {} vertex {vertex} axis {axis}: {numeric} vs {analytic}",
                    pull.held.vertices,
                    pull.law.strength_n_m
                );
            }
        }
    }
}

#[test]
fn the_pull_forces_on_the_vertices_sum_to_zero_and_so_do_their_moments() {
    let x = positions();
    for pull in [f64::INFINITY, 0.2]
        .into_iter()
        .flat_map(|far_n| cases(0.002, far_n))
    {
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
    // matrix of a plain spring is the exact derivative of the gradient.
    for pull in cases(0.0, f64::INFINITY) {
        let x = positions();
        assert_derivatives(
            &x,
            |x| pull.energy(x),
            |x| pull.gradient(x),
            &pull.hessian(&x),
            1e-5 * pull.law.strength_n_m,
            &format!(
                "held {:?} strength {}",
                pull.held.vertices, pull.law.strength_n_m
            ),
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
    let mut pull = pull(interior(), 700.0, 0.002);
    let gap = pull.gap(&x);
    let slope = gap.y.abs() / gap.length();
    assert!((0.1..0.9).contains(&slope), "the gap {gap} does not slope");
    let force = 700.0 * gap;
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
    // Pass: with no far pull and a split of 1, the held side's uneven part over its strength
    // times its distance from the aim is 0 at 1.99 mm, 0.5 at 3 mm and 1 at 4.01 mm.
    let mut pull = pull(interior(), 700.0, 0.002);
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

#[test]
fn the_pull_follows_the_distance_for_a_tie_and_for_pins_of_two_strengths() {
    // Pass: with a far pull of 0.2 N, the pull at 0, 2.5, 5, 7.5, 10 and 100 mm is the table's,
    // within 1e-9 N, for a tie that holds 20 mm of seam (3,000 N/m) and pins of 1,000 and 5 N/m.
    let lengths_mm = [0.0, 2.5, 5.0, 7.5, 10.0, 100.0];
    for (strength_n_m, want_n) in [
        (3000.0, [0.0, 7.5, 15.0, 7.6, 0.2, 0.2]),
        (1000.0, [0.0, 2.5, 5.0, 2.6, 0.2, 0.2]),
        (5.0, [0.0, 0.0125, 0.025, 0.0375, 0.05, 0.2]),
    ] {
        let law = PullLaw {
            far_n: 0.2,
            ..PullLaw::plain(strength_n_m)
        };
        for (length_mm, want) in lengths_mm.into_iter().zip(want_n) {
            let gap = dvec3(0.6, 0.0, 0.8) * (length_mm / 1000.0);
            let pull = law.pull(gap);
            let off = (pull - want * dvec3(0.6, 0.0, 0.8)).length();
            assert!(off < 1e-9, "{strength_n_m} N/m at {length_mm} mm: {pull} N");
        }
    }
}

#[test]
fn the_pull_is_the_slope_of_its_energy_and_the_matrix_its_secant() {
    // Pass: with a far pull of 0.2 N, at gaps of 2, 7 and 60 mm and strengths of 1,000 and 5 N/m,
    // the central difference of the energy along each axis is the pull within 1e-6 N, and the
    // matrix times the gap is the pull within 1e-9 N.
    for strength_n_m in [1000.0, 5.0] {
        let law = PullLaw {
            far_n: 0.2,
            ..PullLaw::plain(strength_n_m)
        };
        for length_mm in [2.0, 7.0, 60.0] {
            let gap = dvec3(0.6, 0.0, 0.8) * (length_mm / 1000.0);
            let case = format!("{strength_n_m} N/m at {length_mm} mm");
            let pull = law.pull(gap);
            for axis in DVec3::AXES {
                let slope = (law.energy(gap + H * axis) - law.energy(gap - H * axis)) / (2.0 * H);
                let off = (slope - pull.dot(axis)).abs();
                assert!(off < 1e-6, "{case}, {axis}: off by {off} N");
            }
            let off = (law.matrix(gap) * gap - pull).length();
            assert!(off < 1e-9, "{case}: the secant is off by {off} N");
        }
    }
}

#[test]
fn a_step_damps_the_change_of_length_by_the_larger_of_its_two_sizes() {
    // Pass: a pull of 1,000 N/m with a far pull of 1 N that moves 10 g, over a step of 1/240 s.
    // From a gap of 60 mm the damping is the pull there over 1 m/s, 1 N s/m; from 2 mm it is
    // critical for the secant stiffness, 2 sqrt(1,000 N/m x 10 g). At a gap 1 mm shorter than at the
    // start the pull differs from the undamped one by the damping times -1 mm over the step, within
    // 1e-9 N, and the central difference of the energy along each axis is the pull within 1e-6 N.
    let step_s = 1.0 / 240.0;
    let undamped = PullLaw {
        far_n: 1.0,
        mass_kg: 0.01,
        ..PullLaw::plain(1000.0)
    };
    let along = dvec3(0.6, 0.0, 0.8);
    for (start_m, damping_ns_m) in [(0.06, 1.0), (0.002, 2.0 * 10.0_f64.sqrt())] {
        let mut law = undamped;
        law.begin_step(along * start_m, step_s);
        let gap = along * (start_m - 0.001);
        let want = undamped.pull(gap) - along * (damping_ns_m * 0.001 / step_s);
        let off = (law.pull(gap) - want).length();
        assert!(off < 1e-9, "from {start_m} m: off by {off} N");
        for axis in DVec3::AXES {
            let slope = (law.energy(gap + H * axis) - law.energy(gap - H * axis)) / (2.0 * H);
            let off = (slope - law.pull(gap).dot(axis)).abs();
            assert!(off < 1e-6, "from {start_m} m, {axis}: off by {off} N");
        }
    }
}
