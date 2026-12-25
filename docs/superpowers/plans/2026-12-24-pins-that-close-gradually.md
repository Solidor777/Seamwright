# Pins That Close Gradually Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to run this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

Execution method: parallel

**Goal:** Every pin closes its gap at 250 mm per second, and a pin has one strength and a split in place of two strengths.

**Architecture:** Each pin's spring gets a rest length that shrinks from the gap it finds to zero; a pin between cloths also gets a fading sideways guide that sets each side's share of the travel. The pin stores the pull it ended with, so a later run starts from the same rest length. The document holds `strength`, `split` and a hidden `pull`; section `sim` goes to version 3.

**Tech Stack:** Rust, glam, egui. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-24-pins-that-close-gradually-design.md`

## Global Constraints

- The user asked for pins that close gradually at 250 mm per second, with one strength and a split replacing the two strengths of a pin between cloths.
- Values: closing speed 0.25 m/s of simulated time; strength 0 to 100,000 N/m, default 1,000; split 0 to 100 percent, default 50; pull in newtons, default 0; guide only where the horizontal part of the starting gap is at least 1 mm; guide fade 0.25 s; section `sim` version 3.
- No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Run cargo as `node scripts/limited-cargo.mjs cargo <args>`.
- Run only your task's tests, listed in the task. The whole-branch review and the full gate happen once, after the last task.
- No lint suppression of any kind, and no dead code. Test bodies live in sibling files. Every item has a doc comment, and every documented public function has a usage example.
- Comments, assert messages and test names are in the present tense and hold no date, task or document name, or history. Line 1 of a new source file is `// SPDX-License-Identifier: GPL-3.0-only`.
- No absolute local paths in any tracked file. Commit with the repository's own git identity (a noreply address); end each message with `Co-Authored-By: Claude <noreply@anthropic.com>` and no session link. No hook bypass.
- In a new worktree run `pnpm install --frozen-lockfile --ignore-scripts` before the first commit, or the commit hook fails.

## Review Focus

Each line has a test in the task named.

1. The strength of a pin is raised while cloth hangs from it: the sag is taken up gradually, not in one step (Task 2).
2. Cloth with a stored pull was moved away since the last run: the new distance closes gradually (Task 2).
3. A pin is added while Simulate runs: the earlier pins keep their pull (Task 3).
4. Animation mode, at half the time step: a 300 mm pin still takes 1.2 s of simulated time (Task 2).
5. Two pins pull one spot toward places apart: the run still goes to sleep (Task 2).

## Scenes whose pins start with a gap

A pin with no gap at the start is unaffected (every clamp made by `piece` and `level_piece` in the solver tests). These scenes have a gap, so their pins now close gradually:

| File (`src/seamwright-sim/src/solver/tests/`) | Scene |
|---|---|
| `pins.rs` | the far pin (300 mm), the sphere pin (58 mm), the pin below the floor (98 mm), the pins between cloths |
| `pull.rs` | every pin between cloths, including the zero-strength `side_scene` |
| `layers.rs` | the pressing scene (11 mm, clamp strength), the pair-stiffness scene |
| `card.rs` | the two hung squares (pin between cloths at clamp strength) |
| `parallel.rs` | the assembly scene |
| `src/seamwright-ui/src/view3d/tests/pins.rs` | a pin added while simulating (190 mm) |

## Lanes

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| 1 Document | `src/seamwright-doc/**` | none | - | pins | phase end | no |
| 2 Solver | `src/seamwright-sim/src/{energy,solver}/**`, `cloth_solver.rs`, `place.rs`, `scene/tests.rs`, `worker/tests.rs`, `src/seamwright-ui/src/app/tests/cloth_solver.rs` | graphics card (card tests) | - | pins | phase end | no |
| 3 Connect | `src/seamwright-sim/src/` (`place.rs`, `sim_mod`, `worker.rs`, `control.rs` and tests), `src/seamwright-ui/**` | none | 1, 2 | pins | phase end | no |
| 4 Documents and readings | `docs/OPEN_BUGS.md`, `docs/CLOSED_BUGS.md`, `.claude/skills/**` | a quiet machine (timing) | 3 | pins | phase end | no |

No plan stops.

Tasks 1 and 2 run at the same time and share no file. **Land Task 2 first**: it builds and passes against the old document crate. Once Task 1 lands, only `seamwright-doc` and the `seamwright-sim` library build; the simulation tests and the interface crate build again when Task 3 lands. The run after wave 1 is therefore `cargo test -p seamwright-doc` alone.

Names that cross lanes:

| From | Name | Type and unit |
|---|---|---|
| 1 | `cloth::PinView::split_percent` | `f64`, percent 0 to 100 |
| 1 | `cloth::PinView::pull_n` | `f64`, newtons |
| 1 | `Unit::Newton` | symbol `N` |
| 2 | `SimPin::split` | `f64`, fraction 0 to 1 |
| 2 | `SimPin::pull_n` | `f64`, newtons |
| 2 | `ClothSolver::pin_pulls_n(&self)`, `Solver::pin_pulls_n(&self)` | `Vec<f64>`, newtons, scene pin order |

---

### Task 1: Document - one strength, a split and the pull

**Request served:** pins with one strength and a split in place of two strengths, whose pull is kept between runs.

**Files** (all under `src/seamwright-doc/src/`):
- Modify: `value.rs`, `native/values.rs`, `cloth/mod.rs`
- Test: `cloth/tests.rs`, `native/tests/cloth.rs`, `value/tests.rs`

**Interfaces - Produces:**
- `Unit::Newton`: `symbol()` is `"N"`; its key in a stored value is `"n"` (`{"n": 2.5}`).
- `PinView { piece, anchor, to, at, strength_n_m: f64, split_percent: f64, pull_n: f64 }`; `values()` returns 7 values.
- `cloth::DEFAULT_PIN_SPLIT_PERCENT: f64 = 50.0`, `cloth::MAX_PIN_SPLIT_PERCENT: f64 = 100.0`, `cloth::SECTION_VERSION = 3`.

- [ ] **Step 1: Write the failing tests**

In `cloth/tests.rs`: give the round-trip pin `split_percent: 25.0, pull_n: 2.5`; `pin_on` builds split 50, pull 0; the applicability assertion reads `applies_to("split")`. Rename and change:

```rust
// a_pin_reads_its_target_point_strength_split_and_pull
assert_eq!((view.strength_n_m, view.split_percent, view.pull_n), (250.0, 25.0, 2.5));
// a_pin_without_a_target_reads_as_a_space_pin_at_the_default_strength_and_split
assert_eq!((view.strength_n_m, view.split_percent, view.pull_n), (1000.0, 50.0, 0.0));
// a_pin_accepts_strength_and_split_at_both_ends_of_their_ranges
//   strength 0.0 and 100_000.0, split 0.0 and 100.0 each read back unchanged
// a_pin_strength_or_split_outside_its_range_is_refused
//   strength -1.0 and 100_001.0, split -1.0 and 101.0 are each refused on insert
```

In `native/tests/cloth.rs`: `draped_editor` gives its pins `split_percent: 25.0, pull_n: 2.5` (so the round trip covers the `n` key). The version-one test asserts split 50 and pull 0. Add `version_two_catalog()` beside `version_one_catalog()` (section `sim` at version 2; a `sim.pin` kind with `strength` and `target_strength`) and:

```rust
// a_version_two_file_opens_each_pin_with_one_strength_and_a_split
// (strength, target_strength) stored -> (strength_n_m, split_percent) opened
let cases = [(200.0, 600.0, 200.0, 50.0), (5.0, 1000.0, 5.0, 50.0)];
// per case: assert_eq!((view.strength_n_m, view.split_percent, view.pull_n), (strength, split, 0.0));
```

- [ ] **Step 2: Run to verify they fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-doc`
Expected: the test build fails on the missing fields.

- [ ] **Step 3: Add `Unit::Newton`**

The variant in `value.rs` ("A force in newtons"), its `symbol` arm, and the write and read arms in `native/values.rs`. Add it to any test in `value/tests.rs` that lists the units.

- [ ] **Step 4: Change the pin kind and view (`cloth/mod.rs`)**

| Parameter | Label | Type | Default |
|---|---|---|---|
| `strength` | `Strength` | the present strength type | 1,000 N/m |
| `split` | `Split on piece (%)` | `Number`, `Unit::Dimensionless`, 0 to 100 | 50 |
| `pull` | `Pull` | `ParamType::Any` | `Value::Number { value: 0.0, unit: Unit::Newton }` |

`target_strength` is removed. `split` applies only while `to` refers to a piece (`applies_to_piece`). All three stay in the `Pin` group, after `at`. `ParamType::Any` is what keeps `pull` out of the property panel: the panel lists editable types only. `PinView::read` refuses a `pull` that is not a number in `Unit::Newton`. The split is the share of the gap the held piece travels. Rewrite the module doc's sentence on strengths.

- [ ] **Step 5: Extend `migrate_section`**

Its signature stays. For every stored `sim.pin` of a version before 3: keep the `held` to `at` rename and `strength`, and remove `target_strength`. `split` and `pull` take their defaults.

- [ ] **Step 6: Run to verify they pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-doc` and `cargo fmt --all`
Expected: all pass.

- [ ] **Step 7: Commit**

`git add src/seamwright-doc` then `git commit -m "Store one strength, a split and the pull of a pin"` with the trailer. Other crates do not build against this change alone.

---

### Task 2: Solver - pins that close gradually

**Request served:** pins that close gradually at 250 mm per second, with one strength and a split.

**Files** (under `src/seamwright-sim/src/` unless noted):
- Create: `solver/closing.rs`, `solver/tests/closing.rs`
- Modify: `energy/pin.rs`, `energy/mod.rs`, `solver/mod.rs`, `cloth_solver.rs`, `place.rs`
- Test: `energy/pin/tests.rs`, `solver/tests/{mod,pins,pull,parallel,card,layers}.rs`, `scene/tests.rs`, `worker/tests.rs`, `src/seamwright-ui/src/app/tests/cloth_solver.rs`

**Interfaces - Produces:**
```rust
pub struct SimPin {
    pub corners: [u32; 3],
    pub weights: DVec3,
    pub goal: PinGoal,
    pub strength_n_m: f64, // one value for both sides
    pub split: f64,        // fraction 0..1 of the gap the held point travels; cloth goals only
    pub pull_n: f64,       // newtons kept from an earlier run
}
// required method of ClothSolver, and on Solver as pub(crate): newtons, scene pin order, as pin_sides
fn pin_pulls_n(&self) -> Vec<f64>;
```
`place::resolve` fills `split: 0.5, pull_n: 0.0`; the stored values are connected to it by separate work, so do not read new `PinView` fields here.

**Behaviour (from the spec):**
- Rest length `L` per pin, metres. When the solver is built (after sides are chosen): `L = max(0, gap - T / k)`, with `T = pull_n`, `k` the strength, `gap = |g|`; `L = gap` when `k = 0`.
- At the start of each step, before anything reads the pin: `L = max(0, min(L, gap) - 0.25 * h)`, `h` the time the step is to cover (`step_time_s`).
- `g`: for a pin between cloths, held point less target point less the collision thickness along the target's normal on the held side, at the positions being solved; else held point less its place (`goal_place` of the point goal, metres, constant for a run).
- Guide, pins between cloths only: `d` = unit horizontal part of `g` at the build; no guide when that part is under 1 mm or `L` is 0. With `a` the held point, `b` the target point, `s` the split, `c = (1 - s) a + s b`: energy `k_g ((c - c0) . d)^2 / 2`, `c0` the value of `c` at the build. `k_g = k` while `L > 0`; in every step whose `L` is 0 the faded time grows by `h` and `k_g = k * max(0, 1 - faded / 0.25)`; at 0.25 s the guide is dropped.
- At the end of each step the pin's pull is `max(0, k (|g| - L))`; before the first step it is the `pull_n` it was given.
- `is_settled` is false while any pin has `L > 0` or a guide.

- [ ] **Step 1: Write the failing tests**

`energy/pin/tests.rs` (keep the two `PinSpring` tests with rest length 0; change the cloth tests to the new fields, with a rest length above 0 among their cases, and rename the equal-strength one `the_pull_forces_on_the_vertices_sum_to_zero_and_so_do_their_moments`):

```rust
// a_spring_with_a_rest_length_has_the_derivatives_of_its_energy: rest = half the gap;
//   gradient and hessian match central differences to 1e-5 * strength.
// a_spring_shorter_than_its_rest_length_keeps_only_the_matrix_along_the_gap: rest = twice the gap;
//   each block equals k * w_a * w_b * n n^T to 1e-9 * k.
// the_guide_has_the_derivatives_of_its_energy: pull strength 0, guide strength 1000, split 0.25,
//   with and without shared vertices; gradient and hessian match central differences.
```

`solver/tests/closing.rs` (register `mod closing;` in `solver/tests/mod.rs`; all Normal unless said; "gap" is the distance of the held point from its place; call `assert_clean_step` after each step of the two-piece scenes):

```rust
// Scene S: a 100 mm square hung in XY with its lowest edge at y = 500; its top middle vertex
// pinned to a point straight above it.
// a_pin_300_mm_away_closes_in_1_2_seconds: S at 1,000 N/m, place 300 mm above.
for (settings, per_second) in [(SolverSettings::NORMAL, 240), (SolverSettings::ANIMATION, 480)] {
    // after 1.00 s: (45.0..55.0).contains(&gap_mm)
    // after 1.15 s: gap_mm > 8.0
    // after 1.25 s: gap_mm < 1.0
}
// a_pin_whose_cloth_moved_closes_the_new_distance_gradually: S at 5 N/m, pull_n 0.05, place 100 mm above.
//   after 48 steps: gap_mm > 25.0; after 240 steps: gap_mm < 10.0

// a_run_does_not_settle_while_a_pin_is_closing_or_its_guide_fades:
//   level_piece(100, 100, 0, 0, true) and level_piece(100, 100, 150, 0, true); a pin of strength 0
//   from the middle of the second to the middle of the first (closes in 144 steps, fades in 60).
//   the second piece takes object id 2; settled_at(n) is is_settled() after n steps
assert!(!settled_at(130)); assert!(!settled_at(180)); assert!(settled_at(230));

// a_pair_on_the_floor_closes_its_pins_flat_and_by_its_split:
//   level_piece(300, 2.0, 0, 0, false) under level_piece(300, 3.8, 0, 0, false) (object id 2), 30 pins of split 0.25 from
//   pattern (20 + 50 * (i % 5), 25 + 50 * (i / 5)) of the upper to that point + (60, 0) of the
//   lower; 240 steps.
//   share = held travel in x / (held travel - target travel in x), means over the pins
assert!((0.22..0.28).contains(&share));
//   every pin: horizontal distance held point to target point < 1.0 mm
//   each piece: max y - min y < 6.0 mm

// a_falling_pair_closes_its_pins_flat_and_level_with_a_free_pair:
//   the same pins at split 0.5, squares at 10,000 and 10,001.8 mm; 240 steps, beside the same
//   scene with no pins.
//   mass centre y differs from the free pair's by < 1.0 mm
//   every pin: horizontal distance < 1.0 mm; each piece: max y - min y < 15.0 mm

// Scene W: a 300 mm square hung in XY from y = 600, pinned where they start at its two top
// corners by point pins of 5 N/m; stepped until settled (limit 4800 steps).
// a_weak_pin_rests_and_a_new_solver_leaves_the_cloth_where_it_is:
//   each pin_pulls_n() > 0 and each gap_mm > 2.0; a second solver built from positions_mm(), the
//   same places and pull_n = the pulls, 240 steps: every vertex moves < 0.5 mm
// a_stronger_strength_takes_up_the_sag_gradually:
//   W rebuilt the same way at 100 N/m: after 1 step each corner moved < 2.0 mm; after 120 steps
//   each gap_mm < 2.0

// two_pins_that_pull_one_spot_apart_let_the_run_settle: S with two default pins on the top
//   middle vertex, to places 50 mm to its left and to its right.
assert!(steps_to_settle(&mut solver, 2400).is_some()); // each gap_mm in 49.0..51.0
```

Changes to existing tests:

| Test | Change |
|---|---|
| `vertex_pin` (helper) | `vertex_pin(mesh, vertex, goal, strength_n_m)`, split 0.5, pull 0; `cloth_pin` helpers and struct literals follow |
| `pins.rs` sphere pin | add: after 24 steps the held point is still > 20 mm from its place |
| `pull.rs` two-strength tests (equal strengths pulls both; ten times weaker target; target strength 0; held strength 0) | cut, with the helpers only they use: a pin has one strength, and both sides moving is covered by the floor pair test |
| `pull.rs` point pin ignores target strength | becomes `a_pin_to_a_point_does_not_read_its_split`: splits 0 and 1 give bit-equal positions |
| `pull.rs` lying squares fall as the free pair | compare only the y of the mass centres (the guide is an outside sideways force); keep the time-accounting assertions; rewrite the pass comment |
| `pull.rs` `side_scene` helpers | the pin's aim is `pull.held.point(x) - pull.gap(x)` in place of the step's stored place |
| `layers.rs` pressing scene | `pull_n = CLAMP_N_M * 0.011`, a pin already closed (rest length 0), so the step still presses at once |
| `parallel.rs` plain-loop assembly | uses the new `gradient(x)` and `hessian(x)` |
| `scene/tests.rs`, `worker/tests.rs`, the interface crate's `Failing` solver | new `SimPin` fields; `Failing` forwards `pin_pulls_n` |

Keep every other test and its limits, and `unchanged.rs` without any edit. A settle step limit may grow by its pin's closing time (gap / 250 mm/s, in steps); report any other limit that fails instead of changing it.

- [ ] **Step 2: Run to verify they fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- --skip timed_ solver:: energy::`
Expected: the test build fails on the missing fields.

- [ ] **Step 3: Implement the energies (`energy/pin.rs`)**

`PullStep`, the excess springs, `held_n_m` and `target_n_m` are removed.

```rust
pub(crate) struct PinSpring { pub(crate) held: ClothSpot, pub(crate) place_m: DVec3,
    pub(crate) strength_n_m: f64, pub(crate) rest_m: f64 }
// gap(x) -> DVec3; energy(x) -> f64; gradient(x) -> [(u32, DVec3); 3]; hessian(x) -> Vec<(u32, u32, DMat3)>
pub(crate) struct Guide { pub(crate) direction: DVec3, pub(crate) split: f64,
    pub(crate) start_m: f64, pub(crate) strength_n_m: f64 }
pub(crate) struct ClothPull { pub(crate) held: ClothSpot, pub(crate) target: ClothSpot,
    pub(crate) strength_n_m: f64, pub(crate) thickness_m: f64, pub(crate) side: f64,
    pub(crate) rest_m: f64, pub(crate) guide: Option<Guide> }
// gap(x) -> DVec3; energy(x) -> f64; gradient(x) -> Vec<(u32, DVec3)>;
// hessian(x) -> Vec<(u32, u32, DMat3)>, upper triangle over the rows of the gap's derivative;
// guide_value(x, split, direction) -> f64: direction . ((1 - split) a + split b), metres
```

A rest length of 0 takes the plain forms exactly, so a closed pin computes the same bits as a spring with no rest length:

```rust
/// Spring energy over the strength k: |g|^2 / 2, or (|g| - rest)^2 / 2.
fn spring_energy(gap: DVec3, rest_m: f64) -> f64 {
    if rest_m == 0.0 { return 0.5 * gap.length_squared(); }
    let over = gap.length() - rest_m;
    0.5 * over * over
}
/// The derivative of the energy by g, over k.
fn spring_pull(gap: DVec3, rest_m: f64) -> DVec3 {
    if rest_m == 0.0 { return gap; }
    gap - rest_m * gap.normalize_or_zero()
}
/// The second derivative by g over k, made positive semi-definite.
fn spring_matrix(gap: DVec3, rest_m: f64) -> DMat3 {
    if rest_m == 0.0 { return DMat3::IDENTITY; }
    let n = gap.normalize_or_zero();
    let along = DMat3::from_cols(n * n.x, n * n.y, n * n.z);
    along + (DMat3::IDENTITY - along) * (1.0 - rest_m / gap.length()).max(0.0)
}
```

Point pin: gradient `held.shares(k * spring_pull)`, block (a, b) `spring_matrix * (k w_a w_b)`. Cloth pin, over the rows `(vertex, J)` that `gap_rows` returns: gradient `J^T (k spring_pull)`, block `J_a^T (k spring_matrix) J_b`. The guide adds to the same rows, so the matrix pattern does not change:

```rust
// per row vertex: the sum of (1 - split) * held weight and split * target weight at that vertex
let value = self.guide_value(x, guide.split, guide.direction) - guide.start_m;
// gradient[row a] += guide.strength_n_m * value * w[a] * guide.direction
// block (a, b)    += outer(direction, direction) * (guide.strength_n_m * w[a] * w[b])
```

Rewrite the module doc and the list in `energy/mod.rs`.

- [ ] **Step 4: Implement the closing (`solver/closing.rs`, `solver/mod.rs`)**

`SolverPin { force: PinForce, split: f64, faded_s: f64, pull_n: f64 }`; drop its `goal`, and `StepData::places`, once nothing reads them. In `closing.rs`:

```rust
pub(super) const CLOSING_SPEED_M_S: f64 = 0.25;
pub(super) const GUIDE_FADE_S: f64 = 0.25;
pub(super) const GUIDE_LEAST_GAP_M: f64 = 0.001;
impl SolverPin {
    pub(super) fn start_closing(&mut self, x: &[DVec3]);        // after choose_sides at the build
    pub(super) fn close(&mut self, x: &[DVec3], step_s: f64);   // after choose_sides, before step_data
    pub(super) fn is_closing(&self) -> bool;
    pub(super) fn record_pull(&mut self, x: &[DVec3]);          // after self.x takes the step's result
}
```

The guide is in `ClothPull::hessian`, so `elastic_matrix`, which the barrier stiffness is read from, holds it. Add `pin_pulls_n` to `Solver`, to the `ClothSolver` trait (with an example, like `pin_sides`) and its implementation. In `place.rs` fill the new fields and rewrite the module doc: there is no stronger side.

- [ ] **Step 5: Run to verify they pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- --skip timed_ solver:: energy:: scene:: place:: worker:: cloth_solver::`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui cloth_solver`, then `cargo fmt --all`
Expected: all pass.

- [ ] **Step 6: Commit**

`git add src/seamwright-sim src/seamwright-ui/src/app/tests/cloth_solver.rs` then `git commit -m "Close pins at 250 mm per second with one strength and a sideways guide"` with the trailer.

---

### Task 3: Connect the stored pin to the run and the panel

**Request served:** one strength and a split as the user's values, and a pin that keeps its pull when Simulate stops and starts again.

**Files:**
- Modify (`src/seamwright-sim/src/`): `place.rs`, `sim_mod/mod.rs`, `worker.rs`, `control.rs`
- Modify (`src/seamwright-ui/`): `src/units.rs`, `src/editors.rs`, `strings/en.json`
- Test: `scene/tests.rs`, `place/tests.rs`, `sim_mod/tests.rs`, `control/tests.rs`; `src/seamwright-ui/src/properties/tests.rs`, `view3d/tests/pins.rs`

**Interfaces - Consumes:**
- `seamwright_doc::cloth::{PinView { strength_n_m, split_percent, pull_n, .. }, DEFAULT_PIN_SPLIT_PERCENT}` (50.0); parameters `split` (`Number`, `Unit::Dimensionless`, 0 to 100) and `pull` (`Value::Number` in `Unit::Newton`); `target_strength` no longer exists.
- `SimPin { .., strength_n_m, split /* 0..1 */, pull_n /* N */ }`; `ClothSolver::pin_pulls_n(&self) -> Vec<f64>`, scene pin order (pieces in turn, each piece's pins in the order `place::resolve_pins` lists them).

- [ ] **Step 1: Write the failing tests**

- `scene/tests.rs`: the literals take the new fields; give one stored pin `split_percent: 25.0, pull_n: 2.0` and expect `split: 0.25, pull_n: 2.0`.
- `place/tests.rs`: new `PinView` fields.
- `sim_mod/tests.rs`: an added pin reads split 50 and pull 0. Resetting a piece sets the pull of every pin that holds it or is pinned to it to 0 in the same undo step, and leaves the pull of a pin between two other pieces.
- `control/tests.rs`, with `sim_session`, `add_rectangle` (100 mm), `add_pin` (in space, 100 mm above the world position of a corner of the piece), `wait_until` (60 s set-up bound):

```rust
// a_run_writes_each_pins_pull_with_the_cloth_in_one_undo_step
//   simulate, wait_until settled, stop
assert_eq!(undo_len(&session), before + 1);
assert!(pin_view(&session, pin).pull_n > 0.0);
assert_eq!(PinView { pull_n: 0.0, ..pin_view(&session, pin) }, view_before);
//   undo
assert_eq!(pin_view(&session, pin).pull_n, 0.0);
assert!(cloths(&session).is_empty());

// a_pin_added_while_simulating_finds_the_earlier_pins_pull_stored
//   simulate, wait_until settled, add a second pin
assert!(pin_view(&session, first).pull_n > 0.0);
assert_eq!(pin_view(&session, second).pull_n, 0.0);
```

- `properties/tests.rs` (`const SPLIT: &str = "Split on piece (%)"` replaces the target-strength constant; the strength row is `"Strength"`):

```rust
// a_pin_not_on_a_piece_shows_its_split_greyed_out (sphere pin and space pin)
assert!(shell.has(SPLIT)); assert!(!shell.is_enabled(SPLIT));
assert_eq!(shell.field_number(SPLIT), Some(50.0)); assert!(shell.is_enabled("Strength"));
// a_pin_on_a_piece_takes_a_typed_split
shell.enter_value(SPLIT, "25");
assert_eq!(value_of(&shell, pins[0], "split"), Value::Number { value: 25.0, unit: Unit::Dimensionless });
assert_eq!(undo_len(&shell), steps + 1);
// a_mixed_selection_greys_out_the_row_unless_it_applies_to_all: on SPLIT
// rows_the_user_can_never_edit_are_not_shown: add
assert!(shell.has("Strength")); assert!(!shell.has("Pull"));
```

- `view3d/tests/pins.rs` (and its module doc): every two-strength assertion becomes strength and split. Typing 500 in `Strength` leaves split 50; typing 25 in the split sets `split_percent` 25; typing 0 in either sets it in one undo step; strength holds -1 to 0 and 200000 to 100,000; split holds -1 to 0 and 200 to 100. The selected pin shows `Strength` with `1000.000 N/m` and `Split on piece (%)` with `50.000`.

- [ ] **Step 2: Run to verify they fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- --skip timed_ control:: place:: scene:: sim_mod::`
Expected: the test build fails on `target_strength` and the missing `pin_pulls_n` field.

- [ ] **Step 3: Implement**

- `place::resolve`: `split: pin.split_percent / 100.0`, `pull_n: pin.pull_n`.
- `sim.reset` in `sim_mod/mod.rs`: with the cloth of the pieces it resets, set `pull` to 0 N on every pin whose held or target piece is among them, so a pin that was held back does not pull at full strength at once.
- `add_pin` in `sim_mod/mod.rs`: insert `split` at its default and `pull` at 0 N; no `target_strength`.
- `Snapshot` (`worker.rs`): `pub pin_pulls_n: Vec<f64>`, newtons, in the order of `pin_sides`; `snapshot_of` fills it.
- `control.rs`: add `Write::Pull(ObjectId, f64)`. `writes_for` pairs `resolve_pins(document, &cloths, COTTON.thickness_m * 1000.0)`, flattened, with `pin_pulls_n` and pushes a write for each pin whose `SimPin::pull_n` differs; `apply` sets `pull`. A run writes nothing else of a pin, and the writes join the cloth's undo step.
- `units.rs`: `Unit::Newton` converts as it is, shows 3 decimals and the suffix `N`. `editors.rs` `number_speed`: 1.0 per pixel, with the strength unit.
- `en.json`: `param.kind.sim.pin.strength` = `Strength`, `param.kind.sim.pin.split` = `Split on piece (%)`, `param.kind.sim.pin.pull` = `Pull` (every parameter needs a string, shown or not); remove `target_strength`.

- [ ] **Step 4: Run to verify they pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- --skip timed_ control:: place:: scene:: sim_mod:: worker::`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- pins properties:: units:: strings:: cloth_solver`, then `node scripts/limited-cargo.mjs cargo build -p seamwright` and `cargo fmt --all`
Expected: all pass; a search of `src/` for `target_strength` finds only the migration and its tests.

- [ ] **Step 5: Commit**

`git add src` then `git commit -m "Run pins on the stored split and keep their pull between runs"` with the trailer.

---

### Task 4: Readings, bug entries and skills

**Request served:** the documents describe the pins the user asked for, and each pin bug is marked by what is measured.

**Files:**
- Modify: `docs/OPEN_BUGS.md`, `docs/CLOSED_BUGS.md`, `.claude/skills/seamwright-codebase-sim/` (`SKILL.md`, `references/pins.md`, `references/tests.md`), `.claude/skills/seamwright-codebase-doc/SKILL.md`
- Temporary, never committed: `src/seamwright-sim/src/solver/tests/measure.rs` and its `mod measure;` line

**Interfaces - Consumes:** pins close at 0.25 m/s; `SimPin { strength_n_m, split, pull_n }`; test helpers in `solver/tests/mod.rs`.

- [ ] **Step 1: Take the readings**

Write `measure.rs` with one test per row, names starting `measure_`, printing its numbers. Times come from a profile session (`seamwright_prof::start`, the `solver.step` line of the summary), not from a hand timer. Note other load on the machine beside each time.

Run: `node scripts/limited-cargo.mjs cargo test --release -p seamwright-sim --features seamwright-prof/profile --lib measure_ -- --nocapture --test-threads=1`

"Pair" below: two 300 mm squares at 20 mm particle distance, level, 1.8 mm apart, falling from 10,000 mm, Normal; pins from the upper to spots 60 mm to the side on the lower.

| Open entry (first words) | Reading | Move to closed when |
|---|---|---|
| "Two pieces that lie on each other ... crumple into bundles" | pair, 1, 5 and 30 pins at 1,000 N/m, at steps 60 and 240: largest pin opening; each square's bounding box | at step 240 every pin is under 1 mm open in all three, and with 5 and 30 pins each square is within 10 mm of 300 x 300 mm and under 15 mm high (one pin folds a square with or without the guide) |
| "Pieces that lie on each other ... run far slower than real time" | pair with 0, 5 and 30 pins at 1,000 N/m, 240 steps: mean milliseconds a step and Newton iterations | with 5 and with 30 pins a step costs at most 1.5 times the step with none. Give the three figures and the 4.2 ms of real time in the entry |
| "With many cloth-to-cloth pins of 100,000 N/m ... does not fall at the right speed" | pair at 100,000 N/m: 5 pins 480 steps, 12 pins 300 steps, 30 pins 60 and 240 steps; mass centre height less the free pair's; steps x 1/240 s less `time_s` | every run is within 10 mm of the free pair and at most one step (0.0042 s) behind |
| "A piece pressed into another piece by pins of 100,000 N/m can keep moving" | the scene of `a_step_pressing_cloth_through_cloth_runs_on_while_its_moves_are_cut_short` (`layers.rs`) with `pull_n` 0, 600 Fitting steps: `is_settled`, Newton iterations over the last 100 steps, largest vertex move in step 600, `crossing_count` | settled by step 600 with no crossing |
| "A pin between two pieces with unequal strengths pushes the cloth about" | none: a pin has one strength. Evidence: `a_falling_pair_closes_its_pins_flat_and_level_with_a_free_pair` and `a_pair_on_the_floor_closes_its_pins_flat_and_by_its_split` pass | always |

- [ ] **Step 2: Remove the temporary test**

`trash src/seamwright-sim/src/solver/tests/measure.rs` and delete the `mod measure;` line.
Run: `git status --short src`
Expected: no output.

- [ ] **Step 3: Update the bug files**

An entry that meets its condition moves to `docs/CLOSED_BUGS.md` with the cause and the new readings. One that does not stays in `docs/OPEN_BUGS.md`, restated with the new readings in place of the old ones. No other entry changes. `docs/superpowers/specs/2026-12-19-cloth-on-cloth-contact-design.md` describes no second strength and needs no edit.

- [ ] **Step 4: Update the skills**

State what the code does now: in `references/pins.md` replace the two-sided pull and the excess gotcha with the rest length, the guide, the kept pull and when a run writes it, the migration, and what the trial measured as limits (the guide brakes cloth moving along the gap; a sloping gap meets the split in part, a vertical one not at all); in the simulation `SKILL.md` the `SimPin` fields, `energy::pin`, `is_settled` and `solver::closing`; in `references/tests.md` `closing.rs` and the `vertex_pin` signature; in the document `SKILL.md` `SECTION_VERSION` 3, the pin fields, the migration and the applicability example (`split`). Each `SKILL.md` stays under 20,000 characters.
Run: a search of `.claude/skills` for `target_strength`, `PullStep` and `excess`
Expected: no line about pins.

- [ ] **Step 5: Commit**

`git add docs/OPEN_BUGS.md docs/CLOSED_BUGS.md .claude/skills` then `git commit -m "Record the readings of gradual pins and describe them in the skills"` with the trailer. The commit hook's document checks pass.
