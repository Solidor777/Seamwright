// SPDX-License-Identifier: GPL-3.0-only
//! A block matrix laid out row by row for the card's product: block compressed sparse rows (Saad
//! 2003, "Iterative Methods for Sparse Linear Systems", 2nd edition, section 3.4).

use std::sync::Arc;

use glam::DMat3;

use crate::linear::{BlockMatrix, BlockPattern};

/// Where the block of one entry of the rows comes from.
#[derive(Clone, Copy)]
enum Source {
    /// The diagonal block of this vertex.
    Diagonal(usize),
    /// The pattern's stored block at this index.
    Upper(usize),
    /// The transpose of the pattern's stored block at this index.
    Lower(usize),
    /// The pair block at this index.
    Pair(usize),
    /// The transpose of the pair block at this index.
    Mirrored(usize),
}

/// The row structure of the matrices with one pattern and one list of pair-block positions. A row
/// holds both triangles, the diagonal, and two entries for each pair block; two entries may name the
/// same column, and the card's product adds them.
pub(super) struct Rows {
    /// The pattern the structure was built for.
    pattern: Arc<BlockPattern>,
    /// The row and column of each pair block the structure was built for, in the matrix's order.
    pairs: Vec<(u32, u32)>,
    /// Where each row starts in `columns`, and the end of the last.
    pub(super) starts: Vec<u32>,
    /// The block column of each entry.
    pub(super) columns: Vec<u32>,
    /// The source of each entry's block.
    sources: Vec<Source>,
}

impl Rows {
    /// The row structure of `matrix`.
    pub(super) fn new(matrix: &BlockMatrix) -> Rows {
        let pattern = Arc::clone(&matrix.pattern);
        let pairs: Vec<(u32, u32)> = matrix.pair_blocks.iter().map(|&(i, j, _)| (i, j)).collect();
        // The entries of the pair blocks as (row, column, source), sorted by row.
        let mut extra: Vec<(u32, u32, Source)> = pairs
            .iter()
            .enumerate()
            .flat_map(|(k, &(i, j))| [(i, j, Source::Pair(k)), (j, i, Source::Mirrored(k))])
            .collect();
        extra.sort_by_key(|&(row, _, _)| row);
        let mut extra = extra.into_iter().peekable();
        let entries = pattern.vertices + 2 * (pattern.pairs.len() + pairs.len());
        let mut starts = Vec::with_capacity(pattern.vertices + 1);
        let mut columns = Vec::with_capacity(entries);
        let mut sources = Vec::with_capacity(entries);
        starts.push(0);
        for row in 0..pattern.vertices {
            columns.push(row as u32);
            sources.push(Source::Diagonal(row));
            for &(column, index) in &pattern.lower[pattern.lower_of(row)] {
                columns.push(column);
                sources.push(Source::Lower(index));
            }
            for &(column, index) in &pattern.upper[pattern.upper_of(row)] {
                columns.push(column);
                sources.push(Source::Upper(index));
            }
            while let Some((_, column, source)) = extra.next_if(|&(at, _, _)| at as usize == row) {
                columns.push(column);
                sources.push(source);
            }
            starts.push(columns.len() as u32);
        }
        Rows {
            pattern,
            pairs,
            starts,
            columns,
            sources,
        }
    }

    /// Whether `matrix` has the structure these rows were built for.
    pub(super) fn fits(&self, matrix: &BlockMatrix) -> bool {
        Arc::ptr_eq(&self.pattern, &matrix.pattern)
            && self
                .pairs
                .iter()
                .copied()
                .eq(matrix.pair_blocks.iter().map(|&(i, j, _)| (i, j)))
    }

    /// The numbers of `matrix`, which these rows fit: 9 per entry, column by column, then 9 per
    /// vertex for the inverse of its diagonal block, worked out in 64-bit and then rounded.
    pub(super) fn values(&self, matrix: &BlockMatrix) -> Vec<f32> {
        let block = |source: &Source| match *source {
            Source::Diagonal(vertex) => matrix.diagonal[vertex],
            Source::Upper(index) => matrix.blocks[index],
            Source::Lower(index) => matrix.blocks[index].transpose(),
            Source::Pair(index) => matrix.pair_blocks[index].2,
            Source::Mirrored(index) => matrix.pair_blocks[index].2.transpose(),
        };
        let mut values = Vec::with_capacity(9 * (self.sources.len() + matrix.diagonal.len()));
        let mut put = |block: DMat3| {
            values.extend(block.to_cols_array().map(|v| v as f32));
        };
        for source in &self.sources {
            put(block(source));
        }
        for diagonal in &matrix.diagonal {
            put(diagonal.inverse());
        }
        values
    }
}
