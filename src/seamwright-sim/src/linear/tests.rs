// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the block matrix and the preconditioned conjugate gradient solve.

use std::sync::Arc;

use super::{BlockMatrix, BlockSlot, SymmetricGaussSeidel, pcg, sorted_pairs};
use crate::fixtures::{in_pools, vector_bits};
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
    let report = pcg(&chain(), &b, &mut x, 1e-12, 200);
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
    let stopped = pcg(&chain(), &b, &mut x, 1e-12, 1);
    assert_eq!(stopped.iterations, 1);
    assert!(!stopped.converged);

    let mut decoupled = BlockMatrix::new(N, &[]);
    for i in 0..N {
        decoupled.add(i as u32, i as u32, diagonal_block(i));
    }
    let mut y = vec![DVec3::ZERO; N];
    let exact = pcg(&decoupled, &b, &mut y, 1e-10, 50);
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
fn adding_at_a_stored_slot_matches_adding_by_row_and_column() {
    // Pass: a block added at the slot its row and column were given equals, bit for bit, the block
    // added by row and column, for every row and column of a full 4 by 4 pattern.
    let pairs: Vec<(u32, u32)> = (0..4u32)
        .flat_map(|i| (i + 1..4).map(move |j| (i, j)))
        .collect();
    let mut by_row = BlockMatrix::new(4, &pairs);
    let mut by_slot = BlockMatrix::new(4, &pairs);
    let pattern = Arc::clone(&by_slot.pattern);
    for row in 0..4u32 {
        for column in 0..4u32 {
            let block = link_block((3 * row + column) as usize);
            by_row.add(row, column, block);
            by_slot.add_at(pattern.slot(row, column), block);
        }
    }
    assert_eq!(by_slot.entry_bits(), by_row.entry_bits());
    assert_eq!(pattern.slot(2, 2), BlockSlot::Diagonal(2));
    assert!(matches!(pattern.slot(3, 1), BlockSlot::Lower(_)));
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

/// The product of `matrix` and `x` by the plain loop over the stored pairs, on one thread: each
/// row's diagonal block, then each pair's block to its row and its transpose to its column.
fn product_over_pairs(matrix: &BlockMatrix, x: &[DVec3], out: &mut [DVec3]) {
    for ((o, d), v) in out.iter_mut().zip(&matrix.diagonal).zip(x) {
        *o = *d * *v;
    }
    for (&(i, j), b) in matrix.pattern.pairs.iter().zip(&matrix.blocks) {
        let (i, j) = (i as usize, j as usize);
        out[i] += *b * x[j];
        out[j] += b.transpose() * x[i];
    }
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
fn the_row_product_matches_the_product_over_stored_pairs() {
    // Pass: the product of the grid matrix and the grid vector equals, bit for bit, the product
    // by the plain loop over the stored pairs.
    let (matrix, x) = (grid_matrix(), grid_vector());
    let (mut out, mut want) = (vec![DVec3::ZERO; x.len()], vec![DVec3::ZERO; x.len()]);
    matrix.multiply(&x, &mut out);
    product_over_pairs(&matrix, &x, &mut want);
    assert_eq!(vector_bits(&out), vector_bits(&want));
}

#[test]
fn the_row_product_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    // Pass: the product is equal bit for bit whether its tasks run in a pool of one, two or seven
    // threads.
    let runs = in_pools(|| {
        let (matrix, x) = (grid_matrix(), grid_vector());
        let mut out = vec![DVec3::ZERO; x.len()];
        matrix.multiply(&x, &mut out);
        vector_bits(&out)
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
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
