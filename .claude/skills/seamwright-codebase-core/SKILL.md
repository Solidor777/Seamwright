---
name: seamwright-codebase-core
description: Use before any substantive work in the Seamwright repository (reading, planning, implementing or reviewing code under src/, scripts/ or docs/design/). Entry point to Seamwright's codebase knowledge - the crate map, the engine invariants every change must keep, the gate pitfalls that cost time, the map from directories to domain skills and agents, and the procedure for creating or updating a domain skill when a crate appears or its seams change.
---

# Seamwright codebase: core

Seamwright is desktop software for drafting sewing patterns, sewing them virtually and draping them with cloth simulation. Rust, wgpu, egui. GPL-3.0.

This skill holds what a session would otherwise re-learn. It does not repeat the documents it points to. Read the document when you need the detail.

## Where the truth lives

| Need | Read |
|---|---|
| Invariants, crate layout, technology choices, testing rules | `docs/design/ARCHITECTURE.md` |
| What is planned, in order | `docs/PLAN.md` |
| What the product must be able to do | `docs/research/commercial-capabilities/manual-inventory.md` |
| Rules for agents, the gate list | `.claude/CLAUDE.md` |
| Studies of reference software and formats | `docs/research/` |

## Invariants every change keeps

1. Every built-in feature registers through the same registries a mod uses. No built-in reaches around a registry.
2. Only the interface crates depend on egui, eframe or a windowing crate. Engine crates run headless.
3. All document edits go through commands that the undo log records.
4. The flat 2D pattern is the rest state of the cloth. A draped shape is never used as a rest shape.
5. Objects refer to each other by stable id, never by array position.
6. Lengths are millimetres (64-bit) in the document; the solver uses SI and converts at its boundary. Every physical value states its unit.
7. Ported files keep their original licence header and get a README attribution line and a provenance entry in the same commit.
8. Source files never name proprietary software.
9. A command never declares what kind of edit it made. Derived stored data (the cloth) is kept in step by an after-edit rule that reads the edit from the transaction and runs inside every command edit.
10. Anything that runs beside the interface (the cloth worker) never edits a document. Its result is written by the document's pending edit, which the session calls before the next command's first edit, so a command always sees the run's result.
11. Scope timers stay in the source and are compiled out of every build without the Cargo feature `profile`. A timing question is answered with a profile (`seamwright-codebase-prof`).
12. A parallel loop's result does not depend on the number of workers: each task writes only its own slots, and anything summed is added afterwards by one thread in item order (`docs/design/ARCHITECTURE.md`, section 2).

## Crate map

The architecture document's crate table is the plan. This table records what exists; update it when a crate is created.

| Directory | Crate | State | Owning skill |
|---|---|---|---|
| `src/seamwright-prof/`, `tools/profile-viewer/` | `seamwright-prof`, and the page that shows a profile | scope timers (`group!`, `scope!`, `frame!`) recorded per thread and per frame in a build with the Cargo feature `profile` and compiled out of every other build, the text profile file, the viewer page | `seamwright-codebase-prof` |
| `src/seamwright-geom/` | `seamwright-geom` | curves, paths, offsets, intersection, side starts, fitting, reduction, triangulation, the 3D solids (cone, cuboid, capsule, sphere) | `seamwright-codebase-geom` |
| `src/seamwright-doc/` | `seamwright-doc` | document model, undo history, schema, messages, native format, fragments, the pattern model and its headless measurement, 3D point and rotation values, property groups, the scene module (the four primitive kinds, `solid_of`, the named-view kind), the view state (`view` module: the seven cameras, their poses, the display mode) and its entry in the project file, the cloth module (stored cloth and pins, the load check that drops a stale cloth) | `seamwright-codebase-doc` |
| `src/seamwright-cmd/` | `seamwright-cmd` | registries, mod interface, session, clipboard, built-in document mod (with the shared delete and its per-kind delete rules), pattern mod (creation, internal shapes, point and curve editing, delete rule, selection and lock, transforms, guides, copy and paste, drawing tools), scene mod (primitives, `scene.transform`, named views), after-edit rules and pending edits, the `control` module (control requests and answers, the call channel `ControlHandle` and `ControlQueue`, the JSON forms, the `RemoteServer` trait; `references/control-layer.md`) | `seamwright-codebase-cmd` |
| `src/seamwright-doc/src/pattern/`, `src/seamwright-cmd/src/builtin/pattern/`, `src/seamwright-ui/src/canvas/` | inside `seamwright-doc`, `seamwright-cmd` and `seamwright-ui` | pattern kinds, typed views, `PatternGeometry`, `measure`, every `pattern.*` command and tool, the pattern canvas (modes, selection, drags, snapping, guides, rulers, measure and walk) | `seamwright-codebase-pattern` |
| `src/seamwright-doc/src/scene/`, `src/seamwright-cmd/src/builtin/scene/`, `src/seamwright-render/src/view3d/`, `src/seamwright-ui/src/view3d/` | inside `seamwright-doc`, `seamwright-cmd`, `seamwright-render` and `seamwright-ui` | the primitive kinds and `solid_of`, named views, the scene mod and `scene.transform`, the 3D camera and its navigation, picking, gizmo and renderer, the 3D view panel and its six tools (and the object list, `src/seamwright-ui/src/object_list.rs`) | `seamwright-codebase-scene` |
| `src/seamwright-doc/src/sewing/`, `src/seamwright-doc/src/pattern/side.rs`, `src/seamwright-cmd/src/builtin/sewing/`, `src/seamwright-render/src/canvas/seams.rs`, `src/seamwright-sim/src/seams.rs`, `src/seamwright-sim/src/solver/ties.rs` | inside `seamwright-doc`, `seamwright-cmd`, `seamwright-render` and `seamwright-sim` | the seam kind and its sides, the sewing mod and its tools, seams drawn and picked, ties and the sewing phase of a run | `seamwright-codebase-sewing` |
| `src/seamwright-io/` | `seamwright-io` | skeleton | this skill |
| `src/seamwright-sim/` | `seamwright-sim` | piece meshing (spade), the CPU cloth solver (membrane, bending, contact with the primitives and of cloth with cloth, friction) in three modes, with its membrane assembly in tasks on `rayon`'s pool, the linear solve, contact pair search and swept check on a graphics card (wgpu), the registry of cloth solvers and the choice between them, the worker thread, the run control behind Simulate, the `sim.cloth` and `sim.pin` kinds in use, the after-edit rule that keeps stored cloth in step with edits | `seamwright-codebase-sim` |
| `src/seamwright-mcp/` | `seamwright-mcp` | the MCP server of the control layer: `McpServer` (a `RemoteServer`), the access key and origin checks, one tool per control function | `seamwright-codebase-mcp` |
| `src/seamwright-render/` | `seamwright-render` | canvas scene, picking, snapping, guide lines, overlay, GPU renderer, the 3D view renderer, the render thread that prepares its buffers, the camera maths (perspective and orthographic projection, orbit, pan, zoom, framing, pivots), picking and gizmo | `seamwright-codebase-render` |
| `src/seamwright-ui/` | `seamwright-ui` | application shell, property panel with property headings and unit lists, arithmetic in fields, preferences (with the Remote Control page), the control driver (simulated mouse and keys, named controls, Find point, pictures, waits), recovery interface, system clipboard, pattern canvas, transform panel, 3D view with its camera controls, top bars, object list, tool grids | `seamwright-codebase-ui` |
| `src/seamwright/` | `seamwright` | executable | `seamwright-codebase-ui` |

`skill-map.json` beside this file is the machine-readable form of the last column. The path hook reads it.

## Agents

| Agent | Use for |
|---|---|
| `seamwright-coder` | Implementing one task from an approved plan |
| `seamwright-spec-reviewer` | Checking a diff against its brief, fully |
| `seamwright-code-reviewer` | Bugs, security, conventions, simplification |

Each has an `-opus` twin for escalation. Each invokes this skill, then the domain skill for the directories it touches. Work outside their scope uses the global `sdd-*` agents.

## Gate pitfalls

- `pnpm gate:commit` runs on every commit through the git hook. Run it before committing to see failures early.
- Cargo builds and tests run as `node scripts/limited-cargo.mjs cargo <args>`: it sets the compile jobs and the test threads (`CARGO_BUILD_JOBS`, `RUST_TEST_THREADS`) to min(half the processors, the idle ones, at least 1), read at each start. The gate runner and `scripts/cargo-doc-strict.mjs` use it unless the `CI` variable is set, so the gate manifest keeps plain cargo commands that match CI. A bare `cargo test` is not limited. With the test filter `timed_` it first waits for a quiet machine (80 percent idle for 10 s) and exits 1 after 10 minutes without running them; the push tier runs the other tests with `--skip timed_`, and the `timed_` tests run only in CI (tier `ci-only` in the gate manifest) or by hand. The project rules say which tests carry the prefix.
- `docs/PLAN.md` body lines are headings or list items only, and common words fail the gate: "done", "complete", "merged", "resolved", "already", "was", "were", "because", "decision", "chosen", "why", "instead of". Phrase items as work still to do.
- A backticked token containing a slash in `docs/PLAN.md`, `docs/TODO.md`, the bug files or anything under `docs/design/` must be a path that exists. Name a planned crate without a path.
- The settings-privacy gate scans every tracked file under `.claude/`. Example emails and user paths pass only inside a fenced block.
- Rust test bodies go in sibling files. `#[cfg(test)] mod tests;` in the production file, body in `<stem>/tests.rs`.
- Every item, public or private, needs a doc comment, and every documented function needs a usage example (push tier).
- Commit trailers carry no session link. The identity gate rejects them.
- Files that must not be committed (sample projects, saved manual pages) go in `reference-samples/`; scratch output goes in `debug/dumps/`.
- `.claude/comment-scan-patterns.txt` is the single source of comment bans for the repository scan and the write-time hook. A label suffix ` (identifier)` or ` (case-sensitive)` selects what the entry applies to.
- The comment scan reads every string literal, declared identifier and file base name. Code never spells a tracking-document name as a literal; use the roles in `scripts/lib/tracking-docs.json`.
- The only exemption from the comment scan is an entry in `.claude/comment-scan-allowlist.toml` (a text, fixture or whole-test-file form, each needing the owner's approval). Splitting, joining or encoding a string to hide it from the scan is a defect.
- Every checker uses `scripts/lib/checker-harness.mjs`: a self-test, a ruleset ID beside the result, exit 2 on zero files.
- Temporary and scratch files go under `temp/` through `makeTempDir` in `scripts/lib/temp-dir.mjs` and are recycled with `trash`. The script tests' folders sit under `temp/script-tests/`, which the vitest global setup `scripts/lib/recycle-scratch.mjs` recycles (npm `trash`) when the run ends.
- A public Rust item named `test_*` or `*_for_test` fails `pnpm lint:test-seams` unless it sits under `#[cfg(test)]`.
- Scripts never call a permanent-delete API. A test in the script suite enforces it.
- Line 1 of every authored source file is the SPDX line (the block-comment form for `.css`, the HTML-comment form for `.svelte` and `.html`). A shebang line is not allowed on a covered file.
- `tools/` is one of the roots of the shared file list (`ROOTS` in `scripts/lib/gate-corpus.mjs`), the debug-code scan reads `src/` and `tools/`, and the script test run includes the tests under `tools/`.
- Ported files and bundled third-party assets are listed in `docs/PROVENANCE.md`. `package.json` and the Cargo package manifests declare `GPL-3.0-only`.
- Documentation claims follow `.claude/doc-truthfulness-rules.md`.

## Creating a domain skill

Create one when a crate is created, or when a directory gains enough structure that sessions keep re-reading it.

1. Name it `seamwright-codebase-<crate>` and create it under `.claude/skills/`.
2. Its description says when to load it: the directories it owns and the kinds of work.
3. Its body holds only what the code does not make obvious: the crate's seams (what other crates call, what it calls), its invariants, its gotchas, and where its tests and fixtures are. Point to files for structure; do not copy code.
4. Add the directory and skill name to `skill-map.json` and to the crate map above.
5. If the crate is large enough that the three agents need narrower context, create domain variants of the agents and list them in the Agents table.
6. Keep every `SKILL.md` under 20,000 characters. Move detail into reference files beside it.

## Keeping skills current

When a plan finishes, or an inline change alters a seam, invariant or gotcha, update the affected skill before the work is called complete. The spec reviewer confirms that the skill diff captures the change. A change that touches no subsystem knowledge needs no edit; say so in the report.
