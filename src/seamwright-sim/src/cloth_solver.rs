// SPDX-License-Identifier: GPL-3.0-only
//! The cloth solvers a run can step with: the interface every solver shares, the registry that
//! built-in solvers and mods add to, and the pick of one solver for a run.
//!
//! A solver is a whole one (step, positions, settled, grab, settings), so an added solver may use
//! any method. Every registry holds the processor's [`Solver`], which runs on every machine.

use std::sync::{Arc, OnceLock};

use glam::DVec3;
use seamwright_cmd::RegistryError;
use seamwright_doc::{Message, QualifiedName};

use crate::cloth_contact::card::CardContact;
use crate::linear::card::{CardCg, CardRun, GraphicsCard};
use crate::{Grab, SeamRun, SimMode, SimScene, Solver, SolverSettings, StepReport};

#[cfg(test)]
mod tests;

/// The id of the solver that runs on the processor.
pub const SOLVER_PROCESSOR: &str = "sim.processor";

/// The id of the solver whose linear solves run on the graphics card.
pub const SOLVER_GRAPHICS_CARD: &str = "sim.graphics_card";

/// A running cloth solver.
///
/// # Examples
///
/// ```
/// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
///
/// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
/// let solver: Box<dyn ClothSolver> = Box::new(Solver::new(scene));
/// assert!(solver.positions_mm().is_empty());
/// ```
pub trait ClothSolver: Send {
    /// Advances the run by one step.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// fn drive(solver: &mut dyn ClothSolver) -> usize {
    ///     solver.step().newton_iterations
    /// }
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// drive(&mut Solver::new(scene));
    /// ```
    fn step(&mut self) -> StepReport;

    /// The world position of every vertex, millimetres, one list per piece in scene order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(ClothSolver::positions_mm(&Solver::new(scene)).is_empty());
    /// ```
    fn positions_mm(&self) -> Vec<Vec<DVec3>>;

    /// Whether the cloth has come to rest.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(!ClothSolver::is_settled(&Solver::new(scene)));
    /// ```
    fn is_settled(&self) -> bool;

    /// The time the run has covered, seconds.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert_eq!(ClothSolver::time_s(&Solver::new(scene)), 0.0);
    /// ```
    fn time_s(&self) -> f64;

    /// The side of its target each pin holds from, as `pin_places` reads it, in scene pin order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(ClothSolver::pin_sides(&Solver::new(scene)).is_empty());
    /// ```
    fn pin_sides(&self) -> Vec<f64>;

    /// Each pin's pull, newtons, in scene pin order, as `pin_sides`: its strength times how far its
    /// gap is longer than the rest length it is closing with, or before the first step the pull the
    /// pin was given.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(ClothSolver::pin_pulls_n(&Solver::new(scene)).is_empty());
    /// ```
    fn pin_pulls_n(&self) -> Vec<f64>;

    /// What the run knows of each seam, in scene order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(ClothSolver::seam_runs(&Solver::new(scene)).is_empty());
    /// ```
    fn seam_runs(&self) -> Vec<SeamRun>;

    /// Sets or clears the grabbed vertex and its target.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// ClothSolver::set_grab(&mut Solver::new(scene), None);
    /// ```
    fn set_grab(&mut self, grab: Option<Grab>);

    /// Sets the settings of the steps from the next one on.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver, SolverSettings};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// ClothSolver::set_settings(&mut Solver::new(scene), SolverSettings::FITTING);
    /// ```
    fn set_settings(&mut self, settings: SolverSettings);

    /// Why the solver went on with the processor's method, once it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolver, COTTON, SimScene, Solver};
    ///
    /// let scene = SimScene { pieces: Vec::new(), solids: Vec::new(), fabric: COTTON, seams: Vec::new() };
    /// assert!(ClothSolver::fallback(&Solver::new(scene)).is_none());
    /// ```
    fn fallback(&self) -> Option<Message> {
        None
    }
}

impl ClothSolver for Solver {
    fn step(&mut self) -> StepReport {
        Solver::step(self)
    }

    fn positions_mm(&self) -> Vec<Vec<DVec3>> {
        Solver::positions_mm(self)
    }

    fn is_settled(&self) -> bool {
        Solver::is_settled(self)
    }

    fn time_s(&self) -> f64 {
        Solver::time_s(self)
    }

    fn pin_sides(&self) -> Vec<f64> {
        Solver::pin_sides(self)
    }

    fn pin_pulls_n(&self) -> Vec<f64> {
        Solver::pin_pulls_n(self)
    }

    fn seam_runs(&self) -> Vec<SeamRun> {
        Solver::seam_runs(self)
    }

    fn set_grab(&mut self, grab: Option<Grab>) {
        Solver::set_grab(self, grab);
    }

    fn set_settings(&mut self, settings: SolverSettings) {
        Solver::set_settings(self, settings);
    }

    fn fallback(&self) -> Option<Message> {
        self.linear_fallback()
    }
}

/// What a solver's machine test says of this machine.
#[derive(Clone, Debug, PartialEq)]
pub enum MachineTest {
    /// The solver runs here and Automatic may take it.
    Suited,
    /// The solver runs here when it is chosen; Automatic does not take it.
    Usable,
    /// The solver cannot run here, with the reason.
    Unusable(Message),
}

/// One solver as it is registered.
pub struct ClothSolverDef {
    /// The id a [`SolverChoice`] names.
    pub id: QualifiedName,
    /// The name shown for the solver.
    pub label: String,
    /// Tests this machine; a registry calls it at most once.
    pub test: Arc<dyn Fn() -> MachineTest + Send + Sync>,
    /// The fewest cloth vertices of a scene from which Automatic prefers the solver in a mode;
    /// `None` when Automatic never takes it in that mode.
    pub prefer_from: fn(SimMode) -> Option<usize>,
    /// Starts the solver on a scene.
    pub start: Arc<dyn Fn(SimScene, SolverSettings) -> Box<dyn ClothSolver> + Send + Sync>,
}

/// Which solver a run is asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SolverChoice {
    /// The registry picks by the scene's size, the mode and the machine.
    #[default]
    Automatic,
    /// The solver with this id.
    Solver(QualifiedName),
}

/// The solver picked for one run.
pub struct PickedSolver {
    /// The solver to start.
    pub def: Arc<ClothSolverDef>,
    /// Why this is the processor's solver and not the chosen one, when the chosen one cannot run.
    pub fallback: Option<Message>,
}

/// The fewest cloth vertices of a scene from which Automatic takes the graphics card, in every
/// mode. The crossing of a scene is the size at which whole steps on a fast discrete card (Vulkan)
/// take as long as the processor's, computed from readings at sizes around it. The value is the
/// largest crossing of two scenes (a square draped over a cube and a stack of five squares) rounded
/// up to a multiple of 500 vertices: the square's, 1,653 in Normal, about 1,780 in Fitting and
/// about 1,790 in Animation. The stack crosses at 722 in Fitting and 773 in Animation; in Normal
/// the card was faster at every size read, the smallest being 715.
const CARD_PREFER_FROM: usize = 2000;

/// One registered solver.
struct Entry {
    /// The definition as registered.
    def: Arc<ClothSolverDef>,
    /// The result of the machine test, once it has run.
    tested: OnceLock<MachineTest>,
}

impl Entry {
    /// The result of the machine test, which this runs on the first call.
    fn tested(&self) -> &MachineTest {
        self.tested.get_or_init(|| (self.def.test)())
    }
}

/// The registered cloth solvers.
///
/// # Examples
///
/// ```
/// use seamwright_sim::{ClothSolverRegistry, SOLVER_PROCESSOR};
///
/// let registry = ClothSolverRegistry::default();
/// let first = registry.solvers().next().unwrap();
/// assert_eq!(first.id.to_string(), SOLVER_PROCESSOR);
/// ```
pub struct ClothSolverRegistry {
    /// The solvers in the order added; the first is the processor's, which every pick can fall
    /// back on.
    entries: Vec<Entry>,
    /// The card of the built-in graphics card solver.
    card: Arc<GraphicsCard>,
}

impl Default for ClothSolverRegistry {
    fn default() -> ClothSolverRegistry {
        ClothSolverRegistry::builtin()
    }
}

impl ClothSolverRegistry {
    /// The registry of the built-in solvers.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::ClothSolverRegistry;
    ///
    /// assert_eq!(ClothSolverRegistry::builtin().solvers().count(), 2);
    /// ```
    pub fn builtin() -> ClothSolverRegistry {
        // One card, so every run shares its device.
        let card = Arc::new(GraphicsCard::new());
        let mut registry = ClothSolverRegistry {
            entries: Vec::new(),
            card: Arc::clone(&card),
        };
        registry
            .register(ClothSolverDef {
                id: QualifiedName::parse(SOLVER_PROCESSOR)
                    .expect("the processor solver's id is a qualified name"),
                label: "Processor".to_owned(),
                test: Arc::new(|| MachineTest::Suited),
                prefer_from: |_| Some(0),
                start: Arc::new(|scene, settings| Box::new(Solver::with_settings(scene, settings))),
            })
            .expect("an empty registry takes every id");
        let tested = Arc::clone(&card);
        registry
            .register(ClothSolverDef {
                id: QualifiedName::parse(SOLVER_GRAPHICS_CARD)
                    .expect("the graphics card solver's id is a qualified name"),
                label: "Graphics card".to_owned(),
                test: Arc::new(move || tested.machine_test()),
                prefer_from: |_| Some(CARD_PREFER_FROM),
                start: Arc::new(move |scene, settings| {
                    let run = Arc::new(CardRun::new(Arc::clone(&card)));
                    let linear = Box::new(CardCg::new(Arc::clone(&run)));
                    let geometry = Box::new(CardContact::new(run));
                    Box::new(Solver::with_parts(scene, settings, linear, geometry))
                }),
            })
            .expect("the built-in ids differ");
        registry
    }

    /// Gives the graphics card solver the adapters it may solve on: the first discrete one in
    /// the order given, else the first other hardware one, never one of the GL backend. Until
    /// adapters are offered it cannot run. The first offer is kept, and so is the result of a
    /// machine test, so offer before the first pick or test of the card.
    ///
    /// The registry creates no `wgpu::Instance`; the program that owns one enumerates the
    /// adapters.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::ClothSolverRegistry;
    ///
    /// ClothSolverRegistry::builtin().offer_adapters(&[]);
    /// ```
    pub fn offer_adapters(&self, adapters: &[wgpu::Adapter]) {
        self.card.offer(adapters);
    }

    /// Adds a solver. An id already registered is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_doc::QualifiedName;
    /// use seamwright_sim::{ClothSolverDef, ClothSolverRegistry, MachineTest, Solver};
    ///
    /// let mut registry = ClothSolverRegistry::builtin();
    /// let added = ClothSolverDef {
    ///     id: QualifiedName::parse("geo.solver").unwrap(),
    ///     label: "Added".to_owned(),
    ///     test: Arc::new(|| MachineTest::Usable),
    ///     prefer_from: |_| None,
    ///     start: Arc::new(|scene, settings| Box::new(Solver::with_settings(scene, settings))),
    /// };
    /// registry.register(added).unwrap();
    /// assert_eq!(registry.solvers().count(), 3);
    /// ```
    pub fn register(&mut self, def: ClothSolverDef) -> Result<(), RegistryError> {
        if self.entry(&def.id).is_some() {
            return Err(RegistryError::Duplicate {
                what: "cloth solver",
                id: def.id.to_string(),
            });
        }
        self.entries.push(Entry {
            def: Arc::new(def),
            tested: OnceLock::new(),
        });
        Ok(())
    }

    /// The entry with the id `id`.
    fn entry(&self, id: &QualifiedName) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.def.id == *id)
    }

    /// The registered solvers in the order added.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::ClothSolverRegistry;
    ///
    /// let registry = ClothSolverRegistry::builtin();
    /// let labels: Vec<&str> = registry.solvers().map(|def| def.label.as_str()).collect();
    /// assert_eq!(labels, ["Processor", "Graphics card"]);
    /// ```
    pub fn solvers(&self) -> impl Iterator<Item = &ClothSolverDef> {
        self.entries.iter().map(|entry| &*entry.def)
    }

    /// The machine test result of the solver `id`, running the test on the first call; `None` for
    /// an id no solver has.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::QualifiedName;
    /// use seamwright_sim::{ClothSolverRegistry, MachineTest, SOLVER_PROCESSOR};
    ///
    /// let registry = ClothSolverRegistry::builtin();
    /// let id = QualifiedName::parse(SOLVER_PROCESSOR).unwrap();
    /// assert_eq!(registry.test(&id), Some(&MachineTest::Suited));
    /// ```
    pub fn test(&self, id: &QualifiedName) -> Option<&MachineTest> {
        self.entry(id).map(Entry::tested)
    }

    /// The solver for a run of a scene of `vertices` cloth vertices in `mode`.
    ///
    /// Automatic, and a chosen id no solver has, take the suited solver with the largest
    /// preferred size that the scene reaches; only solvers the scene reaches are tested. A chosen
    /// solver is taken unless it cannot run here, which gives the processor's solver and the
    /// reason.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{ClothSolverRegistry, SimMode, SOLVER_PROCESSOR, SolverChoice};
    ///
    /// let registry = ClothSolverRegistry::builtin();
    /// let picked = registry.pick(&SolverChoice::Automatic, SimMode::Normal, 100);
    /// assert_eq!(picked.def.id.to_string(), SOLVER_PROCESSOR);
    /// assert!(picked.fallback.is_none());
    /// ```
    pub fn pick(&self, choice: &SolverChoice, mode: SimMode, vertices: usize) -> PickedSolver {
        let processor = &self.entries[0];
        let chosen = match choice {
            SolverChoice::Automatic => None,
            SolverChoice::Solver(id) => self.entry(id),
        };
        let (entry, fallback) = match chosen {
            Some(entry) => match entry.tested() {
                MachineTest::Unusable(reason) => (processor, Some(reason.clone())),
                MachineTest::Suited | MachineTest::Usable => (entry, None),
            },
            None => {
                let mut reached: Vec<(usize, &Entry)> = self
                    .entries
                    .iter()
                    .filter_map(|entry| Some(((entry.def.prefer_from)(mode)?, entry)))
                    .filter(|(from, _)| *from <= vertices)
                    .collect();
                reached.sort_by_key(|(from, _)| std::cmp::Reverse(*from));
                let suited = reached
                    .into_iter()
                    .map(|(_, entry)| entry)
                    .find(|entry| *entry.tested() == MachineTest::Suited);
                (suited.unwrap_or(processor), None)
            }
        };
        PickedSolver {
            def: entry.def.clone(),
            fallback,
        }
    }
}
