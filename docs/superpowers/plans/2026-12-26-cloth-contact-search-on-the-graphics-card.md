# Finding Where Cloth Touches on the Graphics Card, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development, with the dispatching-sdd-agents skill, to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section, and the "Plan decisions" and "Shared interfaces" entries the task names, because an implementer sees only its brief.

Execution method: parallel

**Goal:** With the graphics card chosen, the card finds the cloth elements that may touch and the largest safe share of each move, so a step of a large garment takes less time in all three modes and the drape stays the same.

**Architecture:** The solver asks one interface for contact geometry, beside the one for the linear solve. The processor's search is one implementation. The card's builds hashed grids at every call, gives back a list that holds every pair the processor would find, and works out the safe share of a move alone. The processor applies its own 64-bit rules to the card's list, so the forces come from the same pairs and the same code. Both card parts of a run share one device and one failure.

**Tech Stack:** Rust, wgpu 30 compute, WGSL, glam, rayon, `seamwright_prof` scope timers. No new dependency.

**Spec:** docs/superpowers/specs/2026-12-26-cloth-contact-search-on-the-graphics-card-design.md

The owner's words are in `temp/gpu-solver/users-words.md` of the main checkout; they win over the design and this plan. The readings and throwaway code are git-ignored and read-only, in `.superpowers/sdd/2026-12-24-cloth-solver-on-the-graphics-card-stage-a/` of the main checkout, called "the evidence folder" below: `stage-b-contact-readings.md` and `.diff` (the prototype kernels are the file `stage_b_m3.wgsl` inside the diff), `stage-b-missed-pairs.md`, `stage-b-first-readings.md`, `task-10a-report.md` and `task-10a.diff` (the harness of the whole-step readings).

## Plan decisions

The design leaves these open. Each is settled from the code.

1. **Where the interface sits.** `ContactGeometry` in `solver/contact_geometry.rs`, beside `LinearSolver` in `solver/linear_solve.rs`. Its two questions are the two calls the solver makes today, `find_pairs` and `sweep_fraction`. The start scan stays on the processor: it runs once per run.
2. **How the processor skips the candidate work.** The candidate set is built only inside `find_pairs` and `sweep_fraction`. A run whose card answers calls neither, so it never builds one. Nothing has to be switched off.
3. **One rule loop.** The pair lists become a type of their own, `NearLists`, taken from the candidate set or from the card. One function turns them into contact pairs, with the box test it has now. Equal lists after that test give equal pairs bit for bit.
4. **What the card's list holds.** Two 32-bit words per pair, the kind in the top two bits of the first. The card leaves out only elements that share a vertex. The processor leaves out the marked pairs and the pairs close in the flat pattern, in 64 bits.
5. **Vertices get a grid too.** The four kinds of pair are vertex and triangle, vertex and edge, vertex and vertex, edge and edge. Vertex pairs cannot be read off the triangle pairs, because two vertices of one compressed edge can lie within the reach.
6. **The frame of the 32-bit positions.** Positions are sent relative to the middle of the cloth's bounding box, worked out in 64 bits at each call. A move is sent as a move, not as end positions. M is the largest absolute coordinate in that frame, over the start and, in a swept check, the looked-ahead end.
7. **The widened reach.** The search looks 16 x 2^-24 x M past the reach. Rounding moves each point by at most sqrt(3) x 2^-24 x M, so the distance of two elements by at most about 3.5 x 2^-24 x M; 16 is more than four times that. At M = 2 m this is 1.9 micrometres; the largest error read with positions moved by 2 m was 0.34 micrometres, or 0.25 for two edges with the distances of their ends.
8. **The floor** is 3 micrometres, or the widening of decision 7 when that is larger (M above about 3.1 m), since rounding then passes what 3 micrometres was read to cover. The card decides a vertex-triangle or edge-edge pair that starts more than twice the floor above the closest distance, and stops it one floor above it. A pair that starts nearer is listed for the processor, which checks it in 64-bit: it stops no nearer than 0.01 micrometre above the closest distance, or, starting less than 1e-14 m above that level or below it, no more than 1e-14 m nearer than it starts. The processor's own floor stays 0.01 micrometre, and its swept check stops every pair by the rule for listed pairs.
9. **How the marked pairs reach the card.** As a table built once per run by the processor's own `excluded`: for each vertex the triangles, and for each edge the later edges, that may never touch it and do not share a vertex with it. It covers the marked pairs and the pairs close in the flat pattern. The kernel looks a pair up by bisection. Only the swept check reads it.
10. **Bindings and buffer sizes.** Seven storage buffers and one uniform buffer, under the default limit of eight storage buffers in a stage. Grid entries: eight per element, which cannot overflow because the cell side is just above the largest box, as in the processor's `BoxGrid`. Buckets: the next power of two of four per element. Pair list: 32 pairs per vertex at the start (the readings had 7.4 to 8.3 of two of the four kinds), then the next power of two of the count. A buffer past the device's binding size, or a dispatch past its workgroup count, is `CardError::TooLarge`; the first to pass 128 MiB are the grid entries, at about 350,000 vertices.
11. **What a failed card call returns.** The interface always gives an answer. `TooLarge`: the processor answers this call and the card is asked again at the next. `Failed`: the processor answers this call and every later one, and the run reports the reason. Nothing cancels a card call: stopping a run waits for its current step, as now.
12. **One failure per run.** `CardRun` holds the card and the first failure for both the linear solve and the contact work. After a failure in one, neither asks the card again, no second device is opened in that run, and the user gets one message.
13. **Where the card's contact code sits.** `cloth_contact/card/`, because it reads the contact data's private fields. `CardDevice` keeps its compiled contact kernels, so a restarted worker does not compile them again.
14. **The first solve in Normal.** A request at a tolerance of 5e-3 or looser with no pin between cloths aims its first inner solve at that tolerance. Only Normal asks that. Every other solve keeps the factor of ten.

## Shared interfaces

Names and types here are fixed. A task that needs a change stops and reports it.

```rust
// src/seamwright-sim/src/solver/contact_geometry.rs (Task 1)
/// One geometry serves one ClothContact for its whole life.
pub(crate) trait ContactGeometry: Send {
    /// The pairs of find_pairs at the positions x (metres), in its order.
    fn pairs(&mut self, contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair>;
    /// The share of the move dx from x (metres) that is safe: 0.0 for no move, exactly 1.0 when
    /// nothing limits it.
    fn safe_share(&mut self, contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64;
}
pub(crate) struct ProcessorContact;

// src/seamwright-sim/src/solver/mod.rs (Task 1)
impl Solver {
    pub(crate) fn with_parts(
        scene: SimScene,
        settings: SolverSettings,
        linear: Box<dyn LinearSolver>,
        geometry: Box<dyn ContactGeometry>,
    ) -> Solver;
    // with_linear keeps its signature and passes ProcessorContact.
    fn step_data(&mut self) -> StepData; // was &self
}

// src/seamwright-sim/src/cloth_contact/search.rs (Task 1)
/// Ascending lists of the elements to test against each vertex or edge.
pub(super) struct NearLists {
    pub(super) vertex_triangles: Rows,
    pub(super) vertex_edges: Rows,
    pub(super) vertex_vertices: Rows, // smaller vertices
    pub(super) edge_edges: Rows,      // later edges
}
impl ClothContact {
    /// The pairs of lists whose boxes overlap and that the rules of proximity accept.
    pub(super) fn pairs_from(&self, x: &[DVec3], boxes: &Boxes, lists: &NearLists) -> Vec<ContactPair>;
}

// src/seamwright-sim/src/linear/card/mod.rs (Task 2)
/// The graphics card as one run uses it.
pub(crate) struct CardRun { /* card: Arc<GraphicsCard>, failure: OnceLock<Message> */ }
impl CardRun {
    pub(crate) fn new(card: Arc<GraphicsCard>) -> CardRun;
    /// The shared device. A device that cannot be opened is a failure of the run.
    pub(crate) fn device(&self) -> Result<Arc<CardDevice>, CardError>;
    /// Keeps the first failure and drops the shared device.
    pub(crate) fn fail(&self, detail: String);
    pub(crate) fn failure(&self) -> Option<&Message>;
}
// src/seamwright-sim/src/linear/card/refine.rs (Task 2)
impl CardCg { pub(crate) fn new(run: Arc<CardRun>) -> CardCg; } // was Arc<GraphicsCard>

// src/seamwright-sim/src/cloth_contact/card/mod.rs (Task 3)
pub(crate) struct CardContact { /* the run, and the buffers once built */ }
impl CardContact { pub(crate) fn new(run: Arc<CardRun>) -> CardContact; } // a ContactGeometry
```

## Lanes

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| 1 Contact interface | sim `solver/{mod,contact_geometry}.rs`, `cloth_contact/search.rs`, `cloth_contact/search/tests.rs` | none | none | contact | phase end | no |
| 2 One card run, one-go solve | sim `linear/card/{mod,refine}.rs`, `cloth_solver.rs`, `solver/tests/card.rs` | graphics card (short test runs) | none | contact | phase end | no |
| 3 The whole path on one sheet | sim `cloth_contact/{mod,search}.rs`, `cloth_contact/card/`, `linear/card/{mod,device}.rs`, `cloth_solver.rs`, `solver/tests/{mod,card_contact}.rs` | graphics card; heavy-compute token for its reading | 1, 2 | contact | phase end | yes |
| 4 Every scene and every failure | sim `cloth_contact/card/`, `solver/tests/{card,card_contact}.rs` | graphics card (short test runs) | 3 | contact | phase end | yes |
| 5 Measurement and documents | sim `cloth_solver.rs`, `cloth_solver/tests.rs`; `docs/`; `.claude/skills/seamwright-codebase-sim/` | graphics card, heavy-compute token | 4 | contact | phase end | no |

Tasks 1 and 2 run together; 3, 4 and 5 follow one after another. Everything lands on `card-contact`. Task 2 alone runs in a second worktree, on a short-lived branch that is deleted when it has landed.

**One-at-a-time resources.** The graphics card: one task at a time; before Task 3 only Task 2 uses it. The heavy-compute token this machine's sessions share: the calling session takes it before Task 3's reading, Task 5's readings and the full gate, and gives it back after each.

| Stop | Where | Kind |
|---|---|---|
| A step on the 5,897-vertex sheet is not faster in every mode, or one card call takes over 200 ms, by the rule in Task 3, Step 9 | Task 3 | stops everything; the calling session decides with the numbers |
| The kernels need more than wgpu's default device limits | Task 3 | stops everything |
| The pairs with the card differ from the processor's in any scene | Tasks 3 and 4 | stops this lane |
| A gate flags content that can only pass by changing a check or an allowlist | any task | stops this lane |
| A mode has no size for Automatic by the rule in Task 5, Step 2 | Task 5 | stops this lane; the calling session decides with the numbers |

**Agents.** `seamwright-coder` builds every task. `seamwright-spec-reviewer` and `seamwright-code-reviewer` review all tasks together at the phase end. No model or effort is passed.

## Global Constraints

Every task's requirements include this section.

- **Request served.** The owner asked for the cloth solver on the graphics card, cloth that does not pass through itself, and recorded walking and running animations.
- **Scope.** No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested. If the design contradicts the code, stop that part and report it with a proposed change.
- **Leave the pins alone.** Do not change the guide or the split of a pin, or code that reads them: a separate change may remove both at any time.
- **Skills first.** Before reading code, load `seamwright-codebase-core`, then `seamwright-codebase-sim` with its `references/card-solver.md` and `references/cloth-contact.md`, and `seamwright-codebase-prof` when adding a scope or taking a profile. They hold the seams, invariants and gate pitfalls.
- **Cargo** runs as `node scripts/limited-cargo.mjs cargo <args>` from the root of the worktree, because it leaves the machine usable. A new worktree first needs `pnpm install --frozen-lockfile --ignore-scripts`, or the commit hook fails.
- **Shell.** In a Bash command do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc; a hook blocks them. Use the Grep, Read and Edit tools.
- **Tests** cover the task's own subject, one test per situation. Bodies live in sibling files (`<stem>/tests.rs`, or a file under `solver/tests/`). A test that a real-time limit of 10 seconds or less can fail starts with `timed_`. Each task runs only the tests it names; the full gate runs once, at the end.
- **Card tests** take their device from `linear::card::tests`: `shared_device()`, or `with_own_device` for a test that loses the device. They fail when there is no adapter; none returns early or is ignored. Keep their scenes small, since CI runs them on a software adapter. A task report names the adapter its card tests ran on.
- **wgpu:** default device limits and no features; Windows, macOS and Linux. Never open a second device or instance beside an open one: overlapping openings crash graphics drivers.
- **Code.** Line 1 of every `.rs` and `.wgsl` file is `// SPDX-License-Identifier: GPL-3.0-only`. Every item, private ones too, has a doc comment. Every physical value states its unit; every algorithm cites its source. No lint suppression and no dead code: an item used only in tests sits behind `#[cfg(test)]`. What a doc comment may claim is governed by `.claude/doc-truthfulness-rules.md`.
- **Banned in code, comments, strings and test names:** dates, work-item names or numbers (task, stage, phase, prototype), names of plans or designs, history ("previously", "no longer"), source file names and line numbers, and proprietary software.
- **Files.** No absolute local path or personal detail in a tracked file. Delete with `trash`, never with a permanent delete. Temporary files go in `temp/` and are recycled.
- **Commits.** Commit when `pnpm gate:commit` passes (the hook runs it). Never `--no-verify`. The message ends with the co-author line and holds no session link. Do not push.

## Review Focus

- **Pieces laid out metres apart:** 32-bit positions round by more, and a pair at the edge of the reach could be missed. Tests in Tasks 3 and 4.
- **A run that starts with pieces touching or crossed:** without the table of marked pairs the card allows no move and the cloth stands still. Test in Task 4.
- **Pairs that outgrow the list when a stack collapses:** a dropped pair lets cloth through. Test in Task 4.
- **The device lost between two steps of a run on the card:** contact work meets it first; the run must go on with one message and no second device. Test in Task 4.
- **One vertex with a very long move:** it makes the cells large and one dispatch slow, and a driver resets a card that hangs for seconds. No guard is planned; Task 3 reads the longest call and stops above 200 ms.

---

### Task 1: One interface for contact geometry

**Serves:** design, "One interface for contact geometry": the pairs near each other at given positions, and the largest safe share of a move, with the processor's search as one implementation. Plan decisions 1 to 3.

**Files:**
- Create: `src/seamwright-sim/src/solver/contact_geometry.rs`
- Modify: `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/cloth_contact/search.rs`
- Modify where it reads the moved lists: `src/seamwright-sim/src/cloth_contact/search/tests.rs`

**Interfaces:**
- Consumes: `ClothContact::find_pairs(&self, x) -> Vec<ContactPair>` and `ClothContact::sweep_fraction(&self, x, dx) -> f64`, both unchanged for their callers
- Produces: `ContactGeometry`, `ProcessorContact`, `Solver::with_parts`, `NearLists`, `ClothContact::pairs_from`, as in Shared interfaces. `solver/mod.rs` re-exports the trait and `ProcessorContact` as `pub(crate)`, because the card's implementation will sit outside `solver`.

No behaviour changes, so there is no new test: the existing ones hold recorded positions and the exact pairs.

- [ ] **Step 1: Split the candidate set.** In `search.rs`, `Candidates` becomes `{ reach: Boxes, lists: NearLists }`. The body of `find_pairs` that walks the lists in tasks moves unchanged into `pairs_from`; `find_pairs` builds the boxes, takes the set through `with_candidates` and calls it. `Rows` and `Boxes` become `pub(super)`, since they appear in those signatures.
- [ ] **Step 2: Add the trait** and `ProcessorContact`, whose two methods call `find_pairs` and `sweep_fraction`. The trait's doc comment says what an implementation must keep: the pairs, their order and their weights equal those of `find_pairs`; the share may be smaller than that of `sweep_fraction`.
- [ ] **Step 3: Use it.** `Solver` gains the field `geometry: Box<dyn ContactGeometry>`. `step` asks it for the pairs (scope `contact.pairs`) and the share (scope `contact.sweep`), and `step_data` for the share of the predicted move, so `step_data` takes `&mut self`. Scope names and places stay. No other call of `find_pairs` or `sweep_fraction` remains in `solver/mod.rs`. `with_linear` calls `with_parts` with `ProcessorContact`.
- [ ] **Step 4: Check.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- cloth_contact solver::tests::layers solver::tests::unchanged solver::tests::parallel solver::tests::bad_start`. Expected: all pass, with no expected value edited. Then `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -- -D warnings`. Expected: no warning.
- [ ] **Step 5: Commit** `Ask one interface for the contact geometry of a step`.

### Task 2: One card run, and one solve where one is enough

**Serves:** design, "One device", "When the card fails during a run, the processor carries on", and "Linear solve in Normal": the first solve aims at the tolerance asked for, not at a tenth of the residual. Plan decisions 12 and 14.

**Files:**
- Modify: `src/seamwright-sim/src/linear/card/mod.rs`, `src/seamwright-sim/src/linear/card/refine.rs`, `src/seamwright-sim/src/cloth_solver.rs` (the card entry's `start`)
- Test: `src/seamwright-sim/src/solver/tests/card.rs`

**Interfaces:**
- Consumes: `GraphicsCard::{device, forget}`, `card_failed(detail) -> Message`, `SolveRequest { tolerance, cloth_pins, .. }`
- Produces: `CardRun` and `CardCg::new(run: Arc<CardRun>)`, as in Shared interfaces

- [ ] **Step 1: Write the failing test** `a_normal_solve_without_a_cloth_pin_takes_one_inner_solve` in `solver/tests/card.rs`. A `#[cfg(test)]` counter in `CardCg`, read by `inner_solves()`, counts the inner solves; a second, `asked()`, counts the solves whose first residual did not already meet the tolerance. Run `stack_of_five(20.0)` for 65 steps in `SolverSettings::NORMAL` through the file's `Shared` wrapper, so that the squares are in contact.

```rust
let cg = cg.lock().unwrap();
assert!(cg.asked() > 0);
assert_eq!(cg.redone(), 0);
// A second solve follows only where the 64-bit check finds the first one short.
assert!(cg.inner_solves() <= cg.asked() + cg.asked() / 10);
```

- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib a_normal_solve_without`. Expected with the counters in and the reduction unchanged: the last assertion fails, because a tenfold reduction needs up to three inner solves to reach 5e-3.
- [ ] **Step 3: The first inner solve.** In `refine.rs` the first inner solve's reduction is `target / size` (the residual norm asked for over the residual norm at hand) when `request.tolerance >= 5e-3` and `!request.cloth_pins`; every other inner solve keeps `REDUCTION`. The limit 5e-3 is a named constant. Its doc comment says why: a 32-bit solve met 5e-3 in one go on every system tried, and at 1e-4 it missed the tolerance on 9 of 20 systems of a stack of five. The 64-bit check after each inner solve stays.
- [ ] **Step 4: `CardRun`.** It takes over `CardCg`'s fields `card` and `failure`. `device()` gives `CardError::Failed` once the run has failed and then never asks the card again. A device that cannot be opened keeps the message `GraphicsCard::device` gave, not one wrapped in `MSG_CARD_FAILED`. `fail` keeps the first reason and calls `GraphicsCard::forget` only for that first one. `CardCg` reads `run.failure()` before each solve, and its `fallback()` returns it: the doc comment says that this also reports a failure met by other work of the run.
- [ ] **Step 5: Callers.** The registry's card entry builds one `CardRun` per started solver from its `Arc<GraphicsCard>`. The tests build theirs from `GraphicsCard::of(..)`.
- [ ] **Step 6:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib card`. Expected: all pass, among them `the_card_drapes_as_the_processor_does`, `a_card_lost_during_a_run_leaves_the_run_on_the_processor` and `a_pin_between_cloths_is_solved_more_closely_in_normal_only`.
- [ ] **Step 7: Commit** `Share one card failure in a run and solve Normal in one go`.

### Task 3: The whole path on one sheet, with its profile

**Serves:** design, "Search" and "Swept check", and the goal that a step takes less time with the card in all three modes. The rest is built only if this task's reading shows it. Plan decisions 4 to 11 and 13.

**Files:**
- Create: `src/seamwright-sim/src/cloth_contact/card/mod.rs` (`CardContact`, the frame, the exclusion table), `cloth_contact/card/kernels.rs` (pipelines, buffers, dispatches), `cloth_contact/card/contact.wgsl`, `cloth_contact/card/tests.rs`, `src/seamwright-sim/src/solver/tests/card_contact.rs`
- Modify: `cloth_contact/mod.rs` (`pub(crate) mod card`), `cloth_contact/search.rs` (visibility, the largest box side), `linear/card/device.rs`, `linear/card/mod.rs` (visibility), `src/seamwright-sim/src/cloth_solver.rs` (the card entry's `start`), `solver/tests/mod.rs` (the module line)
- Temporary, never committed: `src/seamwright-sim/src/solver/tests/reading.rs` and its module line; profiles under `debug/dumps/`

**Interfaces:**
- Consumes: `ContactGeometry`, `ProcessorContact`, `Solver::with_parts`, `NearLists`, `ClothContact::pairs_from`, `CardRun`, `CardCg::new`; `ClothContact::excluded(&self, a, b) -> bool`; `CardError::{TooLarge, Failed}`; `BoxGrid::{new, overlapping}`
- Produces: `CardContact::new(run: Arc<CardRun>)`; `ContactKernels`, kept by `CardDevice`; the registry's card entry with `CardCg` and `CardContact` on one `CardRun`; in `solver/tests/card_contact.rs` the wrapper `Compared` of Step 1

Start from the prototype kernels `stage_b_m3.wgsl` in the evidence folder's `stage-b-contact-readings.diff`. They hold the hash, the prefix sums, the distances, the "first shared cell" rule that lists a pair once, and the swept check in the form the design asks for. They lack vertex-edge and vertex-vertex pairs, the exclusion table and the reading back, and they take a move as a difference of end positions. Their `fence`, timestamps and `rest` and `piece` data are not needed.

**What the card gets.** One uniform buffer and seven storage buffers:

| Binding | Holds | Size |
|---|---|---|
| 0 uniform | counts, grid offsets, cell side, margin, reach, closest distance, floor, pair capacity, which grid | one struct for each set of values a call's dispatches need |
| 1 read | per vertex a `vec4<f32>` position, then per vertex a `vec4<f32>` move, both in the frame | 32 B per vertex |
| 2 read | `u32`: triangles (3 each), edges (2 each), then the exclusion table: row ends and items for vertex and triangle, then for edge and later edge | sent once per run |
| 3 | low and high corner per vertex, edge and triangle | 32 B per element |
| 4 atomic | bucket counts and prefix-sum levels of the three grids | the next power of two of 4 per element, and the levels |
| 5 | grid entries: element and packed cell | 64 B per element |
| 6 atomic | the number of pairs found; the bits of the smallest time of impact | 8 B |
| 7 | the pairs, two `u32` each: kind in bits 30 and 31 of the first | 8 B x capacity |

Kinds: 0 vertex and triangle, 1 vertex and edge, 2 vertex and smaller vertex, 3 edge and later edge.

**Values.** With `M` from decision 6: `widening = 16 * 2^-24 * M` and `floor = max(3e-6 m, widening)`, both worked out in 64 bits.
- Search: a box grows by `(reach + widening) / 2`; a pair is listed when its 32-bit distance is below `reach + widening`; only elements that share a vertex are skipped.
- Swept check: a box holds the start and the start plus 1.25 times the move, and grows by `closest + floor`; pairs of kinds 0 and 3 only; pairs of the exclusion table are skipped. Constants as the processor's: `LOOK_AHEAD` 1.25, `GAP_REDUCTION` 0.01, `SWEEP_MAX_ITERATIONS` 4096. Each pair is centred and rescaled, and an edge pair's distance is the smallest of the line solution and the four distances of its ends. The card decides a vertex-triangle or edge-edge pair that starts more than twice the floor above the closest distance, and stops it one floor above it. A pair that starts nearer is listed for the processor, which checks it in 64-bit: it stops no nearer than 0.01 micrometre above the closest distance, or, starting less than 1e-14 m above that level or below it, no more than 1e-14 m nearer than it starts. A listed pair at or below `closest` gives 0.
- Cell side: 1.001 times the largest side of any box of the call, from the processor's 64-bit boxes grown by the same margin, so that no box touches more than two cells on an axis.
- Time of impact: an integer comparison on the bits sends every value whose bits are above those of 1.25 (a NaN or a negative number) to 0 before `atomicMin`, since WGSL lets a compiler assume that a float comparison sees no NaN. The processor turns the smallest into `min(toi / 1.25, 1.0)` in 64 bits, so that no limit gives exactly 1.0.

- [ ] **Step 1: Write the failing tests.** In `solver/tests/card_contact.rs`, `Compared { card: CardContact, seen: Arc<AtomicUsize> }` implements `ContactGeometry`: `pairs` asks the card and `ProcessorContact`, asserts equal lists, adds their length to `seen` and returns the list; `safe_share` returns the card's. Two pairs are equal when `count`, the first `count` of `vertices` and the bits of the first `count` of `weights`, the bits of `multiplicity`, and `friction` are equal.
  - `a_sheet_over_a_cube_has_the_processors_pairs`: a 500 mm square of 20 mm particles from 210 mm over the cube on the ground, in Normal for 240 steps, with the processor's linear solve and `Compared`. `assert_clean_step` after every step; at the end `seen > 0`, so the folds did touch. If they have not touched after 240 steps, lengthen the run rather than drop the assertion.

  In `cloth_contact/card/tests.rs`:
  - `pairs_at_the_edge_of_the_reach_are_found_far_from_the_middle`: two parallel 200 mm squares `reach - 10 nm` apart and turned 30 degrees about each axis, with a third 6 m away so that `M` is about 3 m. The card's pairs equal `find_pairs`' as above, and there is at least one. With the widening set to 0 this test fails; check that once by hand and report it.
  - `two_sheets_pressed_together_keep_the_smallest_gap`: two parallel 200 mm squares `closest + 10 um` apart, turned as above, the upper one moved 1 mm towards the lower. After the first `safe_share`, every vertex-triangle and edge-edge distance between the two in 64 bits is above `closest + 2 um`. Press 20 times in all, each from where the last ended; after each, `crossing_count` is 0.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib card`. Expected: does not compile, `CardContact` is not found.
- [ ] **Step 3: Open the device's helpers.** In `device.rs` the methods `buffer`, `write`, `healthy` and `read`, the fields `device` and `queue` and the free function `storage` become `pub(crate)`. `read` takes the number of bytes to map, so that a large buffer is read in part. `CardDevice` gains `contact: OnceLock<ContactKernels>`, filled at the first contact call.
- [ ] **Step 4: The kernels and buffers,** as the tables above give them. Clear, count, prefix sums and scatter run for the triangles, edges and vertices in a search, and for the triangles and edges in a swept check. A search copies the count and the first pairs (5/4 of the last count, at least 1,024) to the read-back buffer in the same submission, and makes a second copy only when more were found. When the count passes the capacity, the pair buffer grows to the next power of two of the count and the search runs again. Check sizes and workgroup counts against `device.limits()` before a buffer is made; past a limit is `TooLarge`.
- [ ] **Step 5: The processor's side.** `CardContact::pairs`: send, search, put the words into a `NearLists` (a counting sort by first element, each row ascending, pairs for which `excluded` holds left out, in tasks through `in_tasks`), then `pairs_from`. `CardContact::safe_share`: 0.0 without asking the card when an input is not finite, else the share. The exclusion table is built at the first `safe_share`: candidates come from a `BoxGrid` over the elements' flat-pattern boxes grown by half the reach, and from the elements around the two vertices of each marked link; `excluded` decides, elements that share a vertex are left out, rows are ascending. `TooLarge` and `Failed` as in decision 11, by asking `ProcessorContact` and calling `CardRun::fail`. Scopes in the group `SIM`: `card.near` and `card.order` inside `contact.pairs`; `card.sweep` and, once, `card.exclusions` inside `contact.sweep`.
- [ ] **Step 6: Use it in the program.** The registry's card entry starts `Solver::with_parts` with `CardCg` and `CardContact` on one `CardRun`. It belongs in this commit, because code that only tests reach is dead code to the compiler. `with_linear` stays: `with_settings` calls it.
- [ ] **Step 7:** Add `the_cards_list_is_ordered_the_same_in_pools_of_one_two_and_seven_threads` to `cloth_contact/card/tests.rs`: through `fixtures::in_pools`, a fixed shuffled word list long enough to split gives equal `NearLists` in each pool. The project asks this of every loop in tasks. Run Step 2's command. Expected: all pass.
- [ ] **Step 8: Commit** `Find near cloth and the safe share of a move on the graphics card`.
- [ ] **Step 9: The reading that decides whether the work goes on.** Tell the calling session that the reading is next; it takes the heavy-compute token. Adapt the harness `task-10a.diff` of the evidence folder: release build with `--features seamwright-prof/profile`, one process per run, a profiler frame per step, the first 40 steps in Normal on the processor, then the mode and the parts being measured. Scene: the 500 mm square 10 mm over the 200 mm cube at 7.2 mm particles (5,897 vertices). Compare, in turn and three times each, `CardCg` with `ProcessorContact` against `CardCg` with `CardContact`, in Normal (steps 41 to 60), Fitting and Animation (steps 41 to 45).
  - Report per mode: mean `solver.step` of each run, `contact.pairs`, `contact.sweep`, the four new scopes, Newton iterations, the longest single `card.near` and `card.sweep`, iterations without a safe move, the adapter, and what else used the machine.
  - **It passes when,** in each of the three modes, the median of the three runs' mean step is lower with `CardContact`, and no single card call took over 200 ms. That leaves a factor of ten to the 2 s after which Windows resets a card by default.
  - If it does not pass, report `BLOCKED` with the table and change nothing to make it pass.
  - Recycle `reading.rs` with `trash`, take its module line out, and show that `git status --short` prints nothing. Keep the profiles under `debug/dumps/`.

### Task 4: Every scene, a list that is too long, and a card that fails

**Serves:** design, "A list that does not fit", "When the card fails during a run, the processor carries on", and its section "Tests". Plan decisions 9 to 12.

**Files:**
- Modify: `src/seamwright-sim/src/cloth_contact/card/{mod,kernels}.rs` (test access, and faults the tests find)
- Test: `src/seamwright-sim/src/solver/tests/card_contact.rs`, `src/seamwright-sim/src/solver/tests/card.rs`, `src/seamwright-sim/src/cloth_contact/card/tests.rs`

**Interfaces:**
- Consumes: `CardContact::new`, `CardRun`, `CardCg::new`, `Solver::with_parts`, the wrapper `Compared` in `solver/tests/card_contact.rs` (it asserts at every search of a run that the card's pairs equal the processor's, and counts them in `seen`), the scene builders `stack_of_five` and `two_hung_squares` in `solver/tests/card.rs` (make them `pub(super)`)
- Produces: nothing that Task 5 calls

- [ ] **Step 1: Pairs on the other kinds of scene.** In `solver/tests/card_contact.rs`, with the processor's linear solve and `Compared`, in Normal, `assert_clean_step` after every step and `seen > 0` at the end:
  - `a_stack_and_a_far_piece_have_the_processors_pairs`: `stack_of_five(20.0)` with one more 100 mm square 6 m away; 80 steps.
  - `pinned_squares_have_the_processors_pairs`: `two_hung_squares()`, stepped until `seen > 0` and 20 steps more, at most 240.
  - `cloth_thrown_onto_cloth_has_the_processors_pairs_and_does_not_cross`: a 200 mm square of 20 mm particles moving down at 5 m/s from 50 mm above a clamped 300 mm square of 20 mm particles; 120 steps. `SimPiece` has no velocity, so the test sets the solver's velocities `v`, metres per second, before the first step. `assert_clean_step` holds the processor's crossing count at 0.
- [ ] **Step 2: A list that is too long.** `a_list_longer_than_its_buffer_gives_the_same_pairs` in `cloth_contact/card/tests.rs`: two parallel squares 1.5 mm apart, the pair capacity set to 1 by a `#[cfg(test)]` method. The pairs equal `find_pairs`' and there are more than 1.
- [ ] **Step 3: A start that touches.** `cloth_that_starts_overlapping_moves_on_the_card` in `solver/tests/card_contact.rs`: the two level squares that overlap in one plane, as `two_pieces_overlapping_in_one_plane_run_on` in `solver/tests/bad_start.rs` builds them, run with `CardContact`. `marked_pairs() > 0`, and after 60 steps `held_iterations()` is 0. With an empty exclusion table the card allows no move; check that once by hand and report it.
- [ ] **Step 4: A card that fails in contact work.** `a_card_lost_before_contact_work_leaves_the_run_on_the_processor` in `solver/tests/card_contact.rs`, inside `with_own_device`: `CardCg` and `CardContact` on one `CardRun`, `stack_of_five(34.0)` in Normal. After 30 steps `fallback()` is `None`. Call `card.lose_device()`. The first card call of a step is the swept check of the predicted move, so contact work meets the loss. Run 10 more steps with `assert_clean_step`. Then `fallback()` has the key `MSG_CARD_FAILED` and `time_s()` has grown. The key also shows that no device was asked for again: `GraphicsCard::of` has no adapter, so a second opening would report `MSG_NO_CARD`.
- [ ] **Step 5: The drape.** In `the_card_drapes_as_the_processor_does` in `solver/tests/card.rs` the card's solver gets `CardCg` and `CardContact` on one `CardRun`; its scene, its limit of 0.01 mm and its other assertions stay.
- [ ] **Step 6: Check.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib card`. Expected: all pass. Then `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -- -D warnings`. Expected: no warning.
- [ ] **Step 7: Commit** `Test the card's contact work on every kind of scene and when it fails`.

### Task 5: Whole-step readings, Automatic's sizes and the documents

**Serves:** design, "Automatic: the sizes from which it prefers the card are measured again on whole steps", and the project's rule that work ends with its documents and skills up to date.

**Files:**
- Modify: `src/seamwright-sim/src/cloth_solver.rs` (`card_prefer_from` and its doc comment), `src/seamwright-sim/src/cloth_solver/tests.rs`, `docs/design/ARCHITECTURE.md`, `docs/PLAN.md`, `docs/TODO.md`, `.claude/skills/seamwright-codebase-sim/SKILL.md` and its `references/{card-solver,cloth-contact,solver,tests}.md`
- Temporary, never committed: `src/seamwright-sim/src/solver/tests/reading.rs` and its module line; profiles under `debug/dumps/`

**Interfaces:**
- Consumes: `Solver::with_settings` (the processor), `Solver::with_parts` with `CardCg` and `CardContact` on one `CardRun` (the card)
- Produces: the measured sizes and the documents

- [ ] **Step 1: The readings.** Adapt the harness `task-10a.diff` of the evidence folder as its report `task-10a-report.md` describes: release build with `--features seamwright-prof/profile`, one process per run, processor and card in turn, the first 40 steps in Normal on the processor, then the mode and the solver being measured. Scenes: the 500 mm square 10 mm over the 200 mm cube at particle distances 22, 14, 11, 7.2, 5 and 3.5 mm, and the stack of five 200 mm squares at 20, 10, 6.5 and 5 mm. Modes: Normal, Fitting, Animation. Steps 41 to 60, or 41 to 45 above 6,000 vertices in Fitting and Animation. Three runs each up to 6,000 vertices, one above. Record `solver.step`, `linear.solve` or `card.solve`, `contact.pairs`, `contact.sweep`, Newton iterations, redone solves, iterations without a safe move, and what else used the machine. The calling session holds the heavy-compute token meanwhile; give it back between slices of at most 40 minutes.
- [ ] **Step 2: The sizes.** The time of a size is the median of its runs' means. For each mode and scene, the crossing is where the card's step takes as long as the processor's, by linear interpolation of log(card / processor) against log(vertices). The mode's size is the larger of the two scenes' crossings, rounded up to a multiple of 500. In a scene where the card is faster at every size, the crossing is the smallest size measured. In a scene where it is slower at every size there is no value: stop and report.
- [ ] **Step 3: Put them in.** Change the three numbers in the test `the_card_is_preferred_from_its_measured_size` and run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib cloth_solver`. Expected: it fails where a size has changed. Set `card_prefer_from`; its doc comment gives the crossings, the scenes and the kind of card. Run it again. Expected: all pass.
- [ ] **Step 4: `docs/design/ARCHITECTURE.md`, section 8.** Add the contact-geometry interface with its two implementations: what the card finds, that the 64-bit rules and forces stay on the processor, the widened reach and the card's floor of 3 micrometres. Correct "Linear-solve interface" (contact geometry is asked for through its own interface), "Solve on the graphics card" (the first solve in Normal), "Choice" (the sizes), "Fallback" (a failure in either part ends the card's use for the run) and "GPU solver later" (assembly, stiffness and the energy test remain).
- [ ] **Step 5: The tracking files.** `docs/PLAN.md`, Milestone 9: the line on moving contact, the swept check, assembly and the energy test keeps only assembly, stiffness and the energy test; the line on the parts of a step outside the linear solve gets the new figures, or goes if they no longer support it. Only headings and list items; no status words, dates or justification. `docs/TODO.md`: the line on weak and built-in graphics, macOS and Linux also names the contact work.
- [ ] **Step 6: The skill.** Read `.claude/doc-truthfulness-rules.md` first. `card-solver.md`: the module map, one failure per run, what `TooLarge` and `Failed` do in contact work, the seven buffers and their limits, the first solve in Normal, the new speed table and sizes, and how to repeat the reading. `cloth-contact.md`: the interface, the lists and the one rule loop, the widening and where 16 comes from, the two gap floors, the exclusion table, and that a card run builds no candidate set. `solver.md`: the new scopes. `tests.md`: the new test files and `Compared`. `SKILL.md` stays below 20,000 characters; measure it.
- [ ] **Step 7: Check and clean up.** Recycle `reading.rs` with `trash` and take its module line out. Run `pnpm lint:doc-sync` and `pnpm lint:identity`. Expected: both pass.
- [ ] **Step 8: Commit** `Set Automatic's sizes for the card's contact work and document it`. Report the table, the adapter and driver, and each size with its crossings. Compare the gains with the bounds the design tells the owner: 1.45 to 1.89 times on one sheet and 1.31 to 1.43 times on a stack in Normal, and 1.13 to 1.36 times in Fitting and Animation.

## Phase end

The calling session does this after Task 5 lands.

1. The reviewer pair reviews all five tasks together, with the design and the owner's words. Fixes go to `seamwright-coder`.
2. With the heavy-compute token, on a machine with a graphics card: `pnpm gate:push`. Expected: every gate passes. This is the one full run.
3. It runs the program once in a real window with the card chosen, on one piece that lands on another, and shows the owner a picture.
4. Nothing is pushed until the milestone is complete.
