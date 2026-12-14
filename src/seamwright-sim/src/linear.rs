// SPDX-License-Identifier: GPL-3.0-only
//! A symmetric block-sparse matrix of 3 by 3 blocks and its preconditioned conjugate gradient
//! solve.
//!
//! Source: Shewchuk 1994, "An introduction to the conjugate gradient method without the
//! agonizing pain", with the preconditioned form. The preconditioner is block symmetric
//! Gauss-Seidel on the 3 by 3 blocks (Saad 2003, "Iterative Methods for Sparse Linear Systems",
//! 2nd edition, section 10.2, SSOR with omega = 1) over a multicolour ordering of the rows
//! (section 12.4): symmetric positive definite whenever the matrix is, so conjugate gradients
//! stay valid; it needs only the inverses of the diagonal blocks, cannot break down as an
//! incomplete factorisation can, and is deterministic. Rows of one colour share no block, so a
//! sweep computes the rows of a colour in tasks.

use std::sync::Arc;

use glam::{DMat3, DVec3};
use rayon::prelude::*;

/// The fewest rows one task of a colour's sweep gets; a colour splits only while half of it holds
/// at least this many.
const ROWS_PER_TASK: usize = 256;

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
    /// The rows of each colour, ascending. The colouring is greedy in row order: each row takes
    /// the smallest colour that none of its neighbours of smaller index has, so no stored pair
    /// joins two rows of one colour.
    colours: Vec<Vec<u32>>,
    /// Row `i` owns `earlier[earlier_start[i]..earlier_start[i + 1]]`.
    earlier_start: Vec<usize>,
    /// For each row, its neighbours of a smaller colour by ascending column: the column, the
    /// index of the stored block, and whether the block at that row and column is the transpose
    /// of the stored one.
    earlier: Vec<(u32, usize, bool)>,
    /// Row `i` owns `later[later_start[i]..later_start[i + 1]]`.
    later_start: Vec<usize>,
    /// For each row, its neighbours of a larger colour by ascending column, as in `earlier`.
    later: Vec<(u32, usize, bool)>,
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
        // Each row's neighbours by ascending column. Pairs are sorted by (row, column), so a row
        // meets its neighbours of smaller index, whose block is the transpose of the stored one,
        // before those of larger index, each run ascending.
        let mut start = vec![0usize; vertices + 1];
        for &(i, j) in &pairs {
            start[i as usize + 1] += 1;
            start[j as usize + 1] += 1;
        }
        for i in 0..vertices {
            start[i + 1] += start[i];
        }
        let mut neighbours = vec![(0u32, 0usize, false); 2 * pairs.len()];
        let mut next = start.clone();
        for (index, &(i, j)) in pairs.iter().enumerate() {
            neighbours[next[i as usize]] = (j, index, false);
            next[i as usize] += 1;
            neighbours[next[j as usize]] = (i, index, true);
            next[j as usize] += 1;
        }
        let mut colour = vec![0usize; vertices];
        let mut colours: Vec<Vec<u32>> = Vec::new();
        for row in 0..vertices {
            let mut taken = vec![false; colours.len()];
            for &(column, _, _) in &neighbours[start[row]..start[row + 1]] {
                if (column as usize) < row {
                    taken[colour[column as usize]] = true;
                }
            }
            let free = taken.iter().position(|taken| !taken);
            colour[row] = free.unwrap_or(colours.len());
            if free.is_none() {
                colours.push(Vec::new());
            }
            colours[colour[row]].push(row as u32);
        }
        let mut earlier_start = Vec::with_capacity(vertices + 1);
        let mut later_start = Vec::with_capacity(vertices + 1);
        let mut earlier = Vec::with_capacity(pairs.len());
        let mut later = Vec::with_capacity(pairs.len());
        for row in 0..vertices {
            earlier_start.push(earlier.len());
            later_start.push(later.len());
            for &entry in &neighbours[start[row]..start[row + 1]] {
                if colour[entry.0 as usize] < colour[row] {
                    earlier.push(entry);
                } else {
                    later.push(entry);
                }
            }
        }
        earlier_start.push(earlier.len());
        later_start.push(later.len());
        BlockPattern {
            vertices,
            pairs,
            colours,
            earlier_start,
            earlier,
            later_start,
            later,
        }
    }

    /// The entries of `earlier` that row `row` owns.
    fn earlier_of(&self, row: usize) -> std::ops::Range<usize> {
        self.earlier_start[row]..self.earlier_start[row + 1]
    }

    /// The entries of `later` that row `row` owns.
    fn later_of(&self, row: usize) -> std::ops::Range<usize> {
        self.later_start[row]..self.later_start[row + 1]
    }

    /// The position of the block at block row `row` and block column `column`. Panics when the
    /// off-diagonal pair is not in the pattern.
    pub(crate) fn slot(&self, row: u32, column: u32) -> BlockSlot {
        if row == column {
            return BlockSlot::Diagonal(row);
        }
        let index = self
            .pairs
            .binary_search(&(row.min(column), row.max(column)))
            .expect("the off-diagonal pair is declared when the matrix is built");
        if row < column {
            BlockSlot::Upper(index)
        } else {
            BlockSlot::Lower(index)
        }
    }
}

/// A symmetric matrix of 3 by 3 blocks with one block row per vertex. The diagonal blocks are
/// dense; an off-diagonal block is stored once, for the pair with the smaller index first, and
/// its transpose is implied.
pub(crate) struct BlockMatrix {
    /// Where the blocks sit.
    pattern: Arc<BlockPattern>,
    /// The diagonal block of each vertex.
    diagonal: Vec<DMat3>,
    /// The block of each pair of the pattern, at the pair's row and column.
    blocks: Vec<DMat3>,
}

impl BlockMatrix {
    /// A zero matrix over `pattern`.
    pub(crate) fn zeroed(pattern: &Arc<BlockPattern>) -> BlockMatrix {
        BlockMatrix {
            pattern: Arc::clone(pattern),
            diagonal: vec![DMat3::ZERO; pattern.vertices],
            blocks: vec![DMat3::ZERO; pattern.pairs.len()],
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

    /// Writes the product of the matrix and `x` into `out`, on the calling thread: each row's
    /// diagonal block, then each stored pair's block to its row and its transpose to its column.
    /// Pairs are sorted, so a row's sum takes its neighbours of smaller index and then those of
    /// larger index, each by ascending column.
    pub(crate) fn multiply(&self, x: &[DVec3], out: &mut [DVec3]) {
        for ((o, d), v) in out.iter_mut().zip(&self.diagonal).zip(x) {
            *o = *d * *v;
        }
        for (&(i, j), b) in self.pattern.pairs.iter().zip(&self.blocks) {
            let (i, j) = (i as usize, j as usize);
            out[i] += *b * x[j];
            out[j] += b.transpose() * x[i];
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

/// The block symmetric Gauss-Seidel preconditioner of a matrix on a multicolour ordering of its
/// rows. With the rows taken colour by colour, D the diagonal blocks, L the blocks at columns of
/// an earlier colour and U = L^T those at columns of a later colour, M = (D + L) D^-1 (D + U).
/// Applying M^-1 is a forward block sweep over the colours, then a backward one.
///
/// It holds the off-diagonal blocks in row order, each beside its column, so a sweep reads one
/// run of memory and transposes nothing: a copy made for one solve, since the matrix stores each
/// pair once.
pub(crate) struct SymmetricGaussSeidel {
    /// Where the blocks of the matrix sit, with the colours and each row's share of `earlier`
    /// and `later`.
    pattern: Arc<BlockPattern>,
    /// The inverse of each diagonal block.
    inverse: Vec<DMat3>,
    /// Each row's blocks at columns of an earlier colour, in the order of the pattern's
    /// `earlier`.
    earlier: Vec<RowBlock>,
    /// Each row's blocks at columns of a later colour, in the order of the pattern's `later`.
    later: Vec<RowBlock>,
}

impl SymmetricGaussSeidel {
    /// The preconditioner of `matrix`.
    pub(crate) fn new(matrix: &BlockMatrix) -> SymmetricGaussSeidel {
        let pattern = Arc::clone(&matrix.pattern);
        let copy = |entries: &[(u32, usize, bool)]| -> Vec<RowBlock> {
            entries
                .iter()
                .map(|&(column, index, transposed)| {
                    let stored = matrix.blocks[index];
                    RowBlock {
                        column,
                        block: if transposed {
                            stored.transpose()
                        } else {
                            stored
                        },
                    }
                })
                .collect()
        };
        let earlier = copy(&pattern.earlier);
        let later = copy(&pattern.later);
        let inverse = matrix.diagonal.iter().map(|d| d.inverse()).collect();
        SymmetricGaussSeidel {
            pattern,
            inverse,
            earlier,
            later,
        }
    }

    /// Writes `M^-1 r` into `z`. The rows of a colour read only rows of other colours, so they
    /// are computed in tasks into a buffer and copied into `z` by the calling thread: the result
    /// does not depend on the number of workers.
    pub(crate) fn apply(&self, r: &[DVec3], z: &mut [DVec3]) {
        let pattern = &*self.pattern;
        let mut values: Vec<DVec3> = Vec::new();
        // Forward sweep: solve (D + L) u = r colour by colour, storing u in z.
        for rows in &pattern.colours {
            let solved: &[DVec3] = z;
            rows.par_iter()
                .with_min_len(ROWS_PER_TASK)
                .map(|&row| {
                    let i = row as usize;
                    let mut sum = r[i];
                    for entry in &self.earlier[pattern.earlier_of(i)] {
                        sum -= entry.block * solved[entry.column as usize];
                    }
                    self.inverse[i] * sum
                })
                .collect_into_vec(&mut values);
            for (&row, value) in rows.iter().zip(&values) {
                z[row as usize] = *value;
            }
        }
        // Backward sweep: z = u - D^-1 U z, from the last colour to the first.
        for rows in pattern.colours.iter().rev() {
            let solved: &[DVec3] = z;
            rows.par_iter()
                .with_min_len(ROWS_PER_TASK)
                .map(|&row| {
                    let i = row as usize;
                    let mut sum = DVec3::ZERO;
                    for entry in &self.later[pattern.later_of(i)] {
                        sum += entry.block * solved[entry.column as usize];
                    }
                    solved[i] - self.inverse[i] * sum
                })
                .collect_into_vec(&mut values);
            for (&row, value) in rows.iter().zip(&values) {
                z[row as usize] = *value;
            }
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
