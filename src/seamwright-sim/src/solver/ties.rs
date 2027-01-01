// SPDX-License-Identifier: GPL-3.0-only
//! Seams as ties.
//!
//! A tie is a distance spring between a point of cloth on one side of a seam and a point on the
//! other. Each point is the sum of the corners of a mesh triangle times their barycentric weights,
//! so the gap is one weighted sum of vertex positions, and the pieces keep their own meshes. A tie
//! has no aim off a face and no side. It pulls by the law of a pin ([`PullLaw`]).
//!
//! Pieces that seams join, directly or through others, form a group. [`group_labels`] is also what
//! joins pieces for the weight a pin or a tie may have to carry, over seams and pins to cloth.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use glam::{DMat3, DVec3};
use seamwright_doc::ObjectId;

use super::pin_limits::FAR_PULL_IN_WEIGHTS;
use super::{M_PER_MM, SimPiece};
use crate::energy::{NEAR_M, PullLaw};

/// The stiffness of the ties of a metre of seam, newtons per metre for each metre: the weft
/// stiffness of the cotton fabric over a particle distance of 20 mm, so the opening of a closed
/// seam does not depend on the mesh.
const STRENGTH_N_M_PER_M: f64 = 150_000.0;

/// A point of cloth: a triangle of a piece and the barycentric weights in it.
///
/// # Examples
///
/// ```
/// use glam::dvec3;
/// use seamwright_sim::TieEnd;
///
/// // The first corner of the first triangle of the scene's first piece.
/// let end = TieEnd { piece: 0, corners: [0, 1, 2], weights: dvec3(1.0, 0.0, 0.0) };
/// assert_eq!(end.weights.element_sum(), 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieEnd {
    /// The index of the piece in the scene.
    pub piece: usize,
    /// The vertices of the triangle of the piece.
    pub corners: [u32; 3],
    /// The barycentric weights of the point in those corners.
    pub weights: DVec3,
}

impl TieEnd {
    /// The vertices the point depends on, as indices into the vertices of all pieces, with their
    /// weights: the corners whose weight is above 0. `starts` holds each piece's first vertex.
    fn rows(&self, starts: &[usize]) -> impl Iterator<Item = (u32, f64)> {
        let first = starts[self.piece] as u32;
        let corners = self.corners.into_iter().zip(self.weights.to_array());
        corners
            .filter(|&(_, weight)| weight > 0.0)
            .map(move |(corner, weight)| (first + corner, weight))
    }
}

/// One tie of a seam: the two points it pulls together.
///
/// # Examples
///
/// ```
/// use glam::dvec3;
/// use seamwright_sim::{SimTie, TieEnd};
///
/// let end = |piece| TieEnd { piece, corners: [0, 1, 2], weights: dvec3(1.0, 0.0, 0.0) };
/// let tie = SimTie { ends: [end(0), end(1)], length_mm: 20.0 };
/// assert_eq!(tie.ends[1].piece, 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimTie {
    /// The point on each side.
    pub ends: [TieEnd; 2],
    /// The length of the shorter side that this tie holds, millimetres.
    pub length_mm: f64,
}

/// A seam of a scene.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_sim::SimSeam;
///
/// let seam = SimSeam {
///     seam: ObjectId::from_raw(3).unwrap(),
///     ties: Vec::new(),
/// };
/// assert!(seam.ties.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SimSeam {
    /// The seam object.
    pub seam: ObjectId,
    /// The ties, along the seam.
    pub ties: Vec<SimTie>,
}

/// One tie in a solver.
pub(super) struct Tie {
    /// The vertices the gap depends on, each once, with the signed weight it has in the gap: the
    /// point of the first end less the point of the second.
    rows: Vec<(u32, f64)>,
    /// The spring.
    law: PullLaw,
}

impl Tie {
    /// The gap vector at the positions `x`, metres.
    fn gap(&self, x: &[DVec3]) -> DVec3 {
        self.rows.iter().map(|&(v, w)| w * x[v as usize]).sum()
    }

    /// The energy at the positions `x` (metres), joules.
    pub(super) fn energy(&self, x: &[DVec3]) -> f64 {
        self.law.energy(self.gap(x))
    }

    /// The derivative of the energy by the positions of the tie's vertices at `x` (metres),
    /// newtons: each vertex and its share.
    pub(super) fn gradient(&self, x: &[DVec3]) -> impl Iterator<Item = (u32, DVec3)> {
        let pull = self.law.pull(self.gap(x));
        self.rows.iter().map(move |&(v, w)| (v, w * pull))
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre, one of each mirrored pair.
    pub(super) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let inner = self.law.matrix(self.gap(x));
        let mut blocks = Vec::new();
        for (a, &(va, wa)) in self.rows.iter().enumerate() {
            for &(vb, wb) in &self.rows[a..] {
                blocks.push((va, vb, inner * (wa * wb)));
            }
        }
        blocks
    }

    /// The vertex pairs of the tie's blocks.
    pub(super) fn pairs(&self) -> impl Iterator<Item = (u32, u32)> {
        let rows = self.rows.iter().enumerate();
        rows.flat_map(|(a, &(va, _))| self.rows[a + 1..].iter().map(move |&(vb, _)| (va, vb)))
    }
}

/// The ties of every seam in scene order. `ranges` holds the vertices of each piece,
/// `weights_n` its weight, newtons, and `joined` a label that the pieces joined by seams or by
/// pins to cloth share. The far pull of a tie is `FAR_PULL_IN_WEIGHTS` times the weight of every
/// piece joined to its seam's pieces, times its share of the seam's length.
pub(super) fn ties_of(
    seams: &[SimSeam],
    ranges: &[Range<usize>],
    weights_n: &[f64],
    joined: &[usize],
) -> Vec<Tie> {
    let starts: Vec<usize> = ranges.iter().map(|range| range.start).collect();
    let mut ties = Vec::new();
    for seam in seams {
        let seam_mm: f64 = seam.ties.iter().map(|tie| tie.length_mm).sum();
        for tie in &seam.ties {
            let [a, b] = tie.ends;
            let mut merged = BTreeMap::new();
            for (end, sign) in [(a, 1.0), (b, -1.0)] {
                for (vertex, weight) in end.rows(&starts) {
                    *merged.entry(vertex).or_insert(0.0) += sign * weight;
                }
            }
            let joined_n: f64 = (0..weights_n.len())
                .filter(|&piece| joined[piece] == joined[a.piece])
                .map(|piece| weights_n[piece])
                .sum();
            ties.push(Tie {
                rows: merged.into_iter().collect(),
                law: PullLaw {
                    far_n: FAR_PULL_IN_WEIGHTS * joined_n * tie.length_mm / seam_mm,
                    ..PullLaw::plain(STRENGTH_N_M_PER_M * tie.length_mm * M_PER_MM)
                },
            });
        }
    }
    ties
}

/// The two pieces of each tie of `seams`.
pub(super) fn seam_links(seams: &[SimSeam]) -> impl Iterator<Item = [usize; 2]> {
    let ties = seams.iter().flat_map(|seam| &seam.ties);
    ties.map(|tie| tie.ends.map(|end| end.piece))
}

/// A label for each of `pieces` pieces: the pieces that `links`, each a pair of pieces, join,
/// directly or through others, share one.
pub(super) fn group_labels(pieces: usize, links: impl Iterator<Item = [usize; 2]>) -> Vec<usize> {
    let mut label: Vec<usize> = (0..pieces).collect();
    for link in links {
        let [kept, joined] = link.map(|piece| label[piece]);
        for other in label.iter_mut().filter(|other| **other == joined) {
            *other = kept;
        }
    }
    label
}

/// The group of each of `pieces`, as a label the pieces that ties of `seams` join, directly or
/// through others, share, and the labels of the groups that have a tie longer than `NEAR_M` at the
/// positions of the pieces.
pub(crate) fn open_groups(seams: &[SimSeam], pieces: &[SimPiece]) -> (Vec<usize>, BTreeSet<usize>) {
    let label = group_labels(pieces.len(), seam_links(seams));
    let point = |end: &TieEnd| -> DVec3 {
        let positions = &pieces[end.piece].positions;
        let corners = end.corners.into_iter().zip(end.weights.to_array());
        corners
            .map(|(v, weight)| weight * positions[v as usize])
            .sum()
    };
    let open = seams
        .iter()
        .flat_map(|seam| &seam.ties)
        .filter(|tie| point(&tie.ends[0]).distance(point(&tie.ends[1])) * M_PER_MM > NEAR_M)
        .map(|tie| label[tie.ends[0].piece])
        .collect();
    (label, open)
}

/// The vertex pairs that `seams` leave out of contact, where `ranges` holds the vertices of each
/// piece: each vertex of one end of a tie with each of the other end, and, where ties of several
/// seams name a common vertex, all their vertices with each other.
pub(super) fn linked_pairs(seams: &[SimSeam], ranges: &[Range<usize>]) -> Vec<(u32, u32)> {
    let starts: Vec<usize> = ranges.iter().map(|range| range.start).collect();
    let mut links = Vec::new();
    // The vertices of each tie, its seam, and the ties that name each vertex.
    let mut tied: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut naming: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (seam, ties) in seams.iter().map(|seam| &seam.ties).enumerate() {
        for tie in ties {
            let [a, b] = tie
                .ends
                .map(|end| end.rows(&starts).map(|row| row.0).collect::<Vec<u32>>());
            links.extend(a.iter().flat_map(|&u| b.iter().map(move |&v| (u, v))));
            let vertices = [a, b].concat();
            for &vertex in &vertices {
                naming.entry(vertex).or_default().push(tied.len());
            }
            tied.push((seam, vertices));
        }
    }
    // Ties of different seams that name a common vertex meet at one corner. Ties of one seam that
    // name a common vertex are neighbours along it, which alone makes no corner.
    let mut corner: Vec<usize> = (0..tied.len()).collect();
    for ties in naming.values() {
        for (i, &first) in ties.iter().enumerate() {
            for &second in &ties[i + 1..] {
                let (kept, joined) = (corner[first], corner[second]);
                if tied[first].0 != tied[second].0 && kept != joined {
                    for other in corner.iter_mut().filter(|other| **other == joined) {
                        *other = kept;
                    }
                }
            }
        }
    }
    let mut corners: BTreeMap<usize, (usize, BTreeSet<u32>)> = BTreeMap::new();
    for (tie, (_, vertices)) in tied.iter().enumerate() {
        let (count, all) = corners.entry(corner[tie]).or_default();
        *count += 1;
        all.extend(vertices);
    }
    for (_, all) in corners.values().filter(|(count, _)| *count > 1) {
        let all: Vec<u32> = all.iter().copied().collect();
        for (i, &u) in all.iter().enumerate() {
            links.extend(all[i + 1..].iter().map(|&v| (u, v)));
        }
    }
    links
}
