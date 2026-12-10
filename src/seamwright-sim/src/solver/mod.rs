// SPDX-License-Identifier: GPL-3.0-only
//! The implicit cloth solver: backward Euler as the minimisation of an incremental potential.
//!
//! Algorithm: each step minimises the sum of three terms with Newton steps and a backtracking line
//! search: (1 / 2h^2) (x - xhat)^T M (x - xhat), then (alpha / 2h) (x - xn)^T M (x - xn), then
//! Psi(x), where h is the time step, xhat = xn + h vn is the inertial prediction, M the lumped
//! mass matrix, alpha the mass-proportional damping rate and Psi the membrane, bending, gravity,
//! contact, friction and grab energies. Source: Martin, Thomaszewski, Grinspun and Gross 2011,
//! "Example-based elastic materials"; Gast, Schroeder, Stomakhin, Jiang and Teran 2015,
//! "Optimization integrator for large time steps". Chosen over a single linearised step so that
//! stiff stretch cannot make the step diverge at 1/240 s. The Newton matrix projects each
//! membrane block to positive semi-definite, so a step is always a descent direction, and the
//! linear solve is the preconditioned conjugate gradient of `linear`.
//!
//! Units: the scene arrives in millimetres, the solver works in metres, kilograms and seconds, and
//! positions leave in millimetres. Nothing inside a step is random or threaded and every loop runs
//! in a fixed order, so equal scenes give bit-equal positions.

use std::ops::Range;

use glam::{DMat3, DVec2, DVec3};
use seamwright_doc::ObjectId;
use seamwright_geom::Solid;

use crate::contact::{Friction, penalty, targets};
use crate::energy::{Hinge, Membrane, hinges};
use crate::fabric::Fabric;
use crate::linear::{BlockMatrix, pcg, sorted_pairs};
use crate::settings::SolverSettings;

/// The time step of the Normal and Fitting settings, seconds.
pub const TIME_STEP_S: f64 = 1.0 / 240.0;

/// The gravitational acceleration along -Y, metres per second squared.
pub const GRAVITY_M_S2: f64 = 9.81;

/// The mass-proportional (Rayleigh) damping rate, per second.
pub const DAMPING_PER_S: f64 = 1.0;

/// The kinetic energy per kilogram of cloth below which a scene is settled, joules per kilogram
/// (a root-mean-square speed of 2 millimetres per second).
pub const SETTLE_J_PER_KG: f64 = 2.0e-6;

/// The simulated time over which the kinetic energy must stay below `SETTLE_J_PER_KG`, seconds.
const SETTLE_WINDOW_S: f64 = 0.25;

/// The stiffness of the spring from a grabbed vertex to its target, newtons per metre.
pub const GRAB_STIFFNESS_N_M: f64 = 50.0;

/// A step ends when no vertex moves farther than this in one Newton iteration, metres.
const UPDATE_TOLERANCE_M: f64 = 1e-5;

/// The Armijo sufficient-decrease constant of the line search, dimensionless.
const ARMIJO: f64 = 1e-4;

/// The most times the line search halves its step.
const MAX_HALVINGS: usize = 12;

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
    /// The pinned vertices with the world position each is held at, millimetres.
    pub pins: Vec<(u32, DVec3)>,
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
    /// The penalty target distance of each vertex against each solid, metres; empty for a pinned
    /// vertex or a scene without solids.
    targets: Vec<Vec<f64>>,
    /// The lagged friction terms of each vertex.
    friction: Vec<Vec<Friction>>,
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
    /// Whether each vertex is pinned.
    fixed: Vec<bool>,
    /// The membrane of every non-degenerate triangle with its global vertex indices.
    membranes: Vec<([u32; 3], Membrane)>,
    /// The bending hinges with global vertex indices.
    hinges: Vec<Hinge>,
    /// The sorted distinct vertex pairs that share an element, for the sparse matrix.
    pairs: Vec<(u32, u32)>,
    /// The grabbed global vertex and its target, metres.
    grab: Option<(usize, DVec3)>,
    /// The time elapsed in the run, seconds.
    time_s: f64,
    /// The consecutive steps, ending with the last, whose kinetic energy per kilogram was below the settle threshold.
    calm_steps: usize,
    /// The kinetic energy per kilogram now, joules per kilogram.
    kinetic: f64,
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
    /// A solver for `scene` with the Normal settings; see `Solver::with_settings`. Pinned vertices start at their held positions and every velocity is zero.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.positions_mm()[0].len(), 3);
    /// ```
    pub fn new(scene: SimScene) -> Solver {
        Solver::with_settings(scene, SolverSettings::NORMAL)
    }

    /// A solver for `scene` that steps with `settings`. Pinned vertices start at their held
    /// positions and every velocity is zero; mass is lumped as in `Solver::new`.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON };
    /// let solver = Solver::with_settings(scene, SolverSettings::FITTING);
    /// assert_eq!(solver.settings(), SolverSettings::FITTING);
    /// ```
    pub fn with_settings(scene: SimScene, settings: SolverSettings) -> Solver {
        let mut x = Vec::new();
        let mut mass = Vec::new();
        let mut fixed = Vec::new();
        let mut ranges = Vec::new();
        let mut membranes = Vec::new();
        let mut all_hinges = Vec::new();
        let mut pairs = Vec::new();
        for piece in &scene.pieces {
            let offset = x.len();
            let shift = offset as u32;
            ranges.push(offset..offset + piece.positions.len());
            x.extend(piece.positions.iter().map(|p| *p * M_PER_MM));
            mass.extend(std::iter::repeat_n(0.0, piece.positions.len()));
            fixed.extend(std::iter::repeat_n(false, piece.positions.len()));
            for &(vertex, held) in &piece.pins {
                x[offset + vertex as usize] = held * M_PER_MM;
                fixed[offset + vertex as usize] = true;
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
        let count = x.len();
        Solver {
            settings,
            fabric: scene.fabric,
            solids: scene.solids,
            ranges,
            x,
            v: vec![DVec3::ZERO; count],
            mass,
            fixed,
            membranes,
            hinges: all_hinges,
            pairs: sorted_pairs(&pairs),
            grab: None,
            time_s: 0.0,
            calm_steps: 0,
            kinetic: 0.0,
        }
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// solver.set_settings(SolverSettings::ANIMATION);
    /// assert_eq!(solver.settings(), SolverSettings::ANIMATION);
    /// ```
    pub fn set_settings(&mut self, settings: SolverSettings) {
        self.settings = settings;
    }

    /// Sets or clears the grab. A grabbed vertex is pulled toward its target by a spring of
    /// `GRAB_STIFFNESS_N_M`; it is not fixed.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// solver.set_grab(Some(seamwright_sim::Grab { piece: 0, vertex: 1, target: dvec3(100.0, 50.0, 0.0) }));
    /// solver.set_grab(None);
    /// ```
    pub fn set_grab(&mut self, grab: Option<Grab>) {
        self.grab = grab.map(|g| {
            (
                self.ranges[g.piece].start + g.vertex as usize,
                g.target * M_PER_MM,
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.kinetic_j_per_kg(), 0.0);
    /// ```
    pub fn kinetic_j_per_kg(&self) -> f64 {
        self.kinetic
    }

    /// Whether the kinetic energy per kilogram has stayed below `SETTLE_J_PER_KG` on every step of
    /// the last 0.25 s of simulated time (60 steps at 1/240 s, 120 at 1/480 s), so the turning
    /// point of an oscillation never counts as rest. False before that many steps have run.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert!(!solver.is_settled());
    /// ```
    pub fn is_settled(&self) -> bool {
        let window = (SETTLE_WINDOW_S / self.settings.time_step_s - 1e-9).ceil() as usize;
        self.calm_steps >= window
    }

    /// The time elapsed in the run, seconds.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// assert_eq!(solver.time_s(), 0.0);
    /// ```
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Advances the run by the settings' time step.
    ///
    /// Newton minimises the incremental potential: at most the settings' Newton iterations, each a
    /// preconditioned conjugate gradient solve (stop at the settings' relative residual or iteration
    /// limit) and a backtracking
    /// line search (Armijo constant 1e-4, at most 12 halvings). The step ends when the largest vertex
    /// update is below 1e-5 metres. Velocity is then (x - xn) / h.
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
    /// #     pins: vec![(0, dvec3(0.0, 0.0, 0.0))],
    /// # };
    /// # let mut solver = Solver::new(SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON });
    /// let report = solver.step();
    /// assert!(report.newton_iterations <= solver.settings().max_newton_iterations);
    /// assert!(solver.time_s() > 0.0);
    /// ```
    pub fn step(&mut self) -> StepReport {
        let h = self.settings.time_step_s;
        let start = self.x.clone();
        let mut predicted = start.clone();
        for i in 0..self.x.len() {
            if !self.fixed[i] {
                predicted[i] = start[i] + h * self.v[i];
            }
        }
        let targets: Vec<Vec<f64>> = (0..self.x.len())
            .map(|i| {
                if self.fixed[i] || self.solids.is_empty() {
                    Vec::new()
                } else {
                    targets(&self.solids, start[i], self.fabric.thickness_m)
                }
            })
            .collect();
        let friction = (0..self.x.len())
            .map(|i| {
                if self.fixed[i] || self.solids.is_empty() {
                    Vec::new()
                } else {
                    Friction::lagged(
                        &self.solids,
                        start[i],
                        self.mass[i],
                        &self.fabric,
                        h,
                        &targets[i],
                    )
                }
            })
            .collect();
        let data = StepData {
            start,
            predicted,
            targets,
            friction,
        };
        let mut x = data.predicted.clone();
        let mut newton_iterations = 0;
        let mut cg_iterations = 0;
        for _ in 0..self.settings.max_newton_iterations {
            newton_iterations += 1;
            let (gradient, matrix) = self.assemble(&x, &data);
            let rhs: Vec<DVec3> = gradient.iter().map(|g| -*g).collect();
            let mut dx = vec![DVec3::ZERO; x.len()];
            let report = pcg(
                &matrix,
                &rhs,
                &self.fixed,
                &mut dx,
                self.settings.cg_tolerance,
                self.settings.cg_max_iterations,
            );
            if !report.converged {
                tracing::debug!(
                    iterations = report.iterations,
                    "conjugate gradient hit its iteration limit"
                );
            }
            cg_iterations += report.iterations;
            let alpha = self.line_search(&x, &dx, &gradient, &data);
            let mut largest = 0.0_f64;
            for (p, d) in x.iter_mut().zip(&dx) {
                *p += alpha * *d;
                largest = largest.max((alpha * *d).length());
            }
            if largest < UPDATE_TOLERANCE_M {
                break;
            }
        }
        for (i, &xi) in x.iter().enumerate() {
            self.v[i] = if self.fixed[i] {
                DVec3::ZERO
            } else {
                (xi - data.start[i]) / h
            };
        }
        self.x = x;
        self.time_s += h;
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
        let h = self.settings.time_step_s;
        let mut energy = 0.0;
        for (i, &xi) in x.iter().enumerate() {
            let m = self.mass[i];
            energy += m / (2.0 * h * h) * (xi - data.predicted[i]).length_squared();
            energy += DAMPING_PER_S * m / (2.0 * h) * (xi - data.start[i]).length_squared();
            energy += m * GRAVITY_M_S2 * xi.y;
            if !self.fixed[i] && !self.solids.is_empty() {
                energy += penalty(&self.solids, x[i], m, &data.targets[i]).energy;
                energy += data.friction[i].iter().map(|f| f.energy(x[i])).sum::<f64>();
            }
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
    fn assemble(&self, x: &[DVec3], data: &StepData) -> (Vec<DVec3>, BlockMatrix) {
        let h = self.settings.time_step_s;
        let mut gradient = vec![DVec3::ZERO; x.len()];
        let mut matrix = BlockMatrix::new(x.len(), &self.pairs);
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
            if !self.fixed[i] && !self.solids.is_empty() {
                let contact = penalty(&self.solids, x[i], m, &data.targets[i]);
                gradient[i] += contact.gradient;
                matrix.add(i as u32, i as u32, contact.hessian);
                for friction in &data.friction[i] {
                    gradient[i] += friction.gradient(x[i]);
                    matrix.add(i as u32, i as u32, friction.hessian(x[i]));
                }
            }
        }
        for (triangle, membrane) in &self.membranes {
            let corners = triangle.map(|v| x[v as usize]);
            let g = membrane.gradient(corners);
            let hessian = membrane.projected_hessian(corners);
            for k in 0..3 {
                gradient[triangle[k] as usize] += g[k];
                matrix.add(triangle[k], triangle[k], block(&hessian, k, k));
                for l in k + 1..3 {
                    matrix.add(triangle[k], triangle[l], block(&hessian, k, l));
                }
            }
        }
        for hinge in &self.hinges {
            let g = hinge.gradient(x);
            let q = hinge.hessian();
            for i in 0..4 {
                gradient[hinge.vertices[i] as usize] += g[i];
                matrix.add(
                    hinge.vertices[i],
                    hinge.vertices[i],
                    DMat3::from_diagonal(DVec3::splat(q[i][i])),
                );
                for (j, &vertex_j) in hinge.vertices.iter().enumerate().skip(i + 1) {
                    matrix.add(
                        hinge.vertices[i],
                        vertex_j,
                        DMat3::from_diagonal(DVec3::splat(q[i][j])),
                    );
                }
            }
        }
        if let Some((vertex, target)) = self.grab {
            gradient[vertex] += GRAB_STIFFNESS_N_M * (x[vertex] - target);
            matrix.add(
                vertex as u32,
                vertex as u32,
                DMat3::from_diagonal(DVec3::splat(GRAB_STIFFNESS_N_M)),
            );
        }
        (gradient, matrix)
    }

    /// The step length along `dx` by backtracking on the incremental potential: the first of
    /// 1, 1/2, ... (at most 12 halvings) that meets the Armijo condition, or 0 when none does.
    fn line_search(&self, x: &[DVec3], dx: &[DVec3], gradient: &[DVec3], data: &StepData) -> f64 {
        let e0 = self.energy(x, data);
        let slope: f64 = gradient.iter().zip(dx).map(|(g, d)| g.dot(*d)).sum();
        let mut alpha = 1.0;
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
