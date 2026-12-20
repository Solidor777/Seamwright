// SPDX-License-Identifier: GPL-3.0-only
//! A uniform grid over axis-aligned boxes for finding the boxes that overlap a query box.
//!
//! The cell side is the largest box extent, so each box touches at most two cells on an axis.
//! The entries are sorted by cell and box index, so the result of a query is a function of the
//! boxes alone. All lengths are metres.

use glam::DVec3;

/// An axis-aligned box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Aabb {
    /// The corner with the smallest coordinates, metres.
    pub(crate) min: DVec3,
    /// The corner with the largest coordinates, metres.
    pub(crate) max: DVec3,
}

impl Aabb {
    /// The smallest box that holds `points`, grown by `margin_m` metres on every side. No points,
    /// or a point that is not finite, gives a box that is not finite.
    pub(crate) fn around(points: &[DVec3], margin_m: f64) -> Aabb {
        if points.is_empty() || points.iter().any(|p| !p.is_finite()) {
            return Aabb {
                min: DVec3::NAN,
                max: DVec3::NAN,
            };
        }
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for p in points {
            min = min.min(*p);
            max = max.max(*p);
        }
        Aabb {
            min: min - DVec3::splat(margin_m),
            max: max + DVec3::splat(margin_m),
        }
    }

    /// Whether the two boxes share a point: closed intervals on all three axes.
    pub(crate) fn overlaps(&self, other: &Aabb) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    /// Whether all six coordinates are finite numbers.
    pub(crate) fn is_finite(&self) -> bool {
        self.min.is_finite() && self.max.is_finite()
    }
}

/// A cell of the grid: the floor of each coordinate over the cell side.
type Cell = [i64; 3];

/// The grid: the cell side and the sorted (cell, box index) entries.
#[derive(Debug)]
pub(crate) struct BoxGrid {
    /// The cell side, metres.
    cell_m: f64,
    /// One entry per cell that a finite box touches, sorted.
    entries: Vec<(Cell, u32)>,
}

impl BoxGrid {
    /// The grid over `boxes`; boxes that are not finite hold no entry.
    pub(crate) fn new(boxes: &[Aabb]) -> BoxGrid {
        let mut cell_m = 0.0_f64;
        for b in boxes.iter().filter(|b| b.is_finite()) {
            cell_m = cell_m.max((b.max - b.min).max_element());
        }
        if !(cell_m > 0.0 && cell_m.is_finite()) {
            cell_m = 1.0;
        }
        let mut grid = BoxGrid {
            cell_m,
            entries: Vec::new(),
        };
        for (i, b) in boxes.iter().enumerate() {
            if !b.is_finite() {
                continue;
            }
            let (lo, hi) = (grid.cell_of(b.min), grid.cell_of(b.max));
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        grid.entries.push(([x, y, z], i as u32));
                    }
                }
            }
        }
        grid.entries.sort_unstable();
        grid
    }

    /// The cell that holds `p`; a coordinate beyond the integer range saturates.
    fn cell_of(&self, p: DVec3) -> Cell {
        [
            (p.x / self.cell_m).floor() as i64,
            (p.y / self.cell_m).floor() as i64,
            (p.z / self.cell_m).floor() as i64,
        ]
    }

    /// Clears `out` and fills it with the ascending indices of the finite boxes of `boxes` (the
    /// slice the grid was built from) that overlap `query`. A query that touches more cells than
    /// the grid holds entries tests every box instead.
    pub(crate) fn overlapping(&self, query: &Aabb, boxes: &[Aabb], out: &mut Vec<u32>) {
        out.clear();
        if !query.is_finite() {
            return;
        }
        let (lo, hi) = (self.cell_of(query.min), self.cell_of(query.max));
        let mut cells: u128 = 1;
        for axis in 0..3 {
            cells = cells.saturating_mul((i128::from(hi[axis]) - i128::from(lo[axis]) + 1) as u128);
        }
        if cells > self.entries.len() as u128 {
            for (i, b) in boxes.iter().enumerate() {
                if b.is_finite() && b.overlaps(query) {
                    out.push(i as u32);
                }
            }
            return;
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let cell = [x, y, z];
                    let start = self.entries.partition_point(|e| e.0 < cell);
                    for entry in self.entries[start..].iter().take_while(|e| e.0 == cell) {
                        out.push(entry.1);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out.retain(|&i| boxes.get(i as usize).is_some_and(|b| b.overlaps(query)));
    }
}

#[cfg(test)]
mod tests;
