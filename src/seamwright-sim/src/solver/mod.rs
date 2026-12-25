// SPDX-License-Identifier: GPL-3.0-only
//! The implicit cloth solver: backward Euler as the minimisation of an incremental potential.
//!
//! Algorithm: each step minimises the sum of three terms with Newton steps and a backtracking line
//! search: (1 / 2h^2) (x - xhat)^T M (x - xhat), then (alpha / 2h) (x - xn)^T M (x - xn), then
//! Psi(x), where h is the time the step is to cover (the time step and what the last step missed),
//! xhat = xn + h vn is the inertial prediction, M the lumped mass matrix, alpha the
//! mass-proportional damping rate and Psi the membrane, bending, gravity, contact, friction, pin
//! and grab energies. Source: Martin, Thomaszewski, Grinspun and Gross 2011,
//! "Example-based elastic materials"; Gast, Schroeder, Stomakhin, Jiang and Teran 2015,
//! "Optimization integrator for large time steps". Chosen over a single linearised step so that
//! stiff stretch cannot make the step diverge at 1/240 s. The Newton matrix projects each
//! membrane block to positive semi-definite, so a step is always a descent direction, and the
//! linear solve is the preconditioned conjugate gradient of `linear`.
//!
//! Algorithm: a step that the swept check or the line search holds back can cover only part of its
//! time, and the clock and the velocity use that part. Source: the step-size reduction of Ando 2024,
//! "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on Graphics 43,
//! 6): a move cut to the share a leaves the share 1 - a of the way to the step's end, so moves cut to
//! a1, a2, ... cover 1 - (1 - a1)(1 - a2)... of the step's time. The swept check cuts the move of
//! every vertex alike, so without this a pin that keeps two layers in contact slows the fall of
//! both. The covered share is an estimate, and the velocity with it: under cut moves a pinned pair
//! can fall slower or faster than a free one. Departures from the source:
//!
//! * The first move goes to the inertial prediction, which holds no gravity or other force, not to a
//!   Newton solution. A step whose prediction is allowed in full covers its whole time, however its
//!   Newton moves are cut after that.
//! * A share also counts the line search's halvings.
//! * A step whose last Newton direction is within the stop tolerance covers its whole time.
//! * A step in which no move is possible covers its whole time, with the cloth at rest.
//! * The solver's stop rules end the loop, and the last iteration at the reduced time is left out.
//! * The next step also covers the time this one missed, up to one time step.
//!
//! Units: the scene arrives in millimetres, the solver works in metres, kilograms and seconds, and
//! positions leave in millimetres. Nothing inside a step is random. A loop that runs in tasks writes
//! one slot per item, and one thread adds the slots in item order, so equal scenes give bit-equal
//! positions for any number of worker threads.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use glam::{DMat3, DVec2, DVec3};
use rayon::prelude::*;
use seamwright_doc::{Message, ObjectId};
use seamwright_geom::Solid;

use crate::cloth_contact::barrier::compute_stiffness;
use crate::cloth_contact::{ActivePair, ClothContact, PairFriction, cubic};
use crate::contact::{
    Friction, Penalty, deepest_on_edge, deepest_on_triangle, gap, is_deepest_toward, penalty,
    penalty_against, target_against, targets,
};
use crate::energy::{ClothPull, ClothSpot, Hinge, Membrane, PinSpring, hinges};
use crate::fabric::Fabric;
use crate::linear::{BlockMatrix, BlockPattern, BlockSlot, sorted_pairs};
use crate::place::{IN_PLANE_M, above_floor, goal_place, held_side};
use crate::prof::SIM;
use crate::settings::SolverSettings;

mod closing;
mod linear_solve;

pub(crate) use linear_solve::{LinearSolver, ProcessorCg, SolveRequest};

/// The time step of the Normal and Fitting settings, seconds.
pub const TIME_STEP_S: f64 = 1.0 / 240.0;

/// The gravitational acceleration along -Y, metres per second squared.
pub const GRAVITY_M_S2: f64 = 9.81;

/// The mass-proportional (Rayleigh) damping rate, per second.
pub const DAMPING_PER_S: f64 = 1.0;

/// The kinetic energy per kilogram of cloth below which a scene is settled, joules per kilogram
/// (a root-mean-square speed of 2.8 millimetres per second). The hanging edges of a draped sheet can
/// sway near this speed for tens of seconds: of 25 Normal drapes of a 500 mm square of 20 mm
/// particles over a 200 mm cube, from heights 288 to 312 mm, 1 mm apart, 23 are settled within 5.9 s
/// of simulated time, one takes 29 s and one is not settled within 30 s.
pub const SETTLE_J_PER_KG: f64 = 4.0e-6;

/// The time over which the kinetic energy must stay below `SETTLE_J_PER_KG`, seconds, counted as
/// this many seconds' worth of steps of the settings' time step, whatever time each step covers.
const SETTLE_WINDOW_S: f64 = 0.25;

/// The stiffness of the spring from a grabbed vertex to its target, newtons per metre.
pub const GRAB_STIFFNESS_N_M: f64 = 50.0;

/// A step ends when no vertex moves farther than this in one Newton iteration, metres.
const UPDATE_TOLERANCE_M: f64 = 1e-5;

/// The most Newton iterations of a step of a scene that holds a pin between two cloths, in every
/// mode.
///
/// A pin between cloths closes a gap of the cloth's own size; the linearised model of a nearly rigid
/// cloth rotates it far past the answer, so the iteration needs many more steps than a scene of
/// point pins before the step is converged.
const PULL_MAX_NEWTON_ITERATIONS: usize = 40;

/// The speed below which the Newton iteration of a Normal step that holds a pin between two cloths
/// has converged, metres per second: 0.1 mm in a step of 1/240 s.
const PULL_NORMAL_CONVERGED_M_S: f64 = 0.024;

/// The Armijo sufficient-decrease constant of the line search, dimensionless.
const ARMIJO: f64 = 1e-4;

/// The most times the line search halves its step.
const MAX_HALVINGS: usize = 12;

/// The fewest triangles one task of the membrane loop gets; a loop splits only while half of it
/// holds at least this many. Chosen from the mean of `membrane.compute` over three profiles at
/// each of 64, 256 and 1024 on 24 logical processors: 6.2 to 9.7, 5.4 to 6.8 and 7.5 to 8.1 ms for
/// 13,258 triangles, and 2.77 to 3.05, 1.77 to 1.89 and 4.04 to 4.13 ms for 1,494 triangles.
const MEMBRANES_PER_TASK: usize = 256;

/// Metres per millimetre.
const M_PER_MM: f64 = 1e-3;

/// Millimetres per metre.
const MM_PER_M: f64 = 1e3;

/// One piece of the scene: its flat rest shape, its start positions and its pins.
#[derive(Debug, Clone, PartialEq)]
pub struct SimPiece {
    /// The piece this cloth belongs to.
    pub piece: ObjectId,
    /// The rest position of each vertex in the flat pattern, millimetres.
    pub rest: Vec<DVec2>,
    /// The triangles as indices into `rest`.
    pub triangles: Vec<[u32; 3]>,
    /// The world position of each vertex at the start of the run, millimetres.
    pub positions: Vec<DVec3>,
    /// The pins that pull points of this piece toward their places.
    pub pins: Vec<SimPin>,
}

/// A pin from one point of a piece's cloth to a place. Two pins on one point both pull.
///
/// The held point is the sum of three vertices of the piece times their barycentric weights. The
/// pin is a spring of `strength_n_m` from the held point to its goal: a point in the world, or a
/// point of cloth, which it then pulls toward the held point too. A pin whose held point starts
/// away from its goal closes the distance at 250 millimetres per second of the run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimPin {
    /// The vertices of the held triangle of the piece, counter-clockwise in the pattern plane.
    pub corners: [u32; 3],
    /// The barycentric weights of the held point in those corners.
    pub weights: DVec3,
    /// Where the pin pulls the held point.
    pub goal: PinGoal,
    /// The stiffness of the pin, newtons per metre, one value for both sides of a cloth goal.
    pub strength_n_m: f64,
    /// The share, 0 to 1, of the level part of the starting gap that the held point travels while a
    /// pin to cloth closes; a cloth target travels the rest. A point goal never reads it.
    pub split: f64,
    /// The pull the pin starts with, newtons, kept from an earlier run; 0 for a pin that has not
    /// run.
    pub pull_n: f64,
}

/// Where a pin pulls the point it holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PinGoal {
    /// A world point, millimetres, before the floor raise.
    Point(DVec3),
    /// A point of another piece's cloth, one collision thickness off it on the held point's side.
    Cloth {
        /// The index of the target piece in the scene.
        piece: usize,
        /// The vertices of the target's triangle, counter-clockwise in the pattern plane.
        corners: [u32; 3],
        /// The barycentric weights of the point in those corners.
        weights: DVec3,
    },
}

/// A pin with its held triangle and a cloth goal's triangle as global indices.
struct SolverPin {
    /// How the pin pulls: with the held point and the rest length, which it alone stores.
    force: PinForce,
    /// The share of the level part of the starting gap that the held point travels, 0 to 1.
    split: f64,
    /// The time the steps have covered since the rest length reached 0, seconds; counted while the
    /// pin has a guide.
    faded_s: f64,
    /// The pull at the end of the last step, newtons; before the first step, the one the pin was
    /// given.
    pull_n: f64,
}

/// The force of a pin, by the kind of its goal.
enum PinForce {
    /// The spring of a pin to a point goal.
    Spring(PinSpring),
    /// The pull of a pin to a cloth goal, on both sides.
    Pull(ClothPull),
}

impl SolverPin {
    /// The pull of a pin to a cloth goal; `None` for a point goal.
    fn pull(&self) -> Option<&ClothPull> {
        match &self.force {
            PinForce::Spring(_) => None,
            PinForce::Pull(pull) => Some(pull),
        }
    }
}

/// Everything a run needs: the cloth pieces, the placed solids they collide with, and the fabric.
#[derive(Debug, Clone, PartialEq)]
pub struct SimScene {
    /// The cloth pieces.
    pub pieces: Vec<SimPiece>,
    /// The placed primitives the cloth collides with.
    pub solids: Vec<Solid>,
    /// The fabric of every piece.
    pub fabric: Fabric,
}

/// A grabbed vertex and the point it is pulled toward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab {
    /// The index of the piece in the scene.
    pub piece: usize,
    /// The vertex of that piece.
    pub vertex: u32,
    /// The target in world space, millimetres.
    pub target: DVec3,
}

/// What one step did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepReport {
    /// The Newton iterations that ran.
    pub newton_iterations: usize,
    /// The conjugate gradient iterations summed over the Newton iterations.
    pub cg_iterations: usize,
    /// The kinetic energy per kilogram of cloth after the step, joules per kilogram.
    pub kinetic_j_per_kg: f64,
}

/// The values of one step that stay fixed while Newton iterates.
struct StepData {
    /// The positions at the start of the step, metres.
    start: Vec<DVec3>,
    /// The inertial prediction xn + h vn, metres.
    predicted: Vec<DVec3>,
    /// The share of the move from the start positions to the prediction that `first` leaves,
    /// dimensionless: 0 when `first` is the prediction.
    first_left: f64,
    /// The first Newton iterate: the prediction, or the start positions moved toward it by the
    /// share the swept check allows, metres.
    first: Vec<DVec3>,
    /// The penalty target distance of each vertex against each solid and then the floor, metres.
    targets: Vec<Vec<f64>>,
    /// The lagged friction terms of each vertex.
    friction: Vec<Vec<Friction>>,
    /// The contacts at points inside mesh edges and triangles, found again before each Newton
    /// iteration from that iteration's positions; empty at the start of a step.
    elements: Vec<ElementContact>,
    /// The cloth-on-cloth pairs that feel the barrier, found again before each Newton iteration
    /// from that iteration's positions, with the stiffness worked out in that iteration; empty at
    /// the start of a step.
    pairs: Vec<ActivePair>,
}

/// A contact against one solid at a point fixed in an edge (two vertices) or a triangle (three):
/// the point is the sum of the vertex positions times their weights.
struct ElementContact {
    /// The vertices as indices into the positions of all pieces; the third is unused for an edge.
    vertices: [u32; 3],
    /// The number of vertices: two for an edge, three for a triangle.
    count: usize,
    /// The barycentric weight of each vertex at the point; they add up to 1.
    weights: [f64; 3],
    /// The index of the solid in `Solver::solids`.
    solid: usize,
    /// The penalty target distance, metres.
    target: f64,
    /// The weighted sum of the vertex masses, kilograms.
    mass: f64,
    /// The lagged friction at the point's place at the start of the step.
    friction: Option<Friction>,
}

impl ElementContact {
    /// The point at positions `x` (metres), metres.
    fn point(&self, x: &[DVec3]) -> DVec3 {
        (0..self.count)
            .map(|k| x[self.vertices[k] as usize] * self.weights[k])
            .sum()
    }

    /// The energy (joules), gradient (newtons) and Hessian (newtons per metre) of the penalty and
    /// the lagged friction with respect to the point, at positions `x` (metres). Vertex k takes
    /// the weight k of the gradient and the pair (k, l) the product of their weights of the
    /// Hessian.
    fn terms(&self, solids: &[Solid], x: &[DVec3]) -> Penalty {
        let p = self.point(x);
        let mut out = penalty_against(solids, self.solid, p, self.mass, self.target);
        if let Some(friction) = &self.friction {
            out.energy += friction.energy(p);
            out.gradient += friction.gradient(p);
            out.hessian += friction.hessian(p);
        }
        out
    }
}

/// Sets the side of the target that each pin to cloth among `pins` aims its held point at, from
/// the positions `x` (metres): chosen afresh when `keep` is false, else kept as `held_side` rules.
fn choose_sides(pins: &mut [SolverPin], x: &[DVec3], thickness_m: f64, keep: bool) {
    for pin in pins {
        let PinForce::Pull(pull) = &mut pin.force else {
            continue;
        };
        pull.side = held_side(
            pull.held.point(x),
            pull.target.vertices.map(|v| x[v as usize]),
            pull.target.weights,
            keep.then_some(pull.side),
            thickness_m,
            IN_PLANE_M,
        );
    }
}

/// Adds the Newton blocks of one membrane to `matrix`: for each corner of `triangle` in turn, its
/// diagonal block from `terms`, then its blocks with the later corners through `slots`. The main
/// assembly and the stiffness of the barrier both place membranes through this.
fn add_membrane_blocks(
    matrix: &mut BlockMatrix,
    triangle: [u32; 3],
    terms: &MembraneTerms,
    slots: &[BlockSlot; 3],
) {
    for k in 0..3 {
        matrix.add(triangle[k], triangle[k], terms.diagonal[k]);
        for l in k + 1..3 {
            matrix.add_at(slots[k + l - 1], terms.off_diagonal[k + l - 1]);
        }
    }
}

/// Adds the Newton blocks of one bending hinge to `matrix`: for each of its four vertices in turn,
/// its diagonal block from `Hinge::hessian`, then its blocks with the later vertices through
/// `slots`. The main assembly and the stiffness of the barrier both place hinges through this.
fn add_hinge_blocks(matrix: &mut BlockMatrix, hinge: &Hinge, slots: &[BlockSlot; 6]) {
    let q = hinge.hessian();
    let mut slot = slots.iter();
    for (i, row) in q.iter().enumerate() {
        matrix.add(
            hinge.vertices[i],
            hinge.vertices[i],
            DMat3::from_diagonal(DVec3::splat(row[i])),
        );
        for (j, slot) in (i + 1..4).zip(&mut slot) {
            matrix.add_at(*slot, DMat3::from_diagonal(DVec3::splat(row[j])));
        }
    }
}

/// Adds the blocks of one pin (`PinSpring::hessian` or `ClothPull::hessian`) to `matrix`, in their
/// order through `slots`. The main assembly and the stiffness of the barrier both place pins to
/// cloth through this.
fn add_pin_blocks(matrix: &mut BlockMatrix, blocks: Vec<(u32, u32, DMat3)>, slots: &[BlockSlot]) {
    debug_assert_eq!(blocks.len(), slots.len());
    for ((_, _, block), slot) in blocks.into_iter().zip(slots) {
        matrix.add_at(*slot, block);
    }
}

/// The deterministic cloth solver of one scene.
pub struct Solver {
    /// The time step and the Newton and conjugate gradient limits.
    settings: SolverSettings,
    /// The fabric of every piece.
    fabric: Fabric,
    /// The solids the cloth collides with, in millimetres.
    solids: Vec<Solid>,
    /// The range of global vertices of each piece, in scene order.
    ranges: Vec<Range<usize>>,
    /// The position of every vertex, metres.
    x: Vec<DVec3>,
    /// The velocity of every vertex, metres per second.
    v: Vec<DVec3>,
    /// The lumped mass of every vertex, kilograms.
    mass: Vec<f64>,
    /// The pins of every piece.
    pins: Vec<SolverPin>,
    /// The membrane of every non-degenerate triangle with its global vertex indices.
    membranes: Vec<([u32; 3], Membrane)>,
    /// The terms of each membrane at the positions last assembled, one per entry of `membranes`.
    membrane_terms: Vec<MembraneTerms>,
    /// The bending hinges with global vertex indices.
    hinges: Vec<Hinge>,
    /// Where the blocks of the Newton matrix sit: the diagonal and the distinct vertex pairs that
    /// share an element.
    pattern: Arc<BlockPattern>,
    /// The positions of each membrane's blocks for the corner pairs (0, 1), (0, 2) and (1, 2), one
    /// entry per entry of `membranes`.
    membrane_slots: Vec<[BlockSlot; 3]>,
    /// The positions of each hinge's blocks for the vertex pairs (0, 1), (0, 2), (0, 3), (1, 2),
    /// (1, 3) and (2, 3), one entry per entry of `hinges`.
    hinge_slots: Vec<[BlockSlot; 6]>,
    /// The positions of the blocks of each pin's `PinSpring::hessian`, or `ClothPull::hessian` for
    /// a pin to cloth, in its order.
    pin_slots: Vec<Vec<BlockSlot>>,
    /// Solves the linear system of each Newton iteration.
    linear: Box<dyn LinearSolver>,
    /// The grabbed global vertex and its target, metres.
    grab: Option<(usize, DVec3)>,
    /// The time elapsed in the run, seconds.
    time_s: f64,
    /// The time the last step was to cover and did not, at most one time step, seconds.
    missed_s: f64,
    /// The consecutive steps, ending with the last, whose kinetic energy per kilogram was below the settle threshold.
    calm_steps: usize,
    /// The kinetic energy per kilogram now, joules per kilogram.
    kinetic: f64,
    /// The distinct mesh edges as sorted vertex pairs, in the order of their first triangle.
    edges: Vec<[u32; 2]>,
    /// The three edges, as indices into `edges`, of each entry of `membranes`: (0, 1), (1, 2),
    /// (2, 0).
    triangle_edges: Vec<[u32; 3]>,
    /// The pair search and the barrier distances of cloth against cloth.
    contact: ClothContact,
    /// The most pairs the search found in any Newton iteration of the last step.
    #[cfg(test)]
    most_pairs: usize,
    /// The Newton iterations, since the solver was built, whose swept check allowed no move.
    #[cfg(test)]
    held_iterations: usize,
    /// The Newton iterations, since the solver was built, whose swept check cut the move to a
    /// share above 0 and below 1.
    #[cfg(test)]
    cut_iterations: usize,
}

/// The membrane terms of one triangle at one set of positions: what the triangle adds to the
/// gradient and to the Newton matrix.
#[derive(Clone, Copy)]
struct MembraneTerms {
    /// The gradient at each corner, newtons.
    gradient: [DVec3; 3],
    /// The projected Hessian block of each corner with itself, newtons per metre.
    diagonal: [DMat3; 3],
    /// The projected Hessian blocks of the corner pairs (0, 1), (0, 2) and (1, 2), each at the row
    /// of its first corner and the column of its second, newtons per metre.
    off_diagonal: [DMat3; 3],
}

impl MembraneTerms {
    /// The terms of a triangle that adds nothing.
    const ZERO: MembraneTerms = MembraneTerms {
        gradient: [DVec3::ZERO; 3],
        diagonal: [DMat3::ZERO; 3],
        off_diagonal: [DMat3::ZERO; 3],
    };
}

/// The terms of `membrane` with its corners at `corners`, metres.
fn membrane_terms(membrane: &Membrane, corners: [DVec3; 3]) -> MembraneTerms {
    let hessian = membrane.projected_hessian(corners);
    MembraneTerms {
        gradient: membrane.gradient(corners),
        diagonal: [0, 1, 2].map(|k| block(&hessian, k, k)),
        off_diagonal: [(0, 1), (0, 2), (1, 2)].map(|(k, l)| block(&hessian, k, l)),
    }
}

/// The 3 by 3 block (k, l) of a 9 by 9 element matrix ordered by vertex then axis.
fn block(h: &[[f64; 9]; 9], k: usize, l: usize) -> DMat3 {
    let column = |c: usize| {
        DVec3::new(
            h[3 * k][3 * l + c],
            h[3 * k + 1][3 * l + c],
            h[3 * k + 2][3 * l + c],
        )
    };
    DMat3::from_cols(column(0), column(1), column(2))
}

impl Solver {
    /// A solver for `scene` with the Normal settings; see `Solver::with_settings`. Every velocity is zero.
    ///
    /// Mass is lumped: each vertex gets a third of the rest area of each triangle it belongs to times
    /// the fabric density. A triangle whose rest area is below 1e-12 square metres carries no
    /// membrane energy and adds no mass.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.positions_mm()[0].len(), 3);
    /// ```
    pub fn new(scene: SimScene) -> Solver {
        Solver::with_settings(scene, SolverSettings::NORMAL)
    }

    /// A solver for `scene` that steps with `settings`. Every velocity is zero; mass is lumped as in
    /// `Solver::new`. Mesh elements that start closer than half the fabric's thickness, or crossed,
    /// are left out of cloth-on-cloth contact for the life of the solver.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver, SolverSettings};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON };
    /// let solver = Solver::with_settings(scene, SolverSettings::FITTING);
    /// assert_eq!(solver.settings(), SolverSettings::FITTING);
    /// ```
    pub fn with_settings(scene: SimScene, settings: SolverSettings) -> Solver {
        Solver::with_linear(scene, settings, Box::new(ProcessorCg))
    }

    /// A solver as `Solver::with_settings` builds it that asks `linear` for the solve of each
    /// Newton iteration.
    pub(crate) fn with_linear(
        scene: SimScene,
        settings: SolverSettings,
        linear: Box<dyn LinearSolver>,
    ) -> Solver {
        let mut x = Vec::new();
        let mut mass = Vec::new();
        let mut pins = Vec::new();
        let mut ranges = Vec::new();
        let starts: Vec<usize> = scene
            .pieces
            .iter()
            .scan(0, |next, piece| {
                let start = *next;
                *next += piece.positions.len();
                Some(start)
            })
            .collect();
        let mut membranes = Vec::new();
        let mut all_hinges = Vec::new();
        let mut pairs = Vec::new();
        for piece in &scene.pieces {
            let offset = x.len();
            let shift = offset as u32;
            ranges.push(offset..offset + piece.positions.len());
            x.extend(piece.positions.iter().map(|p| *p * M_PER_MM));
            mass.extend(std::iter::repeat_n(0.0, piece.positions.len()));
            for pin in &piece.pins {
                let held = ClothSpot {
                    vertices: pin.corners.map(|corner| shift + corner),
                    weights: pin.weights,
                };
                let force = match pin.goal {
                    PinGoal::Point(_) => PinForce::Spring(PinSpring {
                        held,
                        // A point goal reads no side and no corner.
                        place_m: goal_place(
                            &pin.goal,
                            1.0,
                            M_PER_MM,
                            |_, _| DVec3::ZERO,
                            scene.fabric.thickness_m,
                        ),
                        strength_n_m: pin.strength_n_m,
                        rest_m: 0.0,
                    }),
                    PinGoal::Cloth {
                        piece: target,
                        corners,
                        weights,
                    } => {
                        let [a, b, c] = corners.map(|corner| (starts[target] as u32) + corner);
                        PinForce::Pull(ClothPull {
                            held,
                            target: ClothSpot {
                                vertices: [a, b, c],
                                weights,
                            },
                            strength_n_m: pin.strength_n_m,
                            thickness_m: scene.fabric.thickness_m,
                            side: 1.0,
                            rest_m: 0.0,
                            guide: None,
                        })
                    }
                };
                let mut vertices = held.vertices.to_vec();
                if let PinForce::Pull(pull) = &force {
                    vertices.extend(pull.target.vertices);
                }
                for (i, &a) in vertices.iter().enumerate() {
                    pairs.extend(vertices[i + 1..].iter().map(|&b| (a, b)));
                }
                pins.push(SolverPin {
                    force,
                    split: pin.split,
                    faded_s: 0.0,
                    pull_n: pin.pull_n,
                });
            }
            let rest: Vec<DVec2> = piece.rest.iter().map(|p| *p * M_PER_MM).collect();
            for triangle in &piece.triangles {
                let corners = triangle.map(|i| rest[i as usize]);
                let Some(membrane) = Membrane::new(corners, &scene.fabric) else {
                    continue;
                };
                let area_m2 = 0.5
                    * (corners[1] - corners[0])
                        .perp_dot(corners[2] - corners[0])
                        .abs();
                let global = triangle.map(|i| i + shift);
                for &v in &global {
                    mass[v as usize] += area_m2 * scene.fabric.density_kg_m2 / 3.0;
                }
                pairs.extend([
                    (global[0], global[1]),
                    (global[0], global[2]),
                    (global[1], global[2]),
                ]);
                membranes.push((global, membrane));
            }
            for mut hinge in hinges(&piece.triangles, &rest, scene.fabric.bending_n_m) {
                for v in &mut hinge.vertices {
                    *v += shift;
                }
                let [a, b, c, d] = hinge.vertices;
                pairs.extend([(a, b), (a, c), (a, d), (b, c), (b, d), (c, d)]);
                all_hinges.push(hinge);
            }
        }
        choose_sides(&mut pins, &x, scene.fabric.thickness_m, false);
        for pin in &mut pins {
            pin.start_closing(&x);
        }
        let count = x.len();
        let mut edge_index = BTreeMap::new();
        let mut edges: Vec<[u32; 2]> = Vec::new();
        let triangle_edges: Vec<[u32; 3]> = membranes
            .iter()
            .map(|([a, b, c], _): &([u32; 3], Membrane)| {
                [(*a, *b), (*b, *c), (*c, *a)].map(|(p, q)| {
                    let key = (p.min(q), p.max(q));
                    *edge_index.entry(key).or_insert_with(|| {
                        edges.push([key.0, key.1]);
                        (edges.len() - 1) as u32
                    })
                })
            })
            .collect();
        let pattern = Arc::new(BlockPattern::new(count, sorted_pairs(&pairs)));
        let membrane_slots = membranes
            .iter()
            .map(|([a, b, c], _)| {
                [
                    pattern.slot(*a, *b),
                    pattern.slot(*a, *c),
                    pattern.slot(*b, *c),
                ]
            })
            .collect();
        let hinge_slots = all_hinges
            .iter()
            .map(|hinge| {
                let [a, b, c, d] = hinge.vertices;
                [(a, b), (a, c), (a, d), (b, c), (b, d), (c, d)]
                    .map(|(row, column)| pattern.slot(row, column))
            })
            .collect();
        // The rows and columns a pin's blocks go to depend only on its vertices, so they are read
        // here from the start positions, once every piece's vertices exist.
        let pin_slots = pins
            .iter()
            .map(|pin: &SolverPin| {
                let blocks = match &pin.force {
                    PinForce::Spring(spring) => spring.hessian(&x),
                    PinForce::Pull(pull) => pull.hessian(&x),
                };
                blocks
                    .into_iter()
                    .map(|(row, column, _)| pattern.slot(row, column))
                    .collect()
            })
            .collect();
        let mut contact = {
            let rest = scene
                .pieces
                .iter()
                .flat_map(|piece| piece.rest.iter())
                .map(|r| DVec3::new(r.x, r.y, 0.0) * M_PER_MM)
                .collect();
            let piece_of = scene
                .pieces
                .iter()
                .enumerate()
                .flat_map(|(i, piece)| std::iter::repeat_n(i as u32, piece.positions.len()))
                .collect();
            ClothContact::new(
                membranes.iter().map(|(triangle, _)| *triangle).collect(),
                edges.clone(),
                rest,
                piece_of,
                scene.fabric.thickness_m,
            )
        };
        // Cloth that starts closer than the barrier's offset, or crossed, is left out of
        // contact, so a run from such a start moves instead of holding every Newton move.
        {
            seamwright_prof::scope!(SIM, "contact.start_scan");
            contact.scan_start(&x);
        }
        Solver {
            settings,
            fabric: scene.fabric,
            solids: scene.solids,
            ranges,
            x,
            v: vec![DVec3::ZERO; count],
            mass,
            pins,
            membrane_terms: vec![MembraneTerms::ZERO; membranes.len()],
            membranes,
            hinges: all_hinges,
            pattern,
            membrane_slots,
            hinge_slots,
            pin_slots,
            linear,
            grab: None,
            time_s: 0.0,
            missed_s: 0.0,
            calm_steps: 0,
            kinetic: 0.0,
            edges,
            triangle_edges,
            contact,
            #[cfg(test)]
            most_pairs: 0,
            #[cfg(test)]
            held_iterations: 0,
            #[cfg(test)]
            cut_iterations: 0,
        }
    }

    /// Why the linear solves went on with the processor's method, once they have.
    pub(crate) fn linear_fallback(&self) -> Option<Message> {
        self.linear.fallback()
    }

    /// The settings this solver steps with.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver, SolverSettings};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.settings(), SolverSettings::NORMAL);
    /// ```
    pub fn settings(&self) -> SolverSettings {
        self.settings
    }

    /// Replaces the settings from the next step on. The velocities and the count of calm steps are
    /// kept.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver, SolverSettings};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// solver.set_settings(SolverSettings::ANIMATION);
    /// assert_eq!(solver.settings(), SolverSettings::ANIMATION);
    /// ```
    pub fn set_settings(&mut self, settings: SolverSettings) {
        self.settings = settings;
    }

    /// Sets or clears the grab. A grabbed vertex is pulled toward its target by a spring of
    /// `GRAB_STIFFNESS_N_M`; it is not fixed. A target below the collision thickness above the
    /// floor is raised to it, as a pin's place is, so a grab does not pull cloth through the floor.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// solver.set_grab(Some(seamwright_sim::Grab { piece: 0, vertex: 1, target: dvec3(100.0, 50.0, 0.0) }));
    /// solver.set_grab(None);
    /// ```
    pub fn set_grab(&mut self, grab: Option<Grab>) {
        self.grab = grab.map(|g| {
            (
                self.ranges[g.piece].start + g.vertex as usize,
                above_floor(g.target * M_PER_MM, self.fabric.thickness_m),
            )
        });
    }

    /// The position of every vertex of every piece, in scene order, millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// let positions = solver.positions_mm();
    /// assert_eq!(positions[0][1], dvec3(100.0, 0.0, 0.0));
    /// ```
    pub fn positions_mm(&self) -> Vec<Vec<DVec3>> {
        self.ranges
            .iter()
            .map(|range| {
                self.x[range.clone()]
                    .iter()
                    .map(|p| *p * MM_PER_M)
                    .collect()
            })
            .collect()
    }

    /// The kinetic energy per kilogram of cloth, joules per kilogram: half the sum of mass times
    /// squared speed over the total mass.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.kinetic_j_per_kg(), 0.0);
    /// ```
    pub fn kinetic_j_per_kg(&self) -> f64 {
        self.kinetic
    }

    /// Each pin's pull, newtons, in the order the scene lists its pins: its strength times how far
    /// its gap is longer than its rest length at the end of the last step, or before the first step
    /// the pull the pin was given.
    pub(crate) fn pin_pulls_n(&self) -> Vec<f64> {
        self.pins.iter().map(|pin| pin.pull_n).collect()
    }

    /// Whether the kinetic energy per kilogram has stayed below `SETTLE_J_PER_KG` on each of the
    /// last 60 steps at a time step of 1/240 s, or 120 at 1/480 s, so the turning point of an
    /// oscillation never counts as rest. A step counts once whatever time it covers, so these
    /// steps can cover less than 0.25 s. False before that many steps have run, and while a pin is
    /// closing its gap or has a guide.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert!(!solver.is_settled());
    /// ```
    pub fn is_settled(&self) -> bool {
        let window = (SETTLE_WINDOW_S / self.settings.time_step_s - 1e-9).ceil() as usize;
        self.calm_steps >= window && !self.pins.iter().any(SolverPin::is_closing)
    }

    /// The side of its target that each pin aims its held point at, 1 for the front and -1 for the
    /// back, in the order the scene lists its pins (each piece in turn, its pins in order). The
    /// sides are the ones the last step kept, or before the first step the ones chosen when the
    /// solver was built. A pin to a point has 1, which its place does not read.
    pub(crate) fn pin_sides(&self) -> Vec<f64> {
        self.pins
            .iter()
            .map(|pin| pin.pull().map_or(1.0, |pull| pull.side))
            .collect()
    }

    /// The time the run's steps have covered, seconds. It can be less than the step count times
    /// the time step.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.time_s(), 0.0);
    /// ```
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Takes one step, which is to cover the settings' time step and the time the last step missed.
    ///
    /// Newton minimises the incremental potential, starting from the inertial prediction, or from
    /// the share of the move to it that the swept check allows. Each iteration is a preconditioned
    /// conjugate gradient solve (stop at the settings' relative residual or iteration limit), the
    /// swept check of its move, and a backtracking line search (Armijo constant 1e-4, at most 12
    /// halvings) that starts from the share the check allows. A share of 0 ends the step's Newton
    /// loop with the positions unchanged. The loop runs at most the settings' Newton iterations, or
    /// 40 in a scene with a cloth-to-cloth pin. The step ends
    /// when the largest vertex update is below 1e-5 metres; after an iteration whose move the
    /// swept check cut, when the longest vertex move of the full Newton direction is below 1e-5
    /// metres; in a scene with a cloth-to-cloth pin, when the longest vertex move of the full
    /// Newton direction is below 0.024 m/s times the time step in Normal and below 1e-5 metres in
    /// the other settings.
    ///
    /// A step covers its whole time when the swept check allows the whole move to the prediction,
    /// when its last Newton direction is within the stop tolerance above, or when no move was
    /// possible, which leaves the cloth at rest. Otherwise it covers
    /// 1 - (1 - p)(1 - a1)(1 - a2)..., where p is the share of the move to the prediction that the
    /// swept check allows and a1, a2, ... are the shares of the Newton moves. The time advances by
    /// what the step covers, and velocity is (x - xn) over it. The next step also covers what is
    /// missed, up to one time step, and time missed beyond that is dropped.
    ///
    /// Before the loop, each pin's rest length drops to at most its gap and then shortens by
    /// 250 mm/s over the time the step is to cover.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, SimPiece, SimScene, Solver};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// let report = solver.step();
    /// assert!(report.newton_iterations <= solver.settings().max_newton_iterations);
    /// assert!(solver.time_s() > 0.0);
    /// ```
    pub fn step(&mut self) -> StepReport {
        seamwright_prof::scope!(SIM, "solver.step");
        let h = self.step_time_s();
        choose_sides(&mut self.pins, &self.x, self.fabric.thickness_m, true);
        for pin in &mut self.pins {
            pin.close(&self.x, h);
        }
        let mut data = self.step_data();
        let mut x = data.first.clone();
        // The share of the step's time the moves so far leave uncovered; a move that the swept check
        // or the line search shortens leaves part of it.
        let mut left = data.first_left;
        let mut newton_iterations = 0;
        let mut cg_iterations = 0;
        #[cfg(test)]
        {
            self.most_pairs = 0;
        }
        let holds_pull = self.pins.iter().any(|pin| pin.pull().is_some());
        let newton_limit = if holds_pull {
            PULL_MAX_NEWTON_ITERATIONS
        } else {
            self.settings.max_newton_iterations
        };
        let converged_move_m = if holds_pull && self.settings == SolverSettings::NORMAL {
            PULL_NORMAL_CONVERGED_M_S * h
        } else {
            UPDATE_TOLERANCE_M
        };
        while newton_iterations < newton_limit {
            seamwright_prof::scope!(SIM, "newton");
            newton_iterations += 1;
            {
                seamwright_prof::scope!(SIM, "contact.search");
                data.elements = self.element_contacts(&x, &data.start);
            }
            {
                seamwright_prof::scope!(SIM, "contact.pairs");
                data.pairs = self
                    .contact
                    .find_pairs(&x)
                    .into_iter()
                    .map(|pair| ActivePair {
                        pair,
                        stiffness: 0.0,
                        friction: None,
                    })
                    .collect();
            }
            #[cfg(test)]
            {
                self.most_pairs = self.most_pairs.max(data.pairs.len());
            }
            let (gradient, matrix) = self.assemble(&x, &mut data);
            let rhs: Vec<DVec3> = gradient.iter().map(|g| -*g).collect();
            let mut dx = vec![DVec3::ZERO; x.len()];
            let request = SolveRequest {
                matrix: &matrix,
                rhs: &rhs,
                bodies: &self.ranges,
                tolerance: self.settings.cg_tolerance,
                max_iterations: self.settings.cg_max_iterations,
                cloth_pins: holds_pull,
            };
            let report = self.linear.solve(&request, &mut dx);
            if !report.converged {
                tracing::debug!(
                    iterations = report.iterations,
                    "conjugate gradient hit its iteration limit"
                );
            }
            cg_iterations += report.iterations;
            let fraction = {
                seamwright_prof::scope!(SIM, "contact.sweep");
                self.contact.sweep_fraction(&x, &dx)
            };
            if fraction == 0.0 {
                tracing::debug!(
                    pairs = data.pairs.len(),
                    "the swept check allows no move, so the Newton loop ends"
                );
                #[cfg(test)]
                {
                    self.held_iterations += 1;
                }
                break;
            }
            #[cfg(test)]
            {
                if fraction < 1.0 {
                    self.cut_iterations += 1;
                }
            }
            let alpha = self.line_search(&x, &dx, &gradient, &data, fraction);
            left *= 1.0 - alpha;
            let mut largest = 0.0_f64;
            let mut largest_direction = 0.0_f64;
            {
                seamwright_prof::scope!(SIM, "update");
                for (p, d) in x.iter_mut().zip(&dx) {
                    *p += alpha * *d;
                    largest = largest.max((alpha * *d).length());
                    largest_direction = largest_direction.max(d.length());
                }
            }
            // A step with a cloth pin, and an iteration whose move the swept check cut, end on the
            // full Newton direction, which a short line search step or a cut move does not hide
            // (Li et al. 2020, "Incremental Potential Contact", section 4.2). An uncut iteration of
            // a scene with no cloth pin keeps the test on the move it made.
            let longest = if holds_pull || fraction < 1.0 {
                largest_direction
            } else {
                largest
            };
            if longest < converged_move_m {
                if largest_direction < converged_move_m {
                    left = 0.0;
                }
                break;
            }
        }
        seamwright_prof::scope!(SIM, "finish_step");
        // A step that made no move has a share of 1 left: it counts as cloth at rest for the time.
        let covered_s = if left < 1.0 { (1.0 - left) * h } else { h };
        for (i, &xi) in x.iter().enumerate() {
            self.v[i] = (xi - data.start[i]) / covered_s;
        }
        self.x = x;
        for pin in &mut self.pins {
            pin.record_pull(&self.x);
        }
        self.time_s += covered_s;
        self.missed_s = (h - covered_s).min(self.settings.time_step_s);
        self.kinetic = self.kinetic_energy();
        self.calm_steps = if self.kinetic < SETTLE_J_PER_KG {
            self.calm_steps + 1
        } else {
            0
        };
        StepReport {
            newton_iterations,
            cg_iterations,
            kinetic_j_per_kg: self.kinetic,
        }
    }
}

impl Solver {
    /// The most pairs of cloth elements the search found in any Newton iteration of the last step.
    #[cfg(test)]
    pub(crate) fn most_pairs(&self) -> usize {
        self.most_pairs
    }

    /// The Newton iterations, since the solver was built, whose swept check allowed no move.
    #[cfg(test)]
    pub(crate) fn held_iterations(&self) -> usize {
        self.held_iterations
    }

    /// The Newton iterations, since the solver was built, whose swept check cut the move to a
    /// share above 0 and below 1.
    #[cfg(test)]
    pub(crate) fn cut_iterations(&self) -> usize {
        self.cut_iterations
    }

    /// The number of vertex pairs the contact data linked when the solver was built.
    #[cfg(test)]
    pub(crate) fn marked_pairs(&self) -> usize {
        self.contact.link_count()
    }

    /// The number of mesh edges that pass through a triangle at the current positions, over the
    /// (edge, triangle) pairs the pair rules do not exclude.
    #[cfg(test)]
    pub(crate) fn crossing_count(&self) -> usize {
        self.contact.crossing_count(&self.x)
    }

    /// The time the next step is to cover, seconds: the settings' time step and what the last step
    /// missed.
    fn step_time_s(&self) -> f64 {
        self.settings.time_step_s + self.missed_s
    }

    /// The values of the step that starts at the current positions and velocities: the inertial
    /// prediction, the first Newton iterate, the contact targets and the lagged friction.
    fn step_data(&self) -> StepData {
        seamwright_prof::scope!(SIM, "predict");
        let h = self.step_time_s();
        let start = self.x.clone();
        let predicted: Vec<DVec3> = start
            .iter()
            .zip(&self.v)
            .map(|(p, v)| *p + h * *v)
            .collect();
        let targets: Vec<Vec<f64>> = {
            seamwright_prof::scope!(SIM, "contact.detect");
            start
                .iter()
                .map(|p| targets(&self.solids, *p, self.fabric.thickness_m))
                .collect()
        };
        // Algorithm: the move from the start positions to the prediction is capped by the swept
        // check like a Newton move (Li et al. 2020, "Incremental Potential Contact"); the iterate
        // starts at the prediction itself, unchanged, when the check allows the whole move.
        let (first, first_left) = {
            seamwright_prof::scope!(SIM, "contact.sweep");
            let moves: Vec<DVec3> = predicted.iter().zip(&start).map(|(p, s)| *p - *s).collect();
            let fraction = self.contact.sweep_fraction(&start, &moves);
            if fraction == 1.0 {
                (predicted.clone(), 0.0)
            } else {
                let cut = start.iter().zip(&moves).map(|(s, m)| *s + fraction * *m);
                (cut.collect(), 1.0 - fraction)
            }
        };
        let friction = (0..self.x.len())
            .map(|i| {
                Friction::lagged(
                    &self.solids,
                    start[i],
                    self.mass[i],
                    &self.fabric,
                    h,
                    &targets[i],
                )
            })
            .collect();
        StepData {
            start,
            predicted,
            first_left,
            first,
            targets,
            friction,
            elements: Vec::new(),
            pairs: Vec::new(),
        }
    }

    /// The contacts at the deepest point of each mesh edge and triangle against each solid, for
    /// the vertices at `at` (metres), with the targets and the lagged friction taken at the
    /// points' places at the positions `start` (metres). The floor has none: the deepest point
    /// of an element against a plane is a vertex.
    ///
    /// A point gets a contact when it is more than `DEEPER_M` deeper than the element's boundary
    /// (its ends, or its edges) and closer to the solid than the collision thickness plus
    /// `REACH_MARGIN_M`. The loops run in fixed order, edges by first triangle and then
    /// triangles, so the contacts and their sums are deterministic.
    fn element_contacts(&self, at: &[DVec3], start: &[DVec3]) -> Vec<ElementContact> {
        /// A deepest point must be this much deeper than the element's boundary, metres.
        const DEEPER_M: f64 = 1e-5;
        /// How far beyond the collision thickness a point still gets a contact, metres.
        const REACH_MARGIN_M: f64 = 0.01;
        let reach = self.fabric.thickness_m + REACH_MARGIN_M;
        let mut out = Vec::new();
        for solid in 0..self.solids.len() {
            let gaps: Vec<(f64, DVec3)> = at.iter().map(|p| gap(&self.solids, solid, *p)).collect();
            // The shallowest known distance on each edge and, for an edge searched, its deepest
            // point and the normal there.
            let mut edge_depth = vec![f64::INFINITY; self.edges.len()];
            let mut edge_low: Vec<Option<(DVec3, DVec3)>> = vec![None; self.edges.len()];
            for (e, &[a, b]) in self.edges.iter().enumerate() {
                let (pa, pb) = (at[a as usize], at[b as usize]);
                let ends = gaps[a as usize].0.min(gaps[b as usize].0);
                edge_depth[e] = ends;
                // The distance changes by at most the length along an edge, so no point of the
                // edge reaches the solid.
                if ends - pa.distance(pb) > reach {
                    continue;
                }
                if is_deepest_toward(pa, gaps[a as usize].1, &[pb])
                    || is_deepest_toward(pb, gaps[b as usize].1, &[pa])
                {
                    continue;
                }
                let (t, depth) = deepest_on_edge(&self.solids, solid, pa, pb);
                if depth < ends {
                    edge_depth[e] = depth;
                    let p = pa.lerp(pb, t);
                    edge_low[e] = Some((p, gap(&self.solids, solid, p).1));
                }
                if depth < ends - DEEPER_M && depth < reach {
                    out.push(self.element_contact([a, b, 0], 2, [1.0 - t, t, 0.0], solid, start));
                }
            }
            for ((triangle, _), around) in self.membranes.iter().zip(&self.triangle_edges) {
                let corners = triangle.map(|v| at[v as usize]);
                let boundary = around
                    .iter()
                    .map(|&e| edge_depth[e as usize])
                    .fold(f64::INFINITY, f64::min);
                let longest = corners[0]
                    .distance(corners[1])
                    .max(corners[1].distance(corners[2]))
                    .max(corners[2].distance(corners[0]));
                // No point of the triangle is farther than its longest edge from a corner.
                if boundary - longest > reach {
                    continue;
                }
                let corner_is_deepest = (0..3).any(|i| {
                    is_deepest_toward(
                        corners[i],
                        gaps[triangle[i] as usize].1,
                        &[corners[(i + 1) % 3], corners[(i + 2) % 3]],
                    )
                });
                let edge_point_is_deepest = around.iter().any(|&e| {
                    let [a, b] = self.edges[e as usize];
                    edge_low[e as usize].is_some_and(|(p, normal)| {
                        let opposite = (0..3).find(|&i| triangle[i] != a && triangle[i] != b);
                        opposite.is_some_and(|i| is_deepest_toward(p, normal, &[corners[i]]))
                    })
                });
                if corner_is_deepest || edge_point_is_deepest {
                    continue;
                }
                let (weights, depth) = deepest_on_triangle(&self.solids, solid, corners);
                if depth < boundary - DEEPER_M && depth < reach {
                    out.push(self.element_contact(*triangle, 3, weights, solid, start));
                }
            }
        }
        out
    }

    /// The contact against `solid` at the point of `weights` in the `count` leading entries of
    /// `vertices`, with its target and friction taken at the point's place at `start` (metres).
    fn element_contact(
        &self,
        vertices: [u32; 3],
        count: usize,
        weights: [f64; 3],
        solid: usize,
        start: &[DVec3],
    ) -> ElementContact {
        let at_start: DVec3 = (0..count)
            .map(|k| start[vertices[k] as usize] * weights[k])
            .sum();
        let mass: f64 = (0..count)
            .map(|k| self.mass[vertices[k] as usize] * weights[k])
            .sum();
        let target = target_against(&self.solids, solid, at_start, self.fabric.thickness_m);
        let friction = Friction::lagged_against(
            &self.solids,
            solid,
            at_start,
            mass,
            &self.fabric,
            self.step_time_s(),
            target,
        );
        ElementContact {
            vertices,
            count,
            weights,
            solid,
            target,
            mass,
            friction,
        }
    }

    /// Half the sum of mass times squared speed over the total mass, joules per kilogram.
    fn kinetic_energy(&self) -> f64 {
        let total: f64 = self.mass.iter().sum();
        let energy: f64 = self
            .mass
            .iter()
            .zip(&self.v)
            .map(|(m, v)| 0.5 * m * v.length_squared())
            .sum();
        energy / total
    }

    /// The incremental potential at `x` (metres), joules.
    fn energy(&self, x: &[DVec3], data: &StepData) -> f64 {
        seamwright_prof::scope!(SIM, "energy");
        let h = self.step_time_s();
        let mut energy = 0.0;
        for (i, &xi) in x.iter().enumerate() {
            let m = self.mass[i];
            energy += m / (2.0 * h * h) * (xi - data.predicted[i]).length_squared();
            energy += DAMPING_PER_S * m / (2.0 * h) * (xi - data.start[i]).length_squared();
            energy += m * GRAVITY_M_S2 * xi.y;
            energy += penalty(&self.solids, x[i], m, &data.targets[i]).energy;
            energy += data.friction[i].iter().map(|f| f.energy(x[i])).sum::<f64>();
        }
        for contact in &data.elements {
            energy += contact.terms(&self.solids, x).energy;
        }
        let (offset_m, ghat_m) = (self.contact.closest_m(), self.contact.barrier_width_m());
        for active in &data.pairs {
            energy += active.energy(x, offset_m, ghat_m);
        }
        for pin in &self.pins {
            energy += match &pin.force {
                PinForce::Pull(pull) => pull.energy(x),
                PinForce::Spring(spring) => spring.energy(x),
            };
        }
        for (triangle, membrane) in &self.membranes {
            energy += membrane.energy(triangle.map(|v| x[v as usize]));
        }
        for hinge in &self.hinges {
            energy += hinge.energy(x);
        }
        if let Some((vertex, target)) = self.grab {
            energy += 0.5 * GRAB_STIFFNESS_N_M * (x[vertex] - target).length_squared();
        }
        energy
    }

    /// The gradient (newtons) and the Newton matrix (newtons per metre) at `x`: the membrane
    /// blocks are projected positive semi-definite, the other terms are positive semi-definite
    /// as they stand.
    fn assemble(&mut self, x: &[DVec3], data: &mut StepData) -> (Vec<DVec3>, BlockMatrix) {
        seamwright_prof::scope!(SIM, "assemble");
        let h = self.step_time_s();
        let mut gradient = vec![DVec3::ZERO; x.len()];
        let mut matrix = BlockMatrix::zeroed(&self.pattern);
        {
            seamwright_prof::scope!(SIM, "assemble.inertia_contact");
            for i in 0..x.len() {
                let m = self.mass[i];
                gradient[i] += m / (h * h) * (x[i] - data.predicted[i])
                    + DAMPING_PER_S * m / h * (x[i] - data.start[i])
                    + DVec3::new(0.0, m * GRAVITY_M_S2, 0.0);
                let inertia = m / (h * h) + DAMPING_PER_S * m / h;
                matrix.add(
                    i as u32,
                    i as u32,
                    DMat3::from_diagonal(DVec3::splat(inertia)),
                );
                let contact = penalty(&self.solids, x[i], m, &data.targets[i]);
                gradient[i] += contact.gradient;
                matrix.add(i as u32, i as u32, contact.hessian);
                for friction in &data.friction[i] {
                    gradient[i] += friction.gradient(x[i]);
                    matrix.add(i as u32, i as u32, friction.hessian(x[i]));
                }
            }
        }
        {
            seamwright_prof::scope!(SIM, "assemble.elements");
            for contact in &data.elements {
                let terms = contact.terms(&self.solids, x);
                for k in 0..contact.count {
                    gradient[contact.vertices[k] as usize] += contact.weights[k] * terms.gradient;
                    for l in k..contact.count {
                        matrix.add(
                            contact.vertices[k],
                            contact.vertices[l],
                            terms.hessian * (contact.weights[k] * contact.weights[l]),
                        );
                    }
                }
            }
        }
        {
            seamwright_prof::scope!(SIM, "assemble.pins");
            for (pin, slots) in self.pins.iter().zip(&self.pin_slots) {
                match &pin.force {
                    PinForce::Spring(spring) => {
                        for (vertex, share) in spring.gradient(x) {
                            gradient[vertex as usize] += share;
                        }
                        add_pin_blocks(&mut matrix, spring.hessian(x), slots);
                    }
                    PinForce::Pull(pull) => {
                        for (vertex, share) in pull.gradient(x) {
                            gradient[vertex as usize] += share;
                        }
                        add_pin_blocks(&mut matrix, pull.hessian(x), slots);
                    }
                }
            }
        }
        {
            seamwright_prof::scope!(SIM, "assemble.membrane");
            {
                seamwright_prof::scope!(SIM, "membrane.compute");
                self.membranes
                    .par_iter()
                    .zip(self.membrane_terms.par_iter_mut())
                    .with_min_len(MEMBRANES_PER_TASK)
                    .for_each(|((triangle, membrane), terms)| {
                        *terms = membrane_terms(membrane, triangle.map(|v| x[v as usize]));
                    });
            }
            {
                // Added in triangle order, corner by corner, so every sum has its terms in one
                // fixed order whatever computed them.
                seamwright_prof::scope!(SIM, "membrane.add");
                for ((terms, (triangle, _)), slots) in self
                    .membrane_terms
                    .iter()
                    .zip(&self.membranes)
                    .zip(&self.membrane_slots)
                {
                    for k in 0..3 {
                        gradient[triangle[k] as usize] += terms.gradient[k];
                    }
                    add_membrane_blocks(&mut matrix, *triangle, terms, slots);
                }
            }
        }
        {
            seamwright_prof::scope!(SIM, "assemble.bending");
            for (hinge, slots) in self.hinges.iter().zip(&self.hinge_slots) {
                for (vertex, g) in hinge.vertices.iter().zip(hinge.gradient(x)) {
                    gradient[*vertex as usize] += g;
                }
                add_hinge_blocks(&mut matrix, hinge, slots);
            }
        }
        {
            seamwright_prof::scope!(SIM, "assemble.pairs");
            if !data.pairs.is_empty() {
                let elastic = self.elastic_matrix();
                let (offset_m, ghat_m) = (self.contact.closest_m(), self.contact.barrier_width_m());
                for active in &mut data.pairs {
                    let pair = active.pair;
                    let count = pair.count;
                    // Algorithm: the stiffness of Ando 2024, "A Cubic Barrier with
                    // Elasticity-Inclusive Dynamic Stiffness". Its mass-over-gap-squared term
                    // (kg/m^2) and the cloth's stiffness (N/m) are added as the reference adds
                    // them, with no consistent unit. The cloth's stiffness counts each pin to
                    // cloth, as ppf-contact-solver counts its stitches in the matrix it copies to
                    // `tmp_fixed` before adding contact: a pin left out pulls a pair together
                    // harder than the push can resist.
                    let e = pair.gap(x);
                    active.stiffness = compute_stiffness(
                        &pair.vertices[..count],
                        &pair.weights[..count],
                        &self.mass,
                        &elastic,
                        e,
                        offset_m,
                    );
                    if pair.friction {
                        // Newtons: the barrier's push along the gap vector.
                        let push = pair.multiplicity
                            * active.stiffness
                            * cubic::gradient(e.length() - offset_m, ghat_m).abs();
                        active.friction = Some(PairFriction::new(
                            push,
                            e,
                            pair.gap(&data.start),
                            self.fabric.friction,
                        ));
                    }
                }
                for active in &data.pairs {
                    active.add_terms(x, offset_m, ghat_m, &mut gradient, &mut matrix);
                }
            }
        }
        if let Some((vertex, target)) = self.grab {
            seamwright_prof::scope!(SIM, "assemble.grab");
            gradient[vertex] += GRAB_STIFFNESS_N_M * (x[vertex] - target);
            matrix.add(
                vertex as u32,
                vertex as u32,
                DMat3::from_diagonal(DVec3::splat(GRAB_STIFFNESS_N_M)),
            );
        }
        (gradient, matrix)
    }

    /// The Newton matrix of the membranes, the bending hinges and the pins to cloth, newtons per
    /// metre: the cloth's own stiffness, from the membrane terms last computed and the hinge
    /// Hessians, and each pin to cloth's `ClothPull::hessian`, placed in the same order and
    /// through the same helpers as the main assembly. Pins to a point, the grab, inertia and
    /// contact are left out. The pins' blocks are taken at the positions at the start of the step,
    /// which departs from the reference (it takes them at the Newton iterate): taken at the
    /// iterate, the stiffness follows a pin through a loosely solved step and the Normal mode
    /// drifts.
    ///
    /// Source: ppf-contact-solver (Ando 2024) reads its barrier stiffness from its elastic and
    /// stitch blocks, the matrix it copies to `tmp_fixed` before adding contact; a pin to cloth is
    /// the counterpart of its stitch, and a pin to a fixed place is not counted.
    fn elastic_matrix(&self) -> BlockMatrix {
        let mut matrix = BlockMatrix::zeroed(&self.pattern);
        for (pin, slots) in self.pins.iter().zip(&self.pin_slots) {
            if let Some(pull) = pin.pull() {
                add_pin_blocks(&mut matrix, pull.hessian(&self.x), slots);
            }
        }
        for ((terms, (triangle, _)), slots) in self
            .membrane_terms
            .iter()
            .zip(&self.membranes)
            .zip(&self.membrane_slots)
        {
            add_membrane_blocks(&mut matrix, *triangle, terms, slots);
        }
        for (hinge, slots) in self.hinges.iter().zip(&self.hinge_slots) {
            add_hinge_blocks(&mut matrix, hinge, slots);
        }
        matrix
    }

    /// The step length along `dx` by backtracking on the incremental potential: the first of
    /// `first_alpha`, `first_alpha` / 2, ... (at most 12 halvings) that meets the Armijo
    /// condition, or 0 when none does.
    fn line_search(
        &self,
        x: &[DVec3],
        dx: &[DVec3],
        gradient: &[DVec3],
        data: &StepData,
        first_alpha: f64,
    ) -> f64 {
        seamwright_prof::scope!(SIM, "line_search");
        let e0 = self.energy(x, data);
        let slope: f64 = gradient.iter().zip(dx).map(|(g, d)| g.dot(*d)).sum();
        let mut alpha = first_alpha;
        for _ in 0..=MAX_HALVINGS {
            let trial: Vec<DVec3> = x.iter().zip(dx).map(|(p, d)| *p + alpha * *d).collect();
            if self.energy(&trial, data) <= e0 + ARMIJO * alpha * slope {
                return alpha;
            }
            alpha *= 0.5;
        }
        0.0
    }
}

#[cfg(test)]
mod tests;
