// SPDX-License-Identifier: GPL-3.0-only
//! A symmetric block-sparse matrix of 3 by 3 blocks and its preconditioned conjugate gradient
//! solve.
//!
//! Source: Shewchuk 1994, "An introduction to the conjugate gradient method without the
//! agonizing pain", with the preconditioned form. The preconditioner is block symmetric
//! Gauss-Seidel on the 3 by 3 blocks (Saad 2003, "Iterative Methods for Sparse Linear Systems",
//! 2nd edition, section 10.2, SSOR with omega = 1): symmetric positive definite whenever the
//! matrix is, so conjugate gradients stay valid; it needs only the inverses of the diagonal
//! blocks, cannot break down as an incomplete factorisation can, and is deterministic.

use glam::{DMat3, DVec3};

/// The off-diagonal block positions of a matrix from vertex pairs given in either order, any number
/// of times: each distinct pair once, smaller index first, ascending. Computed once per solver so a
/// step does not sort the pairs again.
pub(crate) fn sorted_pairs(pairs: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut sorted: Vec<(u32, u32)> = pairs
        .iter()
        .filter(|(a, b)| a != b)
        .map(|&(a, b)| (a.min(b), a.max(b)))
        .collect();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
}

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
    /// A zero matrix of `vertices` block rows whose off-diagonal blocks sit at `pairs`, which must
    /// come from `sorted_pairs`: ascending, each pair once with the smaller index first. The diagonal
    /// is always present.
    pub(crate) fn new(vertices: usize, pairs: &[(u32, u32)]) -> BlockMatrix {
        BlockMatrix {
            diagonal: vec![DMat3::ZERO; vertices],
            blocks: vec![DMat3::ZERO; pairs.len()],
            pairs: pairs.to_vec(),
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

/// The block symmetric Gauss-Seidel preconditioner of the free rows of a matrix with diagonal
/// blocks D, strictly lower blocks L and strictly upper blocks U = L^T:
/// M = (D + L) D^-1 (D + U). Applying M^-1 is a forward block sweep then a backward block sweep.
/// A fixed row and every block in a fixed column are left out, so the preconditioner acts on the
/// free-row submatrix.
pub(crate) struct SymmetricGaussSeidel {
    /// The inverse of each diagonal block; zero for a fixed row.
    inverse: Vec<DMat3>,
    /// Whether each row is fixed.
    fixed: Vec<bool>,
    /// Row `i` owns `lower[lower_start[i]..lower_start[i + 1]]`.
    lower_start: Vec<usize>,
    /// The (column, block) pairs with column < row, by row, then by ascending column.
    lower: Vec<(u32, DMat3)>,
    /// Row `i` owns `upper[upper_start[i]..upper_start[i + 1]]`.
    upper_start: Vec<usize>,
    /// The (column, block) pairs with column > row, by row, then by ascending column.
    upper: Vec<(u32, DMat3)>,
}

impl SymmetricGaussSeidel {
    /// The preconditioner of the free rows of `matrix`; a row with `fixed` set is excluded.
    pub(crate) fn new(matrix: &BlockMatrix, fixed: &[bool]) -> SymmetricGaussSeidel {
        let n = matrix.diagonal.len();
        let kept = |&&(i, j): &&(u32, u32)| !fixed[i as usize] && !fixed[j as usize];
        let mut lower_start = vec![0usize; n + 1];
        let mut upper_start = vec![0usize; n + 1];
        for &(i, j) in matrix.pairs.iter().filter(kept) {
            upper_start[i as usize + 1] += 1;
            lower_start[j as usize + 1] += 1;
        }
        for i in 0..n {
            lower_start[i + 1] += lower_start[i];
            upper_start[i + 1] += upper_start[i];
        }
        let mut lower = vec![(0, DMat3::ZERO); lower_start[n]];
        let mut upper = vec![(0, DMat3::ZERO); upper_start[n]];
        let mut lower_next = lower_start.clone();
        let mut upper_next = upper_start.clone();
        // Pairs are sorted by (row, column), so each row's entries fill in ascending column order.
        for (&(i, j), block) in matrix.pairs.iter().zip(&matrix.blocks) {
            if fixed[i as usize] || fixed[j as usize] {
                continue;
            }
            upper[upper_next[i as usize]] = (j, *block);
            upper_next[i as usize] += 1;
            lower[lower_next[j as usize]] = (i, block.transpose());
            lower_next[j as usize] += 1;
        }
        let inverse = matrix
            .diagonal
            .iter()
            .zip(fixed)
            .map(|(d, &f)| if f { DMat3::ZERO } else { d.inverse() })
            .collect();
        SymmetricGaussSeidel {
            inverse,
            fixed: fixed.to_vec(),
            lower_start,
            lower,
            upper_start,
            upper,
        }
    }

    /// Writes `M^-1 r` over the free rows into `z`; the fixed rows of `z` are zero.
    pub(crate) fn apply(&self, r: &[DVec3], z: &mut [DVec3]) {
        let n = r.len();
        // Forward sweep: solve (D + L) u = r, storing u in z.
        for i in 0..n {
            if self.fixed[i] {
                z[i] = DVec3::ZERO;
                continue;
            }
            let mut sum = r[i];
            for &(j, block) in &self.lower[self.lower_start[i]..self.lower_start[i + 1]] {
                sum -= block * z[j as usize];
            }
            z[i] = self.inverse[i] * sum;
        }
        // Backward sweep: z = u - D^-1 U z, from the last row up.
        for i in (0..n).rev() {
            if self.fixed[i] {
                continue;
            }
            let mut sum = DVec3::ZERO;
            for &(j, block) in &self.upper[self.upper_start[i]..self.upper_start[i + 1]] {
                sum += block * z[j as usize];
            }
            z[i] -= self.inverse[i] * sum;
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
    let preconditioner = SymmetricGaussSeidel::new(matrix, fixed);
    let precondition = |r: &[DVec3], z: &mut [DVec3]| preconditioner.apply(r, z);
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
