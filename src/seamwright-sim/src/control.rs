// SPDX-License-Identifier: GPL-3.0-only
//! The run control of the Simulate command: one cloth run per document, on its own thread.
//!
//! A run writes the positions of the stored cloth, the pull of each pin, and of each seam whether
//! it is sewn and the pull of each tie, and nothing else.
//!
//! A run is started by `sim.simulate`, which installs a pending edit on the document. Before any
//! command edits the document the pending edit stops the run's worker and writes the cloth the
//! worker reached as an undo step, joined to the open gesture when the edit belongs to one. Once per interface frame [`SimControl::sync`] restarts
//! the run after that edit, or ends it when the edit turned the cloth's flat shape into another or
//! was an undo. The flat pattern stays the rest state: a run never writes a rest shape.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use glam::DVec3;
use seamwright_cmd::{
    CheckKind, CommandContext, CommandDef, CommandError, DocumentHandle, KeyChord, Session,
};
use seamwright_doc::cloth::{ClothKinds, ClothView};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::sewing::SeamView;
use seamwright_doc::{
    Document, EditError, Editor, GestureId, Message, ObjectId, ParamName, Transaction, Value,
};

use crate::fabric::COTTON;
use crate::full_speed::FullSpeed;
use crate::mesh::{PieceRings, piece_rings};
use crate::place::resolve_pins;
use crate::rule::{flatten, particle_distance_of, placement_of};
use crate::sim_mod::{MSG_NO_PIECE, command_id, has_piece, newtons, qn};
use crate::{
    ClothSolverRegistry, FlatMeshes, Grab, SeamRun, SimMode, Snapshot, SolverChoice, Worker,
    piece_cloths, rigid_motion, sim_scene,
};

#[cfg(test)]
mod tests;

/// The id of the command that turns the cloth run of the active document on or off.
pub const CMD_SIMULATE: &str = "sim.simulate";

/// One change a run writes: the new positions of a stored cloth, a new stored cloth, or the pull
/// of a pin.
enum Write {
    /// Sets the world positions, millimetres, of the stored cloth object.
    Positions(ObjectId, Vec<DVec3>),
    /// Stores the cloth of a piece that had none.
    Insert(ClothView),
    /// Sets the pull, newtons, of the pin object.
    Pull(ObjectId, f64),
    /// Sets whether the seam object is sewn and the pull of each of its ties.
    Seam(SeamRun),
}

/// The run of one document.
struct Run {
    /// The thread stepping the cloth; `None` between the pending edit that stopped it and the
    /// restart by [`SimControl::sync`].
    worker: Option<Worker>,
    /// The particle distance in millimetres and the sampled boundary of each piece when the run
    /// started, in geometry order.
    rings: Vec<(ObjectId, f64, PieceRings)>,
    /// The undo depth below which the document counts as undone: the depth after the last write
    /// of the run, less the step of the open gesture the write joined, because cancelling that
    /// gesture drops the step.
    undo_len: usize,
    /// Whether the pending edit has written this run, so `sync` has an edit to react to.
    written: bool,
    /// The revision of the document when the worker started. A different revision with no write
    /// in between means the document changed without the pending edit, as a cancelled gesture does.
    revision: u64,
    /// The grab last sent to the worker.
    grab: Option<Grab>,
    /// The choice the next worker of the run picks with: the solver the last stopped worker
    /// stepped with, so a run keeps its solver, and the processor's after a fallback.
    choice: SolverChoice,
    /// The reason a stopped worker of the run gave for its fallback. The worker that follows it
    /// is picked with the processor's solver and gives none.
    fallback: Option<Message>,
    /// Whether [`SimControl::take_fallback`] has given the reason of the run's fallback.
    fallback_told: bool,
    /// Keeps the process at full speed until the run is forgotten.
    _full_speed: FullSpeed,
}

impl Run {
    /// Stops the worker, when there is one, and returns its last snapshot. The next worker picks
    /// the solver that snapshot names, and a fallback reason in it stays with the run.
    fn stop_worker(&mut self) -> Option<Arc<Snapshot>> {
        let snapshot = self.worker.take()?.stop();
        self.choice = SolverChoice::Solver(snapshot.solver.clone());
        if let Some(reason) = &snapshot.fallback {
            self.fallback = Some(reason.clone());
        }
        Some(snapshot)
    }
}

/// The runs of every document, by handle.
#[derive(Default)]
struct State {
    /// The run of each document that has one.
    runs: HashMap<DocumentHandle, Run>,
    /// The mode every worker starts with. It is never written to a document.
    mode: SimMode,
    /// The solvers a run can step with.
    solvers: Arc<ClothSolverRegistry>,
    /// The solver asked for. It is never written to a document.
    choice: SolverChoice,
}

/// The cloth runs of a session's documents.
///
/// Clones share their runs, so the command registered by `SimMod`, the pending edit it installs
/// and the interface all see one set of runs.
///
/// # Examples
///
/// ```
/// use seamwright_sim::SimControl;
///
/// let control = SimControl::new();
/// let _shared = control.clone();
/// ```
#[derive(Clone, Default)]
pub struct SimControl {
    /// The runs, behind one lock. The worker thread never takes it; `write_run` holds it while it
    /// stops the worker.
    state: Arc<Mutex<State>>,
}

/// A worker on the cloth of `document`, with the solver `solvers` picks for `choice`, or `None`
/// when no piece has a cloth.
fn worker_for(
    document: &Document,
    geometry: &PatternGeometry,
    mode: SimMode,
    solvers: &ClothSolverRegistry,
    choice: &SolverChoice,
) -> Option<Worker> {
    seamwright_prof::scope!(crate::prof::SIM, "sim.start");
    let cloths = piece_cloths(document, geometry, &mut FlatMeshes::new());
    (!cloths.is_empty()).then(|| {
        let scene = sim_scene(document, geometry, &cloths);
        let vertices = scene.pieces.iter().map(|piece| piece.positions.len()).sum();
        let picked = solvers.pick(choice, mode, vertices);
        Worker::start(scene, mode.settings(), picked)
    })
}

/// The particle distance in millimetres and the sampled boundary of every piece of `geometry`.
fn rings_of(document: &Document, geometry: &PatternGeometry) -> Vec<(ObjectId, f64, PieceRings)> {
    geometry
        .pieces()
        .iter()
        .filter_map(|piece| {
            let particle_mm = particle_distance_of(document, piece.id)?;
            Some((piece.id, particle_mm, piece_rings(piece, particle_mm)))
        })
        .collect()
}

/// Whether `geometry` has the pieces of the run, each with its recorded particle distance and its
/// recorded boundary up to one rigid 2D motion (Kabsch 1976, through [`rigid_motion`]).
fn same_shape(
    rings: &[(ObjectId, f64, PieceRings)],
    document: &Document,
    geometry: &PatternGeometry,
) -> bool {
    rings.len() == geometry.pieces().len()
        && rings.iter().all(|(id, was_mm, was)| {
            geometry.piece(*id).is_some_and(|piece| {
                if particle_distance_of(document, *id) != Some(*was_mm) {
                    return false;
                }
                let is = piece_rings(piece, *was_mm);
                *was == is || rigid_motion(&flatten(was), &flatten(&is)).is_some()
            })
        })
}

/// The writes that bring the stored cloth, pins and seams of `document` to `last`: one per piece
/// whose positions differ from its current cloth, one per pin whose stored pull differs from the
/// pull it has reached, and one per seam whose stored flag or pulls differ from the run's. `document` is the one the run's scene is built from, so its pins resolve
/// in the order of `last.pin_pulls_n`.
fn writes_for(document: &Document, last: &Snapshot) -> Vec<Write> {
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let pulls = resolve_pins(document, &cloths, COTTON.thickness_m * 1000.0)
        .into_iter()
        .flatten()
        .zip(&last.pin_pulls_n)
        .filter(|((_, pin), pull_n)| pin.pull_n != **pull_n)
        .map(|((id, _), pull_n)| Write::Pull(id, *pull_n));
    let seams = last
        .seams
        .iter()
        .filter(|run| {
            document
                .object(run.seam)
                .and_then(|object| SeamView::read(object).ok())
                .is_some_and(|seam| seam.sewn != run.sewn || seam.pulls_n != run.pulls_n)
        })
        .map(|run| Write::Seam(run.clone()));
    last.pieces
        .iter()
        .filter_map(|(piece, positions)| {
            let cloth = cloths.iter().find(|cloth| cloth.piece == *piece)?;
            if cloth.positions == *positions {
                return None;
            }
            Some(match cloth.stored {
                Some(id) => Write::Positions(id, positions.clone()),
                None => Write::Insert(ClothView {
                    piece: *piece,
                    vertices: cloth.mesh.vertices.clone(),
                    triangles: cloth.mesh.triangles.clone(),
                    boundary: cloth.mesh.boundary,
                    positions: positions.clone(),
                    start: placement_of(document, *piece),
                }),
            })
        })
        .chain(pulls)
        .chain(seams)
        .collect()
}

/// Applies `writes` in `tx`.
fn apply(tx: &mut Transaction<'_>, writes: Vec<Write>) -> Result<(), EditError> {
    let kinds = ClothKinds::new();
    for write in writes {
        match write {
            Write::Positions(id, positions) => {
                let positions = positions.into_iter().map(Value::Point3).collect();
                tx.set(
                    id,
                    &ParamName::new("positions").expect("positions is a parameter name"),
                    Value::List(positions),
                )?;
            }
            Write::Insert(view) => {
                tx.insert(&kinds.cloth, view.values())?;
            }
            Write::Pull(id, pull_n) => {
                tx.set(
                    id,
                    &ParamName::new("pull").expect("pull is a parameter name"),
                    newtons(pull_n),
                )?;
            }
            Write::Seam(run) => {
                tx.set(
                    run.seam,
                    &ParamName::new("sewn").expect("sewn is a parameter name"),
                    Value::Bool(run.sewn),
                )?;
                tx.set(
                    run.seam,
                    &ParamName::new("pulls").expect("pulls is a parameter name"),
                    Value::List(run.pulls_n.into_iter().map(newtons).collect()),
                )?;
            }
        }
    }
    Ok(())
}

impl SimControl {
    /// An empty control: no document has a run.
    ///
    /// # Examples
    ///
    /// ```
    /// let _control = seamwright_sim::SimControl::new();
    /// ```
    pub fn new() -> SimControl {
        SimControl::default()
    }

    /// An empty control whose runs pick from `solvers`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolverRegistry, SimControl};
    ///
    /// let _control = SimControl::with_solvers(ClothSolverRegistry::builtin());
    /// ```
    pub fn with_solvers(solvers: ClothSolverRegistry) -> SimControl {
        let control = SimControl::new();
        control.lock().solvers = Arc::new(solvers);
        control
    }

    /// The solvers a run can step with; the built-in ones for a new control.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::SimControl;
    ///
    /// assert_eq!(SimControl::new().solvers().solvers().count(), 2);
    /// ```
    pub fn solvers(&self) -> Arc<ClothSolverRegistry> {
        self.lock().solvers.clone()
    }

    /// The solver asked for; Automatic for a new control.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{SimControl, SolverChoice};
    ///
    /// assert_eq!(SimControl::new().solver_choice(), SolverChoice::Automatic);
    /// ```
    pub fn solver_choice(&self) -> SolverChoice {
        self.lock().choice.clone()
    }

    /// Sets the solver asked for. It applies to later runs; a running worker keeps its solver.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::QualifiedName;
    /// use seamwright_sim::{SOLVER_PROCESSOR, SimControl, SolverChoice};
    ///
    /// let control = SimControl::new();
    /// let processor = SolverChoice::Solver(QualifiedName::parse(SOLVER_PROCESSOR).unwrap());
    /// control.set_solver_choice(processor.clone());
    /// assert_eq!(control.solver_choice(), processor);
    /// ```
    pub fn set_solver_choice(&self, choice: SolverChoice) {
        self.lock().choice = choice;
    }

    /// Locks the runs.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("the simulation control lock is not poisoned")
    }

    /// The mode new runs start in and running ones step with; Normal for a new control.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{SimControl, SimMode};
    ///
    /// assert_eq!(SimControl::new().mode(), SimMode::Normal);
    /// ```
    pub fn mode(&self) -> SimMode {
        self.lock().mode
    }

    /// Sets the mode. Every running worker applies its settings from its next step; later runs
    /// start with them.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{SimControl, SimMode};
    ///
    /// let control = SimControl::new();
    /// control.set_mode(SimMode::Fitting);
    /// assert_eq!(control.mode(), SimMode::Fitting);
    /// ```
    pub fn set_mode(&self, mode: SimMode) {
        let mut state = self.lock();
        state.mode = mode;
        for run in state.runs.values() {
            if let Some(worker) = &run.worker {
                worker.set_settings(mode.settings());
            }
        }
    }

    /// Whether a worker is stepping the cloth of `document`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_sim::SimControl;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(!SimControl::new().is_running(handle));
    /// ```
    pub fn is_running(&self, document: DocumentHandle) -> bool {
        self.lock()
            .runs
            .get(&document)
            .is_some_and(|run| run.worker.is_some())
    }

    /// The latest snapshot of the run of `document`, or `None` while no worker steps it.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_sim::SimControl;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(SimControl::new().snapshot(handle).is_none());
    /// ```
    pub fn snapshot(&self, document: DocumentHandle) -> Option<Arc<Snapshot>> {
        seamwright_prof::scope!(crate::prof::SIM, "sim.read_snapshot");
        self.lock()
            .runs
            .get(&document)
            .and_then(|run| run.worker.as_ref())
            .map(Worker::snapshot)
    }

    /// The reason the run of `document` stepped with the processor's method and not the chosen
    /// solver's, given once per run, also when an edit has stopped the worker that fell back;
    /// `None` with no fallback, with no run of the document, and after it was given.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_sim::SimControl;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(SimControl::new().take_fallback(handle).is_none());
    /// ```
    pub fn take_fallback(&self, document: DocumentHandle) -> Option<Message> {
        let mut state = self.lock();
        let run = state.runs.get_mut(&document)?;
        if run.fallback_told {
            return None;
        }
        let reason = run
            .fallback
            .clone()
            .or_else(|| run.worker.as_ref()?.snapshot().fallback.clone())?;
        run.fallback_told = true;
        Some(reason)
    }

    /// Sets or clears the grab of the run of `document`. A grab equal to the one last sent, and a
    /// call while no worker steps the document, change nothing: the worker treats every call as a
    /// new input and would take a step for it.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_sim::SimControl;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// SimControl::new().set_grab(handle, None);
    /// ```
    pub fn set_grab(&self, document: DocumentHandle, grab: Option<Grab>) {
        let mut state = self.lock();
        if let Some(run) = state.runs.get_mut(&document)
            && run.grab != grab
            && let Some(worker) = &run.worker
        {
            worker.set_grab(grab);
            run.grab = grab;
        }
    }

    /// Reacts to the edits since the last call; the interface calls it once per frame.
    ///
    /// A run is forgotten, and its worker stopped, when its document is closed or no longer has
    /// the pending edit. For a document whose pending edit wrote the run, or whose revision moved
    /// since the worker started (a cancelled gesture):
    ///
    /// 1. An undo depth below the recorded one is an undo: the pending edit is removed and the run
    ///    forgotten.
    /// 2. When every piece has the particle distance it had and the boundary it had, up to one rigid
    ///    2D motion, a new worker starts from the cloth the edit left.
    /// 3. Otherwise a 2D edit changed a flat shape: with `resume_after_2d_edit` a new worker starts
    ///    from the cloth the edit left, and without it the pending edit is removed and the run
    ///    forgotten. A document left with no piece never resumes.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_sim::SimControl;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// SimControl::new().sync(&mut session, false);
    /// ```
    pub fn sync(&self, session: &mut Session, resume_after_2d_edit: bool) {
        let mut state = self.lock();
        let mode = state.mode;
        let solvers = state.solvers.clone();
        state.runs.retain(|handle, _| {
            session
                .document(*handle)
                .is_some_and(|open| open.has_pending_edit())
        });
        let written: Vec<DocumentHandle> = state
            .runs
            .iter()
            .filter(|(handle, run)| {
                run.written
                    || session
                        .document(**handle)
                        .is_some_and(|open| open.editor().document().revision() != run.revision)
            })
            .map(|(handle, _)| *handle)
            .collect();
        for handle in written {
            let Some(open) = session.document(handle) else {
                continue;
            };
            let editor = open.editor();
            let run = state
                .runs
                .get_mut(&handle)
                .expect("a handle read from the runs names a run");
            // A document that changed without the pending edit leaves the worker running.
            run.stop_worker();
            let restarted = if editor.history().undo_len() < run.undo_len {
                None
            } else {
                let geometry = PatternGeometry::build(editor.document());
                if resume_after_2d_edit || same_shape(&run.rings, editor.document(), &geometry) {
                    worker_for(editor.document(), &geometry, mode, &solvers, &run.choice)
                        .map(|worker| (worker, rings_of(editor.document(), &geometry)))
                } else {
                    None
                }
            };
            if let Some((worker, rings)) = restarted {
                run.worker = Some(worker);
                run.rings = rings;
                run.written = false;
                run.revision = editor.document().revision();
                run.grab = None;
            } else {
                state.runs.remove(&handle);
                session.set_pending_edit(handle, None);
            }
        }
    }

    /// The pending edit of the run of `document`: stops the worker and writes the cloth it
    /// reached, when that differs from the document's, as one undo step labelled `sim.simulate`.
    /// The step joins the open gesture when it is the caller's, so the steps of a drag stay one
    /// undo step. It records the undo depth a later undo falls below. With no worker it writes
    /// nothing, and it writes nothing when the document changed since the worker started without
    /// this edit running.
    fn write_run(
        &self,
        document: DocumentHandle,
        editor: &mut Editor,
        gesture: GestureId,
    ) -> Result<(), EditError> {
        let mut state = self.lock();
        let Some(run) = state.runs.get_mut(&document) else {
            return Ok(());
        };
        let joins = editor.open_gesture() == Some(gesture);
        if let Some(snapshot) = run.stop_worker() {
            // A different revision means the document changed without this edit, as a cancelled
            // gesture does; the worker's positions belong to the earlier document.
            let writes = if editor.document().revision() == run.revision {
                writes_for(editor.document(), &snapshot)
            } else {
                Vec::new()
            };
            if !writes.is_empty() {
                let label = Message::new(qn(CMD_SIMULATE));
                let written_under = if joins { gesture } else { GestureId::fresh() };
                editor.edit(&label, Some(written_under), |tx| apply(tx, writes))?;
            }
        }
        run.written = true;
        let depth = editor.history().undo_len();
        run.undo_len = if joins {
            depth.saturating_sub(1)
        } else {
            depth
        };
        Ok(())
    }

    /// Runs `sim.simulate` in `context`: turns the run of the active document off when it has a
    /// pending edit, and on otherwise.
    fn toggle(&self, context: &mut CommandContext<'_>) -> Result<(), CommandError> {
        let session = context.session();
        let handle = session.active().ok_or(CommandError::NoActiveDocument)?;
        let open = session
            .active_document()
            .ok_or(CommandError::NoActiveDocument)?;
        if open.has_pending_edit() {
            context.write_pending_edit()?;
            context.set_pending_edit(None);
            self.lock().runs.remove(&handle);
            return Ok(());
        }
        let editor = open.editor();
        let geometry = PatternGeometry::build(editor.document());
        let (mode, solvers, choice) = {
            let state = self.lock();
            (state.mode, state.solvers.clone(), state.choice.clone())
        };
        let Some(worker) = worker_for(editor.document(), &geometry, mode, &solvers, &choice) else {
            return Ok(());
        };
        let run = Run {
            worker: Some(worker),
            rings: rings_of(editor.document(), &geometry),
            undo_len: editor.history().undo_len(),
            written: false,
            revision: editor.document().revision(),
            grab: None,
            choice,
            fallback: None,
            fallback_told: false,
            _full_speed: FullSpeed::hold(),
        };
        self.lock().runs.insert(handle, run);
        let control = self.clone();
        context.set_pending_edit(Some(Arc::new(move |editor, gesture| {
            control.write_run(handle, editor, gesture)
        })));
        Ok(())
    }
}

/// Whether the active document has a pending edit.
fn is_simulating(session: &Session) -> bool {
    session
        .active_document()
        .is_some_and(|open| open.has_pending_edit())
}

/// The definition of `sim.simulate`: a toggle, enabled while a run is on or the document has a
/// piece, with the default shortcut Space in every panel.
pub(crate) fn simulate_def(control: &SimControl) -> CommandDef {
    let control = control.clone();
    CommandDef::new(
        command_id(CMD_SIMULATE),
        "Simulate",
        move |context, _params| control.toggle(context),
    )
    .with_enabled_because(
        |session| is_simulating(session) || has_piece(session),
        qn(MSG_NO_PIECE),
    )
    .with_shortcut(KeyChord::parse("Space").unwrap())
    .with_checked(CheckKind::Toggle, is_simulating)
}
