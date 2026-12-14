# The Solver Step in Tasks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use mainline-plan-execution to implement this plan task by task (see "Model/Effort directives"). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A cloth solver step spreads its membrane assembly, its line-search energy and its matrix-vector product over the machine's processors, and every number it computes stays bit for bit what one thread computes today.

**Architecture:** `rayon`'s global pool runs the parallel loops of `seamwright-sim`. Each task writes only the slot of its own item (a triangle, a hinge, a matrix row) and one thread then adds the slots in item order, so a result does not depend on the number of workers. A `Solver` builds its matrix pattern once: the position of every element's blocks and the neighbour lists of every row. Three further steps are built only when the profile of the large scene passes the design's thresholds.

**Tech Stack:** Rust 2024, glam 0.34 (`DVec3`, `DMat3`), rayon 1, `seamwright-prof` scope timers.

**Spec:** `docs/superpowers/specs/2026-12-14-threading-design.md`, sections "Tasks" and "The solver step", goals 1, 2, 5 and 6, and the anti-goals. Its parts "The render thread" and "Work that leaves the window thread" belong to other plans; no task here builds them.

## Model/Effort directives

Execution method: native (mainline-plan-execution)

The tasks build on each other's interfaces inside one crate, so they run in order in one session, with one review pair at the end and no per-task dispatch. Before the first task, load the skills `seamwright-codebase-core`, `seamwright-codebase-sim` and `seamwright-codebase-prof`.

## Global Constraints

Every task's requirements include these lines.

- Work in the repository root. Run cargo only as `node scripts/limited-cargo.mjs cargo <args>` (it limits compile jobs and test threads to the idle processors). Package tests: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`. The crate has no `profile` feature of its own, so tests with the scope recorder on run as `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile <filter>`.
- Test first: write the test, run it and see the stated result, then write the code. A test that guards an unchanged number passes before the change as well as after; the step says so where that is the case.
- One commit per task unless the task says otherwise. The commit hook runs `pnpm gate:commit`; never pass `--no-verify`. A commit message ends with the single line `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>` and carries no session link, name, e-mail address or local path. Before each commit run `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items` (the push tier runs it; the commit hook does not).
- Every Rust item, public or private, has a doc comment, struct fields and enum variants included. Every documented `pub` function has a usage example; the items this plan adds are `pub(crate)` or private.
- Test bodies live in sibling files (`#[cfg(test)] mod tests;` with `<stem>/tests.rs`, or `<stem>/tests/<subject>.rs`), never inline. A function only tests call sits behind `#[cfg(test)]`.
- No lint suppression of any kind (`#[allow]`, `#[expect]`, lowered levels), no dead code, no throwaway bindings, no `dbg!` or print macro outside test files.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only`.
- Comments, string literals and identifiers (test names included) carry no dates, no task, phase or milestone names, no reference to a repository document, no history ("previously", "replaced"), no names of proprietary software. A comment states what the code does or the standing reason, cites the published source of an algorithm with its year, and states the unit of every physical value. Cite symbols, never file names or line numbers.
- A timing question is answered with a profile of the build with the feature `profile`, never with a timing loop or a timing test. The calling session takes profiles with its own run helper, which writes `debug/dumps/profile-<tag>.txt`; a profile step names the scene and the numbers to record. Profiles are taken on an otherwise idle machine.
- The two scenes. Small: a 500 mm square piece falling on a cube (798 vertices; the spec's first draft said 637, which the first profile corrected). Large: a 1,500 mm square piece falling on the cube, both at the default particle distance (20 mm), in the mode a run starts in.
- Code that runs inside a task opens no scope (`seamwright_prof::scope!`). A parallel loop sits inside one scope on the thread that asked for it.
- Every sum over vertices or elements outside the loops this plan names stays on one thread in today's order (the dot products and norms of `linear::pcg`, the sums of `Solver::line_search`, `Solver::kinetic_energy`).
- `docs/HISTORY.md` is append-only. `docs/PLAN.md` holds unbuilt work only, as headings and list items; these words fail its gate: done, complete, merged, resolved, already, was, were, because, decision, chosen, why, "instead of". A backticked token with a slash in a tracking document is a path that exists.
- Documentation sentences follow `.claude/doc-truthfulness-rules.md`: a claim is measured or read in the code, and an absolute ("every", "never", "only") is enumerated before it is written.
- Every `SKILL.md` stays under 20,000 characters; measure with `wc -c` after an edit.
- Every artifact runs on Windows, macOS and Linux. Tests compare new code with an oracle computed in the same run, never with stored positions or hashes: platform maths functions can differ in the last bit between operating systems.
- Scope: build what the spec's solver part states and nothing else. A step that finds the spec wrong stops and reports to the owner of the plan; it does not work around the spec.
- Temporary files go under `temp/` and are recycled with `trash`, never deleted permanently.

## Review Focus

1. A cloth pin whose held vertex has a higher global index than its target's corners (the held piece comes later in the scene): its stored block positions are the transposed ones. Expected: the same matrix bits as adding by row and column. Pinned by `oracle_scene` in Task 1 and the assembly tests of Tasks 1 to 3.
2. A cloth pin whose held vertex is a corner of its own target triangle: `ClothPull::hessian` lists diagonal entries and repeated destinations. Expected: the same bits. Pinned by the second cloth pin of `oracle_scene`.
3. A triangle dropped for a rest area under 1e-12 square metres: the stored block positions and the membrane buffer stay in step with the membranes kept. Expected: the same bits. Pinned by `assembly_matches_the_element_loop_when_a_degenerate_triangle_is_dropped` in Task 2.
4. Two documents running at once ask the one pool for loops at the same time. Expected: each run gives the positions it gives alone. Pinned by `two_solvers_stepping_at_once_match_one_stepping_alone` in Task 5.
5. A grab held while the matrix is assembled (it adds to rows that membranes and hinges also add to). Expected: the same bits. Pinned by the grab `oracle_scene` sets.

## File Structure

| File | Change |
|---|---|
| `src/seamwright-sim/src/linear.rs` | `BlockPattern` (pairs and row lists, built once), `BlockSlot`, `BlockMatrix` over a shared pattern, the product row by row in tasks, the preconditioner over the stored lists, the scopes of `pcg`; the level or colour sweeps when their thresholds are met |
| `src/seamwright-sim/src/linear/tests.rs` | oracle and pool tests of the product, the sweeps and the stored slots |
| `src/seamwright-sim/src/solver/mod.rs` | `step_data`, `MembraneTerms`, the membrane buffer, the stored block positions, the parallel membrane and energy loops, the scopes of the membrane assembly |
| `src/seamwright-sim/src/solver/tests/parallel.rs` (new) | the oracle scene, the oracle loops of today's assembly and energy, their bit-for-bit and pool tests |
| `src/seamwright-sim/src/solver/tests/mod.rs` | `mod parallel;` |
| `src/seamwright-sim/src/solver/tests/profile.rs` | the new scopes in the expected tree |
| `src/seamwright-sim/src/fixtures.rs` | `vector_bits`, `POOL_THREADS`, `in_pools` |
| `Cargo.toml`, `src/seamwright-sim/Cargo.toml`, `Cargo.lock` | `rayon` |
| `docs/design/ARCHITECTURE.md` | the invariant, the dependency row, the threads |
| `docs/superpowers/specs/2026-12-14-threading-design.md` | the appended "Record" section |
| `docs/PLAN.md`, `docs/HISTORY.md`, the sim, prof and core skills | the closing task |

`scripts/check-crate-deps.mjs` needs no change: it checks the interface toolkit and edges between workspace crates, and `rayon` is neither.

---

### Task 1: Measure the current step

The spec asks for a profile of both scenes before the solver work, with `linear.solve` split into its set-up, product and sweeps and `assemble.membrane` split into computing and adding. Computing and adding are interleaved in one loop today, so this task first separates them on one thread (same numbers), which is also the shape the later parallel loop needs.

**Files:**
- Modify: `src/seamwright-sim/src/solver/mod.rs` (`Solver`, `Solver::step`, `Solver::assemble`)
- Modify: `src/seamwright-sim/src/linear.rs` (`pcg`, `BlockMatrix`)
- Modify: `src/seamwright-sim/src/fixtures.rs`
- Create: `src/seamwright-sim/src/solver/tests/parallel.rs`
- Modify: `src/seamwright-sim/src/solver/tests/mod.rs`, `src/seamwright-sim/src/solver/tests/profile.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md` (append "Record")

**Interfaces:**
- Produces: `fn Solver::step_data(&self) -> StepData`; `struct MembraneTerms { gradient: [DVec3; 3], diagonal: [DMat3; 3], off_diagonal: [DMat3; 3] }` with `const MembraneTerms::ZERO` and `off_diagonal` in the order of the corner pairs (0, 1), (0, 2), (1, 2), each block at row `triangle[k]`, column `triangle[l]`; `fn membrane_terms(membrane: &Membrane, corners: [DVec3; 3]) -> MembraneTerms`; field `Solver::membrane_terms: Vec<MembraneTerms>` (one per entry of `Solver::membranes`); `fn Solver::assemble(&mut self, x: &[DVec3], data: &StepData) -> (Vec<DVec3>, BlockMatrix)`; `#[cfg(test)] pub(crate) fn BlockMatrix::entry_bits(&self) -> Vec<u64>`; `#[cfg(test)] pub(crate) fn vector_bits(v: &[DVec3]) -> Vec<u64>` in `fixtures`; in `solver/tests/parallel.rs`: `fn oracle_scene() -> Solver`, `fn deformed(data: &StepData) -> Vec<DVec3>`, `fn assemble_oracle(solver: &Solver, x: &[DVec3], data: &StepData) -> (Vec<DVec3>, BlockMatrix)`. Scope names: `membrane.compute`, `membrane.add` (inside `assemble.membrane`), `linear.setup`, `linear.multiply`, `linear.precondition` (inside `linear.solve`).

- [ ] **Step 1: Change the expected scope tree**

In `solver/tests/profile.rs`, `a_solver_step_records_its_parts`: keep a sum `cg` of `StepReport::cg_iterations` beside `newton` in the stepping loop, and add after the `linear.solve` assertion:

```rust
assert_eq!(
    starting(&lines, "        linear."),
    [
        format!("        linear.setup sim {newton}"),
        format!("        linear.multiply sim {}", newton + cg),
        format!("        linear.precondition sim {}", newton + cg),
    ]
);
assert_eq!(
    starting(&lines, "          membrane."),
    [
        format!("          membrane.compute sim {newton}"),
        format!("          membrane.add sim {newton}"),
    ]
);
```

(`pcg` multiplies and preconditions once before its loop and once in each iteration it reports, so each runs `iterations + 1` times per solve.) Every other line of the test stays.

- [ ] **Step 2: Run it and see it fail**

Run: `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`
Expected: FAIL on the `linear.` assertion (left side empty).

- [ ] **Step 3: Write the assembly oracle test**

Add `vector_bits` to `fixtures.rs` (the `f64::to_bits` of x, y, z of each vector in order) and `entry_bits` to `BlockMatrix` (the `to_bits` of `to_cols_array()` of every diagonal block in row order, then of every stored off-diagonal block in pair order). Create `solver/tests/parallel.rs` (module doc: the parallel loops of a step against the one-thread loops they split, bit for bit) and add `mod parallel;` to `solver/tests/mod.rs`.

`oracle_scene()`, a Fitting solver over:
- piece 0: `rectangle(300.0, 300.0, 20.0)` placed `|p| dvec3(p.x, 1.0, -p.y)` (1 mm above the floor, so floor contact and friction act), with point pins at the vertices where `p.x < 1.0 && p.y < 1.0`, plus a cloth pin on piece 0 from `nearest_vertex(&mesh0, dvec2(150.0, 150.0))` to piece 0 at `locate(&mesh0, dvec2(150.0, 150.0))` (its held vertex is a corner of its own target triangle);
- piece 1: `rectangle(100.0, 100.0, 20.0)` placed `|p| dvec3(p.x + 50.0, 200.0, -p.y - 50.0)`, with a cloth pin from `nearest_vertex(&mesh1, dvec2(0.0, 0.0))` to piece 0 at `locate(&mesh0, dvec2(120.0, 80.0))` (held vertex after its target's corners);
- both cloth pins at `DEFAULT_PIN_STRENGTH_N_M` on both sides; no solids; then `set_grab(Grab { piece: 0, vertex: 5, target: dvec3(0.0, 300.0, 0.0) })`.

`deformed(data)`: each `data.start[i]` (metres) multiplied component-wise by `dvec3(1.1, 1.0, 0.9)` plus `dvec3(0.0, 0.002 * s.x, 0.0)` where `s = data.start[i]` (stretched along x and compressed along z, so the membrane projection clamps eigenvalues).

`assemble_oracle`: the body of `Solver::assemble` as it stands before this task, copied with `self` read as `solver` and the `scope!` lines left out: the loop over elements calling the per-element functions and adding blocks one by one with `BlockMatrix::add`.

```rust
#[test]
fn assembly_matches_the_element_loop() {
    let mut solver = oracle_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &data);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}
```

- [ ] **Step 4: Run it and see it fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim assembly_matches_the_element_loop`
Expected: compile error, no method `step_data` (and `assemble` takes `&self`, which still compiles).

- [ ] **Step 5: Split the step data out of `Solver::step`**

Move the body of the `predict` block of `Solver::step` (with its two scopes) into `fn step_data(&self) -> StepData`; `step` calls it at the same place, so the scope tree keeps `predict` under `solver.step`.

- [ ] **Step 6: Compute membrane terms into the buffer, then add them**

Add `MembraneTerms`, `membrane_terms` and the field `membrane_terms` (filled with `MembraneTerms::ZERO`, one per membrane, in `Solver::with_settings`). `membrane_terms` calls `Membrane::gradient` and `Membrane::projected_hessian` and cuts the blocks with `block`. `assemble` takes `&mut self`; inside `assemble.membrane` it runs, each in its own block, `membrane.compute` (one loop writing `self.membrane_terms[t]` for every triangle) and then `membrane.add` (one loop in triangle order adding each slot's gradient and blocks with `matrix.add` as today: per triangle, corner k's gradient and diagonal block, then its blocks to later corners).

- [ ] **Step 7: Time the parts of `pcg`**

Wrap `SymmetricGaussSeidel::new` in `linear.setup`, every `matrix.multiply` call in `linear.multiply` and every preconditioner apply in `linear.precondition`, all with `crate::prof::SIM`. Each scope covers only its call.

- [ ] **Step 8: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` then `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`
Expected: both `test result: ok` with 0 failed; no existing test edited except `profile.rs`.

- [ ] **Step 9: Profile both scenes**

Profile the small and the large scene with this build (the calling session's run helper; tags `before-small` and `before-large`). From each summary record: the window thread's median work in a frame; the mean and call count of `solver.step`, `assemble`, `assemble.membrane`, `membrane.compute`, `membrane.add`, `assemble.bending`, `assemble.inertia_contact`, `assemble.pins`, `linear.solve`, `linear.setup`, `linear.multiply`, `linear.precondition`, `line_search`, `energy`; the mean of `upload` on frames that have it; the mean conjugate gradient iterations per solve, `calls(linear.multiply) / calls(linear.solve) - 1`.

- [ ] **Step 10: Measure the levels with a test that is not committed**

Write `src/seamwright-sim/src/solver/tests/levels.rs` and add `mod levels;` to `solver/tests/mod.rs` for this step only. The test builds each scene's solver the way the program does: `fixtures::session`, `fixtures::add_rectangle` (500 mm, then 1,500 mm), the geometry built as `control::writes_for` builds it, `piece_cloths` with a new `FlatMeshes`, `sim_scene`, `Solver::with_settings` with `SolverSettings::NORMAL`. From `Solver::pairs` it computes the forward level of each row (0 when it has no neighbour of smaller index, else one more than the highest level among them) and the backward level (the same from the last row, over neighbours of larger index), and prints for each scene: the vertex count, the number of forward and of backward levels, the mean rows per level (vertices / levels) and the widest level. It asserts the small scene has 637 vertices; if not, stop and report (the scenes differ from the spec's).

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim levels -- --nocapture`
Then recycle the file (`trash src/seamwright-sim/src/solver/tests/levels.rs`) and remove the `mod levels;` line. `git status` shows neither.

- [ ] **Step 11: Append the Record**

Append to `docs/superpowers/specs/2026-12-14-threading-design.md` a section `## Record` with a subsection `### Before the solver work`, dated from `date +%Y-%m-%d`: the machine's logical processor count, the build (release with the feature `profile`), the frame cap, the mode, and one table with a column per scene and a row per number of Steps 9 and 10 (vertices first). Times in milliseconds.

- [ ] **Step 12: Commit**

```bash
git add src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/linear.rs src/seamwright-sim/src/fixtures.rs src/seamwright-sim/src/solver/tests/parallel.rs src/seamwright-sim/src/solver/tests/mod.rs src/seamwright-sim/src/solver/tests/profile.rs docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Time the parts of the linear solve and of the membrane assembly" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: Store each element's block positions

Today every off-diagonal block is found by a binary search in `BlockMatrix::add`: three a triangle, six a hinge. The pattern is fixed for the life of a `Solver`, so the positions are found once when it is built.

**Files:**
- Modify: `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/linear/tests.rs`
- Modify: `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/parallel.rs`

**Interfaces:**
- Consumes: Task 1's `assemble_oracle`, `oracle_scene`, `entry_bits`, `MembraneTerms`.
- Produces:
  - `pub(crate) struct BlockPattern { vertices: usize, pairs: Vec<(u32, u32)> }` with `pub(crate) fn BlockPattern::new(vertices: usize, pairs: Vec<(u32, u32)>) -> BlockPattern` (pairs from `sorted_pairs`) and `pub(crate) fn BlockPattern::slot(&self, row: u32, column: u32) -> BlockSlot` (binary search; panics with today's message for an undeclared pair).
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub(crate) enum BlockSlot { Diagonal(u32), Upper(usize), Lower(usize) }`: the diagonal block of a row; the stored block at an index, added as given (row < column); the stored block at an index, added transposed (row > column).
  - `BlockMatrix { pattern: Arc<BlockPattern>, diagonal: Vec<DMat3>, blocks: Vec<DMat3> }`; `pub(crate) fn BlockMatrix::zeroed(pattern: &Arc<BlockPattern>) -> BlockMatrix`; `#[cfg(test)] pub(crate) fn BlockMatrix::new(vertices: usize, pairs: &[(u32, u32)]) -> BlockMatrix` (the existing linear tests keep calling it); `BlockMatrix::add` unchanged in behaviour; `pub(crate) fn BlockMatrix::add_at(&mut self, slot: BlockSlot, block: DMat3)`.
  - `Solver` fields: `pattern: Arc<BlockPattern>` (in place of `pairs`); `membrane_slots: Vec<[BlockSlot; 3]>` (one per membrane, pairs (0, 1), (0, 2), (1, 2)); `hinge_slots: Vec<[BlockSlot; 6]>` (one per hinge, pairs (0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)); `pull_slots: Vec<Vec<BlockSlot>>` (one per pin, empty for a point pin, else one slot per entry of `ClothPull::hessian` in its order).

- [ ] **Step 1: Write the slot test**

In `linear/tests.rs`:

```rust
#[test]
fn adding_at_a_stored_slot_matches_adding_by_row_and_column() {
    let pairs: Vec<(u32, u32)> = (0..4u32).flat_map(|i| (i + 1..4).map(move |j| (i, j))).collect();
    let mut by_row = BlockMatrix::new(4, &pairs);
    let mut by_slot = BlockMatrix::new(4, &pairs);
    let pattern = Arc::clone(&by_slot.pattern);
    for row in 0..4u32 {
        for column in 0..4u32 {
            let block = link_block((3 * row + column) as usize);
            by_row.add(row, column, block);
            by_slot.add_at(pattern.slot(row, column), block);
        }
    }
    assert_eq!(by_slot.entry_bits(), by_row.entry_bits());
    assert_eq!(pattern.slot(2, 2), BlockSlot::Diagonal(2));
    assert!(matches!(pattern.slot(3, 1), BlockSlot::Lower(_)));
}
```

In `solver/tests/parallel.rs`, change `assemble_oracle` to start from `BlockMatrix::zeroed(&solver.pattern)` (it still adds every block with `BlockMatrix::add`, the search), and add:

```rust
#[test]
fn assembly_matches_the_element_loop_when_a_degenerate_triangle_is_dropped() {
    // Piece: (0,0), (100,0), (0,100), (50,0) mm; triangles [0,1,2] and [0,3,1], whose corners lie
    // on one line, so its rest area is zero and the solver drops it.
    let mut solver = degenerate_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &data);
    assert_eq!(solver.membranes.len(), 1);
    assert_eq!(solver.membrane_slots.len(), 1);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}
```

`degenerate_scene()`: a Fitting solver over that one piece, positions `(p.x, 500.0, -p.y)` mm, no pins, no solids.

- [ ] **Step 2: Run them and see them fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim slot`
Expected: compile errors: no `add_at`, `BlockSlot`, `zeroed`, `pattern`, `membrane_slots`.

- [ ] **Step 3: Implement `BlockPattern`, `BlockSlot`, `BlockMatrix::zeroed`, `BlockMatrix::add_at` in `linear.rs`**

`BlockMatrix::add` finds its slot with `self.pattern.slot`; `add_at` does what `add` does at that slot (`Lower` adds `block.transpose()`). `SymmetricGaussSeidel::new` reads the pairs from `matrix.pattern`. `BlockMatrix::new` becomes `#[cfg(test)]` and builds a pattern of its own.

- [ ] **Step 4: Store the slots in `Solver::with_settings` and add at them in `assemble`**

Build `pattern` from `sorted_pairs(&pairs)`, then the slot lists with `pattern.slot`. `pull_slots` are built after every piece is in `x` (a pull's target may be a later piece): call `pull.hessian(&x)` once on the start positions and take each entry's (row, column); the entries' count and order depend only on `ClothPull::vertices`. In `assemble`: `BlockMatrix::zeroed(&self.pattern)`; the membrane, bending and cloth-pin off-diagonal adds use `add_at` with the stored slots in today's order; diagonal adds stay as they are.

- [ ] **Step 5: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`
Expected: `test result: ok`, 0 failed; the existing tests unchanged.

- [ ] **Step 6: Commit**

```bash
git add src/seamwright-sim/src/linear.rs src/seamwright-sim/src/linear/tests.rs src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/solver/tests/parallel.rs
git commit -m "Find each element's matrix blocks once, when the solver is built" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: Compute the membrane terms in tasks

The first parallel loop, so this task also adds `rayon` and writes the rule every parallel loop follows into the architecture document.

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`), `src/seamwright-sim/Cargo.toml`, `Cargo.lock`
- Modify: `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/fixtures.rs`, `src/seamwright-sim/src/solver/tests/parallel.rs`
- Modify: `docs/design/ARCHITECTURE.md`

**Interfaces:**
- Consumes: Task 1's `membrane_terms`, `Solver::membrane_terms`; Task 2's `add_at`.
- Produces: `const MEMBRANES_PER_TASK: usize = 256` in `solver/mod.rs` (the fewest triangles a task gets; Task 6 measures it); in `fixtures`: `pub(crate) const POOL_THREADS: [usize; 3] = [1, 2, 7]` and `pub(crate) fn in_pools<R: Send>(run: impl Fn() -> R + Send + Sync) -> Vec<R>` (runs `run` once inside `rayon::ThreadPoolBuilder::new().num_threads(n).build()`'s `install` for each n of `POOL_THREADS`, results in that order).

- [ ] **Step 1: Write the pool test**

```rust
#[test]
fn assembly_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let mut solver = oracle_scene();
        let data = solver.step_data();
        let (gradient, matrix) = solver.assemble(&deformed(&data), &data);
        (vector_bits(&gradient), matrix.entry_bits())
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}
```

- [ ] **Step 2: Run it and see it fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim pools`
Expected: compile error, unresolved `in_pools` (and `rayon`).

- [ ] **Step 3: Add the dependency**

`rayon = "1"` in `[workspace.dependencies]` of `Cargo.toml` (after `profiling`); `rayon = { workspace = true }` in `src/seamwright-sim/Cargo.toml`. Add `in_pools` and `POOL_THREADS` to `fixtures.rs`.

- [ ] **Step 4: Run the membrane compute loop in tasks**

Inside `membrane.compute`: `self.membranes.par_iter().zip(self.membrane_terms.par_iter_mut()).with_min_len(MEMBRANES_PER_TASK).for_each(...)`, each writing its own slot with `membrane_terms`. `membrane.add` stays one loop in triangle order. Rewrite the sentence of the `solver` module doc that says nothing inside a step is threaded: nothing inside a step is random; a loop that runs in tasks writes one slot per item and one thread adds the slots in item order, so equal scenes give bit-equal positions for any number of worker threads. Confirm with the Grep tool that `src/seamwright-sim/src/energy/` has no `scope!` (no match expected).

- [ ] **Step 5: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`
Expected: both `test result: ok`, 0 failed.

- [ ] **Step 6: Write the architecture document's lines**

In `docs/design/ARCHITECTURE.md`:
1. Section 2, a new item 8: **Parallel loops do not change results.** A parallel loop's result does not depend on the number of workers: each task writes only slots that belong to its own items, and whatever is added together is added afterwards by one thread in the order of the items. Each parallel loop has a test that runs it in pools of one, two and seven threads and compares the results bit for bit.
2. Section 13, a row: `| Splitting work into tasks on a pool of worker threads | rayon | 1 |`.
3. A new section `## 18. Threads and tasks (Approved)`: first the threads the program starts, each named with the function that starts it, found by searching `src/` with the Grep tool for `thread::Builder`, `thread::spawn` and runtime builders; write only threads the search shows. Then rayon's global pool with its default thread count (the machine's logical processors); one pool for the program; a loop is split with rayon's parallel iterators or `join`; a task never takes a lock the thread waiting for it holds, never reads a file, and waits for another task only through rayon's `join` and scopes; a parallel loop is one scope timer on the thread that asked for it, and code in a task opens none.

- [ ] **Step 7: Check the dependency gate and commit**

Run: `pnpm lint:crate-deps` Expected: exit 0, `0 violation(s)`.

```bash
git add Cargo.toml Cargo.lock src/seamwright-sim/Cargo.toml src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/fixtures.rs src/seamwright-sim/src/solver/tests/parallel.rs docs/design/ARCHITECTURE.md
git commit -m "Compute the membrane terms of the Newton matrix in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 4: Compute the line-search energy of membranes and hinges in tasks

**Files:**
- Modify: `src/seamwright-sim/src/solver/mod.rs` (`Solver::energy`)
- Modify: `src/seamwright-sim/src/solver/tests/parallel.rs`

**Interfaces:**
- Consumes: `oracle_scene`, `deformed`, `in_pools`.
- Produces: `const ELEMENTS_PER_TASK: usize = 256` in `solver/mod.rs` (the fewest membranes or hinges an energy task gets; Task 6 measures it); `fn energy_oracle(solver: &Solver, x: &[DVec3], data: &StepData) -> f64` in `parallel.rs`.

- [ ] **Step 1: Write the oracle and pool tests**

`energy_oracle`: the body of `Solver::energy` as it stands before this task, `self` read as `solver`, scope left out.

```rust
#[test]
fn energy_matches_the_element_loop() {
    let solver = oracle_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    assert_eq!(solver.energy(&x, &data).to_bits(), energy_oracle(&solver, &x, &data).to_bits());
}

#[test]
fn energy_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let solver = oracle_scene();
        let data = solver.step_data();
        solver.energy(&deformed(&data), &data).to_bits()
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}
```

- [ ] **Step 2: Run them**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim energy_`
Expected: PASS. Both guard today's numbers and pass on the one-thread loop; they are the check that Step 3 keeps them.

- [ ] **Step 3: Run the membrane and hinge energies in tasks**

In `Solver::energy`: collect `Membrane::energy` of each membrane and `Hinge::energy` of each hinge into two `Vec<f64>` with indexed parallel iterators (`par_iter().with_min_len(ELEMENTS_PER_TASK).map(...).collect()`), then add them into `energy` on the calling thread at today's places: vertices, pins, membranes in order, hinges in order, grab.

- [ ] **Step 4: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`
Expected: `test result: ok`, 0 failed.

- [ ] **Step 5: Commit**

```bash
git add src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/solver/tests/parallel.rs
git commit -m "Compute the membrane and hinge energies of the line search in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 5: Build the row lists once and multiply row by row in tasks

Each row of today's product over the stored pairs receives its diagonal block, then its lower neighbours by ascending column, then its upper neighbours by ascending column. A row-by-row product in that order gives the same bits, and rows are independent.

**Files:**
- Modify: `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/linear/tests.rs`
- Modify: `src/seamwright-sim/src/solver/tests/parallel.rs`

**Interfaces:**
- Consumes: Task 2's `BlockPattern`, `BlockMatrix`; `in_pools`.
- Produces: `BlockPattern` fields `lower_start: Vec<usize>`, `lower: Vec<(u32, usize)>`, `upper_start: Vec<usize>`, `upper: Vec<(u32, usize)>` ((column, index into `BlockMatrix::blocks`); row i owns `lower[lower_start[i]..lower_start[i + 1]]`, columns below i ascending; likewise `upper` above i), filled in `BlockPattern::new`; `const ROWS_PER_TASK: usize = 256` in `linear.rs` (Task 6 measures it); `SymmetricGaussSeidel { pattern: Arc<BlockPattern>, inverse: Vec<DMat3>, lower: Vec<DMat3>, upper: Vec<DMat3> }` where `lower` holds the transposed blocks in the order of `pattern.lower` and `upper` the blocks in the order of `pattern.upper`; signatures of `BlockMatrix::multiply`, `SymmetricGaussSeidel::new`, `SymmetricGaussSeidel::apply`, `pcg` unchanged. In `linear/tests.rs`: `fn grid_matrix() -> BlockMatrix`, `fn product_over_pairs(matrix: &BlockMatrix, x: &[DVec3], out: &mut [DVec3])`, `fn sweeps_oracle(matrix: &BlockMatrix, r: &[DVec3]) -> Vec<DVec3>`, `fn grid_vector() -> Vec<DVec3>`.

- [ ] **Step 1: Write the tests**

In `linear/tests.rs`: `grid_matrix()`: 400 vertices on a 20 by 20 grid, vertex `20 * r + c`, pairs to the right (c < 19), below (r < 19) and diagonally below right (both), each pair (i, j) holding `link_block(i + j)`, each diagonal `diagonal_block(i) + DMat3::from_diagonal(DVec3::splat(20.0))`. `grid_vector()`: element i is `dvec3(1.0 + 0.01 * i, 2.0 - 0.003 * i, (i % 7) as f64)`. `product_over_pairs`: the body of `BlockMatrix::multiply` before this task. `sweeps_oracle`: `SymmetricGaussSeidel::new` and `apply` before this task (lists built on the call), copied as one function.

```rust
#[test]
fn the_pattern_lists_each_rows_neighbours_by_ascending_column() {
    let matrix = grid_matrix();
    let p = &matrix.pattern;
    let row = 21; // r = 1, c = 1
    let lower: Vec<u32> = p.lower[p.lower_start[row]..p.lower_start[row + 1]].iter().map(|e| e.0).collect();
    let upper: Vec<u32> = p.upper[p.upper_start[row]..p.upper_start[row + 1]].iter().map(|e| e.0).collect();
    assert_eq!(lower, [0, 1, 20]);
    assert_eq!(upper, [22, 41, 42]);
}

#[test]
fn the_row_product_matches_the_product_over_stored_pairs() {
    let (matrix, x) = (grid_matrix(), grid_vector());
    let (mut out, mut want) = (vec![DVec3::ZERO; x.len()], vec![DVec3::ZERO; x.len()]);
    matrix.multiply(&x, &mut out);
    product_over_pairs(&matrix, &x, &mut want);
    assert_eq!(vector_bits(&out), vector_bits(&want));
}

#[test]
fn the_row_product_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let (matrix, x) = (grid_matrix(), grid_vector());
        let mut out = vec![DVec3::ZERO; x.len()];
        matrix.multiply(&x, &mut out);
        vector_bits(&out)
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}

#[test]
fn the_sweeps_match_the_sweeps_over_lists_built_on_each_call() {
    let (matrix, r) = (grid_matrix(), grid_vector());
    let mut z = vec![DVec3::ZERO; r.len()];
    SymmetricGaussSeidel::new(&matrix).apply(&r, &mut z);
    assert_eq!(vector_bits(&z), vector_bits(&sweeps_oracle(&matrix, &r)));
}
```

In `solver/tests/parallel.rs`:

```rust
#[test]
fn a_step_gives_the_same_positions_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let mut solver = oracle_scene();
        (0..20).for_each(|_| { solver.step(); });
        solver.positions_mm().iter().map(|piece| vector_bits(piece)).collect::<Vec<_>>()
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}

#[test]
fn two_solvers_stepping_at_once_match_one_stepping_alone() {
    let run = || {
        let mut solver = oracle_scene();
        (0..20).for_each(|_| { solver.step(); });
        solver.positions_mm().iter().map(|piece| vector_bits(piece)).collect::<Vec<_>>()
    };
    let alone = run();
    let (a, b) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(run), s.spawn(run));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a, alone);
    assert_eq!(b, alone);
}
```

- [ ] **Step 2: Run them and see the pattern test fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim the_`
Expected: compile error, no field `lower_start` on `BlockPattern`. The other tests of this step guard today's numbers: the product, sweep and step tests use no new item and pass once the file compiles.

- [ ] **Step 3: Implement**

`BlockPattern::new` builds the row lists the way `SymmetricGaussSeidel::new` builds them today (counts, prefix sums, filling in pair order), storing indices instead of blocks. `BlockMatrix::multiply` writes each row in tasks (`out.par_iter_mut().enumerate().with_min_len(ROWS_PER_TASK)`): `diagonal[i] * x[i]`, then `+= blocks[s].transpose() * x[c]` over the row's lower entries, then `+= blocks[s] * x[c]` over its upper entries (the expressions today's loop uses, so each sum is the same). `SymmetricGaussSeidel::new` refreshes only blocks: it copies the matrix's blocks into `lower` (transposed) and `upper` in list order and inverts the diagonal; `apply` runs today's two sweeps over `pattern`'s lists, on one thread.

- [ ] **Step 4: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`
Expected: both `test result: ok`, 0 failed.

- [ ] **Step 5: Commit**

```bash
git add src/seamwright-sim/src/linear.rs src/seamwright-sim/src/linear/tests.rs src/seamwright-sim/src/solver/tests/parallel.rs
git commit -m "Build the matrix rows once and multiply row by row in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 6: Measure the chunk sizes and the conditions

The spec leaves chunk sizes to measurement. This task picks them and takes the profile the three conditional tasks read.

**Files:**
- Modify: `src/seamwright-sim/src/solver/mod.rs` (`MEMBRANES_PER_TASK`, `ELEMENTS_PER_TASK`), `src/seamwright-sim/src/linear.rs` (`ROWS_PER_TASK`)
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md` (Record)

**Interfaces:**
- Consumes: the three constants of Tasks 3 to 5.
- Produces: their measured values; the Record lines Tasks 7 and 8 read.

- [ ] **Step 1: Profile three chunk sizes**

For each c of 64, 256 and 1024: set all three constants to c, build, and profile the large scene (tags `chunk-64`, `chunk-256`, `chunk-1024`). Record the means of `membrane.compute`, `energy`, `linear.multiply` and `solver.step`.

- [ ] **Step 2: Set each constant to its fastest size**

Each constant takes the c with the lowest mean of its loop's scope (`MEMBRANES_PER_TASK`: `membrane.compute`; `ELEMENTS_PER_TASK`: `energy`; `ROWS_PER_TASK`: `linear.multiply`). Its doc comment states the three means it was chosen from, in milliseconds, and the scene.

- [ ] **Step 3: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` Expected: `test result: ok`, 0 failed.

- [ ] **Step 4: Profile both scenes and record**

Profile both scenes (tags `tasks-small`, `tasks-large`) and append `### After the loops moved into tasks` to the Record: the Step 1 table, the chosen sizes, and the rows of Task 1 Step 9 for both scenes. Then two lines, each with its numbers:
- Adding by destination: built when `total(membrane.add) / total(assemble)` in the large scene is above 1/5; the line states the ratio and "build" or "not built".
- Sweeps by levels: built when the large scene's levels hold 256 rows or more on average, read from Task 1's level counts (the smaller of the forward and backward means); the line states the means and "build" or "not built".

- [ ] **Step 5: Commit**

```bash
git add src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/linear.rs docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Size the tasks of the parallel solver loops by profile" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 7: Add the membrane terms by destination in tasks (conditional)

Built only when Task 6's Record line says "build" (the adding is more than a fifth of `assemble` in the large scene). Otherwise this task ends at Step 1.

**Files:**
- Modify: `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/solver/tests/parallel.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md`

**Interfaces:**
- Consumes: `MembraneTerms`, `Solver::membrane_slots`, `BlockSlot`.
- Produces: `struct MembraneAdds { vertex_start: Vec<usize>, vertex_terms: Vec<(u32, u8)>, block_start: Vec<usize>, block_terms: Vec<(u32, u8, bool)> }` (for vertex v, `vertex_terms[vertex_start[v]..vertex_start[v + 1]]` lists (triangle, corner) in triangle order; for stored block s, `block_terms[block_start[s]..block_start[s + 1]]` lists (triangle, pair index into `off_diagonal`, transposed) in triangle order), built in `Solver::with_settings` as field `Solver::membrane_adds`; `pub(crate) fn BlockMatrix::parts_mut(&mut self) -> (&mut [DMat3], &mut [DMat3])` (diagonal, blocks).

- [ ] **Step 1: Read the condition**

Read the "Adding by destination" line of the Record. "not built": stop here; the Record already holds the numbers.

- [ ] **Step 2: Write the list test**

```rust
#[test]
fn each_vertex_lists_its_membrane_terms_in_triangle_order() {
    let solver = oracle_scene();
    let adds = &solver.membrane_adds;
    for v in 0..solver.x.len() {
        let terms = &adds.vertex_terms[adds.vertex_start[v]..adds.vertex_start[v + 1]];
        let want: Vec<(u32, u8)> = solver.membranes.iter().enumerate()
            .flat_map(|(t, (tri, _))| (0..3u8).filter(move |&k| tri[k as usize] as usize == v).map(move |k| (t as u32, k)))
            .collect();
        assert_eq!(terms, want.as_slice());
    }
}
```

- [ ] **Step 3: Run it and see it fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim each_vertex_lists` Expected: compile error, no field `membrane_adds`.

- [ ] **Step 4: Implement**

Build `MembraneAdds` from `membranes` and `membrane_slots`. Inside `membrane.add`, in tasks: each vertex adds its listed gradients and diagonal blocks in list order (gradient and diagonal zipped by vertex); each stored block adds its listed off-diagonal blocks, transposed where marked, in list order. Every destination keeps its earlier value (inertia, contact, pins) and receives its membrane terms in triangle order, so the oracle test still passes.

- [ ] **Step 5: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` Expected: `test result: ok`, 0 failed (`assembly_matches_the_element_loop` and the pool test included).

- [ ] **Step 6: Profile, record, commit**

Profile the large scene (tag `adds-large`); append `### Adding by destination` to the Record with the means of `membrane.add`, `assemble`, `solver.step` before (Task 6) and after.

```bash
git add src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/linear.rs src/seamwright-sim/src/solver/tests/parallel.rs docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Add the membrane terms by destination in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 8: Run the preconditioner sweeps by levels (conditional)

Built only when Task 6's Record line says "build" (the large scene's levels hold 256 rows or more on average). Otherwise this task ends at Step 1 and Task 9 applies.

**Files:**
- Modify: `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/linear/tests.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md`

**Interfaces:**
- Consumes: `BlockPattern`'s row lists, `SymmetricGaussSeidel`, `sweeps_oracle`, `grid_matrix`, `in_pools`.
- Produces: `pub(crate) struct Levels { start: Vec<usize>, rows: Vec<u32> }` (level k holds `rows[start[k]..start[k + 1]]`, ascending); `BlockPattern` fields `forward: Levels` (a row's level is one more than the highest level among its lower neighbours, 0 with none) and `backward: Levels` (the same over upper neighbours), built in `BlockPattern::new`.

- [ ] **Step 1: Read the condition**

Read the "Sweeps by levels" line of the Record. "not built": stop here.

- [ ] **Step 2: Write the tests**

```rust
#[test]
fn each_row_of_a_level_reads_only_rows_of_earlier_levels() {
    let p = &grid_matrix().pattern;
    let level_of = |levels: &Levels| {
        let mut of = vec![0usize; p.vertices];
        for k in 0..levels.start.len() - 1 {
            for &row in &levels.rows[levels.start[k]..levels.start[k + 1]] { of[row as usize] = k; }
        }
        of
    };
    let (forward, backward) = (level_of(&p.forward), level_of(&p.backward));
    for row in 0..p.vertices {
        assert!(p.lower[p.lower_start[row]..p.lower_start[row + 1]].iter().all(|e| forward[e.0 as usize] < forward[row]));
        assert!(p.upper[p.upper_start[row]..p.upper_start[row + 1]].iter().all(|e| backward[e.0 as usize] < backward[row]));
    }
}

#[test]
fn the_level_sweeps_give_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let (matrix, r) = (grid_matrix(), grid_vector());
        let mut z = vec![DVec3::ZERO; r.len()];
        SymmetricGaussSeidel::new(&matrix).apply(&r, &mut z);
        vector_bits(&z)
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}
```

- [ ] **Step 3: Run them and see the level test fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim level` Expected: compile error, no type `Levels`.

- [ ] **Step 4: Implement**

Build both `Levels` in `BlockPattern::new`. `apply`: for each forward level in order, compute its rows' new values in tasks into a buffer (each row with today's expression and today's ascending order over its lower entries), then copy the buffer into `z` on the calling thread; then the same over the backward levels with today's backward expression. A row reads only rows of earlier levels, which are final, so each value is today's.

- [ ] **Step 5: Run the package tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` Expected: `test result: ok`, 0 failed (`the_sweeps_match_the_sweeps_over_lists_built_on_each_call` included).

- [ ] **Step 6: Profile, record, commit**

Profile the large scene (tag `levels-large`); append `### Sweeps by levels` to the Record with the means of `linear.precondition`, `linear.solve`, `solver.step` before and after.

```bash
git add src/seamwright-sim/src/linear.rs src/seamwright-sim/src/linear/tests.rs docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Run the preconditioner sweeps level by level in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 9: A Gauss-Seidel preconditioner over a colouring (conditional, measured, own commit)

Considered only when Task 8 was not built and the sweeps take more than a quarter of a step in the large scene. It is a different preconditioner: every solve takes another path and results move within the solver's tolerance. It is kept only if every solver test passes unchanged and the large scene's step is at least a fifth faster.

**Files:**
- Modify: `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/linear/tests.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md`; `docs/PLAN.md` (only if not kept)

**Interfaces:**
- Consumes: `BlockPattern`'s row lists, `SymmetricGaussSeidel`, `grid_matrix`, `grid_vector`, `in_pools`.
- Produces: `BlockPattern` fields `colours: Vec<Vec<u32>>` (the rows of each colour, ascending; the colouring is greedy in row order: each row takes the smallest colour none of its neighbours has), and per row two lists of `(u32, usize, bool)` entries (column, index into blocks, whether the stored block is transposed) by ascending column: `earlier_start`/`earlier` (neighbours of a smaller colour) and `later_start`/`later` (of a larger colour).

- [ ] **Step 1: Read the condition**

Task 8 was not built, and in the latest large-scene profile in the Record `total(linear.precondition) / total(solver.step)` is above 1/4. Append `### Preconditioner over a colouring` to the Record with that ratio. If it is 1/4 or less, write "not built" there, commit the Record (`git commit -m "Record the share of the preconditioner sweeps in a step"` with the trailer line) and stop.

- [ ] **Step 2: Write the tests**

```rust
#[test]
fn no_two_rows_of_one_colour_share_a_block() {
    let p = &grid_matrix().pattern;
    let mut colour = vec![usize::MAX; p.vertices];
    for (c, rows) in p.colours.iter().enumerate() {
        for &row in rows { colour[row as usize] = c; }
    }
    assert!(colour.iter().all(|&c| c != usize::MAX));
    assert!(p.pairs.iter().all(|&(i, j)| colour[i as usize] != colour[j as usize]));
}

#[test]
fn the_colour_sweeps_give_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    let runs = in_pools(|| {
        let (matrix, r) = (grid_matrix(), grid_vector());
        let mut z = vec![DVec3::ZERO; r.len()];
        SymmetricGaussSeidel::new(&matrix).apply(&r, &mut z);
        vector_bits(&z)
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}
```

Remove `the_sweeps_match_the_sweeps_over_lists_built_on_each_call` and `sweeps_oracle`: they pin the row-order sweeps this preconditioner replaces.

- [ ] **Step 3: Run them and see them fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim colour` Expected: compile error, no field `colours`.

- [ ] **Step 4: Implement**

Algorithm: block symmetric Gauss-Seidel on the multicolour ordering (Saad 2003, "Iterative Methods for Sparse Linear Systems", 2nd edition, section 12.4). Forward: for each colour in ascending order, each of its rows computes `inverse[i] * (r[i] - sum over earlier entries of block * z[j])` in tasks into a buffer, copied into `z` on the calling thread. Backward: colours in descending order, each row `z[i] - inverse[i] * sum over later entries of block * z[j]`, buffered the same way. Update the `linear` module doc's preconditioner sentence to this method and its source.

- [ ] **Step 5: Run every solver test**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`
Expected for keeping: `test result: ok`, 0 failed, with no test changed but the two removed in Step 2.

- [ ] **Step 6: Commit it on its own**

```bash
git add src/seamwright-sim/src/linear.rs src/seamwright-sim/src/linear/tests.rs
git commit -m "Precondition over a colouring of the vertices, rows of a colour in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

- [ ] **Step 7: Profile and decide**

Profile the large scene (tag `colour-large`). Kept when Step 5 passed and the mean of `solver.step` is at most 0.8 times the latest recorded large-scene mean. Record both means, the mean conjugate gradient iterations per solve before and after, and "kept" or "reverted".
- Kept: commit the Record.
- Not kept: `git revert --no-edit HEAD` (a new commit; history is not rewritten), then add to `docs/PLAN.md` under "Milestone 9: GPU solver and cloth self-collision", beside the open choice of the GPU solver method: `- Weigh the multicolour Gauss-Seidel preconditioner for the CPU solver with the GPU solver method; its numbers are in the record of docs/superpowers/specs/2026-12-14-threading-design.md.`. Commit the Record and the roadmap line.

---

### Task 10: Close: documents, skills and the closing profile

**Files:**
- Modify: `.claude/skills/seamwright-codebase-sim/SKILL.md`, `.claude/skills/seamwright-codebase-prof/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md`
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/superpowers/specs/2026-12-14-threading-design.md`

**Interfaces:**
- Consumes: everything built; the Record.

- [ ] **Step 1: Closing profile**

Profile both scenes with the final code (tags `after-small`, `after-large`); append `### After the solver work` to the Record with the rows of Task 1 Step 9 for both scenes beside the "before" values.

- [ ] **Step 2: Update the sim skill**

In `.claude/skills/seamwright-codebase-sim/SKILL.md`: the opening paragraph names `rayon` (the global pool) among the crate's dependencies; the Solver seam names `BlockPattern` (pairs and row lists, built once per solver and shared by `Arc`), `BlockSlot` and the stored slots of membranes, hinges and cloth pins, the membrane buffer `MembraneTerms`, and which loops run in tasks (with the conditional ones that were built); the scope list adds `membrane.compute`, `membrane.add`, `linear.setup`, `linear.multiply`, `linear.precondition`; the invariant "Deterministic stepping" states the parallel-loop rule in place of "nothing threaded"; the tests list names `solver/tests/parallel.rs` (oracles of today's loops and the pool tests) and the oracle and pool tests in `linear/tests.rs`. Each claim checked against the code. Run `wc -c .claude/skills/seamwright-codebase-sim/SKILL.md`; expected under 20000.

- [ ] **Step 3: Update the prof and core skills**

Prof skill, "Wrapping code": code that runs in a task opens no scope; a parallel loop is one scope on the thread that asked for it. Core skill, "Invariants every change keeps", a new item 12: a parallel loop's result does not depend on the number of workers (the rule of `docs/design/ARCHITECTURE.md` section 2). `wc -c` both; expected under 20000.

- [ ] **Step 4: Update the roadmap**

In `docs/PLAN.md`, replace the section "Threading design" and its three items with:

```markdown
## Threading

- Build the render thread: it turns each scene into the 3D view's vertex data in tasks and writes it into GPU buffers of its own; the window thread draws the newest finished set.
- Move meshing a piece, starting and stopping a run, and saving a project off the window thread, as jobs whose results the window thread picks up at the start of a later frame.
```

Run `pnpm lint:doc-sync`; expected exit 0.

- [ ] **Step 5: Append to the work log**

Append to `docs/HISTORY.md` a section `## <date> — The solver step in tasks`, the date from `date +%Y-%m-%d`: the loops that run in tasks, the conditional steps built or not with their measured ratios, the new dependency `rayon` with the crates it brings into `Cargo.lock` (read from the diff of `Cargo.lock`), and the large scene's mean `solver.step` before and after with the machine and build they were measured on. Earlier content is not touched.

- [ ] **Step 6: Run the push tier and commit**

Run: `pnpm gate:push` Expected: exit 0.

```bash
git add .claude/skills/seamwright-codebase-sim/SKILL.md .claude/skills/seamwright-codebase-prof/SKILL.md .claude/skills/seamwright-codebase-core/SKILL.md docs/PLAN.md docs/HISTORY.md docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Record the solver step in tasks in the skills, the roadmap and the work log" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

A commit after the green `pnpm gate:push` invalidates its receipt: run `pnpm gate:push` again after this commit before any push. Pushing is the calling session's call.
