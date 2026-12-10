# One Piece on a Cube Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build part 3.4 of Milestone 3 as the approved design describes: every pattern piece shown in the 3D view as flat cloth at a saved 3D placement; piece meshing with spade; the CPU reference solver (implicit Euler with Newton steps and preconditioned conjugate gradients, membrane, quadratic bending, gravity, damping, pins, collision with the four primitives with friction) in `seamwright-sim`; the Simulate switch running the solver on a worker thread; the grab tool, saved pins and Reset; moving and typing a piece's 3D placement; and the solver checks and the exit scene, a square piece draped over a cube.

**Architecture:** `seamwright-geom` gains exact signed distances to the solids. `seamwright-doc` gains a piece placement (two parameters of `pattern.piece` and a `Placement` type), a `cloth` module with the `sim.cloth` and `sim.pin` kinds and the load check of stored meshes, and two reads on the editor and the transaction. `seamwright-cmd` gains after-edit rules (registered functions that run inside every command edit) and a per-document pending edit (work held outside the document, written as its own undo step before the next edit of any command); `scene.transform` accepts pieces. `seamwright-sim` gains meshing, the fabric, the energies, contact, the linear solve, the solver, the worker thread, the after-edit rule that keeps cloth and pins in step with edits, the document commands, and `SimControl` with the Simulate command. `seamwright-render` draws cloth and pins and picks cloth. `seamwright-ui` wires the simulation into the shell, draws and picks cloth and pins, moves pieces with the gizmo, and adds the grab and pin tools.

**Tech Stack:** Rust, glam 0.34, spade 2 (new, owner-approved), std threads (`std::thread`, `Mutex`, `Condvar`), wgpu 30, egui 0.37 and egui_kittest. No other new dependency.

**Spec:** `docs/superpowers/specs/2026-12-09-one-piece-on-a-cube-design.md` (approved by the main session under the owner's delegation). The owner's own words: `temp/m3-4-run/user-words.md`.

**Execution method:** parallel (parallel-subagent-development)

## Model/Effort directives

Plan written by sdd-plan-writer-opus. Execution method: parallel (parallel-subagent-development). Builders: seamwright-coder (escalation seamwright-coder-opus). Reviews: seamwright-spec-reviewer and seamwright-code-reviewer as a pair, per review group (escalations seamwright-spec-reviewer-opus and seamwright-code-reviewer-opus). Final whole-branch review: sdd-final-reviewer. Never pass model or effort on a dispatch: each agent's frontmatter fixes them. The project's own agents are mandatory for implementation and review (project `.claude/CLAUDE.md`, Agent Dispatch).
Loop owner: the main session runs the dispatch loop.

## Buddy-check directives

- **Task 3: buddy check its diff.** It changes the order of document edits in every command run (a pending edit written before the first edit; after-edit rules inside every edit). A fault there corrupts undo history or loses a drape on save or close.
- **Task 6: buddy check its diff.** It changes the on-disk format: pieces gain two parameters that files from earlier builds lack and must read as defaults.
- **Task 7: buddy check its diff.** It changes the on-disk format and the read path every project open goes through: a new section, and a load check that removes objects before the history is read.
- **Task 14: buddy check its diff.** It adds the worker thread: its pacing, its stop and join, and the shared state the interface reads every frame.
- **Task 16: buddy check its diff.** It adds the run control: the pending edit that stops the worker and writes the drape, and the per-frame sync that restarts or ends runs. Ordering faults there lose a drape or fill the undo history.
- The owner delegated plan approval to the main session, which decides whether to run the two-reviewer checks; the offer is recorded in the run report. No other task changes concurrency or the on-disk format.

## Choices this plan makes

The design leaves these to the builder, or is silent on them. The plan decides each one here.

- **Placement layout.** Two parameters of `pattern.piece` in a new group `pattern.placement` ("3D placement"): `position` (a 3D point, millimetres, default (0, 0, 300)) and `rotation` (radians about world X, then Y, then Z, default zero), labelled "3D position" and "3D rotation". The names match the primitives' so `scene.transform` and the gizmo treat both alike. The pattern section stays at version 1: a stored piece without them reads the defaults, which is how earlier files open.
- **Default distance d = 300 mm** toward +Z: clear of every default primitive (the largest radius is 150 mm).
- **Cloth layout.** One `sim.cloth` object per piece that has a drape: `piece` (reference), `vertices` (list of 2D points, absolute pattern millimetres), `triangles` (list of whole numbers, three per triangle), `boundary` (whole number: the leading vertices that are the sampled outline, holes and internal lines), `positions` (list of 3D points, world millimetres). A piece without one is flat at its placement, meshed on demand; the mesher is deterministic, so the same piece gives the same mesh. Section `sim`, version 1, namespace `sim`.
- **Pin layout.** `sim.pin`: `piece` (reference), `anchor` (2D point, pattern millimetres), `held` (3D point, world millimetres). The solver binds a pin to the vertex of the piece's current mesh nearest its anchor.
- **How edits keep cloth in step (one rule for every command).** An after-edit rule of the simulation mod runs inside every command edit: a piece whose outline, internal contours, segments or points changed other than by one rigid 2D motion is a 2D edit and loses its `sim.cloth` (it becomes flat at its placement); a rigid 2D motion of every point of a piece (angle θ, offset d) sets the placement to R' = R·Rz(−θ), t' = t − R'·(d, 0) and moves the cloth's 2D vertices and the pins' anchors by the same motion, leaving world positions alone; a placement changed by the edit itself carries the drape and the pins' held positions rigidly; cloth and pins of a removed piece are removed. A flip is a reflection, not a rotation, so it is a 2D edit.
- **Meshing.** Particle distance 20 mm. Each segment is sampled at n = ceil(length / 20 mm − 1e-6) equal arc lengths, which is unchanged by a rigid motion. Spade 2 constrained Delaunay triangulation with refinement: minimum angle 25°, maximum triangle area √3/4 · (20 mm)² = 173.2 mm² (the equilateral triangle of the particle distance). Triangles are kept by an even-odd centroid test against the outline and the holes, so correctness does not rest on the library's outer-face flood fill. Source: Shewchuk 2002, "Delaunay refinement algorithms for triangular mesh generation"; spade's documentation.
- **Fabric (one cotton-like fabric, SI).** Area density 0.120 kg/m², warp stretch 2000 N/m, weft stretch 3000 N/m, shear 20 N/m, bending 4.5e-6 N·m (mean of the printed 3.3 and 5.7 µN·m), friction 0.41, collision thickness 2 mm. Source: Luible 2008 thesis, Annex G, "Cotton shirt woven (120 g/m²)" and the thesis simulator's default thickness of 2 mm, as quoted in the cloth-simulation skill, `references/fabric-parameters.md` sections 15 and 16; the source prints tensile as weft then warp and that order is unconfirmed there. Warp runs along the pattern's x axis and weft along y.
- **Membrane.** Orthotropic Saint Venant–Kirchhoff energy on the Green strain of each triangle's deformation gradient against its flat rest shape: energy per rest area ½ k_warp E11² + ½ k_weft E22² + 2 k_shear E12². Sources: Baraff and Witkin 1998, "Large steps in cloth simulation" (deformation gradient over a flat rest triangle); Volino, Magnenat-Thalmann and Faure 2009, "A simple approach to nonlinear tensile stiffness for accurate cloth simulation". The Newton matrix uses each triangle's exact Hessian projected to positive semi-definite by clamping its eigenvalues (Teran, Sifakis, Irving and Fedkiw 2005), eigenvalues by cyclic Jacobi (Golub and Van Loan 2013, 8.5).
- **Bending.** Quadratic bending, Bergou, Wardetzky, Harmon, Zorin and Grinspun 2006, with bending stiffness 4.5e-6 N·m; constant Hessian.
- **Integrator.** Backward Euler as minimisation of the incremental potential with Newton steps and a backtracking line search (Martin, Thomaszewski, Grinspun and Gross 2011; Gast, Schroeder, Stomakhin, Jiang and Teran 2015). Time step 1/240 s. At most 4 Newton iterations per step; a step ends when the largest vertex update is below 1e-5 m. Line search: Armijo constant 1e-4, halving at most 12 times. Gravity 9.81 m/s² along −Y. Mass-proportional (Rayleigh) damping 1.0 s⁻¹.
- **Linear solve.** Conjugate gradients with a 3×3 block-Jacobi preconditioner (Shewchuk 1994, "An introduction to the conjugate gradient method without the agonizing pain"; cloth-simulation skill `references/solvers-preconditioners.md` 6.2); stop at ‖r‖ ≤ 1e-4 ‖b‖ or 400 iterations. Pinned vertices are removed from the system (same file, 3.4).
- **Contact.** One-sided quadratic penalty on each vertex's signed distance to each primitive: energy ½ k (thickness − d)² while d < thickness, with k = 1.0e6 s⁻² times the vertex mass (a vertex at 2 m/s stops within 2 mm; the resting depth under gravity is g/k = 0.0098 mm). The Newton matrix uses the Gauss–Newton part k·n·nᵀ. Friction: the lagged smoothed Coulomb potential of Li et al. 2020, "Incremental Potential Contact", section 5, with the normal force and tangent plane taken at the start of the step and smoothing speed 1e-3 m/s. Signed distances: Quílez, "Distance functions" (public article) for the box, sphere, capsule and the exact cone.
- **Grab.** A spring of 50 N/m from the grabbed vertex to the pointer target.
- **Settle threshold.** Kinetic energy per kilogram of cloth below 2.0e-6 J/kg (root-mean-square speed 2 mm/s).
- **Scene pass criteria** (each stated in its test): hanging sheet, cantilever bend, drape over a sphere and the cube exit scene, in Tasks 11 and 12.
- **Cloth picking.** Ray against the drawn triangles (Möller and Trumbore 1997, "Fast, minimum storage ray-triangle intersection"); the nearest hit among primitives, cloth and pins wins. A pin marker is a sphere of 6 mm radius.
- **Worker and interface exchange.** One worker thread per running document owns its `Solver`. The interface reads the latest `Snapshot` (behind a `Mutex<Arc<Snapshot>>`) and sends the grab through a `Mutex` and `Condvar`; it never waits on a step. Before any command's first edit the session calls the document's pending edit, which stops the worker and writes the drape; each frame `SimControl::sync` restarts the run or ends it. Real-time pace; a backlog over 0.1 s is dropped.
- **Undo during a run** is recognised by the undo depth falling below its value after the pending edit, and turns Simulate off. Escape on a drag (a cancelled gesture) during a run is not an undo: the document returns to its state after the pending edit, a new run starts from the current cloth and Simulate stays on. Task 16 tests it: `cancelling_a_drag_while_running_keeps_simulate_on`.
- **Simulate** is enabled while a run is on or the document has a piece (reason message `sim.no_piece`, "The document has no pieces."). **Reset** is enabled when the document has a piece.
- **Menus and keys.** A new section `tools.simulation` in the Tools menu, after `tools.walk` and before `tools.more`, holds Simulate, Reset Cloth and the Pin tool. No default shortcut for any of the three. Grid icons (Font Awesome Free, solid): Simulate `PLAY` `'\u{f04b}'`, Reset `ARROW_ROTATE_LEFT` `'\u{f0e2}'`, Pin `THUMBTACK` `'\u{f08d}'`.
- **`sim.add_pin` is internal**: its references come from a click; it has run, undo and compare tests and no exit row, as with `pattern.lock`. Removing a pin uses the shared `seamwright.delete`.
- **Load check.** On open, a `sim.cloth` that fails to read or does not fit its piece is removed before the history is read, with `LoadWarning::ClothDiscarded`; a stored history that touches it then fails to apply and is discarded by the existing rule.
- **Documents not shown keep stepping.**
- **Optimised solver in test builds.** The workspace `Cargo.toml` sets `opt-level = 3` for the packages `seamwright-sim` and `spade` in the dev profile (which tests use), so the solver scenes and the window tests finish in CI.
- **Preference.** `Preferences::resume_simulation` (file key `resume_simulation`; missing reads false), shown as a check box "Resume simulation after a 2D edit".

## Owner-delegated rulings on the plan

The owner delegated approval of the design and this plan to the main session ("Write the design and the plan and execute when it lands. You can approve."). Rulings made under that delegation:

- Every choice in "Choices this plan makes" is accepted, with the Escape-on-drag rule changed as stated there (a cancelled drag keeps Simulate on).
- The new public interfaces the plan names (after-edit rules and pending edits in `seamwright-cmd`; `Transaction::before`, `Transaction::touched` and `Editor::open_gesture` in `seamwright-doc`) are approved. The design's rule that no command declares its edit kind needs them.
- The dev-profile `opt-level = 3` for the packages `seamwright-sim` and `spade` in the workspace `Cargo.toml` is approved: it changes build speed only, no lint level.
- Redo while Simulate is on gets its own disabled reason, `seamwright.redo_while_pending`, not the misleading "Nothing to redo".
- The typed 3D position and rotation live in the property panel (design goal 5), while the 2D position stays in the transform panel.
- Warp along the pattern x axis is intended: turning a piece in 2D turns it on the fabric, so its grain turns with it, as cutting a piece at an angle does. The run restarts after the edit, so the new grain takes effect.
- A stored history that a dropped cloth breaks is discarded by the existing rule. The load warning already covers the dropped cloth.
- The warp and weft order of the fabric source is unconfirmed. Task 24 adds a line to `docs/TODO.md` to confirm it before the fabric panel cites the values.
- Documents not shown keep stepping.
- Commits end with the Co-Authored-By line only: the project's identity gate refuses session links.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The owner asked for part 3.4 to be built as the approved design describes, no more and no less. No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Before starting, load the skill `seamwright-codebase-core`, then the skill of every folder the task reads or writes: `seamwright-codebase-geom` (`src/seamwright-geom/`), `seamwright-codebase-doc` (`src/seamwright-doc/`), `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-pattern` (pattern model, pattern commands, canvas), `seamwright-codebase-scene` (primitives, the 3D view, gizmo, picking), `seamwright-codebase-render` (`src/seamwright-render/`), `seamwright-codebase-ui` (`src/seamwright-ui/`). No skill covers `src/seamwright-sim/` yet: tasks there load the core skill and `3d-engine-development:cloth-simulation`, whose reference files hold the methods and sources named here. Before using an egui API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` before each commit (the git hook runs it too; run it yourself first). `pnpm gate:push` at the end of the plan (Task 24). Never `--no-verify`.
- No lint suppression (`#[allow]`, `#[expect]`) without the owner's per-instance approval; dead code is never approved. If a gate can only pass with a suppression, an allowlist entry, a new dependency other than spade, or an edit to `scripts/check-identity.mjs`, stop and report.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block (`pnpm docs:check-rust-examples`).
- Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside `mod.rs`, or `<stem>/tests/<subject>.rs` with fixtures in `<stem>/tests/mod.rs`), never inline. No public item named like a test helper (`test_*`, `*_for_test`) outside `#[cfg(test)]`.
- Code files stay under 5,000 lines. A file that would pass it stops the lane.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, spec, part, milestone or date references; no history narration; no names of proprietary software. A module's doc is an inner `//!` comment, never an outer doc on the `mod` item. State the unit of every physical value (millimetres, metres, radians, seconds, kilograms, newtons, joules, points, pixels). Cite the source of every algorithm (author, year, title, and section where there is one).
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only` (WGSL included, in the same `//` form).
- Only `seamwright-ui` and `seamwright` may depend on egui or a windowing crate (`pnpm lint:crate-deps`). `seamwright-sim` depends only on geom, doc and cmd in the workspace; threads use `std`.
- Lengths are millimetres and angles radians in the document; the solver uses metres, kilograms and seconds and converts at its boundary (`SimScene` in, `Snapshot` out).
- User-visible text is keyed. A fixed interface string is a `Text` variant: one row in `define_texts!` in `src/seamwright-ui/src/strings.rs` plus one line in `src/seamwright-ui/strings/en.json`. Engine text has an English fallback in its definition and a line in `en.json` under its derived key (`kind.<id>`, `param.kind.<kind>.<param>`, `param.command.<command>.<param>`, `command.<id>`, `property.<group id>`, `message.<key>`, `namespace.<namespace>`). `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key.
- Every new command that edits the document has a test that runs it, undoes it and compares the document with the original; every new non-internal command has an exit case row in `src/seamwright-ui/src/app/tests/exit_cases/`.
- Interface tests drive the real application through the egui_kittest `Shell` fixture with positional pointer events and real key events only, as the existing `view3d` tests do.
- Engine tests run without a window or a GPU. No test is skipped on CI. A test that waits on the worker thread waits with a stated bound and fails at the bound; it never sleeps a fixed time and hopes.
- No permanent deletion anywhere: `trash`, never `rm`.
- Cross-platform: Windows, macOS and Linux. No path separators or OS-specific folders in code. GPU code uses only what the software adapters CI installs provide: one sample, a `Depth32Float` depth buffer, no optional features.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- World space: millimetres, right-handed, Y up, ground at Y = 0. Rotation is three angles in radians about world X, then Y, then Z (`rotation_matrix` is `Rz · Ry · Rx`). A placement maps a pattern point (x, y) to `position + rotation_matrix(rotation) · (x, y, 0)`.
- The flat pattern is the rest state. A draped shape is never used as a rest shape.
- Public interface changes are limited to the ones this plan names in Interfaces blocks. The owner approved the design and gave the main session authority to approve this plan; that approval covers the interfaces named here and nothing else. A task that needs another public item stops and reports.
- A stated pass criterion or threshold that fails is reported with the measured values. Never loosen a threshold, a tolerance or a bound to make a test pass.
- Each task runs in its own git worktree with its own cargo build folder and merges with `--no-ff`.
- Commit each task's work as one commit with the message the task gives, ending with the line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No session link in any commit.

## Review Focus

Five inputs the design implies but its test list does not exercise, most likely first. Each has a test in the task that owns the code.

1. A piece that has a drape and pins is deleted (Simulate off or on): its cloth and pins go with it in the same undo step, and one undo brings all three back. Test: Task 15, `deleting_a_draped_pinned_piece_removes_its_cloth_and_pins_and_undo_restores_them`.
2. A document is closed while Simulate is on: the drape so far is written first, so the close reports unsaved changes and the user is asked. Test: Task 3, `closing_writes_the_pending_edit_so_unsaved_changes_are_reported`; Task 22, `closing_a_document_while_simulating_asks_to_save_the_drape`.
3. A piece's 3D position is typed (Simulate off) after it was draped and pinned: the drape and the pins move with it rigidly. Test: Task 15, `typing_a_new_placement_carries_the_drape_and_pins`.
4. A piece smaller than the particle distance (a 10 mm triangle) is meshed and simulated: it meshes to its boundary and steps without error. Test: Task 5, `a_piece_smaller_than_the_particle_distance_meshes_to_its_boundary`.
5. Simulate is turned on with a piece that starts inside a primitive (a user moved the cube into it): the cloth is pushed out and never explodes. Test: Task 12, `a_piece_starting_inside_a_cube_is_pushed_out_without_exploding`.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-geom/src/solid/distance.rs` (new), `solid/mod.rs`, `lib.rs` | `SignedDistance`, `Solid::signed_distance` | 1 |
| `src/seamwright-doc/src/editor.rs` | `Editor::open_gesture`, `Transaction::before`, `Transaction::touched` | 2 |
| `src/seamwright-cmd/src/command.rs`, `registry.rs`, `session.rs`, `lib.rs`, `builtin/document.rs` | after-edit rules, pending edits, redo rule, save and close write the pending edit | 3 |
| `src/seamwright-render/src/view3d/pick.rs`, `gizmo.rs`, `mod.rs` | `pick_cloth`, `ClothHit`, `Gizmo::drag_placements` | 4 |
| `src/seamwright-sim/src/mesh/mod.rs` (new), `lib.rs`, `Cargo.toml`, workspace `Cargo.toml`, `docs/design/ARCHITECTURE.md` | spade meshing | 5 |
| `src/seamwright-doc/src/pattern/placement.rs` (new), `pattern/kinds.rs`, `pattern/views.rs`, `pattern/mod.rs`; `src/seamwright-cmd/src/builtin/scene/mod.rs` | piece placement; `scene.transform` on pieces | 6 |
| `src/seamwright-doc/src/cloth/mod.rs` (new), `lib.rs`, `native/mod.rs`, `file.rs` | `sim.cloth`, `sim.pin`, `cloth_fits`, the load check | 7 |
| `src/seamwright-render/src/view3d/gpu/mod.rs`, `view3d.wgsl` | drawing cloth (both faces) and pin markers | 8 |
| `src/seamwright-sim/src/fabric.rs`, `energy/` (new) | `Fabric`, `COTTON`, membrane, bending, PSD projection | 9 |
| `src/seamwright-sim/src/contact.rs`, `linear.rs` (new) | penalty contact, friction, block matrix, PCG | 10 |
| `src/seamwright-sim/src/solver/mod.rs` (new), `solver/tests/` | `Solver`, `SimScene`, the hanging sheet and cantilever | 11 |
| `src/seamwright-sim/src/solver/tests/sphere.rs`, `cube.rs` (new) | drape over a sphere, headless exit scene | 12 |
| `src/seamwright-sim/src/cloth.rs`, `rigid.rs`, `scene.rs` (new) | `cloth_state`, `rigid_motion`, `sim_scene` | 13 |
| `src/seamwright-sim/src/worker.rs` (new) | the worker thread, `Snapshot` | 14 |
| `src/seamwright-sim/src/rule.rs`, `sim_mod/mod.rs` (new) | the after-edit rule, kinds, `sim.reset`, `sim.add_pin`, pin delete rule | 15 |
| `src/seamwright-sim/src/control.rs` (new), `sim_mod/mod.rs` | `SimControl`, `SimMod`, `sim.simulate` | 16 |
| `src/seamwright-ui/src/app.rs`, `shell_mod.rs`, `prefs*`, `sections.rs`, `menu_skeleton.rs`, `builtin_tree.rs`, `view3d/mod.rs`, `icons.rs`, `strings.rs`, `strings/en.json`, `app/tests/exit_cases/sim.rs` | the simulation in the shell | 17 |
| `src/seamwright-ui/src/view3d/cloth.rs` (new), `view3d/view.rs` | drawing and picking cloth and pins | 18 |
| `src/seamwright-ui/src/view3d/view.rs` | the gizmo on pieces | 19 |
| `src/seamwright-ui/src/view3d/grab.rs` (new), `view3d/view.rs` | the grab tool | 20 |
| `src/seamwright-ui/src/view3d/pins.rs` (new), `view3d/mod.rs`, `view3d/view.rs` | the pin tool | 21 |
| `src/seamwright-ui/src/app/tests/drape.rs` (new) | interface tests | 22 |
| `src/seamwright-ui/src/app/tests/drape_exit.rs` (new) | the exit check through the window | 23 |
| `.claude/skills/`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md` | skills and tracking | 24 |
| `src/seamwright-sim/src/settings.rs` (new), `solver/mod.rs`, `linear.rs`, `solver/tests/timing.rs` (new) | `SolverSettings`, the symmetric Gauss–Seidel preconditioner, Normal settings, the release timing check | 25 |
| `src/seamwright-doc/src/pattern/kinds.rs`, `pattern/views.rs`; `src/seamwright-sim/src/cloth.rs`, `rule.rs`, `control.rs`, `mesh/mod.rs` | particle distance per piece | 26 |
| `src/seamwright-sim/src/settings.rs`, `worker.rs`, `control.rs`, `sim_mod/mod.rs`; `src/seamwright-ui/src/ui_registry.rs`, `button_row.rs`, `view3d/mod.rs`, `prefs*`, `app.rs`, `icons.rs` | simulation modes and the hold pop-up | 27 |

## Lanes

Each lane runs in its own git worktree, builds with its own cargo target folder, and merges with `--no-ff`. The project instruction file has no Shared resources section and no task needs an editor, device or test database, so no task holds a one-at-a-time resource. Only Task 5 changes dependencies, so only Task 5 writes `Cargo.lock`. The GPU tests use the software adapter in each worktree's own process; the worker threads live inside each test process.

Phases: Phase 1 is Tasks 1, 2, 3, 4 and 5. Phase 2 is Tasks 6, 7, 8 and 9. Phase 3 is Task 10. Phase 4 is Task 11. Phase 5 is Tasks 12 and 13. Phases 6 to 16 are Tasks 14 to 24, one each: the `seamwright-sim` tasks share `src/seamwright-sim/src/lib.rs`, and Tasks 17 to 23 share `view3d/view.rs`, `view3d/mod.rs`, `en.json` or the app test module list. A group marked "phase end" is reviewed at the end of the phase in which its last task lands. Tasks 25, 26 and 27 run after Task 21 and before Task 22, one phase each, in that order (Task 22 now waits on Task 27).

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Signed distances | `src/seamwright-geom/src/solid/distance.rs`, `solid/distance/tests.rs`, `solid/mod.rs`, `src/seamwright-geom/src/lib.rs` | none | none | G1 | on landing of T10 | no |
| T2 Editor reads | `src/seamwright-doc/src/editor.rs`, `editor/tests.rs` | none | none | G2 | phase end (Phase 2) | no |
| T3 Pending edits and after-edit rules | `src/seamwright-cmd/src/command.rs`, `registry.rs`, `registry/tests.rs`, `session.rs`, `session/tests.rs`, `lib.rs`, `builtin/document.rs`, `builtin/document/tests.rs` | none | none | G3 | on landing | yes |
| T4 Cloth picking and placement drags | `src/seamwright-render/src/view3d/pick.rs`, `pick/tests.rs`, `gizmo.rs`, `gizmo/tests.rs`, `view3d/mod.rs` | none | none | G4 | phase end (Phase 2) | no |
| T5 Piece meshing | `Cargo.toml`, `Cargo.lock`, `src/seamwright-sim/Cargo.toml`, `src/seamwright-sim/src/lib.rs`, `src/seamwright-sim/src/mesh/mod.rs`, `mesh/tests.rs`, `docs/design/ARCHITECTURE.md` | none | none | G5 | on landing | no |
| T6 Piece placement | `src/seamwright-doc/src/pattern/placement.rs`, `pattern/placement/tests.rs`, `pattern/kinds.rs`, `pattern/kinds/tests.rs`, `pattern/views.rs`, `pattern/views/tests.rs`, `pattern/mod.rs`, `src/seamwright-cmd/src/builtin/scene/mod.rs`, `builtin/scene/tests.rs`, `src/seamwright-ui/strings/en.json` | none | none | G2 | phase end (Phase 2) | no |
| T7 Cloth and pin kinds, load check | `src/seamwright-doc/src/lib.rs`, `cloth/mod.rs`, `cloth/tests.rs`, `native/mod.rs`, `native/tests/mod.rs`, `native/tests/cloth.rs`, `file.rs` | none | none | G2 | phase end (Phase 2) | no |
| T8 Cloth and pins in the renderer | `src/seamwright-render/src/view3d/gpu/mod.rs`, `gpu/view3d.wgsl`, `gpu/tests.rs`, `view3d/mod.rs` | none | T4 | G4 | phase end (Phase 2) | no |
| T9 Fabric and energies | `src/seamwright-sim/src/lib.rs`, `fabric.rs`, `energy/mod.rs`, `energy/membrane.rs`, `energy/membrane/tests.rs`, `energy/bending.rs`, `energy/bending/tests.rs`, `energy/psd.rs`, `energy/psd/tests.rs` | none | T5 | G6 | on landing | no |
| T10 Contact and linear solve | `src/seamwright-sim/src/lib.rs`, `contact.rs`, `contact/tests.rs`, `linear.rs`, `linear/tests.rs` | none | T1, T9 | G1 | on landing | no |
| T11 Integrator, hanging, cantilever | `src/seamwright-sim/src/lib.rs`, `solver/mod.rs`, `solver/tests/mod.rs`, `solver/tests/stepping.rs`, `solver/tests/hanging.rs`, `solver/tests/cantilever.rs` | none | T10 | G7 | phase end (Phase 5) | no |
| T12 Sphere and cube scenes | `src/seamwright-sim/src/solver/tests/mod.rs`, `solver/tests/sphere.rs`, `solver/tests/cube.rs` | none | T11 | G7 | phase end (Phase 5) | no |
| T13 Cloth state and solver scene | `src/seamwright-sim/src/lib.rs`, `cloth.rs`, `cloth/tests.rs`, `rigid.rs`, `rigid/tests.rs`, `scene.rs`, `scene/tests.rs` | none | T6, T7, T11 | G8 | on landing | no |
| T14 Worker thread | `src/seamwright-sim/src/lib.rs`, `worker.rs`, `worker/tests.rs` | none | T13 | G9 | on landing | yes |
| T15 Cloth in step, pins, Reset | `src/seamwright-sim/src/lib.rs`, `rule.rs`, `rule/tests.rs`, `sim_mod/mod.rs`, `sim_mod/tests.rs` | none | T2, T3, T13 | G10 | on landing | no |
| T16 Simulate and run control | `src/seamwright-sim/src/lib.rs`, `control.rs`, `control/tests.rs`, `sim_mod/mod.rs`, `sim_mod/tests.rs` | none | T14, T15 | G11 | on landing | yes |
| T17 Simulation in the shell | `src/seamwright-ui/src/app.rs`, `shell_mod.rs`, `prefs.rs`, `prefs/json.rs`, `prefs/tests.rs`, `prefs_window.rs`, `prefs_window/tests.rs`, `sections.rs`, `menu_skeleton.rs`, `menu_skeleton/tests.rs`, `builtin_tree.rs`, `view3d/mod.rs`, `icons.rs`, `strings.rs`, `strings/en.json`, `app/tests/exit_cases/mod.rs`, `app/tests/exit_cases/sim.rs`, `app/tests/menu_tree.rs`, `fixtures.rs` | none | T8, T16 | G12 | on landing | no |
| T18 Cloth and pins in the 3D view | `src/seamwright-ui/src/view3d/cloth.rs`, `view3d/view.rs`, `view3d/mod.rs`, `view3d/tests/cloth.rs`, `view3d/tests/mod.rs` | none | T4, T17 | G13 | on landing of T19 | no |
| T19 Gizmo on pieces | `src/seamwright-ui/src/view3d/view.rs`, `view3d/cloth.rs`, `view3d/tests/pieces.rs`, `view3d/tests/mod.rs` | none | T18 | G13 | on landing | no |
| T20 Grab tool | `src/seamwright-ui/src/view3d/grab.rs`, `view3d/view.rs`, `view3d/mod.rs`, `view3d/tests/grab.rs`, `view3d/tests/mod.rs` | none | T19 | G14 | on landing of T21 | no |
| T21 Pin tool | `src/seamwright-ui/src/view3d/pins.rs`, `view3d/mod.rs`, `view3d/view.rs`, `view3d/tests/pins.rs`, `view3d/tests/mod.rs`, `builtin_tree.rs`, `icons.rs`, `strings/en.json`, `app/tests/exit_cases/view3d.rs`, `app/tests/menu_tree.rs` | none | T20 | G14 | on landing | no |
| T22 Interface tests | `src/seamwright-ui/src/app/tests/drape.rs`, `app/tests/mod.rs` | none | T27 | G15 | on landing of T23 | no |
| T23 Exit check | `src/seamwright-ui/src/app/tests/drape_exit.rs`, `app/tests/mod.rs` | none | T22 | G15 | on landing | no |
| T24 Skills, tracking, push gate | `.claude/skills/seamwright-codebase-*/` (`seamwright-codebase-sim` new), `.claude/skills/seamwright-codebase-core/skill-map.json`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` | none | T23 | G16 | on landing | no |
| T25 Normal-mode speed | `src/seamwright-sim/src/settings.rs`, `settings/tests.rs`, `solver/mod.rs`, `solver/tests/mod.rs`, `solver/tests/timing.rs`, `solver/tests/stepping.rs`, `solver/tests/cube.rs`, `linear.rs`, `linear/tests.rs`, `src/seamwright-sim/src/lib.rs` | the machine, idle, during its timing check | T21 | G17 | on landing | no |
| T26 Particle distance per piece | `src/seamwright-doc/src/pattern/kinds.rs`, `pattern/kinds/tests.rs`, `pattern/views.rs`, `pattern/views/tests.rs`, `pattern/mod.rs`, `native/tests/defaults.rs`, `src/seamwright-sim/src/mesh/mod.rs`, `mesh/tests.rs`, `cloth.rs`, `cloth/tests.rs`, `rule.rs`, `rule/tests.rs`, `control.rs`, `control/tests.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/view3d/cloth.rs` (only if it calls `FlatMeshes::mesh`) | none | T25 (landed or stopped) | G18 | on landing | no |
| T27 Simulation modes | `src/seamwright-sim/src/settings.rs`, `settings/tests.rs`, `solver/mod.rs`, `solver/tests/stepping.rs`, `solver/tests/cube.rs`, `worker.rs`, `worker/tests.rs`, `control.rs`, `control/tests.rs`, `sim_mod/mod.rs`, `sim_mod/tests.rs`, `src/seamwright-sim/src/lib.rs`, `src/seamwright-ui/src/ui_registry.rs`, `ui_registry/tests.rs`, `button_row.rs`, `view3d/mod.rs`, `view3d/tests/mod.rs`, `view3d/tests/sim_modes.rs`, `icons.rs`, `prefs.rs`, `prefs/json.rs`, `prefs/tests.rs`, `app.rs`, `strings/en.json`, `app/tests/exit.rs`, `app/tests/exit_cases/mod.rs`, `app/tests/exit_cases/sim.rs` | none | T25 (landed), T26 | G19 | on landing | yes |

**Why the waits.** T8 edits the `view3d/mod.rs` re-exports T4 edits. T9 to T16 share `src/seamwright-sim/src/lib.rs` and build on each other: T10's contact reads T1's signed distance and T9's fabric; T11 uses the energies, contact and PCG; T12 runs T11's solver; T13 reads T6's placement and T7's cloth views and builds T11's `SimScene`; T14 drives T11's solver over T13's scene; T15 registers T7's kinds and uses T2's transaction reads, T3's after-edit rules and T13's `cloth_state` and `rigid_motion`; T16 adds T3's pending edit over T14's worker and T15's mod. T17 registers T16's mod in the shell and needs T8's scene types; T18 to T23 share `view3d/view.rs`, `view3d/mod.rs` or the app test list. T25 needs the machine idle while its timing check runs, so T26 starts only once T25 has landed or stopped; T26 and T27 share `control.rs` and its tests; T27 builds on T25's `SolverSettings`, so it cannot start while T25 is stopped; T22 and T23 test what T26 and T27 add.

| Stop | Where | Kind |
|---|---|---|
| A gate passes only with a lint suppression, an allowlist entry, a new dependency other than spade, or an edit to `scripts/check-identity.mjs` | any task | stops everything |
| A code file would pass 5,000 lines | any task | stops this lane |
| A task needs a public item no Interfaces block names | any task | stops this lane |
| A project file written before this part, or a fixture file in the tests, stops opening or loses its history | T6, T7 | stops everything |
| spade 2 has no constrained triangulation with angle and area refinement, or its licence is not MIT or Apache-2.0 | T5 | stops everything |
| A stated pass criterion, threshold or tolerance fails | T5, T9, T10, T11, T12, T14, T16, T22, T23 | stops this lane |
| A worker thread outlives its test or a test hangs at its bound | T14, T16, T17, T22, T23 | stops this lane |
| The menu size test reports a menu or submenu in more than one column | T17, T21 | stops this lane |
| A default shortcut or mouse gesture clashes with an existing one | T20, T21 | stops this lane |
| No Normal candidate (A to D) meets 4.2 ms per step in the release timing check with every `seamwright-sim` test passing | T25 | stops this lane; the owner decides whether the GPU solver is built early |
| A project file written before this part, or a fixture file in the tests, stops opening or loses its history | T26 | stops everything |
| A stated pass criterion, threshold or tolerance fails | T25, T26, T27 | stops this lane |
| A worker thread outlives its test or a test hangs at its bound | T27 | stops this lane |
| The menu size test reports a menu or submenu in more than one column | T27 | stops this lane |

## Tasks

## Owner rulings during execution

These rulings come after the plan's approval and override any task text that says otherwise.

- Simulate, Reset Cloth and the Pin tool have no menu-bar entry: they are tools in the 3D view's grid only ("Simulate and reset cloth should be tools in the 3d view since they only affect the 3d view"). The `tools.simulation` section, the Tools-menu tests and the Pin tool's menu entry and `menu_tree.rs` placement test are dropped from Tasks 17 and 21.
- Reset Cloth is also in the 3D view's right-click menu ("Reset should also be something we can do via right click in the 3d view"): Task 18 adds it, with the grid button's targets (the selected pieces, or every piece when none is selected) and its disabled reason.
- `SimControl::sync` runs at the top of `ShellApp::frame`, before the frame's commands, not after them. The `TOOLS_SIMULATION` section does not exist; Task 21 and Task 24 do not use or record it.
- Task 25 stopped at its plan stop, and the owner chose to ship on the CPU: Normal is two Newton solves per step with a conjugate-gradient stop of 1e-2; Fitting keeps the tuned values (four Newton solves, 1e-4); Animation is Fitting at a 1/480 s step. The drape-shape tests (sphere, cube, hanging sheet, cantilever) run in Fitting. Normal's own tests: a drape over the cube and the sphere settles within its step bound and no vertex is deeper than 0.5 mm inside a solid. The release timing check (ignored by default) reports Normal's and Fitting's mean step time on the timing piece and asserts Normal is at least twice as fast as Fitting; the 4.2 ms target moves to the GPU solver. The better preconditioner is kept only if it is measured faster with every test passing. Task 24 moves the GPU solver milestone in `docs/PLAN.md` to come next, right after this part.
- Task 23's cube-top flatness check allows 0.4 times the piece's particle distance above 202 mm (8 mm at 20 mm, 12 mm at 30 mm), the owner's accepted rule; the measured tops were 5.2 mm (Normal, 20 mm) and 8.9 mm (Fitting, 30 mm).
- Task 25's timing check uses a piece that meshes to about 625 vertices, the figure the design states.
- Task 24's skill steps also record the solver settings per mode, the modes and the hold pop-up (`toolbar_hold_choices`), and the particle distance per piece, in the sim, ui, doc and pattern skills.

### Task 1: Signed distance to the solids

The owner asked for cloth that collides with the cone, cube, capsule and sphere; the design gives each primitive kind an exact signed distance with gradient in `seamwright-geom` beside its ray hit. This task delivers that function. Nothing uses it yet.

**Files:**
- Create: `src/seamwright-geom/src/solid/distance.rs`, `src/seamwright-geom/src/solid/distance/tests.rs`
- Modify: `src/seamwright-geom/src/solid/mod.rs` (`mod distance;` and re-export), `src/seamwright-geom/src/lib.rs` (re-export `SignedDistance` beside `Solid`)

**Interfaces:**
- Consumes: `Solid` (`shape`, `position`, `rotation`, `scale`), `SolidShape`, `rotation_matrix`.
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignedDistance {
    /// Millimetres; negative inside the solid.
    pub distance: f64,
    /// Unit gradient of the distance: the outward direction to the nearest surface point.
    pub normal: DVec3,
}
impl Solid { pub fn signed_distance(&self, point: DVec3) -> SignedDistance; }
```

Rules the code must keep:
- Exact distances in the solid's local frame (the same local origins as `Solid::ray_hit`: cone and cuboid at the base centre with the shape above it, capsule and sphere at the centre), then mapped to the world by the uniform scale (distance times scale) and the rotation (normal rotated). A capsule whose height is under twice its radius is the sphere of that radius, as in the ray hit. Source: Quílez, "Distance functions" (public article): sphere, box, vertical capsule and the exact cone.
- Where the gradient is undefined (the centre of a sphere, the medial points of a box or cone), the normal is the solid's local +Y axis in world space, so the result is deterministic.

- [ ] **Step 1: Write the failing tests** in `solid/distance/tests.rs`:

```rust
#[test] fn sphere_distance_is_exact() { /* radius 150 at (0,150,0): (0,400,0) -> 100, normal (0,1,0); (0,150,0)+(50,0,0) -> -100, normal (1,0,0) */ }
#[test] fn cuboid_distance_is_exact_outside_inside_and_at_an_edge() {
    // 200 cube at origin (y 0..200): (0,250,0) -> 50 normal +Y; (0,190,0) -> -10 normal +Y;
    // (150,250,0) -> sqrt(50²+50²), normal (1,1,0)/sqrt 2
}
#[test] fn capsule_distance_is_exact_on_the_side_and_beyond_the_cap() { /* radius 100 height 400 */ }
#[test] fn short_capsule_is_a_sphere() { /* height 100, radius 100: same as sphere radius 100 at its centre */ }
#[test] fn cone_distance_is_exact_beside_the_slant_and_below_the_base() { /* radius 150 height 300: base point (0,-20,0) -> 20 normal -Y; a point on the slant normal at 30 mm -> 30 */ }
#[test] fn rotation_and_scale_map_the_distance() { /* cube rotated pi/2 about Z, scale 2: distance and normal equal the hand-computed world values within 1e-9 */ }
#[test] fn normal_matches_the_finite_difference_gradient() {
    // for each kind, 20 fixed points at least 5 mm from creases: central differences with step 1e-4 mm
    // agree with normal within 1e-5, and |normal| == 1 within 1e-12
}
#[test] fn surface_points_have_zero_distance() { /* points on each surface from ray_hit along fixed rays: |distance| < 1e-9 mm */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-geom distance`: the tests fail to compile.
- [ ] **Step 3: Implement** `Solid::signed_distance` in `solid/distance.rs` as the Interfaces block and rules say.
- [ ] **Step 4: Run** `cargo test -p seamwright-geom` (all pass), `cargo test -p seamwright-geom --doc`, `cargo clippy -p seamwright-geom --all-targets -- -D warnings` and `cargo clippy -p seamwright-geom --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items` (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add exact signed distances to the solids

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every primitive kind answers an exact signed distance and outward normal, tested against closed-form values and finite differences.

### Task 2: Editor and transaction reads

The owner asked that rigid 2D moves keep a piece still in 3D and that a run is recorded before any edit. The simulation's after-edit rule must see which objects an edit changed and the document as it was before, and the run's pending edit must know whether a gesture is open. This task delivers three small reads on the document editor.

**Files:**
- Modify: `src/seamwright-doc/src/editor.rs`, `src/seamwright-doc/src/editor/tests.rs`

**Interfaces:**
- Consumes: `Editor`, `Transaction` and its recorded operations.
- Produces:

```rust
impl Editor { pub fn open_gesture(&self) -> Option<GestureId>; } // the gesture the next edit merges into, if any
impl Transaction<'_> {
    /// A copy of the document as it was when the transaction began.
    pub fn before(&self) -> Document;
    /// Ids this transaction inserted, set or removed, ascending, each once.
    pub fn touched(&self) -> Vec<ObjectId>;
}
```

- [ ] **Step 1: Write the failing tests** in `editor/tests.rs` (use the crate fixtures' note kind):

```rust
#[test] fn open_gesture_is_the_gesture_of_the_last_edit_until_undo() { /* None at start; Some(g) after edit under g; None after undo */ }
#[test] fn before_is_the_document_when_the_transaction_began() {
    // in one edit: set a value twice, insert an object, remove another; before() equals a clone of the
    // document taken before the edit (the set value is the old one, the inserted object is absent, the removed one present)
}
#[test] fn touched_lists_inserted_set_and_removed_ids_once_in_order() { /* insert b, set a twice, remove c: [a, b, c] ascending */ }
#[test] fn a_set_to_the_same_value_touches_nothing() { /* touched() empty */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc editor::`: the new tests fail to compile.
- [ ] **Step 3: Implement** the three methods. `before` clones the current document and reverts this transaction's recorded operations on the clone, newest first.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-doc --doc` and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Let an edit read what it changed and the open gesture

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the three reads exist, are documented with examples, and their tests pass.

### Task 3: Pending edits and after-edit rules in the session

The owner asked that each Simulate run be one undo step, that any edit while Simulate is on first records the run, that undo during a run returns the cloth, that redo is off while Simulate is on, and that saving mid-run records the run first. This task delivers the two engine seams those need, with no simulation code: an after-edit rule (a registered function run inside every command edit) and a per-document pending edit (written as its own undo step before the first edit of any command run).

**Files:**
- Modify: `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/lib.rs` (re-exports), `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`

**Interfaces:**
- Consumes: `Editor::edit`, `Transaction`, `GestureId`, `EditError`.
- Produces:

```rust
pub type AfterEditFn = Arc<dyn Fn(&mut Transaction<'_>) -> Result<(), CommandError> + Send + Sync>;
pub type PendingEditFn = Arc<dyn Fn(&mut Editor, GestureId) -> Result<(), EditError> + Send + Sync>;
impl Registrar<'_> { pub fn after_edit(&mut self, rule: AfterEditFn); }
impl Registry { pub fn after_edit_rules(&self) -> impl Iterator<Item = &AfterEditFn>; }
impl OpenDocument { pub fn has_pending_edit(&self) -> bool; }
impl Session { pub fn set_pending_edit(&mut self, document: DocumentHandle, edit: Option<PendingEditFn>) -> bool; } // false for an unknown handle
impl CommandContext<'_> {
    pub fn write_pending_edit(&mut self) -> Result<(), CommandError>;
    pub fn set_pending_edit(&mut self, edit: Option<PendingEditFn>); // applied to the active document after a successful run
}
```

Rules the code must keep:
- **After-edit rules.** `CommandContext::edit_active` runs the caller's closure and then every registered rule in registration order, all inside the one `Editor::edit` call, so a rule's changes join the command's undo step and a rule's error rolls the whole edit back. Undo, redo and a pending edit do not run rules.
- **Pending edit.** Each `OpenDocument` holds an optional `PendingEditFn`. `write_pending_edit` calls the active document's pending edit with the active editor and the run's gesture, at most once per run (later calls in the same run do nothing); the pending edit stays installed. `edit_active`, `active_editor_mut` and `close_active` call `write_pending_edit` first, so undo, save, close and every editing command write it before they touch the document. An error from it is returned as the command's error (through the existing `From<EditError>`).
- **Save.** `seamwright.save` and `seamwright.save_as` call `write_pending_edit` before they read the document to write the bytes.
- **Redo.** `seamwright.redo` is enabled when the editor can redo and the active document has no pending edit. Its disabled reason is `seamwright.redo_while_pending` ("Redo is unavailable while the simulation runs.") when the editor can redo but a pending edit is set, and `seamwright.nothing_to_redo` otherwise. The new message has its `en.json` line.
- **Applying.** `Session::run` applies a pending edit set through `CommandContext::set_pending_edit` after a successful run, as it applies a view state. `Session::set_pending_edit` records no undo step.
- `CommandContext` and `OpenDocument` keep their `Debug` form: the pending edit prints as present or absent.

- [ ] **Step 1: Write the failing tests.** In `session/tests.rs` (use `geo_session` and a test mod with a note command):

```rust
#[test] fn after_edit_rules_run_inside_the_edit_and_join_its_undo_step() { /* rule sets a note's text; one run -> one undo step holding both changes; undo reverts both */ }
#[test] fn an_after_edit_rule_error_rolls_the_whole_edit_back() { /* rule returns Err: document equal to before, undo_len unchanged */ }
#[test] fn after_edit_rules_run_in_registration_order() { /* two mods' rules append "a" then "b" */ }
#[test] fn a_pending_edit_runs_before_the_first_edit_as_its_own_undo_step() {
    // pending edit inserts a note under a fresh gesture; run an add command: undo_len grows by 2; the first undo removes the command's note only
}
#[test] fn a_pending_edit_receives_the_runs_gesture() { /* run with Some(g): the pending edit saw g */ }
#[test] fn a_pending_edit_runs_once_per_run() { /* a command calling edit_active twice: pending edit called once */ }
#[test] fn a_command_that_edits_nothing_does_not_write_the_pending_edit() { /* a command that only reads: call count 0 */ }
#[test] fn undo_writes_the_pending_edit_first() { /* pending edit records a step; undo then removes that step: document equals the one before the pending edit */ }
#[test] fn redo_is_disabled_while_a_pending_edit_is_set() { /* after undo, set_pending_edit(Some): is_enabled(redo) false; set None: true */ }
#[test] fn set_pending_edit_from_a_command_applies_after_a_successful_run() { /* failing run: has_pending_edit false; succeeding: true */ }
#[test] fn set_pending_edit_on_an_unknown_handle_returns_false() {}
```

  In `builtin/document/tests.rs`: `save_writes_the_pending_edit_before_the_bytes` (a pending edit that adds a note; save; reopen the file: the note is there and the reopened document is unmodified) and `closing_writes_the_pending_edit_so_unsaved_changes_are_reported` (a saved document with a pending edit that changes it: `seamwright.close` returns `CommandError::UnsavedChanges`). In `registry/tests.rs`: `after_edit_rules_are_listed_in_registration_order`.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`: the new tests fail (compile errors count).
- [ ] **Step 3: Implement** the types, methods and rules above.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`, `cargo test -p seamwright-ui` (all pass: nothing in the interface changes), `cargo test -p seamwright-cmd --doc` and both clippy runs on `seamwright-cmd` (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add after-edit rules and pending edits to the session

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a mod can register a rule that joins every command edit, a document can hold work that is written as its own undo step before the next edit, and save, close and undo write it first.

### Task 4: Cloth picking and placement drags in the render crate

The owner asked that pieces are picked in the 3D view like primitives and that the Transform tool's move and rotate handles move pieces. This task delivers the two pure functions the 3D view will use: a ray against cloth triangles, and the gizmo drag applied to a position and rotation with no shape.

**Files:**
- Modify: `src/seamwright-render/src/view3d/pick.rs`, `pick/tests.rs`, `src/seamwright-render/src/view3d/gizmo.rs`, `gizmo/tests.rs`, `src/seamwright-render/src/view3d/mod.rs` (re-exports)

**Interfaces:**
- Consumes: `Ray3`, `Gizmo`, `Handle`, `GizmoPointer`, `Camera`, the private `Change`.
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothHit { pub piece: ObjectId, pub triangle: usize, pub point: DVec3 /* mm */, pub distance: f64 /* ray parameter, mm */ }
pub fn pick_cloth(cloths: &[(ObjectId, &[DVec3], &[[u32; 3]])], ray: &Ray3) -> Option<ClothHit>; // nearest hit, both faces; earlier listed wins a tie
impl Gizmo {
    pub fn drag_placements(&self, handle: Handle, start: &[(DVec3, DVec3)], pointer: GizmoPointer, camera: &Camera, viewport: DVec2) -> Vec<(DVec3, DVec3)>;
}
```

Rules: `pick_cloth` uses Möller and Trumbore 1997, "Fast, minimum storage ray-triangle intersection", with no back-face culling. `drag_placements` applies the same `Change` as `drag` to (position mm, rotation rad): a move adds the offset, a turn turns position about the gizmo centre and composes the rotation as `drag` does; a scale box or the centre box leaves the pair unchanged.

- [ ] **Step 1: Write the failing tests:**

```rust
// pick/tests.rs
#[test] fn pick_cloth_hits_the_nearest_triangle_from_either_side() { /* two parallel squares at z 0 and 100: a ray from +Z hits z 100; from -Z hits z 0; triangle index and point correct within 1e-9 */ }
#[test] fn pick_cloth_misses_outside_every_triangle() {}
// gizmo/tests.rs
#[test] fn drag_placements_moves_along_an_arrow_like_drag() { /* same pointer as the existing arrow test: position + (50,0,0); rotation unchanged */ }
#[test] fn drag_placements_turns_about_the_gizmo_centre() { /* ring Y a quarter turn: position and rotation equal those drag gives a sphere at the same position and rotation */ }
#[test] fn drag_placements_ignores_the_scale_handles() { /* ScaleBox(X) and ScaleCentre: pairs unchanged */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-render view3d::`: the new tests fail to compile.
- [ ] **Step 3: Implement** both functions and re-export `pick_cloth` and `ClothHit` from `view3d`.
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo test -p seamwright-render --doc` and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Pick cloth triangles and drag placements with the gizmo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: both functions exist, documented with examples, and their tests pass.

### Task 5: Piece meshing with spade

The owner asked for piece meshing with the spade crate ("Sure" to the dependency): each closed piece gets a deterministic triangle mesh in its 2D pattern coordinates that keeps the outline, internal lines and holes as edges and refines the inside to about 20 mm. This task adds spade and delivers the mesher.

**Files:**
- Modify: `Cargo.toml` (workspace: `spade = "2"` under `[workspace.dependencies]`; `[profile.dev.package.seamwright-sim]` and `[profile.dev.package.spade]` with `opt-level = 3`), `Cargo.lock`, `src/seamwright-sim/Cargo.toml` (`spade`, `glam`, `thiserror`, `tracing` from the workspace), `src/seamwright-sim/src/lib.rs` (`mod mesh;` and re-exports), `docs/design/ARCHITECTURE.md` (Dependencies table row: "Piece meshing (constrained Delaunay triangulation with refinement) | spade | 2")
- Create: `src/seamwright-sim/src/mesh/mod.rs`, `src/seamwright-sim/src/mesh/tests.rs`

**Interfaces:**
- Consumes: `seamwright_doc::pattern::{PieceGeom, ContourGeom, EdgeGeom, ContourRole}` (outline, kept internals, each edge's `curves` range into the contour `path` and its `length`), `seamwright_geom::Path::point_at_length` and `length_at`.
- Produces:

```rust
pub const PARTICLE_DISTANCE_MM: f64 = 20.0;
pub const MIN_ANGLE_DEG: f64 = 25.0;
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline { pub points: Vec<DVec2>, pub closed: bool } // mm
#[derive(Debug, Clone, PartialEq)]
pub struct PieceRings { pub outline: Vec<DVec2>, pub holes: Vec<Vec<DVec2>>, pub lines: Vec<Polyline> } // closed rings list each point once
#[derive(Debug, Clone, PartialEq)]
pub struct PieceMesh { pub vertices: Vec<DVec2> /* mm */, pub triangles: Vec<[u32; 3]>, pub boundary: usize }
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MeshError { #[error("the outline has fewer than three points")] TooFewPoints, #[error("the triangulation refused a constraint")] Constraint }
pub fn piece_rings(piece: &PieceGeom, particle_mm: f64) -> PieceRings;
pub fn mesh_rings(rings: &PieceRings, particle_mm: f64) -> Result<PieceMesh, MeshError>;
pub fn mesh_piece(piece: &PieceGeom, particle_mm: f64) -> Result<PieceMesh, MeshError>; // mesh_rings(&piece_rings(..))
```

Rules the code must keep:
- **Sampling** (`piece_rings`). Every edge of the outline and of each kept internal contour is sampled at n = max(1, ceil(length / particle − 1e-6)) equal arc lengths, its start included and its end left to the next edge (an open contour also keeps its last end). Role `hole` gives a hole; role `internal` gives a line, closed or open as the contour is. Equal arc lengths make the samples move with a rigid motion of the piece.
- **Splitting** (`mesh_rings`). A ring or line edge longer than the particle distance is split into ceil(length / particle − 1e-6) equal parts, so every constraint edge is at most the particle distance.
- **Vertex order.** The outline points, then each hole's, then each line's, in order; a point within 1e-9 mm of an earlier one reuses it. `boundary` is the count of these. Refinement vertices follow, in the order spade adds them.
- **Triangulation.** spade 2 `ConstrainedDelaunayTriangulation` with every ring and line edge as a constraint, refined with an angle limit of `MIN_ANGLE_DEG` and a maximum area of √3/4 · particle² mm². Keep a triangle when its centroid is inside the outline and outside every hole (even-odd test). Drop unreferenced vertices after the boundary; keep the order of the rest. Triangles are counter-clockwise in the pattern plane. Sources: Shewchuk 2002, "Delaunay refinement algorithms for triangular mesh generation"; spade's documentation for its refinement.
- **Licence.** Confirm spade 2's licence is MIT or Apache-2.0 before adding it; otherwise stop.

- [ ] **Step 1: Write the failing tests** in `mesh/tests.rs` (build pieces through a `Session` over `builtin_registry` running `pattern.create_rectangle` and the internal-shape commands, then `PatternGeometry::build`):

```rust
#[test] fn a_square_meshes_with_its_outline_as_the_first_vertices() { /* 500 mm square: boundary == 100, vertices[0..100] on the outline, every constraint edge <= 20 mm */ }
#[test] fn a_square_mesh_meets_the_angle_and_size_bounds() { /* every angle >= 25° - 1e-9; every edge <= 40 mm; 500 <= vertex count <= 1000; every triangle counter-clockwise */ }
#[test] fn meshing_is_deterministic() { /* two calls give equal PieceMesh */ }
#[test] fn a_hole_has_no_triangle_inside() { /* square with a 100 mm hole: no triangle centroid inside the hole; the hole's ring edges are mesh edges */ }
#[test] fn an_internal_line_is_a_chain_of_mesh_edges() { /* each pair of consecutive line samples is an edge of some triangle */ }
#[test] fn curved_edges_are_sampled_on_the_curve() { /* ellipse piece: every boundary vertex within 1e-6 mm of the outline path */ }
#[test] fn boundary_samples_follow_a_rigid_motion() { /* rotate a Bezier piece 30° and move it (300, -40): piece_rings equals the moved rings within 1e-6 mm, point for point */ }
#[test] fn a_piece_smaller_than_the_particle_distance_meshes_to_its_boundary() { /* 10 mm triangle: Ok, boundary 3, one triangle */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim mesh::`: the tests fail to compile.
- [ ] **Step 3: Implement** the module and the dependency changes above. Add the ARCHITECTURE row.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` (all pass), `cargo test -p seamwright-sim --doc`, both clippy runs on `seamwright-sim` (no warnings), and `pnpm lint:crate-deps` (exit 0).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then (the body records the consent):

```
Mesh pattern pieces with spade

The project owner consented to adding spade (version line 2, MIT or
Apache-2.0) for piece meshing.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: `mesh_piece` turns any closed piece into a deterministic mesh with its outline, holes and lines as edges; spade is the only new dependency and has its ARCHITECTURE row.

### Task 6: Piece placement in the document and in scene.transform

The owner asked that every piece has a 3D placement: first upright in the front-facing plane in its 2D layout, moved and turned by the 3D Transform tool like a primitive, and typed beside its 2D position; files from earlier builds still open. This task delivers the two placement parameters of a piece, the `Placement` type, and `scene.transform` accepting pieces.

**Files:**
- Create: `src/seamwright-doc/src/pattern/placement.rs`, `src/seamwright-doc/src/pattern/placement/tests.rs`
- Modify: `src/seamwright-doc/src/pattern/mod.rs` (module and re-exports), `pattern/kinds.rs`, `pattern/kinds/tests.rs`, `pattern/views.rs`, `pattern/views/tests.rs`
- Modify: `src/seamwright-cmd/src/builtin/scene/mod.rs`, `src/seamwright-cmd/src/builtin/scene/tests.rs`
- Modify: `src/seamwright-ui/strings/en.json` (`param.kind.pattern.piece.position` "3D position", `param.kind.pattern.piece.rotation` "3D rotation", `property.pattern.placement` "3D placement", and the new English of `message.scene.transform_not_primitive`)

**Interfaces:**
- Consumes: `rotation_matrix`, `ParamType::Point3` and `ParamType::Rotation` as the scene kinds use them.
- Produces:

```rust
// seamwright_doc::pattern
pub const GROUP_PLACEMENT: &str = "pattern.placement";
pub const DEFAULT_PLACEMENT_DISTANCE_MM: f64 = 300.0;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement { pub position: DVec3 /* mm */, pub rotation: DVec3 /* rad about X, then Y, then Z */ }
impl Placement {
    pub fn new(position: DVec3, rotation: DVec3) -> Placement;
    pub fn to_world(&self, point: DVec2) -> DVec3;                   // position + rotation_matrix(rotation)·(x, y, 0)
    pub fn after_rigid_2d(&self, angle: f64, offset: DVec2) -> Placement; // R' = R·Rz(−angle), t' = t − R'·(offset, 0)
    pub fn carry(&self, to: &Placement, world: DVec3) -> DVec3;     // to.position + R_to·R_selfᵀ·(world − self.position)
}
impl Default for Placement {} // position (0, 0, DEFAULT_PLACEMENT_DISTANCE_MM), rotation zero
pub struct PieceView { /* existing fields */ pub placement: Placement }
```

Rules the code must keep:
- `pattern.piece` gains `position` (3D point, millimetres, default (0, 0, 300)) and `rotation` (rotation, radians, default zero) in the group `GROUP_PLACEMENT` labelled "3D placement", after the piece group and before the lock group. `SECTION_VERSION` stays 1.
- `rotation_angles(after_rigid_2d.R')` is how the new rotation is stored; `after_rigid_2d` keeps `to_world(p)` equal to the new placement's `to_world(Rz(angle)·p + offset)` for every p.
- `scene.transform` accepts objects of kind `pattern.piece`: it sets `position` and `rotation` from their lists and skips a piece's entries in `scale` and the size lists. Any other non-primitive still refuses the run with `scene.transform_not_primitive`, whose English becomes "This object is not a primitive or a piece."

- [ ] **Step 1: Write the failing tests:**

```rust
// pattern/placement/tests.rs
#[test] fn default_placement_stands_upright_300_mm_toward_plus_z() { /* to_world((10, 20)) == (10, 20, 300) */ }
#[test] fn to_world_applies_the_rotation_then_the_position() { /* rotation (-pi/2, 0, 0), position (0, 300, 0): (10, 20) -> (10, 300, -20) within 1e-12 */ }
#[test] fn after_rigid_2d_keeps_every_point_where_it_was_in_3d() {
    // placement (position (5,6,7), rotation (0.3,-0.2,0.1)); angle 0.7, offset (40,-15):
    // for 5 points p: old.to_world(p) == new.to_world(Rz(0.7)p + offset) within 1e-9
}
#[test] fn carry_moves_a_point_with_the_placement() { /* a point off the plane keeps its offset in the placement frame */ }
#[test] fn a_stored_piece_without_placement_values_reads_the_default() {
    // write a document with a piece through native::write; remove "position" and "rotation" from the piece in the pattern
    // section entry; native::read: PieceView placement == Placement::default(), no warning
}
// pattern/kinds/tests.rs
#[test] fn piece_schema_has_the_placement_group_with_its_defaults() {}
// pattern/views/tests.rs
#[test] fn piece_view_reads_the_placement() {}
// builtin/scene/tests.rs
#[test] fn transform_moves_and_turns_a_piece_and_undo_restores_it() { /* run, undo, compare document with the original */ }
#[test] fn transform_skips_scale_and_size_entries_for_a_piece() { /* a cube and a piece with scale [2, 2]: the cube scales, the piece's values hold only position and rotation changes */ }
#[test] fn transform_still_refuses_a_point() { /* a pattern.point: scene.transform_not_primitive, document unchanged */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc pattern::` and `cargo test -p seamwright-cmd scene`: the new tests fail.
- [ ] **Step 3: Implement** the parameters, `Placement`, `PieceView::placement` and the `scene.transform` change; add the `en.json` lines.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-cmd`, `cargo test -p seamwright-ui` (the strings key tests and the property panel tests pass), doc tests of the two engine crates, and both clippy runs on the three crates (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Give pieces a 3D placement

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every piece has a placement with the stated default, earlier files open with it, the property panel shows its 3D fields, and `scene.transform` moves pieces.

### Task 7: Cloth and pin kinds and the load check

The owner asked that the draped shape and saved pins are saved with the project, and that reopening never lands draped positions on the wrong vertices: a stored mesh that no longer lies on its piece is dropped with a load warning and the piece starts flat. This task delivers the `sim.cloth` and `sim.pin` kinds as document data, their typed views, the fit check and the load check. The simulation mod registers the kinds later.

**Files:**
- Create: `src/seamwright-doc/src/cloth/mod.rs`, `src/seamwright-doc/src/cloth/tests.rs`, `src/seamwright-doc/src/native/tests/cloth.rs`
- Modify: `src/seamwright-doc/src/lib.rs` (`pub mod cloth;`, not re-exported at the root), `src/seamwright-doc/src/native/mod.rs`, `src/seamwright-doc/src/native/tests/mod.rs` (`mod cloth;`), `src/seamwright-doc/src/file.rs`

**Interfaces:**
- Consumes: `PatternGeometry::build`, `PieceGeom`, `ContourGeom::path`, `Path::closest`, `ContourGeom`'s vertex points.
- Produces:

```rust
// seamwright_doc::cloth
pub const NAMESPACE: &str = "sim";
pub const SECTION_VERSION: u32 = 1;
pub const KIND_CLOTH: &str = "sim.cloth";
pub const KIND_PIN: &str = "sim.pin";
pub const MAX_MESH_ITEMS: usize = 1_000_000;
pub const FIT_TOLERANCE_MM: f64 = 0.01;
pub struct ClothKinds { pub cloth: KindId, pub pin: KindId }   // ClothKinds::new()
pub fn kind_schemas() -> Vec<KindSchema>;
#[derive(Debug, Clone, PartialEq)]
pub struct ClothView { pub piece: ObjectId, pub vertices: Vec<DVec2>, pub triangles: Vec<[u32; 3]>, pub boundary: usize, pub positions: Vec<DVec3> }
impl ClothView { pub fn read(object: &Object) -> Result<ClothView, ClothError>; pub fn values(&self) -> ParamValues; }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinView { pub piece: ObjectId, pub anchor: DVec2, pub held: DVec3 }
impl PinView { pub fn read(object: &Object) -> Result<PinView, ClothError>; pub fn values(&self) -> ParamValues; }
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ClothError { WrongKind, BadValue { param: &'static str }, Inconsistent }
pub fn cloth_fits(geometry: &PatternGeometry, cloth: &ClothView) -> bool;
// file.rs
pub enum LoadWarning { /* existing */ ClothDiscarded { cloth: ObjectId } }
```

Rules the code must keep:
- **Schemas.** `sim.cloth`: `piece` (required reference to `pattern.piece`), `vertices` (list of points, mm), `triangles` (list of whole numbers), `boundary` (whole number, at least 0), `positions` (list of 3D points, mm); every list 0 to `MAX_MESH_ITEMS` items; one group `sim.cloth` "Cloth". `sim.pin`: `piece` (required reference to `pattern.piece`), `anchor` (point, mm), `held` (3D point, mm); group `sim.pin` "Pin".
- **Consistency.** `ClothView::read` returns `Inconsistent` when the triangle list is not a multiple of three, an index is not below the vertex count, the position count differs from the vertex count, or `boundary` exceeds the vertex count.
- **Fit.** `cloth_fits` is true when the geometry keeps the piece, each of the first `boundary` vertices lies within `FIT_TOLERANCE_MM` of the outline path or a kept internal contour's path, and each vertex point of those contours lies within `FIT_TOLERANCE_MM` of one of the first `boundary` vertices.
- **Load check.** When the catalog has the `sim` section, `native::read` builds the document's pattern geometry after the sections are read and before the history is read, removes every `sim.cloth` whose view fails to read, whose piece is missing or that does not fit, and pushes one `LoadWarning::ClothDiscarded { cloth }` for each. The history is then read against the pruned document as now, so a history that touches a removed cloth is discarded by the existing rule. A file without the section reads as before.

- [ ] **Step 1: Write the failing tests.** In `cloth/tests.rs` (a catalog with the pattern and cloth schemas; pieces built with the crate fixtures):

```rust
#[test] fn cloth_and_pin_values_round_trip_through_their_views() {}
#[test] fn an_inconsistent_cloth_is_refused() { /* triangle index past the vertices; position count short; boundary past the vertices: each Err(Inconsistent) */ }
#[test] fn a_cloth_on_its_piece_fits() { /* boundary = the square's 4 corners and 4 edge midpoints: true */ }
#[test] fn a_cloth_fits_after_the_piece_and_cloth_move_together() { /* translate the points and the vertices by (30, 40): true */ }
#[test] fn a_cloth_does_not_fit_after_a_corner_moves() { /* move one corner 1 mm: false */ }
```

  In `native/tests/cloth.rs`:

```rust
#[test] fn cloth_and_pins_round_trip_through_the_native_format() {}
#[test] fn a_cloth_that_no_longer_fits_is_dropped_with_a_warning() { /* shift the stored vertices by 5 mm in the section entry: cloth absent, warnings == [ClothDiscarded { cloth }], the piece and pins load */ }
#[test] fn a_history_that_touches_a_dropped_cloth_is_discarded() { /* the history set the cloth's positions: HistoryDiscarded { Inconsistent } also reported */ }
#[test] fn a_file_without_the_sim_section_opens_unchanged() {}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc cloth`: the tests fail to compile.
- [ ] **Step 3: Implement** the module, the warning and the load check.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-cmd`, `cargo test -p seamwright-ui` (every fixture file still opens), `cargo test -p seamwright-doc --doc` and both clippy runs on `seamwright-doc` (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Store cloth meshes, draped positions and pins in the document

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: cloth and pins round-trip; a stored mesh that no longer fits is dropped on open with one warning; earlier files open unchanged.

### Task 8: Cloth and pins in the 3D renderer

The owner asked that every piece shows in the 3D view as flat or draped cloth with both faces visible, and that saved pins are drawn as markers. This task delivers cloth and pin drawing in `View3dRenderer`.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs`, `gpu/view3d.wgsl`, `gpu/tests.rs`, `src/seamwright-render/src/view3d/mod.rs` (re-exports)

**Interfaces:**
- Consumes: the solid pipelines and display modes of `View3dRenderer`; `Solid` sphere meshing for the markers.
- Produces:

```rust
pub const PIN_RADIUS_MM: f64 = 6.0;
#[derive(Clone, Debug, PartialEq)]
pub struct SceneCloth { pub positions: Vec<DVec3> /* world mm */, pub triangles: Vec<[u32; 3]>, pub selected: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenePin { pub at: DVec3 /* world mm */, pub selected: bool }
pub struct View3dScene { /* existing */ pub cloths: Vec<SceneCloth>, pub pins: Vec<ScenePin> }
```

Rules: cloth is drawn in the scene's display mode with depth testing and no face culling; lit mode uses area-weighted vertex normals turned toward the eye in the fragment shader, so both faces are lit. Colours: cloth `[0.55, 0.68, 0.85]`, pins `[0.85, 0.20, 0.25]`, selected cloth or pin the existing `SELECTED_COLOUR`. Wireframe draws cloth triangle edges as it draws solid edges. A pin is a sphere of `PIN_RADIUS_MM` at `at`.

- [ ] **Step 1: Write the failing tests** in `gpu/tests.rs` (offscreen, as the existing ones):

```rust
#[test] fn cloth_is_drawn_from_its_front_and_its_back() { /* one 400 mm square of cloth facing +Z: the centre pixel has cloth colour seen from +Z and from -Z */ }
#[test] fn selected_cloth_uses_the_selection_colour() {}
#[test] fn a_pin_is_drawn_as_a_marker() { /* a pin at the origin, camera framing it: centre pixel is pin colour */ }
#[test] fn wireframe_draws_cloth_edges() { /* wireframe mode: a pixel on a triangle edge is edge colour, a pixel inside a triangle is background */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-render gpu::`: the new tests fail to compile.
- [ ] **Step 3: Implement** the scene fields, buffers, uploads and shader changes.
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo test -p seamwright-ui` (every `View3dScene` literal in the interface crate compiles with empty cloths and pins), the render doc tests and both clippy runs on the two crates (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Draw cloth and pin markers in the 3D view renderer

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the renderer draws cloth from both sides in every display mode and draws pins as markers.

### Task 9: Fabric and the membrane and bending energies

The owner asked for the CPU reference solver with membrane stretch and shear from each triangle's deformation gradient against its flat rest shape (separate warp, weft and shear values from one built-in cotton-like fabric) and hinge-based bending. This task delivers the fabric and the two energies with their gradients and Hessians, checked against finite differences.

**Files:**
- Create: `src/seamwright-sim/src/fabric.rs`, `src/seamwright-sim/src/energy/mod.rs`, `energy/membrane.rs`, `energy/membrane/tests.rs`, `energy/bending.rs`, `energy/bending/tests.rs`, `energy/psd.rs`, `energy/psd/tests.rs`
- Modify: `src/seamwright-sim/src/lib.rs` (`mod fabric; mod energy;`, re-export `Fabric` and `COTTON`)

**Interfaces:**
- Produces (the energies are crate-private; positions in metres):

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fabric { pub density_kg_m2: f64, pub warp_n_m: f64, pub weft_n_m: f64, pub shear_n_m: f64, pub bending_n_m: f64, pub thickness_m: f64, pub friction: f64 }
pub const COTTON: Fabric = Fabric { density_kg_m2: 0.120, warp_n_m: 2000.0, weft_n_m: 3000.0, shear_n_m: 20.0, bending_n_m: 4.5e-6, thickness_m: 0.002, friction: 0.41 };
pub(crate) struct Membrane { /* rest inverse, rest area m², stiffnesses */ }
impl Membrane {
    pub(crate) fn new(rest: [DVec2; 3], fabric: &Fabric) -> Option<Membrane>; // None when the rest area is below 1e-12 m²
    pub(crate) fn energy(&self, x: [DVec3; 3]) -> f64;            // J
    pub(crate) fn gradient(&self, x: [DVec3; 3]) -> [DVec3; 3];   // N
    pub(crate) fn hessian(&self, x: [DVec3; 3]) -> [[f64; 9]; 9]; // exact, N/m
    pub(crate) fn projected_hessian(&self, x: [DVec3; 3]) -> [[f64; 9]; 9]; // eigenvalues clamped at zero
}
pub(crate) struct Hinge { pub(crate) vertices: [u32; 4], /* 4×4 matrix Q, scaled by stiffness */ }
pub(crate) fn hinges(triangles: &[[u32; 3]], rest: &[DVec2], bending_n_m: f64) -> Vec<Hinge>;
impl Hinge { pub(crate) fn energy(&self, x: &[DVec3]) -> f64; pub(crate) fn gradient(&self, x: &[DVec3]) -> [DVec3; 4]; pub(crate) fn hessian(&self) -> [[f64; 4]; 4]; } // the 12×12 Hessian is this ⊗ I3
pub(crate) fn project_psd<const N: usize>(matrix: &mut [[f64; N]; N]);
```

Rules: membrane energy is A·(½ k_warp E11² + ½ k_weft E22² + 2 k_shear E12²) with F = Ds·Dm⁻¹ (3×2), E = ½(FᵀF − I), warp along the rest x axis; sources Baraff and Witkin 1998 and Volino, Magnenat-Thalmann and Faure 2009. Bending: Bergou, Wardetzky, Harmon, Zorin and Grinspun 2006, "A quadratic bending model for inextensible surfaces": per interior edge, K from the cotangent weights of the two rest triangles, Q = 3/(A₀ + A₁)·KᵀK, energy ½·B·Σ xᵀQx. `project_psd` uses cyclic Jacobi (Golub and Van Loan 2013, 8.5) and clamps negative eigenvalues to zero (Teran, Sifakis, Irving and Fedkiw 2005). Document every source in the code.

- [ ] **Step 1: Write the failing tests:**

```rust
// energy/membrane/tests.rs   (finite differences: central, step 1e-7 m)
#[test] fn membrane_energy_is_zero_at_rest_and_under_rigid_motion() { /* < 1e-18 J */ }
#[test] fn membrane_gradient_matches_finite_differences() { /* 10 fixed deformed states: relative error <= 1e-6 */ }
#[test] fn membrane_hessian_matches_finite_differences_of_the_gradient() { /* relative error <= 1e-5 */ }
#[test] fn warp_weft_and_shear_each_scale_their_own_strain() { /* stretch x by 1%: energy == A·½·k_warp·E11²; y: k_weft; shear: 2·k_shear·E12², each within 1e-9 relative */ }
#[test] fn projected_hessian_is_positive_semi_definite_and_exact_when_stretched() { /* compressed state: min eigenvalue >= -1e-9·max; pure stretch: equals hessian within 1e-9 */ }
// energy/bending/tests.rs
#[test] fn bending_energy_is_zero_for_any_flat_configuration() { /* the rest mesh, also rotated and moved in-plane */ }
#[test] fn bending_gradient_and_hessian_match_finite_differences() {}
#[test] fn bending_energy_scales_with_the_stiffness() {}
#[test] fn a_boundary_edge_is_no_hinge() { /* two triangles: one hinge */ }
// energy/psd/tests.rs
#[test] fn project_psd_keeps_a_positive_matrix() {}
#[test] fn project_psd_clamps_negative_eigenvalues() { /* diag(2, -1, 3) rotated: result has eigenvalues (2, 0, 3) within 1e-12 */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim energy::`: the tests fail to compile.
- [ ] **Step 3: Implement** the fabric and the energies.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim`, `cargo test -p seamwright-sim --doc` and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the cotton fabric and the membrane and bending energies

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: both energies with gradients and Hessians, checked against finite differences, and the fabric constants with their source.

### Task 10: Contact, friction and the linear solve

The owner asked for collision with the four primitives through a signed distance with a collision thickness, a friction coefficient so a drape can come to rest on a face, and a preconditioned conjugate-gradient solve. This task delivers the contact and friction energies per vertex and the block-sparse matrix with PCG.

**Files:**
- Create: `src/seamwright-sim/src/contact.rs`, `contact/tests.rs`, `src/seamwright-sim/src/linear.rs`, `linear/tests.rs`
- Modify: `src/seamwright-sim/src/lib.rs` (`mod contact; mod linear;`)

**Interfaces:**
- Consumes: Task 1's `Solid::signed_distance` (millimetres: convert at the call), `Fabric`.
- Produces (crate-private, SI):

```rust
pub(crate) const CONTACT_STIFFNESS_PER_KG: f64 = 1.0e6;   // s⁻²
pub(crate) const FRICTION_SMOOTHING_M_S: f64 = 1.0e-3;    // m/s
pub(crate) struct Penalty { pub(crate) energy: f64, pub(crate) gradient: DVec3, pub(crate) hessian: DMat3 }
pub(crate) fn penalty(solids: &[Solid], x: DVec3, mass_kg: f64, thickness_m: f64) -> Penalty; // summed over solids
pub(crate) struct Friction { /* lagged normal force N, tangent basis, start position, coefficient, step */ }
impl Friction {
    pub(crate) fn lagged(solids: &[Solid], start: DVec3, mass_kg: f64, fabric: &Fabric, step_s: f64) -> Vec<Friction>; // one per solid in contact at the start
    pub(crate) fn energy(&self, x: DVec3) -> f64;
    pub(crate) fn gradient(&self, x: DVec3) -> DVec3;
    pub(crate) fn hessian(&self, x: DVec3) -> DMat3; // positive semi-definite form
}
pub(crate) struct BlockMatrix { /* symmetric, 3×3 blocks, rows by vertex */ }
impl BlockMatrix {
    pub(crate) fn new(vertices: usize, pairs: &[(u32, u32)]) -> BlockMatrix;
    pub(crate) fn add(&mut self, row: u32, column: u32, block: DMat3);
    pub(crate) fn multiply(&self, x: &[DVec3], out: &mut [DVec3]);
}
pub(crate) struct PcgReport { pub(crate) iterations: usize, pub(crate) converged: bool }
pub(crate) fn pcg(matrix: &BlockMatrix, rhs: &[DVec3], fixed: &[bool], x: &mut [DVec3], tolerance: f64, max_iterations: usize) -> PcgReport;
```

Rules:
- Penalty: for each solid with d < thickness (d the signed distance in metres), energy ½·k·(thickness − d)², k = `CONTACT_STIFFNESS_PER_KG` × mass; gradient −k·(thickness − d)·n; Hessian k·n·nᵀ (the Gauss–Newton part: exact on flat faces).
- Friction: Li et al. 2020, "Incremental Potential Contact", section 5: normal force N = k·(thickness − d) at the step start, tangent basis T orthogonal to n there, u = Tᵀ(x − start), energy μ·N·f₀(‖u‖) with the smoothed f₀ over ε = `FRICTION_SMOOTHING_M_S` × step, its gradient, and its positive semi-definite Hessian from that section.
- PCG: block-Jacobi preconditioner (the inverse of each diagonal block), stops at ‖r‖ ≤ tolerance·‖rhs‖ or `max_iterations`; rows marked fixed are held at zero change. Source: Shewchuk 1994.

- [ ] **Step 1: Write the failing tests:**

```rust
// contact/tests.rs  (finite differences, central, step 1e-7 m)
#[test] fn penalty_is_zero_beyond_the_thickness() {}
#[test] fn penalty_gradient_matches_finite_differences_on_every_kind() { /* cube, sphere, capsule, cone: points 1 mm inside the thickness band and 10 mm inside the solid */ }
#[test] fn penalty_hessian_matches_finite_differences_on_a_flat_face() { /* cube top face */ }
#[test] fn friction_gradient_and_hessian_match_finite_differences() { /* slip below and above the smoothing speed, away from the switch */ }
#[test] fn friction_hessian_is_positive_semi_definite() {}
#[test] fn friction_opposes_tangential_slip() { /* gradient · slip direction > 0 */ }
// linear/tests.rs
#[test] fn pcg_solves_a_small_spd_system() { /* 6 vertices, chain matrix: matches a dense solve within 1e-8 */ }
#[test] fn pcg_keeps_fixed_rows_unchanged() {}
#[test] fn pcg_reports_its_iterations_and_convergence() {}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim contact:: linear::` (two runs): the tests fail to compile.
- [ ] **Step 3: Implement** both modules.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim`, doc tests and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add primitive contact, friction and the preconditioned solve

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: contact and friction energies with checked derivatives, and a block-Jacobi PCG that solves and respects fixed rows.

### Task 11: The integrator, the hanging sheet and the cantilever bend

The owner asked for the CPU reference solver: implicit (backward Euler) integration with Newton steps and a preconditioned conjugate-gradient solve, gravity, mass from the area density, damping so cloth comes to rest, pins that hold a point at a target, and the standard scenes as checks. This task delivers the deterministic headless `Solver` and the hanging-sheet and cantilever scenes.

**Files:**
- Create: `src/seamwright-sim/src/solver/mod.rs`, `solver/tests/mod.rs` (shared scene builders: a rectangle mesh through `mesh_rings`, scene and stepping helpers), `solver/tests/stepping.rs`, `solver/tests/hanging.rs`, `solver/tests/cantilever.rs`
- Modify: `src/seamwright-sim/src/lib.rs` (`mod solver;` and re-exports)

**Interfaces:**
- Consumes: Task 9's `Membrane`, `hinges`, `project_psd`, `Fabric`; Task 10's `penalty`, `Friction`, `BlockMatrix`, `pcg`; `Solid`.
- Produces (public, re-exported from the crate root):

```rust
pub const TIME_STEP_S: f64 = 1.0 / 240.0;
pub const GRAVITY_M_S2: f64 = 9.81;
pub const DAMPING_PER_S: f64 = 1.0;
pub const SETTLE_J_PER_KG: f64 = 2.0e-6;
pub const GRAB_STIFFNESS_N_M: f64 = 50.0;
#[derive(Debug, Clone, PartialEq)]
pub struct SimPiece {
    pub piece: ObjectId,
    pub rest: Vec<DVec2>,          // pattern mm
    pub triangles: Vec<[u32; 3]>,
    pub positions: Vec<DVec3>,     // world mm, start of the run
    pub pins: Vec<(u32, DVec3)>,   // vertex, held world mm
}
#[derive(Debug, Clone, PartialEq)]
pub struct SimScene { pub pieces: Vec<SimPiece>, pub solids: Vec<Solid>, pub fabric: Fabric }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab { pub piece: usize, pub vertex: u32, pub target: DVec3 /* world mm */ }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepReport { pub newton_iterations: usize, pub cg_iterations: usize, pub kinetic_j_per_kg: f64 }
pub struct Solver { /* private */ }
impl Solver {
    pub fn new(scene: SimScene) -> Solver;
    pub fn step(&mut self) -> StepReport;
    pub fn set_grab(&mut self, grab: Option<Grab>);
    pub fn positions_mm(&self) -> Vec<Vec<DVec3>>; // per piece, scene order
    pub fn kinetic_j_per_kg(&self) -> f64;
    pub fn is_settled(&self) -> bool;               // a step has run and the last one ended below SETTLE_J_PER_KG
    pub fn time_s(&self) -> f64;
}
```

Rules the code must keep:
- **Units.** Millimetres in, metres inside, millimetres out. Rest shapes are the flat pattern (never a draped shape).
- **Mass.** Lumped: each vertex gets a third of the rest area of each triangle it belongs to, times the fabric's area density.
- **Step.** Minimise the incremental potential E(x) = (1/2h²)(x − x̂)ᵀM(x − x̂) + (α/2h)(x − xₙ)ᵀM(x − xₙ) + Ψ(x), with x̂ = xₙ + h·vₙ, α = `DAMPING_PER_S` (mass-proportional damping as a dissipation potential), and Ψ the membrane, bending, gravity (−Y), contact, friction (lagged at xₙ) and grab-spring energies. Newton: the Hessian of E with each membrane block projected positive semi-definite, assembled into a `BlockMatrix`; solve with `pcg` (tolerance 1e-4, at most 400 iterations); backtracking line search on E (Armijo constant 1e-4, at most 12 halvings); at most 4 iterations; stop when the largest vertex update is below 1e-5 m. Then vₙ₊₁ = (xₙ₊₁ − xₙ)/h. Sources: Martin, Thomaszewski, Grinspun and Gross 2011, "Example-based elastic materials"; Gast, Schroeder, Stomakhin, Jiang and Teran 2015, "Optimization integrator for large time steps".
- **Pins.** A pinned vertex is set to its held position at the start of the run and is a fixed row in every solve (constraint elimination). A grabbed vertex is not fixed: it carries the `GRAB_STIFFNESS_N_M` spring to its target.
- **Kinetic energy** is ½·Σ mᵢ|vᵢ|² divided by the total mass, in J/kg.
- **Determinism.** No randomness, no threads inside a step, fixed iteration orders: the same scene stepped the same number of times gives bit-identical positions.
- **Degenerate triangles.** A triangle whose rest area is below 1e-12 m² carries no membrane energy and adds no mass.

- [ ] **Step 1: Write the failing tests.** In `solver/tests/stepping.rs`:

```rust
#[test] fn a_free_sheet_falls_with_gravity() { /* no solids, no pins: after 24 steps (0.1 s) the mean y has dropped within 5% of g/α·(t − (1 − e^(−αt))/α) = 47.5 mm, the fall with mass-proportional damping α = 1 s⁻¹ */ }
#[test] fn stepping_is_deterministic() { /* two solvers from one scene, 100 steps: positions bit-equal */ }
#[test] fn pinned_vertices_stay_at_their_held_positions() { /* exactly equal after 100 steps */ }
#[test] fn a_grab_pulls_its_vertex_toward_the_target() { /* free sheet with a top corner grabbed 100 mm above it: after 1 s the vertex is within 50 mm of the target */ }
#[test] fn a_settled_scene_reports_settled() { /* a sheet with every vertex pinned: settled after one step */ }
#[test] fn newton_and_pcg_stay_within_their_limits() { /* every StepReport: newton_iterations <= 4, cg_iterations <= 1600 */ }
```

  In `solver/tests/hanging.rs` (a 500 mm square of `COTTON` in the plane z = 0, upright, its two top corners pinned where they start):

```rust
#[test] fn hanging_sheet_settles_level_and_unstretched() {
    // pass: is_settled within 2400 steps (10 s); the two bottom corners' y agree within 1 mm;
    // the largest principal Green strain of every triangle is below 0.01; no vertex is above the pins
}
```

  In `solver/tests/cantilever.rs` (a 200 × 50 mm strip meshed at 10 mm, horizontal in y = 0, every vertex with x ≤ 50 mm pinned; `COTTON` with `bending_n_m` replaced by B):

```rust
#[test] fn cantilever_tip_deflection_matches_beam_theory() {
    // B = 1e-2 N·m: settles within 2400 steps; mean tip deflection (vertices at x = 200 mm) is within 25% of
    // ρ·g·L⁴ / (8·B) with L = 0.15 m (7.45 mm). Source: the clamped beam under uniform load (Euler–Bernoulli).
}
#[test] fn doubling_the_bending_stiffness_halves_the_tip_deflection() { /* B = 2e-2 N·m: ratio of deflections within 10% of 2 */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim solver::`: the tests fail to compile.
- [ ] **Step 3: Implement** the solver as the Interfaces block and rules say.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` (all pass; report each scene's measured values in the task report), `cargo test -p seamwright-sim --doc` and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the implicit cloth solver with the hanging and cantilever scenes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a deterministic headless solver that passes the hanging sheet and the cantilever bend with the stated criteria.

### Task 12: Drape over a sphere and the headless exit scene

The owner asked for the standard scene "drape over a sphere" and for the exit, "a square piece drapes over a cube and settles", checked headless with stated thresholds. This task delivers those scene tests and the Review Focus test for a piece that starts inside a primitive.

**Files:**
- Create: `src/seamwright-sim/src/solver/tests/sphere.rs`, `src/seamwright-sim/src/solver/tests/cube.rs`
- Modify: `src/seamwright-sim/src/solver/tests/mod.rs` (`mod sphere; mod cube;`)

**Interfaces:**
- Consumes: Task 11's `Solver`, `SimScene`, `SimPiece`, the shared builders in `solver/tests/mod.rs`; `Solid` and `Solid::signed_distance`.
- Produces: tests only.

Scenes: a 500 mm square meshed by `mesh_rings` at 20 mm, horizontal (world = (x − 250, height, −(y − 250)) for pattern (x, y) in 0..500), `COTTON`, no pins. The default primitives: a sphere of radius 150 mm resting on the ground (centre (0, 150, 0)); a cube of side 200 mm on the ground (y from 0 to 200, centred on the Y axis).

- [ ] **Step 1: Write the tests:**

```rust
// sphere.rs — sheet at height 400 mm over the sphere
#[test] fn sheet_drapes_over_a_sphere_and_settles() {
    // pass: is_settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm;
    // the vertex nearest the sheet centre has y within 1.5 mm of 302 mm (sphere top + 2 mm thickness);
    // the draped x extent and z extent agree within 10 mm; the lowest vertex is below y = 150 mm
}
// cube.rs — sheet at height 300 mm over the cube: the exit scene
#[test] fn square_drapes_over_a_cube_and_settles() {
    // pass: is_settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm;
    // every vertex with |x| <= 80 mm and |z| <= 80 mm has y within 1.5 mm of 202 mm (top face + 2 mm thickness)
}
#[test] fn a_piece_starting_inside_a_cube_is_pushed_out_without_exploding() {
    // sheet of 300 mm at height 120 mm, centred: every position finite after every step; after 480 steps (2 s)
    // every vertex has signed distance >= -0.5 mm and lies within 1000 mm of the cube centre
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim solver::tests::sphere solver::tests::cube` (two filters, two runs). The tests use only existing code; a failure is a solver fault: report the measured values and stop the lane (never loosen a criterion).
- [ ] **Step 3: Run** `cargo test -p seamwright-sim` and both clippy runs on the crate (no warnings).
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Check the cloth solver over a sphere and a cube

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the sphere and cube scenes pass headless with the stated criteria, and a sheet started inside a cube comes out intact.

### Task 13: Cloth state, rigid motions and the solver scene

The owner asked that every piece shows as flat cloth at its placement until simulated, that a run starts from the current cloth shape of every piece, that saved pins hold their vertex (binding to the vertex nearest the anchor), and that the solver uses the primitives' current shapes. This task delivers the functions that read a document into cloth and into a `SimScene`, a cache of flat meshes, and the 2D rigid-motion fit the edit rules use.

**Files:**
- Create: `src/seamwright-sim/src/cloth.rs`, `cloth/tests.rs`, `src/seamwright-sim/src/rigid.rs`, `rigid/tests.rs`, `src/seamwright-sim/src/scene.rs`, `scene/tests.rs`
- Modify: `src/seamwright-sim/src/lib.rs` (modules and re-exports)

**Interfaces:**
- Consumes: Task 5's `mesh_piece`, `piece_rings`, `PieceMesh`, `PieceRings`; Task 6's `PieceView::placement` and `Placement`; Task 7's `ClothView`, `PinView`, `ClothKinds`; Task 11's `SimScene`, `SimPiece`, `COTTON`; `PatternGeometry`; `seamwright_doc::scene::solid_of`.
- Produces:

```rust
// cloth.rs
#[derive(Debug, Clone, PartialEq)]
pub struct PieceCloth {
    pub piece: ObjectId,
    pub mesh: Arc<PieceMesh>,      // vertices in absolute pattern mm
    pub positions: Vec<DVec3>,     // world mm
    pub stored: Option<ObjectId>,  // the sim.cloth object, when the drape is stored
}
#[derive(Debug, Default)]
pub struct FlatMeshes { /* piece id -> (PieceRings, Arc<PieceMesh>) */ }
impl FlatMeshes {
    pub fn new() -> FlatMeshes;
    pub fn mesh(&mut self, piece: &PieceGeom) -> Result<Arc<PieceMesh>, MeshError>; // re-meshes only when the piece's rings changed
}
pub fn flat_positions(mesh: &PieceMesh, placement: &Placement) -> Vec<DVec3>;
pub fn piece_cloths(document: &Document, geometry: &PatternGeometry, meshes: &mut FlatMeshes) -> Vec<PieceCloth>;
// rigid.rs
pub const RIGID_TOLERANCE_MM: f64 = 1.0e-6;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rigid2d { pub angle: f64 /* rad */, pub offset: DVec2 /* mm */ }
impl Rigid2d { pub fn apply(&self, point: DVec2) -> DVec2; } // Rz(angle)·point + offset
pub fn rigid_motion(from: &[DVec2], to: &[DVec2]) -> Option<Rigid2d>;
// scene.rs
pub fn nearest_vertex(mesh: &PieceMesh, anchor: DVec2) -> u32;
pub fn sim_scene(document: &Document, cloths: &[PieceCloth]) -> SimScene;
```

Rules the code must keep:
- `piece_cloths` returns one entry per piece of the geometry that meshes without error, in geometry order: the stored `sim.cloth` of the piece when it reads (its vertices, triangles and boundary form the mesh; its positions), else the flat mesh from `meshes` at `flat_positions` of the piece's placement. A piece that fails to mesh is skipped with a `tracing::warn!` naming the piece id.
- `rigid_motion`: same lengths (else `None`), least-squares proper rotation and translation (2D Kabsch: Kabsch 1976, "A solution for the best rotation to relate two sets of vectors"), `None` when the determinant is a reflection or any point misses by more than `RIGID_TOLERANCE_MM`.
- `sim_scene`: one `SimPiece` per cloth (rest = mesh vertices); every `sim.pin` of that piece bound to `nearest_vertex` of its anchor with its `held` position (two pins on one vertex: the one with the smaller object id holds); solids from every object `solid_of` accepts, in object order; fabric `COTTON`. `nearest_vertex` breaks ties by the lower index.

- [ ] **Step 1: Write the failing tests** (documents built through a `Session` over `builtin_registry` plus a test mod that registers the `sim` kind schemas; commands create pieces and primitives):

```rust
// cloth/tests.rs
#[test] fn a_piece_without_stored_cloth_is_flat_at_its_placement() { /* positions == placement.to_world(vertex) */ }
#[test] fn a_stored_cloth_is_read_as_stored() {}
#[test] fn flat_meshes_reuse_the_mesh_until_the_piece_changes() { /* Arc::ptr_eq on a second call; a moved corner gives a new Arc */ }
// rigid/tests.rs
#[test] fn rigid_motion_recovers_a_rotation_and_offset() { /* angle 0.4, offset (12, -7): within 1e-9 */ }
#[test] fn rigid_motion_refuses_a_reflection() {}
#[test] fn rigid_motion_refuses_a_scale() { /* 1.001 scale */ }
#[test] fn rigid_motion_refuses_a_partial_move() { /* one of 8 points moved 1 mm */ }
// scene/tests.rs
#[test] fn sim_scene_binds_each_pin_to_the_nearest_vertex() {}
#[test] fn sim_scene_includes_every_primitive_as_a_solid() { /* a cube and a sphere: two solids equal to solid_of */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim cloth:: rigid:: scene::` (three filters): the tests fail to compile.
- [ ] **Step 3: Implement** the three modules.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim`, doc tests and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Read pieces into cloth and into a solver scene

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a document's pieces read as flat or stored cloth, a 2D rigid motion is fitted or refused, and a `SimScene` is built with pins and primitives.

### Task 14: The worker thread

The owner asked that the simulation runs beside the interface, which stays responsive, at real-time pace (falling behind drops the backlog), that it stops stepping once settled and resumes on any input, and that the solver is driven by a thin worker over deterministic stepping. This task delivers the worker thread.

**Files:**
- Create: `src/seamwright-sim/src/worker.rs`, `src/seamwright-sim/src/worker/tests.rs`
- Modify: `src/seamwright-sim/src/lib.rs`

**Interfaces:**
- Consumes: Task 11's `Solver`, `SimScene`, `Grab`.
- Produces:

```rust
pub const MAX_BACKLOG_S: f64 = 0.1;
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub pieces: Vec<(ObjectId, Vec<DVec3>)>, // world mm, scene order
    pub settled: bool,
    pub time_s: f64,                          // simulated seconds since the run began
    pub steps: u64,
}
pub struct Worker { /* thread handle and shared state */ }
impl Worker {
    pub fn start(scene: SimScene) -> Worker;  // thread name "seamwright-sim"
    pub fn snapshot(&self) -> Arc<Snapshot>;  // never waits on a step
    pub fn set_grab(&self, grab: Option<Grab>);
    pub fn stop(self) -> Arc<Snapshot>;       // asks the thread to end after its current step, joins it, returns the last snapshot
}
impl Drop for Worker {}                         // stops and joins
```

Rules the code must keep:
- The thread owns the `Solver`. Inputs (grab, stop) sit in a `Mutex` with a `Condvar`; the latest `Snapshot` sits in a `Mutex<Arc<Snapshot>>` replaced after each step. The interface side only locks to swap an `Arc` or set an input, never across a step.
- **Pace.** The thread keeps simulated time equal to wall time since start: it steps while simulated time is behind, and sleeps (`Condvar::wait_timeout`) until the next step is due. When simulated time falls more than `MAX_BACKLOG_S` behind, it moves the wall-clock origin so the backlog is dropped (slow motion).
- **Settling.** When the solver reports settled and no input changed since the last step, the thread waits on the `Condvar` with no timeout until an input changes or stop is asked; on waking it re-bases the wall clock so it does not catch up the sleeping time.
- A snapshot before the first step holds the scene's start positions, `steps` 0.
- A panic on the thread is not caught: `stop` and `Drop` propagate it with `std::panic::resume_unwind`.

- [ ] **Step 1: Write the failing tests** in `worker/tests.rs` (small scenes: a 100 mm square at 20 mm; every wait polls with a 30 s bound and fails at the bound):

```rust
#[test] fn the_first_snapshot_holds_the_start_positions() {}
#[test] fn the_worker_steps_at_real_time_pace() { /* over a measured wall interval of at least 0.5 s, time_s <= elapsed + TIME_STEP_S and steps > 0 */ }
#[test] fn a_settled_run_stops_stepping() { /* every vertex pinned: settled; the step count is unchanged across a 0.2 s wall interval */ }
#[test] fn a_grab_wakes_a_settled_run() { /* a 100 mm square hanging from two pinned corners, waited until settled; set_grab on a bottom corner with a target 50 mm away: the step count rises within the bound */ }
#[test] fn stop_joins_the_thread_and_returns_the_last_snapshot() { /* the returned snapshot's steps >= those of the last snapshot read before stop */ }
#[test] fn dropping_a_worker_stops_it() { /* drop of a running worker returns within the bound, measured with Instant */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim worker::`: the tests fail to compile.
- [ ] **Step 3: Implement** `worker.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` three times in a row (all pass each time: a flaky timing test stops the lane), doc tests and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Run the cloth solver on a worker thread at real-time pace

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a worker that steps in real time, drops a backlog, sleeps when settled, wakes on input, and stops and joins cleanly.

### Task 15: Cloth in step with edits, pins and Reset

The owner asked that a rigid 2D move keeps a piece still in 3D, that a 2D edit puts the edited piece back to flat at its placement, that moving a piece in 3D carries its drape and pins, that pins are document objects added by click and removed by Delete, and that Reset puts pieces back to flat cloth at their placements in one undo step. This task delivers the after-edit rule and the document commands; the mod that registers them comes in Task 16.

**Files:**
- Create: `src/seamwright-sim/src/rule.rs`, `rule/tests.rs`, `src/seamwright-sim/src/sim_mod/mod.rs`, `sim_mod/tests.rs`
- Modify: `src/seamwright-sim/src/lib.rs`

**Interfaces:**
- Consumes: Task 2's `Transaction::before` and `touched`; Task 3's `AfterEditFn` and `Registrar::after_edit`; Task 5's `piece_rings` and `PARTICLE_DISTANCE_MM`; Task 6's `Placement::after_rigid_2d`, `carry` and the `position`/`rotation` parameters; Task 7's kinds, views and `kind_schemas`; Task 13's `rigid_motion`, `flat_positions`, `FlatMeshes`, `piece_cloths`; `DeleteRule`; `PatternGeometry::build`.
- Produces:

```rust
pub const CMD_RESET: &str = "sim.reset";
pub const CMD_ADD_PIN: &str = "sim.add_pin";       // internal: params piece (reference), anchor (point mm), held (3D point mm)
pub const MSG_NO_PIECE: &str = "sim.no_piece";     // "The document has no pieces."
pub const MSG_NOT_A_PIECE: &str = "sim.not_a_piece"; // "The pin must be on a piece."
pub(crate) fn keep_cloth_in_step(tx: &mut Transaction<'_>) -> Result<(), CommandError>;
pub(crate) fn register_document(registrar: &mut Registrar<'_>) -> Result<(), RegistryError>; // kinds, the rule, the pin delete rule, sim.reset, sim.add_pin, the messages
```

Rules the code must keep:
- **The rule** returns at once when no touched object is (now or before) of a `pattern.*` or `sim.*` kind. Otherwise, with `before = tx.before()` and the pattern geometry of both documents:
  1. Remove every `sim.cloth` and `sim.pin` whose piece no longer exists.
  2. For each piece in both documents whose placement changed in this edit: set every position of its cloth (when stored) to `old.carry(&new, p)` and every pin's `held` likewise.
  3. For each piece in both geometries whose `piece_rings` (at `PARTICLE_DISTANCE_MM`, every point flattened in order: outline, holes, lines) differ: when the two flattened point lists have the same length and `rigid_motion` fits them, set the placement to `after_rigid_2d(angle, offset)` (stored through `rotation_angles`), move the cloth's 2D `vertices` and every pin's `anchor` by the motion, and leave world positions and `held` alone; otherwise remove the piece's `sim.cloth` (the piece is flat at its placement; pins keep their anchors).
  The rule writes nothing when nothing changes. It does not depend on which command ran.
- **`sim.reset`**: enabled when the document has a piece (else `MSG_NO_PIECE`). Targets: the selected pieces, or every piece when no piece is selected. For each target with a stored cloth, set its positions to `flat_positions` of its mesh at the placement (the mesh is kept); every pin of a target gets `held = placement.to_world(anchor)`. One edit, label `sim.reset`. A target with no stored cloth and no pins changes nothing; a run that changes nothing records no step.
- **`sim.add_pin`**: internal (no menu, no grid, no shortcut); refuses a `piece` that is not a `pattern.piece` with `MSG_NOT_A_PIECE`; inserts one `sim.pin`.
- **Pin delete rule** for `sim.pin`: removes the pins. Deleting a piece removes its cloth and pins through step 1 of the rule in the same undo step.

- [ ] **Step 1: Write the failing tests.** `sim_mod/tests.rs` declares a `#[cfg(test)]` mod type that calls `register_document`, and builds a `Session` over `builtin_registry` plus it:

```rust
// rule/tests.rs
#[test] fn moving_a_piece_in_2d_keeps_it_still_in_3d() { /* pattern.move of the whole piece by (40, -15): every boundary point's world position unchanged within 1e-6 mm; one undo step */ }
#[test] fn rotating_a_piece_in_2d_keeps_its_drape_and_pins() { /* stored cloth and a pin; rotate 30° about a point: world positions and held unchanged, vertices and anchor moved by the rotation */ }
#[test] fn flipping_a_piece_makes_it_flat() { /* stored cloth removed */ }
#[test] fn scaling_a_piece_makes_it_flat() {}
#[test] fn moving_one_corner_makes_the_piece_flat_and_keeps_its_pins() {}
#[test] fn typing_a_new_placement_carries_the_drape_and_pins() { /* seamwright.set_param position: every cloth position and held moved by the same offset */ }
#[test] fn renaming_a_piece_changes_nothing_else() {}
#[test] fn an_edit_to_a_primitive_leaves_cloth_alone() {}
// sim_mod/tests.rs
#[test] fn reset_puts_the_selected_piece_flat_and_undo_restores_the_drape() { /* run, undo, compare the document with the original */ }
#[test] fn reset_with_no_selection_resets_every_piece() {}
#[test] fn reset_moves_pins_to_their_flat_placed_anchors() {}
#[test] fn reset_is_disabled_without_a_piece() {}
#[test] fn add_pin_inserts_a_pin_and_undo_removes_it() { /* run, undo, compare */ }
#[test] fn add_pin_refuses_a_primitive() { /* MSG_NOT_A_PIECE, document unchanged */ }
#[test] fn deleting_a_pin_removes_it_and_undo_restores_it() { /* seamwright.delete; undo; compare */ }
#[test] fn deleting_a_draped_pinned_piece_removes_its_cloth_and_pins_and_undo_restores_them() {}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim rule:: sim_mod::` (two filters): the tests fail to compile.
- [ ] **Step 3: Implement** `rule.rs` and `sim_mod/mod.rs` (`register_document` and the command and message definitions).
- [ ] **Step 4: Run** `cargo test -p seamwright-sim`, doc tests and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Keep cloth and pins in step with edits and add Reset and pins

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every pattern edit, by any command, keeps pieces still in 3D or puts them flat; pins and Reset are undoable commands; deleting a piece takes its cloth and pins.

### Task 16: The Simulate command and run control

The owner asked for a Simulate on/off command per open document (not saved, off on open): on starts a run on a worker thread from the current cloth; off writes the shape as one undo step (none when unchanged); any edit while on first records the run as its own step; after the edit the run restarts unless a piece's flat shape changed (then Simulate turns off, or back on when the preference says so); Undo while on records, undoes and turns Simulate off; Redo is off while on; saving records first and the run continues; Reset while on continues the run. This task delivers `SimControl`, `SimMod` and `sim.simulate`.

**Files:**
- Create: `src/seamwright-sim/src/control.rs`, `src/seamwright-sim/src/control/tests.rs`
- Modify: `src/seamwright-sim/src/sim_mod/mod.rs`, `sim_mod/tests.rs`, `src/seamwright-sim/src/lib.rs`

**Interfaces:**
- Consumes: Task 3's `PendingEditFn`, `CommandContext::set_pending_edit`, `write_pending_edit`, `Session::set_pending_edit`, `OpenDocument::has_pending_edit`; Task 2's `Editor::open_gesture`; `GestureId::fresh`; `History::undo_len`; Task 5's `piece_rings`; Task 13's `piece_cloths`, `sim_scene`, `FlatMeshes`, `rigid_motion`; Task 14's `Worker`, `Snapshot`; Task 15's `register_document`.
- Produces:

```rust
pub const CMD_SIMULATE: &str = "sim.simulate";
#[derive(Clone, Default)]
pub struct SimControl { /* Arc<Mutex<..>>: per DocumentHandle: the worker, the run's piece rings, the undo depth after a flush */ }
impl SimControl {
    pub fn new() -> SimControl;
    pub fn is_running(&self, document: DocumentHandle) -> bool;          // a worker is stepping
    pub fn snapshot(&self, document: DocumentHandle) -> Option<Arc<Snapshot>>;
    pub fn set_grab(&self, document: DocumentHandle, grab: Option<Grab>);
    pub fn sync(&self, session: &mut Session, resume_after_2d_edit: bool);
}
pub struct SimMod { /* control */ }
impl SimMod { pub fn new(control: SimControl) -> SimMod; }
impl Mod for SimMod {}  // id "sim": register_document plus sim.simulate
```

Rules the code must keep:
- **Simulate on** (no pending edit on the active document): build `piece_cloths` and `sim_scene`, start a `Worker`, record each piece's rings, and `set_pending_edit(Some(write))`. Simulate is a toggle whose state is `has_pending_edit()` of the active document; enabled when that is true or the document has a piece (else `MSG_NO_PIECE`). Toolbar label "Simulate", no default shortcut.
- **The pending edit** stops the document's worker (`Worker::stop`), and for each piece whose last positions differ from its current cloth positions writes them: insert a `sim.cloth` (mesh vertices, triangles, boundary, positions) or set `positions` on the stored one. It writes under the run's gesture when `editor.open_gesture() == Some(gesture)`, otherwise under `GestureId::fresh()`, with the label `sim.simulate`. It records `undo_len` after writing. It writes nothing when no position changed.
- **Simulate off** (pending edit present): `write_pending_edit()`, then `set_pending_edit(None)`, and forget the document's run.
- **`sync`** runs once per interface frame. For each document whose run was written by the pending edit and still has the pending edit installed:
  1. `undo_len` below the recorded value: an undo happened; `set_pending_edit(handle, None)`, forget the run.
  2. Else build the current `piece_cloths`: when the set of pieces equals the run's and every piece's rings equal the run's rings up to a `rigid_motion`, start a new `Worker` from the current cloth (Simulate stays on).
  3. Else a 2D edit ended the run: with `resume_after_2d_edit`, start a new `Worker` as in 2; without it, `set_pending_edit(handle, None)` and forget the run.
  A document no longer open has its worker stopped and is forgotten. A pending edit removed outside the control (a closed document) is forgotten. Documents not shown keep stepping.
- **Reset while on**: the pending edit writes the run, Reset applies, and `sync` restarts from the reset cloth (rule 2): the run continues.

- [ ] **Step 1: Write the failing tests** in `control/tests.rs` (a `Session` over `builtin_registry` plus `SimMod::new(control)`; a document with a 500 mm square at a placement over a cube; every wait polls `snapshot` with a 10 s bound):

```rust
#[test] fn simulate_on_starts_a_run_and_off_writes_one_undo_step() { /* on; wait until steps >= 24; off: undo_len + 1; the stored cloth positions equal the last snapshot; undo returns the flat cloth; compare with the original document */ }
#[test] fn simulate_off_with_no_change_records_no_step() { /* every vertex pinned: on; off: undo_len unchanged */ }
#[test] fn an_edit_while_running_records_the_run_first_and_the_run_continues() { /* move the cube with scene.transform: undo_len + 2; after sync, is_running */ }
#[test] fn a_2d_edit_while_running_turns_simulate_off() { /* move one corner: after sync, Simulate off; the piece is flat */ }
#[test] fn a_2d_edit_with_the_preference_resumes_the_run() { /* sync(.., true): is_running */ }
#[test] fn a_rigid_2d_move_while_running_keeps_the_run() {}
#[test] fn undo_while_running_returns_the_cloth_and_turns_simulate_off() { /* undo: positions equal those before the run; Simulate off; redo brings the drape back */ }
#[test] fn redo_is_disabled_while_running() {}
#[test] fn saving_while_running_records_the_run_and_the_run_continues() {}
#[test] fn reset_while_running_puts_the_piece_flat_and_the_run_continues() {}
#[test] fn a_closed_document_stops_its_worker() {}
#[test] fn simulate_is_disabled_without_a_piece() {}
#[test] fn a_document_opens_with_simulate_off() { /* save with a drape, open: check state off */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim control::`: the tests fail to compile.
- [ ] **Step 3: Implement** `control.rs` and `SimMod`.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` three times in a row (all pass each time), doc tests and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the Simulate command and run control

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: Simulate runs and records as the design's playback says, headless, with every edit, undo, redo, save and Reset case tested.

### Task 17: The simulation in the shell

The owner asked for Simulate and Reset in the 3D view's tool grid and in a menu, with no default shortcut, and for the preference "Resume simulation after a 2D edit", off by default. This task wires `SimMod` into the application, runs `SimControl::sync` every frame, adds the grid buttons, the menu section, the preference and the strings, and the exit rows for Simulate and Reset.

**Files:**
- Modify: `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/prefs/json.rs`, `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/prefs_window.rs`, `src/seamwright-ui/src/prefs_window/tests.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/menu_skeleton/tests.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`, `src/seamwright-ui/src/fixtures.rs` (only if a helper the tests below need is missing)
- Create: `src/seamwright-ui/src/app/tests/exit_cases/sim.rs`

**Interfaces:**
- Consumes: Task 16's `SimControl`, `SimMod`, `CMD_SIMULATE`; Task 15's `CMD_RESET`, `CMD_ADD_PIN`, `MSG_NO_PIECE`, `MSG_NOT_A_PIECE`; `assemble_registry`, `View3dUiMod::register_ui`, `Registrar::panel_toolbar_item`, `MenuSection`, the `PLACEABLE` list.
- Produces (crate-private unless marked):

```rust
pub(crate) fn assemble_registry(extra: &[&dyn Mod], bus: &ShellBus, canvas: &CanvasShared, view3d: &View3dShared, sim: &SimControl) -> Result<(Registry, BTreeMap<CommandId, PanelId>), RegistryError>;
impl ShellApp { pub(crate) fn sim(&self) -> &SimControl; }
pub struct Preferences { /* existing */ pub resume_simulation: bool }
pub const TOOLS_SIMULATION: MenuSection = MenuSection::new("tools.simulation");
impl Icon { pub const PLAY: Icon = Icon('\u{f04b}'); pub const ARROW_ROTATE_LEFT: Icon = Icon('\u{f0e2}'); }
```

Rules the code must keep:
- `ShellApp` owns one `SimControl`, passes it to `assemble_registry` (which adds `SimMod::new(sim.clone())` after the built-in mods), and calls `self.sim.sync(&mut self.session, self.preferences.resume_simulation)` once per frame after the frame's commands and bus messages have run.
- `resume_simulation` is stored under the key `resume_simulation`; a preferences file without it reads false. The preferences window shows it as a check box labelled "Resume simulation after a 2D edit" (a new `Text` variant).
- `TOOLS_SIMULATION` sits after `TOOLS_WALK` and before `TOOLS_MORE` in the Tools menu and holds Simulate and Reset Cloth; `PLACEABLE` gains both commands.
- The 3D view's grid gains Simulate (`Icon::PLAY`) and Reset Cloth (`Icon::ARROW_ROTATE_LEFT`) after the Transform tool button.
- `en.json` gains every key the strings tests require for the `sim` namespace: `namespace.sim` "Simulation", `command.sim.simulate` "Simulate", `command.sim.reset` "Reset Cloth", `command.sim.add_pin` "Add Pin", `message.sim.no_piece`, `message.sim.not_a_piece`, `kind.sim.cloth` "Cloth", `kind.sim.pin` "Pin", each parameter and property group of the two kinds and of `sim.add_pin`, and the section label of `tools.simulation` "Simulation".

- [ ] **Step 1: Write the failing tests:**

```rust
// prefs/tests.rs
#[test] fn resume_simulation_defaults_to_off_and_round_trips() { /* missing key -> false; true written and read back */ }
// prefs_window/tests.rs
#[test] fn the_resume_simulation_box_sets_the_preference() { /* click the check box through the Shell fixture: preference true */ }
// menu_skeleton/tests.rs
#[test] fn the_simulation_section_is_in_the_tools_menu() {}
// app/tests/menu_tree.rs
#[test] fn simulate_and_reset_are_in_the_tools_menu_and_the_3d_grid() {}
// app/tests/exit_cases/sim.rs: one Case row per command
//   sim.simulate: setup = a square piece over a cube; run; check = the check state is (Toggle, true) and sim().is_running; a second row turns it off and checks one undo step was added
//   sim.reset: setup = a stored drape (Simulate on, wait until steps >= 24 with a 10 s bound, off); run; check = the piece's cloth equals its flat placed positions
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui`: the new tests fail (compile errors count).
- [ ] **Step 3: Implement** the wiring, section, preference, grid buttons, icons and strings.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass, the menu size and strings tests included), `cargo test -p seamwright`, both clippy runs on `seamwright-ui` (no warnings), and `pnpm lint:crate-deps` (exit 0).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Wire the simulation into the shell with its grid buttons, menu and preference

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: Simulate and Reset run from the grid and the Tools menu, runs restart or end each frame as the edits require, and the preference is saved.

### Task 18: Cloth and pins in the 3D view

The owner asked that every pattern piece shows in the 3D view as flat cloth (both faces), that the latest simulated positions show each frame, that pins show as markers, and that pieces and pins are picked in the 3D view like primitives. This task delivers the view side of drawing and click picking.

**Files:**
- Create: `src/seamwright-ui/src/view3d/cloth.rs`, `src/seamwright-ui/src/view3d/tests/cloth.rs`
- Modify: `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/mod.rs` (`mod cloth;`), `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod cloth;`)

**Interfaces:**
- Consumes: Task 8's `SceneCloth`, `ScenePin`, `PIN_RADIUS_MM`; Task 4's `pick_cloth`, `ClothHit`; Task 13's `piece_cloths`, `FlatMeshes`; Task 16's `SimControl::snapshot`; Task 17's `ShellApp::sim` (through the view's shared state); `PinView`.
- Produces (crate-private):

```rust
pub(crate) struct ClothLayer { /* FlatMeshes cache; the last drawn cloths with their piece ids */ }
impl ClothLayer {
    pub(crate) fn new() -> ClothLayer;
    /// The cloth and pin draw lists of the active document: the snapshot positions for a running piece, else its cloth.
    pub(crate) fn build(&mut self, document: &Document, selection: &Selection, snapshot: Option<&Snapshot>) -> (Vec<SceneCloth>, Vec<ScenePin>);
    /// The nearest piece or pin under the ray among the last built lists.
    pub(crate) fn pick(&self, ray: &Ray3) -> Option<(ObjectId, f64 /* ray parameter mm */)>;
    /// The last built cloth hit, for tools that need the triangle and point.
    pub(crate) fn hit(&self, ray: &Ray3) -> Option<ClothHit>;
}
```

Rules: the view fills `View3dScene::cloths` and `pins` from `ClothLayer::build` each frame. A click picks the nearest of the primitive hit, the cloth hit and the pin hit (a pin is a sphere of `PIN_RADIUS_MM`): a cloth hit selects its piece, a pin hit selects the pin, with the same modifier rules as primitives. While a run is on, the view asks for a repaint each frame.

- [ ] **Step 1: Write the failing tests** in `view3d/tests/cloth.rs` (the `Shell` fixture; a piece and primitives created by `run_command`; positional pointer events):

```rust
#[test] fn a_new_piece_shows_as_flat_cloth_facing_the_front_camera() { /* Front camera: the pixel at the piece's projected centre is cloth colour */ }
#[test] fn the_back_of_a_piece_is_drawn() { /* Back camera: same pixel test */ }
#[test] fn clicking_a_piece_selects_it() {}
#[test] fn clicking_a_pin_selects_it() { /* a pin added with sim.add_pin */ }
#[test] fn a_cube_in_front_of_a_piece_is_picked_first() {}
#[test] fn a_running_piece_is_drawn_at_its_snapshot_positions() { /* Simulate on: within a 10 s bound, the drawn positions equal the latest snapshot's */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::cloth`: the tests fail to compile.
- [ ] **Step 3: Implement** `view3d/cloth.rs` and its use in `view.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass) and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Draw and pick cloth and pins in the 3D view

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: pieces show as cloth from both sides, running cloth moves each frame, and pieces and pins are picked by click.

### Task 19: The gizmo on pieces

The owner asked that, with Simulate off, the 3D Transform tool's move and rotate handles move selected pieces as they do primitives (one drag one undo step), that scale does not apply to a piece, and that a piece's drape moves rigidly with it. This task delivers pieces in the gizmo.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/cloth.rs` (the selected pieces' bounds for the gizmo pivot), `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod pieces;`)
- Create: `src/seamwright-ui/src/view3d/tests/pieces.rs`

**Interfaces:**
- Consumes: Task 4's `Gizmo::drag_placements`; Task 6's `scene.transform` on pieces and `PieceView::placement`; Task 18's `ClothLayer`.
- Produces: none public.

Rules: with the Transform tool on and Simulate off, the gizmo shows for a selection of primitives, pieces or both; its pivot treats a piece as the box of its drawn cloth. A move or rotate drag runs `scene.transform` with the primitives' `drag` results and the pieces' `drag_placements` results under one gesture. In scale mode the pieces are left out of the drag (a selection of pieces only shows no scale handles).

- [ ] **Step 1: Write the failing tests** in `view3d/tests/pieces.rs` (the `Shell` fixture; real pointer drags on the handles, as the existing gizmo tests do):

```rust
#[test] fn dragging_the_x_arrow_moves_a_selected_piece() { /* placement position x grows; one undo step; undo restores */ }
#[test] fn dragging_a_ring_turns_a_selected_piece() {}
#[test] fn a_draped_piece_keeps_its_drape_when_moved() { /* stored cloth positions all move by the placement offset */ }
#[test] fn scale_handles_leave_a_piece_alone() { /* a piece and a cube selected: the cube scales, the piece is unchanged */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::pieces`: the tests fail.
- [ ] **Step 3: Implement** the gizmo changes in `view.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass) and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Move and turn pieces with the 3D gizmo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the gizmo moves and turns pieces with primitives in one undo step and never scales a piece.

### Task 20: The grab tool

The owner asked that while Simulate is on the 3D Transform tool becomes the grab tool: pressing on cloth holds the nearest vertex of the hit triangle with a stiff spring, dragging moves it in the plane facing the camera through that point, release lets go, and the drag is part of the run, not its own undo step. This task delivers the grab.

**Files:**
- Create: `src/seamwright-ui/src/view3d/grab.rs`, `src/seamwright-ui/src/view3d/tests/grab.rs`
- Modify: `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/mod.rs` (`mod grab;`), `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod grab;`)

**Interfaces:**
- Consumes: Task 18's `ClothLayer::hit`; Task 16's `SimControl::set_grab`, `snapshot`, `is_running`; Task 11's `Grab`; the view's camera ray functions.
- Produces (crate-private):

```rust
pub(crate) struct GrabDrag { pub(crate) piece: ObjectId, pub(crate) vertex: u32, pub(crate) plane_point: DVec3 /* mm */, pub(crate) plane_normal: DVec3 }
impl GrabDrag {
    pub(crate) fn start(hit: &ClothHit, triangle: [u32; 3], positions: &[DVec3], camera_forward: DVec3) -> GrabDrag; // the triangle vertex nearest hit.point
    pub(crate) fn target(&self, ray: &Ray3) -> Option<DVec3>; // the ray met with the drag plane
}
```

Rules: with the Transform tool on and the active document running, the gizmo is hidden; a primary press on cloth starts a `GrabDrag` and sends `Grab { piece: index of the piece in the snapshot, vertex, target }`; each pointer move sends the new target; release or Escape sends `None`. A press that misses cloth does nothing. No command runs and no undo step is recorded.

- [ ] **Step 1: Write the failing tests** in `view3d/tests/grab.rs` (the `Shell` fixture; Simulate on with a piece pinned at its two top corners so it hangs; waits bounded at 10 s):

```rust
#[test] fn grab_start_takes_the_nearest_vertex_of_the_hit_triangle() { /* unit test of GrabDrag::start */ }
#[test] fn the_grab_target_lies_in_the_plane_facing_the_camera() { /* unit test of GrabDrag::target */ }
#[test] fn dragging_cloth_pulls_the_grabbed_vertex_toward_the_pointer() { /* press on cloth, move 80 px right: within the bound the vertex's snapshot x grows by at least 20 mm */ }
#[test] fn a_grab_records_no_undo_step() { /* undo_len unchanged after press, drag, release */ }
#[test] fn the_gizmo_is_hidden_while_simulating() {}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::grab`: the tests fail to compile.
- [ ] **Step 3: Implement** `grab.rs` and its use in `view.rs`.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass) and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Grab running cloth with the 3D Transform tool

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: while simulating, dragging on cloth pulls it, with no undo step and no gizmo.

### Task 21: The pin tool

The owner asked for a pin tool in the 3D view's grid: clicking cloth adds a pin at the nearest mesh vertex of the hit triangle, held at that vertex's current 3D position; clicking an existing pin removes it; pins can be added and removed while Simulate is on. This task delivers the tool, its grid button and its menu entry.

**Files:**
- Create: `src/seamwright-ui/src/view3d/pins.rs`, `src/seamwright-ui/src/view3d/tests/pins.rs`
- Modify: `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod pins;`), `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`

**Interfaces:**
- Consumes: Task 18's `ClothLayer::hit` and `pick`; Task 15's `CMD_ADD_PIN` with params `piece`, `anchor`, `held`; `seamwright.delete` with its `objects` parameter; Task 17's `TOOLS_SIMULATION`.
- Produces:

```rust
pub(crate) const CMD_PIN_TOOL: &str = "view3d.pin_tool";   // a toggle, as CMD_TRANSFORM_TOOL
impl Icon { pub const THUMBTACK: Icon = Icon('\u{f08d}'); }
```

Rules: the pin tool and the Transform tool are exclusive (turning one on turns the other off). With the pin tool on, a primary click on a pin marker runs `seamwright.delete` with `objects` set to that pin; a click on cloth runs `sim.add_pin` with the piece, the 2D mesh vertex nearest the hit point among the hit triangle's three as `anchor`, and that vertex's drawn position as `held`. The button follows Simulate and Reset in the 3D grid; the menu entry is in `TOOLS_SIMULATION` ("Pin Tool"); no default shortcut.

- [ ] **Step 1: Write the failing tests** in `view3d/tests/pins.rs` (the `Shell` fixture, positional clicks):

```rust
#[test] fn clicking_cloth_with_the_pin_tool_adds_a_pin_at_the_nearest_vertex() { /* one sim.pin; anchor is a mesh vertex of the hit triangle; held equals its drawn position */ }
#[test] fn clicking_a_pin_with_the_pin_tool_removes_it() {}
#[test] fn a_pin_added_while_simulating_holds_its_vertex() { /* Simulate on; add a pin; within a 10 s bound the vertex's snapshot position equals held within 1e-9 mm */ }
#[test] fn the_pin_tool_and_the_transform_tool_are_exclusive() {}
#[test] fn delete_removes_a_selected_pin() { /* select by click with the Transform tool, press Delete: pin gone, one undo step */ }
```

  Add the exit row for `view3d.pin_tool` in `exit_cases/view3d.rs` (on: check state (Toggle, true), Transform tool off) and its placement test in `menu_tree.rs`.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests::pins`: the tests fail to compile.
- [ ] **Step 3: Implement** the tool, button, menu entry, icon and strings.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass, menu size included) and both clippy runs on the crate (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the 3D pin tool

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: pins are placed and removed by click, with and without Simulate on, and are undoable.

> **Execution order.** Tasks 25, 26 and 27 build the design's addendum (speed, simulation modes and particle distance per piece). They run after Task 21 and before Task 22, in the order 25, 26, 27. Tasks 22 and 23 also cover the modes and the per-piece particle distance: their added test lines name Tasks 26 and 27's items.

### Task 25: Normal-mode speed

The owner asked that Normal mode keep real time on the exit piece in a release build, reached by fewer Newton solves per step, an earlier stop for the conjugate-gradient refinement and a stronger preconditioner than block Jacobi, each measured against the 4.2 ms target and the drape tests; and that if the CPU solver cannot reach the target, the work stops and reports measurements so the owner can decide whether to build the GPU solver early. This task delivers solver settings, the stronger preconditioner, the Normal settings that meet the target, and a release-mode timing check.

Measured before this task (release build, the exit scene below, block Jacobi, 4 Newton iterations at most, CG tolerance 1e-4): 75 ms per step over steps 101 to 400, of which assembly 31 ms and CG 42 ms; 3.02 Newton iterations per step; 267 CG iterations per solve. The target is 4.2 ms per step (one step of 1/240 s is 4.17 ms of real time).

**Files:**
- Create: `src/seamwright-sim/src/settings.rs`, `src/seamwright-sim/src/settings/tests.rs`, `src/seamwright-sim/src/solver/tests/timing.rs`
- Modify: `src/seamwright-sim/src/solver/mod.rs` (the step reads its settings), `src/seamwright-sim/src/linear.rs` (the preconditioner), `src/seamwright-sim/src/linear/tests.rs`, `src/seamwright-sim/src/solver/tests/mod.rs` (`mod timing;` and the shared cube builder), `src/seamwright-sim/src/solver/tests/cube.rs` (uses the shared cube builder), `src/seamwright-sim/src/solver/tests/stepping.rs`, `src/seamwright-sim/src/lib.rs` (`mod settings;`, re-export `SolverSettings`)

**Interfaces:**
- Consumes: `Solver`, `SimScene`, `StepReport`, `TIME_STEP_S` in `src/seamwright-sim/src/solver/mod.rs`; `BlockMatrix` and `pcg` in `src/seamwright-sim/src/linear.rs`; the test builders `horizontal_square_over` and `steps_to_settle` in `src/seamwright-sim/src/solver/tests/mod.rs`.
- Produces:

```rust
// settings.rs, re-exported from the crate root
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverSettings {
    pub time_step_s: f64,             // seconds
    pub max_newton_iterations: usize,
    pub cg_tolerance: f64,            // stop when the free-row residual norm <= cg_tolerance x the free-row right-hand-side norm
    pub cg_max_iterations: usize,
}
impl SolverSettings {
    pub const NORMAL: SolverSettings;  // the first passing candidate of the table below
    pub const FITTING: SolverSettings = SolverSettings {
        time_step_s: 1.0 / 240.0, max_newton_iterations: 4, cg_tolerance: 1e-4, cg_max_iterations: 400,
    };
}
// solver/mod.rs
impl Solver {
    pub fn with_settings(scene: SimScene, settings: SolverSettings) -> Solver;
    pub fn settings(&self) -> SolverSettings;
}
// Solver::new(scene) is Solver::with_settings(scene, SolverSettings::NORMAL).
// linear.rs, crate-private
pub(crate) struct SymmetricGaussSeidel { /* inverse diagonal blocks and the stored blocks of each row */ }
impl SymmetricGaussSeidel {
    pub(crate) fn new(matrix: &BlockMatrix, fixed: &[bool]) -> SymmetricGaussSeidel;
    pub(crate) fn apply(&self, r: &[DVec3], z: &mut [DVec3]); // z = M^-1 r over the free rows; zero on fixed rows
}
// pcg keeps its signature and preconditions with SymmetricGaussSeidel.
// solver/tests/mod.rs (tests only)
pub(super) fn cube_on_the_ground() -> Solid; // side 200 mm, centred on the Y axis, y from 0 to 200 mm: the cube cube.rs builds today
```

Rules the code must keep:
- **Settings.** `SolverSettings` replaces the constants `MAX_NEWTON_ITERATIONS`, `CG_TOLERANCE` and `CG_MAX_ITERATIONS`, and the time step used inside `step`, `energy` and `assemble`. Every other constant (update tolerance 1e-5 m, Armijo 1e-4, 12 halvings, contact, damping, the settle rule) is unchanged. `TIME_STEP_S` stays public at 1/240 s, documented as the time step of the Normal and Fitting settings. `FITTING` holds the values every drape test was tuned with.
- **Preconditioner.** Block symmetric Gauss–Seidel on the 3 x 3 blocks of the free rows: M = (D + L) D⁻¹ (D + U), applied as a forward block sweep then a backward block sweep. Source: Saad 2003, "Iterative Methods for Sparse Linear Systems", 2nd edition, section 10.2 (SSOR preconditioning with ω = 1). Chosen because it is symmetric positive definite whenever the matrix is (so conjugate gradients stay valid), needs no setup beyond the diagonal-block inverses, cannot break down as an incomplete factorisation can, and is deterministic. Block Jacobi is removed; no switch between the two is kept.
- **What else may change.** Changes to how the Newton matrix is stored or allocated that change no computed value, such as sorting and deduplicating the vertex pairs once in `Solver::new` instead of in every assembly. Nothing else: the energies, the Newton matrix, contact, friction, the line search and the settle rule stay as they are, because the design names only the three levers above and asks for a stop, not a redesign, when they fall short.
- **Normal candidates**, tried in this order, each with the new preconditioner, a time step of 1/240 s and at most 400 CG iterations:

| Candidate | Most Newton iterations per step | CG tolerance |
|---|---|---|
| A | 2 | 1e-3 |
| B | 2 | 1e-2 |
| C | 1 | 1e-3 |
| D | 1 | 1e-2 |

  `NORMAL` is the first candidate for which the timing check passes and `cargo test -p seamwright-sim` passes in full. The order puts the more accurate settings first, so Normal gives up only as much accuracy as the target needs.
- **The timing check** steps the exit scene, `horizontal_square_over(vec![cube_on_the_ground()], 500.0, 300.0)` (a 500 mm square meshed at 20 mm, 787 vertices, 300 mm above the cube), with `Solver::new` 400 times on the machine that runs the lane, with no other lane building or testing. Pass: the mean wall time per step over steps 101 to 400 (the contact phase, the slowest part of the drape) is at most 4.2 ms.
- **Stop.** When no candidate passes, commit nothing, leave the work in the worktree, and report: one row per measured configuration (the baseline, after the storage changes, after the preconditioner with the Fitting values, and candidates A to D) with mean milliseconds per step over steps 101 to 400, Newton iterations per step, CG iterations per Newton iteration, assembly and CG milliseconds per step, and which drape tests passed. Measure the assembly and CG split with a scratch probe test and move it to the recycle bin with `trash` afterwards. The owner decides from this report whether the GPU solver is built early.

- [ ] **Step 1: Write the failing tests:**

```rust
// settings/tests.rs
#[test] fn fitting_keeps_the_values_the_drape_tests_were_tuned_with() {
    // assert_eq!(SolverSettings::FITTING, SolverSettings { time_step_s: 1.0 / 240.0, max_newton_iterations: 4, cg_tolerance: 1e-4, cg_max_iterations: 400 })
}
#[test] fn normal_does_no_more_work_per_step_than_fitting() {
    // NORMAL.time_step_s == TIME_STEP_S; NORMAL.max_newton_iterations <= FITTING.max_newton_iterations;
    // NORMAL.cg_tolerance >= FITTING.cg_tolerance; NORMAL.cg_max_iterations == 400
}
// solver/tests/stepping.rs
#[test] fn solver_new_uses_the_normal_settings() { /* Solver::new(scene).settings() == SolverSettings::NORMAL */ }
#[test] fn a_step_stays_within_its_newton_limit() { /* hanging sheet, 100 steps under NORMAL and under FITTING: every newton_iterations <= that setting's max_newton_iterations */ }
// linear/tests.rs
#[test] fn the_symmetric_gauss_seidel_preconditioner_is_symmetric() {
    // a 4-vertex matrix with every off-diagonal pair stored and dense SPD blocks, vertex 3 fixed:
    // for unit vectors e_i, e_j over the free rows, |<e_i, M^-1 e_j> - <e_j, M^-1 e_i>| <= 1e-12 x the largest |<e_i, M^-1 e_j>|
}
#[test] fn the_preconditioner_is_zero_on_fixed_rows() {}
// solver/tests/timing.rs
#[test]
#[ignore = "release-build timing check: cargo test --release -p seamwright-sim -- --ignored normal_mode_keeps_real_time"]
fn normal_mode_keeps_real_time_on_the_exit_square() {
    // assert!(!cfg!(debug_assertions)): the check measures release code only.
    // The exit scene with Solver::new, 400 steps, each of steps 101..=400 timed with Instant.
    // Prints the vertex count, the mean ms per step over steps 101..=400 and over 1..=400,
    // the mean Newton iterations per step and the mean CG iterations per Newton iteration.
    // Pass: the mean over steps 101..=400 is at most 4.2 ms.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-sim settings:: solver::tests::stepping linear::` (three filters): the tests fail to compile.
- [ ] **Step 3: Add the settings** with `NORMAL` equal to `FITTING` for now and block Jacobi still in place. Run `cargo test --release -p seamwright-sim -- --ignored normal_mode_keeps_real_time`: it fails and prints the baseline (expected near 75 ms per step). Record it.
- [ ] **Step 4: Make the storage changes** that change no value (if any apply), then **the preconditioner**. After each, run `cargo test -p seamwright-sim` (all pass) and the timing check, and record the numbers.
- [ ] **Step 5: Try candidates A to D in order.** For each, set `NORMAL` to it, run the timing check, and when it passes run `cargo test -p seamwright-sim`. Keep the first candidate for which both pass. When none does, follow the Stop rule above.
- [ ] **Step 6: Run** `cargo test -p seamwright-sim` three times in a row (all pass each time), `cargo test -p seamwright-sim --doc`, the timing check (passes; put its printed numbers and the table of Steps 3 to 5 in the task report), and both clippy runs on the crate (no warnings).
- [ ] **Step 7: Commit.** `pnpm gate:commit` (exit 0), then:

```
Bring the cloth solver's Normal settings to real time

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: `SolverSettings::NORMAL` is one of candidates A to D, the release timing check reports at most 4.2 ms per step on the exit scene, and every existing solver test passes under it; or the lane has stopped with the measurement table.

### Task 26: Particle distance per piece

The owner asked that pieces can set their own simulation particle distance: every piece has a particle distance in millimetres in the property panel under a Simulation heading, saved with the piece, default 20 mm, range 5 to 50 mm; a stored piece without the value reads the default; changing it is a 2D edit to that piece's cloth, so the stored cloth is dropped, the piece re-meshes, and pins keep their anchors. This task delivers the parameter and makes every meshing site read the piece's own value.

**Files:**
- Modify: `src/seamwright-doc/src/pattern/kinds.rs` (the parameter, its group and the constants), `src/seamwright-doc/src/pattern/kinds/tests.rs`, `src/seamwright-doc/src/pattern/views.rs` (`PieceView::particle_distance_mm`), `src/seamwright-doc/src/pattern/views/tests.rs`, `src/seamwright-doc/src/pattern/mod.rs` (re-exports), `src/seamwright-doc/src/native/tests/defaults.rs`
- Modify: `src/seamwright-sim/src/mesh/mod.rs` (remove `PARTICLE_DISTANCE_MM`), `src/seamwright-sim/src/mesh/tests.rs`, `src/seamwright-sim/src/cloth.rs`, `src/seamwright-sim/src/cloth/tests.rs`, `src/seamwright-sim/src/rule.rs`, `src/seamwright-sim/src/rule/tests.rs`, `src/seamwright-sim/src/control.rs`, `src/seamwright-sim/src/control/tests.rs`
- Modify: `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/properties/tests.rs`, and `src/seamwright-ui/src/view3d/cloth.rs` only if it calls `FlatMeshes::mesh`

**Interfaces:**
- Consumes: the `pattern.piece` kind schema and `PieceView` (`src/seamwright-doc/src/pattern/kinds.rs`, `views.rs`); the schema-default read of stored objects and history (`with_schema_defaults` in `src/seamwright-doc/src/native/history_json.rs`); `piece_rings`, `mesh_rings`, `FlatMeshes`, `piece_cloths`, `keep_cloth_in_step`, `SimControl::sync` in `src/seamwright-sim/src/`; `seamwright.set_param`.
- Produces:

```rust
// seamwright_doc::pattern (defined in kinds.rs, re-exported from pattern/mod.rs)
pub const GROUP_SIMULATION: &str = "pattern.simulation";
pub const DEFAULT_PARTICLE_DISTANCE_MM: f64 = 20.0;
pub const MIN_PARTICLE_DISTANCE_MM: f64 = 5.0;
pub const MAX_PARTICLE_DISTANCE_MM: f64 = 50.0;
pub struct PieceView { /* existing fields */ pub particle_distance_mm: f64 }
// seamwright_sim
impl FlatMeshes {
    pub fn mesh(&mut self, piece: &PieceGeom, particle_mm: f64) -> Result<Arc<PieceMesh>, MeshError>; // re-meshes when the rings or the distance changed
}
pub(crate) fn particle_distance_of(document: &Document, piece: ObjectId) -> Option<f64>; // rule.rs, beside placement_of
// Removed: seamwright_sim::mesh::PARTICLE_DISTANCE_MM. Tests use DEFAULT_PARTICLE_DISTANCE_MM.
```

Rules the code must keep:
- **Schema.** `pattern.piece` gains `particle_distance`: label "Particle distance", `ParamType::Number { unit: Unit::Millimetre, min: MIN_PARTICLE_DISTANCE_MM, max: MAX_PARTICLE_DISTANCE_MM }`, default `DEFAULT_PARTICLE_DISTANCE_MM`, in the group `GROUP_SIMULATION` labelled "Simulation", placed after the 3D placement group and before the lock group. The pattern section stays at version 1: a stored piece or history entry without the value reads the default through the existing schema-default read. A typed value outside 5 to 50 mm is refused by the schema check of `seamwright.set_param` and records no undo step.
- **Every meshing site reads the piece's own value**: `piece_cloths` for flat meshes, the rule's ring comparison (each document at its own value for the piece), and `SimControl`'s run record and shape comparison.
- **The rule.** Before the ring comparison, a piece whose particle distance differs between the document before and after the edit loses its `sim.cloth`; its pins keep their anchors and held positions. The ring test alone cannot catch this, because two distances can sample a boundary into the same points (a 500 mm edge gives 25 parts at both 20 mm and 20.5 mm) while the interior refinement differs.
- **Runs.** A run records each piece's particle distance beside its rings; in `sync` a changed distance counts as a 2D edit (Simulate turns off, or a new run starts on the new mesh with the resume preference).
- **Strings.** `en.json` gains `param.kind.pattern.piece.particle_distance` "Particle distance" and `property.pattern.simulation` "Simulation".
- No exit-case row: the field writes through `seamwright.set_param`, which already has its row; the property-panel tests below and Task 22's re-mesh test drive it through the window.

- [ ] **Step 1: Write the failing tests:**

```rust
// seamwright-doc: pattern/kinds/tests.rs
#[test] fn piece_schema_has_the_simulation_group_with_the_particle_distance() {
    /* the group GROUP_SIMULATION, label "Simulation", holds ["particle_distance"] and follows GROUP_PLACEMENT;
       the type is Number in millimetres from 5.0 to 50.0; the default is Value::mm(20.0) */
}
// pattern/views/tests.rs
#[test] fn a_piece_view_reads_its_particle_distance() { /* set to 35 mm: particle_distance_mm == 35.0 */ }
// native/tests/defaults.rs
#[test] fn a_piece_and_its_history_stored_without_the_particle_distance_read_20_mm() {
    /* as a_history_stored_without_the_placement_is_kept_and_reads_the_defaults does: remove the key from the stored
       piece and from its history entries; open: PieceView reads 20.0; undo_len equals the stored history's length */
}
// seamwright-sim: cloth/tests.rs
#[test] fn flat_meshes_follow_each_pieces_particle_distance() {
    /* two 200 mm squares at 20 and 40 mm: the 40 mm mesh has fewer than half the vertices of the 20 mm mesh;
       the same piece meshed again at a new distance gives a new Arc (not Arc::ptr_eq) */
}
// rule/tests.rs
#[test] fn changing_the_particle_distance_makes_the_piece_flat_and_keeps_its_pins() {
    /* stored cloth and a pin; seamwright.set_param particle_distance 30 mm: no sim.cloth of the piece; the pin's anchor and held unchanged;
       one undo step; undo brings the cloth back (compare with the document before) */
}
#[test] fn a_distance_change_that_keeps_the_boundary_samples_still_drops_the_cloth() { /* 500 mm square with stored cloth, 20 -> 20.5 mm: no sim.cloth */ }
// control/tests.rs
#[test] fn changing_the_particle_distance_while_running_turns_simulate_off() { /* set_param 40 mm; sync(.., false): Simulate off; the piece is flat */ }
#[test] fn changing_the_particle_distance_with_the_preference_restarts_on_the_new_mesh() {
    /* sync(.., true): is_running; the snapshot's vertex count equals mesh_rings at 40 mm */
}
// seamwright-ui: properties/tests.rs
#[test] fn a_piece_shows_its_particle_distance_under_the_simulation_heading() { /* the heading "Simulation", under it the field "Particle distance" showing 20 */ }
#[test] fn typing_a_particle_distance_sets_it_as_one_step() { /* type 35: the stored value is Value::mm(35.0); undo_len + 1 */ }
#[test] fn a_particle_distance_outside_5_to_50_mm_is_refused() { /* type 60, then 4: the value stays 20 mm; undo_len unchanged */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc pattern:: native::`, `cargo test -p seamwright-sim cloth:: rule:: control::` and `cargo test -p seamwright-ui properties::`: the new tests fail (compile errors count).
- [ ] **Step 3: Implement** the parameter, the constants, the view field, the meshing sites, the rule, the run record and the strings. Update every caller that `cargo build --all-targets` reports.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-sim` three times in a row, `cargo test -p seamwright-ui` (all pass, the strings tests included), doc tests of the three crates, and both clippy runs on the three crates (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Give each piece its own particle distance

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: each piece carries a particle distance from 5 to 50 mm (20 mm by default and for older files), shown under Simulation in the property panel; changing it drops the piece's drape and re-meshes it, with or without Simulate on.

### Task 27: Simulation modes on one Simulate tool

The owner asked for one Simulate tool in the 3D view: a click turns simulation on or off; pressing and holding opens a small pop-up listing Normal (the default and fastest), Fitting (more accurate stretch, more solver passes per step, slower) and Animation (the most stable, smaller time steps, slowest); the button's icon shows the chosen mode; the mode is a preference remembered across sessions and not saved in the project file; no CPU or GPU choice until a GPU solver exists. The owner's rule for the 3D view also holds: commands that only affect the 3D view are 3D view tools, not menu entries. This task delivers the modes in the solver, the worker and the run control, the three mode commands, the hold pop-up on the Simulate button, the icons and the preference.

**Files:**
- Modify: `src/seamwright-sim/src/settings.rs` (`ANIMATION`, `SimMode`), `src/seamwright-sim/src/settings/tests.rs`, `src/seamwright-sim/src/solver/mod.rs` (settle window by time, `set_settings`), `src/seamwright-sim/src/solver/tests/stepping.rs`, `src/seamwright-sim/src/solver/tests/cube.rs`, `src/seamwright-sim/src/worker.rs`, `src/seamwright-sim/src/worker/tests.rs`, `src/seamwright-sim/src/control.rs`, `src/seamwright-sim/src/control/tests.rs`, `src/seamwright-sim/src/sim_mod/mod.rs`, `src/seamwright-sim/src/sim_mod/tests.rs`, `src/seamwright-sim/src/lib.rs`
- Modify: `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/button_row.rs`, `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod sim_modes;`), `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/prefs/json.rs`, `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit.rs`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/app/tests/exit_cases/sim.rs`
- Create: `src/seamwright-ui/src/view3d/tests/sim_modes.rs`

**Interfaces:**
- Consumes: Task 25's `SolverSettings` (`NORMAL`, `FITTING`), `Solver::with_settings`, `Solver::settings`; Task 26's run record in `control.rs`; `Worker`, `SimControl`, `SimMod`, `CMD_SIMULATE`; the Simulate grid button (`registrar.panel_toolbar_item(&panel, CMD_SIMULATE, Icon::PLAY)` in `View3dUiMod::register_ui`); `UiRegistrar::toolbar_dropdown` and `command_entry` (the dropdown entries' drawing, reused for the pop-up); `CheckKind::Choice`; `ShellApp::answer_preferences`'s save of the preferences file; `Case::grid_only` in the exit cases.
- Produces:

```rust
// seamwright_sim, settings.rs
impl SolverSettings {
    pub const ANIMATION: SolverSettings = SolverSettings {
        time_step_s: 1.0 / 480.0, max_newton_iterations: 4, cg_tolerance: 1e-4, cg_max_iterations: 400,
    };
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimMode { #[default] Normal, Fitting, Animation }
impl SimMode {
    pub const ALL: [SimMode; 3] = [SimMode::Normal, SimMode::Fitting, SimMode::Animation];
    pub fn settings(self) -> SolverSettings; // NORMAL, FITTING, ANIMATION
}
// solver/mod.rs
impl Solver { pub fn set_settings(&mut self, settings: SolverSettings); } // from the next step
// worker.rs (start gains its settings)
impl Worker {
    pub fn start(scene: SimScene, settings: SolverSettings) -> Worker;
    pub fn set_settings(&self, settings: SolverSettings);
}
// sim_mod/mod.rs, re-exported
pub const CMD_MODE_NORMAL: &str = "sim.mode_normal";
pub const CMD_MODE_FITTING: &str = "sim.mode_fitting";
pub const CMD_MODE_ANIMATION: &str = "sim.mode_animation";
// control.rs
impl SimControl {
    pub fn mode(&self) -> SimMode;
    pub fn set_mode(&self, mode: SimMode);
}
// seamwright_ui
impl UiRegistrar<'_> {
    pub fn toolbar_hold_choices(&mut self, command: &CommandId, choices: &[(CommandId, Icon)]) -> Result<(), UiRegistryError>;
}
impl UiRegistry { pub fn toolbar_hold_choices(&self, command: &CommandId) -> &[(CommandId, Icon)]; }
impl Icon { pub const SHIRT: Icon = Icon('\u{f553}'); pub const PERSON_WALKING: Icon = Icon('\u{f554}'); }
pub struct Preferences { /* existing fields */ pub simulation_mode: SimMode }
// button_row.rs, crate-private
pub(crate) const HOLD_SECONDS: f64 = 0.5;
pub(crate) fn checked_icon(session: &Session, choices: &[(CommandId, Icon)]) -> Option<Icon>; // the icon of the first choice whose check state is (Choice, true)
// exit_cases/mod.rs, tests only
impl Case { pub(super) fn grid_hold(self, button: &str) -> Case; } // reached by holding the grid button of `button` and clicking the entry
```

The modes map to these solver settings:

| Mode | Time step | Most Newton iterations per step | CG tolerance | Most CG iterations |
|---|---|---|---|---|
| Normal | `SolverSettings::NORMAL`: 1/240 s | as Task 25 chose: 2 or 1 | as Task 25 chose: 1e-3 or 1e-2 | 400 |
| Fitting | 1/240 s | 4 | 1e-4 | 400 |
| Animation | 1/480 s | 4 | 1e-4 | 400 |

Fitting keeps the values every drape test was tuned with, which converge the stretch further than Normal. Animation halves Fitting's time step, which makes each step more stable and the run about twice as slow.

Rules the code must keep:
- **Settle window by time.** The solver is settled when the kinetic energy per kilogram has stayed below `SETTLE_J_PER_KG` over the last 0.25 s of simulated time: ceil(0.25 s / time step − 1e-9) steps (60 at 1/240 s, 120 at 1/480 s). `set_settings` keeps the count of calm steps and the velocities.
- **Worker.** `Worker::start` builds `Solver::with_settings`. `set_settings` passes through the worker's input lock like the grab and applies before the next step; it does not wake a settled run. Pacing is unchanged: it already compares the solver's simulated time with the wall clock.
- **Run control.** `SimControl` holds the mode (Normal on creation). Every worker it starts (Simulate on, and restarts in `sync`) starts with `mode.settings()`. `set_mode` also calls `set_settings` on every running worker, so a mode picked during a run applies from its next step. The mode is never written to a document.
- **Mode commands.** `SimMod` registers the three commands with labels "Normal", "Fitting" and "Animation", each `CheckKind::Choice` checked when `control.mode()` is its mode, always enabled, running `set_mode`. They edit no document and record no undo step. No default shortcut and no menu entry: they only affect the 3D view, so they are reached from the Simulate tool's pop-up (and the command palette, which lists every command that is not internal).
- **Hold choices in the registry.** `toolbar_hold_choices` refuses a command without a toolbar button (`NoToolbarButton`), an unregistered choice (`UnknownCommand`), and a button that already has a dropdown or hold choices (`DuplicatePlacement`). Its doc comment has an example, as `toolbar_dropdown`'s has.
- **The button.** A button with hold choices takes one grid cell (no caret cell) and shows `checked_icon`, or its registered icon when no choice is checked. A primary press released before `HOLD_SECONDS` on the button runs the button's command. A press held for `HOLD_SECONDS` opens a pop-up beside the button listing the choices in registration order as menu entries drawn by `command_entry` (so the chosen mode carries the choice mark); the release of that press runs nothing. A click on an entry runs its command and closes the pop-up; Escape or a click outside closes it. The pop-up's accessible name is `Text::ToolbarChoices` with the button's name. A disabled button opens nothing, as every disabled button. 0.5 s is the usual press-and-hold threshold of desktop toolkits; the click threshold of egui stays as it is.
- **The Simulate button** gets `toolbar_hold_choices(CMD_SIMULATE, [(CMD_MODE_NORMAL, Icon::PLAY), (CMD_MODE_FITTING, Icon::SHIRT), (CMD_MODE_ANIMATION, Icon::PERSON_WALKING)])` in `View3dUiMod::register_ui`; `Icon::ALL` gains the two new icons (Font Awesome Free, solid).
- **Preference.** `Preferences::simulation_mode` is stored under the key `simulation_mode` as `"normal"`, `"fitting"` or `"animation"`; a file without the key reads Normal; any other value is refused naming the field, as the other fields are. `ShellApp` calls `sim.set_mode(preferences.simulation_mode)` when it starts; after each frame's commands and bus messages have run, when `sim.mode()` differs from the preference it sets the preference and saves the preferences file the way `answer_preferences` does.
- **Strings.** `en.json` gains `command.sim.mode_normal` "Normal", `command.sim.mode_fitting` "Fitting", `command.sim.mode_animation` "Animation".
- **Exit rows.** One row per mode command in `exit_cases/sim.rs`, `.grid_hold(CMD_SIMULATE)`, setup: the square over the cube with `sim().set_mode` to a mode other than the row's; check: the command's check state is `(CheckKind::Choice, true)`, `sim().mode()` is the row's mode, and `undo_len` is unchanged. `exit.rs` reaches a `grid_hold` row by pressing the button, waiting `HOLD_SECONDS` plus 0.1 s, releasing, and clicking the entry.

- [ ] **Step 1: Write the failing tests:**

```rust
// seamwright-sim: settings/tests.rs
#[test] fn each_mode_maps_to_its_settings() { /* Normal -> NORMAL, Fitting -> FITTING, Animation -> ANIMATION; SimMode::default() == Normal */ }
#[test] fn animation_halves_the_time_step_of_fitting() { /* ANIMATION equals FITTING with time_step_s / 2 */ }
// solver/tests/stepping.rs
#[test] fn the_settle_window_is_a_quarter_second_at_either_time_step() { /* every vertex pinned: under FITTING settled after 60 steps and not after 59; under ANIMATION after 120 and not 119 */ }
#[test] fn set_settings_changes_the_time_step_from_the_next_step() { /* one step under NORMAL, set ANIMATION, one step: time_s within 1e-12 of 1/240 + 1/480 */ }
// solver/tests/cube.rs
#[test] fn the_fitting_and_animation_modes_drape_the_square_over_the_cube() {
    /* the scene of square_drapes_over_a_cube_and_settles under FITTING (at most 2400 steps) and ANIMATION (at most 4800 steps, the same 10 s):
       each settles and meets the same depth and top-face checks as that test */
}
// worker/tests.rs
#[test] fn a_worker_steps_at_its_settings_time_step() { /* ANIMATION: once steps >= 10, time_s within 1e-9 of steps / 480 */ }
#[test] fn set_settings_reaches_a_running_worker() { /* start NORMAL; set ANIMATION; later snapshots advance time_s by 1/480 per step */ }
// control/tests.rs
#[test] fn a_run_starts_in_the_chosen_mode() { /* set_mode(Animation); Simulate on: time_s within 1e-9 of steps / 480 */ }
#[test] fn changing_the_mode_while_running_keeps_the_run_and_its_new_time_step_applies() { /* Simulate stays on; is_running; steps after the change advance by 1/240 under Fitting */ }
#[test] fn a_restart_after_an_edit_keeps_the_mode() { /* Animation; move the cube with scene.transform; sync: the new run steps at 1/480 s */ }
// sim_mod/tests.rs
#[test] fn the_mode_commands_are_choices_with_normal_checked_first() { /* check states: (Choice, true) for sim.mode_normal, (Choice, false) for the other two; after sim.mode_fitting runs, only it is checked */ }
#[test] fn picking_a_mode_records_no_undo_step_and_leaves_the_document_unmodified() {}
// seamwright-ui: ui_registry/tests.rs
#[test] fn hold_choices_need_a_button_registered_choices_and_no_dropdown() { /* NoToolbarButton, UnknownCommand, DuplicatePlacement after toolbar_dropdown and after a second toolbar_hold_choices */ }
// prefs/tests.rs
#[test] fn simulation_mode_defaults_to_normal_and_round_trips() { /* missing key -> Normal; each mode written and read back; "fast" refused naming simulation_mode */ }
// view3d/tests/sim_modes.rs (the Shell fixture; real pointer presses and releases on the Simulate grid button; the square over the cube)
#[test] fn a_click_on_simulate_toggles_it() { /* press and release at once: Simulate on; again: off */ }
#[test] fn holding_simulate_opens_the_three_modes_without_toggling() {
    /* press, run frames until 0.6 s of input time has passed: the pop-up lists Normal, Fitting, Animation in that order, Normal marked;
       release: the pop-up stays open and Simulate's check state is unchanged */
}
#[test] fn picking_a_mode_changes_the_button_icon() { /* Fitting: checked_icon == Some(Icon::SHIRT); Animation: Some(Icon::PERSON_WALKING); Normal: Some(Icon::PLAY) */ }
#[test] fn escape_closes_the_mode_pop_up() {}
#[test] fn the_chosen_mode_is_saved_and_read_by_the_next_window() { /* pick Fitting: the preferences file holds "simulation_mode": "fitting"; a new ShellApp over the same folders has sim().mode() == SimMode::Fitting */ }
```

  Add the three exit rows and `Case::grid_hold` as the Rules say.
- [ ] **Step 2: Run** `cargo test -p seamwright-sim` and `cargo test -p seamwright-ui`: the new tests fail (compile errors count).
- [ ] **Step 3: Implement** the settings, the solver's settle window and `set_settings`, the worker, the control's mode, the commands, the registry method, the button, the icons, the preference, the strings and the exit rows.
- [ ] **Step 4: Run** `cargo test -p seamwright-sim` three times in a row and `cargo test -p seamwright-ui` three times in a row (all pass each time, the menu size, exit and strings tests included), `cargo test -p seamwright`, doc tests of both crates, both clippy runs on both crates (no warnings), and `pnpm lint:crate-deps` (exit 0).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add Normal, Fitting and Animation modes to the Simulate tool

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a click on Simulate toggles it, a press and hold opens Normal, Fitting and Animation, the button shows the chosen mode's icon, the mode drives the solver settings of every run including one already going, and it is remembered across sessions without touching the project file.

### Task 22: Interface tests of the playback

The owner approved a playback of how Simulate, edits, undo, save and Reset behave in the window. Engine tests cover each rule headless; this task drives the real application through egui_kittest to show each step of the playback works through the window.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/drape.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod drape;`)

**Interfaces:**
- Consumes: the `Shell` fixture (`run_command`, `app()`, positional clicks and drags, key events, `FakeDialogs`); `ShellApp::sim`; every earlier task's behaviour. No production code changes: a test that fails shows a fault in an earlier task; report it and stop the lane.
- Produces: tests only.

- [ ] **Step 1: Write the tests** (a 500 mm square piece and a cube; every wait polls with a 10 s bound; buttons and fields are reached by their positions as the existing tests do):

```rust
#[test] fn clicking_simulate_makes_the_cloth_fall() { /* grid button: the check state turns on; within the bound the drawn cloth's lowest y drops by at least 20 mm */ }
#[test] fn clicking_simulate_again_records_one_undo_step() {}
#[test] fn typing_a_3d_position_in_the_property_panel_moves_the_piece() { /* type "0; 400; 0"-style value as the 3D point field accepts: the drawn cloth moves */ }
#[test] fn moving_a_piece_in_the_2d_view_while_simulating_keeps_it_running_and_still() { /* drag the piece's transform frame: Simulate stays on; the drawn cloth does not jump (largest vertex move between the frames before and after the drag below 5 mm) */ }
#[test] fn editing_a_corner_while_simulating_turns_simulate_off() {}
#[test] fn the_resume_preference_turns_simulate_back_on_after_a_2d_edit() {}
#[test] fn undo_while_simulating_returns_the_cloth_and_turns_simulate_off() { /* Ctrl+Z: Simulate off, cloth flat; Ctrl+Y: drape back */ }
#[test] fn redo_is_disabled_while_simulating() { /* the Redo toolbar button is disabled */ }
#[test] fn saving_while_simulating_saves_the_drape_and_keeps_running() { /* save through FakeDialogs; open the file in a new window: the drape is there; the first window still simulates */ }
#[test] fn closing_a_document_while_simulating_asks_to_save_the_drape() { /* a saved document; Simulate on; close: the unsaved-changes dialog shows */ }
#[test] fn reset_while_simulating_puts_the_piece_flat_and_keeps_running() {}
#[test] fn the_interface_keeps_drawing_frames_while_simulating() { /* 30 frames while running: each frame returns within 500 ms */ }
```

  Add these tests for the simulation modes and the per-piece particle distance (they use Task 26's "Particle distance" field and Task 27's `HOLD_SECONDS`, `checked_icon`, `SimMode`, `Icon::SHIRT` and `Icon::PERSON_WALKING`):

```rust
#[test] fn holding_simulate_and_picking_animation_runs_at_half_the_time_step() { /* hold the Simulate grid button for HOLD_SECONDS + 0.1 s and click "Animation": checked_icon is Some(Icon::PERSON_WALKING); click Simulate: within the bound a snapshot with steps >= 48 has time_s within 1e-9 of steps x TIME_STEP_S / 2 */ }
#[test] fn picking_fitting_while_simulating_keeps_the_run_on() { /* Simulate on; hold and click "Fitting": Simulate stays on; undo_len unchanged */ }
#[test] fn the_chosen_mode_survives_a_new_window() { /* pick Fitting; a new window over the same preferences folder: sim().mode() == SimMode::Fitting and checked_icon is Some(Icon::SHIRT) */ }
#[test] fn typing_a_particle_distance_re_meshes_the_piece() { /* type 40 in "Particle distance" under "Simulation": the piece's flat mesh (piece_cloths) has fewer than half its vertices at 20 mm; one undo step */ }
#[test] fn typing_a_particle_distance_while_simulating_turns_simulate_off() { /* Simulate on; type 30: Simulate off; the piece is flat at its placement */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui app::tests::drape` three times in a row: all pass each time.
- [ ] **Step 3: Run** `cargo test -p seamwright-ui` and both clippy runs on the crate (no warnings).
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Test the simulation playback through the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: each step of the approved playback passes through the real window.

### Task 23: The exit check through the window

The owner asked that the exit, a square piece of about 500 mm placed above a 200 mm cube drapes over it and settles, be checked headless (Task 12) and through the window. This task delivers the window check.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/drape_exit.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod drape_exit;`)

**Interfaces:**
- Consumes: the `Shell` fixture, `ShellApp::sim`, `Snapshot`, `Solid::signed_distance`, `ClothView`. No production code changes.
- Produces: one test.

- [ ] **Step 1: Write the test:**

```rust
#[test]
fn a_square_piece_drapes_over_a_cube_and_settles_through_the_window() {
    // Through the window: create the default cube from the menu; create a 500 mm square piece;
    // type its 3D rotation (-90°, 0, 0) and a 3D position that puts its centre at (0, 300, 0) in the property panel;
    // click Simulate in the 3D grid; poll the snapshot (wall bound 120 s) until settled; click Simulate again.
    // Pass: the snapshot's time_s at settling is at most 10 s; one undo step was recorded;
    // every stored cloth position has signed distance to the cube >= -0.5 mm;
    // every position with |x| <= 80 mm and |z| <= 80 mm has y within 1.5 mm of 202 mm;
    // the 3D view's pixel above the cube's top centre (Top camera) is cloth colour.
}
```

  Add to the test above: every snapshot it reads has `time_s` within 1e-9 of `steps` x `TIME_STEP_S` (the default Normal mode), and the piece's particle distance reads 20 mm. Add a second test:

```rust
#[test]
fn a_square_piece_at_30_mm_drapes_over_a_cube_in_fitting_mode_through_the_window() {
    // As the test above, and before clicking Simulate: type 30 in the piece's "Particle distance" field under "Simulation",
    // and pick Fitting from the Simulate tool's pop-up (hold the button HOLD_SECONDS + 0.1 s, click "Fitting").
    // Pass: the pass criteria of the test above, and the stored cloth's vertex count equals that of mesh_rings
    // of the piece's rings at 30 mm.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui drape_exit` three times: passes each time. A failure is a fault in an earlier task: report the measured values and stop the lane.
- [ ] **Step 3: Run** `cargo test --all` (all pass) and both clippy runs on `seamwright-ui` (no warnings).
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Check the cube drape through the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the exit scene settles over the cube through the real window with the stated criteria.

### Task 24: Skills, tracking documents and the push gate

The project's rules require that a finished plan updates every skill whose seams changed and every tracking document, and passes the push tier. This task delivers those updates; it changes no code.

**Files:**
- Create: `.claude/skills/seamwright-codebase-sim/SKILL.md` (and reference files beside it only if the measured size requires them)
- Modify: `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map: `seamwright-sim` row owned by `seamwright-codebase-sim`, no longer a skeleton; the new invariants), `.claude/skills/seamwright-codebase-core/skill-map.json` (`src/seamwright-sim/` → `seamwright-codebase-sim`), `.claude/skills/seamwright-codebase-cmd/SKILL.md` (after-edit rules, pending edits, the redo rule, save and close writing the pending edit), `.claude/skills/seamwright-codebase-doc/SKILL.md` (`Transaction::before` and `touched`, `Editor::open_gesture`, the `cloth` module, the load check and `LoadWarning::ClothDiscarded`), `.claude/skills/seamwright-codebase-pattern/SKILL.md` (piece placement, the rule that keeps pieces still in 3D under rigid 2D motion), `.claude/skills/seamwright-codebase-scene/SKILL.md` (pieces in `scene.transform` and the gizmo, cloth and pin drawing and picking, grab and pin tools), `.claude/skills/seamwright-codebase-geom/SKILL.md` (signed distances), `.claude/skills/seamwright-codebase-render/SKILL.md` (`SceneCloth`, `ScenePin`, `pick_cloth`, `drag_placements`), `.claude/skills/seamwright-codebase-ui/SKILL.md` (`SimControl` in the shell, `sync` per frame, the preference, the menu section)
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md` (only for a deferral), `docs/OPEN_BUGS.md` and `docs/POST_WORK_FINDINGS.md` (only for what the run found)

**Interfaces:**
- Consumes: every earlier task's merged code.
- Produces: documentation only.

- [ ] **Step 1: Create the sim skill** by the procedure in `seamwright-codebase-core` ("creating a domain skill"): its seams (`mesh_piece`, the energies, `Solver`, `Worker`, `SimControl`, `SimMod` and the after-edit rule), its invariants (the flat pattern is the rest state; SI inside, millimetres at the boundary; deterministic stepping; one pending edit per running document), its gotchas (the pending edit writes under the open gesture to keep a drag one step; `sync` reads an undo by the undo depth; the dev profile optimises this crate), and where its tests and fixtures are. Describe only what the merged code does (`.claude/doc-truthfulness-rules.md`).
- [ ] **Step 2: Update** each skill listed above. Measure every changed `SKILL.md` with `(Get-Item <path>).Length` in PowerShell: each is below 20,000 characters; move detail into a reference file when one is not.
- [ ] **Step 3: Update the tracking documents.** In `docs/PLAN.md` remove the part 3.4 items that are built and keep the part 3.6 item "Keep the 3D mesh in step with 2D edits, carrying the draped shape onto the rebuilt mesh." In `docs/HISTORY.md` append a dated section for part 3.4 (what was built, the spade dependency, the measured exit values from Tasks 12 and 23). Log any deferral in `docs/TODO.md`. Keep each document's purpose statement unchanged. Also in `docs/PLAN.md`, remove "particle distance per piece" from Milestone 8's mesh-controls line, so it reads "- Add mesh controls: triangle or quad mesh, local subdivision, quality presets."
- [ ] **Step 4: Run** `pnpm gate:commit` (exit 0) and commit:

```
Record the cloth simulation in the skills and tracking documents

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

- [ ] **Step 5: Run** `pnpm gate:push`: exit 0 with every push-tier gate passing. Do not push; the main session pushes when the milestone completes.

Done looks like: a sim skill exists and is mapped, every changed skill is current and under the size limit, the tracking documents are current, and `pnpm gate:push` passes.

## Self-review

- **Spec coverage.** Goal 1 (meshing, stored mesh, load check): Tasks 5, 7. Goal 2 (placement, both faces, picking): Tasks 6, 8, 18. Goal 3 (default placement): Task 6. Goal 4 (gizmo on pieces, scale skipped, drape carried): Tasks 4, 6, 15, 19. Goal 5 (typed fields): Task 6, tested through the window in Task 22. Goal 6 (solver): Tasks 1, 9, 10, 11. Goal 7 (Simulate): Tasks 3, 16, 17. Goal 8 (2D edits, compensation, how edits meet a run, undo and redo, the preference): Tasks 3, 15, 16, 17, 22. Goal 9 (grab): Task 20. Goal 10 (pins): Tasks 7, 13, 15, 21. Goal 11 (Reset): Tasks 15, 16. Goal 12 (solver checks): Tasks 9, 10, 11, 12. Goal 13 (exit): Tasks 12, 23. The run notes (worker, pace, settling, save while on, documents not shown, menus and no shortcuts): Tasks 14, 16, 17, 21. The spade row and consent: Task 5. Skills and tracking: Task 24.
- **Placeholder scan.** No step leaves a value open; every threshold, constant and name is stated.
- **Addendum coverage.** Speed: Task 25 (the plan stop hands the GPU question to the owner). Simulate modes (one tool, click toggles, hold pop-up, icon shows the mode, preference not saved in the project, no CPU or GPU choice): Task 27. Particle distance per piece (field, heading, default, range, old files, 2D-edit rule, pins keep anchors): Task 26. Through the window: Tasks 22 and 23.
- **Type consistency.** `Placement`, `ClothView`, `PinView`, `PieceMesh`, `SimScene`, `SimPiece`, `Grab`, `Snapshot`, `Worker`, `SimControl`, `SimMod`, `SceneCloth`, `ScenePin`, `ClothHit`, `ClothLayer` and `GrabDrag` are each defined once, in the task that produces them, and consumed under the same names and signatures.
