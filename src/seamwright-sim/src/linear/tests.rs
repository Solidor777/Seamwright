// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the block matrix and the preconditioned conjugate gradient solve.

use std::ops::Range;
use std::slice::from_ref;
use std::sync::Arc;

use super::{BlockMatrix, BlockSlot, SymmetricGaussSeidel, pcg, sorted_pairs};
use crate::fixtures::vector_bits;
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

/// Every vertex of the chain as one body.
const WHOLE: Range<usize> = 0..N;

#[test]
fn pcg_solves_a_small_spd_system() {
    let b = rhs();
    let mut x = vec![DVec3::ZERO; N];
    let report = pcg(&chain(), &b, &mut x, from_ref(&WHOLE), 1e-12, 200);
    assert!(report.converged);
    let expected = dense_solve(dense(), &b);
    for (i, v) in x.iter().enumerate() {
        for c in 0..3 {
            assert!((v[c] - expected[3 * i + c]).abs() < 1e-8);
        }
    }
}

#[test]
fn pcg_reports_its_iterations_and_convergence() {
    let b = rhs();
    let mut x = vec![DVec3::ZERO; N];
    let stopped = pcg(&chain(), &b, &mut x, from_ref(&WHOLE), 1e-12, 1);
    assert_eq!(stopped.iterations, 1);
    assert!(!stopped.converged);

    let mut decoupled = BlockMatrix::new(N, &[]);
    for i in 0..N {
        decoupled.add(i as u32, i as u32, diagonal_block(i));
    }
    let mut y = vec![DVec3::ZERO; N];
    let exact = pcg(&decoupled, &b, &mut y, from_ref(&WHOLE), 1e-10, 50);
    assert!(exact.converged);
    assert_eq!(exact.iterations, 1);
}

/// The chain matrix with a pair block between its first and its last vertex, and the same matrix as
/// a dense array. The pair block and the middle link join the bodies of `HALVES`.
fn closed_chain() -> (BlockMatrix, Vec<Vec<f64>>) {
    let (mut matrix, mut a) = (chain(), dense());
    let block = link_block(2);
    matrix.add_pair_block(0, N as u32 - 1, block);
    for (r, c) in (0..3).flat_map(|r| (0..3).map(move |c| (r, c))) {
        a[r][3 * (N - 1) + c] += block.col(c)[r];
        a[3 * (N - 1) + c][r] += block.col(c)[r];
    }
    (matrix, a)
}

/// The first and the second half of the chain as two bodies.
const HALVES: [Range<usize>; 2] = [0..N / 2, N / 2..N];

#[test]
fn pcg_over_two_joined_bodies_solves_to_the_dense_solution() {
    // Pass: the solve over two bodies that a pattern block and a pair block join converges at a
    // tolerance of 1e-12 to the solution of Gaussian elimination, within 1e-8.
    let (matrix, a) = closed_chain();
    let b = rhs();
    let mut x = vec![DVec3::ZERO; N];
    let report = pcg(&matrix, &b, &mut x, &HALVES, 1e-12, 200);
    assert!(report.converged);
    let expected = dense_solve(a, &b);
    for (i, v) in x.iter().enumerate() {
        for c in 0..3 {
            assert!((v[c] - expected[3 * i + c]).abs() < 1e-8);
        }
    }
}

#[test]
fn a_solve_stopped_early_leaves_no_net_residual_on_any_body() {
    // Pass: a solve over two joined bodies stopped after 0, 1 and 3 iterations leaves a residual
    // whose sum over each body is below 1e-12 of the right-hand side's norm, while the residual
    // itself is above 1e-6 of it.
    let (matrix, _) = closed_chain();
    let b = rhs();
    let size = super::norm(&b);
    for iterations in [0, 1, 3] {
        let mut x = vec![DVec3::ZERO; N];
        pcg(&matrix, &b, &mut x, &HALVES, 1e-12, iterations);
        let mut product = vec![DVec3::ZERO; N];
        matrix.multiply(&x, &mut product);
        let residual: Vec<DVec3> = b.iter().zip(&product).map(|(b, p)| *b - *p).collect();
        assert!(super::norm(&residual) > 1e-6 * size, "{iterations}: solved");
        for body in HALVES {
            let net: DVec3 = residual[body.clone()].iter().sum();
            assert!(
                net.length() < 1e-12 * size,
                "{iterations} iterations: net residual {net} on {body:?}"
            );
        }
    }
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
    let sgs = SymmetricGaussSeidel::new(&matrix);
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
fn blocks_added_below_the_diagonal_match_the_dense_matrix() {
    // Pass: the chain matrix built by adding, for each link, the transposed block at the row
    // below the diagonal (by row and column, and at the slot the pattern gives that row and
    // column) multiplies a vector to the product of the dense matrix within 1e-12, and the two
    // ways of adding store the same bits. A block stored without its transpose fails the product:
    // the link blocks are not symmetric.
    let pairs: Vec<(u32, u32)> = (0..N as u32 - 1).map(|i| (i, i + 1)).collect();
    let mut by_row = BlockMatrix::new(N, &pairs);
    let mut by_slot = BlockMatrix::new(N, &pairs);
    let pattern = Arc::clone(&by_slot.pattern);
    for i in 0..N as u32 {
        by_row.add(i, i, diagonal_block(i as usize));
        by_slot.add_at(pattern.slot(i, i), diagonal_block(i as usize));
    }
    for i in 0..N as u32 - 1 {
        let below = link_block(i as usize).transpose();
        by_row.add(i + 1, i, below);
        by_slot.add_at(pattern.slot(i + 1, i), below);
    }
    let x = rhs();
    let mut out = vec![DVec3::ZERO; N];
    by_slot.multiply(&x, &mut out);
    let a = dense();
    let flat: Vec<f64> = x.iter().flat_map(|v| [v.x, v.y, v.z]).collect();
    for row in 0..3 * N {
        let expected: f64 = (0..3 * N).map(|k| a[row][k] * flat[k]).sum();
        assert!(
            (out[row / 3][row % 3] - expected).abs() < 1e-12,
            "row {row}"
        );
    }
    assert_eq!(by_slot.entry_bits(), by_row.entry_bits());
    assert_eq!(pattern.slot(2, 2), BlockSlot::Diagonal(2));
    assert!(matches!(pattern.slot(3, 2), BlockSlot::Lower(_)));
}

/// The side of the grid system, vertices.
const GRID: u32 = 20;

/// A matrix over a 20 by 20 grid of vertices, vertex `20 * r + c`, each joined to the vertex on
/// its right, the one below it and the one diagonally below right: dominant diagonal blocks and
/// link blocks that are not symmetric.
fn grid_matrix() -> BlockMatrix {
    let mut pairs = Vec::new();
    for r in 0..GRID {
        for c in 0..GRID {
            let i = GRID * r + c;
            if c + 1 < GRID {
                pairs.push((i, i + 1));
            }
            if r + 1 < GRID {
                pairs.push((i, i + GRID));
            }
            if c + 1 < GRID && r + 1 < GRID {
                pairs.push((i, i + GRID + 1));
            }
        }
    }
    let pairs = sorted_pairs(&pairs);
    let mut matrix = BlockMatrix::new((GRID * GRID) as usize, &pairs);
    for i in 0..GRID * GRID {
        let diagonal = diagonal_block(i as usize) + DMat3::from_diagonal(DVec3::splat(20.0));
        matrix.add(i, i, diagonal);
    }
    for &(i, j) in &pairs {
        matrix.add(i, j, link_block((i + j) as usize));
    }
    matrix
}

/// A vector over the grid whose elements all differ.
fn grid_vector() -> Vec<DVec3> {
    (0..GRID * GRID)
        .map(|i| {
            dvec3(
                1.0 + 0.01 * i as f64,
                2.0 - 0.003 * i as f64,
                (i % 7) as f64,
            )
        })
        .collect()
}

/// The block symmetric Gauss-Seidel preconditioner of `matrix` applied to `r`, with each row's
/// neighbour lists built from the stored pairs on this call: a forward sweep, then a backward one.
fn sweeps_oracle(matrix: &BlockMatrix, r: &[DVec3]) -> Vec<DVec3> {
    let n = matrix.diagonal.len();
    let mut lower: Vec<Vec<(usize, DMat3)>> = vec![Vec::new(); n];
    let mut upper: Vec<Vec<(usize, DMat3)>> = vec![Vec::new(); n];
    for (&(i, j), block) in matrix.pattern.pairs.iter().zip(&matrix.blocks) {
        upper[i as usize].push((j as usize, *block));
        lower[j as usize].push((i as usize, block.transpose()));
    }
    let inverse: Vec<DMat3> = matrix.diagonal.iter().map(|d| d.inverse()).collect();
    let mut z = vec![DVec3::ZERO; n];
    for i in 0..n {
        let mut sum = r[i];
        for &(j, block) in &lower[i] {
            sum -= block * z[j];
        }
        z[i] = inverse[i] * sum;
    }
    for i in (0..n).rev() {
        let mut sum = DVec3::ZERO;
        for &(j, block) in &upper[i] {
            sum += block * z[j];
        }
        z[i] -= inverse[i] * sum;
    }
    z
}

#[test]
fn the_pattern_lists_each_rows_neighbours_by_ascending_column() {
    // Pass: the vertex at row 1, column 1 of the grid lists the three neighbours before it and
    // the three after it, each by ascending column.
    let matrix = grid_matrix();
    let p = &matrix.pattern;
    let row = 21;
    let lower: Vec<u32> = p.lower[p.lower_start[row]..p.lower_start[row + 1]]
        .iter()
        .map(|e| e.0)
        .collect();
    let upper: Vec<u32> = p.upper[p.upper_start[row]..p.upper_start[row + 1]]
        .iter()
        .map(|e| e.0)
        .collect();
    assert_eq!(lower, [0, 1, 20]);
    assert_eq!(upper, [22, 41, 42]);
}

#[test]
fn the_sweeps_match_the_sweeps_over_lists_built_on_each_call() {
    // Pass: the preconditioner applied to the grid vector equals, bit for bit, the two sweeps over
    // neighbour lists built from the stored pairs.
    let (matrix, r) = (grid_matrix(), grid_vector());
    let mut z = vec![DVec3::ZERO; r.len()];
    SymmetricGaussSeidel::new(&matrix).apply(&r, &mut z);
    assert_eq!(vector_bits(&z), vector_bits(&sweeps_oracle(&matrix, &r)));
}

/// A matrix of 5 block rows with pattern pairs (0, 1) and (1, 2): a distinct dominant block on each
/// diagonal and on each pattern pair.
fn five() -> BlockMatrix {
    let mut m = BlockMatrix::new(5, &[(0, 1), (1, 2)]);
    for i in 0..5 {
        m.add(i as u32, i as u32, diagonal_block(i));
    }
    m.add(0, 1, link_block(0));
    m.add(1, 2, link_block(1));
    m
}

/// A block that is neither symmetric nor equal to another of the pair blocks, from `s`.
fn pair_block(s: f64) -> DMat3 {
    DMat3::from_cols(
        dvec3(0.3 * s, -0.1, 0.2),
        dvec3(0.4, 0.2 * s, -0.5),
        dvec3(-0.2, 0.6, 0.1 * s),
    )
}

#[test]
fn a_matrix_with_pair_blocks_multiplies_as_its_dense_form() {
    // Pass: a 5-vertex matrix with fixed blocks on its pattern and the pair blocks (0, 3), (4, 2),
    // (1, 1) and (0, 3) again multiplies a fixed vector as the dense symmetric 15 by 15 matrix does,
    // within 1e-12 relative.
    let mut m = five();
    let mut dense = vec![vec![0.0; 15]; 15];
    let mut put = |row: usize, col: usize, b: DMat3| {
        for r in 0..3 {
            for c in 0..3 {
                dense[3 * row + r][3 * col + c] += b.col(c)[r];
            }
        }
    };
    for i in 0..5 {
        put(i, i, diagonal_block(i));
    }
    put(0, 1, link_block(0));
    put(1, 0, link_block(0).transpose());
    put(1, 2, link_block(1));
    put(2, 1, link_block(1).transpose());
    for (row, column, s) in [(0, 3, 1.0), (4, 2, 2.0), (1, 1, 3.0), (0, 3, 4.0)] {
        m.add_pair_block(row as u32, column as u32, pair_block(s));
        put(row, column, pair_block(s));
        if row != column {
            put(column, row, pair_block(s).transpose());
        }
    }
    let x: Vec<DVec3> = (0..5)
        .map(|i| dvec3(1.0 + i as f64, 2.0 - 0.5 * i as f64, 0.25 * (i * i) as f64))
        .collect();
    let mut out = vec![DVec3::ZERO; 5];
    m.multiply(&x, &mut out);
    let flat: Vec<f64> = x.iter().flat_map(|v| [v.x, v.y, v.z]).collect();
    let want: Vec<f64> = (0..15)
        .map(|row| (0..15).map(|k| dense[row][k] * flat[k]).sum())
        .collect();
    let scale = want.iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    for row in 0..15 {
        assert!(
            (out[row / 3][row % 3] - want[row]).abs() <= 1e-12 * scale,
            "row {row}"
        );
    }
}

#[test]
fn pair_blocks_off_the_diagonal_leave_the_preconditioner_unchanged() {
    // Pass: the preconditioner of a matrix with the off-diagonal pair blocks (0, 3) and (4, 2)
    // applied to one vector gives bit-equal results to the one of the same matrix without them.
    let mut without = five();
    without.add_pair_block(1, 1, pair_block(3.0));
    let mut with = five();
    with.add_pair_block(1, 1, pair_block(3.0));
    with.add_pair_block(0, 3, pair_block(1.0));
    with.add_pair_block(4, 2, pair_block(2.0));
    let r: Vec<DVec3> = (0..5)
        .map(|i| dvec3(1.0 + i as f64, 2.0 - 0.5 * i as f64, 0.25 * (i * i) as f64))
        .collect();
    let mut z_without = vec![DVec3::ZERO; 5];
    let mut z_with = vec![DVec3::ZERO; 5];
    SymmetricGaussSeidel::new(&without).apply(&r, &mut z_without);
    SymmetricGaussSeidel::new(&with).apply(&r, &mut z_with);
    assert_eq!(vector_bits(&z_without), vector_bits(&z_with));
}

#[test]
fn block_reads_a_stored_pair_both_ways_and_zero_outside() {
    // Pass: block(1, 0) is the transpose of block(0, 1), block(0, 4) is zero, find(0, 4) is None and
    // block(2, 2) is the diagonal block.
    let m = five();
    assert_eq!(m.block(0, 1), link_block(0));
    assert_eq!(m.block(1, 0), m.block(0, 1).transpose());
    assert_eq!(m.block(0, 4), DMat3::ZERO);
    assert!(m.pattern.find(0, 4).is_none());
    assert_eq!(m.block(2, 2), diagonal_block(2));
}
