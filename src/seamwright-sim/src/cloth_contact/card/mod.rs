// SPDX-License-Identifier: GPL-3.0-only
//! The pair search and the swept check of cloth against cloth on a graphics card, in 32-bit
//! numbers, with the rules that make pairs of them on the processor in 64-bit.
//!
//! The card lists every pair of elements that share no vertex and lie within a slightly widened
//! reach; the processor takes out the pairs the pair rules exclude, orders the rest and applies the
//! rules of `ClothContact::pairs_from`, so the pairs equal those of `ClothContact::find_pairs`.
//! In the swept check the card decides a vertex-triangle or edge-edge pair that starts more than
//! twice the floor above the closest distance, and stops it one floor above it. A pair that starts
//! nearer is listed for the processor, which checks it in 64-bit by `ClothContact::listed_toi`,
//! since 32 bits do not tell which side of the closest distance it is on. Positions are sent
//! relative to the middle of the cloth's
//! bounding box and a move as a move, which keeps the numbers small. Where the card cannot answer,
//! the processor does.

use std::sync::Arc;

use glam::DVec3;

use super::grid::{Aabb, BoxGrid};
use super::search::{BUILD_ELEMENTS_PER_TASK, NearLists, Rows, in_tasks, swept_box};
use super::{ClothContact, ContactPair, LOOK_AHEAD};
use crate::linear::card::CardRun;
use crate::linear::card::device::CardError;
use crate::prof::SIM;
use crate::solver::ContactGeometry;

mod kernels;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use kernels::ContactKernels;
use kernels::{CallValues, CardBuffers, TableWords};

/// The least floor of the card's swept check, metres: above what rounding does to a 32-bit
/// distance with coordinates of a few metres.
const LEAST_FLOOR_M: f64 = 3.0e-6;

/// The share of the largest coordinate by which the search looks past the reach, dimensionless:
/// 16 units of 32-bit rounding (2^-24). Rounding moves a point by at most sqrt(3) such units of
/// the largest coordinate, and so a distance of two elements by about 3.5.
const WIDENING: f64 = 16.0 / 16_777_216.0;

/// The cell side over the largest box side, so that a box rounded to 32 bits still touches at
/// most two cells on an axis.
const CELL_OVER_BOX: f64 = 1.001;

/// The positions and moves of one call as the card gets them.
struct Frame {
    /// The position of each vertex relative to the middle of the cloth's bounding box, then the
    /// move of each vertex, metres.
    points: Vec<[f32; 4]>,
    /// How far the search looks past the reach, and at least the floor of a swept check where it
    /// passes `LEAST_FLOOR_M`, metres.
    widening_m: f64,
}

impl Frame {
    /// The frame of the positions `x` with the moves `dx` (metres, finite), or with no move.
    fn new(x: &[DVec3], dx: Option<&[DVec3]>) -> Frame {
        let (low, high) = x
            .iter()
            .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), &p| {
                (low.min(p), high.max(p))
            });
        let middle = (low + high) * 0.5;
        let single = |v: DVec3| v.as_vec3().extend(0.0).to_array();
        let mut points: Vec<[f32; 4]> = x.iter().map(|&p| single(p - middle)).collect();
        let mut largest = x
            .iter()
            .map(|&p| (p - middle).abs().max_element())
            .fold(0.0, f64::max);
        match dx {
            Some(dx) => {
                for (&p, &d) in x.iter().zip(dx) {
                    let ahead = p + LOOK_AHEAD * d - middle;
                    largest = largest.max(ahead.abs().max_element());
                }
                points.extend(dx.iter().map(|&d| single(d)));
            }
            None => points.resize(2 * x.len(), [0.0; 4]),
        }
        Frame {
            points,
            widening_m: WIDENING * largest,
        }
    }
}

/// The pairs that may never touch and share no vertex: for each vertex its triangles, and for each
/// edge the later edges.
struct ExclusionTable {
    /// The end of each vertex's row in `vertex_items`.
    vertex_ends: Vec<u32>,
    /// The triangles of the vertex rows, each row ascending.
    vertex_items: Vec<u32>,
    /// The end of each edge's row in `edge_items`.
    edge_ends: Vec<u32>,
    /// The edges of the edge rows, each row ascending.
    edge_items: Vec<u32>,
}

/// The ends of the rows of `rows` as the card holds them.
fn row_ends(rows: &Rows) -> Vec<u32> {
    rows.ends.iter().map(|&end| end as u32).collect()
}

impl ExclusionTable {
    /// The table of `contact` for `vertices` vertices. The pairs it can hold are those closer
    /// than the reach in the flat pattern and those around a linked vertex pair; `excluded`
    /// decides each.
    fn new(contact: &ClothContact, vertices: usize) -> ExclusionTable {
        let margin_m = contact.reach_m() / 2.0;
        let box_of = |element: &[u32]| {
            let points: Vec<DVec3> = element.iter().map(|&v| contact.rest[v as usize]).collect();
            Aabb::around(&points, margin_m)
        };
        let triangle_boxes: Vec<Aabb> = contact.triangles.iter().map(|t| box_of(t)).collect();
        let edge_boxes: Vec<Aabb> = contact.edges.iter().map(|e| box_of(e)).collect();
        let triangle_grid = BoxGrid::new(&triangle_boxes);
        let edge_grid = BoxGrid::new(&edge_boxes);
        let mut linked = vec![Vec::new(); vertices];
        for &(u, v) in &contact.links {
            linked[u as usize].push(v as usize);
            linked[v as usize].push(u as usize);
        }
        let shares = |a: &[u32], b: &[u32]| a.iter().any(|v| b.contains(v));
        let mut found = Vec::new();
        let mut vertex_triangles = Rows::default();
        for v in 0..vertices as u32 {
            triangle_grid.overlapping(&box_of(&[v]), &triangle_boxes, &mut found);
            for &w in &linked[v as usize] {
                found.extend_from_slice(&contact.vertex_triangles[w]);
            }
            found.sort_unstable();
            found.dedup();
            vertex_triangles.push(found.iter().copied().filter(|&t| {
                let triangle = &contact.triangles[t as usize];
                !shares(&[v], triangle) && contact.excluded(&[v], triangle)
            }));
        }
        let mut edge_edges = Rows::default();
        for (e, edge) in contact.edges.iter().enumerate() {
            edge_grid.overlapping(&edge_boxes[e], &edge_boxes, &mut found);
            for &end in edge {
                for &w in &linked[end as usize] {
                    found.extend_from_slice(&contact.vertex_edges[w]);
                }
            }
            found.sort_unstable();
            found.dedup();
            edge_edges.push(found.iter().copied().filter(|&u| {
                let other = &contact.edges[u as usize];
                u as usize > e && !shares(edge, other) && contact.excluded(edge, other)
            }));
        }
        ExclusionTable {
            vertex_ends: row_ends(&vertex_triangles),
            vertex_items: vertex_triangles.items,
            edge_ends: row_ends(&edge_edges),
            edge_items: edge_edges.items,
        }
    }
}

/// The lists of the pairs the card found, without those the pair rules of `contact` exclude.
/// `words` holds two words per pair in any order, as the kernels write them.
fn near_lists(contact: &ClothContact, words: &[u32], vertices: usize) -> NearLists {
    let rows = [vertices, vertices, vertices, contact.edges.len()];
    let pairs = words.as_chunks::<2>().0;
    let split = |first: u32| ((first >> 30) as usize, (first & 0x3fff_ffff) as usize);
    // A counting sort by kind and first element.
    let mut base = [0; 4];
    for kind in 1..4 {
        base[kind] = base[kind - 1] + rows[kind - 1];
    }
    let mut starts = vec![0; base[3] + rows[3] + 1];
    for &[first, _] in pairs {
        let (kind, row) = split(first);
        starts[base[kind] + row] += 1;
    }
    let mut end = 0;
    for start in &mut starts {
        end += *start;
        *start = end;
    }
    let mut seconds = vec![0; pairs.len()];
    for &[first, second] in pairs {
        let (kind, row) = split(first);
        let start = &mut starts[base[kind] + row];
        *start -= 1;
        seconds[*start] = second;
    }
    let lists = |kind: usize| {
        let parts = in_tasks(rows[kind], BUILD_ELEMENTS_PER_TASK, |range| {
            let mut lists = Rows::default();
            let mut row_items = Vec::new();
            for row in range {
                let at = base[kind] + row;
                row_items.clear();
                row_items.extend_from_slice(&seconds[starts[at]..starts[at + 1]]);
                row_items.sort_unstable();
                let row = row as u32;
                lists.push(row_items.iter().copied().filter(|&other| {
                    let o = other as usize;
                    !match kind {
                        0 => contact.excluded(&[row], &contact.triangles[o]),
                        1 => contact.excluded(&[row], &contact.edges[o]),
                        2 => contact.excluded(&[row], &[other]),
                        _ => contact.excluded(&contact.edges[row as usize], &contact.edges[o]),
                    }
                }));
            }
            lists
        });
        Rows::join(parts.into_iter())
    };
    NearLists {
        vertex_triangles: lists(0),
        vertex_edges: lists(1),
        vertex_vertices: lists(2),
        edge_edges: lists(3),
    }
}

/// The buffers of the mesh of `contact` on the present device of `run`: those in `kept` when
/// they are on it, else new ones, which are kept.
fn buffers_of<'a>(
    run: &CardRun,
    kept: &'a mut Option<CardBuffers>,
    contact: &ClothContact,
    vertices: usize,
) -> Result<&'a mut CardBuffers, CardError> {
    let device = run.device()?;
    let buffers = match kept.take() {
        Some(buffers) if buffers.are_on(&device) => buffers,
        _ => CardBuffers::new(device, vertices, &contact.triangles, &contact.edges)?,
    };
    Ok(kept.insert(buffers))
}

/// The contact geometry of one run on its graphics card.
pub(crate) struct CardContact {
    /// The card as the run uses it.
    run: Arc<CardRun>,
    /// The buffers of the mesh, once built.
    buffers: Option<CardBuffers>,
    /// The exclusion table, once the first swept check has built it.
    table: Option<ExclusionTable>,
}

impl CardContact {
    /// The contact geometry on the card of `run`.
    pub(crate) fn new(run: Arc<CardRun>) -> CardContact {
        CardContact {
            run,
            buffers: None,
            table: None,
        }
    }

    /// Cuts the pair list of the built buffers to `capacity` pairs.
    #[cfg(test)]
    fn set_pair_capacity(&mut self, capacity: u32) {
        let buffers = self.buffers.as_mut().expect("the buffers are built");
        assert!(
            buffers.set_pair_capacity(capacity).is_ok(),
            "the pair list fits the device"
        );
    }

    /// Whether the run's card has failed. It then drops the buffers, which hold the failed
    /// device, and the table, so that no device is kept beside one that another run opens.
    fn let_go_after_failure(&mut self) -> bool {
        let failed = self.run.failure().is_some();
        if failed {
            self.buffers = None;
            self.table = None;
        }
        failed
    }

    /// What the processor does after `error`: a failure is one of the run.
    fn refused(&self, error: CardError) {
        if let CardError::Failed(detail) = error {
            self.run.fail(detail);
        }
    }

    /// The smallest time of impact of the move `dx` from `x` (metres, finite), in units of the
    /// move; 0.0 when a pair already lies within the closest distance.
    fn sweep(
        &mut self,
        contact: &ClothContact,
        x: &[DVec3],
        dx: &[DVec3],
    ) -> Result<f64, CardError> {
        let table = self.table.get_or_insert_with(|| {
            seamwright_prof::scope!(SIM, "card.exclusions");
            ExclusionTable::new(contact, x.len())
        });
        seamwright_prof::scope!(SIM, "card.sweep");
        let frame = Frame::new(x, Some(dx));
        let floor_m = LEAST_FLOOR_M.max(frame.widening_m);
        let margin_m = contact.closest_m() + floor_m;
        let ahead: Vec<DVec3> = x
            .iter()
            .zip(dx)
            .map(|(p, d)| *p + LOOK_AHEAD * *d)
            .collect();
        let boxes = contact.boxes(x.len(), |element| swept_box(x, &ahead, element, margin_m));
        let values = CallValues {
            cell: (CELL_OVER_BOX * boxes.largest_side()) as f32,
            margin: margin_m as f32,
            reach: contact.reach_m() as f32,
            closest: contact.closest_m() as f32,
            floor: floor_m as f32,
        };
        let buffers = buffers_of(&self.run, &mut self.buffers, contact, x.len())?;
        if !buffers.has_table() {
            let words = TableWords {
                vertex_ends: &table.vertex_ends,
                vertex_items: &table.vertex_items,
                edge_ends: &table.edge_ends,
                edge_items: &table.edge_items,
            };
            buffers.send_table(&contact.triangles, &contact.edges, &words)?;
        }
        let (card_toi, words) = buffers.sweep(&frame.points, &values)?;
        let near = words.as_chunks::<2>().0;
        Ok(contact
            .listed_toi(x, dx, near)
            .map_or(0.0, |near_toi| near_toi.min(f64::from(card_toi))))
    }
}

impl ContactGeometry for CardContact {
    fn pairs(&mut self, contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair> {
        // A position that is not finite would give the kernels cell ranges without end.
        if self.let_go_after_failure()
            || contact.triangles.is_empty()
            || x.iter().any(|p| !p.is_finite())
        {
            return contact.find_pairs(x);
        }
        let margin_m = contact.reach_m() / 2.0;
        let (boxes, found) = {
            seamwright_prof::scope!(SIM, "card.near");
            let boxes = contact.boxes(x.len(), |element| {
                super::search::element_box(x, element, margin_m)
            });
            let frame = Frame::new(x, None);
            let reach_m = contact.reach_m() + frame.widening_m;
            let values = CallValues {
                cell: (CELL_OVER_BOX * (boxes.largest_side() + frame.widening_m)) as f32,
                margin: (reach_m / 2.0) as f32,
                reach: reach_m as f32,
                closest: contact.closest_m() as f32,
                floor: 0.0,
            };
            let found = buffers_of(&self.run, &mut self.buffers, contact, x.len())
                .and_then(|buffers| buffers.search(&frame.points, &values));
            (boxes, found)
        };
        match found {
            Ok(words) => {
                let lists = {
                    seamwright_prof::scope!(SIM, "card.order");
                    near_lists(contact, &words, x.len())
                };
                contact.pairs_from(x, &boxes, &lists)
            }
            Err(error) => {
                self.refused(error);
                contact.find_pairs(x)
            }
        }
    }

    fn safe_share(&mut self, contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64 {
        let failed = self.let_go_after_failure();
        if x.iter().chain(dx).any(|p| !p.is_finite()) {
            return 0.0;
        }
        if failed || contact.triangles.is_empty() {
            return contact.sweep_fraction(x, dx);
        }
        match self.sweep(contact, x, dx) {
            Ok(toi) => (toi / LOOK_AHEAD).min(1.0),
            Err(error) => {
                self.refused(error);
                contact.sweep_fraction(x, dx)
            }
        }
    }
}
