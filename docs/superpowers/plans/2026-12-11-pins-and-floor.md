# Pins on Objects and the Floor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the approved pins-and-floor design: a pin holds a spot of a cloth and is pinned to a primitive, another cloth (or the same one) or a point in space; it moves only with what it is pinned to; during a run its spot is pulled to it by a spring of the pin's own strength; every simulated cloth vertex collides with a floor at height 0; pins are made with two clicks of the Pin tool, flipped with a Flip Pin button, and keep their target and strength in the project file.

**Architecture:** `seamwright-doc` gains the unit newtons per metre and version 2 of the simulation section: the pin kind stores `to` (what it is pinned to, none for space), `at` (the point in that object's own frame) and `strength`, with a migration that reads version-1 pins as space pins. `seamwright-sim` drops fixed vertices: each pin is a spring in the step's energy toward a place computed at the start of each step, the floor is one more contact obstacle, and a new module computes pin places for the solver and the interface; the after-edit rule stops carrying pins with their held piece, removes pins whose target is deleted, and moves cloth targets with a rigid 2D motion; Reset leaves pins alone; a new command flips cloth-to-cloth pins. `seamwright-render` draws lines. `seamwright-ui` turns the Pin tool into a two-click tool, draws each pin at its place joined to its spot, and adds the Flip Pin button.

**Tech Stack:** Rust, glam 0.34, serde_json 1, wgpu 30, egui 0.37 and egui_kittest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-10-pins-and-floor-design.md` (approved by the owner; each "call made by the designer" approved one by one). The owner's own words: `temp/m3-4-run/user-words.md` (its last twelve lines are about this work; only quoted sentences are the owner's).

**Execution method:** parallel (parallel-subagent-development)

## Model/Effort directives

- Plan written by `sdd-plan-writer-opus` (the owner's pick).
- Implementers: the project agent `seamwright-coder`; escalation `seamwright-coder-opus`.
- Reviews: `seamwright-spec-reviewer` and `seamwright-code-reviewer` as a pair, per review group (escalations `seamwright-spec-reviewer-opus` and `seamwright-code-reviewer-opus`).
- Final whole-branch review: `sdd-final-reviewer`.
- Never pass `model` or `effort` on a dispatch: each agent's frontmatter fixes them.
- Tasks 1 and 6 change no code: the main session runs them itself or dispatches `seamwright-coder`; they have no review group.

Execution method: parallel

## Buddy-check directives

- Plan buddy check: not run (not recommended to the owner at the hand-off).
- Flagged tasks: 2 (the file format and its migration), 4 (the solver) — the buddy check replaces the group review.
- Unflagged tasks showing risk signals: single-review.

## Two strengths per pin (replaces the one-way pull and Flip Pin)

The owner's ruling, recorded in the design, changes three things below. Where a later line says otherwise, this section holds.

- **Flip Pin is removed**: its command, button, strings and tests. The exit check and the showings leave it out.
- **`target_strength`** joins the pin kind in section version 2 (N/m, default `DEFAULT_PIN_STRENGTH_N_M`). Both strengths run from 0 to 100,000; 0 leaves that side unpulled. A pin on a piece pulls both sides, each with its own strength; for a primitive or space it is ignored, and the property panel greys it out.
- **Task 5b, the two-way pull** (`src/seamwright-doc/src/cloth/`, `src/seamwright-sim/src/`; waits on Task 5; buddy check in place of the group review). Task 6 measures the solver after it.
- **Task 5c, the greyed field** (the parameter schema and the property panel; waits on 5b; the owner approved the schema addition).
- **Task 4's hold and crossing tests** allow 7,200 steps (30 s), the readings' own time.
- **Task 7** waits on Tasks 3 and 5 only.

## Choices this plan makes

The design leaves these to the builder or is silent on them. Each is decided here; the owner approves the plan with them.

- **Stored form of a pin** (kind `sim.pin`, section `sim` version 2, one group `sim.pin` "Pin", in this order): `piece` (reference to a `pattern.piece`, required, "Piece"); `anchor` (2D point, pattern millimetres, "Anchor"); `to` (optional reference to `scene.cone`, `scene.cube`, `scene.capsule`, `scene.sphere` or `pattern.piece`, default none, "Pinned to"); `at` (3D point, millimetres, "Pinned at"); `strength` (number in newtons per metre, 1 to 100,000, default `DEFAULT_PIN_STRENGTH_N_M`, "Strength"). `at` is the pinned point in the frame of what the pin is pinned to: world millimetres for no target (a space pin); the primitive's own frame (before its position, rotation and scale) for a primitive; the target piece's pattern plane (x, y) with z = 0 for a piece, and z is not read. One field serves the dummy later (its own frame), so the stored meaning does not change when it comes.
- **The unit newtons per metre** is a new variant `Unit::NewtonPerMetre` of `seamwright-doc` (symbol `N/m`, file key `n_per_m`), so the strength states its unit in the file and in the panel (architecture invariant 7). This is a public interface change that needs the owner's consent with the plan.
- **Old files.** The section goes from version 1 to version 2; `cloth::migrate_section` renames `held` to `at` in every stored `sim.pin`; `to` and `strength` then take their defaults, so a version-1 pin opens as a space pin at its old held point with the default strength. The existing reader rule discards the undo history of a file whose section was migrated (`HistoryDiscardReason::SectionMigrated`, with a load warning); the test asserts it.
- **Round values** for the default strength are the 1-2-5 series (1, 2, 5, 10, 20, 50, ... 100,000 N/m).
- **The pull** of a pin of strength k on its spot x toward its place p is a plain spring: energy ½ k |x − p|², force k (p − x), Hessian k I. It has no cap (the owner's pick after Task 1's readings): the sag is load / k, and a far pin brings its spot across almost at once.
- **Places.** A space pin's place is `at`. A primitive pin's place is the primitive's placed `at` moved out along the primitive's surface normal there (`Solid::signed_distance`) by the collision thickness (2 mm); it is fixed for a run, since editing a primitive restarts the run. A cloth pin's place is the target piece's pattern point `(at.x, at.y)` mapped through the triangle of the target's mesh that holds it, by barycentric weights, using the target's positions at the start of the step (lagged one step), moved off the cloth by the thickness along the triangle's normal on the front side (the side the triangle's counter-clockwise pattern-plane order faces). A point outside every triangle uses the nearest point of the mesh (Ericson 2005, "Real-Time Collision Detection", 5.1.5, in the pattern plane). Every place below the thickness is raised to y = thickness (the floor wins). The held spot is the mesh vertex nearest `anchor`, as before.
- **No fixed vertices.** Pins no longer fix vertices, so the solver, the preconditioner and the conjugate gradient lose their fixed-row masks. Two pins on one vertex both pull.
- **The floor** is the half-space y < 0 as one more contact obstacle of every cloth vertex, after the primitives, with the primitives' penalty, push cap and friction; it is never drawn or picked, and primitives are not affected by it.
- **`sim.add_pin`** takes `piece`, `anchor`, `to` (optional, default none) and `at`, and inserts the pin at `DEFAULT_PIN_STRENGTH_N_M`. A `to` of another kind is refused by the kind's reference check; there is no extra message for input the interface cannot send.
- **The Pin tool.** First click: a pin marker selects that pin; unlocked cloth not blocked by a nearer primitive starts a pin at the hit triangle's vertex nearest the hit point. Second click: pin markers are not targets; the nearest of every primitive and every piece's cloth (locked ones included, since pinning to them does not edit them) is the target; nothing hit means space. Escape with a started pin cancels the pin and keeps the tool on; Escape with none turns the tool off, as before. Turning the tool off cancels a started pin.
- **Flip Pin** (`sim.flip_pin`, "Flip Pin") is enabled when the selection is not empty and every selected object is a pin pinned to a piece; otherwise it is disabled with `sim.flip_needs_cloth_pins` ("Select pins that pin cloth to cloth."). Its icon is Font Awesome Free solid `arrow-right-arrow-left` (`'\u{f0ec}'`), in the 3D view's tool grid right after the Pin tool, with no menu entry and no shortcut.
- **Drawing.** A pin is drawn at its place; a line in the pin colour joins it to its spot, with depth testing. While a pin is started, a line of the same look joins the spot to the point the pointer would pin to.
- **The property panel** shows a selected pin through the generic schema rows: the references read-only, `anchor`, `at` and `strength` editable.
- **The flip command's exit-case row** is written with the command (Task 5), because the exit-case table must list every command that is not internal; it is a registration row, not a window test of the pin tool.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The owner asked for pins that pull cloth toward objects and for a floor under simulated cloth, as the approved design describes, no more and no less. No unrequested features, shims or defensive code; a guard against input the product cannot send is not requested.
- Work is on the branch `pins-and-floor`, cut from `first-drape`. Each task runs in its own git worktree with its own cargo target folder and merges with `--no-ff`.
- Before starting, load the skill `seamwright-codebase-core`, then the skill of every folder the task reads or writes: `seamwright-codebase-doc` (`src/seamwright-doc/`), `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-sim` (`src/seamwright-sim/`), `seamwright-codebase-scene` (the 3D view, pins, primitives), `seamwright-codebase-render` (`src/seamwright-render/`), `seamwright-codebase-ui` (`src/seamwright-ui/`). Methods and sources for the solver are in `3d-engine-development:cloth-simulation`. Before using an egui API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` before each commit (the git hook runs it too). `pnpm gate:push` at the end (Task 10). Never `--no-verify`.
- No lint suppression and no allowlist entry. If a gate can only pass with a suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs`, stop and report.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block.
- Test bodies live in sibling files (`<stem>/tests.rs`, `tests.rs` beside `mod.rs`, or `<stem>/tests/<subject>.rs`), never inline. No public item named like a test helper outside `#[cfg(test)]`.
- Code files stay under 5,000 lines; a file that would pass it stops the lane.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, design, part, milestone or date references; no history narration; no names of proprietary software. A module's doc is an inner `//!` comment. State the unit of every physical value. Cite the source of every algorithm.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only`.
- Only `seamwright-ui` and `seamwright` depend on egui or a windowing crate. `seamwright-sim` depends only on geom, doc and cmd in the workspace.
- Lengths are millimetres and angles radians in the document; the solver uses metres, kilograms and seconds inside and millimetres at its boundary (`SimScene` in, `Snapshot` out).
- User-visible text is keyed: a command, parameter or message needs its line in `src/seamwright-ui/strings/en.json` under its derived key (`command.<id>`, `param.kind.<kind>.<param>`, `message.<key>`); `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key.
- Every new command that edits the document has a test that runs it, undoes it and compares the document with the original; every new non-internal command has an exit-case row in `src/seamwright-ui/src/app/tests/exit_cases/`.
- Window tests drive the real application through the egui_kittest `Shell` fixture with positional pointer events and real key events only. A test that waits on the worker waits with a stated bound and fails at it.
- Each new test fails without its change and passes with it. For a test written after its code, check it against the commit `first-drape`: copy the test into a scratch worktree there and run it; it fails, or fails to compile because the behaviour it tests is missing.
- A stated pass criterion that fails is reported with the measured values. Never loosen a threshold, a tolerance or a bound.
- Public interface changes are limited to the ones named in Interfaces blocks. A task that needs another public item stops and reports.
- No permanent deletion anywhere: `trash`, never `rm` (a git worktree folder goes to the recycle bin with `trash`, then `git worktree prune`).
- Cross-platform: no path separators or OS-specific folders in code. GPU code uses only what the CI software adapters provide.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- World space: millimetres, right-handed, Y up, the floor at Y = 0. A placement maps a pattern point (x, y) to `position + rotation_matrix(rotation) · (x, y, 0)`.
- Readings go to `temp/pins-and-floor-run/readings.md` (git ignores `temp/`); screenshots for the owner go to `temp/pins-and-floor-run/showing/`.
- Commit each task as one commit with the message the task gives, ending with the line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and no session link (the identity gate refuses session links).

## Review Focus

Five inputs the design implies but its exit check does not exercise, most likely first. Each has a test in the task that owns the code.

1. The user deletes a primitive that holds pins (Delete with the sphere selected): its pins go in the same undo step, and one undo brings both back. Task 5, `deleting_a_primitive_removes_the_pins_pinned_to_it_and_undo_restores_them`.
2. A 2D edit leaves a cloth pin's target point outside its piece (the target piece is scaled down): the pin still has a place, the nearest point of the mesh, and the run steps. Task 4, `a_cloth_pin_point_outside_its_piece_uses_the_nearest_mesh_point`.
3. Two pieces pinned to each other (a cycle the design allows): the run settles. Task 4, `two_pieces_pinned_to_each_other_settle`.
4. A self-pin is flipped and the flip undone: the two spots swap and undo restores the pin. Task 5, `flipping_a_self_pin_swaps_its_two_spots_and_undo_restores_it`.
5. A pin is added while Simulate is on: the run restarts and pulls the spot to the pin. Task 8, `a_pin_added_while_simulating_pulls_its_spot_to_the_pin`.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-doc/src/value.rs`, `native/values.rs`; `src/seamwright-ui/src/units.rs` | `Unit::NewtonPerMetre`, its file key, its display | 2 |
| `src/seamwright-doc/src/cloth/mod.rs` | pin kind version 2, `PinView`, strength constants, `migrate_section` | 2 |
| `src/seamwright-sim/src/energy/pin.rs` (new) | the pin spring | 4 |
| `src/seamwright-sim/src/place.rs` (new) | `locate`, pin places, `resolve`, `pin_places` | 4 |
| `src/seamwright-sim/src/solver/mod.rs`, `contact.rs`, `linear.rs`, `scene.rs` | springs instead of fixed vertices, the floor, scene pins | 4 |
| `src/seamwright-sim/src/rule.rs`, `sim_mod/mod.rs` | what moves a pin, Reset, Flip Pin | 5 |
| `src/seamwright-render/src/view3d/gpu/mod.rs` | `SceneLine` and its drawing | 3 |
| `src/seamwright-ui/src/view3d/pins.rs`, `cloth.rs`, `view.rs` | the two-click tool, pins at their places, lines | 7 |
| `src/seamwright-ui/src/view3d/mod.rs`, `icons.rs` | the Flip Pin button | 5 |
| `src/seamwright-ui/src/view3d/tests/pins.rs` | window tests of the tool and the strength field | 8 |
| `src/seamwright-ui/src/app/tests/pins_exit.rs` (new) | the exit check through the window | 9 |
| `.claude/skills/`, `docs/HISTORY.md` | skills and tracking | 10 |

## Lanes

Each lane runs in its own git worktree with its own cargo target folder and merges with `--no-ff`. The project instruction file has no Shared resources section. One one-at-a-time resource exists in this plan: **the machine, idle**, needed while a timing reading runs (Tasks 1 and 6); nothing else builds or runs while it is held. No task changes dependencies, so no task writes `Cargo.lock`.

Setup, before Task 1 (main session): `git fetch origin`, then `git switch -c pins-and-floor first-drape`; record `git rev-parse first-drape` in `temp/pins-and-floor-run/readings.md` as the base commit.

Phases: Phase 1 is Task 1 alone (the machine, idle). Phase 2 is Task 2 alone: its renames reach files in three crates, and the full list is the compiler's. Phase 3 is Tasks 3 and 4 side by side. Phase 4 is Task 5. Phase 5 is Task 6 alone (the machine, idle). Phase 6 is Task 7, then Stop A. Phase 7 is Task 8. Phase 8 is Stop B, then Task 9. Phase 9 is Task 10.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Readings | `temp/pins-and-floor-run/readings.md` (the prototype lives in a throwaway worktree under `temp/pins-and-floor-run/prototype/` and is never merged) | the machine, idle (the timing runs) | none | none (no code) | n/a | no |
| T2 Pin kind, unit, migration | `src/seamwright-doc/src/value.rs`, `value/tests.rs`, `native/values.rs`, `native/tests/round_trip.rs`, `native/tests/cloth.rs`, `cloth/mod.rs`, `cloth/tests.rs`; `src/seamwright-sim/src/scene.rs`, `scene/tests.rs`, `rule.rs`, `rule/tests.rs`, `sim_mod/mod.rs`, `sim_mod/tests.rs`, `fixtures.rs`, `control/tests.rs`; `src/seamwright-ui/src/units.rs`, `units/tests.rs`, `view3d/cloth.rs`, `view3d/pins.rs`, `view3d/view.rs`, `view3d/tests/pins.rs`, `view3d/tests/cloth.rs`, `view3d/tests/grab.rs`, `strings/en.json`; any other file the compiler names for the new `Unit` variant or the `held` rename (never under `src/seamwright-render/`) | none | T1 | G1 | on landing | no |
| T3 Lines in the 3D renderer | `src/seamwright-render/src/view3d/gpu/mod.rs`, `gpu/tests.rs`, `src/seamwright-render/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs` (the scene literal only) | none | T2 | G2 | on landing | no |
| T4 Springs, floor, places | `src/seamwright-sim/src/lib.rs`, `energy/mod.rs`, `energy/pin.rs`, `energy/pin/tests.rs`, `place.rs`, `place/tests.rs`, `contact.rs`, `contact/tests.rs`, `linear.rs`, `linear/tests.rs`, `solver/mod.rs`, `solver/tests/mod.rs`, `solver/tests/stepping.rs`, `solver/tests/hanging.rs`, `solver/tests/cantilever.rs`, `solver/tests/pins.rs`, `solver/tests/floor.rs`, `scene.rs`, `scene/tests.rs`, `worker.rs` (doc examples), `worker/tests.rs`, `control/tests.rs` | none | T2 | G3 | on landing | no |
| T5 What moves a pin, Reset, Flip | `src/seamwright-sim/src/lib.rs`, `rule.rs`, `rule/tests.rs`, `sim_mod/mod.rs`, `sim_mod/tests.rs`, `fixtures.rs`; `src/seamwright-ui/src/view3d/mod.rs`, `icons.rs`, `strings/en.json`, `app/tests/exit_cases/sim.rs` | none | T4 | G4 | on landing | no |
| T6 Timing after the change | `temp/pins-and-floor-run/readings.md` | the machine, idle | T5 | none (no code) | n/a | no |
| T7 Two-click tool and pin drawing | `src/seamwright-ui/src/view3d/pins.rs`, `view3d/cloth.rs`, `view3d/view.rs`, `view3d/mod.rs`, `view3d/tests/mod.rs`, `view3d/tests/pin_points.rs`, `view3d/tests/pins.rs` (removals only) | none | T3, T5, T6 | G5 | on landing | no |
| T8 Window tests of the tool | `src/seamwright-ui/src/view3d/tests/pins.rs` | none | T7, Stop A | G6 | on landing | no |
| T9 Exit check | `src/seamwright-ui/src/app/tests/pins_exit.rs`, `app/tests/mod.rs` | none | T8, Stop B | G7 | on landing | no |
| T10 Skills, tracking, push gate | `.claude/skills/seamwright-codebase-sim/`, `seamwright-codebase-doc/`, `seamwright-codebase-scene/`, `seamwright-codebase-render/`, `seamwright-codebase-ui/`, `seamwright-codebase-core/SKILL.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` (the last three only for what the run found) | none | T9 | G8 | on landing | no |

**Why the waits.** Every task but T3 builds on T1's readings. T2 changes the pin's fields that T3's file `view.rs` and every later task read. T3 and T4 share no file. T5 shares `lib.rs` with T4. T6 measures the finished solver, so it waits on the last task that changes `src/seamwright-sim/`; T7 waits on it because the timing needs the machine idle. T7 needs T3's lines, T4's `pin_places` and T5's flip button in `view3d/mod.rs`. T8 and T9 each wait for the owner (Stops A and B).

| Stop | Where | Kind |
|---|---|---|
| A gate passes only with a lint suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs` | any task | stops everything |
| A code file would pass 5,000 lines | any task | stops this lane |
| A task needs a public item no Interfaces block names | any task | stops this lane |
| No strength in the 1-2-5 series up to 100,000 N/m holds the square within 0.5 mm | T1 step 4 | stops this lane (every task but T3 waits on T1) |
| No cap candidate both holds the square within 0.5 mm and brings the corner across in 0.5 to 2.0 s, or the weak-pin offset reading is under 5 mm | T1 step 5 | stops this lane; the owner decides |
| A project file written before this work, or a fixture file in the tests, stops opening, or opens with a pin that is not a space pin at its old held point at the default strength | T2 | stops everything |
| A stated pass criterion, threshold or tolerance fails | T4, T5, T8, T9 | stops this lane |
| Normal-mode step time after the change exceeds the time before by more than the run-to-run spread | T6 step 3 | stops this lane; the owner decides |
| **Stop A:** the two-click Pin tool, pin drawing, the strength field and Flip Pin are run once end to end in the program and shown to the owner before their window tests are written | after T7 | stops this lane |
| **Stop B:** the exit scenario is run once end to end in the program and shown to the owner before the exit check is written | before T9 | stops this lane |
| A worker thread outlives its test or a test hangs at its bound | T8, T9 | stops this lane |

## Tasks

### Task 1: Readings before the work

The owner asked that the unknowns be measured first, as readings with no verdict, before work builds on them. This task delivers three readings: Normal-mode step time on the 637-vertex timing piece before any change, the default pin strength, and the pin cap distance (with the weak-pin offset the exit check needs). It commits nothing.

**Files:**
- Create: `temp/pins-and-floor-run/readings.md` (append if the setup already wrote the base commit there)
- Scratch: a throwaway worktree `temp/pins-and-floor-run/prototype/` at `first-drape`, never merged

**Interfaces:**
- Consumes: the ignored timing check `normal_mode_steps_at_least_twice_as_fast_as_fitting` in `src/seamwright-sim/src/solver/tests/timing.rs`; `Solver`, `SimPiece`, `SimScene`, `COTTON`, `SolverSettings::NORMAL`; the fixtures `rectangle` and `piece` in `src/seamwright-sim/src/solver/tests/mod.rs`.
- Produces, in `readings.md`: `BASE_COMMIT`, `BEFORE_NORMAL_MS` (five readings, their mean and spread = largest less smallest), `S` (the default strength, N/m), `C` (the cap distance, mm), `WEAK` (the weak strength for the exit check, N/m) and every table below. Later tasks use `S`, `C` and `WEAK` as exact values.

- [ ] **Step 1: Timing before.** With nothing else building or running on the machine, in the branch worktree at the base commit run five times:

```
cargo test --release -p seamwright-sim --lib -- --ignored normal_mode_steps_at_least_twice_as_fast --nocapture
```

  Each run prints "best of three: Normal X ms per step". Record the five X values, their mean and their spread (largest less smallest). Each run passes (its own assertions hold).

- [ ] **Step 2: Prototype the pin spring** in the throwaway worktree (`git worktree add temp/pins-and-floor-run/prototype first-drape`). In `src/seamwright-sim/src/solver/mod.rs` there, pins stop fixing vertices: each pin adds, to the step's energy, gradient and Newton matrix, the capped spring of strength k and cap c toward its held point (energy ½ k d² for d ≤ c, k c (d − c/2) beyond; gradient and Hessian as in the plan's Choices, Huber 1964), with k and c given per pin for the readings; the vertex is free (no fixed row). Nothing else changes. This code is for the readings only.

- [ ] **Step 3: Write the reading scenes** as one ignored test in the prototype (Normal settings, the cotton fabric, a square of the stated side meshed at 20 mm, no solids):
  - **Hold scene (side L, strength k, cap c):** the square hangs in the plane z = 0 as a diamond, one corner pinned at (0, 1000, 0) mm with the opposite corner straight below it; run until `is_settled` or 30 s of simulated time. Reading: the rest offset |spot − place| in mm, or "falls" when the run does not settle or the offset exceeds c.
  - **Crossing scene (strength k, cap c):** from the settled hold scene with L = 500 mm, a new solver starts at the settled positions with the pin's place moved 300 mm along +X. Reading: the simulated time until the spot is first within 5 mm of the new place, up to 10 s ("none" past that).

  Run it with `cargo test --release -p seamwright-sim --lib pin_readings -- --ignored --nocapture` in the prototype worktree.

- [ ] **Step 4: Strength reading.** Hold scene, L = 500 mm, c = infinity (pure quadratic), k in 100, 200, 500, 1,000, 2,000, 5,000, 10,000, 20,000, 50,000, 100,000 N/m. Record each offset. `S` = the smallest k whose offset is at most 0.5 mm (expected near 1,000 by the static weight over strength, 0.294 N / k; the design expected 10,000; the reading decides). None: stop the lane.

- [ ] **Step 5: Cap and weak-pin readings.** At k = `S`, for c in 0.5, 1, 2, 5, 10, 20, 50, 100 mm: the hold offset (L = 500 mm) and the crossing time. `C` = among caps whose hold offset is at most 0.5 mm, the one whose crossing time is nearest 1.0 s. Then `WEAK` = the smallest 1-2-5 value k with k · `C` (in metres) ≥ 1.2 × 0.0471 N (the weight of a 200 mm cotton square); record the hold offsets for L = 200 mm at k = `WEAK` and at k = `S` with c = `C`, and their difference. Stop the lane, reporting every table, when no cap qualifies, the selected crossing time lies outside 0.5 to 2.0 s, or the offset difference is under 5 mm (then the exit check's weak pin cannot hang visibly lower).

- [ ] **Step 6: Clean up.** `trash temp/pins-and-floor-run/prototype`, then `git worktree prune`. The branch has no new commit.

Done looks like: `readings.md` holds the base commit, the five timing readings with their mean and spread, the three tables, and `S`, `C` and `WEAK`; nothing is committed.

**Outcome.** `S` = 1,000 N/m. The weak-pin stop was hit: under any cap that slows a far pin, a weak pin sags less than 0.5 mm before it lets go. The owner chose a plain spring with no cap, so `C` is not used by any later task. `WEAK` is 5 N/m: the 0.0471 N weight of the 200 mm square over 5 N/m is 9.4 mm of sag (worked out, not yet run), against 0.05 mm at `S`. The timing readings were taken on a busy machine and are not a baseline; Task 6 takes its own.

### Task 2: The pin kind, the unit and the migration

The owner asked that a pin have two sides (the cloth it holds and what it is pinned to: a primitive, another cloth or a point in space), a strength shown in the property panel with a very strong default, and that files saved before this work open with their pins as space pins at full default strength. This task delivers the stored form, the unit, the migration and its test, and renames the old `held` field everywhere it is read so the tree keeps building with unchanged behaviour (every existing pin is a space pin).

**Files:**
- Modify: `src/seamwright-doc/src/value.rs`, `value/tests.rs`, `src/seamwright-doc/src/native/values.rs`, `native/tests/round_trip.rs`, `src/seamwright-doc/src/cloth/mod.rs`, `cloth/tests.rs`, `native/tests/cloth.rs`
- Modify: `src/seamwright-sim/src/sim_mod/mod.rs`, `sim_mod/tests.rs`, `scene.rs`, `scene/tests.rs`, `rule.rs`, `rule/tests.rs`, `fixtures.rs`, `control/tests.rs`
- Modify: `src/seamwright-ui/src/units.rs`, `units/tests.rs`, `view3d/cloth.rs`, `view3d/pins.rs`, `view3d/view.rs`, `view3d/tests/pins.rs`, `view3d/tests/cloth.rs`, `view3d/tests/grab.rs`, `strings/en.json`, and any other file the compiler names for the new `Unit` variant or the rename (never under `src/seamwright-render/`)

**Interfaces:**
- Consumes: `S` from `temp/pins-and-floor-run/readings.md`; `SceneKinds` (the four primitive kind ids); `SectionMigration`; `Registrar::section(version, migrate)`.
- Produces:

```rust
// seamwright_doc
pub enum Unit { Dimensionless, Millimetre, Radian, NewtonPerMetre } // symbol "N/m"; file key "n_per_m"
// seamwright_doc::cloth
pub const SECTION_VERSION: u32 = 2;
pub const DEFAULT_PIN_STRENGTH_N_M: f64 = 1_000.0;
pub const MIN_PIN_STRENGTH_N_M: f64 = 1.0;
pub const MAX_PIN_STRENGTH_N_M: f64 = 100_000.0;
pub struct PinView {
    pub piece: ObjectId,      // the held piece
    pub anchor: DVec2,        // the held spot, pattern mm
    pub to: Option<ObjectId>, // a primitive or a piece; None: a point in space
    pub at: DVec3,            // mm, in the frame of the target (world when none; pattern plane, z = 0, for a piece)
    pub strength_n_m: f64,
}
pub fn migrate_section(stored_version: u32, json: serde_json::Value) -> Result<serde_json::Value, Message>;
// seamwright_sim: CMD_ADD_PIN params: piece (ref), anchor (point mm), to (optional ref, default none), at (3D point mm);
// it inserts strength DEFAULT_PIN_STRENGTH_N_M. fixtures::add_pin(session, piece, anchor, at) keeps its shape.
```

Rules: the pin schema is the one in the plan's Choices ("Stored form of a pin"), its parameter labels "Piece", "Anchor", "Pinned to", "Pinned at", "Strength". `migrate_section` is called by the reader only for a stored version below 2, which is 1: it renames the member `held` to `at` in the values of every stored object of kind `sim.pin` and leaves the rest of the entry unchanged. `SimMod` registers its section as `registrar.section(SECTION_VERSION, Some(Arc::new(migrate_section)))`. Every reader of the old `held` reads `at` with the same meaning (a world point), so a run, the rule, Reset, the pin tool and the drawing behave as before for every pin. In `en.json`: remove `param.kind.sim.pin.held`; add `param.kind.sim.pin.at` "Pinned at", `param.kind.sim.pin.to` "Pinned to", `param.kind.sim.pin.strength` "Strength", and the `sim.add_pin` parameter lines `param.command.sim.add_pin.to` "Pinned to" and `param.command.sim.add_pin.at` "Pinned at" in place of its `held` line. In `units.rs` a `NewtonPerMetre` value is shown unconverted with the suffix `N/m` and the decimals of `Dimensionless`.

- [ ] **Step 1: Write the failing tests.**

```rust
// value/tests.rs
#[test] fn newton_per_metre_has_the_symbol_n_per_m() { assert_eq!(Unit::NewtonPerMetre.symbol(), "N/m"); }
// native/tests/round_trip.rs
#[test] fn a_newton_per_metre_number_round_trips_as_n_per_m() { /* the written entry holds {"n_per_m": 250.0}; read back equal */ }
// cloth/tests.rs
#[test] fn a_pin_reads_its_target_point_and_strength() { /* to = a cube, at = (1, 2, 3), strength 250: PinView { to: Some(cube), at: (1, 2, 3), strength_n_m: 250.0, .. } */ }
#[test] fn a_pin_without_a_target_reads_as_a_space_pin_at_default_strength() { /* to == None, strength_n_m == DEFAULT_PIN_STRENGTH_N_M */ }
#[test] fn a_pin_strength_outside_one_to_one_hundred_thousand_is_refused() { /* insert with 0.5 and 100_001.0: both Err, document unchanged */ }
#[test] fn a_pin_cannot_be_pinned_to_a_named_view() { /* to = a scene.view object: EditError::RefTarget */ }
#[test] fn pin_values_read_back_to_the_same_view() { /* PinView::read of an object inserted from view.values() == view */ }
#[test] fn migrating_version_one_renames_held_to_at() { /* a version-1 section entry with one sim.pin {held: point3 (4, 5, 6)} and one sim.cloth: after migrate_section(1, json) the pin has at == (4, 5, 6) and no held; the cloth entry is unchanged */ }
// native/tests/cloth.rs
#[test] fn a_version_one_file_opens_its_pins_as_space_pins_at_default_strength() {
    // Write a file with a catalog whose sim section is version 1 and whose pin kind is the earlier one
    // (piece, anchor, held), holding one pin held at (10, 20, 30) mm and one recorded history step.
    // Read it with the current catalog (section version 2, migrate_section).
    // Pass: the pin reads with to == None, at == (10, 20, 30), strength_n_m == DEFAULT_PIN_STRENGTH_N_M;
    // the warnings hold LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::SectionMigrated { namespace: sim } }.
}
// sim_mod/tests.rs
#[test] fn the_sim_section_is_version_two_with_a_migration() {}
// units/tests.rs
#[test] fn a_newton_per_metre_value_shows_unconverted_with_its_symbol() { /* to_display(NewtonPerMetre, 250.0) == 250.0 under every length and angle unit; suffix "N/m" */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc` and `cargo test -p seamwright-ui units`: the new tests fail to compile.
- [ ] **Step 3: Implement** the unit, the pin kind, `PinView`, the constants (`DEFAULT_PIN_STRENGTH_N_M` = `S` from the readings) and `migrate_section`; register the migration in `SimMod`; change `sim.add_pin`'s parameters as stated; rename every read and write of `held` to `at` in the sim and ui files above (find them with the compiler and a search for `"held"` and `PinView`); update `en.json`.
- [ ] **Step 4: Run** `cargo test --all` (every test passes, the renamed ones unchanged in what they assert) and both clippy runs (`cargo clippy --all-targets -- -D warnings` and the missing-docs run): no warnings. Check that no project file the tests open as a fixture stops opening.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Store a pin's target and strength and read older pins as space pins

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a pin stores what it is pinned to, where, and how strongly, in newtons per metre; a version-1 file opens with space pins at the default strength; every existing test passes.

### Task 3: Lines in the 3D renderer

The owner's design draws each pin at its place with its held spot joined to it by a line, and a started pin's line follows the pointer. This task delivers line drawing in the 3D renderer; the view fills the lines in Task 7.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs`, `src/seamwright-render/src/view3d/gpu/tests.rs`, `src/seamwright-render/src/view3d/mod.rs` (re-export), `src/seamwright-ui/src/view3d/view.rs` (add `lines: Vec::new()` to its `View3dScene` literal; nothing else)

**Interfaces:**
- Consumes: `View3dRenderer`, `GrowBuffer`, `push_flat`, `wire_pipeline`, `PIN_COLOUR`.
- Produces:

```rust
/// A line to draw in world millimetres, depth-tested, in the pin colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLine { pub from: DVec3, pub to: DVec3 }
// View3dScene gains: pub lines: Vec<SceneLine>  (Default: empty)
```

Rules: `upload` writes the lines into a new `lines` buffer (two flat vertices per line in `PIN_COLOUR`); `paint` draws them right after the cloths and wireframe edges with the existing depth-tested line pipeline `wire_pipeline`, in every display mode.

- [ ] **Step 1: Write the failing tests** in `gpu/tests.rs` (offscreen through `gpu_device` and `render_offscreen`):

```rust
#[test] fn a_scene_line_is_drawn_in_the_pin_colour() { /* a line across the view at the target depth: the pixel at the projection of its midpoint is the pin colour, in Lit, Shaded and Wireframe */ }
#[test] fn a_scene_line_behind_a_solid_is_hidden() { /* the same line behind a sphere that covers its midpoint: that pixel is not the pin colour */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-render view3d::gpu`: the tests fail to compile.
- [ ] **Step 3: Implement** `SceneLine`, the `lines` field and buffer, the paint call, the re-export, and the one line in `view.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo build -p seamwright-ui` and both clippy runs on the two crates: all pass, no warnings.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Draw lines in the 3D view

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a `View3dScene` carries lines that draw in the pin colour with depth testing.

### Task 4: Pins as springs, the floor and pin places

The owner asked that a pin's held cloth be pulled toward the pin during a run, one way, with each pin's strength; that a pin on a primitive or a cloth follow it; and that the world have a floor plane that nothing simulated goes below. This task delivers the solver side: the pin spring, the places of all pin kinds, the floor as a contact obstacle, the removal of fixed vertices, and the scene that binds document pins to the solver.

**Files:**
- Create: `src/seamwright-sim/src/energy/pin.rs`, `energy/pin/tests.rs`, `src/seamwright-sim/src/place.rs`, `place/tests.rs`, `solver/tests/pins.rs`, `solver/tests/floor.rs`
- Modify: `src/seamwright-sim/src/lib.rs`, `energy/mod.rs`, `contact.rs`, `contact/tests.rs`, `linear.rs`, `linear/tests.rs`, `solver/mod.rs`, `solver/tests/mod.rs`, `solver/tests/stepping.rs`, `solver/tests/hanging.rs`, `solver/tests/cantilever.rs`, `scene.rs`, `scene/tests.rs`, `worker.rs` (doc examples), `worker/tests.rs`, `control/tests.rs`

**Interfaces:**
- Consumes: Task 2's `PinView` and `DEFAULT_PIN_STRENGTH_N_M`; `solid_of`, `Solid::signed_distance`, `Solid::to_world`; `PieceCloth`, `PieceMesh`, `nearest_vertex`, `COTTON` (thickness 2 mm).
- Produces:

```rust
// solver
pub struct SimPin { pub vertex: u32, pub goal: PinGoal, pub strength_n_m: f64 }
pub enum PinGoal {
    Point(DVec3),                                              // world mm, before the floor raise
    Cloth { piece: usize, corners: [u32; 3], weights: DVec3 }, // scene piece index; corners counter-clockwise in the pattern plane
}
// SimPiece.pins: Vec<SimPin>
// place (public items re-exported at the crate root)
pub struct PlacedPin { pub pin: ObjectId, pub place: DVec3, pub spot: DVec3 } // world mm
pub fn pin_places(document: &Document, cloths: &[PieceCloth]) -> Vec<PlacedPin>;
pub(crate) fn locate(mesh: &PieceMesh, point: DVec2) -> ([u32; 3], DVec3);
pub(crate) fn cloth_point(corners: [DVec3; 3], weights: DVec3, offset: f64) -> DVec3; // offset in the corners' unit, along the front normal
pub(crate) fn above_floor(place: DVec3, thickness: f64) -> DVec3;                  // y raised to at least thickness
pub(crate) fn resolve(pin: &PinView, document: &Document, cloths: &[PieceCloth], thickness_mm: f64) -> Option<(usize, SimPin)>;
// energy::pin
pub(crate) struct PinSpring { pub(crate) strength_n_m: f64 }
impl PinSpring {
    pub(crate) fn energy(&self, x: DVec3, place: DVec3) -> f64;    // J, x and place in metres
    pub(crate) fn gradient(&self, x: DVec3, place: DVec3) -> DVec3; // N
    pub(crate) fn hessian(&self) -> DMat3;                         // N/m, strength times the identity
}
// linear: the fixed-row masks go
pub(crate) fn pcg(matrix: &BlockMatrix, rhs: &[DVec3], x: &mut [DVec3], tolerance: f64, max_iterations: usize) -> PcgReport;
// SymmetricGaussSeidel::new(matrix: &BlockMatrix)
```

Rules the code keeps:
- **The spring** is the plan's Choices formula. **Places** follow the plan's Choices ("Places"): `resolve` returns the index in `cloths` of the held piece and a `SimPin` with `vertex = nearest_vertex(mesh, anchor)`, strength from the pin, and the goal: none target → `Point(at)`; a primitive → `Point(world + n · thickness_mm)` with `world = solid.to_world()` applied to `at` and `n = solid.signed_distance(world).normal`; a piece → `Cloth` with `locate` of `(at.x, at.y)` in that piece's mesh. It returns `None` when the held piece or the target piece has no cloth in `cloths` or the target is neither a primitive nor a piece.
- **Each step** the solver computes every pin's place from the positions at the start of the step: `Point` as given, `Cloth` by `cloth_point` of the target's start positions with the thickness; then `above_floor` with the thickness. It adds the `PinSpring` energy, gradient and Hessian of each pin to its vertex. No vertex is fixed: `fixed` goes from `Solver`, the step, `pcg` and `SymmetricGaussSeidel`.
- **The floor** is one more obstacle after the solids in `targets`, `penalty` and `Friction::lagged`: gap y (metres) with normal +Y, the same target rule (`MAX_PUSH_M`), stiffness and friction. The solver evaluates contact for every vertex whether or not the scene has solids.
- **`sim_scene`** builds each piece's pins with `resolve` (thickness from the scene's fabric); two pins on one vertex both pull. **`pin_places`** reads every pin, resolves it against `cloths` (whose positions are what the caller draws), and gives `spot` = the held vertex's position and `place` = the goal's place with the floor raise, in millimetres.
- Tests that assumed a fixed vertex now assert the spring: `pinned_vertices_stay_at_their_held_positions` becomes `pinned_vertices_rest_within_half_a_millimetre_of_their_places`; doc examples build `pins: vec![]` or a `SimPin`. Remove `pcg_keeps_fixed_rows_unchanged` and `the_preconditioner_is_zero_on_fixed_rows`, whose subject no longer exists. The hanging sheet, cantilever, sphere and cube criteria stay as stated.

- [ ] **Step 1: Write the failing tests.**

```rust
// energy/pin/tests.rs
#[test] fn pin_spring_gradient_and_hessian_match_finite_differences() { /* at d = 0.5 mm and d = 300 mm */ }
// contact/tests.rs
#[test] fn the_floor_pushes_a_vertex_inside_its_thickness_up() { /* y = 1 mm: gradient.y < 0, i.e. the force points up */ }
#[test] fn the_floor_leaves_a_vertex_above_its_thickness_alone() { /* y = 5 mm: zero energy */ }
#[test] fn friction_on_the_floor_opposes_slip() {}
#[test] fn the_floor_is_an_obstacle_in_a_scene_without_primitives() { /* targets(&[], x, t).len() == 1 */ }
// place/tests.rs
#[test] fn locate_gives_the_triangle_and_weights_of_a_point_inside() { /* weights sum to 1, all >= 0, reproduce the point within 1e-9 mm */ }
#[test] fn locate_orders_the_corners_counter_clockwise() {}
#[test] fn a_cloth_pin_point_outside_its_piece_uses_the_nearest_mesh_point() { /* point 30 mm outside an edge: weights reproduce the nearest point on that edge within 1e-9 mm */ }
#[test] fn a_space_pin_is_placed_at_its_point() {}
#[test] fn a_primitive_pin_is_placed_one_thickness_off_the_surface_and_moves_with_the_primitive() { /* sphere top: place == top + (0, 2, 0) within 1e-9; sphere moved by (0, 0, 200): place moved by the same */ }
#[test] fn a_cloth_pin_is_placed_on_the_other_cloth_one_thickness_off_its_front() { /* flat piece at rotation zero: place == mapped point + (0, 0, 2) */ }
#[test] fn a_place_below_the_floor_is_raised_to_the_thickness() { /* space pin at y = -50: place.y == 2 */ }
// scene/tests.rs
#[test] fn sim_scene_binds_each_pin_to_the_vertex_nearest_its_anchor_with_its_strength() {}
#[test] fn two_pins_on_one_vertex_both_pull() {}
// solver/tests/pins.rs (Normal settings unless stated; pass criteria in the first comment of each test)
#[test] fn a_pin_holds_a_500_mm_square_within_half_a_millimetre() { /* T1's hold scene at DEFAULT_PIN_STRENGTH_N_M: settled within 2,400 steps; |spot - place| <= 0.5 mm */ }
#[test] fn a_far_pin_brings_its_corner_across_and_the_cloth_settles() { /* T1's crossing scene at DEFAULT_PIN_STRENGTH_N_M: every position finite at every step; settled within 2,400 steps; spot within 0.5 mm of the new place */ }
#[test] fn a_weak_pin_sags_by_the_load_over_its_strength() { /* 200 mm square hung from one corner at WEAK (5 N/m): settled; sag within 10% of weight / strength */ }
#[test] fn a_pin_on_a_sphere_holds_its_spot_one_thickness_off_the_surface() { /* settled: spot within 1 mm of the place */ }
#[test] fn a_cloth_pin_does_not_pull_what_it_is_pinned_to() { /* Fitting, 240 steps: piece A hanging from two space pins, with and without piece B pinned to it: A's positions agree within 0.1 mm */ }
#[test] fn a_spot_pinned_to_its_own_piece_settles() { /* settled within 4,800 steps; spot within 1 mm of its place */ }
#[test] fn two_pieces_pinned_to_each_other_settle() { /* settled within 4,800 steps; every position finite */ }
#[test] fn a_pin_below_the_floor_holds_its_spot_on_the_floor() { /* space pin at (0, -50, 0): settled spot within 1 mm of (0, 2, 0) */ }
// solver/tests/floor.rs
#[test] fn a_piece_dropped_on_the_floor_rests_on_it() { /* 500 mm square level at y = 100 mm, no solids: settled within 2,400 steps; every y within 1.5 to 2.5 mm */ }
#[test] fn a_piece_starting_below_the_floor_rises_at_most_one_millimetre_a_step() { /* level at y = -20 mm: no vertex rises more than 1.05 mm in a step; after settling every y >= 1.5 mm */ }
#[test] fn a_primitive_below_the_floor_still_holds_cloth() { /* 200 mm cube moved to y = -150 (top at 50 mm), the square dropped over it: settled; every vertex above the top face within 52 +/- 1.5 mm */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim`: the new tests fail to compile.
- [ ] **Step 3: Implement** `energy/pin.rs`, `place.rs`, the floor in `contact.rs`, the masks' removal in `linear.rs`, the solver changes and `sim_scene`; re-export `SimPin`, `PinGoal`, `PlacedPin` and `pin_places` in `lib.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` (all pass, the solver scenes included), `cargo test -p seamwright-sim --doc`, `cargo build --all` and both clippy runs on the crate: no warnings.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Pull pinned cloth with springs and add the floor

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: no vertex is fixed; pins pull their spots to places on space points, primitives and cloths with a spring; every cloth vertex rests on or above the floor.

### Task 5: What moves a pin, Reset, and Flip Pin

The owner asked that a pin always move with what it is pinned to and never with the cloth it binds; that deleting what a pin is pinned to remove the pin; and for a button that flips the two sides of a pin, active only when cloth is pinned to cloth. This task delivers the after-edit rule changes, Reset leaving pins alone, the `sim.flip_pin` command, its button next to the Pin tool and its exit-case row.

**Files:**
- Modify: `src/seamwright-sim/src/rule.rs`, `rule/tests.rs`, `src/seamwright-sim/src/sim_mod/mod.rs`, `sim_mod/tests.rs`, `src/seamwright-sim/src/fixtures.rs`, `src/seamwright-sim/src/lib.rs`
- Modify: `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/sim.rs`

**Interfaces:**
- Consumes: Task 2's `PinView` and `sim.add_pin` parameters; `rigid_motion`, `Rigid2d::apply`; `CommandDef::with_enabled_because`; `registrar.panel_toolbar_item`.
- Produces:

```rust
pub const CMD_FLIP_PIN: &str = "sim.flip_pin";                           // "Flip Pin"
pub const MSG_FLIP_NEEDS_CLOTH_PINS: &str = "sim.flip_needs_cloth_pins"; // "Select pins that pin cloth to cloth."
impl Icon { pub const ARROW_RIGHT_ARROW_LEFT: Icon = Icon('\u{f0ec}'); } // Font Awesome Free solid
// fixtures (cfg(test)): add_pin_to(session, piece, anchor, to: Option<ObjectId>, at: DVec3) -> ObjectId
```

Rules:
- **The rule** (`keep_cloth_in_step`): first, when any touched id names no object now, remove every pin whose `to` names no object (this runs before the pattern-or-simulation check, so deleting a primitive removes its pins in the same undo step). A placement changed by the edit carries the stored cloth positions only; pins stay. A rigid 2D motion of a piece moves the `anchor` of pins held on it (as now) and the (x, y) of `at` of pins pinned to it, z unchanged. Every other rule step is unchanged.
- **Reset** sets cloth positions only; pins stay where they are.
- **Flip Pin**: enabled per the plan's Choices, else disabled with `MSG_FLIP_NEEDS_CLOTH_PINS`. One edit, label `sim.flip_pin`: each selected pin gets `piece = to`, `to = Some(piece)`, `anchor = (at.x, at.y)`, `at = (anchor.x, anchor.y, 0)`; `strength` unchanged.
- **The button** is in the 3D view's tool grid right after the Pin tool button, icon `ARROW_RIGHT_ARROW_LEFT`; no menu entry, no shortcut. `en.json`: `command.sim.flip_pin` "Flip Pin" and `message.sim.flip_needs_cloth_pins` "Select pins that pin cloth to cloth.".
- **The exit-case row** for `sim.flip_pin` in `exit_cases/sim.rs` is `grid_only`: setup two pieces and one pin of the first pinned to the second, selected; check: the pin's `piece` and `to` are swapped.

- [ ] **Step 1: Write the failing tests.**

```rust
// rule/tests.rs
#[test] fn typing_a_new_placement_carries_the_drape_and_leaves_the_pins() { /* replaces typing_a_new_placement_carries_the_drape_and_pins: cloth positions move by the offset; every pin's at is unchanged */ }
#[test] fn rotating_a_piece_in_2d_moves_the_target_points_of_pins_pinned_to_it() { /* rotate the target piece 30 degrees about a point: at.x, at.y moved by that rotation within 1e-9 mm; at.z unchanged */ }
#[test] fn deleting_a_primitive_removes_the_pins_pinned_to_it_and_undo_restores_them() { /* seamwright.delete on the sphere: its pins gone in one undo step; undo; compare with the original */ }
#[test] fn deleting_a_piece_removes_the_pins_pinned_to_it() {}
#[test] fn moving_a_primitive_leaves_its_pins_stored_point_unchanged() { /* scene.transform the sphere: at (its own frame) unchanged */ }
// sim_mod/tests.rs
#[test] fn reset_leaves_pins_where_they_are() { /* replaces reset_moves_pins_to_their_flat_placed_anchors */ }
#[test] fn add_pin_with_a_target_inserts_it_at_default_strength_and_undo_removes_it() { /* run, undo, compare */ }
#[test] fn flip_swaps_the_two_sides_of_a_cloth_pin_and_keeps_its_strength() { /* strength 300 kept; run, undo, compare */ }
#[test] fn flipping_a_self_pin_swaps_its_two_spots_and_undo_restores_it() {}
#[test] fn flip_is_disabled_when_one_selected_pin_is_pinned_to_a_primitive() { /* disabled_reason == MSG_FLIP_NEEDS_CLOTH_PINS */ }
#[test] fn flip_is_disabled_with_no_pin_selected() {}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim rule:: sim_mod::`: the tests fail.
- [ ] **Step 3: Implement** the rule and Reset changes, `sim.flip_pin` and its message (registered in `register_document`), the fixture, the exports, the icon, the button, the strings and the exit-case row.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim`, `cargo test -p seamwright-ui` (the exit cases and the string-key tests included) and both clippy runs: all pass, no warnings.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Move pins only with their targets and add Flip Pin

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: editing a held piece never moves a pin; deleting a target removes its pins in one undo step; Reset leaves pins; Flip Pin swaps a cloth-to-cloth pin and is off for any other selection.

### Task 6: Normal-mode timing after the change

The owner set a limit: the solver's speed in Normal mode must not get worse by more than the run-to-run spread of the timing check. This task measures it on the finished solver. It commits nothing.

**Files:**
- Modify: `temp/pins-and-floor-run/readings.md` (append)
- Scratch: a worktree at `BASE_COMMIT` (from the readings) under `temp/pins-and-floor-run/base/`

**Interfaces:**
- Consumes: the timing command of Task 1 step 1; `BASE_COMMIT`.
- Produces: `AFTER_NORMAL_MS` and a second set of base readings, both in `readings.md`.

- [ ] **Step 1:** With nothing else building or running, build the timing test in release in both the base worktree and the branch worktree.
- [ ] **Step 2:** Run the timing command ten times, alternating base, branch, base, branch, and so on (five each). Record each "best of three: Normal X ms per step". Each branch run passes its own assertions (Normal at least twice as fast as Fitting; 600 to 650 vertices).
- [ ] **Step 3: Compare.** Pass when mean(branch) − mean(base) ≤ largest(base) − smallest(base), all from this task's ten runs. Record both means, the spread and the result, with Task 1's readings beside them. A fail stops this lane: report the readings; the owner decides.
- [ ] **Step 4:** `trash temp/pins-and-floor-run/base`, then `git worktree prune`.

Done looks like: `readings.md` holds the ten runs, the two means, the spread and a pass.

### Task 7: The two-click Pin tool and pins drawn at their places

The owner asked that pins be made with two clicks of the Pin tool (the spot on the cloth, then the spot on what it is pinned to, or empty space for a point in space), that a click on an existing pin select it so the property panel shows its strength, and that each pin be drawn at its place with its held spot joined to it. This task delivers the tool and the drawing. Their window tests come in Task 8, after the owner has seen the behaviour (Stop A).

**Files:**
- Modify: `src/seamwright-ui/src/view3d/pins.rs`, `src/seamwright-ui/src/view3d/cloth.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/mod.rs` (only for the tool-off cancel, if the started pin cannot be cleared from `view.rs`), `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod pin_points;`)
- Create: `src/seamwright-ui/src/view3d/tests/pin_points.rs`
- Modify: `src/seamwright-ui/src/view3d/tests/pins.rs`: remove `clicking_cloth_with_the_pin_tool_adds_a_pin_at_the_nearest_vertex`, `clicking_a_pin_with_the_pin_tool_removes_it` and `a_pin_added_while_simulating_holds_its_vertex`, whose behaviour this task replaces (Task 8 writes their successors); keep the others passing.

**Interfaces:**
- Consumes: Task 3's `SceneLine` and `View3dScene::lines`; Task 4's `pin_places` and `PlacedPin`; Task 2's `CMD_ADD_PIN` parameters `piece`, `anchor`, `to`, `at`; `ClothHit`, `pick`, `Camera` (`eye`, `target`), `Solid::to_world`.
- Produces (crate-private):

```rust
pub(crate) struct StartedPin { pub(crate) piece: ObjectId, pub(crate) anchor: DVec2, pub(crate) spot: DVec3 }
pub(crate) enum PinClick { Select(ObjectId), Start(StartedPin) }
pub(crate) struct PinEnd { pub(crate) to: Option<ObjectId>, pub(crate) at: DVec3, pub(crate) world: DVec3 }
pub(crate) fn first_click(layer: &ClothLayer, document: &Document, solids: &[(ObjectId, Solid)], ray: &Ray3) -> Option<PinClick>;
pub(crate) fn second_click(layer: &ClothLayer, solids: &[(ObjectId, Solid)], started: &StartedPin, view_direction: DVec3, ray: &Ray3) -> PinEnd;
pub(crate) fn space_point(ray: &Ray3, spot: DVec3, view_direction: DVec3) -> DVec3; // the ray meets the plane through spot with normal view_direction
pub(crate) fn local_point(solid: &Solid, world: DVec3) -> DVec3;                    // the inverse of solid.to_world()
// ClothLayer gains: pattern_point(&self, hit: &ClothHit) -> Option<DVec2> (the hit by the hit triangle's barycentric weights, pattern mm)
```

Rules:
- **First click** (no started pin): the plan's Choices ("The Pin tool"). A pin marker sets the selection to that pin. Cloth starts a pin: `anchor` and `spot` are the hit triangle's vertex nearest the hit point (pattern and drawn positions). Nothing else happens.
- **Second click:** `second_click` takes the nearest hit among every primitive of `solids` and every drawn cloth (locked ones included; pins are not targets): a primitive gives `to = Some(id)`, `at = local_point(solid, hit)`, `world = hit`; a cloth gives `to = Some(piece)`, `at = (pattern_point.x, pattern_point.y, 0)`, `world = hit`; no hit gives `to = None` and `at = world = space_point(ray, spot, view_direction)`, where `view_direction` is the camera's unit direction from `eye` to `target`. The view then runs `sim.add_pin` once with `piece`, `anchor`, `to`, `at` (one undo step) and forgets the started pin.
- **While a pin is started** the view adds a `SceneLine` from `spot` to `second_click(..).world` at the pointer's hover position. Escape cancels the started pin and keeps the tool on; turning the Pin tool off (its button, Escape with no started pin, the Transform tool) cancels it.
- **Drawing:** `ClothLayer::build` gets pin markers from `pin_places` over the cloths it draws (the snapshot's positions while running), a marker at each `place` and a `SceneLine` from each `spot` to its `place`; pin picking uses the markers at those places.

- [ ] **Step 1: Write the failing tests** in `view3d/tests/pin_points.rs` (pure functions, no window):

```rust
#[test] fn space_point_lies_on_the_plane_through_the_spot_facing_the_camera() { /* (result - spot) . view_direction == 0 within 1e-9; result on the ray within 1e-9 */ }
#[test] fn local_point_maps_a_hit_on_a_turned_scaled_sphere_to_its_own_frame() { /* solid.to_world() applied to local_point(solid, p) == p within 1e-9 */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::pin_points`: the tests fail to compile.
- [ ] **Step 3: Implement** the tool, the drawing and the cancel rules; remove the three window tests named above.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all remaining tests pass) and both clippy runs on the crate: no warnings.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Make pins with two clicks and draw them at their places

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: two clicks pin a cloth spot to a primitive, a cloth or a point in space; a click on a pin selects it; every pin is drawn at its place joined to its spot.

### Stop A: show the Pin tool to the owner (stops this lane)

The owner's testing rule: new behaviour runs once end to end, and is shown, before its window tests are written. The main session does this; the lane waits for the owner's answer.

- [ ] Build and run the program from the branch (`cargo run --release -p seamwright`). Drive it with posted window messages and capture each step with PrintWindow, never moving the user's mouse; save the captures under `temp/pins-and-floor-run/showing/a/`.
- [ ] The sequence: add a sphere and a 500 mm square piece above it; with the Pin tool, click a cloth corner (a line follows the pointer), click the sphere; pin a second corner to the sphere, a third to empty space; click a pin (the property panel shows Strength in N/m) and type 500; pin a second piece's corner to the first piece; select that pin and click Flip Pin; turn Simulate on until the cloth settles (pulled to its pins, nothing below the floor); select the sphere pin and show Flip Pin disabled.
- [ ] Show the owner the captures, each with one plain line on what it shows. Wait for the owner's answer before Task 8. A correction from the owner goes back to Task 7 as a fix.

### Task 8: Window tests of the Pin tool and the strength field

The owner asked that every test fail without its change and pass with it, written after the owner saw the behaviour (Stop A). This task delivers the window tests of the two-click tool, pin drawing, a pin added while simulating, and the strength field.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/tests/pins.rs`

**Interfaces:**
- Consumes: the `Shell` fixture (`click_view3d`, `view3d_point`, `move_view3d`, `press`, `type_into`), `ShellApp::sim`, `Snapshot`, Task 4's `pin_places`, Task 2's `PinView` and `DEFAULT_PIN_STRENGTH_N_M`. No production code changes.
- Produces: tests only.

- [ ] **Step 1: Write the tests** (positional clicks; a point is clicked where the active camera projects it):

```rust
#[test] fn the_first_click_on_cloth_starts_a_pin_and_adds_nothing() {}
#[test] fn a_second_click_on_a_sphere_pins_the_spot_to_the_sphere() { /* one sim.pin: to == sphere; sphere.to_world() applied to at lies within 0.5 mm of the clicked surface point; strength == DEFAULT_PIN_STRENGTH_N_M; one undo step removes it */ }
#[test] fn a_second_click_on_another_piece_pins_to_its_pattern_point() { /* to == the other piece; at.z == 0; (at.x, at.y) inside that piece */ }
#[test] fn a_second_click_on_the_same_piece_pins_it_to_itself() {}
#[test] fn a_second_click_on_empty_space_pins_to_the_plane_through_the_spot() { /* to == None; (at - spot) . view_direction within 1e-6 mm of 0 */ }
#[test] fn escape_cancels_a_started_pin_and_keeps_the_tool_on() {}
#[test] fn turning_the_tool_off_cancels_a_started_pin() {}
#[test] fn clicking_a_pin_with_the_pin_tool_selects_it() { /* selection == [pin]; the property panel shows a Strength field reading in N/m */ }
#[test] fn a_pin_is_drawn_at_its_place_joined_to_its_spot() { /* the built scene has a pin marker at pin_places' place and a line from the spot to it */ }
#[test] fn a_started_pin_draws_a_line_to_the_pointer() {}
#[test] fn a_pin_added_while_simulating_pulls_its_spot_to_the_pin() { /* Simulate on; add a space pin 100 mm from its spot; within a 60 s bound the snapshot spot is within 1 mm of the place once settled */ }
#[test] fn moving_the_sphere_by_typing_carries_its_pins() { /* type the sphere's position in the property panel: each pin place moves by the same offset within 1e-6 mm */ }
#[test] fn the_strength_of_a_selected_pin_is_typed_in_the_property_panel() { /* type 500: strength_n_m == 500; one undo step */ }
#[test] fn typing_a_strength_outside_its_range_changes_nothing() { /* 0 and 200000: the pin keeps its strength; no undo step */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::pins`: all pass. Then check each new test against `first-drape` (Global Constraints): each fails there.
- [ ] **Step 3: Run** `cargo test -p seamwright-ui` and both clippy runs on the crate: all pass, no warnings.
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Test the two-click pin tool and the pin strength through the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the tool, the drawing, a pin added during a run and the strength field are tested through the window, each test failing on the base commit.

### Stop B: show the exit scenario to the owner (stops this lane)

- [ ] The main session runs the program from the branch and goes once through the six situations of Task 9 by hand-driven window messages (no real mouse), capturing each result with PrintWindow under `temp/pins-and-floor-run/showing/b/`, and shows the owner the captures with one plain line each. Wait for the owner's answer before Task 9. A correction goes back to the task that owns the behaviour.

### Task 9: The exit check through the window

The owner's design ends with an exit check through the window. This task delivers it, one test per situation, written after the owner saw the scenario (Stop B).

**Files:**
- Create: `src/seamwright-ui/src/app/tests/pins_exit.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod pins_exit;`)

**Interfaces:**
- Consumes: the `Shell` fixture and `FakeDialogs`, `ShellApp::sim`, `Snapshot`, Task 4's `pin_places`, Task 2's `PinView`, `WEAK` (5 N/m, Task 1's outcome), `Solid::signed_distance`. No production code changes.
- Produces: six tests.

Every test builds its scene through the window: pieces from the menu with their size typed, 3D position and rotation typed in the property panel, primitives from the 3D grid, pins with the Pin tool (clicks where the camera projects the stated points), strengths typed in the property panel, Simulate and Flip Pin clicked in the 3D grid. A run is read from the snapshot until settled, with a wall bound of 120 s that fails the test.

- [ ] **Step 1: Write the tests:**

```rust
#[test] fn a_square_pinned_to_a_sphere_follows_the_sphere_moved_by_typing() {
    // A 500 mm square level at y = 450 over the default sphere; two adjacent corners pinned to the sphere at
    // (-100, 261.8, 0) and (100, 261.8, 0) mm, the third corner to space; Simulate until settled, Simulate off.
    // Type the sphere's position (0, 150, 200). Simulate until settled.
    // Pass: the two corners rest within 1 mm of their places (pin_places) after the second run, and those places
    // moved by (0, 0, 200) within 1e-6 mm.
}
#[test] fn a_piece_pinned_to_another_rests_on_its_place() {
    // A second 200 mm square's corner pinned to a spot on the first, hung from two space pins.
    // Pass: once both settle, the second piece's spot is within 1 mm of its place on the first.
}
#[test] fn a_piece_dropped_beside_the_cube_settles_on_the_floor() {
    // A 500 mm square level at y = 300 beside the default cube (centre x = 600 mm).
    // Pass: settled; no vertex below y = -2 mm (height 0 less the collision thickness).
}
#[test] fn a_weak_pin_hangs_lower_than_a_strong_one() {
    // Two 200 mm squares, each hung from one corner by a space pin at the same height, 400 mm apart;
    // type WEAK into one pin's Strength, the other keeps the default.
    // Pass: settled; the weak pin's corner is at least 5 mm lower than the strong pin's corner.
}
#[test] fn flipping_a_cloth_pin_moves_the_other_piece_and_the_button_is_off_for_a_sphere_pin() {
    // Piece A hung from two space pins; piece B lying on the floor; B's corner pinned to a spot on A; settle.
    // Select that pin, click Flip Pin, Simulate until settled.
    // Pass: A's spot rests within 1 mm of its place on B; B's corner moved less than 1 mm during the run.
    // Then pin a corner to a sphere and select that pin: the Flip Pin button reads disabled.
}
#[test] fn pins_keep_their_targets_and_strengths_through_save_and_reopen() {
    // One pin to a sphere (strength 500 typed), one to another piece, one to space; save, close, reopen.
    // Pass: every pin's piece, anchor, to and strength are equal, and at within 1e-9 mm.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui pins_exit` three times: passes each time. Check each test against `first-drape`: each fails there. A failure of a criterion is a fault in an earlier task: report the measured values and stop the lane.
- [ ] **Step 3: Run** `cargo test --all` (all pass) and both clippy runs on `seamwright-ui`: no warnings.
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Check pins on objects and the floor through the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the six exit situations pass through the real window.

### Task 10: Skills, tracking documents and the push gate

The project's rules require that a finished plan update every skill whose seams changed and every tracking document, and pass the push tier. This task delivers those updates; it changes no code.

**Files:**
- Modify: `.claude/skills/seamwright-codebase-sim/SKILL.md` (pins are uncapped springs toward places computed each step, how the default strength was measured, `place.rs` and `pin_places`, no fixed vertices, the floor obstacle, the rule changes, Reset leaving pins, `sim.flip_pin`, section version 2 with `migrate_section`; replace the gotcha "Two pins on one vertex: the smaller object id holds it" by "both pull"; the timing readings), `.claude/skills/seamwright-codebase-doc/SKILL.md` (`Unit::NewtonPerMetre` and its file key, the pin fields `to`, `at`, `strength`, the strength constants, the migration and the discarded history of a migrated file), `.claude/skills/seamwright-codebase-scene/SKILL.md` (the two-click Pin tool, pin selection, Flip Pin in the grid, pins drawn at places with lines), `.claude/skills/seamwright-codebase-render/SKILL.md` (`SceneLine`, `View3dScene::lines`), `.claude/skills/seamwright-codebase-ui/SKILL.md` and its `references/view3d.md` (the Pin tool rules, units in N/m), `.claude/skills/seamwright-codebase-core/SKILL.md` (the `seamwright-sim` row of the crate map: pins on objects and the floor)
- Modify: `docs/HISTORY.md`; `docs/TODO.md` only for a deferral; `docs/OPEN_BUGS.md` and `docs/POST_WORK_FINDINGS.md` only for what the run found

**Interfaces:**
- Consumes: every earlier task's merged code and `temp/pins-and-floor-run/readings.md`.
- Produces: documentation only.

- [ ] **Step 1: Update the skills** listed above. Describe only what the merged code does (`.claude/doc-truthfulness-rules.md`). `seamwright-codebase-cmd` needs no edit (no command-crate seam changed); say so in the report. Measure every changed `SKILL.md` with `(Get-Item <path>).Length` in PowerShell: each is below 20,000 characters; move detail into a reference file when one is not.
- [ ] **Step 2: Update the tracking documents.** `docs/PLAN.md`: add nothing for work this plan finishes, and keep the GPU solver milestone first; no edit is expected. `docs/HISTORY.md`: append a section headed with the date from `date +%F` and "Pins on objects and the floor": what was built, `S` and `WEAK` with their readings, why the pull has no cap, the timing readings before and after, and the exit values of Task 9. Keep each document's purpose statement unchanged.
- [ ] **Step 3: Run** `pnpm gate:commit` (exit 0) and commit:

```
Record pins on objects and the floor in the skills and the work log

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

- [ ] **Step 4: Run** `pnpm gate:push`: exit 0 with every push-tier gate passing. Do not push; the main session pushes when the owner says the work is complete.
- [ ] **Step 5:** `trash temp/pins-and-floor-run` once its readings are in `docs/HISTORY.md`.

Done looks like: every changed skill is current and under the size limit, `docs/HISTORY.md` has the dated section, and `pnpm gate:push` passes.

## Self-review

- **Spec coverage.** Two-sided pin and stored form: T2. Moves only with its target, never with the held piece; delete removes the pin; anchor follows a rigid 2D motion: T5. Spring pull, one way, strength per pin, default measured: T1, T2, T4. Uncapped pull, floor wins, one thickness off a surface, cycles, lag: T4. Floor for every cloth, nothing drawn, primitives may go below: T4 (not drawn: nothing draws it; T3 adds lines only). Two-click tool, plane through the first spot, Escape and tool change cancel, one undo step, select by click, Delete: T7, T8. Flip Pin, enabled rule, grid placement: T5, T7, T9. Drawing at the place with a line: T3, T7, T8. Old files and the section version: T2. Speed limit: T1, T6. Exit check: T9. The owner's testing rule: Stops A and B.
- **Step scan.** Exact values come from T1 as `S` and `WEAK`, named and recorded before use; no other value is left open.
- **Type consistency.** `PinView { piece, anchor, to, at, strength_n_m }`, `SimPin { vertex, goal, strength_n_m }`, `PinGoal::{Point, Cloth}`, `PlacedPin { pin, place, spot }`, `pin_places`, `SceneLine { from, to }`, `CMD_FLIP_PIN`, `MSG_FLIP_NEEDS_CLOTH_PINS`, `StartedPin`, `PinClick`, `PinEnd` are used under the same names in every task.
