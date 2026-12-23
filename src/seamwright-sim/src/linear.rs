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

use std::sync::Arc;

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

/// Where the blocks of a matrix sit: fixed for the life of a solver, so a position is looked up
/// once and kept.
pub(crate) struct BlockPattern {
    /// The number of block rows.
    vertices: usize,
    /// The (row, column) pairs with row < column, sorted, one per stored off-diagonal block.
    pairs: Vec<(u32, u32)>,
    /// Row `i` owns `lower[lower_start[i]..lower_start[i + 1]]`.
    lower_start: Vec<usize>,
    /// For each row, its neighbours of smaller index by ascending column: the column and the index
    /// of the stored block, whose transpose is the block at that row and column.
    lower: Vec<(u32, usize)>,
    /// Row `i` owns `upper[upper_start[i]..upper_start[i + 1]]`.
    upper_start: Vec<usize>,
    /// For each row, its neighbours of larger index by ascending column: the column and the index
    /// of the stored block at that row and column.
    upper: Vec<(u32, usize)>,
}

/// The position of one block of a matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BlockSlot {
    /// The diagonal block of this row.
    Diagonal(u32),
    /// The stored block at this index, for a row smaller than its column: added as given.
    Upper(usize),
    /// The stored block at this index, for a row larger than its column: added transposed.
    Lower(usize),
}

impl BlockPattern {
    /// The pattern of `vertices` block rows whose off-diagonal blocks sit at `pairs`, which must
    /// come from `sorted_pairs`: ascending, each pair once with the smaller index first. The diagonal
    /// is always present.
    pub(crate) fn new(vertices: usize, pairs: Vec<(u32, u32)>) -> BlockPattern {
        let mut lower_start = vec![0usize; vertices + 1];
        let mut upper_start = vec![0usize; vertices + 1];
        for &(i, j) in &pairs {
            upper_start[i as usize + 1] += 1;
            lower_start[j as usize + 1] += 1;
        }
        for i in 0..vertices {
            lower_start[i + 1] += lower_start[i];
            upper_start[i + 1] += upper_start[i];
        }
        let mut lower = vec![(0, 0); pairs.len()];
        let mut upper = vec![(0, 0); pairs.len()];
        let mut lower_next = lower_start.clone();
        let mut upper_next = upper_start.clone();
        // Pairs are sorted by (row, column), so each row's entries fill in ascending column order.
        for (index, &(i, j)) in pairs.iter().enumerate() {
            upper[upper_next[i as usize]] = (j, index);
            upper_next[i as usize] += 1;
            lower[lower_next[j as usize]] = (i, index);
            lower_next[j as usize] += 1;
        }
        BlockPattern {
            vertices,
            pairs,
            lower_start,
            lower,
            upper_start,
            upper,
        }
    }

    /// The entries of `lower` that row `row` owns.
    fn lower_of(&self, row: usize) -> std::ops::Range<usize> {
        self.lower_start[row]..self.lower_start[row + 1]
    }

    /// The entries of `upper` that row `row` owns.
    fn upper_of(&self, row: usize) -> std::ops::Range<usize> {
        self.upper_start[row]..self.upper_start[row + 1]
    }

    /// The position of the block at block row `row` and block column `column`; none when the
    /// off-diagonal pair is not in the pattern.
    pub(crate) fn find(&self, row: u32, column: u32) -> Option<BlockSlot> {
        if row == column {
            return Some(BlockSlot::Diagonal(row));
        }
        let index = self
            .pairs
            .binary_search(&(row.min(column), row.max(column)))
            .ok()?;
        Some(if row < column {
            BlockSlot::Upper(index)
        } else {
            BlockSlot::Lower(index)
        })
    }

    /// The position of the block at block row `row` and block column `column`. Panics when the
    /// off-diagonal pair is not in the pattern.
    pub(crate) fn slot(&self, row: u32, column: u32) -> BlockSlot {
        self.find(row, column)
            .expect("the off-diagonal pair is declared when the matrix is built")
    }
}

/// A symmetric matrix of 3 by 3 blocks with one block row per vertex. The diagonal blocks are
/// dense; an off-diagonal block is stored once, for the pair with the smaller index first, and
/// its transpose is implied. Blocks at pairs outside the pattern go into a list kept beside it
/// (`add_pair_block`).
pub(crate) struct BlockMatrix {
    /// Where the blocks sit.
    pattern: Arc<BlockPattern>,
    /// The diagonal block of each vertex.
    diagonal: Vec<DMat3>,
    /// The block of each pair of the pattern, at the pair's row and column.
    blocks: Vec<DMat3>,
    /// The blocks added at pairs outside the pattern, in the order added: row, column and the block
    /// at that row and column, whose transpose is implied at the mirrored position.
    pair_blocks: Vec<(u32, u32, DMat3)>,
}

impl BlockMatrix {
    /// A zero matrix over `pattern`.
    pub(crate) fn zeroed(pattern: &Arc<BlockPattern>) -> BlockMatrix {
        BlockMatrix {
            pattern: Arc::clone(pattern),
            diagonal: vec![DMat3::ZERO; pattern.vertices],
            blocks: vec![DMat3::ZERO; pattern.pairs.len()],
            pair_blocks: Vec::new(),
        }
    }

    /// A zero matrix of `vertices` block rows over a pattern of its own with the off-diagonal
    /// blocks at `pairs`, which must come from `sorted_pairs`.
    #[cfg(test)]
    pub(crate) fn new(vertices: usize, pairs: &[(u32, u32)]) -> BlockMatrix {
        BlockMatrix::zeroed(&Arc::new(BlockPattern::new(vertices, pairs.to_vec())))
    }

    /// Adds `block` at block row `row` and block column `column`; the mirrored block follows by
    /// symmetry. Panics when the off-diagonal pair is not in the pattern.
    pub(crate) fn add(&mut self, row: u32, column: u32, block: DMat3) {
        self.add_at(self.pattern.slot(row, column), block);
    }

    /// Adds `block` at `slot`, a position of this matrix's pattern, as `add` does at the row and
    /// column the slot was given for.
    pub(crate) fn add_at(&mut self, slot: BlockSlot, block: DMat3) {
        match slot {
            BlockSlot::Diagonal(row) => self.diagonal[row as usize] += block,
            BlockSlot::Upper(index) => self.blocks[index] += block,
            BlockSlot::Lower(index) => self.blocks[index] += block.transpose(),
        }
    }

    /// The block at block row `row` and block column `column`: the diagonal block when they are
    /// equal, the stored block (transposed when stored the other way round) when the pair is in the
    /// pattern, and zero otherwise. The blocks of `add_pair_block` are not read.
    pub(crate) fn block(&self, row: u32, column: u32) -> DMat3 {
        match self.pattern.find(row, column) {
            Some(BlockSlot::Diagonal(row)) => self.diagonal[row as usize],
            Some(BlockSlot::Upper(index)) => self.blocks[index],
            Some(BlockSlot::Lower(index)) => self.blocks[index].transpose(),
            None => DMat3::ZERO,
        }
    }

    /// Adds `block` at block row `row` and block column `column`, whether or not the pair is in
    /// the pattern; the mirrored block follows by symmetry. A block on the diagonal joins the
    /// diagonal; any other is appended to the list that `multiply` applies after the pattern's
    /// blocks. The pattern, and so the preconditioner's off-diagonal blocks, stay as they are.
    pub(crate) fn add_pair_block(&mut self, row: u32, column: u32, block: DMat3) {
        if row == column {
            self.diagonal[row as usize] += block;
        } else {
            self.pair_blocks.push((row, column, block));
        }
    }

    /// Writes the product of the matrix and `x` into `out`, on the calling thread: each row's
    /// diagonal block, then each stored pair's block to its row and its transpose to its column.
    /// Pairs are sorted, so a row's sum takes its neighbours of smaller index and then those of
    /// larger index, each by ascending column. The blocks of `add_pair_block` follow in the order
    /// they were added.
    pub(crate) fn multiply(&self, x: &[DVec3], out: &mut [DVec3]) {
        for ((o, d), v) in out.iter_mut().zip(&self.diagonal).zip(x) {
            *o = *d * *v;
        }
        for (&(i, j), b) in self.pattern.pairs.iter().zip(&self.blocks) {
            let (i, j) = (i as usize, j as usize);
            out[i] += *b * x[j];
            out[j] += b.transpose() * x[i];
        }
        for &(row, column, block) in &self.pair_blocks {
            let (row, column) = (row as usize, column as usize);
            out[row] += block * x[column];
            out[column] += block.transpose() * x[row];
        }
    }

    /// The bit pattern of every entry: each diagonal block in row order, then each stored
    /// off-diagonal block in pair order, a block column by column.
    #[cfg(test)]
    pub(crate) fn entry_bits(&self) -> Vec<u64> {
        self.diagonal
            .iter()
            .chain(&self.blocks)
            .flat_map(|block| block.to_cols_array())
            .map(f64::to_bits)
            .collect()
    }
}

/// One off-diagonal block of a row.
#[derive(Clone, Copy)]
struct RowBlock {
    /// The block column.
    column: u32,
    /// The block at the row and this column.
    block: DMat3,
}

/// The block symmetric Gauss-Seidel preconditioner of a matrix with diagonal blocks D, strictly
/// lower blocks L and strictly upper blocks U = L^T: M = (D + L) D^-1 (D + U). Applying M^-1 is a
/// forward block sweep then a backward block sweep.
///
/// It holds the off-diagonal blocks in row order, each beside its column, so a sweep reads one
/// run of memory and transposes nothing: a copy made for one solve, since the matrix stores each
/// pair once.
pub(crate) struct SymmetricGaussSeidel {
    /// Where the blocks of the matrix sit, with each row's share of `lower` and `upper`.
    pattern: Arc<BlockPattern>,
    /// The inverse of each diagonal block.
    inverse: Vec<DMat3>,
    /// Each row's blocks of smaller column by ascending column, in the order of the pattern's
    /// `lower`.
    lower: Vec<RowBlock>,
    /// Each row's blocks of larger column by ascending column, in the order of the pattern's
    /// `upper`.
    upper: Vec<RowBlock>,
}

impl SymmetricGaussSeidel {
    /// The preconditioner of `matrix`.
    pub(crate) fn new(matrix: &BlockMatrix) -> SymmetricGaussSeidel {
        let pattern = Arc::clone(&matrix.pattern);
        let lower = pattern
            .lower
            .iter()
            .map(|&(column, index)| RowBlock {
                column,
                block: matrix.blocks[index].transpose(),
            })
            .collect();
        let upper = pattern
            .upper
            .iter()
            .map(|&(column, index)| RowBlock {
                column,
                block: matrix.blocks[index],
            })
            .collect();
        let inverse = matrix.diagonal.iter().map(|d| d.inverse()).collect();
        SymmetricGaussSeidel {
            pattern,
            inverse,
            lower,
            upper,
        }
    }

    /// Writes `M^-1 r` into `z`.
    pub(crate) fn apply(&self, r: &[DVec3], z: &mut [DVec3]) {
        let n = r.len();
        let pattern = &*self.pattern;
        // Forward sweep: solve (D + L) u = r, storing u in z.
        for i in 0..n {
            let mut sum = r[i];
            for entry in &self.lower[pattern.lower_of(i)] {
                sum -= entry.block * z[entry.column as usize];
            }
            z[i] = self.inverse[i] * sum;
        }
        // Backward sweep: z = u - D^-1 U z, from the last row up.
        for i in (0..n).rev() {
            let mut sum = DVec3::ZERO;
            for entry in &self.upper[pattern.upper_of(i)] {
                sum += entry.block * z[entry.column as usize];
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

/// Solves `matrix * x = rhs` by preconditioned conjugate gradients, starting from the values in
/// `x`. The solve stops when the residual norm is at most `tolerance` times the norm of `rhs`, or
/// after `max_iterations` iterations.
pub(crate) fn pcg(
    matrix: &BlockMatrix,
    rhs: &[DVec3],
    x: &mut [DVec3],
    tolerance: f64,
    max_iterations: usize,
) -> PcgReport {
    seamwright_prof::scope!(crate::prof::SIM, "linear.solve");
    let n = rhs.len();
    let preconditioner = {
        seamwright_prof::scope!(crate::prof::SIM, "linear.setup");
        SymmetricGaussSeidel::new(matrix)
    };
    let precondition = |r: &[DVec3], z: &mut [DVec3]| {
        seamwright_prof::scope!(crate::prof::SIM, "linear.precondition");
        preconditioner.apply(r, z);
    };
    let multiply = |x: &[DVec3], out: &mut [DVec3]| {
        seamwright_prof::scope!(crate::prof::SIM, "linear.multiply");
        matrix.multiply(x, out);
    };
    let target = tolerance * norm(rhs);

    let mut r = vec![DVec3::ZERO; n];
    multiply(x, &mut r);
    for (r, b) in r.iter_mut().zip(rhs) {
        *r = *b - *r;
    }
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
        multiply(&p, &mut q);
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
