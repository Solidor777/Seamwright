// SPDX-License-Identifier: GPL-3.0-only
//! Seams as ties, and the sewing of a run.
//!
//! A tie is a distance spring between a point of cloth on one side of a seam and a point on the
//! other. Each point is the sum of the corners of a mesh triangle times their barycentric weights,
//! so the gap is one weighted sum of vertex positions, and the pieces keep their own meshes. A tie
//! has no aim off a face and no side. It closes its gap by the law of a pin ([`Reel`],
//! `closing`), and a closed tie, one whose rest length is 0, is a plain spring with no limit.
//!
//! Pieces that seams join, directly or through others, form a group. While a group has a seam that
//! is not sewn, its pieces have no gravity, so the edges meet before the cloth drapes (the set-up of
//! Korosteleva et al. 2024, "GarmentCodeData", arXiv:2405.17609, taken as an idea only). That ends
//! when every tie of the group is closed, or when in `LOOK_S` of the run no tie has come
//! `PROGRESS_M` shorter, so a seam that cannot close does not leave the cloth afloat.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use glam::{DMat3, DVec3};
use seamwright_doc::ObjectId;

use super::closing::{WAITING_PULL_IN_WEIGHTS, settle_reel, shorten_reel, start_reel};
use super::{GRAVITY_M_S2, M_PER_MM};
use crate::energy::Reel;

/// The stiffness of the ties of a metre of seam, newtons per metre for each metre: the weft
/// stiffness of the cotton fabric over a particle distance of 20 mm, so the opening of a closed
/// seam does not depend on the mesh.
const STRENGTH_N_M_PER_M: f64 = 150_000.0;

/// The time between two looks at how far the ties of a group have come, seconds of the run.
const LOOK_S: f64 = 0.5;

/// The least that some tie of a group shortens between two looks while its sewing goes on, metres.
const PROGRESS_M: f64 = 0.005;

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
///     sewn: false,
///     pulls_n: Vec::new(),
/// };
/// assert!(!seam.sewn);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SimSeam {
    /// The seam object.
    pub seam: ObjectId,
    /// The ties, along the seam.
    pub ties: Vec<SimTie>,
    /// Whether an earlier run has finished sewing this seam.
    pub sewn: bool,
    /// The pull each tie starts with, newtons, kept from an earlier run. A list whose length is not
    /// that of `ties` is not read, and each tie then starts with no pull.
    pub pulls_n: Vec<f64>,
}

/// What a run knows of a seam.
///
/// # Examples
///
/// ```
/// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
///
/// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
/// assert!(ClothSolver::seam_runs(&Solver::new(scene)).is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SeamRun {
    /// The seam object.
    pub seam: ObjectId,
    /// Whether the seam's sewing is over.
    pub sewn: bool,
    /// The pull of each tie, newtons, in the order of the seam's ties.
    pub pulls_n: Vec<f64>,
}

/// One tie in a solver.
pub(super) struct Tie {
    /// The vertices the gap depends on, each once, with the signed weight it has in the gap: the
    /// point of the first end less the point of the second.
    rows: Vec<(u32, f64)>,
    /// The spring.
    reel: Reel,
    /// The pull at the end of the last step, newtons; before the first step, the one the tie was
    /// given.
    pull_n: f64,
    /// Whether the last step's shortening stopped at the pull's limit to wait for the cloth.
    waits: bool,
}

impl Tie {
    /// The gap vector at the positions `x`, metres.
    fn gap(&self, x: &[DVec3]) -> DVec3 {
        self.rows.iter().map(|&(v, w)| w * x[v as usize]).sum()
    }

    /// Sets how far the rest length may shorten in a step that is to cover `step_s` seconds from
    /// the positions `x` (metres).
    pub(super) fn close(&mut self, x: &[DVec3], step_s: f64) {
        let gap_m = self.gap(x).length();
        shorten_reel(&mut self.reel, gap_m, step_s);
    }

    /// Records the rest length and the pull at the positions `x` (metres) a step ended at.
    pub(super) fn record(&mut self, x: &[DVec3]) {
        let gap_m = self.gap(x).length();
        (self.waits, self.pull_n) = settle_reel(&mut self.reel, gap_m);
    }

    /// The energy at the positions `x` (metres), joules.
    pub(super) fn energy(&self, x: &[DVec3]) -> f64 {
        self.reel.energy(self.gap(x))
    }

    /// The derivative of the energy by the positions of the tie's vertices at `x` (metres),
    /// newtons: each vertex and its share.
    pub(super) fn gradient(&self, x: &[DVec3]) -> impl Iterator<Item = (u32, DVec3)> {
        let pull = self.reel.pull(self.gap(x));
        self.rows.iter().map(move |&(v, w)| (v, w * pull))
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre, one of each mirrored pair.
    pub(super) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let inner = self.reel.matrix(self.gap(x));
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

/// One seam in a solver.
struct Seam {
    /// The seam object.
    seam: ObjectId,
    /// The seam's ties in the solver's list.
    ties: Range<usize>,
    /// Whether the seam's sewing is over.
    sewn: bool,
}

/// The sewing of a group of pieces that is not over.
struct Sewing {
    /// The group's vertices.
    vertices: Vec<usize>,
    /// The group's seams, as indices into the solver's seams.
    seams: Vec<usize>,
    /// The group's ties, as indices into the solver's ties.
    ties: Vec<usize>,
    /// The time of the last look, seconds of the run.
    looked_s: f64,
    /// The rest length of each of `ties` at the last look, metres.
    seen_m: Vec<f64>,
}

/// The seams of a solver.
pub(super) struct Seams {
    /// The ties of every seam, in scene order.
    pub(super) ties: Vec<Tie>,
    /// The seams, in scene order.
    seams: Vec<Seam>,
    /// The groups whose sewing is not over.
    sewing: Vec<Sewing>,
}

impl Seams {
    /// The ties of `seams` at the positions `x` (metres), where `ranges` holds the vertices of each
    /// piece and `weights_n` its weight, newtons. A tie pulls at most
    /// `WAITING_PULL_IN_WEIGHTS` times the weight of the heavier of its two pieces, times its
    /// share of the seam's length, while it closes.
    pub(super) fn new(
        seams: &[SimSeam],
        x: &[DVec3],
        ranges: &[Range<usize>],
        weights_n: &[f64],
    ) -> Seams {
        let starts: Vec<usize> = ranges.iter().map(|range| range.start).collect();
        let mut ties = Vec::new();
        let mut states = Vec::new();
        for seam in seams {
            let first = ties.len();
            let seam_mm: f64 = seam.ties.iter().map(|tie| tie.length_mm).sum();
            let kept = seam.pulls_n.len() == seam.ties.len();
            for (index, tie) in seam.ties.iter().enumerate() {
                let [a, b] = tie.ends;
                let mut merged = BTreeMap::new();
                for (end, sign) in [(a, 1.0), (b, -1.0)] {
                    for (vertex, weight) in end.rows(&starts) {
                        *merged.entry(vertex).or_insert(0.0) += sign * weight;
                    }
                }
                let strength_n_m = STRENGTH_N_M_PER_M * tie.length_mm * M_PER_MM;
                let mut state = Tie {
                    rows: merged.into_iter().collect(),
                    reel: Reel::fixed(strength_n_m, 0.0),
                    pull_n: if kept { seam.pulls_n[index] } else { 0.0 },
                    waits: false,
                };
                let heavier_n = weights_n[a.piece].max(weights_n[b.piece]);
                state.reel.limit_n = WAITING_PULL_IN_WEIGHTS * heavier_n * tie.length_mm / seam_mm;
                let gap_m = state.gap(x).length();
                start_reel(&mut state.reel, gap_m, state.pull_n);
                ties.push(state);
            }
            states.push(Seam {
                seam: seam.seam,
                ties: first..ties.len(),
                sewn: seam.sewn,
            });
        }
        let sewing = sewing_groups(seams, &states, &ties, ranges);
        Seams {
            ties,
            seams: states,
            sewing,
        }
    }

    /// The vertices of the groups whose sewing is not over, which feel no gravity.
    pub(super) fn weightless(&self) -> impl Iterator<Item = usize> {
        self.sewing
            .iter()
            .flat_map(|group| group.vertices.iter().copied())
    }

    /// At the run's time `time_s` seconds, ends the sewing of each group whose ties are closed or
    /// have stopped coming shorter: its seams are then sewn and its vertices get their weight back
    /// in `gravity`, the acceleration of each vertex, metres per second squared. Returns whether
    /// any group got its weight back.
    pub(super) fn look(&mut self, time_s: f64, gravity: &mut [f64]) -> bool {
        let groups = self.sewing.len();
        let (ties, seams) = (&self.ties, &mut self.seams);
        self.sewing.retain_mut(|group| {
            let closed = group.ties.iter().all(|&t| ties[t].reel.rest_m == 0.0);
            let mut stalled = false;
            if time_s >= group.looked_s + LOOK_S {
                let now: Vec<f64> = group.ties.iter().map(|&t| ties[t].reel.rest_m).collect();
                let mut came = now.iter().zip(&group.seen_m);
                stalled = came.all(|(now, seen)| seen - now < PROGRESS_M);
                (group.seen_m, group.looked_s) = (now, time_s);
            }
            if !closed && !stalled {
                return true;
            }
            for &seam in &group.seams {
                seams[seam].sewn = true;
            }
            for &vertex in &group.vertices {
                gravity[vertex] = GRAVITY_M_S2;
            }
            false
        });
        self.sewing.len() < groups
    }

    /// Whether no group is being sewn and every open tie waits at its limit.
    pub(super) fn is_at_rest(&self) -> bool {
        let still = |tie: &Tie| tie.waits || tie.reel.rest_m == 0.0;
        self.sewing.is_empty() && self.ties.iter().all(still)
    }

    /// What the run knows of each seam, in scene order.
    pub(super) fn runs(&self) -> Vec<SeamRun> {
        let run = |seam: &Seam| SeamRun {
            seam: seam.seam,
            sewn: seam.sewn,
            pulls_n: self.ties[seam.ties.clone()]
                .iter()
                .map(|tie| tie.pull_n)
                .collect(),
        };
        self.seams.iter().map(run).collect()
    }
}

/// A label for each of `pieces` pieces: the pieces that ties of `seams` join, directly or through
/// others, share one.
fn group_labels(seams: &[SimSeam], pieces: usize) -> Vec<usize> {
    let mut label: Vec<usize> = (0..pieces).collect();
    for tie in seams.iter().flat_map(|seam| &seam.ties) {
        let [kept, joined] = tie.ends.map(|end| label[end.piece]);
        for other in label.iter_mut().filter(|other| **other == joined) {
            *other = kept;
        }
    }
    label
}

/// The group of each of `pieces` pieces, as a label the pieces that ties of `seams` join,
/// directly or through others, share, and the labels of the groups that have a seam not yet sewn.
pub(crate) fn unsewn_groups(seams: &[SimSeam], pieces: usize) -> (Vec<usize>, BTreeSet<usize>) {
    let label = group_labels(seams, pieces);
    let unsewn = seams
        .iter()
        .filter(|seam| !seam.sewn)
        .filter_map(|seam| seam.ties.first())
        .map(|tie| label[tie.ends[0].piece])
        .collect();
    (label, unsewn)
}

/// The groups of the pieces that `seams` join that have a seam not yet sewn. `states` and `ties`
/// are the seams and ties made from `seams`, and `ranges` holds the vertices of each piece.
fn sewing_groups(
    seams: &[SimSeam],
    states: &[Seam],
    ties: &[Tie],
    ranges: &[Range<usize>],
) -> Vec<Sewing> {
    let (label, unsewn) = unsewn_groups(seams, ranges.len());
    let group_of = |seam: &SimSeam| seam.ties.first().map(|tie| label[tie.ends[0].piece]);
    unsewn
        .into_iter()
        .map(|group| {
            let own: Vec<usize> = (0..seams.len())
                .filter(|&s| group_of(&seams[s]) == Some(group))
                .collect();
            let tied: Vec<usize> = own.iter().flat_map(|&s| states[s].ties.clone()).collect();
            let pieces = (0..ranges.len()).filter(|&piece| label[piece] == group);
            Sewing {
                vertices: pieces.flat_map(|piece| ranges[piece].clone()).collect(),
                seen_m: tied.iter().map(|&t| ties[t].reel.rest_m).collect(),
                ties: tied,
                seams: own,
                looked_s: 0.0,
            }
        })
        .collect()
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
