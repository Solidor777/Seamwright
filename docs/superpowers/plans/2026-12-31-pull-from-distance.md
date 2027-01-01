# A Pull From the Distance Alone, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development, with the dispatching-sdd-agents skill, to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section and "The law", because an implementer sees only its brief.

Execution method: one task at a time

**Goal:** A seam and a pin pull by the distance of the present step alone, gravity acts on every piece at every step, and nothing of a pull is kept between steps or stored in a document.

**Architecture:** One small type, `PullLaw` in the simulation crate's `energy/pin.rs`, gives the energy, the pull and the matrix of a pin and of a seam's tie from the length of the gap. The solver loses its rest lengths, its sewing phase and its waiting. A run then writes only cloth, so the stored pulls and the "sewn" mark leave the document through two section migrations.

**Tech Stack:** Rust, glam, serde_json, wgpu. No new dependency.

**Spec:** docs/superpowers/specs/2026-12-31-pull-from-distance-design.md

**Why one at a time:** Tasks 1 and 2 change the same files of the simulation crate and its fixtures, and each later task builds on the one before.

## The law

With k the strength (N/m), D = 5 mm, F the far pull (N) and l the length of the gap (m):

```text
cap(l)  = F + max(0, k D - F) * clamp((2 D - l) / D, 0, 1)
P(l)    = min(k l, cap(l))
E(l)    = k l^2 / 2                                          while k l <= cap(l)
        = F l - F^2 / (2 k)                                  past that, when k D <= F
        = k D^2 / 2 + k D p + (F - k D) p^2 / (2 D) + F max(0, l - 2 D),  p = clamp(l - D, 0, D),  otherwise
matrix  = identity * k while k l <= cap(l), else identity * P(l) / l
```

The matrix is the secant stiffness, not the second derivative. The pull falls between D and 2 D, so the second derivative is negative there. The secant never rises with l, so the quadratic it gives lies above the energy and a step stays a descent (iteratively reweighted least squares; `energy/pin.rs` already cites Abolmasoumi, Netto and Mili 2021 for it).

A pin, to cloth or to a point, also has the damping c (N s/m), worked out from the length l0 at the start of each step:

```text
c = max(P(l0) / v, 2 sqrt(s m)),  v = 1 m/s,  s = P(l0) / l0 (k while the spring is below its cap)
```

m is the weight of its held piece over gravity and over the number of pins on it. The first term makes the pin's own pull close a far gap at v at most (gravity that helps can take it faster), at any strength and for any number of pins; the second is critical damping of the secant stiffness and calms the last millimetres. Over a step of h seconds it adds c (l - l0)^2 / (2 h) to E, c (l - l0) / h along the gap to the pull and c / h along the gap to the matrix, which stays positive semi-definite because c is fixed during the step and never negative. It is no part of P, so the split does not share it (Baraff and Witkin 1998, "Large Steps in Cloth Simulation"). A tie has none. l0 and h are read anew each step, so nothing is kept. Measured: one pin closes 60 mm in 0.14 to 0.17 s from 100 to 100,000 N/m, and 5 pins over a cube lift the pair to 233 mm at most in the three modes. Accepted cost: falling pieces joined by many pins crumple (two 300 mm squares with 30 pins span 23 to 27 mm). A test asks that a strong pin closes no slower than a default one.

F is 2 weights, counted over everything sewn or pinned together (ruled by the owner): every piece joined by seams or by pins to cloth, directly or through other pieces. For a pin: all of those joined to its own, less the lighter of its own two when it joins two different pieces (`limit_pulls`). For a tie: all of those joined to its seam's pieces, times the tie's length over the seam's length (`ties_of`).

## Global Constraints

Every task's requirements include this section.

- **Request served.** The owner asked for seams whose pull is stronger than gravity, so that cloth being sewn does not float, and for a pin force that is cleared and worked out again each step and capped depending on the distance. The design is docs/superpowers/specs/2026-12-31-pull-from-distance-design.md; read it first.
- **Scope.** No unrequested features, shims or defensive code. No guard against input the product cannot send. No new user parameter and no new base class. If the design contradicts the code, stop that part and report it with a proposed change.
- **Skills first.** Load `seamwright-codebase-core` before reading code, then the skill of each part you touch: `-sim` (`src/seamwright-sim/`), `-sewing` (seams, in every crate), `-doc`, `-cmd`, `-ui`.
- **Cargo** runs from the root of the worktree as `node scripts/limited-cargo.mjs cargo <args> -j 4`; the `-j 4` goes before any `--`. If `node_modules` is missing, run `pnpm install --frozen-lockfile --ignore-scripts` first, or the commit hook fails.
- **Shell.** In a Bash command do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc; a hook blocks them. Use the Grep, Read and Edit tools.
- **Tests.** One test per situation, in sibling files (`<stem>/tests.rs`), never inline. A test that a real-time limit of 10 seconds or less can fail starts with `timed_`. See each new test fail before the code exists. A test this plan keeps must pass with its limits as written here. If it does not, report the number it read; do not widen the limit.
- **Code.** Line 1 of every `.rs` file is `// SPDX-License-Identifier: GPL-3.0-only`. Every item, private ones too, has a doc comment, and a public function has a usage example. Every physical value states its unit; every algorithm cites its source. No lint suppression and no dead code: what loses its last user is deleted, with its imports and helpers. What a doc comment may claim is governed by `.claude/doc-truthfulness-rules.md`.
- **Banned in code, comments, strings and test names:** dates, work-item names or numbers, names of plans or designs, history ("previously", "no longer", "replaces"), source file names and line numbers, proprietary software.
- **Same scene, same result.** Nothing may depend on the clock, on hash order or on the number of threads.
- **Checks before a commit:** the tests the task names, `node scripts/limited-cargo.mjs cargo fmt --all`, and for each changed crate `node scripts/limited-cargo.mjs cargo clippy -p <crate> --all-targets -j 4 -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`. The full check runs once, after the last task, by the calling session.
- **Commits.** The hook runs `pnpm gate:commit`. Never `--no-verify`, and never an edit to a gate, an allowlist or a hook. The message ends with your co-author line and holds no session link. Do not push.
- **Files.** No absolute local path or personal detail in a tracked file. Delete with `trash`, never with a permanent delete. Throwaway files go in `temp/`, readings in `debug/dumps/`; neither is committed.

**Agents.** `seamwright-coder` builds Tasks 1 to 5. One pair, `seamwright-spec-reviewer` and `seamwright-code-reviewer`, reviews the whole branch after Task 5. No model or effort is passed.

**Stops.** The calling session decides with the numbers when: the tube does not close with gravity on (Task 1); a pinned or sewn scene that is kept as a test does not come to rest (Task 1); the card and the processor differ on the sewn scene (Task 3).

## Review Focus

- **A weak pin far from its place:** the cap could make it pull harder than its spring, or drop the cloth it carries. Tests in Task 1: the table's 5 N/m rows and `a_weak_pin_rests_and_a_new_solver_leaves_the_cloth_where_it_is`.
- **Cloth that is stuck:** its pin must neither grow its pull nor keep the run awake. Test in Task 1: `a_pin_that_cannot_close_pulls_the_same_after_1_and_after_5_seconds`.
- **A sewn garment simulated again:** closed seams must not ripple the cloth. Test in Task 1: `a_flat_piece_ripples_only_while_a_seam_of_its_group_is_open`.
- **A file saved with pulls in it:** a value with the unit that is gone must be dropped before it is parsed. Test in Task 2: `a_file_with_stored_pulls_opens_with_its_cloth_pins_and_seams`.
- **The two solvers:** a seam must close the same way on both. Test in Task 3: `the_card_closes_a_seam_as_the_processor_does`.

---

### Task 1: The law in the solver, and runs that write only cloth

**Serves:** design, "The pull", "What a person sees" and the ripple of "Documents".

**Files** (under `src/seamwright-sim/src/` unless another crate is named):
- Modify: `energy/pin.rs`, `energy/mod.rs` (re-export), `solver/mod.rs`, `solver/ties.rs`, `cloth_solver.rs`, `worker.rs`, `control.rs`, `place.rs`, `seams.rs`, `scene.rs` (doc comment), `lib.rs`
- Rename: `solver/closing.rs` to `solver/pin_limits.rs` (only `limit_pulls` and its constant are left)
- Test: `energy/pin/tests.rs`, `solver/tests/{closing,seams,pins,layers,parallel,card,mod}.rs`, `seams/tests.rs`, `place/tests.rs`, `scene/tests.rs`, `control/tests.rs`, `worker/tests.rs`; and in `src/seamwright-ui/src/`: `app/tests/cloth_solver.rs`, `app/tests/sewing_exit.rs`, `view3d/tests/cloth.rs`

**Interfaces.** Produces:

```rust
// energy/pin.rs, in place of Reel
/// The distance up to which a pull is a plain spring, metres; at twice this it is the far pull.
pub(crate) const NEAR_M: f64 = 0.005;
#[derive(Clone, Copy)]
pub(crate) struct PullLaw { pub(crate) strength_n_m: f64, pub(crate) far_n: f64 }
impl PullLaw {
    /// A spring with no far pull: `far_n` is infinite.
    pub(crate) fn plain(strength_n_m: f64) -> PullLaw;
    pub(crate) fn size_n(&self, length_m: f64) -> f64;
    pub(crate) fn energy(&self, gap: DVec3) -> f64;
    pub(crate) fn pull(&self, gap: DVec3) -> DVec3;
    pub(crate) fn matrix(&self, gap: DVec3) -> DMat3;
}
// PinSpring, ClothPull and Tie hold `law: PullLaw` where they held `reel: Reel`.

// solver/pin_limits.rs
pub(super) const FAR_PULL_IN_WEIGHTS: f64 = 2.0;
pub(super) fn limit_pulls(pins: &mut [SolverPin], pieces: &[[usize; 2]], weights_n: &[f64]); // sets law.far_n and uneven_limit_n

// solver/ties.rs
pub struct SimSeam { pub seam: ObjectId, pub ties: Vec<SimTie> }
/// The ties of every seam in scene order.
pub(super) fn ties_of(seams: &[SimSeam], ranges: &[Range<usize>], weights_n: &[f64]) -> Vec<Tie>;
/// A group label for each piece, and the labels of the groups with a tie longer than NEAR_M.
pub(crate) fn open_groups(seams: &[SimSeam], pieces: &[SimPiece]) -> (Vec<usize>, BTreeSet<usize>);
```

`SimPin` loses `pull_n`. `Solver` holds `ties: Vec<Tie>` where it held `seams: Seams`. `SolverPin` keeps only `force`. The trait `ClothSolver` loses `pin_pulls_n` and `seam_runs`; `Snapshot` loses `pin_pulls_n` and `seams`; `SeamRun` goes, also from `lib.rs`. `linked_pairs` stays as it is. The document still has its `pull`, `sewn` and `pulls` values after this task; nothing in a run reads or writes them.

- [ ] **Step 1: Write the failing tests of the law** in `energy/pin/tests.rs`:

```rust
#[test]
fn the_pull_follows_the_distance_for_a_tie_and_for_pins_of_two_strengths() {
    // Pass: with a far pull of 0.2 N, the pull at 0, 2.5, 5, 7.5, 10 and 100 mm is the table's,
    // within 1e-9 N, for a tie that holds 20 mm of seam (3,000 N/m) and pins of 1,000 and 5 N/m.
    let lengths_mm = [0.0, 2.5, 5.0, 7.5, 10.0, 100.0];
    for (strength_n_m, want_n) in [
        (3000.0, [0.0, 7.5, 15.0, 7.6, 0.2, 0.2]),
        (1000.0, [0.0, 2.5, 5.0, 2.6, 0.2, 0.2]),
        (5.0, [0.0, 0.0125, 0.025, 0.0375, 0.05, 0.2]),
    ] {
        let law = PullLaw { strength_n_m, far_n: 0.2 };
        for (length_mm, want) in lengths_mm.into_iter().zip(want_n) {
            let gap = dvec3(0.6, 0.0, 0.8) * (length_mm / 1000.0);
            let pull = law.pull(gap);
            let off = (pull - want * dvec3(0.6, 0.0, 0.8)).length();
            assert!(off < 1e-9, "{strength_n_m} N/m at {length_mm} mm: {pull} N");
        }
    }
}
```

  and `the_pull_is_the_slope_of_its_energy_and_the_matrix_its_secant`: for the strengths 1,000 and 5 N/m with `far_n` 0.2, at gaps of 2, 7 and 60 mm along (0.6, 0, 0.8): the central difference of `energy` with the step `H` along each axis equals `pull` within 1e-6 N, and `matrix(gap) * gap` equals `pull(gap)` within 1e-9 N.
- [ ] **Step 2: Change the other tests of that file.**
  - `spring(offset, strength)` and `pull(held, strength, thickness)` lose their rest length and use `PullLaw::plain`; `cases(thickness_m, far_n)` gives the strengths 700 and 300 N/m with that far pull.
  - The gradient test and the force and moment test run over `cases` with `far_n` infinite and 0.2. The matrix test runs with infinite only, because the secant is not a derivative.
  - `the_split_shares_the_pull_...` expects `force = 700.0 * gap`.
  - Delete `a_spring_with_a_rest_length_has_the_derivatives_of_its_energy`, `a_spring_that_waits_pulls_with_its_limit_...` and `a_spring_shorter_than_its_rest_length_...`.
- [ ] **Step 3: Write or change the solver tests.**

  `solver/tests/closing.rs`:
  - Change `a_pin_on_cloth_that_cannot_follow_waits_with_a_level_pull` to `a_pin_that_cannot_close_pulls_the_same_after_1_and_after_5_seconds`. The scene stays: a clamped 100 mm square, a pin of the default strength from its middle to a point 200 mm above. After 240 and after 1,200 steps the size of the pull, `law.pull(gap)` of the last pin's `PinSpring` at `solver.x`, is within 1 percent of twice the square's weight. Between the two the held vertex moves less than 0.05 mm. The run is settled at the end.
  - Keep `a_weak_pin_rests_and_a_new_solver_leaves_the_cloth_where_it_is` without its pulls: a new solver from the rested positions moves no vertex 0.5 mm in 240 steps, and each corner is more than 2 mm from its place.
  - Change the limits of `a_pair_on_the_floor_closes_its_pins_flat_...`: settled within 480 steps in place of after 240; the points of a pin less than 5 mm apart at the split 1, where one-sided pins may stay up to 4 mm open, and less than 1 mm at 0.25. Pass the limit to `assert_closed_flat`.
  - Keep as they are: `a_falling_pair_closes_its_pins_flat_and_level_with_a_free_pair`, `an_uneven_split_moves_a_falling_pair_...`, `a_pin_to_a_point_closes_when_it_also_carries_a_heavier_piece_...`, `a_pair_over_a_cube_is_not_thrown_...`, `a_pair_over_a_sphere_...`.
  - Delete `a_pin_300_mm_away_closes_in_1_2_seconds`, `a_pin_whose_cloth_moved_closes_the_new_distance_gradually`, `a_run_does_not_settle_while_a_pin_is_closing`, `a_stronger_strength_takes_up_the_sag_gradually` and `two_pins_that_pull_one_spot_apart_let_the_run_settle`, with the helpers only they use.

  `solver/tests/seams.rs`:
  - Change `two_flat_panels_close_into_a_tube_round_a_cone` to `two_flat_panels_close_into_a_tube_round_a_cone_with_gravity_on`:

```rust
    // Pass: after 5 steps the centre of mass is more than 1.5 mm lower (free fall gives 2.5 mm);
    // after 0.5 s every tie is shorter than 2 mm, and after 3 s shorter than 0.5 mm.
    let scene = panels_round_a_cone();
    let mut solver = normal(&scene);
    let start = mass_centre_mm(&solver).y;
    for _ in 0..5 {
        solver.step();
    }
    let fallen = start - mass_centre_mm(&solver).y;
    assert!(fallen > 1.5, "the panels fell {fallen} mm");
    for (time_s, limit_mm) in [(0.5, 2.0), (3.0, CLOSED_MM)] {
        run_until(&mut solver, time_s);
        let widest = widest_mm(&solver, &scene);
        assert!(widest < limit_mm, "a tie is {widest} mm long after {time_s} s");
    }
```

  - Keep the hanging squares, the squares over the cube and the three pieces at a corner, without `all_sewn`.
  - Delete `a_belt_too_short_for_its_post_gets_its_gravity_back`, `a_seam_that_cannot_close_lets_its_cloth_fall` and `a_seam_that_was_sewn_starts_with_gravity`, with `belt`, `squares_held_apart` and `all_sewn`.

  Other files:
  - `solver/tests/pins.rs`: `a_pin_on_a_sphere_holds_its_spot_...` loses its first 24 steps and the check that the spot is still 20 mm away.
  - `solver/tests/layers.rs`, `a_step_pressing_cloth_through_cloth_...`: each pin's place goes to 5 mm below its vertex (y = 8 mm in place of 0), where the spring pulls with its whole 500 N. The stored pull and its comment go.
  - `solver/tests/parallel.rs`: `cloth_pin` loses the stored pull and its comment; the upper piece of `oracle_scene_of` starts 20 mm up in place of 200, so that cloth comes near cloth within ten steps.
  - `solver/tests/card.rs`: the seam scene of `the_card_solves_each_kind_of_scene_...` is read at step 5, not 21, because the seam is still closing then.
  - `seams/tests.rs`: `a_flat_piece_ripples_only_when_its_sewing_starts` becomes `a_flat_piece_ripples_only_while_a_seam_of_its_group_is_open`. The second piece stands 30 mm behind the first (z 330), and the expected distance between the rippled layers becomes 30 mm. The last block sets its position to z 303 in place of setting `sewn`, and expects no ripple.
  - `control/tests.rs`: delete `a_run_writes_each_pins_pull_with_the_cloth_in_one_undo_step`, `a_pin_added_while_simulating_finds_the_earlier_pins_pull_stored`, `a_run_stores_its_seams_with_the_cloth_in_one_undo_step` and `a_run_stopped_while_sewing_goes_on_where_it_was`, with `pinned_and_settled` and `scene_ties`.
  - The test solvers in `worker/tests.rs` and the ui crate's `app/tests/cloth_solver.rs`, and the snapshots in `view3d/tests/cloth.rs`, lose the two members. `app/tests/sewing_exit.rs` loses `assert!(seam.sewn)`; its gap check stays.
- [ ] **Step 4:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -j 4 -- energy::pin`. Expected: does not compile, `PullLaw` is missing.
- [ ] **Step 5: Build the law** in `energy/pin.rs`:

```rust
pub(crate) fn size_n(&self, length_m: f64) -> f64 {
    let near_n = self.strength_n_m * NEAR_M;
    let fade = ((2.0 * NEAR_M - length_m) / NEAR_M).clamp(0.0, 1.0);
    let cap_n = self.far_n + (near_n - self.far_n).max(0.0) * fade;
    (self.strength_n_m * length_m).min(cap_n)
}
```

  `energy`, `pull` and `matrix` follow "The law". While the spring is below its cap, `pull` is `strength_n_m * gap` and `matrix` is the strength times the identity, with no division, so a gap of 0 needs no case of its own. In `ClothPull::uneven` the pull is `law.size_n(distance_m)`; the rest of it, with `UNEVEN_FREE_M` and `UNEVEN_FULL_M`, stays. Rewrite the module comment to describe this law and drop what it says about rest lengths and waiting.
- [ ] **Step 6: Take the old law out of the solver.**
  - `limit_pulls` sets `law.far_n` where it set `limit_n`. From the old file go `CLOSING_SPEED_M_S`, `start_reel`, `shorten_reel`, `settle_reel` and the methods of `SolverPin` that call them.
  - From `ties.rs` go `LOOK_S`, `PROGRESS_M`, `SeamRun`, `Seam`, `Sewing`, `Seams`, `sewing_groups` and `unsewn_groups`, and from `Tie` its `pull_n`, `waits`, `close` and `record`. `ties_of` keeps the strength and the far pull of each tie as `Seams::new` works them out.
  - In `solver/mod.rs` the field `gravity` goes and `energy` and `assemble` use `GRAVITY_M_S2`. `step` keeps `choose_sides` and `uneven_forces` and loses the calls to `close`, `record_pull`, `record` and `look`; `calm_steps` counts from the kinetic energy alone. `is_settled` is the calm window alone.
  - Correct the comments on `SimPin`, `is_settled` and `step`. The comment on `step` says 0.024 m/s where `PULL_NORMAL_CONVERGED_M_S` is 0.012: cite the constant by name.
- [ ] **Step 7: Take the pulls out of the run.** `control.rs` keeps `Write::Positions` and `Write::Insert` only, and its comments say that a run writes only cloth. `ripple` in `seams.rs` reads `open_groups`; its comment says when a piece ripples.
- [ ] **Step 8:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -j 4 -- --skip timed_`. Expected: all pass. Then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -j 4 -- sewing_exit cloth_solver view3d::tests::cloth`. Expected: all pass.
- [ ] **Step 9: Commit** `Pull seams and pins by their distance alone, with gravity always on`.

### Task 2: Nothing of a pull in the document

**Serves:** design, "Documents".

**Files:**
- Modify in `src/seamwright-doc/src/`: `cloth/mod.rs`, `sewing/mod.rs`, `value.rs`, `native/values.rs`
- Modify in `src/seamwright-cmd/src/builtin/`: `sewing/mod.rs`, `sewing/commands.rs`, `pattern/clipboard.rs`
- Modify in `src/seamwright-sim/src/`: `sim_mod/mod.rs`, `rule.rs`, `fixtures.rs`
- Modify in `src/seamwright-ui/`: `src/units.rs`, `src/editors.rs`, `strings/en.json`
- Test: doc `cloth/tests.rs`, `sewing/tests.rs`, `native/tests/cloth.rs`; cmd `builtin/sewing/tests.rs`; sim `sim_mod/tests.rs`; render `canvas/seams/tests.rs`; ui `properties/tests.rs`

**Reuse:** `cloth::migrate_section` is the project's way to move a section to a new version: it works on the section's JSON before any value is read, and the reader then drops the saved undo steps with `LoadWarning::HistoryDiscarded`. `section_patched` and `manifest_patched` in `native/tests/mod.rs` change a written file.

**Interfaces.** Consumes from Task 1: a run neither reads nor writes these values. Produces:

```rust
// seamwright_doc::cloth
pub const SECTION_VERSION: u32 = 4;           // PinView loses pull_n; values() has 6 entries
// seamwright_doc::sewing
pub const SECTION_VERSION: u32 = 2;           // SeamView is { sides, locked }; values() has 13 entries
pub fn migrate_section(_stored_version: u32, json: serde_json::Value) -> Result<serde_json::Value, Message>;
```

- [ ] **Step 1: Write the failing test** `a_file_with_stored_pulls_opens_with_its_cloth_pins_and_seams` in doc `native/tests/cloth.rs`:
  - The catalog is `cloth_catalog()` plus the sewing section at its `SECTION_VERSION` with `sewing::migrate_section` and the kinds of `sewing::kind_schemas()`.
  - The document is `draped_editor()`'s, built on that catalog, plus a second square piece and a seam between one edge of each. Write it with its history.
  - Patch the bytes into an older file: in the manifest, the `sim` section to version 3 and the `sewing` section to version 1, each found by its namespace. In `sections/sim.json`, give every `sim.pin` the value `"pull": {"n": 2.5}`. In `sections/sewing.json`, give the seam `"sewn": {"bool": true}` and `"pulls": {"list": [{"n": 1.5}]}`. Check the keys `bool` and `list` against `native/values.rs`.
  - Read it with the same catalog. Assert: `loaded.document.content()` equals the editor's content; `loaded.history.undo_len()` is 0; the warnings are not empty and each is a `HistoryDiscarded` with the reason `SectionMigrated`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-doc --lib -j 4 -- a_file_with_stored_pulls`. Expected: does not compile, `sewing::migrate_section` is missing.
- [ ] **Step 3: Change the document.**
  - `sim.pin` loses `pull` and its place in the group list, with `pull_value`. `cloth::migrate_section` also removes `pull` from the values of every `sim.pin`; its comment names version 3.
  - `sewing.seam` loses `sewn` and `pulls`, with their defaults. `sewing::migrate_section` removes both from the values of every `sewing.seam` and leaves everything else as stored. It gets a usage example like the cloth one.
  - `Unit::Newton` goes from `value.rs`, both directions of `native/values.rs`, and the ui crate's `units.rs` and `editors.rs`. Nothing else uses it.
  - The usage examples that name `sewn` in `sewing/mod.rs` use `locked`.
- [ ] **Step 4: Change what cleared the values.**
  - cmd: the sewing mod registers its section with `Some(Arc::new(migrate_section))`. `clear_record` and its two calls go, `sew_params` leaves out only `locked`, and a paste no longer sets the two values on a copied seam (the seams still leave the pasted selection).
  - sim: `newtons`, the pull of `add_pin`, the block of `reset` that zeroes pulls, `clear_seam_runs` with its calls in `reset` and in the rule, and `store_seam_run`. `reset` still removes the cloth. Correct the comments on `reset`, `add_pin` and the rule's module.
  - ui: delete `param.kind.sewing.seam.sewn`, `param.kind.sewing.seam.pulls` and `param.kind.sim.pin.pull` from `strings/en.json`.
- [ ] **Step 5: Change the tests.**
  - Drop `pull_n`, `sewn` and `pulls_n` from every literal and assertion: doc `cloth/tests.rs`, `sewing/tests.rs`, `native/tests/cloth.rs` (three older tests compare `(split_percent, pull_n)`; they compare the split), render `canvas/seams/tests.rs`.
  - Rename where the name says pull or record: `a_pin_reads_its_target_point_strength_split_and_pull` to `a_pin_reads_its_target_point_strength_and_split`; cmd `moving_an_end_sets_it_and_clears_the_record` to `moving_an_end_sets_it`. The cmd helper `record` goes.
  - sim `sim_mod/tests.rs`: delete `reset_drops_the_pull_of_every_pin_on_or_to_a_piece_it_resets` with `pulling_pin`, and `reset_and_a_changed_outline_clear_the_record` with `has_no_record`. `the_sim_section_is_version_three_with_a_migration` becomes `the_sim_section_is_version_four_with_a_migration` and expects 4.
  - ui `properties/tests.rs`: the line `assert!(!shell.has("Pull"))` goes; no kind has that value.
- [ ] **Step 6:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-doc -p seamwright-cmd -p seamwright-sim -p seamwright-render -j 4 -- --skip timed_`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -j 4 -- properties units editors strings sewing`. Expected: all pass.
- [ ] **Step 7:** Search `src/` and `tools/` with the Grep tool for `pull_n|pulls_n|seam_runs|SeamRun|Unit::Newton\b|clear_seam_runs|\.sewn\b`. Expected: no match.
- [ ] **Step 8: Commit** `Stop storing pulls in pins and seams`.

### Task 3: The card against the processor, and the readings on the processor

**Serves:** design, "What a person sees" (one step for both solvers) and "Not measured yet" (Animation); and the check of which open bugs still hold.

**Files:**
- Modify: `src/seamwright-sim/src/solver/tests/card.rs`; `solver/tests/seams.rs` (`hanging_squares` becomes `pub(super)`)
- Throwaway, not committed: `src/seamwright-sim/src/solver/tests/reading.rs` with its `mod` line, results in `debug/dumps/pull-from-distance/`

**Interfaces.** Consumes from Task 1: `PullLaw`, `Solver::ties`, the scenes of `solver/tests/{seams,closing}.rs`. Produces: a table of readings in the report, which Task 4 uses.

- [ ] **Step 1: Write the test** `the_card_closes_a_seam_as_the_processor_does` in `card.rs`, built like `the_card_drapes_as_the_processor_does` (`shared_run`, `CardCg`, `CardContact`, `Solver::with_parts`):

```rust
    // Pass: two hanging squares 100 mm apart, sewn edge to edge, stepped 60 times (0.25 s) in
    // Fitting: on each solver every tie is shorter than 2 mm, each vertex of the card's run lies
    // within DRAPE_TOLERANCE_MM of the processor's, and the processor redid no solve.
```

  To see that it can fail, set `FAR_PULL_IN_WEIGHTS` to 0.5 for one run: the ties are then too long. Put the value back.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -j 4 -- solver::tests::card`. Expected: all pass. If the positions differ by more than the limit, stop and report the distance, with the distance between two processor runs at solve tolerances of 5e-7 and 1e-6.
- [ ] **Step 3: Commit** `Check a sewn scene on the card against the processor`.
- [ ] **Step 4: Read Animation.** In the throwaway file, step these scenes in `SolverSettings::ANIMATION` and in `NORMAL`, until settled or for 5 s of the run: the tube, the hanging squares, the squares over the cube, and `pair(202.0, 203.8, 0.5, true)` over the cube with the 5 pins `[0, 4, 12, 25, 29]`. For each, print one row: the time the widest gap is first under 2 mm, the widest gap after that, the gap at the end, the highest vertex speed, the time of rest, the Newton iterations per step and the crossings (`crossing_count`).
- [ ] **Step 5: Read the scenes of the open pin bugs** in `docs/OPEN_BUGS.md`, in Normal, 300 mm squares at 20 mm:

| Bug entry begins with | Scene and runs | Print |
|---|---|---|
| "A few pins between two pieces that lie over a cube" | `pair(202.0, 203.8, split, true)` over the cube, 30 pins and the 5 pins above, splits 0, 0.5 and 1, at 990, 1,000 and 1,010 N/m | pins more than 2 mm from their aim, the widest, the time of rest |
| "An uneven split pushes a pinned pair along" | the falling pair at 10 m and the pair on the floor, 30 pins, splits 0 and 1, 1 s | sideways move of the centre of mass |
| "Two pieces joined by three pins" | upper square 200 mm straight above the lower, both falling from 10 m, 3 pins straight down at (50, 50), (250, 50) and (150, 250) mm, splits 0, 0.5 and 1, 1.2 s | highest vertex speed relative to the centre of mass, the widest pin |
| "A pin that has to lift cloth lying loose" | 100 mm square with a pin from each corner to a point 60 mm above it, a loose 300 mm square 2 mm above it, until rest or 10 s | the pins' gaps at the end |
| "A piece pinned to a piece that lies on a sphere" | `pair(302.0, 303.8, 1.0, true)` over the sphere of 150 mm radius, the 5 pins at 1,010 N/m, 12 s | fastest vertex in the last second |
| "In a larger pinned group" | four squares 1.8 mm apart over the cube, each pinned to the next 60 mm along by 5 pins, splits 0, 0.5 and 1, until rest or 4 s | the far pull of a pin, pins more than 2 mm open of 15 |
| "A piece hung by weak pins at the split 0" | a square hung by its top corners, a second hung from it by 5 pins of 10 N/m along its top edge, split 0, 10 s | fastest vertex in the last second |

  Run with `node scripts/limited-cargo.mjs cargo test --release -p seamwright-sim --lib -j 4 -- solver::tests::reading --nocapture --test-threads=2`. The readings have no pass or fail.
- [ ] **Step 6:** Put the rows in `debug/dumps/pull-from-distance/` and, as tables, in the report. Recycle `reading.rs` with `trash` and take out its `mod` line. `git status --short` then shows nothing.

### Task 4: Skills and tracking files

**Serves:** the request to clear what the old law leaves without a use, in the skills, the open bugs and the backlog.

**Files:**
- Modify in `.claude/skills/`: `seamwright-codebase-sim/SKILL.md` and its `references/{pins,solver,tests,cloth-contact,card-solver}.md`, `seamwright-codebase-sewing/SKILL.md`, `seamwright-codebase-doc/SKILL.md`, `seamwright-codebase-core/SKILL.md`
- Modify in `docs/`: `OPEN_BUGS.md`, `CLOSED_BUGS.md`, `TODO.md`, `POST_WORK_FINDINGS.md`, `HISTORY.md`

**Interfaces.** Consumes: the tables of Task 3's report (the calling session puts them in the brief) and the committed code of Tasks 1 to 3. Read the code for each claim; do not copy a claim from this plan.

- [ ] **Step 1: The skills.** Search `.claude/skills/` with the Grep tool for `rest length|250 mm|waits|waiting|sewn|unsewn|sewing phase|no gravity|pin_pulls_n|seam_runs|Snapshot::seams|stored pull|pull_n|Reel|closing.rs|LOOK_S|PROGRESS_M|WAITING_PULL|clear_seam_runs|Newton:` and correct every line that describes the old law or a stored pull.
  - `references/pins.md`: the section "A pin is a spring with a rest length" becomes the law: the table of the pull over distance, the far pull, the weak pin, the secant matrix and why. The facts on the split stay where they still hold; those about waiting go.
  - `-sewing`: the record, the sewing phase and `seam_runs` go; the ripple reads the positions; the section version is 2 with a migration.
  - `-doc`: no newton unit; the simulation section is version 4 and the sewing section version 2.
  - `-sim`: a run writes only `sim.cloth`; a run ends on the calm window alone.
  - Each `SKILL.md` stays under 20,000 characters. Measure: `node -e "console.log(require('fs').readFileSync(process.argv[1],'utf8').length)" <file>`.
- [ ] **Step 2: The open bugs.** For each of the seven entries of Task 3 Step 5: a fault that the reading still shows gets the new numbers and a cause that fits this law. A fault that the reading does not show moves to `CLOSED_BUGS.md` with what fixed it and the number that shows it. No entry keeps the words "waiting", "stops shortening" or "limit on the closing". Leave the entries on a turned seam and on a gathered seam as they are and add to each: "Measured with an earlier pull; not read again."
- [ ] **Step 3: The backlog and the findings.** In `TODO.md` leave "Read the graphics card on a seam run that has card pairs to compare" for Task 5. In `POST_WORK_FINDINGS.md`, "A new seam ripples cloth that has moved only within its plane" now holds for a seam more than 5 mm open: correct its summary and keep its status.
- [ ] **Step 4: The history.** Append a section to `HISTORY.md`, headed like the last ones with the day's date (from `date`) and "A pull from the distance alone": the law in one line, gravity always on, what is no longer stored, how older files open and that their saved undo steps go, the accepted costs, the Animation numbers of Task 3, and the design's path. Earlier content stays as it is.
- [ ] **Step 5:** Run `pnpm lint:doc-sync`, then `pnpm lint:identity`. Expected: both pass.
- [ ] **Step 6: Commit** `Record the pull from the distance in the skills and tracking files`.

### Task 5: The graphics card with the sewn squares

**Serves:** design, "Not measured yet" (the card).

**Files:**
- Throwaway, not committed: `src/seamwright-sim/src/solver/tests/reading.rs` with its `mod` line, results in `debug/dumps/pull-from-distance/`
- Modify: `docs/TODO.md`, `.claude/skills/seamwright-codebase-sim/references/card-solver.md`

**Interfaces.** Consumes: the scene of `squares_over_the_cube` in `solver/tests/seams.rs`, and the way `solver/tests/card.rs` builds a card solver (`shared_run`, `CardCg`, `CardContact`, `Solver::with_parts`).

**Shared resource.** The machine token. The calling session takes it before it starts this task and gives it back after. Build before the token is taken; only the run needs it.

- [ ] **Step 1: Write the throwaway reading.** The two 300 mm squares of `squares_over_the_cube`, meshed so that both together have about 2,768 vertices: start at a particle distance of 8.9 mm, print the count, and adjust until it is between 2,700 and 2,840. Step the scene in Normal, once on the card and once on the processor, until settled or for 10 s of the run. Print for each: the vertex count, the time the widest tie is first under 2 mm, the widest tie after that, the widest at the end, the time of rest, the crossings, the median wall time of a step, and for the card the most cloth pairs in a step, the solves the processor redid and `CardRun::failure`.
- [ ] **Step 2:** Build with `node scripts/limited-cargo.mjs cargo test --release -p seamwright-sim --lib -j 4 --no-run`. When the calling session says the token is held, run `node scripts/limited-cargo.mjs cargo test --release -p seamwright-sim --lib -j 4 -- solver::tests::reading --nocapture --test-threads=1`. The reading has no pass or fail.
- [ ] **Step 3:** Put the numbers in `debug/dumps/pull-from-distance/` and in the report. Recycle `reading.rs` with `trash` and take out its `mod` line.
- [ ] **Step 4:** If the run listed cloth pairs on the card, delete the `TODO.md` line "Read the graphics card on a seam run that has card pairs to compare"; if it listed none, change the line to say so. Add the numbers to "Measured speed" in `card-solver.md`.
- [ ] **Step 5:** Run `pnpm lint:doc-sync`. Expected: passes. **Commit** `Record the card's reading of a sewn scene`.
