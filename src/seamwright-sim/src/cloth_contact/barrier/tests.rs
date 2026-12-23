// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the cubic barrier's stiffness and edge gradient.

use glam::{DMat3, DVec3, dvec3};

use super::{compute_edge_gradient, compute_stiffness};
use crate::cloth_contact::cubic;
use crate::linear::BlockMatrix;

/// The barrier offset used by the tests, metres.
const OFFSET_M: f64 = 1e-3;

/// The barrier width used by the tests, metres.
const GHAT_M: f64 = 1e-3;

/// A zero elastic matrix over two vertices joined by a pattern pair.
fn two_vertices() -> BlockMatrix {
    BlockMatrix::new(2, &[(0, 1)])
}

#[test]
fn two_free_vertices_get_their_mean_mass_over_the_gap_squared() {
    // Pass: a point-point pair with weights (1, -1), masses 2e-3 kg and 4e-3 kg, a zero elastic
    // matrix, a gap vector of 1.5 mm and an offset of 1 mm has the stiffness
    // (2e-3 + 4e-3) / (2 (0.5e-3)^2) within 1e-12 relative.
    let e = dvec3(0.0, 1.5e-3, 0.0);
    let k = compute_stiffness(
        &[0, 1],
        &[1.0, -1.0],
        &[2e-3, 4e-3],
        &two_vertices(),
        e,
        OFFSET_M,
    );
    let want = (2e-3 + 4e-3) / (2.0 * 0.5e-3 * 0.5e-3);
    assert!((k - want).abs() <= 1e-12 * want, "{k} against {want}");
}

#[test]
fn the_cloth_stiffness_between_the_pair_adds_to_the_stiffness() {
    // Pass: with the elastic block 100 I N/m on (0, 0) and (1, 1) and -100 I on (0, 1), the stiffness
    // of the same pair grows by (100 + 100 + 2 * 100) / 2 = 200 N/m, within 1e-9 relative.
    let e = dvec3(0.0, 1.5e-3, 0.0);
    let k100 = DMat3::from_diagonal(DVec3::splat(100.0));
    let mut elastic = two_vertices();
    elastic.add(0, 0, k100);
    elastic.add(1, 1, k100);
    elastic.add(0, 1, -k100);
    let masses = [2e-3, 4e-3];
    let free = compute_stiffness(&[0, 1], &[1.0, -1.0], &masses, &two_vertices(), e, OFFSET_M);
    let held = compute_stiffness(&[0, 1], &[1.0, -1.0], &masses, &elastic, e, OFFSET_M);
    assert!(
        (held - free - 200.0).abs() <= 1e-9 * (free + 200.0),
        "{held} against {free}"
    );
}

#[test]
fn a_gap_at_or_below_the_offset_gives_zero_stiffness() {
    // Pass: gap vectors of 1 mm and of 0.5 mm with an offset of 1 mm give stiffness 0, with no panic.
    for length in [1e-3, 0.5e-3] {
        let e = dvec3(0.0, length, 0.0);
        let k = compute_stiffness(
            &[0, 1],
            &[1.0, -1.0],
            &[2e-3, 4e-3],
            &two_vertices(),
            e,
            OFFSET_M,
        );
        assert_eq!(k, 0.0);
    }
}

#[test]
fn the_edge_gradient_matches_a_finite_difference_of_the_energy() {
    // Pass: at a gap vector of (0.3, 1.2, 0.1) mm, the central difference over 1e-8 m of the cubic
    // energy of |e| less the offset, along each axis, matches the edge gradient within 1e-6 relative.
    let e = dvec3(0.3e-3, 1.2e-3, 0.1e-3);
    let delta = 1e-8;
    let energy = |e: DVec3| cubic::energy(e.length() - OFFSET_M, GHAT_M);
    let gradient = compute_edge_gradient(e, OFFSET_M, GHAT_M);
    for axis in 0..3 {
        let mut shift = DVec3::ZERO;
        shift[axis] = delta;
        let slope = (energy(e + shift) - energy(e - shift)) / (2.0 * delta);
        assert!(
            (slope - gradient[axis]).abs() <= 1e-6 * gradient[axis].abs(),
            "axis {axis}: {slope} against {}",
            gradient[axis]
        );
    }
}
