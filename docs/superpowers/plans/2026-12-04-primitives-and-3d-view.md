# Primitives and the 3D View Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build part 3.1 of Milestone 3 as the approved design describes: cone, cube, capsule and sphere primitives saved in the document; a 3D view with a fixed camera, lit shapes, a ground grid, click picking and a move, rotate and scale gizmo; typed position, rotation, scale and sizes in the property panel; arithmetic in every number field; a unit dropdown per property kept in the layout; an object list panel sharing one selection; and one shared Delete command that each kind registers a delete rule with.

**Architecture:** `seamwright-geom` gains exact solids (`Solid`: a shape, a position, three rotation angles and a uniform scale) with a mesh at a tolerance, a ray hit and a bounding box. `seamwright-doc` gains two value types (`Value::Point3`, `Value::Rotation`), property groups on parameter schemas (`ParamGroup`), and a `scene` module with the four kind schemas and the map from an object to its `Solid`. `seamwright-cmd` gains delete rules on the registry, the shared `seamwright.delete` command, a `z` component on `seamwright.set_param`, and the built-in `SceneMod` (namespace `scene`) with the add commands, the internal `scene.transform` and the `scene.objects` panel. `seamwright-render` gains a `view3d` module: the fixed camera, picking, the gizmo's hit testing and drag maths as pure functions, and a wgpu renderer with a depth buffer. `seamwright-ui` gains the arithmetic evaluator, the 3D point and rotation editors, property headings with a unit dropdown whose choices live in the layouts file, the 3D view panel (`view3d.main`) with its gizmo mode commands, and the object list panel.

**Tech Stack:** Rust, glam 0.34 (`DVec3`, `DMat3`, `DMat4`, `EulerRot`), wgpu 30, egui 0.37 with egui-wgpu paint callbacks and egui_kittest for whole-window tests. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-04-primitives-and-3d-view-design.md` (approved). The owner's own words: `temp/m3-1-run/user-words.md`.

**Execution method:** parallel (parallel-subagent-development)

## Model/Effort directives

Plan written by sdd-plan-writer-opus. Execution method: parallel (parallel-subagent-development). Builders: seamwright-coder (escalation seamwright-coder-opus). Reviews: seamwright-spec-reviewer and seamwright-code-reviewer as a pair, per review group. Final whole-branch review: sdd-final-reviewer. Never set model or effort on a dispatch.
Loop owner: the main session runs the dispatch loop, as in the earlier parallel runs of this project.


## Buddy-check directives

High-risk signals present: file-format changes (Tasks 2 and 12) and public interface changes (Tasks 2, 3, 5, 7, 9, 11, 12). The owner delegated plan approval and execution to the main session, so no two-reviewer check is run; each review group keeps the paired spec and code reviewers, and the final whole-branch review covers the format and interface changes. The offer is recorded in the run report for the owner.

## Owner-delegated rulings on the plan

- `Gizmo::drag` takes the pointer movement as one `GizmoPointer { from, to, step }` value, so its signature stays within the lint limit of seven arguments without a suppression.
- The 3D view adds to the selection with Shift-click, matching the 2D canvas; the design's "Ctrl-click ... matching the 2D canvas" names the wrong key, and matching the canvas is its intent. The object list keeps Ctrl-click to add or remove and Shift-click for a range, as the design states.

## Owner rulings during the run

These change Task 14 and the tasks after it. The user's words are in the run's user's-words file, items 11 to 13 of part 1.

- The Tools menu holds one "Transform" submenu, not a gizmo section of three commands, so the menu stays one column at 800 by 600. The submenu holds the Transform Tool toggle, then Move, Rotate and Scale.
- The transform gizmo is a tool: `view3d.transform_tool` ("Transform Tool", a Check mark that is true while the tool is on, no default shortcut) turns it on and off. The mode commands `view3d.gizmo_move`, `view3d.gizmo_rotate` and `view3d.gizmo_scale` (G, T, S, Choice marks) set the mode and turn the tool on. Escape with no drag running turns it off; Escape during a drag cancels the drag. The gizmo shows only while the tool is on and the selection holds a primitive. Move is the mode at start; the tool is off at start.
- The shared row of icon buttons under the menu bar holds New, Open, Save, Undo, Redo, Command palette and Preferences only. Each panel can have its own row of icon buttons, drawn by the shell at the top of the panel's pane, above its view. The 3D view's row holds the four Add Primitive buttons, then the Transform Tool button with a dropdown of Move, Rotate and Scale. The 2D canvas has no row yet. `UiRegistrar` gains the registration of a button in a panel's row and of a button's dropdown; the builder names the exact signatures in its report, and mods use the same calls.
- Later ruling, built by Task 14A on top of Task 14: each panel's buttons sit in a vertical grid of two columns along the panel's outer edge (the 3D view's left edge, the 2D canvas's right edge), not a row across its top. The 2D canvas's grid holds icon buttons for the drafting tools and the point-adding commands.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The owner asked for part 3.1 to be built as the approved design describes, no more and no less. No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Before starting, load the skill `seamwright-codebase-core` and the skill of every folder the task writes: `seamwright-codebase-geom` (`src/seamwright-geom/`), `seamwright-codebase-doc` (`src/seamwright-doc/`), `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-pattern` (`src/seamwright-doc/src/pattern/`, `src/seamwright-cmd/src/builtin/pattern/`, `src/seamwright-ui/src/canvas/`), `seamwright-codebase-render` (`src/seamwright-render/`), `seamwright-codebase-ui` (`src/seamwright-ui/`). Before using an egui or egui-wgpu API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` before each commit (the git hook runs it too; run it yourself first). `pnpm gate:push` at the end of the plan (Task 17). Never `--no-verify`.
- No lint suppression (`#[allow]`, `#[expect]`) without the owner's per-instance approval; dead code is never approved. If a gate can only pass with a suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs`, stop and report.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block (`pnpm docs:check-rust-examples`).
- Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside `mod.rs`), never inline. No public item named like a test helper outside `#[cfg(test)]`.
- Code files stay under 5,000 lines. A file that would pass it stops the lane.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, spec, part, milestone or date references; no history narration; no names of proprietary software. A module's doc is an inner `//!` comment, never an outer doc on the `mod` item. State the unit of every physical value (millimetres, radians, pixels). Cite the source of each algorithm.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only` (the WGSL file included, in the same `//` form).
- Only `seamwright-ui` and `seamwright` may depend on egui or a windowing crate; `seamwright-geom`, `seamwright-doc`, `seamwright-cmd` and `seamwright-render` stay free of them (`pnpm lint:crate-deps`).
- User-visible text is keyed. A fixed interface string is a `Text` variant: one row in `define_texts!` in `src/seamwright-ui/src/strings.rs` (doc comment, variant, key) plus one line in `src/seamwright-ui/strings/en.json`. Engine text (kind, parameter, command, choice, panel and property labels, messages) has an English fallback in its definition and a line in `en.json` under its derived key (`kind.<id>`, `param.kind.<kind>.<param>`, `param.command.<command>.<param>`, `choice.command.<command>.<param>.<option>`, `command.<id>`, `panel.<id>`, `property.<group id>`, `message.<key>`). `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key.
- No permanent deletion anywhere: `trash`, never `rm`.
- Cross-platform: Windows, macOS and Linux. No path separators or OS-specific folders in code. GPU code uses only what the software adapters CI installs provide: one sample, a `Depth32Float` depth buffer, no optional features. No test is skipped on CI.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- World space: millimetres, right-handed, Y up, ground at Y = 0. Rotation is three angles in radians applied about world X, then world Y, then world Z: the matrix is `Rz(z) · Ry(y) · Rx(x)`.
- Public interface changes are limited to the ones this plan names in Interfaces blocks. The owner approved the design and gave the main session authority to approve this plan; that approval covers the interfaces named here and nothing else. A task that needs another public item stops and reports.
- Each task runs in its own git worktree with its own cargo build folder and merges with `--no-ff`.
- Commit each task's work as one commit (or one per step where a step says so) with the message the task gives, ending with the attribution lines the session's system reminder gives.

## Review Focus

The five inputs the design implies but its test list does not exercise, most likely first. Each has a test in the task that owns the code.

1. A selection mixing a piece and a primitive is deleted: both go, in one undo step, and undo brings both back. Test: Task 9, `delete_removes_a_piece_and_a_primitive_in_one_undo_step`.
2. A capsule's X box is dragged until its radius would pass half its height: the height stays at least twice the radius, so the shape stays a capsule. Test: Task 6, `scaling_a_capsule_radius_keeps_its_height_at_least_twice_the_radius`.
3. Two primitives are selected and rotated: each one's position turns about the selection centre as well as its rotation. Test: Task 6, `rotating_two_primitives_turns_their_positions_about_the_selection_centre`.
4. Text that does not evaluate (`12+`) is committed in a number field: it stays in the field in the error colour, nothing is written, and fixing it and pressing Enter writes the value. Test: Task 10, `invalid_arithmetic_stays_in_the_error_colour_and_writes_nothing`.
5. A layouts file written before unit choices existed (version 1) is read: it loads with no unit overrides and stays writable. Test: Task 12, `a_version_one_layouts_file_loads_with_no_unit_overrides`.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-geom/src/solid/mod.rs` (new) | `Solid`, `SolidShape`, `Ray3`, `Aabb3`, `TriMesh`, `rotation_matrix`, `rotation_angles` | 1 |
| `src/seamwright-geom/src/solid/mesh.rs`, `hit.rs` (new) | meshing at a tolerance; closed-form ray hits | 1 |
| `src/seamwright-doc/src/value.rs`, `schema.rs`, `native/values.rs` | `Value::Point3`, `Value::Rotation`, their parameter types and file forms; `ParamGroup` | 2, 3 |
| `src/seamwright-doc/src/pattern/kinds.rs` | the pattern kinds' property groups | 3 |
| `src/seamwright-doc/src/scene/mod.rs` (new) | the four primitive kind schemas, `solid_of`, `default_values`, `placement_values` | 8 |
| `src/seamwright-cmd/src/registry.rs` | refusal of ungrouped schemas; delete rules | 3, 5 |
| `src/seamwright-cmd/src/delete.rs` (new) | `DeleteRule` and its function types | 5 |
| `src/seamwright-cmd/src/builtin/delete.rs` (new) | the shared `seamwright.delete` command | 5 |
| `src/seamwright-cmd/src/builtin/document.rs` | `set_param` components `z` and rotation angles; registers the shared delete | 4, 5 |
| `src/seamwright-cmd/src/builtin/pattern/delete.rs` | the pattern delete rule (was a command) | 5 |
| `src/seamwright-cmd/src/builtin/scene/mod.rs` (new) | `SceneMod`: add commands, `scene.transform`, delete rule, `scene.objects` panel | 9 |
| `src/seamwright-render/src/view3d/mod.rs`, `camera.rs`, `pick.rs`, `gizmo.rs` (new) | fixed camera, picking, gizmo hit testing and drag maths | 6 |
| `src/seamwright-render/src/view3d/gpu/mod.rs`, `view3d.wgsl` (new) | the 3D renderer with a depth buffer | 7 |
| `src/seamwright-render/src/canvas/gpu/mod.rs` | the canvas pipelines accept the pass's depth format | 7 |
| `src/seamwright-ui/src/arithmetic.rs` (new) | the one arithmetic evaluator | 10 |
| `src/seamwright-ui/src/editors.rs` | arithmetic in number fields; 3D point and rotation editors | 2, 10, 11 |
| `src/seamwright-ui/src/property_heading.rs` (new) | the property heading with its unit dropdown | 11, 12 |
| `src/seamwright-ui/src/unit_overrides.rs` (new) | unit choices by scope and property, and their JSON form | 12 |
| `src/seamwright-ui/src/dock.rs`, `settings_file.rs` | unit choices kept with each layout; per-file settings version | 12 |
| `src/seamwright-ui/src/view3d/` (new) | `View3dMod`, `View3dUiMod`, the 3D view panel, its paint callback and gizmo input | 13, 14 |
| `src/seamwright-ui/src/object_list.rs`, `scene_ui_mod.rs` (new) | the object list panel and the interface mod of `scene` | 15 |
| `src/seamwright-ui/src/sections.rs`, `menu_skeleton.rs`, `builtin_tree.rs`, `shell_ui_mod.rs`, `icons.rs` | Add Primitive submenu, gizmo section, toolbar buttons and icons | 9, 14 |
| `src/seamwright-ui/src/app/tests/exit_cases/scene.rs`, `view3d.rs` (new) | exit rows of the new commands and the new side panel | 9, 14 |
| `src/seamwright-ui/src/app/tests/primitives.rs` (new) | the design's interface test and exit check | 16 |
| `.claude/skills/seamwright-codebase-scene/SKILL.md` (new) | the scene domain skill | 17 |

## Lanes

Each lane runs in its own git worktree, builds with its own cargo target folder, and merges with `--no-ff`. The project instruction file (`.claude/CLAUDE.md`) has no Shared resources section, and no task needs an editor, device or test database, so no task holds a one-at-a-time resource. The GPU tests use the software adapter in each worktree's own process; they share nothing.

Phases: Phase 1 is Tasks 1, 2, 3 and 6. Phase 2 is Tasks 4, 5, 7 and 8. Phase 3 is Tasks 9 to 12. Phase 4 is Tasks 13 to 15. Phase 5 is Tasks 16 and 17. A group marked "phase end" is reviewed at the end of the phase in which its last task lands: G1 (T1, T6) at the end of Phase 1, G4 (T7) at the end of Phase 2, G5 (T8, T9) and G6 (T10 to T12) at the end of Phase 3, G7 (T13 to T15) at the end of Phase 4.

Task 2 and Task 3 may have to touch files the compiler names beyond their Files blocks (a match on `Value` or `ParamType` that gains arms; a doc example that registers parameters); they are ordered so that no other task runs on those crates' shared files at the same time, and each reports every extra file it wrote.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Exact solids | `src/seamwright-geom/src/solid/`, `src/seamwright-geom/src/lib.rs` | none | none | G1 | phase end | no |
| T2 3D point and rotation values | `src/seamwright-doc/src/value.rs`, `src/seamwright-doc/src/value/tests.rs`, `src/seamwright-doc/src/schema.rs`, `src/seamwright-doc/src/schema/tests.rs`, `src/seamwright-doc/src/native/values.rs`, `src/seamwright-doc/src/native/tests/round_trip.rs`, `src/seamwright-doc/src/native/tests/robustness.rs`, `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/src/strings/tests.rs` | none | none | G2 | on landing | no |
| T3 Property groups on every schema | `src/seamwright-doc/src/schema.rs`, `src/seamwright-doc/src/schema/tests.rs`, `src/seamwright-doc/src/lib.rs`, `src/seamwright-doc/src/fixtures.rs`, `src/seamwright-doc/src/pattern/kinds.rs`, `src/seamwright-doc/src/pattern/kinds/tests.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/tool.rs`, `src/seamwright-cmd/src/fixtures.rs`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/pattern/` (the files that build a schema), `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/src/strings/tests.rs`, `src/seamwright-ui/strings/en.json` | none | T2 | G2 | on landing | no |
| T4 Set one coordinate of a 3D point or one angle of a rotation | `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`, `src/seamwright-ui/strings/en.json` | none | T3 | G3 | on landing | no |
| T5 The shared Delete command | `src/seamwright-cmd/src/delete.rs`, `src/seamwright-cmd/src/lib.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-cmd/src/builtin/delete.rs`, `src/seamwright-cmd/src/builtin/delete/tests.rs`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/mod.rs`, `src/seamwright-cmd/src/builtin/pattern/delete.rs`, `src/seamwright-cmd/src/builtin/pattern/delete/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/mod.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/canvas/drag.rs`, `src/seamwright-ui/src/canvas/tests/delete.rs`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `src/seamwright-ui/src/app/tests/exit_cases/shell.rs`, `src/seamwright-ui/src/app/tests/menus.rs`, `src/seamwright-ui/strings/en.json` | none | T4 | G3 | on landing | yes |
| T6 Camera, picking and gizmo maths | `src/seamwright-render/src/lib.rs`, `src/seamwright-render/src/view3d/mod.rs`, `src/seamwright-render/src/view3d/camera.rs`, `src/seamwright-render/src/view3d/camera/tests.rs`, `src/seamwright-render/src/view3d/pick.rs`, `src/seamwright-render/src/view3d/pick/tests.rs`, `src/seamwright-render/src/view3d/gizmo.rs`, `src/seamwright-render/src/view3d/gizmo/tests.rs` | none | T1 | G1 | phase end | no |
| T7 The 3D renderer | `src/seamwright-render/src/view3d/mod.rs`, `src/seamwright-render/src/view3d/gpu/`, `src/seamwright-render/src/fixtures.rs`, `src/seamwright-render/src/canvas/gpu/mod.rs`, `src/seamwright-render/src/canvas/gpu/tests.rs`, `src/seamwright-ui/src/canvas/paint.rs`, `src/seamwright-ui/src/gpu.rs` | none | T6 | G4 | phase end | no |
| T8 Primitive kinds in the document | `src/seamwright-doc/src/scene/mod.rs`, `src/seamwright-doc/src/scene/tests.rs`, `src/seamwright-doc/src/lib.rs` | none | T1, T3 | G5 | phase end | no |
| T9 The scene mod, its menu and toolbar | `src/seamwright-cmd/src/builtin/scene/mod.rs`, `src/seamwright-cmd/src/builtin/scene/tests.rs`, `src/seamwright-cmd/src/builtin/mod.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/app/tests/exit_cases/scene.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`, `src/seamwright-ui/src/app/tests/toolbar.rs` | none | T5, T8 | G5 | phase end | no |
| T10 Arithmetic in number fields | `src/seamwright-ui/src/arithmetic.rs`, `src/seamwright-ui/src/arithmetic/tests.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/canvas/snapping.rs`, `src/seamwright-ui/src/canvas/tests/snapping.rs`, `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs`, `src/seamwright-ui/strings/en.json` | none | T9 | G6 | phase end | no |
| T11 3D point and rotation editors and property headings | `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/property_heading.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/properties.rs`, `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/tool_bar.rs`, `src/seamwright-ui/src/tool_bar/tests.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json` | none | T10, T4 | G6 | phase end | no |
| T12 A unit dropdown per property, kept in the layout | `src/seamwright-ui/src/unit_overrides.rs`, `src/seamwright-ui/src/unit_overrides/tests.rs`, `src/seamwright-ui/src/property_heading.rs`, `src/seamwright-ui/src/settings_file.rs`, `src/seamwright-ui/src/settings_file/tests.rs`, `src/seamwright-ui/src/dock.rs`, `src/seamwright-ui/src/dock/tests.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/properties.rs`, `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/tool_bar.rs`, `src/seamwright-ui/src/canvas/transform_panel.rs`, `src/seamwright-ui/src/canvas/tests/transform_panel.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/app/tests/layouts.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, and every other caller of `SettingsFile::new` | none | T11 | G6 | phase end | no |
| T13 The 3D view panel: drawing and picking | `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/paint.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/src/view3d/tests/picking.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/gpu.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/layouts.rs` | none | T7, T12 | G7 | phase end | no |
| T14 The transform gizmo in the 3D view | `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs` | none | T13 | G7 | phase end | no |
| T15 The object list panel | `src/seamwright-ui/src/object_list.rs`, `src/seamwright-ui/src/object_list/tests.rs`, `src/seamwright-ui/src/scene_ui_mod.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json` | none | T14 | G7 | phase end | no |
| T16 The interface test and the exit check | `src/seamwright-ui/src/app/tests/primitives.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/fixtures.rs` | none | T15 | G8 | on landing | no |
| T17 Skills and tracking documents | `.claude/skills/seamwright-codebase-scene/SKILL.md`, `.claude/skills/seamwright-codebase-core/`, `.claude/skills/seamwright-codebase-geom/SKILL.md`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-ui/`, `.claude/skills/seamwright-codebase-pattern/`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` | none | T16 | G8 | on landing | no |

Why the waits: T2 and T3 both edit `schema.rs`, `strings.rs`; T3, T4 and T5 all edit `document.rs` and `en.json`; T5 and T9 both edit `builtin/mod.rs`; every task from T9 to T15 adds lines to `en.json` and most to `strings.rs`; T10, T11 and T12 all edit `editors.rs` or `properties.rs`; T6 and T7 both edit `view3d/mod.rs`; T7 and T13 both edit `gpu.rs`; T13, T14 and T15 edit `app.rs`, `view3d/` or `fixtures.rs`; T8 needs the `Solid` of T1 and the `ParamGroup` of T3; T11 needs the `z` component of T4. T1, T2 and T6 run beside each other; T6 and T7 run beside T3, T4 and T5; T8 runs beside T4 and T5.

| Stop | Where | Kind |
|---|---|---|
| A gate passes only with a lint suppression, a new dependency, an allowlist entry (comment scan, file size) or an edit to `scripts/check-identity.mjs` | any task | stops this lane |
| A code file would pass 5,000 lines | any task | stops this lane |
| The software adapter offers no `Depth32Float` render attachment, so the offscreen depth test cannot run | T7, Step 3 | stops this lane |
| egui-wgpu 0.37 gives a paint callback's render pass no depth attachment when `NativeOptions::depth_buffer` is 32, or one of a format other than `Depth32Float` | T13, Step 1 | stops this lane |
| egui 0.37's `DragValue` gives its caller no way to learn the text its parser refused | T10, Step 4 | stops this lane |
| A menu or submenu spills into columns at 800 by 600 pixels (shortening it changes the approved menu tree) | T9, Step 7; T14, Step 5 | stops this lane |
| The headless shell fixture cannot deliver a pointer click or drag at a chosen point of the 3D view panel | T13, Step 2 | stops this lane |
| The exit check finds a primitive that does not reopen unchanged and the cause is outside this plan's files | T16, Step 3 | stops this lane |

---

### Task 1: Exact solids in the geometry crate

The owner asked for cone, cube, capsule and sphere primitives whose collision shape is the shape drawn. This task delivers the four shapes as exact solids in `seamwright-geom`: their sizes plus a placement, a triangle mesh for drawing at a stated tolerance, a ray hit for picking, and a bounding box. Nothing uses them yet.

**Files:**
- Create: `src/seamwright-geom/src/solid/mod.rs` (types, constructor, rotation functions, bounds)
- Create: `src/seamwright-geom/src/solid/mesh.rs` (meshing), `src/seamwright-geom/src/solid/hit.rs` (ray hits)
- Modify: `src/seamwright-geom/src/lib.rs` (`mod solid;` and the re-exports below; update the crate doc's first line only if it no longer describes the crate)
- Test: `src/seamwright-geom/src/solid/tests.rs` (all tests of the three files, through the public items)

**Interfaces:**
- Consumes: `glam::{DVec3, DMat3, DMat4, EulerRot}`; `GeomError` (`NonFinite`, `InvalidParameter { what }`).
- Produces (all public, re-exported at the crate root):

```rust
pub struct Ray3 { pub origin: DVec3, pub dir: DVec3 }      // dir has length 1
impl Ray3 {
    pub fn new(origin: DVec3, dir: DVec3) -> Result<Ray3, GeomError>; // normalises dir; NonFinite, or InvalidParameter for a zero dir
    pub fn at(&self, t: f64) -> DVec3;                                  // origin + t * dir
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb3 { pub min: DVec3, pub max: DVec3 }
impl Aabb3 {
    pub fn centre(&self) -> DVec3;
    pub fn union(&self, other: &Aabb3) -> Aabb3;
    pub fn contains(&self, point: DVec3, tolerance: f64) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SolidShape {
    Cone { radius: f64, height: f64 },               // base disc centred on the local origin in y = 0, apex at (0, height, 0)
    Cuboid { width: f64, height: f64, depth: f64 },  // x in [-w/2, w/2], y in [0, h], z in [-d/2, d/2]
    Capsule { radius: f64, height: f64 },            // centred on the local origin, axis along y, end to end height
    Sphere { radius: f64 },                          // centred on the local origin
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid { /* private: shape, position, rotation, scale */ }
impl Solid {
    pub fn new(shape: SolidShape, position: DVec3, rotation: DVec3, scale: f64) -> Result<Solid, GeomError>;
    pub fn shape(&self) -> SolidShape;
    pub fn position(&self) -> DVec3;   // millimetres
    pub fn rotation(&self) -> DVec3;   // radians about world X, then Y, then Z
    pub fn scale(&self) -> f64;        // uniform ratio
    pub fn to_world(&self) -> DMat4;   // translation(position) * rotation_matrix(rotation) * uniform scale
    pub fn mesh(&self, tolerance: f64) -> TriMesh;  // tolerance in world millimetres
    pub fn ray_hit(&self, ray: &Ray3) -> Option<f64>;
    pub fn bounds(&self) -> Aabb3;
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriMesh { pub positions: Vec<DVec3>, pub normals: Vec<DVec3>, pub indices: Vec<u32> } // world space; one unit outward normal per position; counter-clockwise from outside
pub fn rotation_matrix(angles: DVec3) -> DMat3;   // Rz(angles.z) * Ry(angles.y) * Rx(angles.x)
pub fn rotation_angles(matrix: DMat3) -> DVec3;    // inverse of rotation_matrix: y in [-pi/2, pi/2], x and z in (-pi, pi]
```

Rules the code must keep:
- `Solid::new` refuses a non-finite number (`NonFinite`) and a size or scale that is not positive (`InvalidParameter`). A capsule whose height is below twice its radius is accepted; its geometry (mesh, hit, bounds) uses the height `max(height, 2 * radius)`, a sphere of that radius, so a typed height never makes a shape that cannot be drawn. Say so in the `Capsule` doc.
- `rotation_matrix` is `DMat3::from_euler(EulerRot::ZYX, angles.z, angles.y, angles.x)` (glam's `ZYX` order builds `Rz * Ry * Rx`); `rotation_angles` is `to_euler(EulerRot::ZYX)` with the three results put back in x, y, z order. At `|y| = pi/2` the split between x and z is not unique; any angles whose matrix equals the input are correct.
- `ray_hit` returns the smallest `t >= 0` at which the ray meets the surface (from outside: the entry point; from inside: the exit point), in the units of the ray, computed in closed form: the ray is taken into the local frame by the inverse placement (which keeps `t` because the scale is uniform and the direction is divided by it), then sphere: the quadratic; cuboid: the slab test; capsule: the side cylinder between the end centres and the two end spheres; cone: the side cone quadratic limited to `0 <= y <= height` and the base disc. Source: the standard ray-quadric and slab intersections (Kay and Kajiya 1986 for the slabs).
- `mesh` places every vertex on the exact surface (to rounding) and chooses the number of segments around each circle as the smallest `n >= 8` whose chord sagitta `r * scale * (1 - cos(pi / n))` is at most `tolerance`, and the same rule for the rings of a sphere and the capsule ends, so no point of a triangle is farther than `tolerance` from the surface. Flat faces (cuboid sides, cone base) get flat normals; curved faces get the exact surface normal at each vertex.
- `bounds` is exact: the eight transformed corners for a cuboid; centre plus or minus `radius * scale` for a sphere; the two end centres plus or minus `radius * scale` for a capsule; for a cone, the union of the apex point and the base circle's box, whose half extent along world axis `i` is `r * sqrt(1 - n_i^2)` for the world base normal `n`.
- No function panics on caller data.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-geom/src/solid/tests.rs`. The tests hold their own exact surface distance for each shape (a test-only function `surface_distance(solid: &Solid, point: DVec3) -> f64` written from the closed-form signed distance of each shape) and use `crate::fixtures::assert_close`.

```rust
#[test]
fn rotation_applies_x_then_y_then_z_about_world_axes() {
    // Rx(90°) takes +Y to +Z; Ry(90°) then takes +Z to +X.
    let m = rotation_matrix(DVec3::new(FRAC_PI_2, FRAC_PI_2, 0.0));
    let turned = m * DVec3::Y;
    assert!((turned - DVec3::X).length() < 1e-12);
}

#[test]
fn rotation_angles_invert_rotation_matrix() {
    for x in [-3.0, -1.0, 0.0, 0.5, 2.5] {
        for y in [-1.5, -0.7, 0.0, 0.3, 1.5] {
            for z in [-2.0, 0.0, 1.0, 3.0] {
                let angles = DVec3::new(x, y, z);
                let back = rotation_angles(rotation_matrix(angles));
                assert!((back - angles).length() < 1e-9, "{angles} gave {back}");
            }
        }
    }
}

#[test]
fn rotation_angles_at_gimbal_lock_rebuild_the_same_matrix() {
    let m = rotation_matrix(DVec3::new(0.4, FRAC_PI_2, 0.9));
    let rebuilt = rotation_matrix(rotation_angles(m));
    assert!((rebuilt - m).abs().to_cols_array().iter().all(|d| *d < 1e-9));
}

#[test]
fn a_solid_refuses_non_positive_sizes_and_non_finite_input() {
    let cube = SolidShape::Cuboid { width: 0.0, height: 1.0, depth: 1.0 };
    assert!(Solid::new(cube, DVec3::ZERO, DVec3::ZERO, 1.0).is_err());
    let sphere = SolidShape::Sphere { radius: 1.0 };
    assert!(Solid::new(sphere, DVec3::ZERO, DVec3::ZERO, 0.0).is_err());
    assert!(Solid::new(sphere, DVec3::new(f64::NAN, 0.0, 0.0), DVec3::ZERO, 1.0).is_err());
}

#[test]
fn ray_hits_match_closed_form_distances() {
    let toward = |y: f64| Ray3::new(DVec3::new(0.0, y, 1000.0), DVec3::NEG_Z).unwrap();
    let sphere = Solid::new(SolidShape::Sphere { radius: 150.0 }, DVec3::new(0.0, 150.0, 0.0), DVec3::ZERO, 1.0).unwrap();
    assert_close(sphere.ray_hit(&toward(150.0)).unwrap(), 850.0, 1e-9);
    let cube = Solid::new(SolidShape::Cuboid { width: 200.0, height: 200.0, depth: 200.0 }, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    assert_close(cube.ray_hit(&toward(100.0)).unwrap(), 900.0, 1e-9);
    let cone = Solid::new(SolidShape::Cone { radius: 150.0, height: 300.0 }, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    assert_close(cone.ray_hit(&toward(150.0)).unwrap(), 925.0, 1e-9);
    let capsule = Solid::new(SolidShape::Capsule { radius: 100.0, height: 400.0 }, DVec3::new(0.0, 200.0, 0.0), DVec3::ZERO, 1.0).unwrap();
    assert_close(capsule.ray_hit(&toward(200.0)).unwrap(), 900.0, 1e-9);
    let down = Ray3::new(DVec3::new(0.0, 1000.0, 0.0), DVec3::NEG_Y).unwrap();
    assert_close(capsule.ray_hit(&down).unwrap(), 600.0, 1e-9);
    assert_eq!(sphere.ray_hit(&toward(1000.0)), None);
}

#[test]
fn ray_hits_follow_rotation_and_scale() {
    let toward = Ray3::new(DVec3::new(0.0, 100.0, 1000.0), DVec3::NEG_Z).unwrap();
    let turned = Solid::new(SolidShape::Cuboid { width: 200.0, height: 200.0, depth: 200.0 }, DVec3::ZERO, DVec3::new(0.0, FRAC_PI_4, 0.0), 1.0).unwrap();
    assert_close(turned.ray_hit(&toward).unwrap(), 1000.0 - 100.0 * SQRT_2, 1e-9);
    let doubled = Solid::new(SolidShape::Sphere { radius: 150.0 }, DVec3::ZERO, DVec3::ZERO, 2.0).unwrap();
    let level = Ray3::new(DVec3::new(0.0, 0.0, 1000.0), DVec3::NEG_Z).unwrap();
    assert_close(doubled.ray_hit(&level).unwrap(), 700.0, 1e-9);
}

#[test]
fn each_mesh_lies_on_its_surface_within_the_tolerance() {
    // For each of the four shapes, placed at (10, 20, 30), rotated (0.3, -0.5, 1.1) and scaled 1.5:
    // every vertex is within 1e-9 mm of the surface, every triangle centroid within the
    // tolerance (0.5 mm), and every normal has length 1 and points away from the shape's centre
    // of bounds.
}

#[test]
fn a_finer_tolerance_gives_more_triangles() {
    // The sphere's mesh at 0.1 mm has more indices than at 1 mm.
}

#[test]
fn bounds_are_exact_and_hold_the_mesh() {
    let sphere = Solid::new(SolidShape::Sphere { radius: 150.0 }, DVec3::new(0.0, 150.0, 0.0), DVec3::ZERO, 1.0).unwrap();
    assert_eq!(sphere.bounds(), Aabb3 { min: DVec3::new(-150.0, 0.0, -150.0), max: DVec3::new(150.0, 300.0, 150.0) });
    let cone = Solid::new(SolidShape::Cone { radius: 150.0, height: 300.0 }, DVec3::ZERO, DVec3::new(FRAC_PI_2, 0.0, 0.0), 1.0).unwrap();
    let b = cone.bounds();
    assert!((b.min - DVec3::new(-150.0, -150.0, 0.0)).length() < 1e-9);
    assert!((b.max - DVec3::new(150.0, 150.0, 300.0)).length() < 1e-9);
    // And for every shape of the mesh test: every mesh vertex is inside bounds() within 1e-9 mm.
}

#[test]
fn a_short_capsule_is_a_sphere_of_its_radius() {
    let short = Solid::new(SolidShape::Capsule { radius: 100.0, height: 50.0 }, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    assert_eq!(short.bounds(), Aabb3 { min: DVec3::splat(-100.0), max: DVec3::splat(100.0) });
}
```

The two tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-geom solid`. Expected: compile errors naming `Solid`, `Ray3`, `rotation_matrix`.
- [ ] **Step 3: Implement** the Interfaces block in `solid/mod.rs`, `solid/mesh.rs` and `solid/hit.rs`, and the re-exports in `lib.rs`. Every public item gets a doc comment with its units and a `# Examples` block.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-geom` then `cargo test -p seamwright-geom --doc`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-geom --all-targets -- -D warnings` and `cargo clippy -p seamwright-geom --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add exact cone, cuboid, capsule and sphere solids with meshes, ray hits and bounds".

---

### Task 2: 3D point and rotation values in the document

The owner asked for primitives whose position and rotation are typed and saved. This task delivers the two value types the design names: a 3D point (three millimetre coordinates) and a rotation (three angles in radians), as parameter types, list items and native file forms, with the interface crate's matches and texts kept whole.

**Files:**
- Modify: `src/seamwright-doc/src/value.rs` (two `Value` variants, their `type_name`)
- Modify: `src/seamwright-doc/src/schema.rs` (two `ParamType` variants; `check`, `unit`, the accepted list item types, the `value_type_name` match)
- Modify: `src/seamwright-doc/src/native/values.rs` (the two one-key forms, written and read)
- Modify: `src/seamwright-ui/src/editors.rs` (the new types show read-only in `show_field`; list items of the new types in `list_item_text` and `parse_list_item`)
- Modify: `src/seamwright-ui/src/strings.rs` (`Strings::message` formats the new values)
- Test: `src/seamwright-doc/src/value/tests.rs`, `src/seamwright-doc/src/schema/tests.rs`, `src/seamwright-doc/src/native/tests/round_trip.rs`, `src/seamwright-doc/src/native/tests/robustness.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/strings/tests.rs`
- Any other file in which `cargo build --workspace --all-targets` reports a non-exhaustive match on `Value` or `ParamType`: add the arms there and list the file in the report.

**Interfaces:**
- Consumes: `glam::DVec3`; the existing `Value`, `ParamType`, `ParamDef::check`, `ParamDef::unit`, `value_to_json`, `value_from_json`, `At::shape`.
- Produces (public, in the existing re-exports):

```rust
pub enum Value {
    // ...existing variants...
    Point3(DVec3),    // a position in millimetres; type_name "point3"
    Rotation(DVec3),  // angles in radians about world X, then Y, then Z; type_name "rotation"
}
pub enum ParamType {
    // ...existing variants...
    Point3,           // accepts Value::Point3; unit() is Millimetre
    Rotation,         // accepts Value::Rotation; unit() is Radian
}
```

Rules the code must keep:
- `ParamDef::check` refuses a `Point3` or `Rotation` value with a non-finite component (`SchemaError::NotFinite`), for its own type and for `ParamType::Any`, as it does for `Point`.
- A list may hold `Point3` and `Rotation` items; the doc of `ParamType::List` lists the item types it takes.
- File forms: `{"point3_mm": [x, y, z]}` and `{"rotation_rad": [x, y, z]}`. Writing a non-finite component fails the way a non-finite `Point` does today. Reading anything else under those keys (not an array, not three numbers) fails with a located shape error naming `point3` or `rotation`. The native format version (`FORMAT_VERSION`) stays 1: the new forms are new keys of the one-key value object, and a file without them reads as before.
- In `show_field`, both new types draw with `read_only` (their editors come later). `list_item_text` writes a `Point3` item as three numbers in the display length unit and a `Rotation` item as three numbers in the display angle unit, separated by spaces; `parse_list_item` reads them back the same way.
- `Strings::message` formats a `Point3` argument as `x, y, z` in the display length unit and a `Rotation` argument as `x, y, z` in the display angle unit, the way it formats a `Point`.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-doc/src/value/tests.rs
#[test]
fn point3_and_rotation_have_their_type_names() {
    assert_eq!(Value::Point3(DVec3::ZERO).type_name(), "point3");
    assert_eq!(Value::Rotation(DVec3::ZERO).type_name(), "rotation");
}

// src/seamwright-doc/src/schema/tests.rs
#[test]
fn point3_and_rotation_check_their_type_and_finiteness() {
    let def = |ty| ParamDef { name: ParamName::new("at").unwrap(), label: "At".into(), ty, default: None };
    assert_eq!(def(ParamType::Point3).check(&Value::Point3(DVec3::ONE)), Ok(()));
    assert!(matches!(def(ParamType::Point3).check(&Value::Rotation(DVec3::ONE)), Err(SchemaError::TypeMismatch { .. })));
    assert!(matches!(def(ParamType::Rotation).check(&Value::Rotation(DVec3::new(f64::NAN, 0.0, 0.0))), Err(SchemaError::NotFinite { .. })));
    assert!(matches!(def(ParamType::Any).check(&Value::Point3(DVec3::new(0.0, f64::INFINITY, 0.0))), Err(SchemaError::NotFinite { .. })));
    assert_eq!(def(ParamType::Point3).unit(), Unit::Millimetre);
    assert_eq!(def(ParamType::Rotation).unit(), Unit::Radian);
}

#[test]
fn a_list_may_hold_point3_and_rotation_items() {
    // ParamSchema::new accepts a List { item: Point3 } and a List { item: Rotation } definition,
    // and a list of two Point3 values passes check.
}

// src/seamwright-doc/src/native/tests/round_trip.rs
#[test]
fn point3_and_rotation_values_round_trip() {
    // A document holding an object of a test kind with a Point3 parameter set to (1.5, -2.0, 300.25)
    // and a Rotation parameter set to (0.1, -1.2, 3.0) saves and reads back equal, values and all.
}

// src/seamwright-doc/src/native/tests/robustness.rs
#[test]
fn malformed_point3_and_rotation_values_are_refused_with_a_location() {
    // Each of {"point3_mm": [1, 2]}, {"point3_mm": "x"}, {"rotation_rad": [1, 2, "z"]} in an
    // object's values gives a ReadError whose location names the object entry and whose kind is
    // the shape error naming "point3" or "rotation".
}

// src/seamwright-ui/src/editors/tests.rs
#[test]
fn a_list_field_reads_and_writes_point3_items_in_display_units() {
    // With centimetres shown, the list text of [Point3(10, 20, 30)] is "1 2 3"; typing "1 2 3; 4 5 6"
    // writes [Point3(10, 20, 30), Point3(40, 50, 60)].
}

// src/seamwright-ui/src/strings/tests.rs
#[test]
fn a_message_formats_point3_and_rotation_arguments_in_display_units() {
    // A message with a Point3 argument (10, 20, 30) mm formats as "1, 2, 3" with centimetres shown;
    // a Rotation argument (pi/2, 0, 0) formats as "90, 0, 0" with degrees shown.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state, with the fixtures each file already uses.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-doc` and `cargo test -p seamwright-ui editors strings`. Expected: compile errors naming `Point3` and `Rotation`.
- [ ] **Step 3: Implement** the Interfaces block and the rules. Run `cargo build --workspace --all-targets` and add the arms of every non-exhaustive match it reports.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-doc`, `cargo test -p seamwright-doc --doc`, `cargo test -p seamwright-ui`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add 3D point and rotation values to the document and its file format".

---

### Task 3: Property groups on every parameter schema

The owner asked for a unit dropdown per property, where a property is a named group of fields in a panel, and the design has every kind, command and tool schema state its groups. This task delivers the groups: a schema groups its parameters into properties with an id and a label, every built-in schema states its groups, the registry refuses a schema with parameters and no groups, and the string table names each property. Nothing draws the groups yet.

**Files:**
- Modify: `src/seamwright-doc/src/schema.rs` (`ParamGroup`, `OPTIONS_GROUP`, the group methods of `ParamSchema`, `SchemaError::InvalidGroups`)
- Modify: `src/seamwright-doc/src/lib.rs` (re-export `ParamGroup` and `OPTIONS_GROUP`)
- Modify: `src/seamwright-doc/src/pattern/kinds.rs` (the pattern kinds' groups)
- Modify: `src/seamwright-cmd/src/registry.rs` (`RegistryError::UngroupedParams` and the check in `Registrar::kind`, `command`, `tool`)
- Modify: every file that registers a kind, command or tool schema with parameters: `src/seamwright-cmd/src/builtin/document.rs`, the schema-building files under `src/seamwright-cmd/src/builtin/pattern/` (`clipboard.rs`, `create.rs`, `curves.rs`, `delete.rs`, `guides.rs`, `internals.rs`, `lock.rs`, `points.rs`, `select.rs`, `tools.rs`, `transform.rs`), `src/seamwright-cmd/src/fixtures.rs`, `src/seamwright-cmd/src/command.rs` and `src/seamwright-cmd/src/tool.rs` (doc examples), `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/invoke/tests.rs`; and any doc example `cargo test --doc` reports refused (list each in the report)
- Modify: `src/seamwright-ui/src/strings.rs` (`Strings::property_label`), `src/seamwright-ui/strings/en.json` (the `property.*` lines)
- Test: `src/seamwright-doc/src/schema/tests.rs`, `src/seamwright-doc/src/pattern/kinds/tests.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-ui/src/strings/tests.rs`

**Interfaces:**
- Consumes: `ParamSchema`, `ParamName`, `QualifiedName`, `KindSchema`, `CommandDef::with_params`, `ToolDef { options, values, .. }`, `Strings::label` (the private fallback lookup the other label functions use).
- Produces:

```rust
// seamwright-doc, re-exported at the crate root
#[derive(Debug, Clone, PartialEq)]
pub struct ParamGroup {
    pub id: QualifiedName,       // the property id; one id may be shared by several kinds
    pub label: String,           // English fallback; the string key is property.<id>
    pub params: Vec<ParamName>,  // in display order
}
pub const OPTIONS_GROUP: &str = "seamwright.options";
impl ParamSchema {
    pub fn with_groups(self, groups: Vec<ParamGroup>) -> Result<ParamSchema, SchemaError>;
    pub fn grouped_as_options(self) -> ParamSchema;   // one group OPTIONS_GROUP labelled "Options" holding every parameter in schema order; an empty schema is returned as it is
    pub fn groups(&self) -> &[ParamGroup];             // empty until with_groups or grouped_as_options
    pub fn group_of(&self, name: &ParamName) -> Option<&ParamGroup>;
}
pub enum SchemaError {
    // ...existing variants...
    InvalidGroups { reason: &'static str },  // one of duplicate_group, empty_group, unknown_param, param_in_two_groups, ungrouped_param
}
// seamwright-cmd
pub enum RegistryError {
    // ...existing variants...
    UngroupedParams { id: String },  // a kind, command or tool (by id text) whose schema has parameters and no groups
}
// seamwright-ui
impl Strings { pub fn property_label(&self, group: &ParamGroup) -> String; }  // key property.<id>, fallback group.label
```

Rules the code must keep:
- `with_groups` accepts the groups only when every parameter of the schema is in exactly one group, every named parameter exists, no group is empty and no two groups share an id; otherwise `InvalidGroups` with the reason. `with_ratio_link` and the groups do not affect each other.
- `Registrar::kind`, `command` and `tool` refuse (`UngroupedParams`) a schema that has parameters and no groups: for a tool, both `options` and `values` are checked. An empty schema needs no group.
- The pattern kinds state these groups, in this order:

| Kind | Groups (id, English label: parameters) |
|---|---|
| `pattern.point` | `pattern.point` "Point": `at`, `smooth`; `pattern.lock` "Lock": `locked` |
| `pattern.segment` | `pattern.segment` "Segment": `start`, `end`, `shape`, `handle_start`, `handle_end`, `weight`, `via`; `pattern.lock` "Lock": `locked` |
| `pattern.contour` | `pattern.contour` "Contour": `segments`, `closed`, `role`; `pattern.lock` "Lock": `locked` |
| `pattern.piece` | `pattern.piece` "Piece": `name`, `outline`, `internals`; `pattern.lock` "Lock": `locked` |
| `pattern.guide` | `pattern.guide` "Guide": `origin`, `angle`; `pattern.lock` "Lock": `locked` |

- Every command and tool schema with parameters, built-in or fixture, calls `.grouped_as_options()`. A test kind in a fixture puts all its parameters in one group whose id is the kind id and whose label is the kind label.
- `en.json` gains `property.pattern.point` "Point", `property.pattern.segment` "Segment", `property.pattern.contour` "Contour", `property.pattern.piece` "Piece", `property.pattern.guide` "Guide", `property.pattern.lock` "Lock", `property.seamwright.options` "Options", each placed after the last existing `kind.pattern.*` or `param.*` line of its namespace. The key collection in `strings/tests.rs` adds `property.<id>` for every group of every registered kind, command and tool schema, so a missing or unused property line fails.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-doc/src/schema/tests.rs
#[test]
fn groups_must_cover_every_parameter_once() {
    // A schema of a, b: with_groups([g1: a, b]) is Ok and group_of(b) is g1;
    // [g1: a] is InvalidGroups { reason: "ungrouped_param" };
    // [g1: a, b; g2: b] is "param_in_two_groups"; [g1: a, b, c] is "unknown_param";
    // [g1: a, b; g2: ] is "empty_group"; [g1: a; g1: b] is "duplicate_group".
}

#[test]
fn grouped_as_options_puts_every_parameter_in_one_options_group() {
    // A schema of a, b grouped_as_options has one group with id OPTIONS_GROUP, label "Options",
    // params [a, b]; ParamSchema::empty().grouped_as_options().groups() is empty.
}

// src/seamwright-doc/src/pattern/kinds/tests.rs
#[test]
fn every_pattern_kind_groups_its_parameters_as_listed() {
    // For each of the five kinds, groups() ids and params equal the table of this task.
}

// src/seamwright-cmd/src/registry/tests.rs
#[test]
fn a_kind_command_or_tool_with_ungrouped_parameters_is_refused() {
    // Three test mods, each registering one of: a kind, a command, a tool (options with one
    // parameter) whose schema has parameters and no groups; Registry::from_mods gives
    // UngroupedParams { id } naming it. The same three with grouped_as_options() register.
}

#[test]
fn the_built_in_registry_has_groups_on_every_schema_with_parameters() {
    // builtin_registry(): every kind, command and tool schema with parameters has groups.
}

// src/seamwright-ui/src/strings/tests.rs
#[test]
fn property_label_reads_its_key_and_falls_back_to_the_english_label() {
    // property_label of the pattern.lock group is "Lock" from en.json; a group with an id that has
    // no line gives its own label.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-doc schema` and `cargo test -p seamwright-cmd registry`. Expected: compile errors naming `ParamGroup`, `grouped_as_options`, `UngroupedParams`.
- [ ] **Step 3: Implement** the doc and registry parts of the Interfaces block, then group every schema as the rules say. Find the sites with the Grep tool: `with_params(`, `options:` and `values:` in `ToolDef` literals, and `KindSchema {` in registered kinds.
- [ ] **Step 4: Run the tests.** Run: `cargo test --all` (doc tests included). Expected: all pass, the existing ones unchanged.
- [ ] **Step 5: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Group the parameters of every schema into named properties".

---

### Task 4: Set one coordinate of a 3D point or one angle of a rotation

The owner asked to type a primitive's location and rotation directly, one field at a time. The design gives `seamwright.set_param` a `z` component. This task delivers it: the component choice gains `z`, and the `x`, `y` and `z` components set one coordinate of a 3D point (a length) or one angle of a rotation (an angle), keeping the others.

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/document.rs` (the component choice, `set_param`, two messages)
- Modify: `src/seamwright-ui/strings/en.json` (the `z` choice and the messages)
- Test: `src/seamwright-cmd/src/builtin/document/tests.rs`

**Interfaces:**
- Consumes: `Value::Point3` and `Value::Rotation` (`seamwright-doc`); the existing `set_param`, `set_param_params`, `message`, `MSG_NEEDS_LENGTH`, `MSG_NEEDS_POINT`.
- Produces: no new public item. The command `seamwright.set_param` gains the component option `z` (English "Z") and these behaviours, per object, inside the one edit:

| Component | Value given | Object's current value | Result |
|---|---|---|---|
| `x` or `y` | a number in millimetres | `Point` | that coordinate set (as today) |
| `x`, `y` or `z` | a number in millimetres | `Point3` | that coordinate set, the other two kept |
| `x`, `y` or `z` | a number in radians | `Rotation` | that angle set, the other two kept |
| `z` | a number in millimetres | `Point` | refused: `seamwright.set_param_no_z` "A 2D point has no z coordinate" |
| `x`, `y` or `z` | a number in radians | `Point` or `Point3` | refused: `seamwright.set_param_needs_length` (existing) |
| `x`, `y` or `z` | a number in millimetres | `Rotation` | refused: `seamwright.set_param_needs_angle` "A rotation component edit needs an angle in radians" |
| `x`, `y` or `z` | any other value | any | refused: `seamwright.set_param_needs_length` (existing) |
| `x`, `y` or `z` | a number | any other value | refused: `seamwright.set_param_needs_point`, whose English becomes "A component edit needs a point or rotation parameter" |

A refusal fails the whole run and changes nothing.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/builtin/document/tests.rs`, with a test mod registering a kind `solid.thing` with a `Point3` parameter `at`, a `Rotation` parameter `turn` and a `Point` parameter `flat` (grouped with `with_groups` into one group `solid.thing`), and a helper that runs `seamwright.set_param` with `objects`, `param`, `value` and `component`.

```rust
#[test]
fn z_sets_only_the_z_of_a_point3_and_undo_restores_it() {
    // at = (1, 2, 3); set z = 30 mm; at == (1, 2, 30); undo; at == (1, 2, 3).
}

#[test]
fn an_angle_component_sets_one_angle_of_a_rotation() {
    // turn = (0.1, 0.2, 0.3); set y = 1.0 rad; turn == (0.1, 1.0, 0.3).
}

#[test]
fn z_on_a_2d_point_is_refused_and_changes_nothing() {
    // set z = 5 mm on flat: Err(Failed(message key seamwright.set_param_no_z)); document unchanged.
}

#[test]
fn a_length_on_a_rotation_and_an_angle_on_a_point_are_refused() {
    // y = 5 mm on turn: seamwright.set_param_needs_angle; x = 1 rad on at: seamwright.set_param_needs_length.
}

#[test]
fn one_component_edit_over_two_objects_is_one_undo_step() {
    // two things with at (1, 2, 3) and (4, 5, 6); set x = 0 mm on both; both x are 0; one undo
    // restores both.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-cmd document`. Expected: the new tests fail (unknown choice `z` and the refusals).
- [ ] **Step 3: Implement** the table in `set_param` and register the two new messages with `Registrar::message`; add `choice.command.seamwright.set_param.component.z` "Z", `message.seamwright.set_param_no_z`, `message.seamwright.set_param_needs_angle` after the existing `set_param` lines of `en.json`, and change the English of `message.seamwright.set_param_needs_point` to the table's text in both places.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-cmd` and `cargo test -p seamwright-ui strings`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-cmd --all-targets -- -D warnings` and `cargo clippy -p seamwright-cmd --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Let set_param set one coordinate of a 3D point or one angle of a rotation".

---

### Task 5: The shared Delete command

The owner chose one shared Delete command that each kind registers a delete rule with. This task delivers it: the command crate gains delete rules on the registry; a new command `seamwright.delete` groups the selection by rule and runs every rule inside one edit; the pattern kinds register the current pattern delete as their rule; and `pattern.delete`'s menu entry, shortcut and prompt move to the shared command with the same parameters and the same behaviour for pattern objects. Primitives register their rule in a later task.

**Files:**
- Create: `src/seamwright-cmd/src/delete.rs` (`DeleteRule`, `DeleteFn`, `DeletePromptFn`)
- Modify: `src/seamwright-cmd/src/lib.rs` (`mod delete;`, re-exports)
- Modify: `src/seamwright-cmd/src/registry.rs` (`Registrar::delete_rule`, `Registry::delete_rule`, `Registry::delete_rules`, `RegistryError::UnknownKind`)
- Create: `src/seamwright-cmd/src/builtin/delete.rs` (the command `seamwright.delete`: schema, prompt, run, `pub(super) fn register`)
- Modify: `src/seamwright-cmd/src/builtin/document.rs` (`DocumentMod::register` calls `delete::register`)
- Modify: `src/seamwright-cmd/src/builtin/mod.rs` (`mod delete;`; `pub use delete::CMD_DELETE;` in place of the pattern one)
- Modify: `src/seamwright-cmd/src/builtin/pattern/delete.rs` (the command becomes a rule), `src/seamwright-cmd/src/builtin/pattern/mod.rs` (drop `CMD_DELETE`, register the rule)
- Modify: `src/seamwright-ui/src/builtin_tree.rs` (`EDIT_DELETE` holds `seamwright.delete`), `src/seamwright-ui/src/canvas/drag.rs` (the guide drop runs `seamwright.delete`)
- Modify: `src/seamwright-ui/strings/en.json` (rename keys, one new message)
- Test: `src/seamwright-cmd/src/builtin/delete/tests.rs` (new), `src/seamwright-cmd/src/builtin/pattern/delete/tests.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-ui/src/canvas/tests/delete.rs`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `src/seamwright-ui/src/app/tests/exit_cases/shell.rs`, `src/seamwright-ui/src/app/tests/menus.rs`

**Interfaces:**
- Consumes: `Transaction`, `ObjectId`, `KindId`, `ParamValues` (`seamwright-doc`); `CommandError`, `PromptLayout`, `PromptField`, `Session`, `CommandContext::edit_active`, `CommandContext::set_selection`, `Registrar::message`; the existing pattern functions in `pattern/delete.rs` (`delete_piece`, `delete_contour`, `delete_segment`, `delete_point`, `ensure_unlocked`, `check_pieces`, `curve_changes`).
- Produces (public, re-exported at the crate root of `seamwright-cmd`; `CMD_DELETE` from `seamwright_cmd::builtin`):

```rust
pub type DeleteFn =
    Arc<dyn Fn(&mut Transaction<'_>, &[ObjectId], &ParamValues) -> Result<(), CommandError> + Send + Sync>;
pub type DeletePromptFn = fn(&Session, &[ObjectId]) -> Option<PromptLayout>;
#[derive(Clone)]
pub struct DeleteRule {
    pub kinds: Vec<KindId>,              // the kinds whose objects this rule removes
    pub delete: DeleteFn,                // removes the given objects of those kinds, with their dependents
    pub prompt: Option<DeletePromptFn>,  // the prompt fields this rule needs for the given objects
}
impl DeleteRule {
    pub fn new(kinds: Vec<KindId>,
        delete: impl Fn(&mut Transaction<'_>, &[ObjectId], &ParamValues) -> Result<(), CommandError> + Send + Sync + 'static) -> DeleteRule;
    pub fn with_prompt(self, prompt: DeletePromptFn) -> DeleteRule;
}
impl Registrar<'_> { pub fn delete_rule(&mut self, rule: DeleteRule) -> Result<(), RegistryError>; }
impl Registry {
    pub fn delete_rule(&self, kind: &KindId) -> Option<&DeleteRule>;
    pub fn delete_rules(&self) -> impl Iterator<Item = &DeleteRule>;  // in registration order
}
pub enum RegistryError { /* ... */ UnknownKind(KindId) }  // a delete rule names a kind that is not registered
pub const CMD_DELETE: &str = "seamwright.delete";
```

Rules the code must keep:
- `Registrar::delete_rule` refuses a kind outside the mod's namespace (`OutsideNamespace`), a kind not yet registered (`UnknownKind`), and a kind that already has a rule (`Duplicate { what: "delete rule", id }`). One rule may serve several kinds; the pattern rule serves all five pattern kinds, because the pattern delete removes them in a fixed cross-kind order (pieces, guides, contours, segments, points) with shared clean-up. Say this in the `DeleteRule` doc.
- `seamwright.delete` has the label "Delete", the shortcut `Delete`, and the parameters of today's `pattern.delete`: `objects` (a reference list, default empty, meaning the selection) and `curves` (choice `change` or `keep_shape`, default `change`; read by the rules that remove points from curves), grouped with `grouped_as_options()`.
- Run: the targets are `objects` when it is not empty, else the active document's selection. Each target is assigned to the rule of its kind; a target whose kind has no rule fails the run with the message `seamwright.delete_no_rule` ("Objects of the kind {kind} cannot be deleted", argument `kind` as text) before anything changes. Then one `edit_active` calls each rule that has targets, in registration order, with its targets in selection order and the run's parameters; then the selection is cleared. A failing rule fails the whole edit, so nothing changes.
- Prompt: for each rule in registration order that has targets in the selection and a prompt, the prompt is called with those targets; the fields of the layouts it returns are joined into one `PromptLayout`. No fields gives no prompt (`None`).
- The pattern rule keeps today's behaviour exactly: `ensure_unlocked` on the geometry of the document at the start of the edit, the five ordered groups, `touched` and `check_pieces`. The pattern prompt is today's `delete_prompt` taking the targets in place of reading the selection.
- `en.json`: `command.pattern.delete` becomes `command.seamwright.delete`; `param.command.pattern.delete.objects` and `.curves` become `param.command.seamwright.delete.objects` and `.curves`; `choice.command.pattern.delete.curves.change` and `.keep_shape` become `choice.command.seamwright.delete.curves.change` and `.keep_shape`; add `message.seamwright.delete_no_rule`. Keep each moved line's English text.
- The exit row `Case::new("pattern.delete")` moves to `exit_cases/shell.rs` as `Case::new("seamwright.delete")` with the same setup and check (make the setup helper `pub(super)` in `pattern.rs`); the menu test entry `("pattern.delete", "Delete")` becomes `("seamwright.delete", "Delete")`.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-cmd/src/registry/tests.rs
#[test]
fn a_delete_rule_is_found_by_each_of_its_kinds() { /* a mod registers kinds t.a, t.b and one rule for both; delete_rule(t.a) and delete_rule(t.b) are that rule */ }

#[test]
fn a_delete_rule_for_another_namespace_an_unknown_kind_or_a_ruled_kind_is_refused() {
    // OutsideNamespace for other.k; UnknownKind for t.missing; Duplicate { what: "delete rule", .. }
    // for a second rule naming t.a.
}

// src/seamwright-cmd/src/builtin/delete/tests.rs (a test mod "t" with kinds t.a and t.b, one rule
// each, each rule removing its objects and recording the call order in a shared list)
#[test]
fn delete_runs_each_rule_on_its_objects_in_one_undo_step() {
    // Select one t.a and one t.b; run seamwright.delete; both are gone, the rules ran in
    // registration order, the selection is empty; one undo brings both back.
}

#[test]
fn an_object_without_a_rule_is_refused_and_nothing_changes() {
    // A kind t.c with no rule in the selection: Err(Failed(seamwright.delete_no_rule)); nothing removed.
}

#[test]
fn the_delete_prompt_joins_the_fields_of_each_rule_prompt() {
    // Rule a's prompt gives field "curves" with both choices; rule b's gives none: the command's
    // prompt for a selection of both is one layout with the one field. With only t.b selected: None.
}

// src/seamwright-cmd/src/builtin/pattern/delete/tests.rs: every existing test now runs CMD_DELETE
// from seamwright_cmd::builtin and passes unchanged.
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-cmd`. Expected: compile errors naming `DeleteRule` and `delete_rule`.
- [ ] **Step 3: Implement** the Interfaces block and the rules in the command crate.
- [ ] **Step 4: Move the interface crate to the shared command** (`builtin_tree.rs`, `canvas/drag.rs`, `en.json`, the exit row, the menu test).
- [ ] **Step 5: Run the tests.** Run: `cargo test --all`. Expected: all pass; the exit test finds the `seamwright.delete` row and no `pattern.delete` row.
- [ ] **Step 6: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 7: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Replace the pattern delete with one shared Delete command and per-kind delete rules".

---

### Task 6: Camera, picking and gizmo maths

The owner asked for a 3D view with a standard transform gizmo. The design puts the camera, picking and the gizmo's hit testing and drag maths in `seamwright-render` as pure functions that run without a window. This task delivers them in a new public module `seamwright_render::view3d`. Nothing draws yet.

**Files:**
- Create: `src/seamwright-render/src/view3d/mod.rs` (module doc; `mod camera; mod gizmo; mod pick;`; public re-exports of the items below)
- Create: `src/seamwright-render/src/view3d/camera.rs`, `pick.rs`, `gizmo.rs`
- Modify: `src/seamwright-render/src/lib.rs` (`pub mod view3d;`)
- Test: `src/seamwright-render/src/view3d/camera/tests.rs`, `pick/tests.rs`, `gizmo/tests.rs`

**Interfaces:**
- Consumes: `Solid`, `SolidShape`, `Ray3`, `Aabb3`, `rotation_matrix`, `rotation_angles` (`seamwright-geom`); `ObjectId` (`seamwright-doc`); `crate::canvas::Rgba`; `glam::{DVec2, DVec3, DMat3, DMat4}`.
- Produces (public, under `seamwright_render::view3d`):

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera { pub eye: DVec3, pub target: DVec3, pub up: DVec3, pub fov_y: f64, pub near: f64, pub far: f64 } // mm, radians
impl Camera {
    pub fn fixed() -> Camera;            // eye (0, 1000, 2000) mm, target the origin, up +Y, fov_y 45 degrees, near 10 mm, far 100 000 mm
    pub fn view(&self) -> DMat4;         // DMat4::look_at_rh(eye, target, up)
    pub fn projection(&self, aspect: f64) -> DMat4;   // DMat4::perspective_rh(fov_y, aspect, near, far): depth 0 to 1, as wgpu uses
    pub fn ray(&self, pixel: DVec2, viewport: DVec2) -> Ray3;            // pixel and viewport in points, pixel from the top-left corner
    pub fn project(&self, point: DVec3, viewport: DVec2) -> Option<DVec2>; // None for a point at or behind the eye plane
    pub fn pixel_size_at(&self, point: DVec3, viewport: DVec2) -> f64;  // millimetres per point at the depth of point
}
pub fn pick(solids: &[(ObjectId, Solid)], ray: &Ray3) -> Option<ObjectId>;  // the nearest hit; the first listed on a tie
pub fn selection_centre(solids: &[Solid]) -> Option<DVec3>;               // centre of the union of their bounds
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum GizmoMode { Move, Rotate, Scale }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Axis { X, Y, Z }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle { Arrow(Axis), Plane(Axis) /* the square in the plane normal to the axis */, Ring(Axis), ScaleBox(Axis), ScaleCentre }
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Gizmo { pub mode: GizmoMode, pub centre: DVec3 }
#[derive(Clone, Debug, Default, PartialEq)] pub struct GizmoDrawing { pub lines: Vec<GizmoLine>, pub triangles: Vec<GizmoTriangle> }
#[derive(Clone, Copy, Debug, PartialEq)] pub struct GizmoLine { pub from: DVec3, pub to: DVec3, pub colour: Rgba }
#[derive(Clone, Copy, Debug, PartialEq)] pub struct GizmoTriangle { pub corners: [DVec3; 3], pub colour: Rgba }
impl Gizmo {
    pub fn hit(&self, camera: &Camera, viewport: DVec2, pointer: DVec2) -> Option<Handle>;
    pub fn drawing(&self, camera: &Camera, viewport: DVec2, highlighted: Option<Handle>) -> GizmoDrawing;
    pub fn drag(&self, handle: Handle, start: &[Solid], pointer: GizmoPointer,
        camera: &Camera, viewport: DVec2) -> Vec<Solid>;   // one result per start solid, same order
}
/// The pointer movement of one drag step: from the press point to the current point, in points, and whether Ctrl stepping is on.
#[derive(Clone, Copy, Debug, PartialEq)] pub struct GizmoPointer { pub from: DVec2, pub to: DVec2, pub step: bool }
impl Gizmo {
}
```

The values the code uses (sizes in points, so the gizmo keeps its size on screen; each is converted to millimetres at the gizmo centre with `pixel_size_at`):

| Value | Number |
|---|---|
| Arrow length, from the centre | 90 |
| Plane square: near corner offset along each of its two axes, side | 25, 20 |
| Ring radius; ring drawn as segments | 80; 64 |
| Scale box centre along its axis; half side | 90; 6 |
| Centre box half side | 8 |
| Hit tolerance | 8 |
| Step with `step == true` | move 10 mm (each component of a plane move); rotate 15 degrees; scale factor to the nearest 0.1, at least 0.1 |
| Clamps | each size 1 to 100 000 mm; `scale` 0.01 to 100; a drag factor 0.01 to 100 |
| Colours (`Rgba`, 0 to 1) | X (0.90, 0.25, 0.25), Y (0.35, 0.80, 0.30), Z (0.25, 0.45, 0.95), centre box (0.85, 0.85, 0.85), highlighted handle (1.0, 0.85, 0.20), all alpha 1 |

The drag maths (Source: closest points of two lines and ray-plane intersection, Ericson 2005, "Real-Time Collision Detection", 5.1.8 and 5.3.1):
- `Arrow(a)`: `t(p)` is the parameter along the line through the centre in direction `a` of the point closest to the pointer ray at `p`; every position moves by `a * (t(to) - t(from))`, the delta rounded to 10 mm when stepping.
- `Plane(n)`: `h(p)` is the pointer ray's hit with the plane through the centre with normal `n`; every position moves by `h(to) - h(from)`, each component rounded to 10 mm when stepping.
- `Ring(a)`: `h(p)` as for a plane with normal `a`; the angle is the signed angle from `h(from) - c` to `h(to) - c` about `a`, rounded to 15 degrees when stepping; with `R` the rotation about `a` by that angle, each position becomes `c + R (position - c)` and each rotation becomes `rotation_angles(R * rotation_matrix(rotation))`, where `c` is the gizmo centre.
- `ScaleBox(a)`: the factor is `t(to) / t(from)` (with `t` measured from the centre; 1 when `|t(from)|` is below 1e-9). The size it changes: cone X or Z: `radius`, Y: `height`; cuboid X: `width`, Y: `height`, Z: `depth`; capsule X or Z: `radius`, Y: `height`; sphere any axis: `radius`. A capsule keeps `height >= 2 * radius`: a radius change raises the height to twice the new radius when it would fall below, and a height change stops at twice the radius. `ScaleCentre`: the factor is the ratio of the pointer's screen distances from the projected centre at `to` and at `from`, and only `scale` changes.
- A ray parallel to the plane or line it must meet (the cosine below 1e-9) changes nothing: that solid's result equals its start.

- [ ] **Step 1: Write the failing tests.** Every drag test places a cone of radius 150 and height 300 (or the solids it names) at the origin, uses `Camera::fixed()` and a viewport of 800 by 600 points, and builds `from` and `to` by projecting world points with `camera.project`, so the expected result is exact to 1e-6 mm.

```rust
// camera/tests.rs
#[test] fn the_fixed_camera_sees_the_origin_at_the_viewport_centre() { /* project(origin) == (400, 300) within 1e-9 */ }
#[test] fn a_ray_through_a_projected_point_passes_through_it() { /* for (100, 50, -200): the ray at project(p) passes within 1e-6 mm of p */ }
#[test] fn a_point_behind_the_camera_does_not_project() { /* project((0, 1000, 3000)) == None */ }
#[test] fn pixel_size_grows_with_distance() { /* pixel_size_at a point 1000 mm farther along the view direction is larger */ }

// pick/tests.rs
#[test] fn the_nearest_of_two_solids_on_the_ray_is_picked() { /* spheres at z = 0 and z = 500 on the camera ray through the origin: the z = 500 one */ }
#[test] fn a_ray_that_misses_every_solid_picks_nothing() { /* None */ }
#[test] fn selection_centre_is_the_centre_of_the_joined_bounds() { /* cube 200 at origin and sphere r 100 at (1000, 100, 0): (450, 100, 0) */ }

// gizmo/tests.rs
#[test] fn each_handle_is_hit_where_it_is_drawn() {
    // For each mode and each handle of that mode: the point that drawing() puts at the middle of the
    // handle (arrow at 60 points along, plane square centre, ring at a point of its circle facing the
    // camera, box centres), projected, gives hit() == that handle.
}
#[test] fn a_pointer_far_from_the_gizmo_hits_nothing() { /* 200 points away from every handle: None */ }
#[test] fn the_gizmo_keeps_its_screen_size_at_any_distance() { /* the projected X arrow tip is 90 points from the projected centre, within 0.5, for centres at z = 0 and z = -3000 */ }
#[test] fn dragging_the_x_arrow_moves_along_x_only() { /* from project(c + 100 X) to project(c + 150 X): position += (50, 0, 0) */ }
#[test] fn a_stepped_move_goes_in_ten_millimetre_steps() { /* a 47 mm drag with step gives 50 mm */ }
#[test] fn the_ground_square_moves_in_the_ground_plane() { /* Plane(Y) drag from project(c + (30, 0, 30)) to project(c + (80, 0, -20)): position += (50, 0, -50); y unchanged */ }
#[test] fn dragging_the_y_ring_turns_rotation_about_world_y() { /* 30 degree drag on Ring(Y): rotation_matrix(result.rotation) == Ry(30 deg) within 1e-9 */ }
#[test] fn a_stepped_rotation_goes_in_fifteen_degree_steps() { /* a 37 degree drag with step gives 30 degrees */ }
#[test] fn rotating_two_primitives_turns_their_positions_about_the_selection_centre() {
    // Two spheres r 100 at (-300, 100, 0) and (300, 100, 0); Ring(Y) by 90 degrees about their
    // selection centre (0, 100, 0): positions become (0, 100, 300) and (0, 100, -300); each rotation is Ry(90 deg).
}
#[test] fn the_cone_y_box_changes_height_and_the_x_box_changes_radius() { /* factor 2 on ScaleBox(Y): height 600, radius 150, scale 1; factor 2 on ScaleBox(X): radius 300, height 300 */ }
#[test] fn every_box_of_a_sphere_changes_its_radius() { /* factor 2 on each of X, Y, Z: radius 300 */ }
#[test] fn the_centre_box_changes_scale_only() { /* doubling the screen distance: scale 2, sizes unchanged */ }
#[test] fn a_stepped_scale_goes_in_tenths() { /* factor 1.37 with step gives 1.4 */ }
#[test] fn scaling_a_capsule_radius_keeps_its_height_at_least_twice_the_radius() {
    // Capsule r 100, h 400 at (0, 200, 0): ScaleBox(X) factor 3 gives radius 300 and height 600;
    // then ScaleBox(Y) factor 0.5 on that result gives height 600 (stopped at twice the radius).
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-render view3d`. Expected: compile errors naming `Camera`, `Gizmo`, `pick`.
- [ ] **Step 3: Implement** the Interfaces block, the table and the drag maths. Every public item gets a doc comment with its units and a `# Examples` block.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-render` then `cargo test -p seamwright-render --doc`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-render --all-targets -- -D warnings` and `cargo clippy -p seamwright-render --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the fixed 3D camera, picking and the transform gizmo maths".

---

### Task 7: The 3D renderer

The owner asked for a 3D view that shows primitives lit, on a ground grid. The design has an egui paint callback call a renderer in `seamwright-render` that draws into the render pass with a depth buffer, tested offscreen on the software adapter. This task delivers that renderer (`View3dRenderer`) and lets the existing canvas renderer draw into a pass that has a depth attachment. Nothing in the interface uses the 3D renderer yet.

**Files:**
- Create: `src/seamwright-render/src/view3d/gpu/mod.rs` (`View3dScene`, `SceneSolid`, `View3dRenderer`, the constants), `src/seamwright-render/src/view3d/gpu/view3d.wgsl`
- Modify: `src/seamwright-render/src/view3d/mod.rs` (`mod gpu;` and its re-exports)
- Modify: `src/seamwright-render/src/canvas/gpu/mod.rs` (`CanvasRenderer::new` takes the pass's depth format)
- Modify: `src/seamwright-render/src/fixtures.rs` (`test_device` and `block_on` move here from `canvas/gpu/tests.rs`, `pub(crate)`)
- Modify: `src/seamwright-ui/src/gpu.rs` (`GpuTarget` gains `depth_format`, set to `None` in `attach`), `src/seamwright-ui/src/canvas/paint.rs` (passes it to `CanvasRenderer::new`)
- Test: `src/seamwright-render/src/view3d/gpu/tests.rs` (new), `src/seamwright-render/src/canvas/gpu/tests.rs` (uses the moved helpers)

**Interfaces:**
- Consumes: `Camera`, `GizmoDrawing` (Task 6); `Solid::mesh`, `TriMesh` (Task 1); `crate::canvas::Rgba`; `wgpu` 30.
- Produces (public, under `seamwright_render::view3d`):

```rust
pub const MESH_TOLERANCE_MM: f64 = 0.5;                                  // the tolerance every primitive is meshed at
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
#[derive(Clone, Copy, Debug, PartialEq)] pub struct SceneSolid { pub solid: Solid, pub selected: bool }
#[derive(Clone, Debug, Default, PartialEq)] pub struct View3dScene { pub solids: Vec<SceneSolid>, pub gizmo: GizmoDrawing }
pub struct View3dRenderer { /* pipelines, buffers, uniform */ }
impl View3dRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, depth_format: wgpu::TextureFormat) -> View3dRenderer;
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &View3dScene);
    pub fn set_camera(&mut self, queue: &wgpu::Queue, camera: &Camera, viewport: DVec2);  // viewport in points; the aspect ratio comes from it
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>);
}
// changed
impl CanvasRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, depth_format: Option<wgpu::TextureFormat>) -> CanvasRenderer;
    // with Some, every pipeline declares that depth format with depth_compare Always and depth writes off,
    // so it can draw into a pass that has a depth attachment and still never hides or is hidden by depth
}
```

What the renderer draws, in this order, all with one sample:
1. Each solid: its `mesh(MESH_TOLERANCE_MM)` as a triangle list, depth test `Less`, depth writes on, back faces culled. Colour: body (0.70, 0.72, 0.76), selected (0.95, 0.65, 0.20). Shading: `colour * (0.25 + 0.75 * max(0, dot(n, normalize(eye - p))))`, a diffuse light at the camera, so every face turned toward the user is lit (Lambert's cosine law).
2. The ground grid: lines on `y = 0` every 100 mm from -2000 to 2000 mm in x and in z (41 lines each way), colour (0.55, 0.55, 0.55), as a line list with depth test `Less` and depth writes on.
3. The gizmo drawing: its lines as a line list and its triangles as a triangle list in their own colours, unshaded, with depth compare `Always` and depth writes off, so the gizmo shows over the solids.

The vertex positions go to the GPU as `f32` in millimetres; the view-projection matrix is `camera.projection(aspect) * camera.view()` as `f32`. The shader file has the SPDX line and a comment per entry point.

- [ ] **Step 1: Move the helpers.** Move `test_device` and `block_on` (with the `POLLED_DEVICE` thread local) from `src/seamwright-render/src/canvas/gpu/tests.rs` to `src/seamwright-render/src/fixtures.rs` as `pub(crate)`, and import them there. Run: `cargo test -p seamwright-render canvas`. Expected: the canvas tests pass unchanged.
- [ ] **Step 2: Write the failing tests** in `src/seamwright-render/src/view3d/gpu/tests.rs`, with a helper `render_scene(scene: &View3dScene, size: u32) -> Vec<u8>` that draws into an `Rgba8Unorm` colour texture of `size` by `size` and a `DEPTH_FORMAT` depth texture, both cleared (colour to opaque black, depth to 1), with `Camera::fixed()`, and reads the pixels back; and `pixel_at(pixels, size, point: DVec3) -> [u8; 4]` reading the pixel where `Camera::fixed().project` puts `point`.

```rust
#[test] fn the_shaders_compile_on_the_device() { /* View3dRenderer::new succeeds with Rgba8Unorm and DEPTH_FORMAT */ }
#[test] fn a_cube_draws_lit_faces() {
    // A 200 mm cube at the origin: the front face centre (0, 100, 100) and the top face centre
    // (0, 200, 0) are both brighter than the clear colour, and the front face is brighter than the
    // top, because the front faces the camera more squarely.
}
#[test] fn the_ground_grid_draws_outside_the_shapes() {
    // With the cube: the pixel at (1000, 0, 0) has the grid colour (each channel within 8 of 140);
    // the pixel at (1050, 0, 50) has the clear colour.
}
#[test] fn a_nearer_solid_hides_a_farther_one() {
    // A selected sphere r 100 at (0, 100, -600) behind the unselected cube: the pixel at (0, 100, 100)
    // has the body shade (red channel below green plus 20), not the highlight. Without the cube, the
    // pixel where the sphere's centre projects has the highlight shade (red channel above blue plus 60).
}
#[test] fn the_gizmo_draws_over_the_solids() {
    // A Move gizmo drawing at (0, 100, 100) over the cube: the pixel at the X arrow's middle has the
    // X colour shade (red channel above green plus 60).
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 3: Run them to see them fail.** Run: `cargo test -p seamwright-render view3d::gpu`. Expected: compile errors naming `View3dRenderer`. If the device cannot create a `Depth32Float` render attachment, stop and report; this stops the lane.
- [ ] **Step 4: Implement** the Interfaces block and the drawing order; give `CanvasRenderer::new` its depth parameter; add `depth_format: Option<wgpu::TextureFormat>` to `GpuTarget` in `src/seamwright-ui/src/gpu.rs` (doc: the depth format of the window's render pass, `None` when the pass has no depth attachment), set it to `None` in `attach`, and pass it from `src/seamwright-ui/src/canvas/paint.rs`.
- [ ] **Step 5: Run the tests.** Run: `cargo test -p seamwright-render`, `cargo test -p seamwright-render --doc` and `cargo test -p seamwright-ui canvas`. Expected: all pass.
- [ ] **Step 6: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 7: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the 3D renderer with a depth buffer and let the canvas pipelines share a depth pass".

---

### Task 8: Primitive kinds in the document

The owner asked for cone, cube, capsule and sphere primitives with inspector properties such as cone height and primitive scale. This task delivers their kind schemas in a new `seamwright_doc::scene` module, with the map from an object to its exact `Solid` and back, and the values a new primitive starts with. The mod that registers them comes in a later task.

**Files:**
- Create: `src/seamwright-doc/src/scene/mod.rs`
- Modify: `src/seamwright-doc/src/lib.rs` (`pub mod scene;`)
- Test: `src/seamwright-doc/src/scene/tests.rs`

**Interfaces:**
- Consumes: `Solid`, `SolidShape` (Task 1); `Value::Point3`, `Value::Rotation`, `ParamType::Point3`, `ParamType::Rotation` (Task 2); `ParamGroup`, `ParamSchema::with_groups` (Task 3); `KindSchema`, `KindId`, `Object::value`, `ParamValues`, `Unit`.
- Produces (public, under `seamwright_doc::scene`):

```rust
pub const KIND_CONE: &str = "scene.cone";
pub const KIND_CUBE: &str = "scene.cube";
pub const KIND_CAPSULE: &str = "scene.capsule";
pub const KIND_SPHERE: &str = "scene.sphere";
pub const GROUP_TRANSFORM: &str = "scene.transform";
pub const GROUP_SHAPE: &str = "scene.shape";
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneKinds { pub cone: KindId, pub cube: KindId, pub capsule: KindId, pub sphere: KindId }
impl SceneKinds {
    pub fn new() -> SceneKinds;
    pub fn all(&self) -> [&KindId; 4];        // cone, cube, capsule, sphere
    pub fn contains(&self, kind: &KindId) -> bool;
}
pub fn kind_schemas() -> Vec<KindSchema>;                 // the four kinds, in the order of SceneKinds::all
pub fn solid_of(object: &Object) -> Option<Solid>;        // None for another kind or a value that does not make a solid
pub fn default_values(kind: &KindId) -> Option<ParamValues>;  // every parameter of a new primitive; None for another kind
pub fn placement_values(solid: &Solid) -> ParamValues;   // position, rotation, scale and the sizes of solid's shape, by parameter name
```

The schemas (every length a `ParamType::Number { unit: Millimetre, min: 1.0, max: 100_000.0 }`; `scale` a `Number { unit: Dimensionless, min: 0.01, max: 100.0 }` with default 1):

| Kind (English label) | `scene.transform` "Transform" | `scene.shape` "Shape" | New primitive (`default_values`) |
|---|---|---|---|
| `scene.cone` "Cone" | `position` "Position" (`Point3`), `rotation` "Rotation" (`Rotation`), `scale` "Scale" | `radius` "Radius", `height` "Height" | position (0, 0, 0), radius 150, height 300 |
| `scene.cube` "Cube" | the same three | `width` "Width", `height` "Height", `depth` "Depth" | position (0, 0, 0), 200 by 200 by 200 |
| `scene.capsule` "Capsule" | the same three | `radius` "Radius", `height` "Height" | position (0, 200, 0), radius 100, height 400 |
| `scene.sphere` "Sphere" | the same three | `radius` "Radius" | position (0, 150, 0), radius 150 |

Every new primitive has rotation (0, 0, 0) and scale 1, so it stands on the ground (Y = 0) at the world origin: the position is the base centre of a cone and a cube and the centre of a capsule and a sphere. Each schema's defaults are the new primitive's values. The cube is a box with three sizes (`SolidShape::Cuboid`). The `Capsule` height doc says it is the end-to-end length and is meant to be at least twice the radius (the geometry treats a shorter one as a sphere of the radius).

- [ ] **Step 1: Write the failing tests** in `src/seamwright-doc/src/scene/tests.rs`, building objects with the document's editor and transaction the way `src/seamwright-doc/src/pattern/kinds/tests.rs` does.

```rust
#[test]
fn every_kind_has_a_transform_and_a_shape_group() {
    // For each schema: groups ids == [GROUP_TRANSFORM, GROUP_SHAPE]; the transform group holds
    // position, rotation, scale; the shape group holds the sizes of the table, in order.
}

#[test]
fn solid_of_reads_each_kind() {
    // An object of each kind with its default values gives Some(solid) whose shape is the matching
    // SolidShape with the table's sizes, rotation zero, scale 1.
}

#[test]
fn every_new_primitive_stands_on_the_ground_at_the_origin() {
    // For each kind: solid_of(object with default_values) has bounds().min.y == 0 within 1e-9 and
    // bounds().centre() x and z == 0 within 1e-9.
}

#[test]
fn placement_values_round_trip_through_solid_of() {
    // A cube placed at (10, 20, 30), rotation (0.1, 0.2, 0.3), scale 1.5, sizes 50, 60, 70: setting
    // placement_values of its solid on an object gives an object whose solid_of equals the solid.
}

#[test]
fn solid_of_another_kind_is_none() { /* an object of a test kind outside scene gives None */ }
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-doc scene`. Expected: compile errors naming `scene`.
- [ ] **Step 3: Implement** the Interfaces block and the table. Follow `src/seamwright-doc/src/pattern/kinds.rs` for building definitions (its `def` and `schema` helpers show the style; write this module's own). Every public item gets a doc comment and a `# Examples` block.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-doc` then `cargo test -p seamwright-doc --doc`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-doc --all-targets -- -D warnings` and `cargo clippy -p seamwright-doc --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the cone, cube, capsule and sphere kinds to the document".

---

### Task 9: The scene mod, its menu and its toolbar buttons

The owner asked for a menu and toolset for adding primitives, and the design adds them from an "Add Primitive" submenu of the Piece menu and from toolbar buttons. This task delivers the built-in `SceneMod` (namespace `scene`): the four add commands, the internal `scene.transform` that the gizmo will run, the primitives' delete rule, and the `scene.objects` panel definition; and in the interface, the submenu, the toolbar buttons with Font Awesome Free icons, the strings and the exit rows.

**Files:**
- Create: `src/seamwright-cmd/src/builtin/scene/mod.rs`
- Modify: `src/seamwright-cmd/src/builtin/mod.rs` (`mod scene;`; `SceneMod` in `builtin_mods` after `PatternMod`; re-export the constants; the doc example's namespace list becomes `["seamwright", "pattern", "scene"]`)
- Modify: `src/seamwright-ui/src/sections.rs` (two sections, `PLACEABLE` grows to 51), `src/seamwright-ui/src/menu_skeleton.rs` (the submenu), `src/seamwright-ui/src/builtin_tree.rs` (its entries), `src/seamwright-ui/src/shell_ui_mod.rs` (four toolbar buttons), `src/seamwright-ui/src/icons.rs` (four icons, `ALL` grows to 25), `src/seamwright-ui/src/strings.rs` (`Text::MenuAddPrimitive`), `src/seamwright-ui/strings/en.json`
- Create: `src/seamwright-ui/src/app/tests/exit_cases/scene.rs`; Modify: `src/seamwright-ui/src/app/tests/exit_cases/mod.rs` (`mod scene;` and its rows in `cases()`)
- Test: `src/seamwright-cmd/src/builtin/scene/tests.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs` (the Piece outline), `src/seamwright-ui/src/app/tests/toolbar.rs`

**Interfaces:**
- Consumes: `seamwright_doc::scene::{SceneKinds, kind_schemas, default_values, placement_values, solid_of, KIND_*}` (Task 8); `DeleteRule`, `Registrar::delete_rule` (Task 5); `ParamSchema::grouped_as_options` (Task 3); `PanelDef`, `DockSide::Left`, `PanelContent`; `CommandDef::internal`; `CommandContext::edit_active`, `set_selection`; `Transaction::insert` and `Transaction::set` as the pattern commands use them.
- Produces (public, re-exported from `seamwright_cmd::builtin`):

```rust
pub const CMD_ADD_CONE: &str = "scene.add_cone";
pub const CMD_ADD_CUBE: &str = "scene.add_cube";
pub const CMD_ADD_CAPSULE: &str = "scene.add_capsule";
pub const CMD_ADD_SPHERE: &str = "scene.add_sphere";
pub const CMD_TRANSFORM: &str = "scene.transform";
pub const PANEL_OBJECTS: &str = "scene.objects";
pub struct SceneMod;   // impl Mod: namespace "scene"
// seamwright-ui
pub const PIECE_PRIMITIVES: MenuSection = MenuSection::new("piece.primitives");             // the Piece menu group that holds the Add Primitive submenu
pub const ADD_PRIMITIVE_COMMANDS: MenuSection = MenuSection::new("add_primitive.commands"); // the commands of the Add Primitive submenu
impl Icon {
    pub const CONE: Icon = Icon('\u{f0d8}');     // caret-up, a triangle: a cone seen from the side
    pub const CUBE: Icon = Icon('\u{f1b2}');     // cube
    pub const CAPSULE: Icon = Icon('\u{f46b}');  // capsules
    pub const SPHERE: Icon = Icon('\u{f0ac}');   // globe
}
```

What `SceneMod::register` registers:
- The `scene` section and the four kinds of `kind_schemas()`, the way `PatternMod` registers the `pattern` section and its kinds (read `src/seamwright-cmd/src/builtin/pattern/mod.rs`).
- `scene.add_cone` "Add Cone", `scene.add_cube` "Add Cube", `scene.add_capsule` "Add Capsule", `scene.add_sphere` "Add Sphere": no parameters, no prompt, no shortcut. Each inserts one object of its kind with `default_values` in one edit and makes the selection that object alone.
- `scene.transform` "Transform Primitives", internal. Parameters, grouped with `grouped_as_options()`: `objects` (reference list of the four kinds, required); `position` (list of `Point3`), `rotation` (list of `Rotation`), `scale` (list of numbers, dimensionless, 0.01 to 100), `radius`, `height`, `width`, `depth` (lists of lengths, 1 to 100 000 mm); every list 0 to 100 000 items, default empty. Each list is either empty (that parameter is left as it is) or holds one entry per object, in order; a size entry is set only on an object whose kind has that size. In one edit. Refusals, before anything changes: a list whose length is neither 0 nor the object count (message `scene.transform_count` "Each list holds one entry per object, or none"); an object that is not a primitive (message `scene.transform_not_primitive` "Only primitives can be transformed").
- A `DeleteRule` for the four kinds that removes each target with `tx.remove`.
- The panel `scene.objects` "Objects", `DockSide::Left`, whose `build` returns empty content (its view comes with the object list).

The interface side:
- `sections.rs`: the two constants above, each with a doc comment, inserted in `PLACEABLE` after `INTERNAL_COMMANDS` (menu order).
- `menu_skeleton.rs`: in the Piece menu, directly after the `PIECE_CREATE` section, a section `named(PIECE_PRIMITIVES, &[submenu(Text::MenuAddPrimitive, &[named(ADD_PRIMITIVE_COMMANDS, &[Slot::Placed])])])`.
- `builtin_tree.rs`: `(ADD_PRIMITIVE_COMMANDS, &[Command(CMD_ADD_CONE), Command(CMD_ADD_CUBE), Command(CMD_ADD_CAPSULE), Command(CMD_ADD_SPHERE)])` in the Piece rows.
- `shell_ui_mod.rs`: `TOOLBAR` grows to 11 with the four add commands at its end, in the same order, with the four icons. `Icon::ALL` lists them.
- `strings.rs`: `MenuAddPrimitive` with key `menu.add_primitive`; `en.json` `"menu.add_primitive": "Add Primitive"` after `menu.internal`.
- `en.json` (after the last `pattern` line): `namespace.scene` "Scene", `kind.scene.cone` "Cone", `kind.scene.cube` "Cube", `kind.scene.capsule` "Capsule", `kind.scene.sphere` "Sphere", every `param.kind.scene.<kind>.<param>` with the table labels of Task 8, `property.scene.transform` "Transform", `property.scene.shape` "Shape", the five `command.scene.*` labels, every `param.command.scene.transform.*` ("Objects", "Positions", "Rotations", "Scales", "Radii", "Heights", "Widths", "Depths"), the two messages, `panel.scene.objects` "Objects". The strings test names any line missing or unused.
- `exit_cases/scene.rs`: one row per add command (check: the active document gained one object of the kind, the selection is that object, the undo list grew by one) and the toggle row of `scene.objects` (`Case::new(&objects_toggle()).check(|s, b| only_panel_toggled(s, b, "scene.objects"))`, with `objects_toggle` built by `toggle_panel_command` like the others in `exit_cases/mod.rs`).

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/builtin/scene/tests.rs` (a session built from `builtin_registry()` with one new document).

```rust
#[test] fn each_add_command_adds_its_kind_at_the_origin_and_selects_it() {
    // For each command: one new object of the kind, with default_values, and selection == [it].
}
#[test] fn an_add_runs_undoes_and_redoes() {
    // Document after add != before; undo gives a document equal to before; redo equal to after.
}
#[test] fn transform_sets_every_listed_value_in_one_undo_step() {
    // A cone and a sphere; transform with position [(10,0,0), (0,0,10)], rotation [(0,1,0), (0,0,1)],
    // scale [2, 3]: both objects have those values; one undo restores both.
}
#[test] fn transform_sets_a_size_only_on_kinds_that_have_it() {
    // A cone and a cube; width [50, 60]: the cube's width is 60; the cone is unchanged.
}
#[test] fn transform_refuses_lists_of_the_wrong_length() { /* two objects, scale [2]: Failed(scene.transform_count); unchanged */ }
#[test] fn transform_refuses_an_object_that_is_not_a_primitive() { /* a pattern point in objects: Failed(scene.transform_not_primitive) */ }
#[test] fn delete_removes_a_piece_and_a_primitive_in_one_undo_step() {
    // A rectangle piece (as the pattern delete tests make one) and a cone, both selected;
    // run seamwright.delete: no piece and no primitive remain; one undo brings both back.
}
#[test] fn a_document_with_one_of_each_primitive_saves_and_reopens_equal() {
    // Add one of each, transform them to distinct placements, save to a scratch file with
    // seamwright.save_as, open it with seamwright.open: the reopened document equals the saved one.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-cmd scene`. Expected: compile errors naming `SceneMod` and the constants.
- [ ] **Step 3: Implement** the command crate part and its messages.
- [ ] **Step 4: Implement** the interface part (sections, skeleton, tree, toolbar, icons, strings, `en.json`, exit rows) and update the Piece outline in `menu_tree.rs` and the toolbar test in `toolbar.rs` to the new entries.
- [ ] **Step 5: Run the tests.** Run: `cargo test --all`. Expected: all pass; the icon test finds a glyph for each new icon (`every_icon_has_a_glyph_in_the_bundled_font`), the exit test runs the five new rows.
- [ ] **Step 6: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 7: Check the menu size.** Run: `cargo test -p seamwright-ui menu_size`. Expected: pass. If the Piece menu spills into columns at 800 by 600 pixels, stop and report; this stops the lane.
- [ ] **Step 8: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the scene mod with cone, cube, capsule and sphere primitives, their submenu and toolbar buttons".

---

### Task 10: Arithmetic in number fields

The owner asked to type simple math such as `35+35` and have it become `70` on Enter or focus loss, in every number field. This task delivers one evaluator and uses it in every number, integer, length, angle and point editor (the property panel, the parameter prompt, the tool options and the transform panel all draw these editors) and in the snap step field, whose own fraction reader it replaces.

**Files:**
- Create: `src/seamwright-ui/src/arithmetic.rs`; Modify: `src/seamwright-ui/src/lib.rs` (`mod arithmetic;`)
- Modify: `src/seamwright-ui/src/editors.rs` (the parsers of `drag_number` and `int_editor`; the error-colour text field)
- Modify: `src/seamwright-ui/src/canvas/mod.rs` (the snap step command takes a length), `src/seamwright-ui/src/canvas/snapping.rs` (its text reader goes)
- Modify: `src/seamwright-ui/strings/en.json` (the snap step message goes)
- Test: `src/seamwright-ui/src/arithmetic/tests.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/canvas/tests/snapping.rs`, `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs` (the snap step row's typed text, if it changes)

**Interfaces:**
- Consumes: the existing `drag_number`, `int_editor`, `parse_display`, `DisplayUnits::suffix`, `DisplayUnits::from_display`; `CanvasMod::set_snap_step`, `snap_step_start`, `CanvasRequest::SetSnapStepDisplay`, `MIN_STEP_MM`, `MAX_STEP_MM`.
- Produces (crate-private):

```rust
// src/seamwright-ui/src/arithmetic.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArithmeticError { Empty, Syntax, DivisionByZero, NotFinite, NotWhole }
pub(crate) fn evaluate(text: &str) -> Result<f64, ArithmeticError>;
pub(crate) fn evaluate_whole(text: &str) -> Result<i64, ArithmeticError>;  // NotWhole for a result with a fraction or outside i64
```

The grammar (recursive descent; whitespace between tokens is ignored except in the mixed-number form):

```text
expr    := term (("+" | "-") term)*
term    := unary (("*" | "/") unary)*
unary   := "-" unary | primary
primary := number | "(" expr ")"
number  := digits ["." digits] | "." digits
```

A text that is, after trimming, exactly a whole number (digits), one space, and a fraction of two numbers (`number "/" number`) with nothing else is a mixed number: `2 1/2` is 2.5. Any other text is read by the grammar, so `2 1/2+1` is a syntax error (two numbers side by side). Division by zero, in either form, is `DivisionByZero`. No exponents, no units, no names. A result that is not finite is `NotFinite`.

How the editors use it:
- `drag_number`'s parser strips the unit suffix as `parse_display` does today, then calls `evaluate`; the result is in the field's display unit and goes through `from_display` as a typed number does today. `int_editor`'s parser calls `evaluate_whole`. Each coordinate field of a point is its own expression.
- On Enter or focus loss with text that evaluates, the field writes the value and shows it formatted as it shows any value (`35+35` becomes `70` in a millimetre field).
- On Enter or focus loss with text that does not evaluate, nothing is written and the field keeps showing the typed text in the error colour (`ui.visuals().error_fg_color`), as the list field does today. Clicking it edits that text; Enter or focus loss evaluates it again; Escape while editing it drops the text and shows the value again. The toolkit's `DragValue` drops text its parser refuses, so the field remembers the refused text in temporary memory under its id (the list field's `get_temp` and `insert_temp` pattern) and, while it has one, draws a single-line text edit holding it in place of the drag field.
- The snap step command `canvas.set_snap_step` takes `step` as `ParamType::Number { unit: Millimetre, min: MIN_STEP_MM, max: MAX_STEP_MM }` (still required, still grouped as options); `snap_step_start` gives `Value::mm(step)` from the interface settings; its run posts `CanvasRequest::SetSnapStep(mm)` (renamed from `SetSnapStepDisplay`, now in millimetres). `parse_snap_step`, `snap_step_text`, `plain_number`, `fraction`, `MSG_SNAP_STEP_TEXT`, its registration and its `en.json` line are removed. The schema's range check gives the refusal a non-positive or too-large step gets.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-ui/src/arithmetic/tests.rs
#[test]
fn evaluate_reads_the_table() {
    let ok = [("35+35", 70.0), ("2 1/2", 2.5), ("1/4", 0.25), ("-3", -3.0), ("-(2+3)*4", -20.0),
        ("(1+2)*3", 9.0), ("10/4", 2.5), (".5", 0.5), ("1.25*2", 2.5), (" 7 ", 7.0), ("--2", 2.0),
        ("3 -2", 1.0), ("2*-3", -6.0), ("12 3/4", 12.75), ("1.5/0.5", 3.0)];
    for (text, value) in ok {
        assert_eq!(evaluate(text), Ok(value), "{text}");
    }
    let bad = [("", ArithmeticError::Empty), ("   ", ArithmeticError::Empty), ("abc", ArithmeticError::Syntax),
        ("1+", ArithmeticError::Syntax), ("(1+2", ArithmeticError::Syntax), ("1e3", ArithmeticError::Syntax),
        ("2 1/2+1", ArithmeticError::Syntax), ("2  1/2", ArithmeticError::Syntax), ("2 3", ArithmeticError::Syntax),
        ("1/0", ArithmeticError::DivisionByZero), ("2 1/0", ArithmeticError::DivisionByZero),
        ("5/(2-2)", ArithmeticError::DivisionByZero)];
    for (text, error) in bad {
        assert_eq!(evaluate(text), Err(error), "{text}");
    }
}

#[test]
fn evaluate_whole_refuses_a_fraction() {
    assert_eq!(evaluate_whole("6/3"), Ok(2));
    assert_eq!(evaluate_whole("7/2"), Err(ArithmeticError::NotWhole));
}

// src/seamwright-ui/src/editors/tests.rs (with the existing field_harness and type_into_field)
#[test] fn typed_arithmetic_writes_the_result_read_in_the_display_unit() {
    // Length field shown in millimetres: "35+35" Enter writes 70 mm and the field shows 70.
    // Shown in centimetres: "1+1" writes 20 mm. Shown in inches: "2 1/2" writes 63.5 mm.
    // Angle field shown in degrees: "45*2" writes pi/2 rad.
}
#[test] fn invalid_arithmetic_stays_in_the_error_colour_and_writes_nothing() {
    // "12+" Enter: no change is reported, the field shows "12+" in the error colour; typing "12+3"
    // into it and pressing Enter reports 15 mm and the field shows 15.
}
#[test] fn escape_drops_refused_text() { /* after "12+" was refused, focus it, press Escape: the field shows the value again */ }
#[test] fn an_int_field_refuses_a_result_that_is_not_whole() { /* "7/2" writes nothing and shows in the error colour; "6/3" writes 2 */ }
#[test] fn each_point_coordinate_is_its_own_expression() { /* x "10+5" writes PointX(15); y "2*4" writes PointY(8) */ }

// src/seamwright-ui/src/canvas/tests/snapping.rs
#[test] fn the_snap_step_prompt_takes_arithmetic_in_the_display_unit() {
    // Inches shown: the snap step prompt answered with "2 1/2" sets the snap step to 63.5 mm;
    // answered with "1/0" sets nothing.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state. Existing tests that type snap step text keep passing or are changed only where they named the removed message.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui arithmetic editors snapping`. Expected: compile errors naming `evaluate`, then failures.
- [ ] **Step 3: Implement** `arithmetic.rs` to the grammar and the table.
- [ ] **Step 4: Use it in the editors.** Read egui 0.37's `DragValue` source (in the cargo registry, `egui-0.37.*/src/widgets/drag_value.rs`) to confirm that the custom parser closure sees each committed text. If it does not, stop and report; this stops the lane. Otherwise implement the error-colour field as described.
- [ ] **Step 5: Convert the snap step** command and remove its text reader and message.
- [ ] **Step 6: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass.
- [ ] **Step 7: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 8: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Evaluate simple arithmetic in every number field and in the snap step".

---

### Task 11: 3D point and rotation editors, and property headings

The owner asked for an inspector where a primitive's location and rotation are typed directly, and for properties: named groups of fields in a panel. This task delivers the editors for the two new value types (three fields each, one coordinate or angle per field) and draws every panel's and prompt's fields under one heading per property. The unit dropdown in the heading comes in the next task.

**Files:**
- Modify: `src/seamwright-ui/src/editors.rs` (`point3_editor`, `rotation_editor`, `FieldValue::MixedTriple`, four `ParamEdit` variants, `set_param_args`)
- Create: `src/seamwright-ui/src/property_heading.rs`; Modify: `src/seamwright-ui/src/lib.rs` (`mod property_heading;`)
- Modify: `src/seamwright-ui/src/properties.rs` (rows under property headings)
- Modify: `src/seamwright-ui/src/invoke.rs` (the parameter prompt: rows under property headings; `edited` handles the new edits)
- Modify: `src/seamwright-ui/src/tool_bar.rs` (the tool options row and the tool prompt value: a heading per property)
- Modify: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json` (four field texts)
- Test: `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/tool_bar/tests.rs`

**Interfaces:**
- Consumes: `ParamType::Point3`, `ParamType::Rotation` (Task 2); `ParamSchema::groups`, `group_of`, `Strings::property_label` (Task 3); the `z` component of `seamwright.set_param` (Task 4); the arithmetic parsing of `drag_number` (Task 10); the existing `show_field`, `common_params`, `FieldValue::from_values`, `object_fields`, `ParamPrompt::show`, `ToolBar::show_options`, `show_value`.
- Produces:

```rust
// public, in the existing re-exports of seamwright-ui
pub enum FieldValue {
    // ...existing variants...
    MixedTriple { values: [Option<f64>; 3], first: DVec3 },  // differing Point3 (mm) or Rotation (rad) values: each shared component, and the first object's value
}
pub enum ParamEdit {
    // ...existing variants...
    PointZ(f64),   // the z coordinate of a 3D point, in millimetres
    AngleX(f64),   // one angle of a rotation, in radians
    AngleY(f64),
    AngleZ(f64),
}
// crate-private
pub(crate) fn property_heading(ui: &mut egui::Ui, label: &str);  // the heading row of one property
pub(crate) fn rows_by_property<'a>(schema: &'a ParamSchema, shown: &[&'a ParamDef]) -> Vec<(&'a ParamGroup, Vec<&'a ParamDef>)>;
    // the shown parameters split by their group, groups in schema order, empty groups left out
```

Rules the code must keep:
- `FieldValue::from_values`: equal values give `Single` as today; differing `Point3` values or differing `Rotation` values give `MixedTriple` with each component that every object shares.
- `point3_editor`: three `drag_number` fields in millimetres, accessible names from `Text::FieldPointX`, `FieldPointY` and the new `FieldPointZ` ("{param} Z"), reporting `PointX`, `PointY`, `PointZ`. `rotation_editor`: three `drag_number` fields of `Unit::Radian` (shown in the angle preference, drag speed 0.5 degree per point), accessible names from the new `FieldAngleX` ("{param} X"), `FieldAngleY`, `FieldAngleZ`, reporting `AngleX`, `AngleY`, `AngleZ`. Both lay their fields out in one wrapped row like `point_editor`, unbounded.
- `set_param_args` maps `PointZ(v)` to component `z` with `Value::mm(v)` and `AngleX/Y/Z(v)` to `x`/`y`/`z` with `Value::rad(v)`. `invoke::edited` applies the four new edits to a `Point3` or `Rotation` current value.
- Property headings: the property panel shows, under its kind heading, one heading per property (`Strings::property_label` of the group) with that property's rows below it, using `rows_by_property` over the first object's kind schema and `common_params`. With a cone and a sphere selected, the Transform and Shape headings show, and Shape holds Radius only. The parameter prompt and the tool options row do the same over the command's or tool's schema with the fields they show (one Options heading for most). A row's accessible name and `labelled_by` link stay as they are; the heading is a plain label (`ui.strong`) on its own grid row in the panel and the prompt, and an inline label in the tool options row.
- `en.json`: `field.point_z` "{param} Z", `field.angle_x` "{param} X", `field.angle_y` "{param} Y", `field.angle_z` "{param} Z", after `field.point_y`.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-ui/src/editors/tests.rs
#[test] fn differing_3d_points_keep_their_shared_components() {
    // from_values of Point3 (1, 2, 3) and (1, 5, 3) == MixedTriple { values: [Some(1), None, Some(3)], first: (1, 2, 3) }
}
#[test] fn a_typed_z_coordinate_reports_point_z() { /* typing 30 into "<name> Z" of a Point3 field reports PointZ(30.0) */ }
#[test] fn a_rotation_angle_is_typed_in_degrees_and_reported_in_radians() { /* degrees shown: "90" into "<name> Y" reports AngleY(pi/2) */ }
#[test] fn set_param_args_name_the_z_and_angle_components() { /* PointZ(5) gives ("z", mm 5); AngleX(1) gives ("x", rad 1) */ }

// src/seamwright-ui/src/properties/tests.rs (shell fixture; primitives added with scene.add_*)
#[test] fn the_panel_shows_each_property_under_its_heading() {
    // One cone selected: the labels "Transform" and "Shape" show; "Position X", "Height" show;
    // the rows of Transform come before the Shape heading.
}
#[test] fn a_cone_and_a_sphere_share_radius_under_shape() { /* both selected: Shape shows Radius and no Height */ }
#[test] fn typing_a_z_coordinate_moves_only_z() {
    // One cone; type 50 into "Position Z" and press Enter: position == (0, 0, 50); one undo step.
}

// src/seamwright-ui/src/invoke/tests.rs
#[test] fn a_prompt_shows_its_fields_under_the_options_heading() { /* a command prompt with fields shows the label "Options" above them */ }

// src/seamwright-ui/src/tool_bar/tests.rs
#[test] fn the_tool_options_row_names_its_property() { /* a tool with options shows "Options" in its row */ }
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state, with the fixtures each file already uses.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui editors properties invoke tool_bar`. Expected: compile errors naming `MixedTriple` and `PointZ`, then failures.
- [ ] **Step 3: Implement** the Interfaces block and the rules.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui` and `cargo test -p seamwright-ui --doc`. Expected: all pass; the accessibility tests find no unnamed control.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add 3D point and rotation editors and show fields under property headings".

---

### Task 12: A unit dropdown per property, kept in the layout

The owner asked that lengths show in mm, cm or in from a dropdown per property, defaulting to the Units preference, with a choice the user makes for a particular panel or tool remembered by their layout. This task delivers the dropdown in every property heading that holds a length, the stored choices keyed by the panel or prompt plus the property, and their place in the layouts file, which steps to version 2.

**Files:**
- Create: `src/seamwright-ui/src/unit_overrides.rs`; Modify: `src/seamwright-ui/src/lib.rs` (`mod unit_overrides;`)
- Modify: `src/seamwright-ui/src/property_heading.rs` (the dropdown)
- Modify: `src/seamwright-ui/src/settings_file.rs` (each settings file states its own version), every caller of `SettingsFile::new` (find them with the Grep tool; `app.rs` and `dock.rs` among them)
- Modify: `src/seamwright-ui/src/dock.rs` (the overrides of the current layout and of each named layout; version 2)
- Modify: `src/seamwright-ui/src/panel_context.rs` (`PanelEnv` carries the overrides; three `PanelContext` methods; one `PanelEffect`)
- Modify: `src/seamwright-ui/src/properties.rs`, `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/tool_bar.rs`, `src/seamwright-ui/src/canvas/transform_panel.rs` (each property's fields read its units)
- Modify: `src/seamwright-ui/src/app.rs` (passes the overrides to panels, prompts and the tool bar; applies the choices to the dock)
- Modify: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Test: `src/seamwright-ui/src/unit_overrides/tests.rs`, `src/seamwright-ui/src/settings_file/tests.rs`, `src/seamwright-ui/src/dock/tests.rs`, `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/canvas/tests/transform_panel.rs`, `src/seamwright-ui/src/app/tests/layouts.rs`

**Interfaces:**
- Consumes: `LengthUnit` (`ALL`, `id`, `from_id`), `DisplayUnits`, `ParamGroup`, `ParamDef::unit`, `rows_by_property` and `property_heading` (Task 11), `Dock::save_named`, `use_named`, `save`, `load`, `reset`, `SettingsFile`, `SETTINGS_VERSION`, `LAYOUTS_FILE`.
- Produces:

```rust
// crate-private: src/seamwright-ui/src/unit_overrides.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UnitOverrides { /* scope text -> property id text -> LengthUnit */ }
impl UnitOverrides {
    pub(crate) fn get(&self, scope: &str, property: &str) -> Option<LengthUnit>;
    pub(crate) fn set(&mut self, scope: &str, property: &str, unit: Option<LengthUnit>);  // None removes the override
    pub(crate) fn units(&self, scope: &str, property: &str, preference: &DisplayUnits) -> DisplayUnits; // the preference with the override's length unit; the angle unit is the preference's
    pub(crate) fn to_json(&self) -> serde_json::Value;                       // {"<scope>": {"<property>": "<LengthUnit::id>"}}
    pub(crate) fn from_json(json: &serde_json::Value) -> Result<UnitOverrides, String>;
}
pub(crate) fn prompt_scope(command: &CommandId) -> String;  // "prompt.<command id>"
pub(crate) fn tool_scope(tool: &ToolId) -> String;          // "tool.<tool id>"
// a panel's scope is its panel id text
pub(crate) fn holds_length(def: &ParamDef) -> bool;         // unit() is Millimetre (numbers, points, 3D points, lists of them)
pub(crate) fn property_heading(ui: &mut egui::Ui, label: &str, lengths: bool,
    choice: Option<LengthUnit>, strings: &Strings) -> Option<Option<LengthUnit>>;  // the new choice when the user picks one
// crate-private: settings files
impl SettingsFile { pub(crate) fn new(path: PathBuf, tag: &'static str, version: u32) -> SettingsFile; } // reads versions 1 to version, writes version
pub(crate) const LAYOUTS_VERSION: u32 = 2;
// public: PanelContext
impl PanelContext<'_> {
    pub fn property_units(&self, property: &str) -> DisplayUnits;          // this panel's units for the property
    pub fn unit_override(&self, property: &str) -> Option<LengthUnit>;
    pub fn set_unit_override(&mut self, property: &str, unit: Option<LengthUnit>);
}
```

Rules the code must keep:
- The dropdown sits at the end of the heading row of a property that has at least one field that `holds_length`. Its entries are "Default" (new `Text::UnitDefault`, key `unit.default`) then the three `LengthUnit` symbols (`mm`, `cm`, `in`) in `LengthUnit::ALL` order; it shows the override, or "Default" without one. Its accessible name is new `Text::PropertyUnits` ("{property} units", key `field.property_units`). Picking Default removes the override; picking a unit stores it. An override is stored only once the user picks one.
- Every length field of a property is shown and read in `UnitOverrides::units` of its scope and property. Angles keep the angle preference. Read-only measurement text (rulers, measure and walk readouts, status messages) is unchanged and has no dropdown.
- Scopes: the property panel's fields use the panel id `shell.properties`; a command prompt uses `prompt_scope`; the tool options row and the tool prompt values use `tool_scope`; the transform panel is one property `canvas.transform` (heading "Transform", the existing `panel.canvas.transform` text) holding x, y, width, height and angle, in the scope `canvas.transform`. The snap step prompt is the `seamwright.options` property of `prompt.canvas.set_snap_step`.
- The dock keeps the current layout's `UnitOverrides`. Each layout JSON object (the `current` one and each named one) gains `"units"` holding `to_json`; a layout without `"units"` reads as no overrides. `save_named` stores the current overrides with the layout; `use_named` makes the named layout's overrides the current ones; `reset` clears them; `save` writes them with the current layout, so they survive a restart.
- The layouts file is written as version 2 (`LAYOUTS_VERSION`) and reads versions 1 and 2; a version-1 file reads as before with no overrides and stays writable. Every other settings file keeps version 1 (`SETTINGS_VERSION`).
- A choice made in a panel reaches the dock through `PanelEffect::SetUnitOverride { scope: String, property: String, unit: Option<LengthUnit> }`, which `app.rs` applies; prompts and the tool bar report their choices to `app.rs` the same way the prompt reports its other answers.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-ui/src/unit_overrides/tests.rs
#[test] fn overrides_round_trip_through_json() { /* two scopes, three properties: from_json(to_json) equals; set(.., None) removes */ }
#[test] fn malformed_override_json_is_refused() { /* not an object, a unit id "furlong", a nested non-object: Err */ }
#[test] fn units_replace_only_the_length_unit() { /* preference mm and degrees, override cm: cm and degrees */ }

// src/seamwright-ui/src/settings_file/tests.rs
#[test] fn a_settings_file_reads_versions_up_to_its_own() { /* new(.., 2) reads version 1 and 2, refuses 3, writes 2 */ }

// src/seamwright-ui/src/dock/tests.rs
#[test] fn a_version_one_layouts_file_loads_with_no_unit_overrides() {
    // A layouts file with format seamwright-layouts, version 1 and a usable current layout: the dock
    // loads that layout, no message, no overrides, and a save writes version 2.
}
#[test] fn a_named_layout_restores_its_unit_overrides() {
    // Set (shell.properties, scene.shape) = cm; save_named("a"); set it to in; use_named("a"): cm again.
}
#[test] fn a_layouts_file_of_a_later_version_is_refused() { /* version 3: the load message names the file; default layout */ }

// src/seamwright-ui/src/properties/tests.rs
#[test] fn an_override_changes_only_its_own_property() {
    // One cone; pick cm in the Shape heading: "Height" shows 30 (300 mm) and typing 40 writes 400 mm;
    // "Position Y" still shows millimetres.
}
#[test] fn the_same_property_in_a_prompt_keeps_its_own_choice() {
    // cm picked for Options in the prompt of a command with a length field leaves the property panel's
    // choices unchanged, and the property panel's cm leaves the prompt in the preference unit.
}

// src/seamwright-ui/src/canvas/tests/transform_panel.rs
#[test] fn the_transform_panel_reads_its_own_unit_choice() { /* in on the Transform heading: X shows inches; typing 1 moves to 25.4 mm */ }

// src/seamwright-ui/src/app/tests/layouts.rs
#[test] fn unit_overrides_survive_a_restart() {
    // Pick cm for Shape, quit the shell, start a new one on the same folders: Shape shows cm.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state, with the fixtures each file already uses.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui unit_overrides settings_file dock properties layouts`. Expected: compile errors naming `UnitOverrides`, then failures.
- [ ] **Step 3: Implement** `unit_overrides.rs`, the per-file settings version and the dock storage.
- [ ] **Step 4: Implement** the dropdown and the scoped units in the property panel, the prompt, the tool bar and the transform panel, the `PanelContext` methods and the `app.rs` wiring; add the two texts.
- [ ] **Step 5: Run the tests.** Run: `cargo test -p seamwright-ui` and `cargo test -p seamwright-ui --doc`. Expected: all pass; the accessibility tests find no unnamed control.
- [ ] **Step 6: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 7: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add a unit choice to each length property and keep it with the layout".

---

### Task 13: The 3D view panel: drawing and picking

The owner asked for a 3D view to place primitives in. The design adds a centre panel `view3d.main`, opened as a tab beside the 2D canvas, drawn by an egui paint callback that calls the 3D renderer with a depth buffer, with click picking that shares the document's one selection, and a message instead of drawing when no GPU is available. This task delivers the panel, its drawing and its picking. The gizmo comes in the next task.

**Files:**
- Create: `src/seamwright-ui/src/view3d/mod.rs` (`View3dMod`, `View3dUiMod`, `View3dShared`, the panel id), `src/seamwright-ui/src/view3d/view.rs` (`View3dView`: input and drawing), `src/seamwright-ui/src/view3d/paint.rs` (the paint callback and the renderer in the callback resources)
- Modify: `src/seamwright-ui/src/lib.rs` (`mod view3d;`), `src/seamwright-ui/src/app.rs` (`View3dMod` in `assemble_registry` after `CanvasMod`; `View3dUiMod` after `CanvasUiMod`; `NativeOptions::depth_buffer = 32`), `src/seamwright-ui/src/gpu.rs` (`attach` sets `depth_format: Some(DEPTH_FORMAT)`)
- Modify: `src/seamwright-ui/src/fixtures.rs` (pointer helpers for the 3D view), `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Test: `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/src/view3d/tests/picking.rs`, `src/seamwright-ui/src/app/tests/layouts.rs` (if the default layout's centre tabs are pinned there)

**Interfaces:**
- Consumes: `Camera::fixed`, `pick`, `View3dRenderer`, `View3dScene`, `SceneSolid`, `DEPTH_FORMAT` (Tasks 6 and 7); `seamwright_doc::scene::solid_of` (Task 8); `GpuTarget`, `GpuHealth`, `PanelContext::{session, gpu_available, set_selection}`; the canvas's paint callback in `src/seamwright-ui/src/canvas/paint.rs` (`CanvasCallback`, `Renderers`) as the model for this one.
- Produces (crate-private):

```rust
pub(crate) const PANEL_VIEW3D: &str = "view3d.main";
#[derive(Clone, Default)] pub(crate) struct View3dShared { /* Arc<Mutex<..>>: state the view and the view3d commands share */ }
pub(crate) struct View3dMod { shared: View3dShared }   // impl Mod, namespace "view3d"; registers the panel
impl View3dMod { pub(crate) fn new(shared: View3dShared) -> View3dMod; }
pub(crate) struct View3dUiMod { shared: View3dShared } // impl UiMod, namespace "view3d"; registers the panel view
impl View3dUiMod { pub(crate) fn new(shared: View3dShared) -> View3dUiMod; }
pub(crate) fn after_click(selection: &[ObjectId], hit: Option<ObjectId>, toggle: bool) -> Vec<ObjectId>;
    // toggle false: [hit] or empty; toggle true: hit added or removed, the rest kept; no hit with toggle keeps the selection
```

Rules the code must keep:
- The panel `view3d.main` is labelled "3D View" (`panel.view3d.main`), `DockSide::Center`, so the default layout opens it as a tab beside the 2D canvas.
- Each frame the view builds the `Solid` of every primitive of the active document (`solid_of`), marks the selected ones, and draws them with `Camera::fixed()` through a paint callback that keeps one `View3dRenderer` in the render state's callback resources, made with the target's colour format and `DEPTH_FORMAT`, uploading the scene only when the document, the selection or the gizmo changed.
- With no GPU (`cx.gpu_available()` false) the view draws nothing and shows the new `Text::View3dNoGpu` (`view3d.no_gpu`, "The 3D view needs a graphics adapter, and none is available."). Picking works with or without a GPU: the camera, the solids and the hit tests are computed on the CPU, so the selection and the tests do not depend on drawing.
- A primary click (press and release without a drag) casts `Camera::ray` from the pointer and picks with `pick`. Without Shift it selects the hit alone, or clears the selection on empty space; with Shift (`Modifiers::shift`) it adds or removes the hit, matching the 2D canvas (`canvas/select.rs`, `after_click`). The new selection goes through `PanelContext::set_selection`, so the 2D canvas, the property panel and the object list see it. Pattern objects in the selection are kept by a Shift-click and ignored by the drawing.
- Depth: `NativeOptions::depth_buffer` is 32 and `GpuTarget::depth_format` is `Some(DEPTH_FORMAT)`, so both the canvas pipelines (Task 7) and the 3D pipelines match the window's render pass.
- `src/seamwright-ui/src/fixtures.rs` gains `Shell::view3d_point(&self, world: DVec3) -> egui::Pos2` (where `Camera::fixed` puts `world` inside the 3D view panel's rect) and `Shell::click_view3d(&mut self, at: egui::Pos2, ctrl: bool)`, built on `Shell::send` with synthetic pointer events (no real input).

- [ ] **Step 1: Confirm the depth attachment.** Read egui-wgpu 0.37's source in the cargo registry (`egui-wgpu-0.37.*/src/`: how `depth_format` is chosen from the native options and whether the render pass that runs paint callbacks attaches it). If a paint callback's pass gets no depth attachment for `depth_buffer = 32`, or gets one of a format other than `Depth32Float`, stop and report; this stops the lane.
- [ ] **Step 2: Write the failing tests** in `src/seamwright-ui/src/view3d/tests/picking.rs` (shell fixture; the 3D view's tab brought forward; primitives added with `scene.add_*` and moved with `scene.transform`). If the fixture cannot deliver a click at a chosen point of the panel, stop and report; this stops the lane.

```rust
#[test] fn the_3d_view_opens_as_a_tab_beside_the_canvas() { /* same_tab_group(view3d.main, canvas.pattern) in the default layout */ }
#[test] fn clicking_a_primitive_selects_it() { /* a cube at the origin; click at view3d_point((0, 100, 100)): selection == [cube] */ }
#[test] fn clicking_empty_space_clears_the_selection() { /* cube selected; click at view3d_point((1500, 0, 1500)): selection empty */ }
#[test] fn shift_click_adds_and_removes() {
    // A cube at the origin and a sphere at (500, 150, 0): click the cube, Shift-click the sphere:
    // both selected; Shift-click the cube: only the sphere.
}
#[test] fn the_nearer_primitive_wins_a_click() { /* a sphere r 100 at (0, 100, 600) in front of the cube: clicking where both project selects the sphere */ }
#[test] fn without_a_gpu_the_view_shows_its_message() { /* the fixture has no GPU: the label of View3dNoGpu shows in the panel */ }
#[test] fn a_selection_holding_a_primitive_still_draws_the_2d_canvas() {
    // A rectangle piece and a cone both selected: the canvas panel draws (its status is readable)
    // and the transform panel shows the piece's bounds.
}
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state. Also add a unit test of `after_click` in `src/seamwright-ui/src/view3d/tests/mod.rs` covering its four cases.

- [ ] **Step 3: Run them to see them fail.** Run: `cargo test -p seamwright-ui view3d`. Expected: compile errors naming `View3dMod`.
- [ ] **Step 4: Implement** the Interfaces block and the rules; `panel.view3d.main` "3D View", `namespace.view3d` "3D View" and `view3d.no_gpu` in `en.json`.
- [ ] **Step 5: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass, the canvas tests unchanged.
- [ ] **Step 6: Start the program once.** Build with `cargo build -p seamwright`, then run `timeout 15` followed by the path of the built `seamwright` program in Git Bash (the program is stopped after 15 seconds; no input is sent to it), and read its output and its log file (where `seamwright-codebase-ui` says the log goes). Expected: no wgpu validation error, which would mean the canvas or 3D pipelines do not match the window's depth pass. Fix any such error before committing.
- [ ] **Step 7: Lint.** Run: `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 8: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the 3D view panel with lit primitives, the ground grid and click picking".

---

### Task 14: The transform gizmo in the 3D view

The owner asked for a standard transform gizmo to move, rotate and resize primitives. The design shows it on the selection when the selection holds primitives, with three modes (Move, Rotate, Scale), each a command with a radio mark and a default shortcut, world axes, Ctrl steps, and Escape cancelling a drag through the gesture cancel. This task delivers the mode commands and the gizmo's drawing and dragging in the 3D view panel, each whole drag being one undo step.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (the three mode commands; the mode in `View3dShared`), `src/seamwright-ui/src/view3d/view.rs` (hover, drag, Escape, the gizmo in the scene)
- Modify: `src/seamwright-ui/src/sections.rs` (`TOOLS_GIZMO`, `PLACEABLE` grows by one), `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/builtin_tree.rs`
- Modify: `src/seamwright-ui/src/fixtures.rs` (`Shell::drag_view3d`), `src/seamwright-ui/strings/en.json`
- Create: `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`; Modify: `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`
- Test: `src/seamwright-ui/src/view3d/tests/gizmo.rs` (`mod gizmo;` in `view3d/tests/mod.rs`), `src/seamwright-ui/src/app/tests/menu_tree.rs` (the Tools outline)

**Interfaces:**
- Consumes: `Gizmo`, `GizmoMode`, `Handle`, `selection_centre`, `Gizmo::hit`, `drawing`, `drag` (Task 6); `View3dScene::gizmo` (Task 7); `placement_values`, `solid_of` (Task 8); `CMD_TRANSFORM` and its list parameters (Task 9); `CheckKind::Choice`, `CommandDef::with_checked`, `with_shortcut`; `PanelContext::run_command`, `cancel_gesture`; `GestureId::fresh`.
- Produces (crate-private, plus the commands):

```rust
pub(crate) const CMD_GIZMO_MOVE: &str = "view3d.gizmo_move";     // "Move Gizmo", shortcut G
pub(crate) const CMD_GIZMO_ROTATE: &str = "view3d.gizmo_rotate"; // "Rotate Gizmo", shortcut T
pub(crate) const CMD_GIZMO_SCALE: &str = "view3d.gizmo_scale";   // "Scale Gizmo", shortcut S
pub const TOOLS_GIZMO: MenuSection = MenuSection::new("tools.gizmo");  // the gizmo modes group of the Tools menu
```

Rules the code must keep:
- Each mode command sets the mode in `View3dShared` and carries `with_checked(CheckKind::Choice, …)` that is true for the current mode; Move is the mode at start. The shortcuts G, T and S are free in the keymap today (R, E, P, F, V, D, C, M, W and L are taken); the keymap conflict list stays empty.
- `TOOLS_GIZMO` sits in the Tools menu directly after `TOOLS_MODES` and holds the three commands in the order Move, Rotate, Scale (`builtin_tree.rs`); its constant is listed in `PLACEABLE` in menu order.
- The gizmo shows when the selection holds at least one primitive; pattern objects in the selection are ignored. Its centre is `selection_centre` of the selected primitives' solids, taken when no drag runs.
- A primary press on a handle (`Gizmo::hit`) starts a drag: it records the handle, the start solids, the press point and a fresh `GestureId`. Each frame while the pointer is held, `Gizmo::drag` (with `GizmoPointer::step` true while Ctrl, `Modifiers::command`, is held) gives the new solids, and the view runs `scene.transform` with the drag's gesture and only the lists the handle changes: `position` for move; `position` and `rotation` for rotate; the changed size list or `scale` for scale (from `placement_values` of each new solid). The release ends the drag. The steps of one drag share the gesture, so the drag is one undo step.
- Escape while dragging calls `cancel_gesture` with the drag's gesture and ends the drag, so the primitives return to where the drag began.
- A press that hits no handle is a click as in the picking rules; the hovered handle is drawn highlighted.
- `en.json`: `command.view3d.gizmo_move` "Move Gizmo", `command.view3d.gizmo_rotate` "Rotate Gizmo", `command.view3d.gizmo_scale` "Scale Gizmo".
- `exit_cases/view3d.rs`: one row per mode command, each starting from a different mode and checking that `Session::check_state` marks the command's mode and no other; `cases()` adds them.
- `fixtures.rs` gains `Shell::drag_view3d(&mut self, from: egui::Pos2, to: egui::Pos2, ctrl: bool, steps: usize)` (press, moves, release, as synthetic events), and `Shell::press_view3d` / `move_view3d` if a test needs the pointer held between frames.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-ui/src/view3d/tests/gizmo.rs` (shell fixture; the 3D view tab in front; a cone added with `scene.add_cone`; points from `view3d_point` and the same `Camera::fixed` the view uses).

```rust
#[test] fn the_mode_commands_carry_one_radio_mark() { /* at start Move is marked; after gizmo_rotate only Rotate; after G only Move */ }
#[test] fn dragging_the_x_arrow_moves_the_cone_in_one_undo_step() {
    // Drag from the projected point 60 points along the X arrow to a point 100 mm further along X,
    // in 5 steps: the cone's position x grew by 100 within 0.5 mm, y and z unchanged; the undo list
    // grew by one; one undo puts the cone back at the origin.
}
#[test] fn a_ctrl_drag_moves_in_ten_millimetre_steps() { /* a 47 mm drag with Ctrl: x grew by exactly 50 */ }
#[test] fn escape_during_a_drag_restores_the_primitive() {
    // Press on the X arrow, move 100 mm, press Escape before release, release: the position is the
    // start position and the undo list is as before the drag.
}
#[test] fn the_scale_y_box_changes_the_cone_height() { /* Scale mode; drag the Y box out to twice its distance: height 600 within 1 mm, radius 150 */ }
#[test] fn the_rotate_mode_turns_about_world_y() { /* Rotate mode; a drag on the Y ring: rotation y changed, x and z zero */ }
#[test] fn with_only_pattern_objects_selected_no_gizmo_shows() { /* a rectangle piece selected: a press where the X arrow would be selects by picking, no transform runs */ }
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui view3d`. Expected: failures naming the missing commands and drags.
- [ ] **Step 3: Implement** the commands, the menu section, the drag and Escape handling, the strings and the exit rows; update the Tools outline in `menu_tree.rs`.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass, the exit test runs the three new rows.
- [ ] **Step 5: Check the menu size.** Run: `cargo test -p seamwright-ui menu_size`. Expected: pass. If the Tools menu spills into columns at 800 by 600 pixels, stop and report; this stops the lane.
- [ ] **Step 6: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 7: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the move, rotate and scale gizmo to the 3D view".

---

### Task 14A: Tool grids along each view's edge, and the 2D drafting tools in theirs

The owner asked that the 2D canvas hold the buttons for the drafting tools (drawing polygons, adding points and the like) and the 3D view hold the Transform tool, each in a vertical tool grid along the view's outer edge, as in the reference program's split window. Task 14 builds each panel's buttons as a row across its top; this task turns those rows into grids and fills the 2D canvas's grid.

**Results:**
1. A panel's buttons sit in a vertical grid of two columns along the panel's outer edge: the 3D view's left edge, the 2D canvas's right edge. Which edge is a property of the panel's registration, so a mod's panel chooses its own edge. The grid takes its width from its buttons, and the view beside it keeps the rest of the pane; picking and drawing in both views still line up with the pointer.
2. The 2D canvas's grid holds, in this order: the tools Polygon, Rectangle, Ellipse, Freehand, Internal Polygon, Internal Rectangle, Internal Ellipse, Perpendicular Line and Round Corner; then the commands Add Point, Add Curve Point, Split Segment and Add Point at Intersection. A tool button starts its tool and shows as pressed while that tool runs; a command button runs its command through the one invocation path, as the menus do.
3. Every button has a Font Awesome Free icon (no Pro glyphs, no icons from other programs) and the command's or tool's label as its hover text and accessible name.
4. The grids fit at 800 by 600: every button is reachable, and no menu spills into columns.
5. Paste places at the pointer by default. Edit > Paste and its shortcut (Mod+V) behave as Paste Here does: with the pointer over the 2D canvas the shortcut places the copied objects at the pointer at once; from the menu it starts the placing step and places at the next click on the canvas. The paste that keeps the objects' original position stays in the Edit menu as "Paste in Place" (Mod+Shift+V if that shortcut is free, else no default shortcut; the keymap conflict list stays empty). Paste Here is no longer a separate menu entry or button. Mirror Paste is unchanged.
6. Tests show 1 to 5 through the shell fixture: the button order of each grid, a click on a tool button starting the tool and marking it pressed, a click on a command button running the command, the grid's side, and the small-window reachability, and both paste forms (where each places the objects, one undo step each).

**Files:** the builder names them; expected `src/seamwright-ui/src/ui_registry.rs` (the panel's edge and tool buttons), the pane drawing in `src/seamwright-ui/src/dock.rs` or beside it, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/strings/en.json`, and tests beside them.

**Interfaces:** `UiRegistrar` gains what a panel needs to name its grid's edge and to put a tool (not only a command) in its grid. The builder names the exact signatures in its report; mods use the same calls.

- [ ] Commit with the message "Put each view's tool buttons in a grid along its edge and add the drafting tools to the 2D canvas's grid".

---

### Task 15: The object list panel

The owner asked for primitives to be selectable from a list as well as in the views. The design adds the panel `scene.objects`, docked left, listing the active document's pieces and primitives under two headings, by name or by kind and number when unnamed, with click, Ctrl-click and Shift-click selection on the one selection every view shares. This task delivers its view and the interface mod of the `scene` namespace that registers it.

**Files:**
- Create: `src/seamwright-ui/src/object_list.rs` (`ObjectListView` and its pure helpers), `src/seamwright-ui/src/scene_ui_mod.rs` (`SceneUiMod`)
- Modify: `src/seamwright-ui/src/lib.rs` (two `mod` lines), `src/seamwright-ui/src/app.rs` (`SceneUiMod` in the built-in interface mods, after `View3dUiMod`)
- Modify: `src/seamwright-ui/src/fixtures.rs` (only if a helper is needed to click a list row with a modifier), `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Test: `src/seamwright-ui/src/object_list/tests.rs`

**Interfaces:**
- Consumes: `PANEL_OBJECTS` (Task 9); `SceneKinds` (Task 8); `PatternKinds` (`seamwright_doc::pattern`) and the piece's `name` parameter; `PanelView`, `PanelContext::{session, set_selection}`, `UiRegistrar::panel_view`.
- Produces (crate-private):

```rust
pub(crate) struct SceneUiMod;               // impl UiMod, namespace "scene": registers ObjectListView for scene.objects
pub(crate) struct ObjectListView { anchor: Option<ObjectId> }   // impl PanelView
pub(crate) struct ListRow { pub(crate) id: ObjectId, pub(crate) text: String }
pub(crate) fn list_rows(document: &Document, strings: &Strings, catalog: &Catalog) -> (Vec<ListRow>, Vec<ListRow>);
    // (pieces, primitives), each in object id order
pub(crate) fn after_list_click(rows: &[ObjectId], selection: &[ObjectId], anchor: Option<ObjectId>,
    clicked: ObjectId, ctrl: bool, shift: bool) -> (Vec<ObjectId>, Option<ObjectId>);  // the new selection and anchor
```

Rules the code must keep:
- The panel shows the heading "Pieces" (new `Text::ObjectsPieces`, key `objects.pieces`) with one row per piece, then "Primitives" (`Text::ObjectsPrimitives`, `objects.primitives`) with one row per primitive. A piece row shows its `name` when it is not empty; any other row shows `Text::ObjectsNumbered` (`objects.numbered`, "{kind} {number}") with the kind's label (`Strings::kind_label`) and its 1-based position among the objects of that kind in id order (the first cone is "Cone 1"). With no active document the panel shows nothing.
- Each row is a selectable label that shows whether its object is selected. `after_list_click` over the displayed order (pieces then primitives): a click selects the row alone and makes it the anchor; a Ctrl-click (`Modifiers::command`) adds or removes the row and makes it the anchor; a Shift-click selects every row from the anchor to the clicked row, both included, in place of the selection, keeping the anchor (with no anchor it acts as a click). The new selection goes through `PanelContext::set_selection`.
- The list reads the session's selection each frame, so a selection made in the 2D canvas or the 3D view shows at once.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-ui/src/object_list/tests.rs`: unit tests of `after_list_click` and `list_rows`, and shell tests with the list panel shown.

```rust
#[test] fn the_list_shows_pieces_and_primitives_under_two_headings() {
    // A rectangle piece named "Front" and two cones: the labels "Pieces", "Front", "Primitives",
    // "Cone 1", "Cone 2" show, in that order.
}
#[test] fn an_unnamed_piece_is_named_by_kind_and_number() { /* a piece with an empty name shows "Piece 1" */ }
#[test] fn a_click_selects_one_row() { /* click "Cone 2": selection == [cone 2] */ }
#[test] fn ctrl_click_adds_and_removes_a_row() { /* click Cone 1, Ctrl-click Cone 2: both; Ctrl-click Cone 1: Cone 2 only */ }
#[test] fn shift_click_selects_the_range_from_the_anchor() {
    // after_list_click over [a, b, c, d]: click b, then Shift-click d gives [b, c, d] with anchor b;
    // then Shift-click a gives [a, b] with anchor b.
}
#[test] fn a_selection_made_in_the_3d_view_shows_in_the_list() { /* click a cube in the 3D view: its row shows selected */ }
```

Tests whose bodies are given as comments are written in full by the implementer to the assertions the comments state.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui object_list`. Expected: compile errors naming `ObjectListView`.
- [ ] **Step 3: Implement** the Interfaces block and the rules, with the three texts in `strings.rs` and `en.json`.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass; the `scene.objects` toggle row of the exit test still passes; the accessibility tests find no unnamed control.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add the object list panel of pieces and primitives".

---

### Task 16: The interface test and the exit check

The owner asked for primitives that can be added, placed, typed and saved. The design ends this part when a document with one of each primitive, placed with the gizmo and typed fields, saves and reopens unchanged, and names an interface test that walks one cone through the whole path. This task delivers both as whole-window tests driven like a user, with synthetic input only.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/primitives.rs`; Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod primitives;`)
- Modify: `src/seamwright-ui/src/fixtures.rs` only for a helper the two tests need and no earlier task added (name it in the report)

**Interfaces:**
- Consumes: `Shell::start_with_dialogs`, `FakeDialogs::answer_save` and `answer_open`, `click_menu` (`exit_cases/mod.rs`; make it `pub(super)` there if it is not reachable), `Shell::type_into`, `Shell::press`, `Shell::view3d_point`, `Shell::click_view3d`, `Shell::drag_view3d`, the property panel's Shape heading dropdown, `seamwright.undo`, `seamwright.save_as`, `seamwright.open`; `solid_of`.
- Produces: two tests, no public item.

- [ ] **Step 1: Write the interface test.**

```rust
#[test]
fn a_cone_from_the_menu_typed_and_moved_saves_and_reopens_the_same() {
    // 1. Start a shell with dialogs; click Piece > Add Primitive > Add Cone (click_menu with "scene.add_cone").
    // 2. Type "300+300" into the field "Height" and press Enter: the field shows 600 and the cone's height is 600 mm.
    // 3. Pick "cm" in the Shape heading's dropdown: the field "Height" shows 60.
    // 4. Bring the 3D View tab forward, drag the X arrow 100 mm along X: the cone's position x is 100 within 0.5 mm.
    // 5. Undo once: the position is (0, 0, 0); the height is still 600.
    // 6. Save As to a file in the shell's folder; close it; open the file.
    // 7. The reopened document has one cone with position (0, 0, 0), rotation (0, 0, 0), scale 1,
    //    radius 150 and height 600, and equals the saved document object for object.
}
```

- [ ] **Step 2: Write the exit check.**

```rust
#[test]
fn one_of_each_primitive_placed_with_the_gizmo_and_typed_fields_saves_and_reopens_unchanged() {
    // 1. Add a cone, a cube, a capsule and a sphere from the Add Primitive submenu.
    // 2. Place each with the gizmo: select it in the 3D view (or the object list), drag a Move arrow
    //    or plane square so the four stand apart, and on two of them a Rotate ring drag and a Scale box drag.
    // 3. Type into each one's fields: one Position coordinate, one Rotation angle in degrees, and one
    //    Shape size, at least one of them as arithmetic.
    // 4. Record every primitive's parameter values; save as, close, open.
    // 5. The reopened document holds the same four primitives with every parameter value equal to the
    //    recorded one (exact f64 equality, since the file stores the numbers as written).
}
```

The implementer writes both bodies in full to the numbered steps, driving every step through the window (menus, fields, the dropdown, the 3D view) and not through direct command runs, except where the step says "select it" and the object list is used.

- [ ] **Step 3: Run them.** Run: `cargo test -p seamwright-ui primitives`. Expected: both pass. A failure caused by code inside this plan's files is fixed in the file at fault and named in the report; a failure caused elsewhere stops the lane and is reported with the failing assertion.
- [ ] **Step 4: Run every test.** Run: `cargo test --all`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and `cargo clippy -p seamwright-ui --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Test a primitive scene built through the window and its save and reopen".

---

### Task 17: Skills and tracking documents

The project's rules make a plan complete only when the codebase skills describe the changed subsystems and the tracking documents are current. This task delivers both for this part, and the final push-tier gate run.

**Files:**
- Create: `.claude/skills/seamwright-codebase-scene/SKILL.md`
- Modify: `.claude/skills/seamwright-codebase-core/SKILL.md` (crate and directory map), `.claude/skills/seamwright-codebase-core/skill-map.json`
- Modify: `.claude/skills/seamwright-codebase-geom/SKILL.md`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md` and its `references/` files that this part changed (`schema-editors.md`, `preferences-and-themes.md`, `dock.md`, `menus.md`, `invoke-shortcuts-tool-bar.md`), `.claude/skills/seamwright-codebase-pattern/` (every mention of `pattern.delete`)
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` (each only as the steps say)

**Interfaces:**
- Consumes: the merged branch with Tasks 1 to 16; `.claude/skills/seamwright-codebase-core/SKILL.md` ("Creating a domain skill"); `.claude/doc-truthfulness-rules.md` (every sentence written here follows it).
- Produces: documentation only.

- [ ] **Step 1: Create the scene skill.** The scene domain spans four crates and grows in every later part of this milestone (camera controls, piece placement, collision), so it gets its own domain skill, as the pattern domain has one across crates. Write `.claude/skills/seamwright-codebase-scene/SKILL.md` by the core skill's procedure, with frontmatter (`name: seamwright-codebase-scene`, a description that names `src/seamwright-doc/src/scene/`, `src/seamwright-cmd/src/builtin/scene/`, `src/seamwright-render/src/view3d/`, `src/seamwright-ui/src/view3d/`, `src/seamwright-ui/src/object_list.rs` and the words primitive, 3D view, gizmo, object list), and sections Seams, Invariants, Gotchas, Modules and sources, Who calls what, Tests, covering at least: world space (mm, Y up, ground Y = 0); the rotation order and `rotation_matrix`/`rotation_angles`; the four kinds, their groups and new-primitive values; `solid_of` and `placement_values`; the capsule height rule; `scene.transform`'s list parameters; the gizmo constants and drag maths living in `seamwright-render`; one drag = one gesture = one undo step, Escape cancels by gesture; picking works without a GPU; the depth format shared by the canvas and 3D pipelines; the object list's anchor rule. Measure it: `(Get-Item .claude/skills/seamwright-codebase-scene/SKILL.md).Length` in PowerShell must be below 20000; if not, move detail into `references/` files.
- [ ] **Step 2: Map it.** Add to `skill-map.json`: `"src/seamwright-doc/src/scene/": "seamwright-codebase-scene"`, `"src/seamwright-cmd/src/builtin/scene/": "seamwright-codebase-scene"`, `"src/seamwright-render/src/view3d/": "seamwright-codebase-scene"`, `"src/seamwright-ui/src/view3d/": "seamwright-codebase-scene"`. Add the skill to the core skill's directory map and crate map.
- [ ] **Step 3: Update the other skills** with what each crate gained or changed: geom (`solid` module, its sources and callers); doc (`Value::Point3`, `Value::Rotation`, their file forms, `ParamGroup` and `OPTIONS_GROUP`, the `scene` module pointer); cmd (`DeleteRule` and `seamwright.delete`, `UngroupedParams`, `set_param`'s components, `SceneMod` in `builtin_mods`); render (`view3d` module, `CanvasRenderer::new`'s depth format, the shared GPU test helpers in `fixtures.rs`); ui (arithmetic in fields and the error-colour text, property headings, unit overrides and the version-2 layouts file with per-file settings versions, the snap step as a length, the 3D view and object list panels, the new menu sections and toolbar buttons); pattern (the delete is a rule of `seamwright.delete`, not a command). Measure every edited `SKILL.md` the same way; each stays below 20000 characters.
- [ ] **Step 4: Update the tracking documents.**
  - `docs/PLAN.md`: remove the heading `### 3.1 Primitives and the 3D view` and its nine list items. Write nothing else there: no status words, no past tense.
  - `docs/HISTORY.md`: append at the end a section `## <today's date> — Primitives and the 3D view` (the date the work completes, `YYYY-MM-DD`), listing in past tense what was built, one line per area, as the earlier sections do: solids; 3D point and rotation values; property groups; set_param components; the shared Delete and delete rules; the scene mod, its submenu and toolbar; the 3D renderer, view and picking; the gizmo; arithmetic in number fields; per-property units in the layout (layouts file version 2); the object list; the interface test and exit check; the new scene skill and the skills updated.
  - `docs/TODO.md`: add each deferral a task reported (one line each, under the matching heading); remove any item this part completed. Add none otherwise.
  - `docs/OPEN_BUGS.md`: add each bug a task found and did not fix, as `- [Kind] summary`.
  - `docs/POST_WORK_FINDINGS.md`: add each anomaly a task or review logged for review, as `- Title: … Summary: … Status: Needs Review`.
- [ ] **Step 5: Run the gates.** Run `pnpm gate:commit`, commit the skills and documents with the message "Write the scene skill, update the skills and tracking documents for primitives and the 3D view", then run `pnpm gate:push`. Expected: every gate passes on both tiers, including `pnpm lint:doc-sync`, `pnpm docs:check-rust-examples`, `cargo build --release` and `pnpm lint:binary-size`. Do not push; report the receipt.
