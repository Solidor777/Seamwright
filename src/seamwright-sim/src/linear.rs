// SPDX-License-Identifier: GPL-3.0-only
//! A symmetric block-sparse matrix of 3 by 3 blocks and its preconditioned conjugate gradient
//! solve.
//!
//! Source: Shewchuk 1994, "An introduction to the conjugate gradient method without the
//! agonizing pain", with the preconditioned form. The preconditioner is block Jacobi: the
//! inverse of each vertex's diagonal block, which is cheap and keeps the three coordinates of a
//! vertex coupled.

use glam::{DMat3, DVec3};

/// A symmetric matrix of 3 by 3 blocks with one block row per vertex. The diagonal blocks are
/// dense; an off-diagonal block is stored once, for the pair with the smaller index first, and
/// its transpose is implied.
pub(crate) struct BlockMatrix {
    /// The diagonal block of each vertex.
    diagonal: Vec<DMat3>,
    /// The (row, column) pairs with row < column, sorted, one per stored off-diagonal block.
    pairs: Vec<(u32, u32)>,
    /// The block of each entry of `pairs`, at row `pairs[i].0` and column `pairs[i].1`.
    blocks: Vec<DMat3>,
}

impl BlockMatrix {
    /// A zero matrix of `vertices` block rows whose off-diagonal blocks sit at `pairs`. A pair
    /// may be given in either order, any number of times; the diagonal is always present.
    pub(crate) fn new(vertices: usize, pairs: &[(u32, u32)]) -> BlockMatrix {
        let mut sorted: Vec<(u32, u32)> = pairs
            .iter()
            .filter(|(a, b)| a != b)
            .map(|&(a, b)| (a.min(b), a.max(b)))
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        BlockMatrix {
            diagonal: vec![DMat3::ZERO; vertices],
            blocks: vec![DMat3::ZERO; sorted.len()],
            pairs: sorted,
        }
    }

    /// Adds `block` at block row `row` and block column `column`; the mirrored block follows by
    /// symmetry. Panics when the off-diagonal pair was not declared in `new`.
    pub(crate) fn add(&mut self, row: u32, column: u32, block: DMat3) {
        if row == column {
            self.diagonal[row as usize] += block;
            return;
        }
        let (key, block) = if row < column {
            ((row, column), block)
        } else {
            ((column, row), block.transpose())
        };
        let slot = self
            .pairs
            .binary_search(&key)
            .expect("the off-diagonal pair is declared when the matrix is built");
        self.blocks[slot] += block;
    }

    /// Writes the product of the matrix and `x` into `out`.
    pub(crate) fn multiply(&self, x: &[DVec3], out: &mut [DVec3]) {
        for ((o, d), v) in out.iter_mut().zip(&self.diagonal).zip(x) {
            *o = *d * *v;
        }
        for (&(i, j), b) in self.pairs.iter().zip(&self.blocks) {
            let (i, j) = (i as usize, j as usize);
            out[i] += *b * x[j];
            out[j] += b.transpose() * x[i];
        }
    }
}

/// How a conjugate gradient solve ended.
pub(crate) struct PcgReport {
    /// The number of iterations that ran.
    pub(crate) iterations: usize,
    /// Whether the residual met the tolerance.
    pub(crate) converged: bool,
}

/// The Euclidean norm of a stacked vector.
fn norm(v: &[DVec3]) -> f64 {
    v.iter().map(|a| a.length_squared()).sum::<f64>().sqrt()
}

/// The dot product of two stacked vectors.
fn dot(a: &[DVec3], b: &[DVec3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x.dot(*y)).sum()
}

/// Solves `matrix * x = rhs` for the free rows by preconditioned conjugate gradients, starting
/// from the values in `x`. A row with `fixed` set is not solved for: it keeps its value in `x`, which
/// enters the free rows' equations as a known value. The solve stops when the residual norm over the free rows is at most `tolerance`
/// times the norm of `rhs` over the free rows, or after `max_iterations` iterations.
pub(crate) fn pcg(
    matrix: &BlockMatrix,
    rhs: &[DVec3],
    fixed: &[bool],
    x: &mut [DVec3],
    tolerance: f64,
    max_iterations: usize,
) -> PcgReport {
    let n = rhs.len();
    let inverse: Vec<DMat3> = matrix
        .diagonal
        .iter()
        .zip(fixed)
        .map(|(d, &f)| if f { DMat3::ZERO } else { d.inverse() })
        .collect();
    let precondition = |r: &[DVec3], z: &mut [DVec3]| {
        for ((z, m), r) in z.iter_mut().zip(&inverse).zip(r) {
            *z = *m * *r;
        }
    };
    let mask = |v: &mut [DVec3]| {
        for (v, &f) in v.iter_mut().zip(fixed) {
            if f {
                *v = DVec3::ZERO;
            }
        }
    };
    let mut free_rhs = rhs.to_vec();
    mask(&mut free_rhs);
    let target = tolerance * norm(&free_rhs);

    let mut r = vec![DVec3::ZERO; n];
    matrix.multiply(x, &mut r);
    for (r, b) in r.iter_mut().zip(&free_rhs) {
        *r = *b - *r;
    }
    mask(&mut r);
    let mut z = vec![DVec3::ZERO; n];
    precondition(&r, &mut z);
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let mut q = vec![DVec3::ZERO; n];
    for iteration in 0..max_iterations {
        if norm(&r) <= target {
            return PcgReport {
                iterations: iteration,
                converged: true,
            };
        }
        matrix.multiply(&p, &mut q);
        mask(&mut q);
        let alpha = rz / dot(&p, &q);
        for i in 0..n {
            x[i] += alpha * p[i];
            r[i] -= alpha * q[i];
        }
        precondition(&r, &mut z);
        let rz_next = dot(&r, &z);
        let beta = rz_next / rz;
        rz = rz_next;
        for i in 0..n {
            p[i] = z[i] + beta * p[i];
        }
    }
    PcgReport {
        iterations: max_iterations,
        converged: norm(&r) <= target,
    }
}

#[cfg(test)]
mod tests;
