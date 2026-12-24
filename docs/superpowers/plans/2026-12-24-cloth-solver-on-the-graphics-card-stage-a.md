# Cloth Solver on the Graphics Card, Stage A Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development, with the dispatching-sdd-agents skill, to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section and the "Shared interfaces" entries the task names, because an implementer sees only its brief.

Execution method: parallel

**Goal:** The solver's linear solve can run on the graphics card, cloth solvers sit in a registry, and the user chooses the solver in Preferences, with the processor as reference and fallback.

**Architecture:** The Newton loop asks one interface for each linear solve. The processor's conjugate gradient and the card's are its two implementations. The card runs a 32-bit block Jacobi conjugate gradient; the processor takes the true 64-bit residual between card solves. A registry in the simulation crate holds whole cloth solvers behind one interface. The worker steps whichever solver the run control picked when the run started.

**Tech Stack:** Rust, wgpu 30 (already in the workspace; becomes a direct dependency of `seamwright-sim`), WGSL, glam, egui, `seamwright_prof` scope timers.

**Spec:** docs/superpowers/specs/2026-12-24-cloth-solver-on-the-graphics-card-design.md

The owner's words are in `temp/gpu-solver/users-words.md`. The throwaway code that proved the kernels is `.superpowers/sdd/2026-12-19-cloth-on-cloth-contact/gpu-spike.diff`, with its numbers in `gpu-spike-reading.md`, `f32-reading.md` and `part2-cpu-reading.md` beside it. All are git-ignored and read-only.

## Plan decisions

The design leaves these open. Each is decided here because two lanes need the same answer or a task cannot be written without it.

1. **The registry lives in `seamwright-sim`** (`cloth_solver.rs`), not in `seamwright-cmd`. The command crate sits below the simulation crate and cannot name a scene or a solver. The interface crate's own registry for interface mods is the precedent. A mod adds a solver through `ShellConfig::with_cloth_solver`.
2. **Two kinds of card trouble.** A solve that diverges, meets its cap or does not fit the card's buffers is done again by the processor in that Newton iteration, and the next solve goes to the card again. A card that cannot be opened, or is lost, leaves the rest of the run on the processor. Only the second is a fallback the user is told about.
3. **The fallback happens inside the step.** Only the linear solve is on the card, so the step that meets the failure is finished by the processor and no step is lost.
4. **A run keeps its solver.** An edit during a run restarts the worker. The restarted worker uses the solver the run was using, so an edit does not switch solvers or repeat a fallback message.
5. **The device is opened by the first solve, on the worker thread,** and shared by later runs, because the first pipeline creation took 160 to 390 ms. The test for an adapter runs once per process, started on a background thread when the window opens, so it does not hold up a frame.
6. **The adapter** is the one wgpu gives for high performance on its primary backends. A software adapter counts as no graphics card. Automatic takes only a discrete one.
7. **The residual is scaled to length 1 before it goes to the card** and the answer is scaled back. The solve is linear, so this changes nothing but keeps small residuals inside the 32-bit range.
8. **Reasons are `seamwright_doc::Message` values,** like every other text a crate below the interface gives the user.
9. **Until Task 10 has measured, the card has no Automatic size,** so Automatic picks the processor. The iteration limits start at the values the spike ran with (20,000 iterations, 40 inner solves).

## Shared interfaces

Names and types here are fixed. A lane that needs a change stops and reports it.

```rust
// src/seamwright-sim/src/solver/linear_solve.rs (Task 1)
pub(crate) struct SolveRequest<'a> {
    pub(crate) matrix: &'a BlockMatrix,
    pub(crate) rhs: &'a [DVec3],            // newtons
    pub(crate) bodies: &'a [Range<usize>],  // the vertices of each piece
    pub(crate) tolerance: f64,              // residual norm over right-hand-side norm
    pub(crate) max_iterations: usize,       // the processor's limit
    // Task 8 adds: pub(crate) cloth_pins: bool
}
pub(crate) trait LinearSolver: Send {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport;
}
pub(crate) struct ProcessorCg;
// src/seamwright-sim/src/solver/mod.rs (Task 1)
impl Solver {
    pub(crate) fn with_linear(scene: SimScene, settings: SolverSettings, linear: Box<dyn LinearSolver>) -> Solver;
}

// src/seamwright-sim/src/linear/card/device.rs (Task 2)
pub(crate) struct CardDevice { /* device, queue, pipelines, layout, failure */ }
pub(crate) struct CardSystem { /* buffers of one row structure */ }
pub(crate) enum CardError { TooLarge, Failed(String) }
pub(crate) enum InnerEnd { Met, Broke, Cap }
pub(crate) struct InnerSolve { pub(crate) end: InnerEnd, pub(crate) iterations: u32, pub(crate) x: Vec<f32> }
impl CardDevice {
    pub(crate) fn open(adapter: &wgpu::Adapter) -> Result<CardDevice, String>;
    pub(crate) fn system(&self, starts: &[u32], columns: &[u32]) -> Result<CardSystem, CardError>;
    pub(crate) fn send_matrix(&self, system: &CardSystem, values: &[f32]) -> Result<(), CardError>;
    pub(crate) fn solve(&self, system: &CardSystem, residual: &[f32], reduction: f32, max_iterations: u32) -> Result<InnerSolve, CardError>;
}

// src/seamwright-sim/src/cloth_solver.rs (Task 3), all exported from lib.rs
pub const SOLVER_PROCESSOR: &str = "sim.processor";
pub trait ClothSolver: Send {
    fn step(&mut self) -> StepReport;
    fn positions_mm(&self) -> Vec<Vec<DVec3>>;
    fn is_settled(&self) -> bool;
    fn time_s(&self) -> f64;
    fn pin_sides(&self) -> Vec<f64>;
    fn set_grab(&mut self, grab: Option<Grab>);
    fn set_settings(&mut self, settings: SolverSettings);
    /// Why the solver went on with the processor's method, once it has.
    fn fallback(&self) -> Option<Message> { None }
}
#[derive(Clone, Debug, PartialEq)]
pub enum MachineTest { Suited, Usable, Unusable(Message) }  // Automatic takes only a Suited one
pub struct ClothSolverDef {
    pub id: QualifiedName,
    pub label: String,
    pub test: Arc<dyn Fn() -> MachineTest + Send + Sync>,
    pub prefer_from: fn(SimMode) -> Option<usize>,          // vertices; None: never by Automatic
    pub start: Arc<dyn Fn(SimScene, SolverSettings) -> Box<dyn ClothSolver> + Send + Sync>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SolverChoice { #[default] Automatic, Solver(QualifiedName) }
pub struct PickedSolver { pub def: Arc<ClothSolverDef>, pub fallback: Option<Message> }
pub struct ClothSolverRegistry { /* entries in the order added, each with its kept test result */ }
impl ClothSolverRegistry {
    pub fn builtin() -> ClothSolverRegistry;
    pub fn register(&mut self, def: ClothSolverDef) -> Result<(), RegistryError>;
    pub fn solvers(&self) -> impl Iterator<Item = &ClothSolverDef>;
    pub fn test(&self, id: &QualifiedName) -> Option<&MachineTest>;
    pub fn probe_all(&self);
    pub fn pick(&self, choice: &SolverChoice, mode: SimMode, vertices: usize) -> PickedSolver;
}
// src/seamwright-sim/src/control.rs (Task 3)
impl SimControl {
    pub fn with_solvers(solvers: ClothSolverRegistry) -> SimControl;
    pub fn solvers(&self) -> Arc<ClothSolverRegistry>;
    pub fn solver_choice(&self) -> SolverChoice;
    pub fn set_solver_choice(&self, choice: SolverChoice);
}

// src/seamwright-sim/src/worker.rs and control.rs (Task 4)
pub struct Snapshot { /* the fields it has, and: */ pub solver: QualifiedName, pub fallback: Option<Message> }
impl Worker { pub fn start(scene: SimScene, settings: SolverSettings, picked: PickedSolver) -> Worker; }
impl SimControl { pub fn take_fallback(&self, document: DocumentHandle) -> Option<Message>; }

// src/seamwright-sim/src/linear/card/mod.rs (Task 5)
pub(crate) struct GraphicsCard { /* the opened device, shared by runs */ }
impl GraphicsCard { pub(crate) fn new() -> GraphicsCard; }     // Task 8, its first caller
pub(crate) struct CardCg { /* the card, the kept rows, the processor's solver, the failure */ }
impl CardCg { pub(crate) fn new(card: Arc<GraphicsCard>) -> CardCg; }  // implements LinearSolver
```

## Lanes

At most four builders run at once; this plan needs at most three.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| 1 Solve interface | sim `solver/mod.rs`, `solver/linear_solve.rs`, `solver/tests/{mod,linear_solve}.rs` | none | none | solve | phase end | no |
| 2 Card kernels | sim `Cargo.toml`, `linear.rs`, `linear/card/`; `Cargo.lock` | none | none | solve | phase end | yes |
| 3 Registry | sim `cloth_solver.rs`, `cloth_solver/tests.rs`, `control.rs`, `control/tests.rs`, `lib.rs` | none | none | registry | phase end | yes |
| 4 Worker | sim `worker.rs`, `worker/tests.rs`, `control.rs`, `control/tests.rs`; ui `view3d/tests/cloth.rs` | none | 3 | registry | phase end | yes |
| 5 Refined card solve | sim `linear.rs`, `linear/card/`, `solver/tests/{mod,card}.rs` | none | 1, 2 | solve | phase end | yes |
| 6 Preference | ui `prefs.rs`, `prefs/`, `prefs_window.rs`, `prefs_window/tests.rs`, `app.rs`, `strings.rs`, `strings/` | none | 3 | window | phase end | no |
| 7 Status bar | ui `status.rs`, `app.rs`, `app/tests/{mod,cloth_solver}.rs` | none | 4, 6 | window | phase end | yes |
| 8 Card in the registry | sim `linear.rs`, `linear/card/`, `cloth_solver.rs`, `cloth_solver/tests.rs`, `solver/{mod,linear_solve}.rs`, `solver/tests/card.rs`, `sim_mod/mod.rs`, `lib.rs`; ui `strings/en.json` | graphics card (one short run) | 3, 5, 6 | solve | phase end | yes |
| 9 Through the window | ui `app/tests/cloth_solver.rs` | graphics card (one short run) | 7, 8 | window | phase end | no |
| 10 Measurement | `debug/dumps/` only; no commit | graphics card, heavy-compute token | 8 | none | none | no |
| 11 Measured numbers | sim `linear/card/`, `cloth_solver.rs`, `cloth_solver/tests.rs`, `solver/tests/card.rs` | graphics card | 10 | solve | phase end | no |
| 12 Documents and skills | `docs/`, `.claude/skills/` | none | 9, 11 | documents | phase end | no |

Order: 1, 2 and 3 together; then 4, 5 and 6; then 7 and 8; then 9 and 10; then 11; then 12. A task starts as soon as the tasks it waits on have landed.

**One-at-a-time resources.** The graphics card, for the runs named above. The heavy-compute token this machine's sessions share, for Task 10 and for the full gate; the calling session takes it before it dispatches Task 10 and before it runs the gate, and gives it back after. A builder's own crate tests need neither.

| Stop | Where | Kind |
|---|---|---|
| A gate flags content that can only pass by changing a check or an allowlist | any task | stops this lane |
| A kernel needs more than wgpu's default device limits | Task 2 | stops this lane |
| A measured result has no value by Task 10's rules: the card is slower at every size of a scene in a mode, a stiff pin fails at every tolerance, or the drape differs by more than the processor's own spread | Task 10 | stops this lane; the calling session decides with the numbers |

After Task 8 the calling session runs the program once in a real window with the card chosen, so that the window's device and the solver's are open together, and shows the owner a picture. This holds up no lane.

**Agents.** `seamwright-coder` builds every task except Task 10, which goes to `sdd-implementer`. `seamwright-spec-reviewer` and `seamwright-code-reviewer` review each group together at the phase end. No model or effort is passed.

## Global Constraints

Every task's requirements include this section.

- **Scope.** No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested. If the design contradicts the code, stop that part and report it with a proposed change.
- **Skills first.** Before reading code, load `seamwright-codebase-core`, then `seamwright-codebase-sim` for work in the simulation crate or `seamwright-codebase-ui` for work in the interface crate, and `seamwright-codebase-prof` when adding a scope or taking a profile. They hold the seams, invariants and gate pitfalls.
- **Cargo** runs as `node scripts/limited-cargo.mjs cargo <args>` from the repository root, because it leaves the machine usable. A new worktree first needs `pnpm install --frozen-lockfile --ignore-scripts`, or the commit hook fails.
- **Shell.** In a Bash command do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc; a hook blocks them. Use the Grep, Read and Edit tools.
- **Tests** cover the task's own subject, one test per situation. Bodies live in sibling files (`<stem>/tests.rs`). A test that a real-time limit of 10 seconds or less can fail starts with `timed_`; a wait that is only set-up gets 60 seconds and no prefix. Each task runs only the tests it names; the full gate runs once, at the end.
- **Card tests** ask wgpu for a hardware adapter, then for its software adapter. With neither, the test fails with `no GPU adapter; on Linux install the Mesa software Vulkan driver`, as the render crate's tests do. No card test returns early or is ignored. A pass on a software adapter shows the kernels are right, not that a card works; a task report names the adapter its card tests ran on.
- **wgpu:** default device limits; no 64-bit feature on the card; Windows, macOS and Linux.
- **Code.** Line 1 of every `.rs` and `.wgsl` file is `// SPDX-License-Identifier: GPL-3.0-only`. Every item, private ones too, has a doc comment; every public function has a usage example that compiles. Every physical value states its unit; every algorithm cites its source. No lint suppression and no dead code: an item used only in tests sits behind `#[cfg(test)]`.
- **Banned in code, comments, strings and test names:** dates, work-item names or numbers (task, stage, part, spike), names of plans or designs, history ("previously", "no longer"), source file names and line numbers, and proprietary software.
- **Files.** No absolute local path or personal detail in a tracked file. Delete with `trash`, never with a permanent delete. Temporary files go in `temp/` and are recycled.
- **Commits.** One commit per task unless the task says otherwise, when `pnpm gate:commit` passes (the hook runs it). Never `--no-verify`. The message ends with the co-author line and holds no session link. Do not push.

## Review Focus

- **A matrix larger than a default buffer binding (128 MiB):** a heavily stacked garment of about 40,000 points reaches it. The solve must go to the processor without an error on the device. Test in Task 2, handled in Task 5.
- **A device lost between two submissions:** wgpu's default handler panics on an error nobody catches, and mapping a buffer of a lost device fails. Test in Task 8.
- **An edit during a run on the card:** the worker restarts; the solver must stay the same and a fallback must not be told twice. Test in Task 4.
- **Contact pairs that change between two solves:** a kept row structure used for other pairs gives a wrong matrix with no error. Test in Task 5 (the stack scene solves with changing pairs).
- **Mode changed during a run on the card:** a tolerance applied by editing the settings would break the solver's own comparison with the Normal settings. Test in Task 8.

---

### Task 1: The linear-solve interface

**Serves:** design, Stage A: "The solver asks one interface for a solve".

**Files:**
- Create: `src/seamwright-sim/src/solver/linear_solve.rs`
- Modify: `src/seamwright-sim/src/solver/mod.rs` (`Solver`, `with_settings`, the one `pcg` call in `step`)
- Test: `src/seamwright-sim/src/solver/tests/linear_solve.rs`, declared in `solver/tests/mod.rs`

**Interfaces:**
- Consumes: `linear::{BlockMatrix, PcgReport, pcg}`
- Produces: `SolveRequest`, `LinearSolver`, `ProcessorCg`, `Solver::with_linear`, as in Shared interfaces; `solver/mod.rs` re-exports the first three as `pub(crate)`, because the card's solver sits outside `solver`

- [ ] **Step 1: Write the failing test** `every_solve_of_a_step_goes_through_the_linear_solver`. In the test file, `Counting(Arc<AtomicUsize>)` implements `LinearSolver`: it adds one and hands the request to `ProcessorCg`. Build the square of `horizontal_square_with` (200 mm, 5 mm above the floor, Normal) twice, once with `Solver::with_settings` and once with `Solver::with_linear`.

```rust
let mut newton = 0;
for _ in 0..5 {
    plain.step();
    newton += counted.step().newton_iterations;
}
assert_eq!(count.load(Ordering::Relaxed), newton);
assert_eq!(plain.positions_mm(), counted.positions_mm());
```

- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim every_solve_of_a_step`. Expected: does not compile, `with_linear` is not found.
- [ ] **Step 3: Implement.** `ProcessorCg::solve` calls `pcg` with the request's fields. `Solver` gains the field `linear: Box<dyn LinearSolver>`. `with_settings` becomes a call of `with_linear` with `ProcessorCg`. `step` builds a `SolveRequest` from `self.ranges`, `self.settings.cg_tolerance` and `self.settings.cg_max_iterations`. Newton, contact, line search and clock stay as they are.
- [ ] **Step 4:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim solver::`. Expected: all pass, among them `unchanged` (positions as recorded) and `a_solver_step_records_its_parts` (the same scopes).
- [ ] **Step 5: Commit** `Ask one interface for each linear solve of the cloth solver`.

### Task 2: The card's kernels and inner solve

**Serves:** design, Stage A: "Card side: block-sparse rows, block Jacobi ..., 32-bit conjugate gradient, scalars and stop flag on the card, batches of 32 iterations, kernels that return early, default device limits".

**Files:**
- Modify: `src/seamwright-sim/Cargo.toml` (`wgpu = { workspace = true }` under dependencies), `Cargo.lock`, `src/seamwright-sim/src/linear.rs` (one line, `#[cfg(test)] mod card;`, because no product code uses the module until Task 8)
- Create: `src/seamwright-sim/src/linear/card/mod.rs`, `device.rs`, `kernels.wgsl`
- Test: `src/seamwright-sim/src/linear/card/tests.rs`

**Interfaces:**
- Consumes: nothing from another task. The kernels to start from are in `gpu-spike.diff`, file `gpu_spike.wgsl`; read its Rust half for the wgpu 30 calls.
- Produces: `CardDevice`, `CardSystem`, `CardError`, `InnerEnd`, `InnerSolve`, as in Shared interfaces. `starts` has one entry per row and one more; `columns` has one entry per block. `values` holds 9 numbers per block, column by column, in the order of `columns`, then 9 per vertex for the inverse of its diagonal block. `residual` and `x` hold 3 numbers per vertex.

Binding layout (five storage buffers, one bind group): 0 row starts then columns; 1 values; 2 the vectors x, r, p, q, z; 3 two partial sums per workgroup; 4 the state (`n, nnz, groups, done, iterations, rz, alpha, rr, target_rr, reduction`, 40 bytes). Entry points: `init`, `init_reduce`, `spmv`, `alpha_step`, `update`, `beta_step`, `direction`. Leave out the spike's indirect arguments, its second bind group and `write_args`; direct dispatch was faster in every sweep.

- [ ] **Step 1: Write the failing tests** in `card/tests.rs`. A shared `device() -> Arc<CardDevice>` opens the adapter once per process as Global Constraints says. `chain(n, diagonal)` gives the rows of a chain: `diagonal` times the identity on the diagonal and minus the identity between neighbours, with the exact inverse of the diagonal.

```rust
#[test]
fn an_inner_solve_lowers_the_residual_tenfold() {
    // Pass: 200 vertices (more than three workgroups); the residual of the answer, worked out in
    // 64-bit, is at most 0.11 of the right-hand side: the asked 0.1 and room for 32-bit rounding.
    assert!(matches!(solved.end, InnerEnd::Met));
    assert!(residual_norm(&rows, &rhs, &solved.x) <= 0.11 * norm(&rhs));
}
#[test]
fn a_matrix_that_is_not_positive_definite_breaks_the_solve() {
    // Pass: a chain with the diagonal -1.
    assert!(matches!(solved.end, InnerEnd::Broke));
}
#[test]
fn a_solve_stops_at_its_iteration_limit() {
    // Pass: a limit of 33 (one batch and one iteration) with a reduction of 1e-6 that needs more.
    assert!(matches!(solved.end, InnerEnd::Cap));
    assert_eq!(solved.iterations, 33);
}
#[test]
fn a_matrix_larger_than_a_buffer_binding_is_refused() {
    // Pass: 3,728,271 blocks of 36 bytes pass the default binding size of 134,217,728 bytes.
    assert!(matches!(device().system(&[0, 3_728_271], &vec![0; 3_728_271]), Err(CardError::TooLarge)));
}
```

- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim linear::card`. Expected: does not compile, `CardDevice` is not found.
- [ ] **Step 3: Implement `kernels.wgsl`** from the spike's kernels with a workgroup size of 64. A kernel returns early when `done` is not 0. `done` is 1 when the residual met `reduction` and 2 when the curvature is not above 0. Cite Shewchuk 1994 for the method and Saad 2003, section 10.2, for block Jacobi.
- [ ] **Step 4: Implement `device.rs`.**
  - `open` requests a device with `wgpu::DeviceDescriptor::default()` limits and no features, and makes the seven pipelines. It drives wgpu's futures with a small polling loop, as the render crate's `block_on` does; no new dependency.
  - It installs `on_uncaptured_error` and `set_device_lost_callback`. Each stores its text in a shared failure slot, the first text wins. Without them wgpu panics on an error.
  - `system` compares every buffer's size with the device's `max_storage_buffer_binding_size` and the workgroup count with `max_compute_workgroups_per_dimension` before it makes any buffer.
  - `solve` writes the state and the residual, submits `min(32, iterations left)` iterations at a time in one compute pass, and reads the 40-byte state after each batch. When the state is done or the limit is reached, it reads x.
  - After each wait it looks at the failure slot. A stored failure, or a map that fails, is `CardError::Failed` with the text. No mapped range is read before its map succeeded.
- [ ] **Step 5:** Run Step 2's command. Expected: 4 passed. Then `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warning. Then `pnpm lint:crate-deps`. Expected: pass.
- [ ] **Step 6: Commit** `Add a conjugate gradient solve that runs on the graphics card`.

### Task 3: The registry of cloth solvers

**Serves:** design, "A registry of cloth solvers" and "Automatic uses the card for a scene above the measured size for its mode on a discrete card".

**Files:**
- Create: `src/seamwright-sim/src/cloth_solver.rs`, test `src/seamwright-sim/src/cloth_solver/tests.rs`
- Modify: `src/seamwright-sim/src/control.rs` (`State`, the four new methods), `control/tests.rs`, `src/seamwright-sim/src/lib.rs` (module line and exports)

**Interfaces:**
- Consumes: `Solver`, `SimScene`, `SolverSettings`, `StepReport`, `Grab`, `SimMode`; `seamwright_cmd::RegistryError::Duplicate`; `seamwright_doc::{Message, QualifiedName}`
- Produces: everything listed for `cloth_solver.rs` and for `control.rs` (Task 3) in Shared interfaces

- [ ] **Step 1: Write the failing tests** in `cloth_solver/tests.rs`. The helper `entry(id, test, prefer_from)` gives a definition whose `start` starts the shared `Solver` and whose test counts its calls.

```rust
#[test]
fn automatic_picks_by_size_mode_and_machine() {
    // Pass: with a suited solver preferred from 1000 vertices in Fitting only, Automatic picks it
    // for 1000 vertices in Fitting, and the processor for 999 vertices, for Normal, and for the
    // same solver on a machine where it is only usable.
}
#[test]
fn a_small_scene_never_asks_the_machine() {
    // Pass: after Automatic picks for 999 vertices, the entry's test has run 0 times; after two
    // picks for 1000 vertices it has run once.
}
#[test]
fn a_chosen_solver_the_machine_cannot_run_gives_the_processor_and_the_reason() {
    assert_eq!(picked.def.id.to_string(), SOLVER_PROCESSOR);
    assert_eq!(picked.fallback, Some(reason));
}
#[test]
fn an_id_registered_twice_is_refused() {
    assert!(matches!(again, Err(RegistryError::Duplicate { what: "cloth solver", .. })));
}
```

In `control/tests.rs`: `a_new_control_chooses_the_solver_by_itself` asserts `SolverChoice::Automatic`, then sets `SolverChoice::Solver` of the processor's id and reads it back.

- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_solver`. Expected: does not compile.
- [ ] **Step 3: Implement.**
  - `impl ClothSolver for Solver` forwards to the methods `Solver` has.
  - `builtin()` registers the processor through `register`: label `Processor`, always `Suited`, preferred from 0 vertices in every mode. `Default` for the registry is `builtin()`.
  - `test`, `probe_all` and `pick` keep each entry's result in a `OnceLock`, so a machine is asked once.
  - `pick` for Automatic looks at the entries whose `prefer_from(mode)` is at most `vertices`, largest first, and takes the first that is `Suited`; it tests only those. For a chosen id it takes that entry unless it is `Unusable`, which gives the processor and the reason. An id no entry has, as after a mod is removed, is read as Automatic.
  - `SimControl::new()` holds the built-in registry. `set_solver_choice` changes later runs only.
- [ ] **Step 4:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim solver` and `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --doc`. Expected: all pass.
- [ ] **Step 5: Commit** `Add a registry of cloth solvers and the choice between them`.

### Task 4: The worker steps the picked solver

**Serves:** design: "The worker holds that interface" and "The choice is made when a run starts and does not change during it, except for the fallback".

**Files:**
- Modify: `src/seamwright-sim/src/worker.rs`, `worker/tests.rs`, `control.rs` (`Run`, `worker_for`, `toggle`, `sync`, `write_run`), `control/tests.rs`
- Modify: `src/seamwright-ui/src/view3d/tests/cloth.rs` (two `Snapshot` literals gain the two fields)

**Interfaces:**
- Consumes: `ClothSolver`, `PickedSolver`, `ClothSolverRegistry::pick`, `SOLVER_PROCESSOR`
- Produces: the new `Snapshot` fields, `Worker::start` with `picked`, `SimControl::take_fallback`

- [ ] **Step 1: Write the failing tests.** A test solver `Failing` wraps `Solver` and gives `fallback()` from its third step on.
  - `worker/tests.rs`, `a_solver_that_falls_back_is_named_as_the_processor_with_the_reason`: start a worker with an entry whose id is `test.failing`. The first snapshot has `solver` equal to `test.failing` and `fallback` equal to `None`. Wait for `fallback.is_some()`; then `solver` equals `SOLVER_PROCESSOR`, and the run takes at least 3 more steps.
  - `control/tests.rs`, `an_edit_during_a_run_keeps_its_solver_and_tells_a_fallback_once`: a control with `test.failing` chosen, running the `scene()` of that file. After the fallback, `take_fallback(handle)` gives the reason, and a second call gives `None`. Move the cube with `move_cube`, call `sync`, wait for 5 steps of the new worker: `snapshot.solver` equals `SOLVER_PROCESSOR` and `take_fallback` gives `None`.
  - `control/tests.rs`, `a_new_choice_applies_to_the_next_run`: with a run on the processor, choose `test.failing`; the run's snapshot still names the processor; after Simulate is turned off and on, the first snapshot names `test.failing`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim worker`. Expected: does not compile.
- [ ] **Step 3: Implement.**
  - `Worker::start` builds `(picked.def.start)(scene, settings)` on the caller's thread, as it builds the solver today, and moves the `Box<dyn ClothSolver>` to the thread.
  - `snapshot_of` sets `fallback` to `picked.fallback` or the solver's own, and `solver` to the processor's id when there is a fallback, else to the picked id.
  - `worker_for` takes the registry and a `&SolverChoice`, and picks with the number of vertices of the scene.
  - `Run` gains the choice the next worker of the run uses, and whether its fallback was told. `write_run` sets that choice from the `solver` of the snapshot that `Worker::stop` returned. `sync` restarts with it.
- [ ] **Step 4:** Update the existing callers of `Worker::start` in tests and doc examples to pass `ClothSolverRegistry::builtin().pick(&SolverChoice::Automatic, SimMode::Normal, 3)` or a helper of the same meaning. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim worker`, the same for `control` and for `--doc`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui view3d::tests::cloth`. Expected: all pass.
- [ ] **Step 5: Commit** `Step a cloth run with the solver picked when it starts`.

### Task 5: The refined solve on the card

**Serves:** design, Stage A: the 64-bit residual and whole-piece correction between inner solves, the redo by the processor, and "The row structure is kept between solves while the pairs stay the same".

**Files:**
- Create: `src/seamwright-sim/src/linear/card/rows.rs`, `refine.rs`
- Modify: `linear/card/mod.rs`, `linear/card/device.rs`, `linear.rs` (only if an item needs wider visibility; `card` is a child of `linear` and already sees its private items)
- Test: `src/seamwright-sim/src/solver/tests/card.rs`, declared in `solver/tests/mod.rs` (the scene builders are private to that module)

**Interfaces:**
- Consumes: Task 1's `LinearSolver`, `SolveRequest`, `ProcessorCg`, `Solver::with_linear`; Task 2's `CardDevice` and its types; `BodyMoves::{new, correct}`, `BlockMatrix`, `BlockPattern`, `norm` in `linear.rs`
- Produces: `GraphicsCard` (without `new`, which nothing calls yet), `CardCg`; the message keys `MSG_NO_CARD = "sim.no_graphics_card"` and `MSG_CARD_FAILED = "sim.graphics_card_failed"` (argument `detail`, a text); under `#[cfg(test)]`: `GraphicsCard::of(CardDevice)`, `CardCg::redone() -> usize` (solves done again by the processor), `CardCg::rows_built() -> usize`, `CardCg::set_max_iterations(u32)`

The rows of the matrix hold both triangles, the diagonal, and two entries for each pair block. Two entries may name the same column; the product adds them.

- [ ] **Step 1: Write the failing tests.** The helper `Checked` implements `LinearSolver`. It answers every request with `ProcessorCg`. While a shared flag is on, it also hands the request, at a tolerance of 1e-6, to a `CardCg` and records the true residual `|b - A x| / |b|` from `BlockMatrix::multiply`, the largest net residual force on a piece over `|b|`, and `redone()`.
  - `the_card_solves_each_kind_of_scene_to_the_asked_residual`, over three scenes: a 500 mm square of 22.5 mm particles 10 mm above the 200 mm cube, flag on for step 41; five 200 mm squares stacked 20 mm apart and shifted 7 mm and 5 mm each, as in `a_stack_of_five_pieces_keeps_its_order`, flag on for steps 61 to 63, so the pairs change between solves; two hung squares pinned centre to centre at 100,000 N/m, flag on for step 21. For each: `assert!(residual <= 1e-6)`, `assert!(net <= 1e-9)`, `assert_eq!(redone, 0)`.
  - `a_solve_the_card_does_not_finish_is_done_again_by_the_processor`: a card solver limited to 1 iteration and a processor solver run the cube scene for 5 steps from contact. `assert_eq!(card.positions_mm(), processor.positions_mm())` and `redone() > 0`.
  - `the_rows_are_built_once_while_the_pairs_stay_the_same`: one free square with no contact, 5 steps, `assert_eq!(rows_built, 1)`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim solver::tests::card`. Expected: does not compile.
- [ ] **Step 3: Implement `rows.rs`.** It builds `starts`, `columns` and, for each entry, where its block comes from and whether it is transposed. The structure is kept with the `Arc<BlockPattern>` and the list of pair-block positions it was built for, and used again when the pattern is the same `Arc` and that list is equal. The values are written afresh for every matrix. The inverse of each diagonal block is worked out in 64-bit, then rounded.
- [ ] **Step 4: Implement `refine.rs`,** `CardCg::solve`:
  1. Take `r = b - A x` in 64-bit and apply `BodyMoves::correct`.
  2. When `|r| <= tolerance |b|`, report converged with the iterations summed over the inner solves.
  3. Send `r / |r|`, solve to a reduction of 0.1 with the iterations left, scale the answer back, add it to x, and go to 1.
  4. Give the solve to the processor, from x = 0 with the request's own limits, when the inner solve broke, x is not finite, `|r|` did not get smaller, 20,000 iterations or 40 inner solves are used up, or the matrix is `TooLarge`.
  5. On `CardError::Failed` keep the reason as a `Message`, drop the shared device so that a later run opens a new one, and give this solve and every later one of this `CardCg` to the processor.

  The doc comments of the two limits give the measured need: up to 2,127 iterations at 24,543 vertices and a tolerance of 1e-6. Cite Higham 2002, "Accuracy and Stability of Numerical Algorithms", chapter 12, for iterative refinement. Scopes in the group `SIM`: `card.solve` around the whole, and inside it `card.rows`, `card.send`, `card.inner` and `card.check`.
- [ ] **Step 5: Implement `GraphicsCard`.** `device()` opens the best adapter at the first call, behind a mutex, and gives the shared `Arc<CardDevice>` or a `Message`: `MSG_NO_CARD` with no adapter or a software one, `MSG_CARD_FAILED` when opening fails. The best adapter is `request_adapter` with `PowerPreference::HighPerformance` on `Backends::PRIMARY`.
- [ ] **Step 6:** Run Step 2's command and Task 2's test and clippy commands. Expected: all pass, no warning. Name the adapter in the report.
- [ ] **Step 7: Commit** `Refine the card's solve with the residual in 64-bit`.

### Task 6: The Cloth solver preference

**Serves:** design, "Choosing the solver": the preference, its list from the registry, Automatic as default.

**Files:**
- Modify: `src/seamwright-ui/src/prefs.rs`, `prefs/json.rs`, `prefs/tests.rs`, `prefs_window.rs`, `prefs_window/tests.rs`, `app.rs` (`ShellConfig`, `ShellApp::new`, `change_preference`, the call of `PrefsWindow::show`), `strings.rs`, `strings/en.json`, `strings/tests.rs`

**Interfaces:**
- Consumes: `SolverChoice`, `ClothSolverDef`, `ClothSolverRegistry`, `SimControl::{with_solvers, solvers, set_solver_choice}`
- Produces: `Preferences::cloth_solver: SolverChoice`; `PrefsChange::ClothSolver(SolverChoice)`; `pub fn ShellConfig::with_cloth_solver(self, def: ClothSolverDef) -> ShellConfig`; `pub fn Strings::cloth_solver_label(&self, def: &ClothSolverDef) -> &str` (key `solver.<id>`, else the entry's label); the texts below

| Variant | Key | English |
|---|---|---|
| `PrefsClothSolver` | `prefs.cloth_solver` | Cloth solver |
| `PrefsClothSolverAutomatic` | `prefs.cloth_solver_automatic` | Automatic |
| `StatusClothSolver` | `status.cloth_solver` | Cloth solver: {solver} |
| `StatusClothSolverFallback` | `status.cloth_solver_fallback` | {reason} The simulation goes on with: {solver}. |

and the line `solver.sim.processor`, "Processor". The two status texts are used by Task 7; they are added here so that one task owns the string table.

- [ ] **Step 1: Write the failing tests.**
  - `prefs/tests.rs`, `the_cloth_solver_is_kept_and_may_be_absent`: a round trip through `to_json` and `from_json` keeps `SolverChoice::Solver` of `sim.processor`; a body without `cloth_solver` gives Automatic; the body value `7` is refused with an error that names `cloth_solver`.
  - `prefs_window/tests.rs`, `the_cloth_solver_list_holds_automatic_and_the_registered_solvers`: a shell started with `with_cloth_solver` for an entry labelled `Test solver`. Click Edit, `Preferences…`, `Simulation`, then the `Cloth solver` list: it holds `Automatic`, `Processor` and `Test solver`. Click `Processor`: `shell.app().sim().solver_choice()` and `preferences().cloth_solver` both name `sim.processor`, and a second shell on the same folders starts with that choice.
  - `strings/tests.rs`: add `solver.<id>` of every entry of `ClothSolverRegistry::builtin()` to the keys both catalogue tests compare with.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui prefs`. Expected: does not compile.
- [ ] **Step 3: Implement.**
  - The file holds `"cloth_solver": "automatic"` or the solver's id. An id is a qualified name with a dot, so the two cannot clash.
  - `ShellApp::new` builds the registry from `builtin()` and the configured entries, makes the control with `SimControl::with_solvers`, and sets the stored choice after `set_mode`. A repeated id is a `ShellError::Registry`.
  - The Simulation page shows the list with `choice_combo`, whose bound becomes `T: Clone + PartialEq`. `PrefsWindow::show` takes `&ClothSolverRegistry`.
  - The list is a named control, so the control layer finds and clicks it with no further work.
- [ ] **Step 4:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui prefs`, the same for `strings`, and `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --doc`. Expected: all pass.
- [ ] **Step 5: Commit** `Let the user choose the cloth solver in Preferences`.

### Task 7: The status bar names the solver

**Serves:** design: "While Simulate is on, the status bar names the solver in use. A fallback is said there once, with the reason."

**Files:**
- Modify: `src/seamwright-ui/src/status.rs` (`show`), `app.rs` (`frame`, `draw`, `run`)
- Create: `src/seamwright-ui/src/app/tests/cloth_solver.rs`, declared in `app/tests/mod.rs`

**Interfaces:**
- Consumes: `Snapshot::solver`, `SimControl::{take_fallback, solvers, snapshot}`, `ClothSolverRegistry::probe_all`, `Strings::{cloth_solver_label, message}`, `Text::{StatusClothSolver, StatusClothSolverFallback}`
- Produces: nothing for another task

- [ ] **Step 1: Write the failing tests.** Commands may set the scene up.
  - `the_status_bar_names_the_solver_only_while_simulate_is_on`: no `Cloth solver: Processor` before Simulate is clicked, one while it is on, none after it is clicked again.
  - `a_fallback_is_said_once_with_its_reason`: a shell with an added solver that wraps `seamwright_sim::Solver` and falls back at its third step with the message `test.card_failed`, and `set_solver_choice` of it. Simulate, and run frames until the bar holds `test.card_failed The simulation goes on with: Processor.` (an unregistered message shows its key). `Cloth solver: Processor` is shown too. Then make the shell report something else, by asking for a layout that was never saved, and run frames until 5 more steps are taken: the fallback text does not come back.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui app::tests::cloth_solver`. Expected: both fail, the text is not found.
- [ ] **Step 3: Implement.** `status::show` takes the solver text beside the canvas, 3D view and remote texts, and marks its label with `crate::control::mark_status`, so the control layer lists it. `frame` calls `take_fallback` for the active document after `sync` and puts the text in `self.status`. `run` starts one named thread that calls `solvers().probe_all()`, so that a run started later does not wait for the graphics driver. The thread is not started in `ShellApp::new`: hundreds of tests build a shell.
- [ ] **Step 4:** Run Step 2's command and `node scripts/limited-cargo.mjs cargo test -p seamwright-ui status`. Expected: all pass.
- [ ] **Step 5: Commit** `Name the cloth solver in the status bar while Simulate is on`.

### Task 8: The graphics card in the registry

**Serves:** design: the Graphics card entry, the card failure during a run, and "A scene with a pin between cloths uses 1e-4 in Normal on the card".

**Files:**
- Modify: `src/seamwright-sim/src/linear.rs` (the module line loses `#[cfg(test)]` and becomes `pub(crate) mod card;`), `linear/card/mod.rs`, `linear/card/refine.rs`, `cloth_solver.rs`, `cloth_solver/tests.rs`, `solver/linear_solve.rs`, `solver/mod.rs`, `solver/tests/card.rs`, `sim_mod/mod.rs`, `lib.rs`
- Modify: `src/seamwright-ui/src/strings/en.json`

**Interfaces:**
- Consumes: `GraphicsCard`, `CardCg`, the two message keys, `ClothSolverRegistry::builtin`
- Produces: `pub const SOLVER_GRAPHICS_CARD: &str = "sim.graphics_card"`; `SolveRequest::cloth_pins: bool`; `LinearSolver::fallback(&self) -> Option<Message>` (default `None`); `GraphicsCard::new() -> GraphicsCard`; `GraphicsCard::machine_test(&self) -> MachineTest`; under `#[cfg(test)]` `GraphicsCard::lose_device(&self)`, which calls `wgpu::Device::destroy`

- [ ] **Step 1: Write the failing tests.**
  - `solver/tests/card.rs`, `a_card_lost_during_a_run_leaves_the_run_on_the_processor`: the cube scene on the card, 45 steps, `lose_device()`, 10 more steps with `assert_clean_step` after each. `fallback()` is `None` before the loss and has the key `sim.graphics_card_failed` after it; `time_s()` grew over the last 10 steps.
  - `solver/tests/card.rs`, `a_pin_between_cloths_is_solved_more_closely_in_normal_only`: a recording `LinearSolver` behind the card's tolerance rule. With the two hung squares pinned together the card's target is 1e-4 in Normal and 1e-6 after `set_settings(FITTING)`; with no pin it is 5e-3. `solver.settings()` equals `SolverSettings::NORMAL` throughout the first run. Test the rule as the function `card_tolerance(request: &SolveRequest<'_>) -> f64`.
  - `cloth_solver/tests.rs`, `the_built_in_solvers_are_the_processor_and_the_graphics_card`: the ids in order, and Automatic picks the processor for 1,000,000 vertices in every mode while no size has been set for the card.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim card`. Expected: does not compile.
- [ ] **Step 3: Implement.**
  - `step` fills `cloth_pins` from the `holds_pull` it works out. `card_tolerance` gives `request.tolerance.min(1e-4)` when `cloth_pins` is set, else the request's own. The settings are not edited: `step` compares them with `SolverSettings::NORMAL`.
  - `impl ClothSolver for Solver` gives `self.linear.fallback()`.
  - `machine_test` asks for the adapter without opening a device: `Suited` for `DeviceType::DiscreteGpu`, `Unusable(MSG_NO_CARD)` for none or `DeviceType::Cpu`, else `Usable`.
  - The entry: label `Graphics card`, `prefer_from` gives `None` in every mode, `start` gives `Solver::with_linear` with a `CardCg` over one `GraphicsCard` that the entry owns.
  - `sim_mod` registers the two messages: "No graphics card was found." and "The graphics card failed: {detail}." `en.json` gains `message.sim.no_graphics_card`, `message.sim.graphics_card_failed` and `solver.sim.graphics_card` ("Graphics card").
- [ ] **Step 4:** Run Step 2's command, `node scripts/limited-cargo.mjs cargo test -p seamwright-ui strings` and Task 2's clippy command. Expected: all pass, no warning. Name the adapter in the report; the calling session needs one run of the lost-device test on a hardware adapter.
- [ ] **Step 5: Commit** `Offer the graphics card as a cloth solver`.

### Task 9: Choosing the card through the window

**Serves:** the owner's request for a choice of solver, checked as a person makes it; design, "The preference picks the solver".

**Files:**
- Modify: `src/seamwright-ui/src/app/tests/cloth_solver.rs`

**Interfaces:**
- Consumes: the `Shell` fixture's `click`, `choose` and `press` (they send simulated input through the control layer); `click_simulate`, `simulate_on` and `snapshot` of `app/tests/drape.rs`; `ClothSolverRegistry::test`; `SOLVER_GRAPHICS_CARD`

- [ ] **Step 1: Write the test** `choosing_the_graphics_card_in_preferences_simulates_with_it`. Set-up may use commands: a 500 mm square level above a cube. The steps under test are all clicks and keys: Edit, `Preferences…`, Simulation, `choose("Cloth solver", "Graphics card")`, Escape, a click on Simulate. Then run frames until 60 steps are taken (limit 60 s, set-up wait).

```rust
let card = QualifiedName::parse(SOLVER_GRAPHICS_CARD).unwrap();
let solvers = shell.app().sim().solvers();
match solvers.test(&card).expect("the card is registered") {
    MachineTest::Unusable(_) => {
        assert!(shell.has("Cloth solver: Processor"));
        assert!(shell.has("No graphics card was found. The simulation goes on with: Processor."));
    }
    _ => assert!(shell.has("Cloth solver: Graphics card")),
}
```

  In both cases the lowest cloth vertex is lower than at the start, and a second click on Simulate removes the solver's name from the bar.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui choosing_the_graphics_card` on a machine with a graphics card. Expected: pass. To see that the test can fail, change the chosen option to `Processor`, run it, see it fail, and change it back.
- [ ] **Step 3:** Say in the report which arm ran. On CI only the first arm can run, because CI has no graphics card: a pass there proves the fallback, not the card.
- [ ] **Step 4: Commit** `Test choosing the graphics card through the window`.

### Task 10: Measure whole steps and drapes

**Serves:** design: the measured Automatic sizes, the card's own iteration limit, the open tolerance for stiff pins, the stated drape tolerance and the scene of 30 pins.

**Files:**
- Temporary, never committed: `src/seamwright-sim/src/solver/tests/reading.rs` and its module line; profiles under `debug/dumps/`
- No tracked file changes at the end: `git status --short` prints nothing.

**Interfaces:**
- Consumes: `Solver::with_linear`, `CardCg`, `GraphicsCard`, `Solver::with_settings`, the scene builders of `solver/tests/mod.rs`; the 30-pin scene in `many-default-pins-reading.md` beside the spike
- Produces: the report, with every number Task 11 needs

Take readings with the profiler, not with a timing loop: the temporary test starts a `seamwright_prof` session, marks a frame per step and writes the text to `debug/dumps/`. Build with `cargo test --release -p seamwright-sim --features seamwright-prof/profile` through the limiter. Run processor and card in turn, three times each, and note beside each run what else used the machine. Compare sums over the same steps.

- [ ] **Step 1: Whole-step times.** Scene: the 500 mm square 10 mm above the 200 mm cube at particle distances 22, 14, 11, 7.2, 5 and 3.5 mm (about 650 to 24,500 vertices), and the stack of five at 20, 10, 6.5 and 5 mm. Modes: Normal, Fitting, Animation. Steps 41 to 60 up to 6,000 vertices; steps 41 to 45 above that in Fitting and Animation. Both solvers start from one state: a temporary `LinearSolver` gives every solve of the first 40 steps to the processor in Normal, then `set_settings` picks the mode and it gives the solves to the solver being measured. Record `solver.step`, the solve (`linear.solve` or `card.solve`), the card's inner scopes, iterations and redone solves.
- [ ] **Step 2: Automatic sizes.** For each mode and scene, find the size where the card's whole step takes as long as the processor's, by interpolating between measured sizes on logarithmic scales. The mode's size is the larger of the two scenes' sizes, rounded up to a multiple of 500 vertices. In a scene where the card is faster at every measured size, the size is the smallest one measured. In a scene where it is slower at every measured size there is no value.
- [ ] **Step 3: The iteration limit.** Report the most iterations and inner solves a solve that met its tolerance needed. The limits are twice those, the iterations rounded up to a multiple of 32.
- [ ] **Step 4: Stiff pins.** The free fall of a 200 mm square pinned across itself at 100,000 N/m, 200 steps in Normal, from 5000, 5001, 5002, 5003 and 5004 mm. It holds when it drifts at most 10 mm from the same square without the pin. Run the card at 1e-4. If a height fails, change the tolerance in the temporary copy to 1e-5, then 1e-6. The tolerance is the loosest at which all five hold; report its cost in time.
- [ ] **Step 5: The drape tolerance.** Settle the cube drape (500 mm square from 300 mm) and the stack of five in Fitting. The processor's own spread is the largest distance between the same vertex in any two of three processor runs, at solve tolerances of 5e-7, 1e-6 and 2e-6. The card's difference is the largest such distance between the card and the processor at 1e-6. Check every step with `assert_clean_step`. When the card's difference is at most the spread, the stated tolerance is the spread rounded up to a whole millimetre. Do this at 20 mm particles and time both card drapes on the software adapter (`force_fallback_adapter`). When either takes more than 120 s there, repeat at 30 mm, then at 50 mm, so that CI can run them.
- [ ] **Step 6: Thirty pins.** Two 300 mm squares joined by 30 pins of the default strength, 60 Normal steps, on both. Report step time, Newton iterations per step, pin gap and crossings. There is no pass mark: this scene does not converge on the processor either.
- [ ] **Step 7: Report** the tables, the adapter and driver, and each number with the rule that gave it. Where a rule gives no value, say so and set nothing. Recycle the temporary files with `trash` and show that `git status --short` is empty. No commit.

### Task 11: Put the measured numbers in

**Serves:** design: "Automatic picks by size" and "The cube drape and the stack of five with the card, against the processor's shape within a stated tolerance, with no crossing".

**Files:**
- Modify: `src/seamwright-sim/src/cloth_solver.rs` (`prefer_from` of the card), `cloth_solver/tests.rs`, `linear/card/refine.rs` (the two limits, the cloth-pin tolerance), `solver/tests/card.rs`

**Interfaces:**
- Consumes: the numbers of Task 10's report, copied into this task's brief by the calling session
- Produces: the final constants

- [ ] **Step 1: Change the test** `the_built_in_solvers_are_the_processor_and_the_graphics_card`: drop the part about no size being set. Add `the_card_is_preferred_from_its_measured_size`: for each mode, the card entry's `prefer_from` equals the measured size.
- [ ] **Step 2: Write the test** `the_card_drapes_as_the_processor_does` in `solver/tests/card.rs`, over the two scenes at the particle distance the report names, in Fitting. Step both solvers until each has settled, with `assert_clean_step` on the card's after every step. Then, for every vertex, `assert!(card.distance(processor) <= DRAPE_TOLERANCE_MM)`, and `fallback()` is `None`. The constant's doc comment states the measured spread it comes from.
- [ ] **Step 3:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim card`. Expected: the size test fails, the drape test passes. To see that the drape test can fail, let the card solver stop at a tolerance of 0.5, run it, see it fail, and change it back.
- [ ] **Step 4: Set the constants.** Each doc comment states what was measured, on which kind of card, and the unit.
- [ ] **Step 5:** Run Step 3's command. Expected: all pass.
- [ ] **Step 6: Commit** `Set the scene sizes and limits of the card solver from measurements`.

### Task 12: Documents and skills

**Serves:** the project's rule that a plan ends with its documents and skills up to date; design, "Risks to tell the owner".

**Files:**
- Modify: `docs/design/ARCHITECTURE.md`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `.claude/skills/seamwright-codebase-sim/SKILL.md` and `references/{solver,tests}.md`, `.claude/skills/seamwright-codebase-ui/references/preferences-and-themes.md`
- Create: `.claude/skills/seamwright-codebase-sim/references/card-solver.md`

**Interfaces:**
- Consumes: the landed code and Task 10's report. Read `.claude/doc-truthfulness-rules.md` first; every sentence must be true of the code.

- [ ] **Step 1: ARCHITECTURE.md.** Section 8: the solver registry, the linear-solve interface, the card's solve, the choice and the fallback. Section 13: wgpu is a direct dependency of the simulation crate. Section 15: the simulation crate's card tests need an adapter, a software one is enough, and every other engine test runs without a GPU. Section 18: the thread that tests the machine, and the device the worker opens. Section 2: bit-equal results hold for the processor solver only.
- [ ] **Step 2: PLAN.md.** Under Milestone 9 remove what is built (the solve on the card, the solver selection and the fallback) and keep contact, the swept check, assembly and the energy test on the card, the 4.2 ms Normal step on 637 points as work on the processor's own step, and the accuracy tests. Lines are headings or list items with no status words.
- [ ] **Step 3: HISTORY.md:** append a dated section with what was built and the measured numbers. **TODO.md:** weak and built-in graphics, macOS and Linux are unmeasured. If Task 10 found a fault, add it to `docs/OPEN_BUGS.md`.
- [ ] **Step 4: Skills.** `card-solver.md` holds the seams, the two kinds of card trouble, the tolerance rule and why the settings are not edited, the test rule for adapters, and how to repeat the measurement. `SKILL.md` points to it and stays below 20,000 characters; measure it. `preferences-and-themes.md` gains the `cloth_solver` preference and the status text.
- [ ] **Step 5:** `PROVENANCE.md` and the README change only if a file was ported. This plan ports none: the kernels are the project's own.
- [ ] **Step 6:** Run `pnpm lint:doc-sync` and `pnpm lint:identity`. Expected: both pass.
- [ ] **Step 7: Commit** `Document the graphics card solver and the choice of solver`.

## Phase end

The calling session does this after Task 12 lands.

1. The reviewer pair reviews the four groups together, with the design and the owner's words. Fixes go to `seamwright-coder`.
2. With the heavy-compute token, on a machine with a graphics card: `pnpm gate:push`. Expected: every gate passes. This is the one full run, and the run that counts as proof for the card.
3. Nothing is pushed until the milestone is complete.
