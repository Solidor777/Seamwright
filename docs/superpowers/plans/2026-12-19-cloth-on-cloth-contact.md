# Cloth-on-Cloth Contact Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development, with the dispatching-sdd-agents skill, to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text and the Global Constraints section, because an implementer sees only its own task.

Execution method: one at a time

**Goal:** Cloth stops passing through cloth on the CPU solver, inside one piece and between pieces, in every mode, by a cubic barrier with swept checks ported from ppf-contact-solver.

**Architecture:** A new private module `cloth_contact` in `seamwright-sim` finds the near pairs of cloth elements in each Newton iteration with a uniform grid. Each pair gets the reference's cubic barrier, whose stiffness is worked out again in each iteration. Before each move is applied, the reference's additive swept check gives the largest fraction of the move that keeps every pair farther apart than half the collision thickness. The solver keeps its fixed step, its energy line search and its settle test. The line search starts from the fraction the swept check allows. When a solver is built, it scans the cloth once and leaves spots that start crossed or too close out of contact for that run.

**Tech Stack:** Rust, glam (64-bit `DVec3` and `DMat3`), rayon (used as today), `seamwright_prof` scope timers. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-19-cloth-on-cloth-contact-design.md`. The owner's words are in `temp/gpu-solver/users-words.md`. Research notes (git-ignored, read-only): `temp/gpu-solver/our-solver-integration.md` and `temp/gpu-solver/ppf-paper-branch-method.md` (with `.part2.md` and `.part3.md`). Reference code (git-ignored): `reference-samples/ppf-contact-solver-paper/src/cpp/`, from `https://github.com/st-tech/ppf-contact-solver`, branch `sigasia-2024`, commit `5708074184c1e3cd206b08982ada63311f32b6c4`, Apache-2.0.

## Plan decisions

The design leaves these to the builder. Each is decided here only because a task cannot be written without it.

1. **Module layout.** Everything new sits in `src/seamwright-sim/src/cloth_contact/`. Own code: `mod.rs`, `grid.rs`, `search.rs`. Translated code, one reference file per Rust file: `distance.rs` (from `contact/distance.hpp`), `proximity.rs` (from `contact/contact.cu`), `cubic.rs` (from `barrier/cubic.hpp`), `barrier.rs` (from `barrier/barrier.cu`), `accd.rs` (from `contact/accd.hpp`), and `friction.rs` (from `energy/model/friction.hpp`) only if the friction test needs it. Reason: the design's rule that ported and own code sit in separate files, each file with one header.
2. **Distances from the fabric.** T is `Fabric::thickness_m` (2 mm). The barrier's offset is C = T / 2 (1 mm) and its width is T − C (1 mm), so a pair feels the barrier between C and T. Reason: the reference's barrier acts from the offset to the offset plus its width.
3. **Search structure.** A uniform grid of axis-aligned boxes. The cell side is the largest extent of any finite box, so each box touches at most 8 cells. Entries are sorted by cell key, then element index. A query bigger than the grid scans every entry. The grid is built again in each Newton iteration from that iteration's positions, on one thread. Reason: deterministic by construction, simple, and bounded memory. Putting the search in tasks waits for a profile that shows a gain.
4. **Pair blocks in the matrix.** A pair's off-diagonal blocks go into a list kept beside the fixed pattern (`BlockMatrix::add_pair_block`). The matrix product adds them after the pattern blocks, in the order they were added. Their diagonal blocks go into the diagonal. The preconditioner reads the diagonal and the pattern only. Reason: the pattern and the kept block slots stay valid, the preconditioner stays symmetric positive definite (a pair's diagonal part is positive semi-definite), and the reference also preconditions contact by diagonal blocks only (block Jacobi).
5. **"The cloth's own stiffness" in the pair stiffness** means the membrane, hinge and cloth-pin blocks. In an iteration that has pairs, they are gathered into a second matrix over the same pattern, from the stored membrane terms, the hinge Hessians and each cloth pin's Newton blocks. Point pins, the grab, inertia and contact with the primitives stay out. Reason: the reference reads its elastic and stitch blocks, taken before contact is added; its inertia and fixed targets sit in a separate diagonal. The copy costs nothing in an iteration with no pair.
6. **Friction is worked out in each Newton iteration.** The normal force is the pair's barrier force at that iteration's positions, and the slip is measured from the pair's place at the start of the step. Both are held through the iteration's line search, using the existing `Friction` energy of `contact.rs`. The reference's form is the fallback if the friction test fails. Reason: the energy test needs an energy, and holding friction from the start of the step would need the pair stiffness at the start positions, which means a second elastic assembly.
7. **The floor F is 1e-8 m** (1e-5 mm, ten times the design's smallest allowed value). The swept check applies it by using C + F as its offset. Reason: no change to the ported swept check, and room for the rounding of nearly parallel edges.
8. **The swept check also runs on the move from the start positions to the prediction, before the first Newton iteration.** Reason: today's Newton iterate starts at the prediction x + h v, not at the start positions, so without this check the first iterate could cross. When that check allows the whole move, the iterate is the prediction itself, as today.
9. **Iteration limits.** Fitting and Animation run up to `CONTACT_MAX_NEWTON_ITERATIONS` = 40 iterations while the current iteration has a pair. 40 is the limit of the cloth-to-cloth pin rule, which the design names as the model. Normal keeps 4 until the Task 6 reading says otherwise. A step uses the largest limit that applies to it.
10. **Marked spots (start links)** are kept as a sorted list of vertex pairs. A candidate pair is left out when any vertex of one element is linked with any vertex of the other. Reason: the reference main branch's start-link rule, taken as an idea, with no code ported.
11. **The crossing test** is our own segment-against-triangle test (Möller and Trumbore 1997), not a port. Reason: small, and it is the one test the start scan and every scene test share.
12. **The window test checks that the upper cloth stays above the lower one**, which lies flat on the floor, instead of calling the crossing test. Reason: the crossing test is crate-private, and making it public would change the public interface of the crate.
13. **Readings are taken with a test file that is never committed.** The test records a profile session to a file under `debug/dumps/`, and the file is recycled after. This is the way the threading work took its solver measurements without the window. It is a profile, not a timing loop.
14. **Test-only counters on `Solver`** (pairs found, Newton iterations with no safe move, iterations the swept check cut, marked pairs) sit behind `#[cfg(test)]`. Reason: the project's rule for code used in one build only.
15. **"A scene with no cloth near cloth gives the positions it gives today"** compares a hanging sheet with positions recorded from today's code before any solver change, within 1e-6 mm. This test passes before and after the change by design. It guards; it cannot fail without the change.
16. **Pattern distance check.** The distance in the flat pattern is worked out when a candidate is tested, from the rest positions with the translated distance functions. No table is stored.
17. **The reference's swept checks for elements that share a vertex are not ported.** Elements that share a vertex touch in the pattern, so the design's pattern rule leaves them out of contact already.
18. **Between Task 2A and Task 4, the new contact code is built in test builds only.** `lib.rs` declares `#[cfg(test)] mod cloth_contact;`, and the solver's `contact` field, its set-up in `Solver::with_settings` and the search block in `Solver::step` sit behind `#[cfg(test)]`. Task 4 removes these `#[cfg(test)]` marks, because from then on the forces use the pairs. Reason: the design's order (search first, then a reading, then forces) leaves no product code that uses the search before Task 4, and the project's rule for code used in one build only is to scope it to that build. No unused item is allowed at any commit.
19. **The reference's point-edge swept check is not ported.** The reference's search calls only the point-triangle and edge-edge checks; a point near an edge is near the triangles that hold the edge. Porting it would add an unused function.
20. **Scene sizes and settle limits** are given in each test step. Square pieces are meshed at 20 mm unless a step says otherwise.

## Model/Effort directives

Execution method: one at a time
Plan writer: dispatched sdd-plan-writer-opus
Dispatcher: mainline (the session that wrote the design runs the loop)

| Task | Agent | Escalation | Review |
|---|---|---|---|
| 1 Baseline profile | `sdd-implementer` (numbers, no verdict, no commit) | `sdd-implementer-highthink` | none; numbers go to the session |
| 2A Distances, grid, pair rules | `seamwright-coder` | `seamwright-coder-opus` | `seamwright-spec-reviewer` + `seamwright-code-reviewer` |
| 2B Pair search in the step | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 3 Tests near cloth | `sdd-implementer` (reading), then the session decides | `sdd-implementer-highthink` | none |
| 4 Pair forces | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 5 Swept check and step | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 6 Scenes I | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 7 Scenes II | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 8 Friction | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 9 Start scan | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 10 Resume | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 11 Profile with contact | `sdd-implementer` (numbers, no verdict, no commit) | `sdd-implementer-highthink` | none; stop for the owner |
| 12 Window test | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair |
| 13 Documents and skill | `seamwright-coder` | `seamwright-coder-opus` | spec + code reviewer pair; the spec reviewer confirms the skill diff |
| 14 Push checks and final review | the session runs the checks; fixes go to `seamwright-coder`; `sdd-final-reviewer` reviews the whole branch | `seamwright-coder-opus` | `sdd-final-reviewer` |

- No model or effort is passed on any dispatch. Each agent's file fixes them.
- Work happens on the existing local branch `cloth-contact`. Each logical unit is committed when `pnpm gate:commit` passes. Nothing is pushed, and no pull request is opened.
- Every review packet names the task text and `temp/gpu-solver/users-words.md`.

## Buddy-check directives

- Plan buddy check: declined
- Flagged tasks: none — declined
- Unflagged tasks showing risk signals: ask

## Stops

The session halts and asks the owner at each of these. Where a stop is reached, it finishes any work that does not depend on the answer, and it holds none of the shared locks.

- **S1.** A gate (`lint:identity`, `lint:comments`, `lint:license-headers` or `lint:settings-privacy`) flags a line of an upstream header in a translated file. No agent edits a check or an allowlist. Settled for the contact address: the owner ruled that the identity check is not changed, so each translated file keeps the reviewer's name in the review line, leaves the address out and says so. Any other flagged header line still stops the task.
- **S2.** Normal does not settle in the contact scenes of Task 6, even with its limit raised to 40 (the answer may be the reference's fractional clock, which changes the worker and the modes).
- **S3.** The Task 11 readings show one fast pair holding back the whole cloth often enough to show (the swept check scales the whole move).
- **S4.** The Task 11 profile numbers go to the owner before part 1 is called finished.
- **S5.** Any task would add a dependency, add a crate, or change a public item of `seamwright-sim` (anything `src/seamwright-sim/src/lib.rs` exports with `pub use` or `pub mod`, and the public fields and methods of those items).
- **S6.** The end of Task 14: the push-tier checks pass, the final review is in, and nothing is pushed.

The session shows these without halting: the Task 3 keep, change or cut list, and the Task 5 first end-to-end run.

## Global Constraints

Every task's requirements include this section.

- **Skills first.** Before reading code, load `seamwright-codebase-core` and then `seamwright-codebase-sim` with the Skill tool. Also load `seamwright-codebase-prof` for a task that adds a scope timer or takes a profile, and `seamwright-codebase-ui` for the window test. They hold the crate seams, the invariants and the gate pitfalls.
- **Cargo through the limiter.** Run every cargo build, test, clippy and doc command as `node scripts/limited-cargo.mjs cargo <args>` from the repository root `C:/Dev/Seamwright`, because it limits compile jobs and test threads so the machine stays usable. Crate tests: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`. Commit checks: `pnpm gate:commit` (the commit hook runs it too). Push checks: `pnpm gate:push`. Never bypass a hook (`--no-verify`): an agent that cannot pass a gate stops and reports.
- **Shell.** In a Bash command, do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc. A hook blocks them, and on this machine they fail without an error. Use the Grep, Read and Edit tools, or `rg`. Write a commit message with `git commit -m "<subject>" -m "<body>" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- **Test layout.** Test bodies live in sibling files: `#[cfg(test)] mod tests;` in the production file, with the body in `<stem>/tests.rs` (for `cloth_contact/mod.rs` the body is `cloth_contact/tests.rs`), and solver scenes in `src/seamwright-sim/src/solver/tests/<subject>.rs` declared in `solver/tests/mod.rs`. The `pnpm lint:inline-tests` gate fails on an inline test body. One test per situation. A test whose real-time limit of 10 seconds or less can fail it has a name that starts with `timed_`. A wait that only sets up another check gets a 60-second limit and no prefix. Each test's first comment states its pass criteria.
- **Documentation on every item.** Every item, public or private, has a doc comment (the push tier runs clippy with `-D missing-docs -D clippy::missing-docs-in-private-items`). Every documented public function has a usage example (`pnpm docs:check-rust-examples`, which rustdoc runs on public items only). This plan adds no public item, so its new `pub(crate)` and private items need a doc comment and no example.
- **Comments.** Every physical value states its unit. A comment says what the code does or why, in the present tense. An algorithm cites its paper with its year, by symbol, never by file name or line: Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on Graphics 43, 6) for the barrier and its stiffness, as the reference code implements it; Li et al. 2020, "Incremental Potential Contact", for capping a Newton move by a swept check; Möller and Trumbore 1997, "Fast, Minimum Storage Ray-Triangle Intersection", for the crossing test.
- **Banned text** in code, comments, string literals, identifiers and test names: dates, work-item names or numbers (milestone, task, phase, part, step of a plan), references to repository documents (plans, specs, design documents, skills), history ("previously", "was", "used to"), and names of proprietary software. `pnpm lint:comments` checks this.
- **Licence headers.** Line 1 of every file written here is `// SPDX-License-Identifier: GPL-3.0-only`. A file translated from the reference continues, from line 2, with the reference file's own four header lines as the reference file has them, except that the contact address in the review line is left out and the line says so (the identity check allows no address in a committed file, and the check is not changed), then one line saying it is a translation that changes the original, then the module doc. For `distance.rs`:

  ```text
  // SPDX-License-Identifier: GPL-3.0-only
  // File: distance.hpp
  // Code: Claude Code and Codex
  // Review: Ryoichi Ando (the original's contact address is left out here)
  // License: Apache v2.0
  // Translated to Rust from src/cpp/contact/distance.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
  //! (module doc)
  ```

  Copy the file, code and licence lines from the reference file being translated, not from this example, and write the review line as the example has it. In the same commit, the translated file gets a row in `docs/PROVENANCE.md` in the form of the rows already there: `| src/seamwright-sim/src/cloth_contact/distance.rs | ppf-contact-solver, branch sigasia-2024, commit 5708074184c1e3cd206b08982ada63311f32b6c4, file src/cpp/contact/distance.hpp, translated to Rust | Apache-2.0 |`. It also gets its name added to the README "Attribution" line, which Task 2A creates: `Cloth contact: src/seamwright-sim/src/cloth_contact/distance.rs, proximity.rs (and later files) are Rust translations of files of ppf-contact-solver by Ryoichi Ando (https://github.com/st-tech/ppf-contact-solver, branch sigasia-2024, commit 5708074184c1e3cd206b08982ada63311f32b6c4), Apache-2.0, changed from the original.` Ported and own code never share a file. If a gate flags an upstream header line, stop (stop S1). Do not edit any allowlist.
- **No suppression, no dead code.** No `#[allow(...)]`, `#[expect(...)]`, module- or crate-level lint change, throwaway binding or fake call site. Code that only tests use sits behind `#[cfg(test)]`. No public item named like a test helper (`test_*`, `*_for_test`). Until Task 4 the contact module is built in test builds only (plan decision 18).
- **No new dependency, crate or public item** of `seamwright-sim` without the owner's consent (stop S5). New items are `pub(crate)` or private.
- **Solver invariants.** 64-bit numbers. SI units inside the solver (metres, kilograms, seconds, newtons, joules), millimetres at its boundary. No vertex is fixed. The flat pattern is the rest shape. Nothing in a step is random. Every sum runs on one thread in a fixed order. A loop in tasks writes only its own slot per item. A step gives bit-equal positions in any thread pool. The pair search, the swept check and the start scan run on the simulation thread in a fixed order.
- **No panic on scene data** anywhere in the contact code. Compare floating-point numbers with `total_cmp`, never with `partial_cmp().unwrap()`. Turn a cell coordinate into an integer with a saturating `as i64`. Where the reference asserts (a gap not above the offset, a non-positive time of impact), skip the pair or return the safe value instead. Use no `unwrap`, `expect` or indexing that scene data can break.
- **Scope timers.** New solver work gets a scope, written `seamwright_prof::scope!(SIM, "name")` (the group `SIM` is `crate::prof::SIM`). Code inside a task of a parallel loop opens no scope. `src/seamwright-sim/src/solver/tests/profile.rs` is kept current with every scope a step opens. A timing question is answered by a profile build (Cargo feature `profile`), never by a timing loop.
- **End-to-end tests** do the steps they test with simulated clicks and drags through the control layer. Only their set-up may call commands.
- **Files.** Temporary files go under `temp/` in the repository, in a folder of their own, and are recycled with `trash` when done. Never use `rm`, `del` or `Remove-Item`. Debug output goes under `debug/dumps/` and is never committed. No file passes 5,000 lines.
- **Identity.** Nothing committed carries a real name of the repository's author, a personal email, a machine name or an absolute local path. Commit messages end with a `Co-Authored-By:` line that names the model making the commit at `noreply@anthropic.com` (the session's own commits: `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`) and carry no session link.
- **Cross-platform.** Build paths with `std::path` (`Path::new(env!("CARGO_MANIFEST_DIR")).join(..)`). No drive letters, no OS-specific directories.
- **Existing tests that bring cloth near cloth.** The session gives each implementer the Task 3 list (test path, keep, change or cut, and the reason). A listed test marked "change" or "cut" is handled as the list says in the first task whose test run it fails. A test marked "keep" keeps passing unchanged. If a test that is not on the list fails, stop and report it; do not edit it.
- **Documentation claims** follow `.claude/doc-truthfulness-rules.md`. Read it before writing any documentation sentence or doc comment that states a measured or tested fact.
- Before the last commit of a task that changes Rust code, `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -- -D warnings` reports nothing. Reason: an unused item fails the push-tier check, and the task that made it is the cheapest place to catch it.

## Review Focus

These five inputs follow from the design but no design test covers them. Each has a test in the task named.

1. **Two layers over a solid.** The solid's penalty pushes the lower layer out against the upper layer's barrier. Expected: the drape settles with no crossing and no Newton iteration left without a safe move. Test `two_layers_dropped_on_a_cube_settle_without_crossing`, Task 7.
2. **A mode change while cloth lies on cloth.** The iteration limit changes mid-run. Expected: no crossing, and the run goes on. Test `changing_the_mode_while_cloth_lies_on_cloth_keeps_it_apart`, Task 7.
3. **A grab target far outside the scene** (a pointer dragged off into the distance). The swept boxes become huge. Expected: no panic, finite positions, and steps that end. Test `a_grab_far_outside_the_scene_keeps_positions_finite`, Task 7. It passes without the change too; it guards the new grid's fallback path.
4. **A slot narrower than T in one piece.** Expected: the two sides never form a pair, as the design says. Test `elements_of_one_piece_closer_than_the_thickness_in_the_pattern_are_excluded`, Task 2A.
5. **Simulate off and on, and a restart after an edit,** with cloth lying on cloth. The solver is rebuilt from the stored drape without the file. Expected: no marked pair. Test `a_drape_written_by_a_run_starts_the_next_run_with_no_marked_pair`, Task 10.

## File map

| File | Role | Tasks |
|---|---|---|
| `src/seamwright-sim/src/cloth_contact/mod.rs` (new, own) | module doc, constants, `ClothContact` (elements, neighbours, rest positions, piece of each vertex, start links), `ContactPair`, `ActivePair` | 2A, 2B, 4, 5, 8, 9 |
| `cloth_contact/grid.rs` (new, own) | `Aabb`, `BoxGrid` | 2A |
| `cloth_contact/search.rs` (new, own) | `find_pairs`, `sweep_fraction`, `scan_start`, the crossing test | 2B, 5, 9 |
| `cloth_contact/distance.rs` (new, translated) | closest-point coefficients | 2A |
| `cloth_contact/proximity.rs` (new, translated) | which kind of pair a candidate is, its weights and multiplicity | 2B |
| `cloth_contact/cubic.rs`, `cloth_contact/barrier.rs` (new, translated) | the cubic barrier, the pair stiffness, the gap gradient and Hessian | 4 |
| `cloth_contact/accd.rs` (new, translated) | the additive swept check of one pair | 5 |
| `cloth_contact/friction.rs` (new, translated, only if needed) | the reference's friction | 8 |
| `src/seamwright-sim/src/linear.rs` | `BlockPattern::find`, `BlockMatrix::block`, `BlockMatrix::add_pair_block` | 4 |
| `src/seamwright-sim/src/contact.rs` | `Friction::new` | 8 |
| `src/seamwright-sim/src/solver/tests/elements.rs`, `parallel.rs` | callers of `assemble` (Task 4); the pools test (Task 7) | 4, 7 |
| `src/seamwright-sim/src/solver/mod.rs` | the solver's `contact` field, the hooks in `step`, `assemble`, `energy`, `line_search`, the test counters | 2B, 4, 5, 6, 8, 9 |
| `solver/tests/unchanged.rs`, `layers.rs`, `cloth_friction.rs`, `bad_start.rs` (new); `mod.rs`, `profile.rs`, `pull.rs` | scene tests and helpers | 2A to 9 |
| `src/seamwright-sim/src/control/tests.rs` | the resume test | 10 |
| `src/seamwright-ui/src/app/tests/drape.rs` | the window test | 12 |
| `README.md`, `docs/PROVENANCE.md` | credit for each translated file | 2A, 2B, 4, 5, 8 |
| `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `.claude/skills/seamwright-codebase-sim/SKILL.md`, `.claude/skills/seamwright-codebase-sim/references/cloth-contact.md` (new) | tracking documents and the simulation skill | 13 |

---

### Task 1: Baseline profile of today's step (reading)

The owner asked for cloth-on-cloth contact on the CPU solver. The design asks for a profile of today's step before anything changes, so the cost of contact can be measured against it. This task delivers that profile as numbers with no verdict. It commits nothing.

**Agent:** `sdd-implementer`.

**Files:**
- Create, not committed: `src/seamwright-sim/src/solver/tests/readings.rs`
- Modify for the length of the task only: `src/seamwright-sim/src/solver/tests/mod.rs` (one line, `mod readings;`)
- Output, git-ignored: `debug/dumps/profile-baseline-s-normal.txt`, `-s-fitting`, `-l-normal`, `-l-fitting` (same folder, same pattern)

**Interfaces:**
- Consumes (existing, in `solver/tests/mod.rs`): `horizontal_square_with(settings: SolverSettings, solids: Vec<Solid>, side_mm: f64, height_mm: f64) -> (PieceMesh, Solver)` and `cube_on_the_ground() -> Solid`. From `seamwright_prof`: `start(SessionConfig) -> Session`, `SessionConfig { groups, output, span_budget }`, `frame!()`, `Session::finish()`.
- Produces: the numbers in Step 5, for the session. Tasks 11 and 13 read them.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core`, `seamwright-codebase-sim`, `seamwright-codebase-prof`.

- [ ] **Step 2: Write `readings.rs` with one test, `readings_baseline`**

The test runs four runs in turn: sides 445 mm (tag `s`) and 1420 mm (tag `l`), each in `SolverSettings::NORMAL` (tag `normal`) and `SolverSettings::FITTING` (tag `fitting`). The scene is `horizontal_square_with(settings, vec![cube_on_the_ground()], side, 300.0)`. For each run:

```rust
assert_eq!(mesh.vertices.len(), if side == 445.0 { 637 } else { 6115 });
let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("debug").join("dumps");
std::fs::create_dir_all(&dir).unwrap();
let session = seamwright_prof::start(seamwright_prof::SessionConfig {
    groups: Some(vec!["sim".to_owned()]),
    output: Some(dir.join(format!("profile-baseline-{tag}-{mode}.txt"))),
    ..seamwright_prof::SessionConfig::default()
});
for _ in 0..400 {
    seamwright_prof::frame!();
    solver.step();
}
session.finish();
```

If a vertex count is not 637 or 6115, stop and report the counts. The scenes then differ from the design's, and the session decides.

- [ ] **Step 3: Note the machine's load**, then run. Record the logical processor count and the processor time other programs use just before the run (on Windows, `Get-Counter '\Processor(_Total)\% Processor Time'` in PowerShell), and the clock time from `date`. Take profiles on an otherwise idle machine.

Run: `node scripts/limited-cargo.mjs cargo test --release --all --features seamwright/profile readings_baseline -- --nocapture --test-threads=1`
Expected: `test result: ok. 1 passed`, and the four profile files exist.

- [ ] **Step 4: Recycle the test file**

Run `trash src/seamwright-sim/src/solver/tests/readings.rs` and remove the `mod readings;` line. Expected: `git status --porcelain` prints nothing. Keep the four profile files.

- [ ] **Step 5: Report the numbers**

For each file (the summary section and the frames section; the prof skill says how to read them), report a table with one column per run:
- vertices;
- the sum of `solver.step` over frames 1 to 30 and over frames 1 to 400, ms;
- the mean ms and the call count of `solver.step`, `predict`, `newton`, `contact.search`, `assemble`, each `assemble.*` scope, `linear.solve`, `linear.multiply`, `linear.precondition`, `line_search`, `energy`, `update`, `finish_step`;
- Newton iterations per step, as calls(`newton`) / 400;
- conjugate gradient iterations per solve, as calls(`linear.multiply`) / calls(`linear.solve`) − 1.

Add the processor count, the other programs' load and the clock time. Give no verdict.

**After the task, the session** keeps the numbers in its working record `temp/gpu-solver/readings.md` (git-ignored), for Task 11's comparison and for Task 13's history entry.

---

### Task 2A: Distances, the search grid and the pair rules

The owner asked for cloth-on-cloth contact on the CPU solver. This task delivers the first half of the pair search: the guard test that pins today's results, the translated distance functions, the search grid, and the rules for which element pairs may never touch. The design wants the search to exist before any force; Task 2B finishes it.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Create (own code): `src/seamwright-sim/src/cloth_contact/mod.rs`, `cloth_contact/tests.rs`, `cloth_contact/grid.rs`, `cloth_contact/grid/tests.rs`, `src/seamwright-sim/src/solver/tests/unchanged.rs`
- Create (translated): `cloth_contact/distance.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/contact/distance.hpp` (whole file), with tests in `cloth_contact/distance/tests.rs` (own code)
- Modify: `src/seamwright-sim/src/lib.rs` (add `#[cfg(test)] mod cloth_contact;`, private; Task 4 removes the `#[cfg(test)]`), `src/seamwright-sim/src/cloth_contact/LICENSE-APACHE-2.0.txt` (new: a copy of the reference repository's `LICENSE` file), `src/seamwright-sim/src/solver/tests/mod.rs` (`mod unchanged;`), `README.md` (the "Attribution" section), `docs/PROVENANCE.md`
- Reference reading: `distance.hpp` (whole, about 9,000 characters). Background: `temp/gpu-solver/ppf-paper-branch-method.md`, section 2.

**Interfaces:**
- Consumes (existing): in `solver/tests/mod.rs`, `rectangle(width_mm, height_mm, particle_mm) -> PieceMesh` and `piece(mesh, place, pinned) -> SimPiece`.
- Produces (later tasks rely on these exact names):
  - In `cloth_contact/mod.rs`:
    - `pub(crate) struct ContactPair { pub(crate) vertices: [u32; 4], pub(crate) count: usize, pub(crate) weights: [f64; 4], pub(crate) multiplicity: f64 }`. `count` is 2, 3 or 4 (the leading entries used). The gap vector is e = Σ `weights[k]` · x[`vertices[k]`], with the reference's signs: point-face (1, −c0, −c1, −c2), point-edge (1, −c0, −c1), point-point (1, −1), edge-edge (c0, c1, −c2, −c3). `multiplicity` is the reference's `count` argument. The reference's `include_friction` flag joins the struct in Task 8, its first reader.
    - `impl ContactPair { pub(crate) fn gap(&self, x: &[DVec3]) -> DVec3 }`, in metres.
    - `pub(crate) struct ClothContact` with private fields `reach_m: f64` (T), `closest_m: f64` (C), `triangles: Vec<[u32; 3]>`, `edges: Vec<[u32; 2]>`, `vertex_edges: Vec<Vec<u32>>`, `vertex_triangles: Vec<Vec<u32>>`, `edge_triangles: Vec<Vec<u32>>` (each list ascending), `rest: Vec<DVec3>` (rest position of each vertex in metres, pattern x and y, z = 0), `piece_of: Vec<u32>`.
    - `impl ClothContact { pub(crate) fn new(triangles: Vec<[u32; 3]>, edges: Vec<[u32; 2]>, rest: Vec<DVec3>, piece_of: Vec<u32>, thickness_m: f64) -> ClothContact; pub(crate) fn reach_m(&self) -> f64; pub(crate) fn closest_m(&self) -> f64; pub(crate) fn barrier_width_m(&self) -> f64; pub(crate) fn excluded(&self, a: &[u32], b: &[u32]) -> bool }`. `closest_m` = `thickness_m` / 2 and `barrier_width_m` = `reach_m` − `closest_m`. `excluded` takes two elements as their vertex lists (1, 2 or 3 vertices each). It is true when they share a vertex, or when every vertex of both is in one piece and their distance in the pattern (from `rest`, with the unclassified distance functions of `distance.rs` for vertex-triangle, vertex-edge, vertex-vertex and edge-edge) is below `reach_m`.
  - In `cloth_contact/grid.rs`: `pub(crate) struct Aabb { pub(crate) min: DVec3, pub(crate) max: DVec3 }` with `pub(crate) fn around(points: &[DVec3], margin_m: f64) -> Aabb`, `pub(crate) fn overlaps(&self, other: &Aabb) -> bool` (closed intervals on all three axes), `pub(crate) fn is_finite(&self) -> bool`; and `pub(crate) struct BoxGrid` with `pub(crate) fn new(boxes: &[Aabb]) -> BoxGrid` and `pub(crate) fn overlapping(&self, query: &Aabb, boxes: &[Aabb], out: &mut Vec<u32>)`. `overlapping` clears `out` and fills it with the ascending indices of the finite boxes that overlap `query`.
  - In `cloth_contact/distance.rs` (translated, all `pub(crate)`, 64-bit, glam types): `point_edge_distance_coeff(p, e0, e1) -> DVec2`, `point_triangle_distance_coeff(p, t0, t1, t2) -> DVec3`, `edge_edge_distance_coeff(ea0, ea1, eb0, eb1) -> DVec4`, and the three `_unclassified` forms with the same arguments and return types. The private `solve(a: DMat2, b: DVec2) -> (DVec2, f64)` returns the unscaled solution and the determinant, as the reference's `solve` does.
  - No code outside the module and its tests calls these yet, so the module is declared `#[cfg(test)] mod cloth_contact;` and is absent from a build without tests (plan decision 18).

- [ ] **Step 1: Write the guard test first, before any solver change**

In `solver/tests/unchanged.rs`, write the test `a_scene_with_no_cloth_near_cloth_steps_as_before`. The scene is `rectangle(300.0, 200.0, 20.0)` placed `|p| dvec3(p.x, p.y + 400.0, 0.0)`, with every vertex where `p.y > 199.0` pinned (`piece` gives default-strength pins). It runs in `SolverSettings::NORMAL` and in `SolverSettings::FITTING`, with no solids and `COTTON`, for 240 steps. Record the positions of the vertices nearest the pattern points (0, 0), (300, 0), (150, 0) and (150, 100) in each mode. To get the values, run the test once on the unchanged tree with a temporary print, copy the printed `DVec3` values (Rust's shortest round-trip form) into the test as literals, and remove the print.

```rust
for (got, want) in positions.iter().zip(RECORDED_NORMAL) {
    assert!((*got - want).abs().max_element() <= 1e-6, "{got} against {want}");
}
```

Its first comment says: "Pass: each listed vertex lies within 1e-6 mm of its listed position on every axis after 240 steps. The sheet hangs flat from its whole top edge, so no cloth comes within the collision thickness of other cloth and cloth contact adds nothing. The tolerance allows for a different maths library on another system." This test passes now and must still pass at the end; it is a guard and cannot fail without the change.

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim a_scene_with_no_cloth_near_cloth_steps_as_before`
Expected: PASS.

- [ ] **Step 2: Commit the guard**

`git add src/seamwright-sim/src/solver/tests/unchanged.rs src/seamwright-sim/src/solver/tests/mod.rs`, then `git commit -m "Pin the positions of a hanging sheet that no cloth comes near" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

- [ ] **Step 3: Write the distance tests**

In `cloth_contact/distance/tests.rs`:
- `unclassified_point_triangle_coefficients_give_the_nearest_sampled_point`: for at least 20 fixed configurations (points above, beside and beyond the corners of a triangle of side 10 mm, in metres), the distance from the coefficients is at most the smallest distance over a barycentric grid of 200 divisions plus 1e-12 m, and at least that smallest distance minus side / 200.
- `unclassified_edge_edge_coefficients_give_the_nearest_sampled_points`: the same for edge pairs, crossing, skew and parallel ones among them.
- `unclassified_point_edge_coefficients_clamp_to_the_ends`: a point beyond an end gets the coefficients (1, 0) or (0, 1).
- `classified_point_triangle_coefficients_of_a_point_over_the_interior_lie_inside`: the point (0.25, 0.25, 1) over the triangle (0,0,0), (1,0,0), (0,1,0) gives (0.5, 0.25, 0.25) to 1e-12.
- `a_degenerate_triangle_falls_back_to_its_longest_edge`: three collinear corners give coefficients with a zero for the corner off the longest edge.

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::distance`
Expected: FAIL to compile (the module does not exist yet).

- [ ] **Step 4: Translate `distance.hpp` to `cloth_contact/distance.rs`** with the header of the Global Constraints, and declare it in `cloth_contact/mod.rs`. Translate every function of the file, with types `T` and `Y` both `f64`. Run the Step 3 command. Expected: PASS.

- [ ] **Step 5: Write the grid tests**

In `cloth_contact/grid/tests.rs`:
- `the_grid_returns_exactly_the_boxes_that_overlap`: 300 boxes from a fixed formula (sizes from 1 mm to 60 mm, spread over 1 m), and 50 query boxes. Each result equals the ascending list a loop over every box gives.
- `a_query_larger_than_the_grid_scans_every_entry`: a query 1000 times the largest box gives the same list as that loop.
- `boxes_with_non_finite_corners_are_never_returned`: a box with a NaN or infinite corner is in no result, and building the grid does not panic.

- [ ] **Step 6: Write `grid.rs`** to the interface above. The cell side is the largest extent of any finite box on any axis, and 1.0 m when there is none or it is zero. The key of a cell is the floor of a coordinate over the cell side, as `i64`. Entries are `([i64; 3], u32)` for each cell a finite box touches, sorted. A query collects the entries of each cell it touches by binary search, sorts them, removes repeats and keeps the boxes that overlap. When the query touches more cells than there are entries, it tests every finite box instead. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::grid`. Expected: PASS.

- [ ] **Step 7: Write the exclusion tests**

In `cloth_contact/tests.rs`:
- `elements_that_share_a_vertex_are_excluded`: a vertex and a triangle that holds it, and two edges with one shared end: `excluded` is true.
- `elements_of_one_piece_closer_than_the_thickness_in_the_pattern_are_excluded`: one piece with a slot, where two vertices on opposite sides are 1.5 mm apart in the pattern and share no element. The vertex-vertex pair is excluded (thickness 2 mm).
- `elements_of_one_piece_farther_than_the_thickness_in_the_pattern_are_not_excluded`: the same piece with the two vertices 2.5 mm apart. The vertex-vertex pair is not excluded.
- `the_gap_of_a_pair_is_the_weighted_sum_of_its_vertices`: a `ContactPair` of `count` 4 with weights (1, −0.5, −0.25, −0.25) over four fixed points gives `gap` equal to that sum within 1e-15 m, and the entries past `count` of a `count` 2 pair are not read.
- `the_neighbour_lists_hold_each_element_once_in_ascending_order`: for a 3 by 3 vertex square of 8 triangles, each of `vertex_edges`, `vertex_triangles` and `edge_triangles` is ascending and holds exactly the stored `edges` and `triangles` that contain the vertex or the edge.
- `elements_of_two_pieces_are_never_excluded_by_the_pattern`: two pieces whose rest positions are equal: a vertex of one and a triangle of the other are not excluded.
- `closest_is_half_the_thickness_and_the_barrier_fills_the_rest`: `ClothContact::new(.., 0.002)` gives `reach_m` 0.002, `closest_m` 0.001, `barrier_width_m` 0.001.

- [ ] **Step 8: Write `ClothContact` in `cloth_contact/mod.rs`** to the interface above: the module doc (what the module does, units, the reference it follows), the neighbour lists built from `triangles` and `edges` in index order, and `excluded`. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::tests`. Expected: PASS.

- [ ] **Step 9: Credit the translated file.** Add the row for `distance.rs` to `docs/PROVENANCE.md`, and add the "Cloth contact" line, as the Global Constraints give it, to the README "Attribution" section, naming `distance.rs`. Copy the file `reference-samples/ppf-contact-solver-paper/LICENSE` unchanged to `src/seamwright-sim/src/cloth_contact/LICENSE-APACHE-2.0.txt` and give it the provenance row `| src/seamwright-sim/src/cloth_contact/LICENSE-APACHE-2.0.txt | ppf-contact-solver, file LICENSE | licence text |`, as the font assets have theirs. Reason: Apache-2.0 section 4(a) asks that whoever receives the translated files also receives a copy of the licence.

- [ ] **Step 10: Run the crate's tests and the commit checks**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`, then `pnpm gate:commit`.
Expected: `test result: ok` with 0 failed, and every commit gate passes. If `lint:identity`, `lint:comments` or `lint:license-headers` flags a line of the upstream header, stop (stop S1). Report the gate, the file and the line, commit nothing, and change no allowlist.

- [ ] **Step 11: Commit**

`git add` the files of this task, then `git commit -m "Add distance functions, a box grid and the pair rules for cloth contact" -m "The distance functions are translated from ppf-contact-solver." -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 2B: Pair search in each Newton iteration, with no force yet

The owner asked for cloth-on-cloth contact on the CPU solver. This task delivers the second half of the pair search: the translated pair rules of the reference, the search over the grid, and the call in each Newton iteration, with no force from it yet. A reading of which existing tests bring cloth near cloth follows (Task 3).

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Create (own code): `src/seamwright-sim/src/cloth_contact/search.rs`, `cloth_contact/search/tests.rs`, `src/seamwright-sim/src/solver/tests/layers.rs`
- Create (translated): `cloth_contact/proximity.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/contact/contact.cu` (only `PointPointContactForceHessEmbed`, `PointEdgeContactForceHessEmbed`, `PointFaceContactForceHessEmbed`, `EdgeEdgeContactForceHessEmbed` and the helper `edge_has_shared_vert`), with tests in `cloth_contact/proximity/tests.rs` (own code)
- Modify: `src/seamwright-sim/src/cloth_contact/mod.rs` (declare the new files), `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/mod.rs` (`mod layers;`), `src/seamwright-sim/src/solver/tests/profile.rs`, `README.md`, `docs/PROVENANCE.md`
- Reference reading: `contact.cu` lines 300 to 680 (the four pair structs and `embed_contact_force_hess`, whose force part Task 4 ports) and lines 1067 to 1255 (`embed_contact_force_hessian`: which queries run for each vertex and each edge). Background: `temp/gpu-solver/ppf-paper-branch-method.md`, section 2.

**Interfaces:**
- Consumes: from Task 2A, `ContactPair`, `ClothContact` (`new`, `excluded`, `closest_m`, `barrier_width_m`, `reach_m`, and its private neighbour lists), `Aabb`, `BoxGrid` and the distance functions. In `Solver::with_settings`: `membranes: Vec<([u32; 3], Membrane)>` (global vertex indices, non-degenerate triangles only), `edges: Vec<[u32; 2]>` (distinct mesh edges, sorted pairs, in order of their first triangle), each piece's `rest` in millimetres and its `ranges` entry, `scene.fabric.thickness_m`. In `solver/tests/mod.rs`: `rectangle` and `piece`.
- Produces:
  - In `cloth_contact/proximity.rs` (translated): `pub(crate) fn point_face(vertex: u32, face: [u32; 3], x: &[DVec3], offset_m: f64, ghat_m: f64) -> Option<ContactPair>`; `pub(crate) fn point_edge(vertex: u32, edge: [u32; 2], edge_faces: &[u32], faces: &[[u32; 3]], x: &[DVec3], offset_m: f64, ghat_m: f64) -> Option<ContactPair>`; `pub(crate) struct Around<'a> { edges, faces, all_edges, all_faces }` (the other vertex's edge and triangle lists and the scene's edges and triangles, grouped because nine parameters fail clippy's argument limit) and `pub(crate) fn point_point(vertex: u32, other: u32, around: &Around, x: &[DVec3], offset_m: f64, ghat_m: f64) -> Option<ContactPair>`; `pub(crate) fn edge_edge(edge: [u32; 2], other: [u32; 2], x: &[DVec3], offset_m: f64, ghat_m: f64) -> Option<ContactPair>`. Each returns `None` where the reference functor returns false. The reference's `either_dyn` test is dropped (no vertex is fixed). Where the reference asserts that the gap is above the offset, return `None`. The index-order tests (point-point `index < vertex_index`, edge-edge `edge_index < index`) move to the caller in `search.rs`.
  - In `cloth_contact/search.rs`, as an `impl ClothContact` block: `pub(crate) fn find_pairs(&self, x: &[DVec3]) -> Vec<ContactPair>`.
  - In `Solver` (`solver/mod.rs`): a private field `contact: ClothContact`, behind `#[cfg(test)]` until Task 4 (plan decision 18); `#[cfg(test)]` field `most_pairs: usize` (set to 0 at the start of each step, then the largest pair count of any Newton iteration of that step); `#[cfg(test)] pub(crate) fn most_pairs(&self) -> usize`.

- [ ] **Step 1: Write the proximity tests**

In `cloth_contact/proximity/tests.rs` (offset 1e-3 m, width 1e-3 m):
- `a_vertex_over_a_triangle_within_reach_is_a_point_face_pair`: a vertex 1.5 mm over the inside of a triangle gives `count` 4, weights (1, −c0, −c1, −c2), a gap of length 1.5e-3 m within 1e-12, `multiplicity` 1.
- `a_vertex_closer_than_the_offset_gives_no_pair`: the same at 0.9 mm gives `None` without a panic.
- `a_vertex_beyond_reach_gives_no_pair`: at 2.1 mm, `None`.
- `two_crossing_edges_within_reach_are_an_edge_edge_pair`: two perpendicular edges 1.5 mm apart at their middles give `count` 4 and weights (c0, c1, −c2, −c3) with every coefficient in (0, 1).
- `a_vertex_near_a_vertex_counts_the_neighbours_that_did_not_take_it`: a vertex 1.5 mm from a corner vertex of a small fan, placed so that no incident edge or face of that corner has an inside closest point. `multiplicity` equals the number of incident edges plus faces, as the reference's `PointPointContactForceHessEmbed` counts them.

- [ ] **Step 2: Translate the four pair structs into `cloth_contact/proximity.rs`** to the interface above, with the translated header (from `contact.cu`). Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::proximity`. Expected: PASS.

- [ ] **Step 3: Write the search tests**

In `cloth_contact/search/tests.rs`:
- `find_pairs_matches_a_search_of_every_element_pair`: three scenes (two 60 mm squares meshed at 10 mm lying 1.5 mm apart, the same with the upper one shifted 3 mm sideways, and one strip folded so its halves lie 1.5 mm apart). The list equals, element for element, the list from a loop over every combination in the order below, through `excluded` and the same proximity functions.
- `find_pairs_skips_elements_with_non_finite_positions`: a NaN position gives no pair holding that vertex and no panic.
- `flat_cloth_within_one_piece_finds_no_pair`: one flat 60 mm square meshed at 5 mm gives an empty list.

- [ ] **Step 4: Write `find_pairs` in `search.rs`**

Boxes: each vertex, edge and triangle gets `Aabb::around` of its points with margin `reach_m / 2`. Grids over the triangle, edge and vertex boxes. The order is fixed:
1. For each vertex in index order: point-face pairs against the triangles its box overlaps, by triangle index; then point-edge pairs, by edge index; then point-point pairs with each vertex of smaller index, by that index.
2. Then, for each edge in index order, edge-edge pairs with each edge of larger index, by that index.

A candidate is tested only when `excluded` is false. The offset is `closest_m` and the width is `barrier_width_m`. A vertex, edge or triangle with a non-finite position gives no candidate. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::search`. Expected: PASS.

- [ ] **Step 5: Write the flat-cloth test**

In `solver/tests/layers.rs` (first comment: "Scenes where cloth meets cloth"), write `flat_cloth_at_the_finest_particle_distance_finds_no_pair_in_free_fall`. The piece is `rectangle(200.0, 200.0, 5.0)` (5 mm is the smallest particle distance a piece takes) placed `|p| dvec3(p.x, 1000.0, -p.y)`, in Normal, for 60 steps. After each step, `assert_eq!(solver.most_pairs(), 0)`. A second test, `two_sheets_within_reach_find_pairs_in_their_first_step`, is the control: the same mesh twice, the second copy 1.5 mm higher, built with `Solver::with_settings` over a `SimScene` of the two pieces in `COTTON`. After its first step `assert!(solver.most_pairs() > 0)`, which shows the search runs in such a scene.

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim flat_cloth_at_the_finest`
Expected: FAIL (no `most_pairs` yet).

- [ ] **Step 6: Hook the search into the solver**

In `Solver::with_settings`, build `contact` from the membranes' triangles in order, the solver's `edges`, each vertex's rest position in metres as `DVec3::new(x, y, 0.0)`, each vertex's piece index, and `scene.fabric.thickness_m`. The field and its set-up carry `#[cfg(test)]`. In `Solver::step`, right after the `contact.search` block in each Newton iteration, add the block below inside a `#[cfg(test)] { .. }` block together with the `most_pairs` update, so a build without tests holds none of it:

```rust
let pairs = {
    seamwright_prof::scope!(SIM, "contact.pairs");
    self.contact.find_pairs(&x)
};
```

In the same `#[cfg(test)]` block, raise `most_pairs` to `pairs.len()`. Nothing else reads `pairs` yet (plan decision 18). Run the Step 5 command. Expected: PASS.

- [ ] **Step 7: Keep the profile test current**

In `a_solver_step_records_its_parts`, the line after `contact.search` is now `format!("      contact.pairs sim {newton}")`, and `assemble` moves down one line.

Run: `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`
Expected: PASS.

- [ ] **Step 8: Credit the translated file.** Add the row for `proximity.rs` to `docs/PROVENANCE.md`, and add its name to the README "Cloth contact" line.

- [ ] **Step 9: Run the crate's tests and the commit checks**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`, then `pnpm gate:commit`.
Expected: `test result: ok` with 0 failed, and every commit gate passes. If `lint:identity`, `lint:comments` or `lint:license-headers` flags a line of the upstream header, stop (stop S1). Report the gate, the file and the line, commit nothing, and change no allowlist.

- [ ] **Step 10: Commit**

`git add` the files of this task, then `git commit -m "Find near pairs of cloth elements in each Newton iteration" -m "The pairs feed no force yet. The pair rules are translated from ppf-contact-solver." -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 3: Which existing tests bring cloth near cloth (reading, then a decision)

The owner asked for cloth-on-cloth contact. Once contact pushes, any existing test that brings cloth within 2 mm of cloth will see a new force. The design asks for a reading of which tests do this, then a keep, change or cut decision for each, reported to the owner. This task delivers the reading. The session then writes the decisions.

**Agent:** `sdd-implementer` for Steps 1 to 5. The session does Step 6.

**Files:**
- Modify for the length of the task only, then restore: `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/lib.rs`
- Output, git-ignored: `debug/dumps/near-cloth-sim.txt`, `debug/dumps/near-cloth-ui.txt`
- The session writes: a section "Existing tests near cloth" appended to the end of this plan file

**Interfaces:**
- Consumes: `Solver::most_pairs()` and the private field `most_pairs` (Task 2B).
- Produces: a list of every test, with its full path (crate, file, test name), in which some step finds at least one pair; the largest pair count it saw; and the first step at which it saw one.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core` and `seamwright-codebase-sim`.

- [ ] **Step 2: Add a temporary report.** In `Solver::step`, after the Newton loop, add an `eprintln!` that fires at the first step whose `most_pairs` is above 0, and again at each later step whose `most_pairs` sets a new largest count for that solver. It prints `most_pairs`, the step number (`time_s / time_step_s`, rounded) and `std::thread::current().name()` (the test harness names each test's thread after the test). Keep the state in two temporary `Solver` fields. The crate has no `tracing` subscriber in its tests, so a plain print is the only output a test run shows. It is never committed: Step 4 restores the file. For this reading only, also remove the `#[cfg(test)]` marks of plan decision 18 (on `mod cloth_contact;`, on the solver's `contact` field and its set-up, on the search block and on `most_pairs`): a crate built as a dependency of another crate's tests is built without `cfg(test)`, so the `seamwright-ui` run would otherwise search nothing. Unused-item warnings in this uncommitted state are expected.

- [ ] **Step 3: Run both crates whose tests build solvers**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -- --test-threads=1 --nocapture *> debug/dumps/near-cloth-sim.txt` in PowerShell, then the same with `-p seamwright-ui` into `debug/dumps/near-cloth-ui.txt`.
Expected: both runs end with `test result:` lines and 0 failed. The output holds the report lines. Run the timing tests too, since they build solvers: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --tests timed_ -- --test-threads=1 --nocapture`, appended to the same file. A timing test that fails on time in this run is noted, not fixed.

- [ ] **Step 4: Restore the source.** Run `git restore src/seamwright-sim/src/solver/mod.rs src/seamwright-sim/src/lib.rs` (and any manifest you touched). Expected: `git status --porcelain` prints nothing.

- [ ] **Step 5: Report.** For each test with a report line, give the crate, file and test name, the first step with a pair, and the largest pair count. Then list every test whose name contains `pin`, `pull`, `fold`, `drape`, `stack` or `layer` that shows no pair, so the session can see the list is complete. Give no verdict.

- [ ] **Step 6 (the session): decide and report to the owner.** For each listed test, the session decides keep (the test still means the same with contact on), change (the scene or a bound changes, and the line names how), or cut (the situation it tests no longer exists with contact on, for example a square pinned to itself whose two pinned spots end within 2 mm). It appends the section "Existing tests near cloth" to this plan, one line per test: `- <crate>/<file>::<test>: keep|change|cut. <one-line reason>. <for a change: the new set-up or bound>.` It shows the list to the owner in plain words without halting, and passes it to every later implementer as the Global Constraints say. Tasks 4 to 9 apply it.

---

### Task 4: The barrier push between pairs

The owner asked for cloth-on-cloth contact. This task delivers the push: the reference's cubic barrier on each pair found in Task 2B, with a stiffness worked out again in each Newton iteration, added to the solver's energy, gradient and matrix. It does not yet stop a move that crosses; Task 5 adds that.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Create (translated): `src/seamwright-sim/src/cloth_contact/cubic.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/barrier/cubic.hpp` (whole file); `src/seamwright-sim/src/cloth_contact/barrier.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/barrier/barrier.cu` (`compute_stiffness`, `compute_edge_gradient`, `compute_edge_hessian`; the cubic barrier only, not the other barrier kinds). Tests in `cloth_contact/cubic/tests.rs` and `cloth_contact/barrier/tests.rs` (own code).
- Modify: `src/seamwright-sim/src/lib.rs` (remove the `#[cfg(test)]` from `mod cloth_contact;`), `src/seamwright-sim/src/cloth_contact/mod.rs` (`ActivePair`), `cloth_contact/tests.rs`, `src/seamwright-sim/src/linear.rs`, `src/seamwright-sim/src/linear/tests.rs`, `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/layers.rs`, `src/seamwright-sim/src/solver/tests/profile.rs`, `src/seamwright-sim/src/solver/tests/elements.rs` and `src/seamwright-sim/src/solver/tests/parallel.rs` (their calls of `assemble` pass `&mut data`, from a `let mut data` binding; nothing else in them changes), `README.md`, `docs/PROVENANCE.md`
- Reference reading: `cubic.hpp` and `barrier.cu` (each a few thousand characters); `contact.cu` lines 300 to 420 (`embed_contact_force_hess`: how a pair's force and matrix blocks spread to its vertices by the weights and the `count`); `temp/gpu-solver/ppf-paper-branch-method.md` section 3.

**Interfaces:**
- Consumes: `ContactPair`, `ClothContact::{find_pairs, closest_m, barrier_width_m}` (Tasks 2A and 2B); `BlockMatrix`, `BlockPattern`, `SymmetricGaussSeidel::{new, apply}`, `pcg` in `linear.rs`; the solver's `membrane_terms: Vec<MembraneTerms>` (gradient, diagonal and off-diagonal blocks of each triangle), `hinges` with `Hinge::hessian()`, `hinge_slots`, and `mass: Vec<f64>` (kilograms per vertex).
- Produces:
  - `cubic.rs`: `pub(crate) fn energy(g: f64, ghat: f64) -> f64`, `pub(crate) fn gradient(g: f64, ghat: f64) -> f64`, `pub(crate) fn curvature(g: f64, ghat: f64) -> f64`, as the reference's cubic barrier, with g the gap above the offset (metres) and `ghat` the barrier width (metres). Each is 0 for g ≥ ghat. The reference's values: energy −2(g − ghat)³ / (3 ghat); gradient −2(g − ghat)² / ghat; curvature 4(1 − g / ghat).
  - `barrier.rs`: `pub(crate) fn compute_stiffness(vertices: &[u32], weights: &[f64], mass_kg: &[f64], elastic: &BlockMatrix, e: DVec3, offset_m: f64) -> f64` (newtons per metre; 0 when |e| ≤ `offset_m`; `vertices` and `weights` have the pair's `count` entries); `pub(crate) fn compute_edge_gradient(e: DVec3, offset_m: f64, ghat_m: f64) -> DVec3`; `pub(crate) fn compute_edge_hessian(e: DVec3, offset_m: f64, ghat_m: f64) -> DMat3` (the reference's positive semi-definite form).
  - `linear.rs`: `impl BlockPattern { pub(crate) fn find(&self, row: u32, column: u32) -> Option<BlockSlot> }`; `impl BlockMatrix { pub(crate) fn block(&self, row: u32, column: u32) -> DMat3; pub(crate) fn add_pair_block(&mut self, row: u32, column: u32, block: DMat3) }`. `block` returns the diagonal block when the two are equal, the stored block (transposed if stored the other way round) when the pair is in the pattern, and zero otherwise. `add_pair_block` adds into the diagonal when `row == column`. Otherwise it appends `(row, column, block)` to a new private list `pair_blocks: Vec<(u32, u32, DMat3)>`, which `zeroed` starts empty and `multiply` applies, after the pattern's blocks and in list order, as `out[row] += block * x[column]` and `out[column] += block.transpose() * x[row]`. `SymmetricGaussSeidel::new` reads the diagonal and the pattern only.
  - `cloth_contact/mod.rs`: `pub(crate) struct ActivePair { pub(crate) pair: ContactPair, pub(crate) stiffness: f64 }` with `pub(crate) fn energy(&self, x: &[DVec3], offset_m: f64, ghat_m: f64) -> f64` (multiplicity · stiffness · cubic energy, joules) and `pub(crate) fn add_terms(&self, x: &[DVec3], offset_m: f64, ghat_m: f64, gradient: &mut [DVec3], matrix: &mut BlockMatrix)` (vertex k gets `weights[k]` times the pair's gap gradient, times multiplicity and stiffness; block (k, l) gets `weights[k] · weights[l]` times the gap Hessian, times multiplicity and stiffness; the diagonal blocks through `add_pair_block(v, v, ..)` and each pair k < l once).
  - `StepData` gets `pairs: Vec<ActivePair>` (empty at the start of a step). The private `fn assemble` becomes `fn assemble(&mut self, x: &[DVec3], data: &mut StepData) -> (Vec<DVec3>, BlockMatrix)` so it can write each pair's stiffness. `fn energy(&self, x: &[DVec3], data: &StepData) -> f64` adds the pairs' energy with the stiffness held.
  - In `solver/tests/mod.rs`: `level_piece` and `scene_solver`, as Step 7 gives them.

- [ ] **Step 1: Write the matrix tests** in the linear test file:
  - `a_matrix_with_pair_blocks_multiplies_as_its_dense_form`: a 5-vertex pattern with pairs (0, 1) and (1, 2); fixed blocks on the pattern; pair blocks (0, 3), (4, 2), (1, 1) and (0, 3) again. The product with a fixed vector equals the dense symmetric 15 by 15 product within 1e-12 relative.
  - `pair_blocks_off_the_diagonal_leave_the_preconditioner_unchanged`: `SymmetricGaussSeidel::new` of the matrix with and without the off-diagonal pair blocks, applied to one vector, gives bit-equal results.
  - `block_reads_a_stored_pair_both_ways_and_zero_outside`: `block(1, 0)` is the transpose of `block(0, 1)`, `block(0, 4)` is zero, and `find(0, 4)` is `None`.

  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim linear`. Expected: FAIL to compile.

- [ ] **Step 2: Write `find`, `block` and `add_pair_block`** in `linear.rs` to the interface above. `find` is `slot` without the panic; write `slot` in terms of `find` so there is one search. Run the Step 1 command. Expected: PASS.

- [ ] **Step 3: Write the cubic tests** in `cloth_contact/cubic/tests.rs` (ghat 1e-3 m):
  - `the_barrier_at_the_offset_has_its_reference_values`: energy(0) = 2 ghat² / 3, gradient(0) = −2 ghat, curvature(0) = 4, each within 1e-12 relative.
  - `the_barrier_vanishes_from_its_width_on`: energy, gradient and curvature are exactly 0 at g = ghat and at g = 2 ghat.
  - `the_barrier_gradient_and_curvature_match_finite_differences`: at 10 points in (0, ghat), central differences with step 1e-9 m agree within 1e-5 relative.

- [ ] **Step 4: Translate `cubic.hpp`** to `cubic.rs` with the translated header. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::cubic`. Expected: PASS.

- [ ] **Step 5: Write the stiffness tests** in `cloth_contact/barrier/tests.rs`:
  - `two_free_vertices_get_their_mean_mass_over_the_gap_squared`: a point-point pair with weights (1, −1), masses 2e-3 kg and 4e-3 kg, a zero elastic matrix, e = (0, 1.5e-3, 0) m and offset 1e-3 m. The stiffness is (2e-3 + 4e-3) / (2 · (0.5e-3)²) within 1e-12 relative.
  - `the_cloth_stiffness_between_the_pair_adds_to_the_stiffness`: the same with the elastic block K = 100 I N/m on (0, 0) and (1, 1) and −100 I on (0, 1). The stiffness grows by (100 + 100 + 2 · 100) / 2 = 200 N/m, within 1e-9 relative. (With w = (e, −e) / |(e, −e)|, wᵀ L w gains (K00 + K11 − 2 K01) / 2 along e.)
  - `a_gap_at_or_below_the_offset_gives_zero_stiffness`: |e| = 1e-3 m and |e| = 0.5e-3 m give 0, with no panic.
  - `the_edge_gradient_matches_a_finite_difference_of_the_energy`: at e = (0.3, 1.2, 0.1)·1e-3 m, the central difference of `cubic::energy(|e| − offset, ghat)` along each axis matches `compute_edge_gradient` within 1e-6 relative.

- [ ] **Step 6: Translate the three functions of `barrier.cu`** to `barrier.rs`. The reference reads its elastic matrix as compressed rows; ours reads `elastic.block(vertices[k], vertices[l])`. Where the reference asserts or divides by a zero gap, return 0. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::barrier`. Expected: PASS.

- [ ] **Step 7: Write the pair tests**
  - In `cloth_contact/tests.rs`: `the_assembled_pair_gradient_matches_a_finite_difference_of_its_energy`: a point-face pair 1.4 mm apart, stiffness 50 N/m. Each vertex's `add_terms` gradient matches the central difference of `energy` within 1e-6 relative.
  - In `solver/tests/layers.rs`: `a_piece_resting_within_reach_of_another_is_held_above_it`. First comment: "Pass: after each of 60 Fitting steps, the upper piece's lowest vertex is at least 1 mm above the lower piece's highest vertex, and after the last step it is at most 3 mm above it." The lower piece is `level_piece(300.0, 10.0, 0.0, 0.0, true)` (held flat by clamp pins). The upper piece is `level_piece(100.0, 11.5, 0.0, 0.0, false)`, free and 1.5 mm above. The solver is `scene_solver(vec![lower, upper], vec![], SolverSettings::FITTING)`. Read each piece's positions from `solver.positions_mm()` (one list per piece, in scene order). Without the push, the upper piece falls through the lower one within 60 steps, so the test fails.

    Add the two helpers to `solver/tests/mod.rs`; the later scene tests use them:
    - `pub(super) fn level_piece(side_mm: f64, height_mm: f64, centre_x_mm: f64, centre_z_mm: f64, clamped: bool) -> SimPiece`: a square meshed at 20 mm by `rectangle`, pattern (x, y) placed at world (x − side/2 + centre_x, height, −(y − side/2) + centre_z), built by `piece`. When `clamped`, every vertex is pinned, and `with_strength(.., CLAMP_N_M)` sets the pins.
    - `pub(super) fn scene_solver(pieces: Vec<SimPiece>, solids: Vec<Solid>, settings: SolverSettings) -> Solver`: `Solver::with_settings` over those pieces and solids in `COTTON`.

  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim a_piece_resting_within_reach`. Expected: FAIL.

- [ ] **Step 8: Write `ActivePair` and wire it into the solver.** First remove the `#[cfg(test)]` marks that plan decision 18 put on `mod cloth_contact;` in `lib.rs`, on the solver's `contact` field and its set-up, and around the search block in `Solver::step` (the `most_pairs` field and its update keep theirs): the forces now use the pairs in every build.
  1. In the Newton loop, put the found pairs into `data.pairs` as `ActivePair { pair, stiffness: 0.0 }`, in their order.
  2. In `assemble`, after the bending block, open the scope `seamwright_prof::scope!(SIM, "assemble.pairs")` every time. When `data.pairs` is not empty, build the elastic matrix: `BlockMatrix::zeroed(&self.pattern)`, with each triangle's stored `MembraneTerms` blocks and each hinge's Hessian blocks added through the same slots the main assembly uses. Then set each pair's stiffness with `compute_stiffness` (masses from `self.mass`), and call `add_terms` into the gradient and the main matrix in pair order.
  3. `energy` adds each pair's energy.
  4. A comment at the stiffness states that the mass-over-gap-squared term (kg/m²) and the cloth's stiffness (N/m) are added as the reference adds them, with no consistent unit, and cites Ando 2024.

  Run the Step 7 command. Expected: PASS.

- [ ] **Step 9: Keep the profile test current.** `assemble.pairs` is the scope after `assemble.bending` in the summary lines (one call per Newton iteration). Run `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`. Expected: PASS.

- [ ] **Step 10: Credit `cubic.rs` and `barrier.rs`** with rows in `docs/PROVENANCE.md`, and add their names to the README "Cloth contact" line.

- [ ] **Step 11: Run the crate's tests, apply the near-cloth list, run the commit checks**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`. A failing test on the near-cloth list is handled as the list says. A failing test not on the list stops the task (report it). Then run `pnpm gate:commit`.
Expected: 0 failed, and every commit gate passes (stop S1 if an upstream header is flagged).

- [ ] **Step 12: Commit:** `git commit -m "Push near cloth pairs apart with a cubic barrier" -m "The barrier and its stiffness are translated from ppf-contact-solver." -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 5: The swept check, and contact in the step

The owner asked that cloth never passes through cloth. This task delivers the reference's additive swept check and fits it into the step. Before any move is applied, the check gives the largest fraction of the move that keeps every pair farther apart than C. The line search starts from that fraction. A fraction of zero means no move. Fitting and Animation keep iterating while pairs are active. At the end of the task, contact works end to end, and the session shows it to the owner.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Create (translated): `src/seamwright-sim/src/cloth_contact/accd.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/contact/accd.hpp` (`centerize`, `max_relative_u`, `ccd_helper`, `EdgeEdgeSquaredDist`, `PointTriangleSquaredDist`, `point_triangle_ccd`, `edge_edge_ccd`; not `point_edge_ccd` or `PointEdgeSquaredDist`), tests in `cloth_contact/accd/tests.rs` (own code)
- Modify: `src/seamwright-sim/src/cloth_contact/mod.rs`, `cloth_contact/search.rs`, `cloth_contact/search/tests.rs`, `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/mod.rs`, `src/seamwright-sim/src/solver/tests/layers.rs`, `src/seamwright-sim/src/solver/tests/profile.rs`, `README.md`, `docs/PROVENANCE.md`
- Reference reading: `accd.hpp` (6,400 characters); `temp/gpu-solver/ppf-paper-branch-method.md` section 4 (the swept check and the defaults `line_search_max_t` 1.25, `ccd_reduction` 0.01, `ccd_max_iter` 4096).

**Interfaces:**
- Consumes: `ClothContact` with `excluded`, `closest_m`, the grid of Task 2A, and the unclassified distance functions of `distance.rs`; `StepData::{start, predicted, pairs}`; the private `Solver::line_search`.
- Produces:
  - `accd.rs`: `pub(crate) struct CcdParams { pub(crate) line_search_max_t: f64, pub(crate) ccd_reduction: f64, pub(crate) ccd_max_iter: usize }`; `pub(crate) fn point_triangle_ccd(p0: DVec3, p1: DVec3, t00: DVec3, t01: DVec3, t02: DVec3, t10: DVec3, t11: DVec3, t12: DVec3, offset_m: f64, params: &CcdParams) -> f64` and `pub(crate) fn edge_edge_ccd(ea00: DVec3, ea01: DVec3, eb00: DVec3, eb01: DVec3, ea10: DVec3, ea11: DVec3, eb10: DVec3, eb11: DVec3, offset_m: f64, params: &CcdParams) -> f64` (argument order as the reference's), each returning a time of impact in [0, `line_search_max_t`]. Where the reference asserts that the time is above zero, return 0.0. Non-finite input returns 0.0.
  - `cloth_contact/mod.rs`: constants `pub(crate) const GAP_FLOOR_M: f64 = 1.0e-8;` (the floor F, metres), `pub(crate) const LOOK_AHEAD: f64 = 1.25;`, `pub(crate) const GAP_REDUCTION: f64 = 0.01;`, `pub(crate) const SWEEP_MAX_ITERATIONS: usize = 4096;`, each with a comment citing the reference's default.
  - `search.rs`: `impl ClothContact { pub(crate) fn sweep_fraction(&self, x: &[DVec3], dx: &[DVec3]) -> f64 }`. Candidates are vertex-triangle and edge-edge pairs, not `excluded`, whose boxes around `x` and `x + LOOK_AHEAD · dx`, grown by `closest_m + GAP_FLOOR_M`, overlap. They are visited in the order of `find_pairs`. For each candidate, d0 is its distance at `x`. When d0 ≤ `closest_m`, the fraction is 0.0. Otherwise the offset is `closest_m + GAP_FLOOR_M`, or `closest_m` when d0 ≤ `closest_m + GAP_FLOOR_M`. The result is the smallest time of impact over all candidates, divided by `LOOK_AHEAD` and capped at 1.0. It is exactly 1.0 when no candidate limits the move, and 0.0 when any input is not finite.
  - `#[cfg(test)] impl ClothContact { pub(crate) fn crossing_count(&self, x: &[DVec3]) -> usize }`: the number of (edge, triangle) element pairs, not `excluded`, where the edge's segment crosses the triangle, by the private `fn edge_crosses_triangle(a: DVec3, b: DVec3, t: [DVec3; 3]) -> bool` (Möller and Trumbore 1997, segment form; a segment lying in the triangle's plane does not cross). Task 9 moves it into the production build.
  - In `solver/mod.rs`: constants `const CONTACT_MAX_NEWTON_ITERATIONS: usize = 40;` (Fitting and Animation) and `const NORMAL_CONTACT_MAX_NEWTON_ITERATIONS: usize = 4;` (Normal; Task 6 may change it); `fn line_search(&self, x: &[DVec3], dx: &[DVec3], gradient: &[DVec3], data: &StepData, first_alpha: f64) -> f64`; `#[cfg(test)]` fields and getters `held_iterations() -> usize` (Newton iterations, since the solver was built, whose fraction was 0) and `cut_iterations() -> usize` (iterations whose fraction was above 0 and below 1); `#[cfg(test)] pub(crate) fn crossing_count(&self) -> usize` (the contact's count at the current positions).
  - In `solver/tests/mod.rs`: `pub(super) fn assert_clean_step(solver: &Solver)`. It asserts that every position is finite, `solver.crossing_count() == 0`, and `solver.held_iterations() == 0`.

- [ ] **Step 1: Write the swept-check tests** in `cloth_contact/accd/tests.rs` (default `CcdParams` from the constants, offset 1e-3 m):
  - `a_point_moving_straight_at_a_triangle_stops_short_of_the_offset`: a point 10 mm over a triangle's inside moving 20 mm straight down. The returned time t gives a gap at t of at least the offset and at most offset + 1% of (10 mm − offset) + 1e-9 m.
  - `a_move_that_stays_clear_returns_the_look_ahead`: a point moving parallel to the triangle 10 mm above it returns exactly 1.25.
  - `two_edges_moving_through_each_other_stop_short_of_the_offset`: two crossing edges 5 mm apart, moving 10 mm toward each other, give a gap at t of at least the offset.
  - `a_pair_with_no_relative_motion_returns_the_look_ahead`: equal moves of all four points return 1.25.
  - `non_finite_input_returns_zero`: a NaN in the move returns 0.0, with no panic.

- [ ] **Step 2: Translate the listed parts of `accd.hpp`** to `accd.rs` with the translated header. Every number is 64-bit. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact::accd`. Expected: PASS.

- [ ] **Step 3: Write the fraction and crossing tests** in `cloth_contact/search/tests.rs`:
  - `the_fraction_keeps_every_pair_farther_than_closest`: two 60 mm squares meshed at 10 mm, 5 mm apart, with the upper moving 12 mm down. After moving by the fraction, every vertex-triangle and edge-edge distance between the pieces is above `closest_m` (by the unclassified distance functions).
  - `a_move_with_no_pair_nearby_gives_exactly_one`: the same squares 100 mm apart moving 12 mm gives exactly 1.0.
  - `a_pair_already_within_closest_gives_zero`: the squares 0.8 mm apart, moving 0.1 mm sideways, give 0.0.
  - `a_segment_through_a_triangle_crosses_and_one_beside_it_does_not`: three cases for `edge_crosses_triangle` (through the inside, beside, and lying in the plane).
  - `crossing_count_finds_a_piece_pushed_through_another`: the upper square moved to 5 mm below the lower one, with its corner pulled up through it, gives a count above 0. The two flat squares apart give 0.

- [ ] **Step 4: Write `sweep_fraction`, `crossing_count` and `edge_crosses_triangle`** in `search.rs`, and the constants in `mod.rs`. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact`. Expected: PASS.

- [ ] **Step 5: Write the first scene test** in `solver/tests/layers.rs`: `a_piece_dropped_on_a_piece_on_the_floor_settles_on_it_in_fitting`. The first comment: "Pass: no crossing and no Newton iteration without a safe move at any step; settles within 2400 steps; then the upper piece's lowest vertex is at least 0.9 mm and its highest vertex at most 5 mm above the lower piece's highest vertex." The lower piece is `level_piece(300.0, 10.0, 0.0, 0.0, false)` and the upper `level_piece(200.0, 40.0, 0.0, 0.0, false)`, in `scene_solver(.., vec![], SolverSettings::FITTING)`. The floor is the solver's own floor. Call `assert_clean_step(&solver)` after every step, and stop when `solver.is_settled()`. Without the swept check, the upper piece passes into the lower one, so the test fails.

```rust
assert!(upper_lowest_mm >= lower_highest_mm + 0.9, "{upper_lowest_mm} against {lower_highest_mm}");
assert!(upper_highest_mm <= lower_highest_mm + 5.0, "{upper_highest_mm} against {lower_highest_mm}");
```

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim a_piece_dropped_on_a_piece_on_the_floor`. Expected: FAIL (no `assert_clean_step` yet, then a crossing).

- [ ] **Step 6: Fit the swept check into the step**, in this order inside `Solver::step` and `step_data`:
  1. After the prediction (inside the `predict` scope, after `contact.detect`), under `seamwright_prof::scope!(SIM, "contact.sweep")`, take the fraction for the move from `start` to `predicted`. When it is exactly 1.0, the first iterate is `predicted`, bit for bit as today. Otherwise it is `start + fraction · (predicted − start)`. `data.predicted` itself does not change. `StepData` gains the field `first: Vec<DVec3>` for that first iterate, and the Newton loop of `Solver::step` starts from `data.first`.
  2. In each Newton iteration, after the linear solve and before the line search, under the scope `contact.sweep`, take the fraction for `dx` from `x`.
  3. A fraction of 0.0 means no move: positions stay, `tracing::debug!` logs the pair count, `held_iterations` grows, and the Newton loop ends, so the step finishes as usual.
  4. Otherwise `line_search(.., first_alpha: fraction)` starts from the fraction and halves from there, as it halves from 1 today. `cut_iterations` grows when the fraction is below 1.0.
  5. The Newton limit: an iteration with index i (from 0) runs when i is below today's limit (with its pull rule), or when its pair list is not empty and i is below the largest of today's limit and the contact limit. The contact limit is `NORMAL_CONTACT_MAX_NEWTON_ITERATIONS` when `self.settings == SolverSettings::NORMAL`, and `CONTACT_MAX_NEWTON_ITERATIONS` otherwise. The loop still ends on today's convergence test. The pair list that decides whether iteration i runs beyond today's limit is the list iteration i − 1 found, so the search and every other scope inside `newton` run once for each iteration that runs.

  Run the Step 5 command, then `node scripts/limited-cargo.mjs cargo test -p seamwright-sim a_scene_with_no_cloth_near_cloth_steps_as_before`. Expected: both PASS. The guard must pass unchanged. If it does not, the fraction is not exactly 1.0 with no pair near, or the first line-search trial no longer equals today's.

- [ ] **Step 7: Show the first run (the session shows it to the owner; this does not halt).** Run the Step 5 test once more, with a temporary `eprintln!` every 200 steps of the step count, the upper piece's lowest point, the lower piece's highest point (mm), `most_pairs()` and `cut_iterations()`. Use `--nocapture`. Copy the printed lines into the report, then remove the print. The session shows the owner the lines with one plain sentence on what they show, before the scene tests of Tasks 6 and 7 are finished.

- [ ] **Step 8: Keep the profile test current.** `contact.sweep` appears under `predict` (after `contact.detect`) and under `newton` (after `linear.solve` and its children, before `line_search`). Update the line positions the test asserts to match. Run `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_solver_step_records_its_parts`. Expected: PASS.

- [ ] **Step 9: Credit `accd.rs`** with a row in `docs/PROVENANCE.md` and its name in the README "Cloth contact" line.

- [ ] **Step 10: Run the crate's tests, apply the near-cloth list, run the commit checks.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and then `pnpm gate:commit`. Expected: 0 failed, and every commit gate passes. A failing test not on the list stops the task.

- [ ] **Step 11: Commit:** `git commit -m "Stop each cloth move short of cloth with a swept check" -m "The swept check is translated from ppf-contact-solver. Fitting and Animation iterate longer while pairs are active." -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 6: Scenes of cloth on cloth, and the Normal reading

The owner asked that cloth never passes through cloth in any mode, and that Normal stays loose and fast. This task delivers three of the design's scene tests: a stack of five, and a sheet folding over a cube corner in Normal and in Fitting. It also takes the design's reading of whether Normal settles with its 4 iterations when pairs are active.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-sim/src/solver/tests/layers.rs`; `src/seamwright-sim/src/solver/mod.rs` (only the value of `NORMAL_CONTACT_MAX_NEWTON_ITERATIONS`, and only if Step 4 says so)

**Interfaces:**
- Consumes: `level_piece`, `scene_solver`, `assert_clean_step`, `cube_on_the_ground`, `min_signed_distance(solid: &Solid, positions: &[DVec3]) -> f64`, `steps_to_settle(solver: &mut Solver, limit: usize) -> Option<usize>` in `solver/tests/mod.rs`; `Solver::{most_pairs, held_iterations, cut_iterations, positions_mm, is_settled}` (test builds); `NORMAL_CONTACT_MAX_NEWTON_ITERATIONS` in `solver/mod.rs`.
- Produces: three tests, and the Normal reading in the report.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core` and `seamwright-codebase-sim`.

- [ ] **Step 2: Write `a_stack_of_five_pieces_keeps_its_order`** in `layers.rs`. First comment: "Pass: no crossing and no iteration without a safe move at any step; settles within 3600 Fitting steps; then each vertex of a piece that lies over the piece below it (more than 20 mm inside that piece's edges, seen from above) is at least 0.9 mm above the vertex of that piece nearest to it seen from above." The pieces are `level_piece(200.0, 10.0 + 20.0 * k, 7.0 * k, 5.0 * k, false)` for k = 0 to 4, in `scene_solver(pieces, vec![], SolverSettings::FITTING)`. Step, call `assert_clean_step` after every step, and stop on `is_settled()`.

```rust
assert!(above_mm >= 0.9, "piece {k} vertex {i} is {above_mm} mm above piece {}", k - 1);
```

Without cloth contact, the pieces fall through each other onto the floor, so the test fails.

- [ ] **Step 3: Write the cube corner tests.** Put the scene in one private function of `layers.rs`, `fn sheet_over_a_cube_corner(settings: SolverSettings) -> Solver`: one free `level_piece(600.0, 300.0, 100.0, 100.0, false)` (its centre over the cube's top corner at x = 100 mm, z = 100 mm) over `cube_on_the_ground()`. Then write `a_sheet_over_a_cube_corner_folds_without_crossing_in_fitting` and `a_sheet_over_a_cube_corner_folds_without_crossing_in_normal`. First comment of each: "Pass: no crossing and no iteration without a safe move at any step; some step finds cloth pairs; settles within 4800 steps; no vertex ends more than 0.5 mm inside the cube."

```rust
assert!(most_pairs_seen > 0, "no step brought cloth near cloth, so the scene does not test contact");
assert!(settled.is_some(), "not settled in 4800 steps");
assert!(min_signed_distance(&cube, &positions) >= -0.5);
```

If no step finds a pair, stop and report. The scene then does not test contact, and the session chooses another; do not change the scene on your own.

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim layers::`
Expected: the stack and Fitting tests PASS. Record whether the Normal test passes.

- [ ] **Step 4: Take the Normal reading.** Run the Normal corner test with `NORMAL_CONTACT_MAX_NEWTON_ITERATIONS` at 4, 8, 16 and 40 in turn. For each value, record: settled or not, steps to settle, the most Newton iterations of one step, `held_iterations()` and `cut_iterations()` (from a temporary `eprintln!` at the end of the test, removed afterwards), and whether every assertion passed.
  - Keep the smallest value at which the Normal test passes. If that value is 4, the constant stays.
  - If even 40 does not pass, stop (stop S2). Report the four readings, leave the constant at 4 and the Normal test out of the commit, and commit the other two tests.

- [ ] **Step 5: Run the crate's tests and the commit checks.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `pnpm gate:commit`. Expected: 0 failed, every commit gate passes. Apply the near-cloth list. A failing test not on the list stops the task.

- [ ] **Step 6: Commit:** `git commit -m "Test a stack of pieces and a sheet folding over a cube corner" -m "<one line with the Normal reading and the limit kept>" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`. Report the Normal reading table. The session keeps it in `temp/gpu-solver/readings.md` for the history entry.

---

### Task 7: More scenes: grab, pins, thread pools and edge cases

The owner asked that cloth never passes through cloth, including when it is grabbed or pinned. This task delivers the remaining solver scene tests of the design (grab, cloth-to-cloth pin, thread pools) and the tests of Review Focus items 1, 2 and 3.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-sim/src/solver/tests/layers.rs`, `src/seamwright-sim/src/solver/tests/pull.rs`, `src/seamwright-sim/src/solver/tests/parallel.rs`. If a test shows a fault in the contact code, the fix goes in the `cloth_contact` module or `solver/mod.rs`, as the failing test's report names.

**Interfaces:**
- Consumes: as Task 6, plus `Solver::set_grab(Option<Grab>)` with `Grab { piece: usize, vertex: u32, target: DVec3 }` (millimetres), `Solver::set_settings(SolverSettings)`, `in_pools` and `vector_bits` from `crate::fixtures`, and in `pull.rs` the helpers `mesh()`, `cloth_pin(mesh, at, target, to, held_n_m, target_n_m) -> SimPin`, `solver_with(pieces, settings)`, `SIDE_MM` (200 mm) and `SETTLE_STEPS` (9600).
- Produces: the tests below.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core` and `seamwright-codebase-sim`.

- [ ] **Step 2: Write `a_grab_toward_cloth_does_not_pull_through_it`** in `layers.rs`. First comment: "Pass: no crossing and no iteration without a safe move over 480 Fitting steps while the upper piece's centre is grabbed toward a point 50 mm below the floor under it; the grabbed vertex ends at least 0.9 mm above the lower piece's highest vertex." The lower piece is `level_piece(400.0, 5.0, 0.0, 0.0, false)` and the upper `level_piece(200.0, 40.0, 0.0, 0.0, false)`. The grab is `Grab { piece: 1, vertex: <the upper vertex nearest its pattern centre>, target: dvec3(0.0, -50.0, 0.0) }`, set before the first step.

- [ ] **Step 3: Write `a_cloth_pin_pulls_a_square_onto_another_without_crossing`** in `pull.rs`. First comment: "Pass: no crossing and no iteration without a safe move at any step; settles within 9600 Fitting steps; the pinned vertex ends between 0.9 mm and 3 mm from the point it is pinned to." Use the scene of `a_square_pinned_centre_to_centre_to_one_below_it_stays_above_the_floor_in_normal_mode` (upper square at 40 mm with id 2, pinned centre to centre to the lower square at 10 mm, default strengths both sides), stepped by `solver_with(.., SolverSettings::FITTING)`. The target point is the sum, over the three entries, of the lower piece's vertex at `corners[k]` times `weights[k]`, taken from the pin's `PinGoal::Cloth { corners, weights, .. }` and the lower piece's list in `positions_mm()`.

- [ ] **Step 4: Write `a_step_with_cloth_pairs_gives_the_same_positions_in_pools_of_one_two_and_seven_threads`** in `parallel.rs`. First comment: "Pass: after 40 Fitting steps of a piece falling onto another, the positions are bit-equal in pools of 1, 2 and 7 threads, and pairs were active." The scene is `level_piece(400.0, 10.0, 0.0, 0.0, false)` and `level_piece(200.0, 13.0, 0.0, 0.0, false)`, so pairs form from the first steps. Assert at least 512 triangles in the scene, so membrane work is split over more than one task (256 triangles per task), and `most_pairs() > 0` at the last step, in each pool. Compare `vector_bits` of each piece's positions, as `a_step_gives_the_same_positions_in_pools_of_one_two_and_seven_threads` does.

- [ ] **Step 5: Write the Review Focus tests** in `layers.rs`:
  - `two_layers_dropped_on_a_cube_settle_without_crossing`. First comment: "Pass: no crossing and no iteration without a safe move at any step; settles within 4800 Fitting steps; no vertex more than 0.5 mm inside the cube." Pieces `level_piece(500.0, 260.0, 0.0, 0.0, false)` and `level_piece(500.0, 290.0, 20.0, 10.0, false)` over `cube_on_the_ground()`.
  - `changing_the_mode_while_cloth_lies_on_cloth_keeps_it_apart`. First comment: "Pass: no crossing and no iteration without a safe move in 240 Fitting steps, then 240 Normal steps, then 240 Fitting steps of a piece resting on another." The scene of Task 5's piece-on-piece test, with `set_settings` at steps 240 and 480.
  - `a_grab_far_outside_the_scene_keeps_positions_finite`. First comment: "Pass: 60 Fitting steps with a grab target 1e6 mm away end, every position finite, and no panic." The scene of Step 2 with the target `dvec3(1.0e6, 1.0e6, 1.0e6)`. This test guards the grid's path for a query bigger than the grid; it passes without the change too.

- [ ] **Step 6: Run the new tests.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim layers:: pull:: parallel::`. Expected: PASS. A failure is a fault in the contact code until shown otherwise. Find the cause with the systematic-debugging skill, fix it, and say in the report what the cause was. If the fix would change a constant the design pins (T, C, the floor, the look-ahead, the 1% stop, the 4096 limit), stop and report instead.

- [ ] **Step 7: Run the crate's tests and the commit checks.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `pnpm gate:commit`. Expected: 0 failed, every commit gate passes.

- [ ] **Step 8: Commit:** `git commit -m "Test grabs, cloth pins, thread pools and edge cases with cloth contact" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 8: Friction between cloth and cloth

The owner asked for cloth-on-cloth contact; the design asks that cloth on cloth has the fabric's friction. This task delivers friction for each pair, with the pair's push as its normal force, and the design's slope test.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-sim/src/contact.rs`, `src/seamwright-sim/src/contact/tests.rs`, `src/seamwright-sim/src/cloth_contact/mod.rs`, `src/seamwright-sim/src/cloth_contact/tests.rs`, `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/mod.rs` (`mod cloth_friction;`), `src/seamwright-sim/src/cloth_contact/proximity.rs`, `src/seamwright-sim/src/cloth_contact/proximity/tests.rs`
- Create: `src/seamwright-sim/src/solver/tests/cloth_friction.rs`
- Create only if Step 6 needs it (translated): `src/seamwright-sim/src/cloth_contact/friction.rs` from `reference-samples/ppf-contact-solver-paper/src/cpp/energy/model/friction.hpp`, with its row in `docs/PROVENANCE.md` and its name in the README "Cloth contact" line

**Interfaces:**
- Consumes: `Friction` in `contact.rs` (fields `normal_force_n`, `tangent`, `start`, `coefficient`, `smoothing_m`; methods `energy(x)`, `gradient(x)`, `hessian(x)` of one point; and `lagged_against`, which builds the tangent basis from the normal); `FRICTION_SMOOTHING_M_S` (1e-3 m/s); `Fabric::friction` (0.41 for `COTTON`); `ActivePair` and the `assemble.pairs` block (Task 4); `cubic::gradient`; `StepData::start`; `CLAMP_N_M`, `with_strength`, `piece`, `rectangle`, `scene_solver`, `assert_clean_step` in `solver/tests/mod.rs`.
- Produces:
  - `impl Friction { pub(crate) fn new(normal_force_n: f64, normal: DVec3, start: DVec3, coefficient: f64, smoothing_m: f64) -> Friction }`: the tangent basis from `normal`, built as `lagged_against` builds it today. `lagged_against` then calls `new`, so the basis is built in one place.
  - `ContactPair` gains `pub(crate) friction: bool`, the reference's `include_friction`, set by the four functions of `proximity.rs` where the reference sets it. The test `a_vertex_over_a_triangle_within_reach_is_a_point_face_pair` gains the assertion that it is true.
  - `ActivePair` gains `pub(crate) friction: Option<Friction>`. `ActivePair::energy` and `add_terms` include it, with the gap vector e as the point: energy `friction.energy(e)`; vertex k gets `weights[k] · friction.gradient(e)`; block (k, l) gets `weights[k] · weights[l] · friction.hessian(e)`. The normal force already carries the multiplicity, so the friction is not multiplied by it again.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core` and `seamwright-codebase-sim`.

- [ ] **Step 2: Write the friction tests**
  - In `contact/tests.rs`: `a_friction_built_from_a_normal_matches_the_lagged_one`: for a vertex 1 mm above the floor, `Friction::new` with the lagged one's normal force, the floor's normal (+Y), the same start, coefficient and smoothing gives bit-equal energy, gradient and Hessian at three slip points.
  - In `cloth_contact/tests.rs`: `a_pair_friction_gradient_matches_a_finite_difference_of_its_energy`: a point-face pair with stiffness 50 N/m and friction from a normal force of 0.01 N, slipped 0.3 mm sideways. Each vertex's gradient matches the central difference of `ActivePair::energy` within 1e-6 relative.
  - In `solver/tests/cloth_friction.rs` (module doc: "Cloth resting on cloth on a slope"):
    - `cloth_on_cloth_holds_on_a_slope_below_the_friction_angle`. First comment: "Pass: on a 15 degree slope (below the 22.3 degree friction angle of a coefficient of 0.41), the upper piece's centroid moves less than 5 mm along the slope in 120 Fitting steps, with no crossing and no iteration without a safe move." Without friction it slides, so the test fails.
    - `cloth_on_cloth_slides_on_a_slope_above_the_friction_angle`. First comment: "Pass: on a 35 degree slope, the upper piece's centroid moves more than 50 mm down the slope in 120 Fitting steps, with no crossing and no iteration without a safe move." It passes without friction too; it guards against friction that holds too hard.

    The scene, in a private function `fn on_a_slope(angle_deg: f64) -> Solver`: the lower piece is a 400 mm square at 20 mm, every vertex pinned at `CLAMP_N_M`. The upper is a 100 mm square at 20 mm, free. Pattern (x, y) of a square of side s, with u = x − s/2, v = y − s/2 + c (c = 0 for the lower and 100 mm for the upper) and n (0 for the lower, 1.8 mm for the upper), goes to world (u, 500 + v sin θ + n cos θ, −v cos θ + n sin θ) millimetres. The slope direction is (0, sin θ, −cos θ). Build it with `scene_solver(.., vec![], SolverSettings::FITTING)`. The centroid is the mean of the upper piece's positions, and the slide is its change dotted with the slope direction.

  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim friction`. Expected: FAIL to compile (no `Friction::new`) until Step 3; after Step 3 the slope-hold test FAILS.

- [ ] **Step 3: Write `Friction::new`** and make `lagged_against` use it. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim a_friction_built_from_a_normal`. Expected: PASS.

- [ ] **Step 4: Build each pair's friction in `assemble.pairs`**, after its stiffness, when `pair.friction` is true:
  - normal force (N) = `multiplicity · stiffness · |cubic::gradient(|e| − offset, ghat)|`;
  - normal = e / |e|;
  - start = the pair's gap vector at `data.start`;
  - coefficient = the fabric's `friction`;
  - smoothing (m) = `FRICTION_SMOOTHING_M_S · time_step_s`.

  The friction is held through the iteration's line search, as the stiffness is.

- [ ] **Step 5: Run the friction tests.** Run the Step 2 command. Expected: PASS.

- [ ] **Step 6: Only if Step 5 fails, translate the reference's friction.** Translate `friction.hpp` to `cloth_contact/friction.rs` as the energy ½ λ |P (e − e_start)|², with λ = μ · (normal force) / max(1e-5 m, |P (e − e_start)|) held for the iteration, and P the projection onto the plane normal to e at the start of the iteration. Use it in `ActivePair` in place of `Friction`, add its header, provenance row and README name, and run Step 5 again. If both models fail, stop and report the measured slides of both.

- [ ] **Step 7: Run the crate's tests and the commit checks.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `pnpm gate:commit`. Expected: 0 failed, every commit gate passes.

- [ ] **Step 8: Commit:** `git commit -m "Give cloth on cloth the fabric's friction" -m "<which friction model passed the slope test>" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 9: The start scan for a bad start

The owner said points may jump when a run starts in a bad state, but the run must go on. The design asks for a scan when each solver is built. It marks every spot where cloth starts closer than C, and every edge crossing a triangle, and leaves those spots out of contact for that run. This task delivers the scan and the design's bad-start tests.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-sim/src/cloth_contact/mod.rs`, `cloth_contact/search.rs`, `cloth_contact/search/tests.rs`, `src/seamwright-sim/src/solver/mod.rs`, `src/seamwright-sim/src/solver/tests/mod.rs` (`mod bad_start;`), `src/seamwright-sim/src/solver/tests/profile.rs`, and each scene test file that calls `assert_clean_step` (those among `layers.rs`, `pull.rs`, `cloth_friction.rs` and `parallel.rs` that call it)
- Create: `src/seamwright-sim/src/solver/tests/bad_start.rs`

**Interfaces:**
- Consumes: `ClothContact::{excluded, find_pairs, sweep_fraction, crossing_count}` and the private `edge_crosses_triangle` (Tasks 2A, 2B and 5); `Solver::with_settings`, which `Worker::start` calls once for each run (a run starts when Simulate turns on and again after each edit, so the scan runs at each).
- Produces:
  - `ClothContact` gains a private field `links: Vec<(u32, u32)>` (sorted vertex pairs, smaller index first, no repeats) and `pub(crate) fn scan_start(&mut self, x: &[DVec3])`. It visits every vertex-triangle and edge-edge element pair that is not excluded and whose boxes, grown by `closest_m`, overlap (the grid of Task 2A), in the order of `find_pairs`, and marks each whose distance at `x`, by the unclassified distance functions of `distance.rs`, is at or below `closest_m`. These are the pairs for which `sweep_fraction` gives 0.0. (`find_pairs` cannot serve here: its proximity functions give no pair at or below the offset.) It also marks every (edge, triangle) element pair that is not excluded and whose edge crosses the triangle, in index order. To mark a pair is to link every vertex of one element with every vertex of the other.
  - `excluded(a, b)` is also true when any vertex of `a` is linked with any vertex of `b` (binary search in `links`).
  - `edge_crosses_triangle` moves from `#[cfg(test)]` into the production build, since `scan_start` uses it. `crossing_count` stays behind `#[cfg(test)]`, since only tests call it. Both use one private visit of the crossing (edge, triangle) pairs, so that loop is written once.
  - `#[cfg(test)] pub(crate) fn link_count(&self) -> usize` on `ClothContact`, and `#[cfg(test)] pub(crate) fn marked_pairs(&self) -> usize` on `Solver` (the contact's link count).
  - `Solver::with_settings` calls `scan_start` on the start positions under `seamwright_prof::scope!(SIM, "contact.start_scan")`.
  - Each clean scene test asserts `solver.marked_pairs() == 0` once, right after the solver is built. `assert_clean_step` is unchanged.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core`, `seamwright-codebase-sim` and `seamwright-codebase-prof`.

- [ ] **Step 2: Write the scan tests** in `cloth_contact/search/tests.rs`:
  - `two_pieces_in_one_plane_are_linked_where_they_overlap`: two 60 mm squares meshed at 10 mm in the same plane, overlapping by half. `link_count() > 0`, and `find_pairs` finds no pair between linked elements.
  - `a_strip_folded_through_itself_is_linked_where_it_crosses`: a strip whose far end is bent down through its near half. `crossing_count` is above 0 before the scan and 0 after it.
  - `pieces_farther_apart_than_closest_are_not_linked`: two parallel squares 1.5 mm apart give `link_count() == 0`.

- [ ] **Step 3: Write `scan_start`, the links and the wider `excluded`.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim cloth_contact`. Expected: PASS.

- [ ] **Step 4: Write the bad-start tests** in `bad_start.rs` (module doc: "Runs that start with cloth crossing cloth"):
  - `two_pieces_overlapping_in_one_plane_run_on`: `level_piece(300.0, 100.0, 0.0, 0.0, false)` and `level_piece(300.0, 100.0, 100.0, 0.0, false)` (same height, overlapping by 200 mm), in `SolverSettings::NORMAL`. First comment: "Pass: the solver marks pairs; 480 steps end with every position finite and no panic."
  - `a_sheet_folded_through_itself_runs_on`: a 400 by 100 mm strip meshed at 20 mm; pattern (x, y) with x ≤ 200 goes to world (x, 100, −y), and with x > 200 to (400 − x, 95 + 0.1 (x − 200), −y), so the folded half runs back through the lower half with a slight tilt. `SolverSettings::FITTING`. First comment: "Pass: the solver marks pairs; 480 steps end with every position finite and no panic."

  Each asserts `solver.marked_pairs() > 0` after building, and that every position is finite after the last step.

  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim bad_start`. Expected before Step 5: FAIL (the scan is not called, so `marked_pairs()` is 0).

- [ ] **Step 5: Call the scan in `Solver::with_settings`**, under the scope `contact.start_scan`. Add the `marked_pairs() == 0` check to each clean scene test. Run the Step 4 command, then `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`. Expected: PASS, 0 failed.

- [ ] **Step 6: Add a profile test for the scan.** In `profile.rs`, write `building_a_solver_records_its_start_scan`: start a session with group `sim`, call `seamwright_prof::frame!()`, build `cotton_solver(piece(&rectangle(200.0, 200.0, 20.0), |p| dvec3(p.x, p.y + 100.0, 0.0), |_| false))`, and finish. When `seamwright_prof::ENABLED`, `summary(&text)` is `["frame - 1", "  contact.start_scan sim 1"]`. `a_solver_step_records_its_parts` builds its solver before its session starts, so its lines do not change. Run `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile profile::`. Expected: PASS.

- [ ] **Step 7: Run the commit checks** (`pnpm gate:commit`). Expected: every commit gate passes.

- [ ] **Step 8: Commit:** `git commit -m "Leave spots that start crossed out of cloth contact" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 10: Resuming a drape

The owner asked that a drape still works after pausing and resuming, and after saving and reopening. The design asks that a drape the solver wrote starts the next run with no marked pair and stays settled. This task delivers the two tests that show it.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-sim/src/control/tests.rs`. A fault the tests find is fixed in `src/seamwright-sim/src/cloth_contact/` or `src/seamwright-sim/src/solver/mod.rs`.

**Interfaces:**
- Consumes (in `control/tests.rs` and the crate): the existing helpers there (`scene()`, which adds a rectangle and turns it to lie flat with `CMD_TRANSFORM`; `wait_steps`; `scratch()`, a scratch folder under `temp/` that is recycled after; and the `CMD_SAVE_AS` and `CMD_OPEN` calls of the existing save tests); `PatternGeometry::build`, `piece_cloths(document, geometry, &mut FlatMeshes::new())`, `sim_scene(document, &cloths)`, `SimMode::Normal.settings()`, `Solver::with_settings` (as `worker_for` in `control.rs` builds a run); `Solver::{marked_pairs, crossing_count, held_iterations, is_settled}` (test builds).
- Produces: two tests.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core`, `seamwright-codebase-sim` and `seamwright-codebase-cmd`.

- [ ] **Step 2: Write `a_drape_written_by_a_run_starts_the_next_run_with_no_marked_pair`.** First comment: "Pass: two squares dropped one on the other and simulated until settled, then Simulate off; a solver built from the stored drape marks no pair, and 60 steps leave it settled with no crossing." Set up, with commands, two 200 mm squares lying flat, the lower at 10 mm and the upper at 40 mm, as `scene()` sets up one. Turn Simulate on with `CMD_SIMULATE`, wait until the run's snapshot reports settled (a set-up wait: 60-second limit, no `timed_` prefix), and turn Simulate off. Then build the solver the way `worker_for` does, from the document.

```rust
assert_eq!(solver.marked_pairs(), 0);
for _ in 0..60 {
    solver.step();
    assert_eq!(solver.crossing_count(), 0);
}
assert_eq!(solver.held_iterations(), 0);
assert!(solver.is_settled());
```

- [ ] **Step 3: Write `a_drape_saved_and_opened_resumes_with_no_marked_pair_and_stays_settled`.** First comment: "Pass: the settled drape of the two squares, saved and opened in a new session, builds a solver that marks no pair, and 60 steps leave it settled with no crossing." Use the scene and the wait of Step 2, then `CMD_SAVE_AS` to a file in `scratch()` and `CMD_OPEN` in a new session, as the existing save tests do. Then the assertions of Step 2.

- [ ] **Step 4: Run.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim control::`. Expected: PASS. If a marked pair appears, the drape was written with a gap at or under C. The floor F of the swept check exists to prevent that, so find the cause with the systematic-debugging skill before changing anything, and report it.

- [ ] **Step 5: Run the crate's tests and the commit checks.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim` and `pnpm gate:commit`. Expected: 0 failed, every commit gate passes.

- [ ] **Step 6: Commit:** `git commit -m "Test that a settled drape resumes with no marked cloth pair" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 11: Profile with contact on (reading, then a stop)

The owner asked to see the cost of contact before part 1 is called finished. This task delivers the design's second and third readings: the profile with contact on, and how often one close pair holds back a whole move. It commits nothing. The session then stops for the owner.

**Agent:** `sdd-implementer`.

**Files:**
- Create, not committed: `src/seamwright-sim/src/solver/tests/readings.rs` (with a temporary `mod readings;` line in `solver/tests/mod.rs`)
- Output, git-ignored: `debug/dumps/profile-contact-<scene>-<mode>.txt`

**Interfaces:**
- Consumes: `horizontal_square_with`, `cube_on_the_ground`, `level_piece`, `scene_solver` in `solver/tests/mod.rs`; the private `sheet_over_a_cube_corner` of `layers.rs` (copy its five lines of scene set-up into the reading; do not make it shared); `Solver::{most_pairs, held_iterations, cut_iterations}` (test builds); the profile session API as in Task 1; the Task 1 numbers, which the session passes in.
- Produces: the numbers in Step 4, for the session.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core`, `seamwright-codebase-sim`, `seamwright-codebase-prof`.

- [ ] **Step 2: Write `readings.rs` with one test, `readings_contact`.** It runs, each in `SolverSettings::NORMAL` and `SolverSettings::FITTING`, for 400 steps with one `frame!()` per step, and a profile file per run as in Task 1:
  - `s` and `l`: the two drapes of Task 1 (445 mm and 1420 mm squares at 300 mm over `cube_on_the_ground()`);
  - `corner`: a 600 mm sheet at 300 mm centred over the cube's top corner (100, 100) mm;
  - `onpiece`: `level_piece(300.0, 10.0, 0.0, 0.0, false)` and `level_piece(200.0, 40.0, 0.0, 0.0, false)`;
  - `stack`: `level_piece(200.0, 10.0 + 20.0 * k, 7.0 * k, 5.0 * k, false)` for k = 0 to 4.

  For each run, also record the step at which `most_pairs()` is first above 0, the largest `most_pairs()`, and `held_iterations()` and `cut_iterations()` at the end (print them with `eprintln!`; the file is never committed).

- [ ] **Step 3: Note the machine's load and run**, as Task 1 Step 3. Run: `node scripts/limited-cargo.mjs cargo test --release --all --features seamwright/profile readings_contact -- --nocapture --test-threads=1`. Expected: `test result: ok. 1 passed`, and the ten profile files exist. Then recycle `readings.rs` with `trash` and remove the `mod readings;` line. `git status --porcelain` prints nothing.

- [ ] **Step 4: Report the numbers**, with no verdict:
  - for each run, the Task 1 table (vertices; `solver.step` sums over frames 1 to 30 and 1 to 400; mean and calls of each scope, now including `contact.pairs`, `contact.sweep` and `assemble.pairs`; Newton iterations per step; conjugate gradient iterations per solve);
  - the first step with a pair, the largest pair count, the held count, and the cut share (`cut_iterations` / calls of `newton`);
  - for `s` and `l`, the Task 1 numbers beside these. Frames 1 to 30, before the sheet nears the cube, show what contact costs where nothing touches.

- [ ] **Step 5 (the session): stop for the owner (stops S3 and S4).** The session puts the numbers into `temp/gpu-solver/readings.md`. It writes the owner a short plain summary: the cost of a step with and without contact where nothing touches, and in each contact scene; whether Normal kept its 4 iterations (from Task 6); and the cut share, which shows how often one close pair held back the whole move. It asks whether part 1 may be called finished as it is, and waits. Work on Task 12 may go on while it waits, because Task 12 does not depend on the answer.

---

### Task 12: Window test of a grab onto cloth

The owner asked that cloth never passes through cloth, and the project drives the running program through the control layer for end-to-end tests. This task delivers the design's window test: two pieces set up by commands, Simulate clicked, and the upper piece dragged down onto the lower one through the control layer.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`).

**Files:**
- Modify: `src/seamwright-ui/src/app/tests/drape.rs`

**Interfaces:**
- Consumes (in `drape.rs` and `crate::fixtures::Shell`): `Shell::start_with_dialogs`, `shell.show_panel("view3d.main")`, `shell_rect(&mut shell, corner: DVec2, size: DVec2) -> ObjectId` (in `crate::fixtures`), `shell.run_pattern("scene.transform", ..)` as `scene()` uses it, `click_simulate`, `stop`, `wait_for_steps(&mut shell, steps) -> Arc<Snapshot>`, `snapshot(&shell)`, and the pointer methods `shell.view3d_point(world_mm) -> Pos2`, `shell.press_view3d(at, false)`, `shell.move_view3d(at)`, `shell.release_view3d(at)` and `shell.app().view3d_grab_held()`. The view's default camera is the free camera, from (0, 1000, 2000) mm toward the origin. The Move tool is the active 3D tool at start; the existing grab tests of `src/seamwright-ui/src/view3d/tests/grab.rs` rely on this too.
- Produces: one test.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core`, `seamwright-codebase-ui` and `seamwright-codebase-sim`.

- [ ] **Step 2: Write `timed_dragging_cloth_down_onto_cloth_does_not_pull_it_through`.** First comment: "Pass: with a 200 mm square resting over a 400 mm square on the floor, pressing on the upper square's centre and dragging the pointer 150 points down for 240 steps keeps every upper vertex over the lower square at least 0.5 mm above the lower vertex nearest it seen from above." Only the set-up calls commands:
  1. Set-up, in a private function `fn two_pieces_level() -> (Shell, ObjectId, ObjectId)`: the 400 mm square at world height 5 mm and the 200 mm square at 40 mm, both centred on the origin and lying level, by `shell_rect` and `scene.transform` with the rotation of `scene()` and positions (−200, 5, 200) and (−100, 40, 100) mm, then `shell.select(&[lower, upper])`. No cube.
  2. Click Simulate with `click_simulate`. Wait for 120 steps with `wait_for_steps` (the upper square lands on the lower one).
  3. Take the upper square's vertex nearest its centre from the snapshot. Press there with `press_view3d(view3d_point(p), false)`, and assert `view3d_grab_held()`.
  4. Move the pointer to 150 points below the press point. Keep calling `move_view3d` until the snapshot is 240 steps past the press, checking the pass rule at each new snapshot. The wait is bounded at 10 seconds.
  5. Release, and turn Simulate off with `stop`.

  Without cloth contact, the upper square falls through to the floor beside the lower one, so the test fails.

- [ ] **Step 3: Run.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui timed_dragging_cloth_down_onto_cloth -- --test-threads=1`. Expected: PASS.

- [ ] **Step 4: Run the commit checks** (`pnpm gate:commit`). Expected: every commit gate passes.

- [ ] **Step 5: Commit:** `git commit -m "Test a grab that drags cloth down onto cloth in the window" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 13: Tracking documents and the simulation skill

The project's rules end each plan with current tracking documents and an updated skill for the subsystem it changed. This task delivers both for cloth-on-cloth contact.

**Agent:** `seamwright-coder` (escalation `seamwright-coder-opus`). The spec reviewer confirms that the skill diff captures the change.

**Files:**
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md` (only if the session lists deferrals), `.claude/skills/seamwright-codebase-sim/SKILL.md`
- Create: `.claude/skills/seamwright-codebase-sim/references/cloth-contact.md`

**Interfaces:**
- Consumes: the readings the session keeps in `temp/gpu-solver/readings.md` (Tasks 1, 6 and 11), the Task 3 list at the end of this plan, the owner's answer at Task 11, the session's list of deferrals, and the code of the `cloth_contact` module.
- Produces: the documents below.

- [ ] **Step 1: Load the skills** `seamwright-codebase-core` and `seamwright-codebase-sim`, and read `.claude/doc-truthfulness-rules.md`.

- [ ] **Step 2: `docs/PLAN.md`.** Remove the Milestone 9 line "Add cloth self-collision with continuous detection and a response that prevents pass-through." Leave the rest of Milestone 9 (the GPU solver) as it is.

- [ ] **Step 3: `docs/HISTORY.md`.** Append a section dated by `date +%Y-%m-%d` (the clock, not typed), in the form of the sections before it: what was built (the pair search, the barrier with its stiffness, the swept check, friction, the start scan, the iteration rule per mode), the translated files and their source, the readings (Task 1 against Task 11, the Normal reading, the cut share), the Task 3 decisions, and the owner's answer at Task 11. Every number comes from the readings file, with how it was measured.

- [ ] **Step 4: `docs/TODO.md`.** Add one line for each deferral on the session's list, in the file's form. If the list is empty, the file does not change.

- [ ] **Step 5: The skill.** Write `references/cloth-contact.md`: the module map (own files and translated files), T, C and the floor and their source in the fabric, the order of work in a step (search, assembly, swept check, line search start), the iteration rule, the start links, the test counters and helpers (`assert_clean_step`, `level_piece`, `scene_solver`), and the gotchas met during the build. In `SKILL.md`, add a short section that states the invariants (no move that brings a pair within C; pairs and stiffness fixed within an iteration; the sweep's exact 1.0 keeps a scene with no near cloth bit-equal to the solver without contact) and routes to the reference file. `SKILL.md` is at about 19,900 characters, so move detail out to make room. Measure the file after the edit with `(Get-Item .claude/skills/seamwright-codebase-sim/SKILL.md).Length` in PowerShell. Expected: below 20,000.

- [ ] **Step 6: Run the commit checks** (`pnpm gate:commit`, which runs `lint:doc-sync`). Expected: every commit gate passes.

- [ ] **Step 7: Commit:** `git commit -m "Record cloth-on-cloth contact in the history and the simulation skill" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.

---

### Task 14: Push-tier checks and the final review

The project's rules finish a body of work with the push-tier checks green. This task delivers that state on the local branch, and a whole-branch review. Nothing is pushed.

**Agent:** the session runs the checks. A fix goes to `seamwright-coder` (escalation `seamwright-coder-opus`) with the failing output. The whole-branch review goes to `sdd-final-reviewer`.

**Files:** none planned; a fix touches the files its failure names.

**Interfaces:**
- Consumes: the branch `cloth-contact` with Tasks 2A to 13 committed.
- Produces: a green `pnpm gate:push` run on the last commit, and the final review.

- [ ] **Step 1: Run the push-tier checks.** Run: `pnpm gate:push`. Expected: every gate passes. A failure goes to a fix dispatch, then the whole run repeats, since a commit after a green run voids it.

- [ ] **Step 2: Final review.** Dispatch `sdd-final-reviewer` over the branch's commits from `0d9943c` to the head, with the design, `temp/gpu-solver/users-words.md` and this plan. Findings that show the work does not work go to fix dispatches, then Step 1 again.

- [ ] **Step 3: Stop for the owner (stop S6).** Report the branch head, the green run, the final review and the open items. Nothing is pushed.

---

## Design coverage

| Design item | Task |
|---|---|
| Goal: no pass-through, inside a piece and between pieces, every mode | 2A, 2B, 4, 5, 6, 7 |
| Distances T and C from the fabric | 2A (decision 2) |
| Which pairs: shared vertex, same piece within T in the pattern, marked spots | 2A, 9 |
| Push and stiffness, recomputed every iteration, fixed within it | 4 |
| Swept check, steps 1 to 6, look-ahead, 1% stop, iteration limit | 5 |
| No safe move means no move | 5 |
| Settle test unchanged | 5 (today's tests kept) |
| Modes: Normal 4, Fitting and Animation iterate while pairs are active; the largest limit applies | 5, 6 |
| Friction | 8 |
| Bad start scan | 9 |
| Resume with the floor F | 5 (floor), 10 |
| Rules: no panic, fixed order, scope timers, no cost where nothing touches, ported code in its own files | Global Constraints, 2B, 4, 5, 9, 11 |
| Porting list | 2A, 2B, 4, 5 (8 if needed) |
| Reading 1: baseline profile | 1 |
| Reading 2: tests near cloth | 3 |
| Reading 3: profile with contact | 11 |
| Test: cube corner fold, Normal and Fitting | 6 |
| Test: piece on piece on the floor | 5 |
| Test: stack of five keeps its order | 6 |
| Test: cloth-to-cloth pin | 7 |
| Test: grab toward cloth | 7 |
| Test: friction slope | 8 |
| Test: resume through the file format | 10 |
| Test: bad start, two pieces in one plane and a sheet folded through itself | 9 |
| Test: flat cloth at the finest particle distance in free fall | 2B |
| Test: no cloth near cloth gives today's positions | 2A |
| Test: pools of 1, 2 and 7 threads | 7 |
| Test: window test | 12 |
| Every scene test checks crossings after every step | 5 (`assert_clean_step`), 6 to 10 |
| When to come back to the owner | Stops S1 to S6 |
| Documents updated | 2A, 2B, 4, 5, 8 (README, provenance), 13 |

## Existing tests near cloth

The reading found these tests bringing cloth within the fabric thickness (2 mm) of cloth in some step. None is cut and none is changed ahead of a failure: in each, contact adds a push that the test's pass criteria do not exclude. A test below that fails in a later task comes back to the session with its failure; the session rules then whether its set-up or bound changes.

- seamwright-sim/src/solver/tests/cube.rs::a_piece_starting_inside_a_cube_is_pushed_out_without_exploding: keep. A piece pushed out of a solid still means the same; folds near the solid bring cloth near cloth.
- seamwright-sim/src/solver/tests/cube.rs::square_drapes_over_a_cube_and_settles: keep. A drape settling over a solid still means the same; contact only keeps its corner folds apart.
- seamwright-sim/src/solver/tests/cube.rs::the_fitting_and_animation_modes_drape_the_square_over_the_cube: keep. Same as the drape above.
- seamwright-sim/src/solver/tests/elements.rs::no_point_of_a_triangle_is_inside_the_cone_after_a_normal_drape: keep. The solid check is unchanged by cloth contact.
- seamwright-sim/src/solver/tests/elements.rs::no_point_of_a_triangle_is_inside_the_cube_after_a_normal_drape: keep. The solid check is unchanged by cloth contact.
- seamwright-sim/src/solver/tests/layers.rs::two_sheets_within_reach_find_pairs_in_their_first_step: keep. Written to find pairs.
- seamwright-sim/src/solver/tests/normal.rs::normal_drape_of_a_10_mm_mesh_over_the_cube_settles_outside_the_solid: keep. Settle and solid checks still mean the same.
- seamwright-sim/src/solver/tests/normal.rs::normal_drape_over_the_cube_settles_outside_the_solid: keep. Settle and solid checks still mean the same.
- seamwright-sim/src/solver/tests/normal.rs::normal_drape_over_the_sphere_settles_outside_the_solid: keep. Settle and solid checks still mean the same.
- seamwright-sim/src/solver/tests/parallel.rs::a_step_gives_the_same_positions_in_pools_of_one_two_and_seven_threads: keep. Bit-equal results in any pool must hold with contact on too.
- seamwright-sim/src/solver/tests/parallel.rs::two_solvers_sharing_the_pool_match_one_stepping_alone: keep. Same as above.
- seamwright-sim/src/solver/tests/pins.rs::a_cloth_pin_pulls_what_it_is_pinned_to: keep. A pin place sits one thickness (2 mm) off the target cloth, where the barrier is zero, so the pin still pulls as before.
- seamwright-sim/src/solver/tests/pins.rs::a_far_pin_brings_its_corner_across_and_the_cloth_settles: keep. The corner still crosses and settles; contact keeps the fold apart.
- seamwright-sim/src/solver/tests/pins.rs::a_pin_below_the_floor_holds_its_spot_on_the_floor: keep. The floor check is unchanged.
- seamwright-sim/src/solver/tests/pins.rs::a_pin_on_a_sphere_holds_its_spot_one_thickness_off_the_surface: keep. The solid check is unchanged.
- seamwright-sim/src/solver/tests/pins.rs::a_spot_pinned_to_its_own_piece_settles: keep. A spot pinned to its own piece still settles; the pin place is one thickness off the cloth.
- seamwright-sim/src/solver/tests/pins.rs::two_pieces_pinned_to_each_other_settle: keep. Still settles; contact keeps the two pieces from passing through each other.
- seamwright-sim/src/solver/tests/pull.rs::a_held_strength_of_zero_leaves_the_held_piece_as_if_there_were_no_pin: keep. Both scenes it compares have the same contact, so the comparison still holds.
- seamwright-sim/src/solver/tests/pull.rs::a_pin_across_a_square_dropped_flat_keeps_it_above_the_floor_in_fitting_mode: keep. The floor check is unchanged.
- seamwright-sim/src/solver/tests/pull.rs::a_pin_across_a_square_dropped_flat_keeps_it_above_the_floor_in_normal_mode: keep. The floor check is unchanged.
- seamwright-sim/src/solver/tests/pull.rs::a_pin_across_a_square_in_free_fall_does_not_move_its_centroid_in_normal_mode: keep. Contact forces between pairs sum to zero, so the centroid check still holds.
- seamwright-sim/src/solver/tests/pull.rs::a_pin_between_two_free_pieces_with_equal_strengths_pulls_both_toward_each_other: keep. The pull is unchanged; contact acts only within 2 mm.
- seamwright-sim/src/solver/tests/pull.rs::a_pin_to_a_point_in_space_ignores_its_target_strength: keep. Both scenes it compares have the same contact.
- seamwright-sim/src/solver/tests/pull.rs::a_square_hung_by_its_top_middle_with_its_left_middle_pinned_to_its_right_middle_settles: keep. Still settles; contact keeps the fold apart.
- seamwright-sim/src/solver/tests/pull.rs::a_square_pinned_centre_to_centre_to_one_below_it_stays_above_the_floor_in_normal_mode: keep. The floor check is unchanged.
- seamwright-sim/src/solver/tests/pull.rs::a_target_strength_of_zero_leaves_the_target_piece_as_if_there_were_no_pin: keep. Both scenes it compares have the same contact.
- seamwright-sim/src/solver/tests/pull.rs::a_ten_times_weaker_target_strength_moves_the_target_piece_less: keep. The ordering of the two moves still holds.
- seamwright-sim/src/solver/tests/pull.rs::two_squares_pinned_edge_to_edge_each_to_the_other_with_one_corner_held_settle: keep. Still settles.
- seamwright-sim/src/solver/tests/sphere.rs::sheet_drapes_over_a_sphere_and_settles: keep. A drape settling over a solid still means the same.
- seamwright-sim/src/solver/tests/stepping.rs::a_grab_pulls_its_vertex_toward_the_target: keep. The grab still pulls; one pair near the grabbed vertex.
- seamwright-ui/src/app/tests/drape.rs::timed_saving_while_simulating_saves_the_drape_and_keeps_running: keep. Saving and running on still mean the same.
- seamwright-ui/src/app/tests/drape_exit.rs::a_square_piece_at_30_mm_drapes_over_a_cube_in_fitting_mode_through_the_window: keep. A window drape over a solid still means the same.
- seamwright-ui/src/app/tests/drape_exit.rs::a_square_piece_drapes_over_a_cube_and_settles_through_the_window: keep. Same as above.
- seamwright-ui/src/control/tests/input.rs::a_button_stays_held_while_a_cloth_wait_is_unanswered: keep. The input check does not depend on the cloth shape.
- seamwright-ui/src/view3d/tests/pins.rs::a_pin_added_while_simulating_pulls_its_spot_to_the_pin: keep. The pin still pulls; its place is one thickness off the target.
