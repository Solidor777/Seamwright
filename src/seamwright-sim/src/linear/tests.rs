// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the block matrix and the preconditioned conjugate gradient solve.

use super::{BlockMatrix, SymmetricGaussSeidel, pcg};
use glam::{DMat3, DVec3, dvec3};

/// The number of vertices of the chain system.
const N: usize = 6;

/// The diagonal block of vertex `i`: symmetric and dominant.
fn diagonal_block(i: usize) -> DMat3 {
    let s = 1.0 + i as f64;
    DMat3::from_cols(
        dvec3(6.0 + s, 0.5, 0.2),
        dvec3(0.5, 7.0, 0.3 * s),
        dvec3(0.2, 0.3 * s, 8.0),
    )
}

/// The block joining vertex `i` to vertex `i + 1`: not symmetric, so the mirrored block matters.
fn link_block(i: usize) -> DMat3 {
    let s = 1.0 + i as f64;
    DMat3::from_cols(
        dvec3(-1.0, 0.2, 0.0),
        dvec3(0.1 * s, -1.5, 0.3),
        dvec3(0.0, 0.4, -0.8),
    )
}

/// The chain matrix as a block matrix.
fn chain() -> BlockMatrix {
    let pairs: Vec<(u32, u32)> = (0..N as u32 - 1).map(|i| (i, i + 1)).collect();
    let mut m = BlockMatrix::new(N, &pairs);
    for i in 0..N {
        m.add(i as u32, i as u32, diagonal_block(i));
    }
    for i in 0..N - 1 {
        m.add(i as u32, i as u32 + 1, link_block(i));
    }
    m
}

/// The same matrix as a dense 3N by 3N array.
fn dense() -> Vec<Vec<f64>> {
    let mut a = vec![vec![0.0; 3 * N]; 3 * N];
    let mut put = |row: usize, col: usize, b: DMat3| {
        for r in 0..3 {
            for c in 0..3 {
                a[3 * row + r][3 * col + c] += b.col(c)[r];
            }
        }
    };
    for i in 0..N {
        put(i, i, diagonal_block(i));
    }
    for i in 0..N - 1 {
        put(i, i + 1, link_block(i));
        put(i + 1, i, link_block(i).transpose());
    }
    a
}

/// A right-hand side with a different value at every row.
fn rhs() -> Vec<DVec3> {
    (0..N)
        .map(|i| dvec3(1.0 + i as f64, 2.0 - 0.5 * i as f64, 0.25 * (i * i) as f64))
        .collect()
}

/// Solves the dense system by Gaussian elimination with partial pivoting.
fn dense_solve(mut a: Vec<Vec<f64>>, b: &[DVec3]) -> Vec<f64> {
    let n = 3 * N;
    let mut rhs: Vec<f64> = b.iter().flat_map(|v| [v.x, v.y, v.z]).collect();
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap();
        a.swap(col, pivot);
        rhs.swap(col, pivot);
        for row in col + 1..n {
            let f = a[row][col] / a[col][col];
            let pivot_row = a[col].clone();
            for (entry, p) in a[row][col..].iter_mut().zip(&pivot_row[col..]) {
                *entry -= f * p;
            }
            rhs[row] -= f * rhs[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let tail: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (rhs[row] - tail) / a[row][row];
    }
    x
}

#[test]
fn block_matrix_multiply_matches_the_dense_product() {
    let x = rhs();
    let mut out = vec![DVec3::ZERO; N];
    chain().multiply(&x, &mut out);
    let a = dense();
    let flat: Vec<f64> = x.iter().flat_map(|v| [v.x, v.y, v.z]).collect();
    for row in 0..3 * N {
        let expected: f64 = (0..3 * N).map(|k| a[row][k] * flat[k]).sum();
        assert!((out[row / 3][row % 3] - expected).abs() < 1e-12);
    }
}

#[test]
fn pcg_solves_a_small_spd_system() {
    let b = rhs();
    let mut x = vec![DVec3::ZERO; N];
    let report = pcg(&chain(), &b, &[false; N], &mut x, 1e-12, 200);
    assert!(report.converged);
    let expected = dense_solve(dense(), &b);
    for (i, v) in x.iter().enumerate() {
        for c in 0..3 {
            assert!((v[c] - expected[3 * i + c]).abs() < 1e-8);
        }
    }
}

#[test]
fn pcg_keeps_fixed_rows_unchanged() {
    let b = rhs();
    let mut fixed = [false; N];
    fixed[0] = true;
    fixed[3] = true;
    let held = dvec3(0.5, -0.25, 0.125);
    let mut x = vec![DVec3::ZERO; N];
    x[0] = held;
    x[3] = held;
    let report = pcg(&chain(), &b, &fixed, &mut x, 1e-12, 200);
    assert!(report.converged);
    assert_eq!(x[0], held);
    assert_eq!(x[3], held);
    let mut product = vec![DVec3::ZERO; N];
    chain().multiply(&x, &mut product);
    for i in [1, 2, 4, 5] {
        assert!((product[i] - b[i]).length() < 1e-8);
    }
}

#[test]
fn pcg_reports_its_iterations_and_convergence() {
    let b = rhs();
    let mut x = vec![DVec3::ZERO; N];
    let stopped = pcg(&chain(), &b, &[false; N], &mut x, 1e-12, 1);
    assert_eq!(stopped.iterations, 1);
    assert!(!stopped.converged);

    let mut decoupled = BlockMatrix::new(N, &[]);
    for i in 0..N {
        decoupled.add(i as u32, i as u32, diagonal_block(i));
    }
    let mut y = vec![DVec3::ZERO; N];
    let exact = pcg(&decoupled, &b, &[false; N], &mut y, 1e-10, 50);
    assert!(exact.converged);
    assert_eq!(exact.iterations, 1);
}

/// A 4-vertex matrix with every off-diagonal pair stored and dense blocks, symmetric positive
/// definite by diagonal dominance.
fn full_matrix() -> BlockMatrix {
    let pairs: Vec<(u32, u32)> = (0..4u32)
        .flat_map(|i| (i + 1..4).map(move |j| (i, j)))
        .collect();
    let mut m = BlockMatrix::new(4, &pairs);
    for i in 0..4 {
        m.add(
            i,
            i,
            diagonal_block(i as usize) + DMat3::from_diagonal(DVec3::splat(10.0)),
        );
    }
    for &(i, j) in &pairs {
        m.add(i, j, link_block((i + j) as usize));
    }
    m
}

#[test]
fn the_symmetric_gauss_seidel_preconditioner_is_symmetric() {
    let matrix = full_matrix();
    let fixed = [false, false, false, true];
    let sgs = SymmetricGaussSeidel::new(&matrix, &fixed);
    let apply = |row: usize, axis: usize| {
        let mut r = vec![DVec3::ZERO; 4];
        r[row][axis] = 1.0;
        let mut z = vec![DVec3::ZERO; 4];
        sgs.apply(&r, &mut z);
        z
    };
    let mut entries = Vec::new();
    for (i, a) in (0..3).flat_map(|i| (0..3).map(move |a| (i, a))) {
        for (j, b) in (0..3).flat_map(|j| (0..3).map(move |b| (j, b))) {
            let ij = apply(j, b)[i][a];
            let ji = apply(i, a)[j][b];
            entries.push((ij, ji));
        }
    }
    let largest = entries.iter().map(|e| e.0.abs()).fold(0.0, f64::max);
    assert!(largest > 0.0);
    for (ij, ji) in entries {
        assert!((ij - ji).abs() <= 1e-12 * largest, "{ij} against {ji}");
    }
}

#[test]
fn the_preconditioner_is_zero_on_fixed_rows() {
    let matrix = full_matrix();
    let fixed = [false, true, false, true];
    let sgs = SymmetricGaussSeidel::new(&matrix, &fixed);
    let r = vec![dvec3(1.0, 2.0, 3.0); 4];
    let mut z = vec![dvec3(9.0, 9.0, 9.0); 4];
    sgs.apply(&r, &mut z);
    assert_eq!(z[1], DVec3::ZERO);
    assert_eq!(z[3], DVec3::ZERO);
    assert!(z[0] != DVec3::ZERO && z[2] != DVec3::ZERO);
}
