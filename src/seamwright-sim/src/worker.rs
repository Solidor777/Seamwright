// SPDX-License-Identifier: GPL-3.0-only
//! The worker thread that runs a `ClothSolver` beside the interface.
//!
//! The thread owns the solver. The interface side only locks to swap an `Arc` or to set an input,
//! never across a step, so it never waits on a step.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use glam::DVec3;
use seamwright_doc::{Message, ObjectId, QualifiedName};

use crate::cloth_solver::{ClothSolver, PickedSolver, SOLVER_PROCESSOR};
use crate::settings::SolverSettings;
use crate::solver::{Grab, SeamRun, SimScene};

/// The most simulated time the run may fall behind the wall clock before the backlog is dropped,
/// seconds. Dropping it makes a slow machine run in slow motion instead of never catching up.
pub const MAX_BACKLOG_S: f64 = 0.1;

/// The state of the cloth after one step.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// The position of every vertex of each piece, world millimetres, in scene order.
    pub pieces: Vec<(ObjectId, Vec<DVec3>)>,
    /// Whether the solver reports the cloth settled.
    pub settled: bool,
    /// The simulated time since the run began, seconds.
    pub time_s: f64,
    /// The steps taken since the run began.
    pub steps: u64,
    /// The side of its target that each pin aims its held point at, 1 for the front and -1 for
    /// the back, in the order the run's scene lists its pins (each piece in turn, its pins in
    /// order); a pin to a point has 1, which its place does not read. `pin_places` takes these to
    /// draw each pin on the side the solver keeps.
    pub pin_sides: Vec<f64>,
    /// The pull each pin has reached, newtons, in the order of `pin_sides`.
    pub pin_pulls_n: Vec<f64>,
    /// Whether each seam is sewn and the pull of each of its ties, in scene order.
    pub seams: Vec<SeamRun>,
    /// The id of the solver whose method steps the cloth: the picked one, or
    /// [`SOLVER_PROCESSOR`] once there is a `fallback`.
    pub solver: QualifiedName,
    /// Why the run steps with the processor's method and not the picked solver's, when it does.
    pub fallback: Option<Message>,
}

/// What the interface side sets for the thread to read.
struct Input {
    /// The current grab.
    grab: Option<Grab>,
    /// Whether `grab` changed since the thread last read it.
    changed: bool,
    /// The settings the thread has not applied yet. Setting them does not wake a settled run.
    settings: Option<SolverSettings>,
    /// Whether the thread is asked to end.
    stop: bool,
}

/// The state shared between the interface side and the thread.
struct Shared {
    /// The inputs; the condition variable `wake` signals a change to them.
    input: Mutex<Input>,
    /// Signalled when `input` changes.
    wake: Condvar,
    /// The latest snapshot, replaced after each step.
    snapshot: Mutex<Arc<Snapshot>>,
}

impl Shared {
    /// Locks the inputs.
    fn lock_input(&self) -> MutexGuard<'_, Input> {
        self.input
            .lock()
            .expect("the worker input lock is not poisoned")
    }
}

/// A cloth run on its own thread, paced to the wall clock.
pub struct Worker {
    /// The state shared with the thread.
    shared: Arc<Shared>,
    /// The thread, until it is joined.
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts a thread named `seamwright-sim` that steps the `picked` solver over `scene` with
    /// `settings`. The solver is built on the calling thread.
    ///
    /// The thread keeps simulated time equal to the time since this call: it steps while simulated
    /// time is behind and sleeps until the next step is due. When it falls more than
    /// `MAX_BACKLOG_S` behind it drops the backlog. When the solver is settled and no input
    /// changed it sleeps until an input changes or the worker stops.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, ClothSolverRegistry, SimMode, SimPiece, SimScene};
    /// # use seamwright_sim::{SolverChoice, SolverSettings, Worker};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON, seams: vec![] };
    /// # let picked = ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3);
    /// let worker = Worker::start(scene, SolverSettings::NORMAL, picked);
    /// assert_eq!(worker.snapshot().pieces.len(), 1);
    /// worker.stop();
    /// ```
    pub fn start(scene: SimScene, settings: SolverSettings, picked: PickedSolver) -> Worker {
        let ids: Vec<ObjectId> = scene.pieces.iter().map(|p| p.piece).collect();
        let solver = (picked.def.start)(scene, settings);
        let source = Source {
            ids,
            picked: picked.def.id.clone(),
            fallback: picked.fallback,
        };
        let shared = Arc::new(Shared {
            input: Mutex::new(Input {
                grab: None,
                changed: false,
                settings: None,
                stop: false,
            }),
            wake: Condvar::new(),
            snapshot: Mutex::new(Arc::new(snapshot_of(&*solver, &source, 0))),
        });
        let begun = Instant::now();
        let thread = {
            let shared = Arc::clone(&shared);
            std::thread::Builder::new()
                .name("seamwright-sim".to_owned())
                .spawn(move || run(&shared, solver, &source, begun))
                .expect("the operating system starts the simulation thread")
        };
        Worker {
            shared,
            thread: Some(thread),
        }
    }

    /// The latest snapshot. It only locks to clone an `Arc`, so it never waits on a step.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, ClothSolverRegistry, SimMode, SimPiece, SimScene};
    /// # use seamwright_sim::{SolverChoice, SolverSettings, Worker};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON, seams: vec![] };
    /// # let picked = ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3);
    /// let worker = Worker::start(scene, SolverSettings::NORMAL, picked);
    /// let snapshot = worker.snapshot();
    /// assert_eq!(snapshot.pieces[0].1.len(), 3);
    /// worker.stop();
    /// ```
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(
            &self
                .shared
                .snapshot
                .lock()
                .expect("the snapshot lock is not poisoned"),
        )
    }

    /// Sets or clears the grab and wakes a settled run.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, ClothSolverRegistry, SimMode, SimPiece, SimScene};
    /// # use seamwright_sim::{SolverChoice, SolverSettings, Worker};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON, seams: vec![] };
    /// # use seamwright_sim::Grab;
    /// # let picked = ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3);
    /// let worker = Worker::start(scene, SolverSettings::NORMAL, picked);
    /// worker.set_grab(Some(Grab { piece: 0, vertex: 1, target: dvec3(100.0, 50.0, 0.0) }));
    /// worker.set_grab(None);
    /// worker.stop();
    /// ```
    pub fn set_grab(&self, grab: Option<Grab>) {
        let mut input = self.shared.lock_input();
        input.grab = grab;
        input.changed = true;
        drop(input);
        self.shared.wake.notify_all();
    }

    /// Sets the solver settings; they apply before the next step. A settled run stays asleep.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, ClothSolverRegistry, SimMode, SimPiece, SimScene};
    /// # use seamwright_sim::{SolverChoice, SolverSettings, Worker};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON, seams: vec![] };
    /// # let picked = ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3);
    /// let worker = Worker::start(scene, SolverSettings::NORMAL, picked);
    /// worker.set_settings(SolverSettings::ANIMATION);
    /// worker.stop();
    /// ```
    pub fn set_settings(&self, settings: SolverSettings) {
        self.shared.lock_input().settings = Some(settings);
    }

    /// Asks the thread to end after its current step, joins it and returns the last snapshot.
    ///
    /// A panic on the thread is resumed here.
    ///
    /// # Examples
    ///
    /// ```
    /// # use glam::{dvec2, dvec3};
    /// # use seamwright_doc::ObjectId;
    /// # use seamwright_sim::{COTTON, ClothSolverRegistry, SimMode, SimPiece, SimScene};
    /// # use seamwright_sim::{SolverChoice, SolverSettings, Worker};
    /// # let piece = SimPiece {
    /// #     piece: ObjectId::from_raw(1).unwrap(),
    /// #     rest: vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)],
    /// #     triangles: vec![[0, 1, 2]],
    /// #     positions: vec![dvec3(0.0, 0.0, 0.0), dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)],
    /// #     pins: vec![],
    /// # };
    /// # let scene = SimScene { pieces: vec![piece], solids: vec![], fabric: COTTON, seams: vec![] };
    /// # let picked = ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3);
    /// let worker = Worker::start(scene, SolverSettings::NORMAL, picked);
    /// let before = worker.snapshot();
    /// let last = worker.stop();
    /// assert!(last.steps >= before.steps);
    /// ```
    pub fn stop(mut self) -> Arc<Snapshot> {
        self.finish();
        self.snapshot()
    }

    /// Asks the thread to end and joins it; resumes a panic of the thread unless this thread is
    /// already unwinding.
    fn finish(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        self.shared.lock_input().stop = true;
        self.shared.wake.notify_all();
        if let Err(panic) = thread.join()
            && !std::thread::panicking()
        {
            std::panic::resume_unwind(panic);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.finish();
    }
}

/// What a snapshot takes from the start of the run and not from the solver's state.
struct Source {
    /// The piece of each of the solver's position lists, in scene order.
    ids: Vec<ObjectId>,
    /// The id of the picked solver.
    picked: QualifiedName,
    /// Why the pick was the processor's solver and not the chosen one.
    fallback: Option<Message>,
}

/// The snapshot of `solver` after `steps` steps.
fn snapshot_of(solver: &dyn ClothSolver, source: &Source, steps: u64) -> Snapshot {
    let fallback = source.fallback.clone().or_else(|| solver.fallback());
    let id = if fallback.is_some() {
        QualifiedName::parse(SOLVER_PROCESSOR)
            .expect("the processor solver's id is a qualified name")
    } else {
        source.picked.clone()
    };
    Snapshot {
        pieces: source
            .ids
            .iter()
            .copied()
            .zip(solver.positions_mm())
            .collect(),
        settled: solver.is_settled(),
        time_s: solver.time_s(),
        steps,
        pin_sides: solver.pin_sides(),
        pin_pulls_n: solver.pin_pulls_n(),
        seams: solver.seam_runs(),
        solver: id,
        fallback,
    }
}

/// The thread body. The wall clock is kept as a base instant paired with the simulated time at that
/// instant, so re-basing never subtracts from an `Instant`.
fn run(shared: &Shared, mut solver: Box<dyn ClothSolver>, source: &Source, begun: Instant) {
    let mut base_wall = begun;
    let mut base_sim_s = 0.0;
    let mut steps = 0_u64;
    // Whether an input arrived since the last step; a settled run sleeps only when none did.
    let mut fresh = false;
    loop {
        let mut input = shared.lock_input();
        if input.stop {
            return;
        }
        if let Some(settings) = input.settings.take() {
            solver.set_settings(settings);
        }
        if input.changed {
            solver.set_grab(input.grab);
            input.changed = false;
            fresh = true;
        }
        if !fresh && solver.is_settled() {
            // Sleep with no timeout, then re-base so the sleeping time is not caught up.
            drop(
                shared
                    .wake
                    .wait_while(input, |i| !i.stop && !i.changed)
                    .expect("the worker input lock is not poisoned"),
            );
            base_wall = Instant::now();
            base_sim_s = solver.time_s();
            continue;
        }
        let wall_s = base_sim_s + base_wall.elapsed().as_secs_f64();
        let sim_s = solver.time_s();
        if sim_s >= wall_s {
            drop(
                shared
                    .wake
                    .wait_timeout_while(input, Duration::from_secs_f64(sim_s - wall_s), |i| {
                        !i.stop && !i.changed
                    })
                    .expect("the worker input lock is not poisoned"),
            );
            continue;
        }
        drop(input);
        if wall_s - sim_s > MAX_BACKLOG_S {
            base_wall = Instant::now();
            base_sim_s = sim_s;
        }
        seamwright_prof::scope!(crate::prof::SIM, "physics");
        solver.step();
        fresh = false;
        steps += 1;
        seamwright_prof::scope!(crate::prof::SIM, "snapshot");
        let snapshot = Arc::new(snapshot_of(&*solver, source, steps));
        *shared
            .snapshot
            .lock()
            .expect("the snapshot lock is not poisoned") = snapshot;
    }
}

#[cfg(test)]
pub(crate) mod tests;
