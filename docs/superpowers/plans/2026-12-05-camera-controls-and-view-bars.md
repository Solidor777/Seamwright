# Camera Controls and View Bars Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build part 3.3 of Milestone 3 as the approved design describes: mouse orbit, pan and zoom in the 3D view; seven cameras (Free, which switches between perspective and orthographic, and six orthographic side cameras); Origin, Selection and Smart orbit pivots; the active camera, every camera position and the display mode saved in the project; named views kept in the document; wireframe, shaded and lit display; world and relative gizmo axes with settable snap steps and toggles; one Focus command on F for the 2D canvas and the 3D view; and a registered top bar on each view that mods add to the same way the built-ins do.

**Architecture:** `seamwright-doc` gains a public `view` module (`ViewCamera`, `Projection`, `CameraPose`, `DisplayMode`, `ViewState`), a `view.json` entry in the native container that a faulty copy of is dropped with a warning, and the `scene.view` kind for named views. `seamwright-cmd` keeps one `ViewState` and one last-applied named view per open document, outside the undo history, hands the state to every format writer, and gains the four named-view commands. `seamwright-render` gains the orthographic projection, the conversion between `CameraPose` and `Camera`, orbit, pan, zoom, framing, side cameras and orbit pivots as pure functions, gizmo axes and snap settings, and the wireframe and shaded draw modes. `seamwright-ui` gains the registered top bars (button, toggle, labelled dropdown, number field), the `view3d` camera, projection, display, pivot, axes and snap commands, the `view.focus` command and its routing to the view under the pointer, and mouse navigation in the 3D view.

**Tech Stack:** Rust, glam 0.34 (`DVec3`, `DMat3`, `DMat4`, `glam::dcamera::rh::proj::directx::orthographic` beside the `directx::perspective` already in use), wgpu 30, egui 0.37 and egui_kittest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-05-camera-controls-and-view-bars-design.md` (approved). The owner's own words: `temp/m3-3-run/user-words.md`.

**Execution method:** parallel (parallel-subagent-development)

## Model/Effort directives

Plan written by the sdd plan writer. Execution method: parallel (parallel-subagent-development). Builders: seamwright-coder (escalation seamwright-coder-opus). Reviews: seamwright-spec-reviewer and seamwright-code-reviewer as a pair, per review group (escalations seamwright-spec-reviewer-opus and seamwright-code-reviewer-opus). Final whole-branch review: sdd-final-reviewer. Never pass model or effort on a dispatch: each agent's frontmatter fixes them.
Loop owner: the main session runs the dispatch loop.

## Buddy-check directives

- **Task 2: buddy check its diff.** It changes the on-disk format: a new manifest member and a new container entry, and the reading path every project open goes through. A fault there refuses or misreads a whole project, and files it writes do not open in earlier builds (an older reader refuses the unlisted entry). The owner delegated plan approval to the main session, which decides whether to run the two-reviewer check; the offer is recorded in the run report.
- No other task changes concurrency, security-sensitive input handling or the on-disk format.

## Choices this plan makes

The design leaves these to the builder, or is silent on them. The plan decides each one here; the main session approved the plan under the owner's delegation.

- **Camera list order:** Free, Top, Bottom, Front, Back, Left, Right (the design's Goals order). The digit shortcuts keep the design's table (0 Free, 1 Front, 2 Back, 3 Left, 4 Right, 5 Top, 6 Bottom).
- **Pivot mode default:** Origin, the point the starting Free camera looks at.
- **Orbit rate and direction:** 0.01 radian per point of pointer movement. Moving the pointer right turns the eye toward −X when seen from Front (the scene follows the pointer); moving it down raises the eye.
- **Framing distances:** a perspective camera stands at `radius / sin(min(fov_y, fov_x) / 2)` from the sphere centre; an orthographic camera sets its view height to `2 × radius × max(1, 1 / aspect)` and stands at `radius + 2 × near` from the centre. A scene with no primitives frames a sphere of radius 500 mm at the origin.
- **Projection switch:** Free to orthographic keeps the height seen at the target's depth (`2 × depth × tan(fov_y / 2)`). Free to perspective uses a field of view of π/4 and moves the eye along the view direction to the depth that shows the same height. The pivot does not move.
- **Side camera first use:** the camera command that first activates a side camera frames it on the whole scene, with the aspect of the 3D view's last drawn rectangle (1 when it has not drawn yet).
- **Snap units:** move step in millimetres (0.001 to 1000), turn step in radians shown in the angle unit (0.1° to 180°), scale step in percent as a plain number (0.1 to 1000). The number field's unit list shows for a length only, as property headings do.
- **Number field reader:** a command's existing start function (`CommandDef::with_start`) is the reader that returns its parameter's current value; no second registration is added.
- **Bar layout:** the bar spans the pane's full width above both the side grid and the view. When the pane is narrower than the row, the bar wraps onto further rows, as the main tool bar does, so every control stays inside the window and reachable by Tab. The design says "one row"; the wrap applies only when one row cannot fit.
- **Menus:** the View menu gains a "3D View" section of three submenus: Camera (the seven cameras, the two projections, the three pivots), Named Views (Save Current View, Update to Current View, Rename, Delete) and Display Mode (the three modes). A flat section would push the View menu into two columns at 800 by 600, which the menu size test forbids. The two axes commands go in the Tools menu's Transform submenu beside the gizmo modes; the three snap toggles and three step commands go in the View menu's Snapping submenu beside the 2D snap commands, because every listed command must run from a menu (the exit test).
- **`view3d.apply_view` is internal.** Its one parameter is a reference, which no menu or palette prompt can fill; the camera list is its entry point.
- **`scene.save_view` leaves the last-applied view as it is**, since only applying a view or deleting it changes that view.
- **Named view name:** "View n", with n the smallest whole number from 1 whose name no named view in the document has.
- **The orbit-in-side preference** is a member of the navigation preferences; an older preferences file without it reads it as off instead of being refused, so an upgrade keeps the user's preferences.
- **The wheel always zooms in the 3D view.** The navigation preference's wheel action keeps applying to the 2D canvas only.
- **The 2D bar's panel is `canvas.pattern`**, the canvas panel's id in the code; the design calls it `canvas.main`.
- **Command labels in the camera list:** "Save Current View", "Update to Current View", "Rename View…" and "Delete View", so the palette tells them apart from the shared Delete.
- **No format version step.** Files without the view entry keep opening; files with it do not open in earlier builds.
- **Icons** (Font Awesome Free, solid): grid snap `MAGNET` `'\u{f076}'`, move snap `ARROWS_UP_DOWN_LEFT_RIGHT` `'\u{f047}'`, turn snap `ROTATE` `'\u{f2f1}'`, scale snap `UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER` `'\u{f424}'`, Focus `EXPAND` `'\u{f065}'`. A glyph the bundled font lacks is swapped for another free solid glyph, and the swap is reported.

## Owner-delegated rulings on the plan

The owner delegated approval of this plan to the main session ("I grant you the ability to approve it"). Rulings made under that delegation:

- Named views are applied only from the 3D bar's camera list (`view3d.apply_view` stays internal), since no prompt can fill an object reference today. The list is reachable by keyboard.
- The 2D panel id is `canvas.pattern`, as in the code; the design's `canvas.main` is a slip.
- The bar wraps onto more rows only when one row cannot hold it.
- Menu homes: View gets Camera, Named Views and Display Mode submenus; axes go in Tools > Transform; snap toggles and steps go in View > Snapping.
- No migration of a stored orbit gesture: no preferences file exists on the owner's machine, so the new default applies.
- No format version step for `view.json`; files from earlier builds still open.
- Every decision in the plan's Choices section is accepted.
- The buddy check suggested for Task 2 is not run by default; Task 2 gets the usual review pair. The owner may ask for it before Task 2 lands.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The owner asked for part 3.3 to be built as the approved design describes, no more and no less. No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Before starting, load the skill `seamwright-codebase-core`, then `seamwright-codebase-scene` (every task here touches the scene domain), then the skill of every folder the task writes: `seamwright-codebase-doc` (`src/seamwright-doc/`), `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-pattern` (`src/seamwright-cmd/src/builtin/pattern/`, `src/seamwright-ui/src/canvas/`), `seamwright-codebase-render` (`src/seamwright-render/`), `seamwright-codebase-ui` (`src/seamwright-ui/`). Before using an egui or egui-wgpu API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` before each commit (the git hook runs it too; run it yourself first). `pnpm gate:push` at the end of the plan (Task 15). Never `--no-verify`.
- No lint suppression (`#[allow]`, `#[expect]`) without the owner's per-instance approval; dead code is never approved. If a gate can only pass with a suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs`, stop and report.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block (`pnpm docs:check-rust-examples`).
- Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside `mod.rs`), never inline. No public item named like a test helper outside `#[cfg(test)]`.
- Code files stay under 5,000 lines. A file that would pass it stops the lane.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, spec, part, milestone or date references; no history narration; no names of proprietary software. A module's doc is an inner `//!` comment, never an outer doc on the `mod` item. State the unit of every physical value (millimetres, radians, points, pixels). Cite the source of each algorithm.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only` (WGSL included, in the same `//` form).
- Only `seamwright-ui` and `seamwright` may depend on egui or a windowing crate (`pnpm lint:crate-deps`).
- User-visible text is keyed. A fixed interface string is a `Text` variant: one row in `define_texts!` in `src/seamwright-ui/src/strings.rs` plus one line in `src/seamwright-ui/strings/en.json`. Engine text has an English fallback in its definition and a line in `en.json` under its derived key (`kind.<id>`, `param.kind.<kind>.<param>`, `param.command.<command>.<param>`, choice option keys (the strings test names each missing key exactly), `command.<id>`, `property.<group id>`, `message.<key>`, and the new `bar.<dropdown name>`). `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key.
- No permanent deletion anywhere: `trash`, never `rm`.
- Cross-platform: Windows, macOS and Linux. No path separators or OS-specific folders in code. GPU code uses only what the software adapters CI installs provide: one sample, a `Depth32Float` depth buffer, no optional features. No test is skipped on CI.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- World space: millimetres, right-handed, Y up, ground at Y = 0. Rotation is three angles in radians about world X, then Y, then Z (`rotation_matrix` is `Rz · Ry · Rx`).
- A camera move is never a command, never an undo step and never marks a document modified.
- Public interface changes are limited to the ones this plan names in Interfaces blocks. The owner approved the design and gave the main session authority to approve this plan; that approval covers the interfaces named here and nothing else. A task that needs another public item stops and reports.
- Each task runs in its own git worktree with its own cargo build folder and merges with `--no-ff`.
- Commit each task's work as one commit with the message the task gives, ending with the line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

Five inputs the design implies but its test list does not exercise, most likely first. Each has a test in the task that owns the code.

1. The save of the applied named view is undone: the view is gone, so the last-applied view clears and Update, Rename and Delete turn disabled. Test: Task 5, `undoing_the_save_of_the_applied_view_clears_the_applied_view`.
2. Two projects are open and the active one changes: each keeps its own cameras, display mode and last-applied view. Test: Task 2, `each_open_document_keeps_its_own_view_state`; Task 5, `each_open_document_keeps_its_own_applied_view`.
3. A right press moves 3 points and is released, then another moves 5 points: the first is a click (no camera change), the second orbits. Test: Task 12, `a_right_drag_of_three_points_is_a_click_and_five_points_orbits`.
4. Free is switched from perspective to orthographic and back: the height seen at the target stays the same both ways. Test: Task 9, `switching_free_projection_keeps_the_height_seen_at_the_target`.
5. A project whose view entry makes a side camera active but holds no pose for it is opened: the document opens, the view state is dropped with a warning. Test: Task 2, `a_view_state_whose_active_camera_has_no_pose_is_dropped_with_a_warning`.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-doc/src/view/mod.rs` (new) | `ViewCamera`, `Projection`, `CameraPose`, `DisplayMode`, `ViewState`, their checks | 1 |
| `src/seamwright-doc/src/native/view_json.rs` (new), `native/mod.rs`, `native/manifest.rs`, `file.rs` | the `view.json` entry, the manifest's `view` member, `Loaded::view_state`, `LoadWarning::ViewStateDiscarded` | 2 |
| `src/seamwright-cmd/src/format.rs`, `session.rs`, `command.rs`, `builtin/document.rs`, `recovery.rs` | view state per open document, handed to writers and taken from readers | 2 |
| `src/seamwright-doc/src/scene/view.rs` (new), `scene/mod.rs` | the `scene.view` kind, `NamedView`, `view_of`, `view_values` | 5 |
| `src/seamwright-cmd/src/builtin/scene/views.rs` (new), `builtin/scene/mod.rs` | `scene.save_view`, `update_view`, `rename_view`, `delete_view` | 5 |
| `src/seamwright-render/src/view3d/camera.rs`, `pick.rs` | projection on `Camera`, orthographic rays and projection, pose conversion, `first_hit` | 3 |
| `src/seamwright-render/src/view3d/navigate.rs` (new) | orbit, pan, zoom, frame, side cameras, bounding sphere, pivot modes | 3 |
| `src/seamwright-render/src/view3d/gizmo.rs` | gizmo axes and snap settings | 6 |
| `src/seamwright-render/src/view3d/gpu/mod.rs`, `view3d.wgsl` | wireframe, shaded and lit draw modes | 8 |
| `src/seamwright-ui/src/top_bar.rs` (new), `ui_registry.rs`, `dock.rs`, `panel_context.rs` | bar items, their registration and drawing above the view | 4 |
| `src/seamwright-ui/src/canvas/settings.rs`, `canvas/shared.rs`, `canvas/mod.rs` | pivot, axes and snap settings with the canvas settings; the 2D bar | 7 |
| `src/seamwright-ui/src/view3d/commands.rs` (new), `view3d/mod.rs` | the `view3d` camera, projection, display, pivot, axes, snap and apply commands; the 3D bar | 5, 9 |
| `src/seamwright-ui/src/sections.rs`, `menu_skeleton.rs`, `builtin_tree.rs` | the 3D View submenus, axes and snap entries | 9, 11 |
| `src/seamwright-ui/src/view3d/view.rs` | drawing, picking and the gizmo through the active camera; Focus framing; mouse navigation | 6, 8, 10, 11, 12 |
| `src/seamwright-ui/src/view_mod.rs` (new), `shell_mod.rs`, `app.rs` | `view.focus` and its routing to the view under the pointer | 11 |
| `src/seamwright-ui/src/navigation.rs`, `prefs/json.rs`, `prefs_window.rs` | the right-drag orbit default and the orbit-in-side preference | 12 |
| `src/seamwright-ui/src/app/tests/camera_controls.rs`, `views_exit.rs` (new) | the interface test and the exit check | 13, 14 |

## Lanes

Each lane runs in its own git worktree, builds with its own cargo target folder, and merges with `--no-ff`. The project instruction file has no Shared resources section and no task needs an editor, device or test database, so no task holds a one-at-a-time resource. The GPU tests use the software adapter in each worktree's own process.

Phases: Phase 1 is Tasks 1 and 4. Phase 2 is Tasks 2 and 3. Phase 3 is Tasks 5, 6 and 7. Phase 4 is Tasks 8 and 9. Phases 5 to 10 are Tasks 10, 11, 12, 13, 14 and 15, one each, because each writes `view3d/view.rs`, `app.rs` or the test module list that the one before it writes. A group marked "phase end" is reviewed at the end of the phase in which its last task lands: G2 (T3, T6) and G3 (T4, T7) at the end of Phase 3, G5 (T8, T9) at the end of Phase 4, G9 (T13, T14) at the end of Phase 9. G1 (T1, T2) is reviewed when Task 2 lands.

Task 2 changes a function type every format writer and every caller of `native::write` uses; it writes every file `rg -n "native::write\(|WriteFn" src` names, and reports the list. No other task in Phase 2 writes those files.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 View-state types | `src/seamwright-doc/src/view/mod.rs`, `src/seamwright-doc/src/view/tests.rs`, `src/seamwright-doc/src/lib.rs` | none | none | G1 | on landing of T2 | no |
| T2 View state in the project file | `src/seamwright-doc/src/native/mod.rs`, `native/manifest.rs`, `native/view_json.rs`, `native/tests/mod.rs`, `native/tests/view_state.rs`, `src/seamwright-doc/src/file.rs`, `src/seamwright-cmd/src/format.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`, `src/seamwright-cmd/src/recovery.rs`, `src/seamwright-cmd/src/recovery/tests.rs`, and every file that calls `native::write` or builds a `WriteFn` (in `src/seamwright-doc/`, `src/seamwright-cmd/` and `src/seamwright-ui/` tests and fixtures) | none | T1 | G1 | on landing | yes |
| T3 Camera maths | `src/seamwright-render/src/view3d/mod.rs`, `view3d/camera.rs`, `view3d/camera/tests.rs`, `view3d/pick.rs`, `view3d/pick/tests.rs`, `view3d/navigate.rs`, `view3d/navigate/tests.rs` | none | T1 | G2 | phase end | no |
| T4 Top bars | `src/seamwright-ui/src/top_bar.rs`, `src/seamwright-ui/src/top_bar/tests.rs`, `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/dock.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/property_heading.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/strings/tests.rs` | none | none | G3 | phase end | no |
| T5 Named views | `src/seamwright-doc/src/scene/view.rs`, `src/seamwright-doc/src/scene/mod.rs`, `src/seamwright-doc/src/scene/tests.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/builtin/scene/mod.rs`, `builtin/scene/views.rs`, `builtin/scene/tests.rs`, `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/tests/views.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/scene.rs` | none | T2 | G4 | on landing | no |
| T6 Gizmo axes and snap | `src/seamwright-render/src/view3d/gizmo.rs`, `view3d/gizmo/tests.rs`, `view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs` | none | T3 | G2 | phase end | no |
| T7 Canvas settings and the 2D bar | `src/seamwright-ui/src/canvas/settings.rs`, `canvas/settings/tests.rs`, `canvas/shared.rs`, `canvas/mod.rs`, `canvas/tests/bar.rs`, `canvas/tests/mod.rs`, `src/seamwright-ui/src/icons.rs` | none | T3, T4 | G3 | phase end | no |
| T8 Display modes | `src/seamwright-render/src/view3d/gpu/mod.rs`, `view3d/gpu/view3d.wgsl`, `view3d/gpu/tests.rs`, `src/seamwright-ui/src/view3d/view.rs` | none | T2, T6 | G5 | phase end | no |
| T9 3D view commands, bar and menus | `src/seamwright-ui/src/view3d/commands.rs`, `view3d/mod.rs`, `view3d/tests/commands.rs`, `view3d/tests/bar.rs`, `view3d/tests/mod.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs` | none | T3, T5, T7 | G5 | phase end | no |
| T10 The 3D view through the active camera | `src/seamwright-ui/src/view3d/view.rs`, `view3d/mod.rs`, `view3d/tests/camera.rs`, `view3d/tests/gizmo.rs`, `view3d/tests/mod.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/fixtures.rs` | none | T8, T9 | G6 | on landing | no |
| T11 Focus | `src/seamwright-ui/src/view_mod.rs`, `src/seamwright-ui/src/lib.rs`, `shell_mod.rs`, `app.rs`, `dock.rs`, `panel_context.rs`, `canvas/mod.rs`, `canvas/shared.rs`, `canvas/view.rs`, `canvas/tests/selection.rs`, `canvas/tests/bar.rs`, `view3d/view.rs`, `view3d/mod.rs`, `view3d/tests/focus.rs`, `view3d/tests/mod.rs`, `builtin_tree.rs`, `icons.rs`, `strings/en.json`, `app/tests/exit_cases/mod.rs`, `app/tests/exit_cases/canvas.rs`, `app/tests/exit_cases/view.rs`, `app/tests/menu_tree.rs`, `src/seamwright-cmd/src/builtin/pattern/tools.rs` and its tests | none | T10 | G7 | on landing | no |
| T12 Mouse navigation | `src/seamwright-ui/src/view3d/view.rs`, `view3d/tests/navigation.rs`, `view3d/tests/mod.rs`, `src/seamwright-ui/src/navigation.rs`, `navigation/tests.rs`, `prefs/json.rs`, `prefs/tests.rs`, `prefs_window.rs`, `prefs_window/tests.rs`, `canvas/navigation.rs`, `canvas/select.rs`, `strings.rs`, `strings/en.json`, `fixtures.rs` | none | T11 | G8 | on landing | no |
| T13 Interface test | `src/seamwright-ui/src/app/tests/camera_controls.rs`, `src/seamwright-ui/src/app/tests/mod.rs` | none | T12 | G9 | phase end | no |
| T14 Exit check | `src/seamwright-ui/src/app/tests/views_exit.rs`, `src/seamwright-ui/src/app/tests/mod.rs` | none | T13 | G9 | phase end | no |
| T15 Skills and tracking | `.claude/skills/seamwright-codebase-*/`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` | none | T14 | G10 | on landing | no |

**Why the waits.** T2 and T3 use T1's types. T5 stores named views beside T2's per-document view state. T6 repeats its tests under T3's orthographic and side cameras. T7 stores T3's `PivotMode` and `GizmoAxes` and registers the 2D bar through T4's registry. T8 reads T2's display mode and writes the same `view.rs` T6 writes. T9 registers through T4's bar, frames with T3's functions, edits the `view3d/mod.rs` and `en.json` T5 edits, and posts T7's settings requests. T10 to T14 share `view3d/view.rs`, `app.rs`, `panel_context.rs` or the app test module list, so they run one after another.

| Stop | Where | Kind |
|---|---|---|
| A gate passes only with a lint suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs` | any task | stops everything |
| A code file would pass 5,000 lines | any task | stops this lane |
| A task needs a public item no Interfaces block names | any task | stops this lane |
| A project file written before this part, or a fixture file in the tests, stops opening or loses its history | T2 | stops everything |
| The menu size test reports a menu or submenu in more than one column | T9, T11 | stops this lane |
| The small-window accessibility test reports a bar control out of reach | T4, T7, T9, T11 | stops this lane |
| A default shortcut or mouse gesture clashes with an existing one | T9, T11, T12 | stops this lane |

## Tasks

### Task 1: View-state types in the document crate

The owner asked for the active camera, every camera's position and the display mode to be saved per project, with the document crate owning a public type that a headless tool can read. This task delivers that type in `seamwright-doc`: the seven cameras, the two projections, a camera pose, the three display modes and the view state, with the checks a reader applies. Nothing uses them yet.

**Files:**
- Create: `src/seamwright-doc/src/view/mod.rs` (all types below)
- Create: `src/seamwright-doc/src/view/tests.rs`
- Modify: `src/seamwright-doc/src/lib.rs` (`pub mod view;` with no outer doc comment)

**Interfaces:**
- Consumes: `glam::DVec3` (already a dependency of the crate), `thiserror` as the crate's other error types use it.
- Produces (public, reached as `seamwright_doc::view::…`):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViewCamera { Free, Top, Bottom, Front, Back, Left, Right }
impl ViewCamera {
    pub const ALL: [ViewCamera; 7]; // Free, Top, Bottom, Front, Back, Left, Right
    pub fn id(self) -> &'static str; // "free", "top", "bottom", "front", "back", "left", "right"
    pub fn from_id(id: &str) -> Option<ViewCamera>;
    pub fn is_side(self) -> bool; // false for Free only
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    Perspective { fov_y: f64 },   // vertical field of view, radians
    Orthographic { height: f64 }, // view height, millimetres
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    pub eye: DVec3,    // millimetres
    pub target: DVec3, // millimetres
    pub up: DVec3,     // direction, any length above zero
    pub pivot: DVec3,  // millimetres
    pub projection: Projection,
}
impl CameraPose {
    pub fn free_default() -> CameraPose; // eye (0, 1000, 2000), target 0, up +Y, pivot 0, Perspective { fov_y: PI / 4 }
    pub fn check(&self) -> Result<(), PoseFault>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PoseFault { NotFinite, EyeAtTarget, BadUp, BadFieldOfView, BadHeight } // each with an #[error] text
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayMode { Wireframe, Shaded, Lit }
impl DisplayMode {
    pub const ALL: [DisplayMode; 3]; // Wireframe, Shaded, Lit
    pub fn id(self) -> &'static str; // "wireframe", "shaded", "lit"
    pub fn from_id(id: &str) -> Option<DisplayMode>;
}
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ViewStateError {
    MissingCamera(ViewCamera),        // Free, or the active camera, has no pose
    SideNotOrthographic(ViewCamera),  // a side camera with a perspective projection
    Pose { camera: ViewCamera, fault: PoseFault },
}
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState { /* private: active, cameras: BTreeMap<ViewCamera, CameraPose>, display */ }
impl Default for ViewState { /* ViewState::new() */ }
impl ViewState {
    pub fn new() -> ViewState; // active Free, only Free's pose (free_default), display Lit
    pub fn from_parts(active: ViewCamera, cameras: BTreeMap<ViewCamera, CameraPose>, display: DisplayMode) -> Result<ViewState, ViewStateError>;
    pub fn active(&self) -> ViewCamera;
    pub fn active_pose(&self) -> &CameraPose;
    pub fn pose(&self, camera: ViewCamera) -> Option<&CameraPose>; // None for a side camera never used
    pub fn cameras(&self) -> impl Iterator<Item = (ViewCamera, &CameraPose)>; // in ViewCamera order
    pub fn set_active(&mut self, camera: ViewCamera, pose: CameraPose);
    pub fn set_pose(&mut self, camera: ViewCamera, pose: CameraPose);
    pub fn display(&self) -> DisplayMode;
    pub fn set_display(&mut self, mode: DisplayMode);
}
```

Rules the code must keep:
- A `ViewState` always holds a pose for Free and for its active camera. `set_active` takes the pose with the camera, so no caller can make a camera active without one. The setters do not check poses: every caller builds its pose from camera maths. `from_parts` is the checked path a file reader uses.
- `CameraPose::check`: `NotFinite` when any coordinate or the projection value is not finite; `EyeAtTarget` when `eye == target`; `BadUp` when `up` has length zero or is parallel to `target - eye` (cross product length at most `1e-9 × |up| × |target - eye|`); `BadFieldOfView` unless `0 < fov_y < PI`; `BadHeight` unless `height > 0`.
- `from_parts` fails with `MissingCamera(Free)` when Free has no pose, `MissingCamera(active)` when the active camera has none, `SideNotOrthographic(camera)` for a side camera whose projection is perspective, and `Pose { camera, fault }` for the first camera, in `ViewCamera` order, whose `check` fails.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-doc/src/view/tests.rs`:

```rust
#[test]
fn a_new_view_state_is_the_free_camera_lit_at_the_fixed_pose() {
    // active() == Free; display() == Lit; cameras() yields only Free;
    // active_pose() == CameraPose { eye: (0, 1000, 2000), target: ZERO, up: Y, pivot: ZERO, projection: Perspective { fov_y: FRAC_PI_4 } }
}
#[test]
fn set_active_keeps_the_pose_it_is_given() {
    // set_active(Top, pose with eye (0, 3000, 0), target 0, up -Z, Orthographic { height: 2000.0 }):
    // active() == Top, active_pose() == that pose, pose(Free) unchanged.
}
#[test]
fn camera_and_display_ids_round_trip() {
    // for every c in ViewCamera::ALL: from_id(c.id()) == Some(c); same for DisplayMode::ALL; from_id("side") == None.
}
#[test]
fn only_free_is_not_a_side_camera() { /* is_side() false for Free, true for the other six */ }
#[test]
fn from_parts_refuses_a_state_without_free() { /* Err(MissingCamera(Free)) */ }
#[test]
fn from_parts_refuses_an_active_camera_without_a_pose() { /* active Top, only Free present: Err(MissingCamera(Top)) */ }
#[test]
fn from_parts_refuses_a_side_camera_in_perspective() { /* Front with Perspective: Err(SideNotOrthographic(Front)) */ }
#[test]
fn pose_check_names_each_fault() {
    // eye == target -> EyeAtTarget; up ZERO -> BadUp; up along target - eye -> BadUp;
    // fov_y 0.0 and PI -> BadFieldOfView; height 0.0 and -1.0 -> BadHeight; eye.x NaN -> NotFinite;
    // CameraPose::free_default().check() == Ok(())
}
#[test]
fn from_parts_reports_the_first_faulty_camera() {
    // Free valid, Top with height 0.0, Left with eye == target: Err(Pose { camera: Top, fault: BadHeight })
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc view::` and confirm the tests fail to compile (the module does not exist).
- [ ] **Step 3: Implement** the module as the Interfaces block and rules say. Each public function's doc has a `# Examples` block.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc view::` (all pass), `cargo test -p seamwright-doc --doc` (all pass), `cargo clippy -p seamwright-doc --all-targets -- -D warnings` and `cargo clippy -p seamwright-doc --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items` (no output but the finish line).
- [ ] **Step 5: Commit.** Run `pnpm gate:commit` (exit 0), then commit with the message:

```
Add the view-state types to the document crate

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the module exists with every item above, its tests pass, and nothing else in the workspace changed.

### Task 2: The view state in the project file and the session

The owner asked for the view to be saved per project: which camera is active, where every camera is, and the display mode, restored when the file reopens; a camera move must not mark the file changed or fill the undo history. This task delivers the `view.json` entry of the native container, the per-document view state in the session, and the path from open and to save and recovery.

**Files:**
- Create: `src/seamwright-doc/src/native/view_json.rs` (the entry's JSON form, read and write)
- Create: `src/seamwright-doc/src/native/tests/view_state.rs` (declare it in `native/tests/mod.rs`)
- Modify: `src/seamwright-doc/src/native/mod.rs` (`write` signature, entry written and read), `src/seamwright-doc/src/native/manifest.rs` (the `view` member), `src/seamwright-doc/src/file.rs` (`Loaded::view_state`, `LoadWarning::ViewStateDiscarded`, `ReadErrorKind::BadViewState`)
- Modify: `src/seamwright-cmd/src/format.rs` (`WriteFn`), `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/command.rs` (`CommandContext::set_view_state`), `src/seamwright-cmd/src/builtin/document.rs` (open and save), `src/seamwright-cmd/src/recovery.rs` (recovery copies and their restore)
- Test: `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`, `src/seamwright-cmd/src/recovery/tests.rs`
- Modify: every other file `rg -n "native::write\(|WriteFn" src` lists (tests and fixtures in all three crates): each call gains `None` for the view state, each writer closure the extra argument. List them in the report.

**Interfaces:**
- Consumes: Task 1's `ViewState`, `ViewCamera`, `CameraPose`, `Projection`, `DisplayMode`, `ViewStateError`; the native module's existing located-error helpers and `check_entries`.
- Produces:

```rust
// seamwright-doc
pub fn native::write(document: &Document, history: Option<&History>, view: Option<&ViewState>, catalog: &Catalog) -> Result<Vec<u8>, WriteError>;
pub struct Loaded { /* existing fields */ pub view_state: Option<ViewState> } // None: no entry, or a dropped one
pub enum LoadWarning { /* existing */ ViewStateDiscarded { error: ReadError } }
pub enum ReadErrorKind { /* existing */ BadViewState(ViewStateError) } // #[error("bad view state: {0}")]
// seamwright-cmd
pub type WriteFn = Arc<dyn Fn(&Document, Option<&History>, Option<&ViewState>, &Catalog) -> Result<Vec<u8>, WriteError> + Send + Sync>;
impl OpenDocument { pub fn view_state(&self) -> &ViewState; }
impl Session { pub fn set_view_state(&mut self, handle: DocumentHandle, state: ViewState) -> bool; } // false for an unknown handle
impl CommandContext<'_> { pub fn set_view_state(&mut self, state: ViewState); } // applied to the active document when the run succeeds
```

Rules the code must keep:
- **Entry and manifest.** The entry is named `view.json`. The manifest gains an optional member `"view": {"entry": "view.json"}`, written only when `view` is `Some`. The manifest's `view` member is read exactly as its `history` member is: the same faults give the same errors. A name other than `view.json` is refused as the history member's mismatched name is. `FORMAT_VERSION` stays 1.
- **JSON form of `view.json`:**

```json
{ "active": "top", "display": "wireframe",
  "cameras": {
    "free": { "eye": [0, 1000, 2000], "target": [0, 0, 0], "up": [0, 1, 0], "pivot": [0, 0, 0], "projection": "perspective", "fov": 0.7853981633974483 },
    "top":  { "eye": [0, 3000, 0], "target": [0, 0, 0], "up": [0, 0, -1], "pivot": [0, 0, 0], "projection": "orthographic", "height": 2000 } } }
```

  Cameras are written in `ViewCamera` order with `ViewCamera::id` keys; points are three-number arrays in millimetres, `fov` in radians, `height` in millimetres. Numbers are written so they read back bit for bit, as the section writer writes numbers.
- **Reading.** No manifest member: `view_state: None`, no warning. A member whose entry cannot be read, is not JSON, has a missing or mistyped field, an unknown camera or display id, or a state `ViewState::from_parts` refuses: `view_state: None` and one `LoadWarning::ViewStateDiscarded { error }` whose error is located in `view.json` (the `ViewStateError` wrapped in `ReadErrorKind::BadViewState`). The document and its history load as they would without the entry.
- **Session.** Each `OpenDocument` holds a `ViewState`, `ViewState::new()` for a new document. `Session::set_view_state` replaces it with no undo step and no change to `Editor::is_modified`. `Session::run` applies a state given through `CommandContext::set_view_state` to the active document after a successful run, as it applies a selection.
- **Open.** The open command sets the opened document's state to `loaded.view_state`, or `ViewState::new()` when it is `None`, through `CommandContext::set_view_state` after `add_document`.
- **Save and recovery.** The save command hands the writer `Some(open.view_state())` of the document being saved. `Recovery::write_modified` hands each copy's document state the same way, and restoring a copy sets the restored document's state from `Loaded::view_state` as open does. Writers of other formats ignore the argument.

- [ ] **Step 1: Write the failing tests.** In `src/seamwright-doc/src/native/tests/view_state.rs` (build containers with the entry-rewriting helpers the robustness tests use):

```rust
#[test]
fn view_state_round_trips_through_the_native_format() {
    // state: active Top; Free perspective at free_default; Top orthographic eye (0, 3000, 0), up -Z, height 2000;
    // display Wireframe. write(doc, None, Some(&state), catalog) then read: loaded.view_state == Some(state), warnings empty.
}
#[test]
fn a_file_without_a_view_state_opens_with_none_and_no_warning() {
    // write(..., None, ...): the manifest has no "view" key and no view.json entry; read: view_state None, warnings empty.
}
#[test]
fn a_faulty_view_state_entry_is_dropped_with_a_warning() {
    // view.json replaced by {"active":"free"}: the document reads equal to the written one, view_state None,
    // warnings == [ViewStateDiscarded { .. }] with the error located in view.json.
}
#[test]
fn a_view_state_whose_active_camera_has_no_pose_is_dropped_with_a_warning() {
    // "active": "top" with only "free" in cameras: view_state None, one ViewStateDiscarded whose kind is BadViewState(MissingCamera(Top)).
}
#[test]
fn a_side_camera_in_perspective_is_dropped_with_a_warning() { /* BadViewState(SideNotOrthographic(Front)) */ }
#[test]
fn a_view_state_with_an_unknown_display_is_dropped_with_a_warning() { /* "display": "sketch" */ }
#[test]
fn the_view_state_leaves_the_document_and_history_as_written() {
    // a document with one object and a history of one step, written with a view state: read document and history equal the ones written.
}
```

  In `src/seamwright-cmd/src/session/tests.rs`:

```rust
#[test]
fn a_camera_change_leaves_the_document_unmodified_and_the_history_empty() {
    // new document; set_view_state(handle, state with display Shaded) == true; view_state() == state;
    // editor().is_modified() == false; history().undo_len() == 0.
}
#[test]
fn each_open_document_keeps_its_own_view_state() {
    // two documents; give the first display Wireframe, the second active Top; switch the active document both ways:
    // each document's view_state() is the one it was given.
}
#[test]
fn set_view_state_on_an_unknown_handle_returns_false() { /* after closing the document */ }
```

  In `src/seamwright-cmd/src/builtin/document/tests.rs`: `saving_writes_the_view_state_and_opening_restores_it` (set a state with active Right and display Shaded, save to a file in the test's scratch folder, open it: the opened document's `view_state()` equals it and `load_warnings()` is empty) and `opening_a_file_without_a_view_state_gives_the_default_state` (`view_state() == &ViewState::new()`). In `src/seamwright-cmd/src/recovery/tests.rs`: `a_recovery_copy_keeps_the_view_state` (modify a document, give it a state, write the copies, restore: the restored document's state equals it).
- [ ] **Step 2: Run** `cargo test -p seamwright-doc native::` and `cargo test -p seamwright-cmd` and confirm the new tests fail (compile errors count).
- [ ] **Step 3: Implement** the entry, the manifest member, the warning, the `WriteFn` argument, the session state and the open, save and recovery paths as the rules say. Update every `native::write` call and every `WriteFn` closure the compiler names.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-cmd` and `cargo test -p seamwright-ui` (all pass; the UI crate's tests prove no call site was missed), `cargo test --doc -p seamwright-doc -p seamwright-cmd`, and both clippy runs on the three crates (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Save the camera and display state in the project file

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a saved project reopens with the same view state; a project from before this change opens with the default state and no warning; a broken entry costs only the view state.

### Task 3: Camera maths in the render crate

The owner asked for orbit, pan and zoom, seven cameras with the side ones orthographic, three orbit pivots and framing, with the camera maths as pure functions tested without a window. This task delivers the orthographic projection on `Camera`, the conversion to and from the document's `CameraPose`, and the orbit, pan, zoom, framing, side-camera and pivot functions. Nothing in the interface uses them yet.

**Files:**
- Modify: `src/seamwright-render/src/view3d/camera.rs`, `src/seamwright-render/src/view3d/camera/tests.rs`
- Modify: `src/seamwright-render/src/view3d/pick.rs`, `src/seamwright-render/src/view3d/pick/tests.rs` (`first_hit`)
- Create: `src/seamwright-render/src/view3d/navigate.rs`, `src/seamwright-render/src/view3d/navigate/tests.rs`
- Modify: `src/seamwright-render/src/view3d/mod.rs` (`mod navigate;` and the re-exports below)

**Interfaces:**
- Consumes: `seamwright_doc::view::{CameraPose, Projection, ViewCamera}` (Task 1); `seamwright_geom::{Solid, Ray3}`; `selection_centre`; `glam::dcamera::rh::proj::directx::{perspective, orthographic}`.
- Produces (public, re-exported from `seamwright_render::view3d`):

```rust
pub struct Camera { pub eye: DVec3, pub target: DVec3, pub up: DVec3, pub projection: Projection, pub near: f64, pub far: f64 } // fov_y moves into projection
impl Camera {
    pub fn fixed() -> Camera;                         // values unchanged, projection Perspective { fov_y: FRAC_PI_4 }
    pub fn from_pose(pose: &CameraPose) -> Camera;    // near 10 mm, far 100 000 mm
    pub fn to_pose(&self, pivot: DVec3) -> CameraPose;
    pub fn view(&self) -> DMat4;                      // unchanged
    pub fn projection(&self, aspect: f64) -> DMat4;   // perspective as today; orthographic(-h·aspect/2, h·aspect/2, -h/2, h/2, near, far)
    pub fn ray(&self, pixel: DVec2, viewport: DVec2) -> Ray3;
    pub fn project(&self, point: DVec3, viewport: DVec2) -> Option<DVec2>; // None for a point not in front of the eye plane
    pub fn pixel_size_at(&self, point: DVec3, viewport: DVec2) -> f64;      // orthographic: height / viewport.y
}
pub fn first_hit(solids: &[Solid], ray: &Ray3) -> Option<DVec3>; // the nearest hit point; pick keeps its behaviour and shares the search
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotMode { Origin, Selection, Smart }
impl PivotMode { pub const ALL: [PivotMode; 3]; pub fn id(self) -> &'static str; pub fn from_id(id: &str) -> Option<PivotMode>; } // "origin", "selection", "smart"
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoAxes { World, Relative }
impl GizmoAxes { pub const ALL: [GizmoAxes; 2]; pub fn id(self) -> &'static str; pub fn from_id(id: &str) -> Option<GizmoAxes>; } // "world", "relative"
pub const ORBIT_RADIANS_PER_POINT: f64 = 0.01;
pub const TILT_LIMIT: f64 = 89.0 * PI / 180.0; // radians from level
pub fn orbit(start: &Camera, pivot: DVec3, moved: DVec2) -> Camera;                           // moved: pointer travel since the press, points
pub fn pan(start: &Camera, from: DVec2, to: DVec2, viewport: DVec2) -> Camera;               // pixels in the view
pub fn zoom(camera: &Camera, pixel: DVec2, viewport: DVec2, factor: f64, hit: Option<DVec3>) -> Camera; // factor > 1 zooms in
pub fn frame(camera: &Camera, centre: DVec3, radius: f64, aspect: f64) -> Camera;
pub fn side_camera(camera: ViewCamera, centre: DVec3, radius: f64, aspect: f64) -> Option<Camera>; // None for Free
pub fn bounding_sphere(solids: &[Solid]) -> (DVec3, f64);                                    // centre and radius, millimetres
pub fn orbit_pivot(mode: PivotMode, camera: &Camera, viewport: DVec2, solids: &[Solid], selected: &[Solid]) -> DVec3;
```

Rules the code must keep (each with its source cited in the code: look-at and orthographic matrices from glam's documented constructors; the rest is vector algebra stated in the doc comments):
- **Orthographic rays.** For a pixel, the origin is `eye + right · x + up · y` with `x = (pixel.x / viewport.x - 0.5) · height · aspect` and `y = (0.5 - pixel.y / viewport.y) · height`, and the direction is the view direction, so all rays are parallel. `project` inverts `ray` under both projections.
- **Orbit** is computed from the camera at the press, never accumulated. Horizontal travel turns the eye and target about the world Y axis through the pivot by `-moved.x · ORBIT_RADIANS_PER_POINT`. Vertical travel turns them about the camera's right axis through the pivot so that the view direction's elevation changes by `-moved.y · ORBIT_RADIANS_PER_POINT` (pointer down raises the eye), with the elevation of the view direction held within ±`TILT_LIMIT`. The result's `up` is +Y. The distances from the pivot to the eye and to the target are kept.
- **Pan** moves the eye and target in the view plane so the point under `from` is under `to`. Under perspective the point is taken at the target's depth; under orthographic projection on the plane through the target. Pan does not change the pivot.
- **Zoom.** Perspective: `P = hit`, or the point at the target's depth along `ray(pixel)`. The eye and target move by `(P - eye) · (1 - 1 / factor)`, except that the eye never comes nearer to `P` than `near` along the view direction; `P` stays at `pixel`. Orthographic: the height becomes `height / factor` and the eye and target move in the view plane so the point under `pixel` stays there.
- **Frame** keeps the view direction and projection kind and sets the target to `centre`. Perspective: eye at `centre - forward · radius / sin(min(fov_y, fov_x) / 2)`, with `fov_x = 2 · atan(tan(fov_y / 2) · aspect)`. Orthographic: height `2 · radius · max(1, 1 / aspect)`, eye at `centre - forward · (radius + 2 · near)`.
- **Side cameras** look along the design's table, with orthographic projection framed as above: Front looks toward −Z (up +Y), Back +Z (up +Y), Left +X (up +Y), Right −X (up +Y), Top −Y (up −Z), Bottom +Y (up +Z).
- **Bounding sphere:** the centre and half diagonal of the joined bounds of `solids`; for no solids, the origin and 500 mm.
- **Pivots:** Origin gives the origin. Selection gives `selection_centre(selected)`, or the origin when `selected` is empty. Smart gives `first_hit(solids, camera.ray(viewport / 2, viewport))`, or the origin on a miss.

- [ ] **Step 1: Write the failing tests.** In `navigate/tests.rs` (viewport 800 × 600; `Camera::fixed()` unless stated; tolerances 1e-9 mm for positions and 1e-6 pixels for projections):

```rust
#[test] fn orbit_keeps_the_distances_to_the_pivot() { /* pivot (100, 0, 0), moved (120, -40): |eye - pivot| and |target - pivot| unchanged */ }
#[test] fn orbit_right_turns_the_eye_toward_minus_x_from_the_front() { /* moved (50, 0): result eye.x < 0 */ }
#[test] fn orbit_down_raises_the_eye() { /* moved (0, 30): result eye.y > start eye.y */ }
#[test] fn orbit_tilt_stops_one_degree_short_of_straight_down() { /* moved (0, 100_000): forward.y == -sin(TILT_LIMIT) */ }
#[test] fn orbit_tilt_stops_one_degree_short_of_straight_up() { /* moved (0, -100_000): forward.y == sin(TILT_LIMIT) */ }
#[test] fn orbit_keeps_world_y_as_up() { /* result.up == DVec3::Y */ }
#[test] fn pan_keeps_the_pressed_point_under_the_pointer_in_perspective() { /* point at target depth under (400, 300) projects to (460, 250) after pan */ }
#[test] fn pan_keeps_the_pressed_point_under_the_pointer_in_orthographic() { /* same with Orthographic { height: 2000.0 } */ }
#[test] fn zoom_in_perspective_keeps_the_point_under_the_pointer() { /* hit (0, 0, 0) at its pixel, factor 1.2: the hit projects to the same pixel */ }
#[test] fn zoom_never_passes_the_near_plane() { /* factor 1e6: depth of P along forward >= near - 1e-9 */ }
#[test] fn zoom_in_orthographic_scales_the_height_and_keeps_the_point() { /* height 2000, factor 1.2: height 2000 / 1.2; point under (600, 150) stays */ }
#[test] fn frame_fits_a_known_sphere_in_perspective() { /* centre (100, 200, -50), radius 300, aspect 1: target == centre; radius / |eye - centre| == sin(FRAC_PI_8); forward unchanged */ }
#[test] fn frame_fits_a_known_sphere_in_orthographic() { /* aspect 0.5: height == 2 * 300 * 2.0; target == centre */ }
#[test] fn each_side_camera_looks_along_its_table_direction() { /* for the six: normalize(target - eye) and up match the table; projection Orthographic */ }
#[test] fn side_camera_of_free_is_none() {}
#[test] fn bounding_sphere_of_no_solids_is_a_500_mm_sphere_at_the_origin() {}
#[test] fn origin_pivot_is_the_origin() {}
#[test] fn selection_pivot_is_the_selection_centre() { /* a sphere at (300, 150, 0) selected: (300, 150, 0) */ }
#[test] fn selection_pivot_with_nothing_selected_is_the_origin() {}
#[test] fn smart_pivot_is_the_hit_under_the_view_centre() { /* a sphere of radius 150 at the origin: the hit lies on its surface on the camera's centre ray */ }
#[test] fn smart_pivot_with_no_hit_is_the_origin() { /* a sphere at (5000, 0, 0) */ }
```

  In `camera/tests.rs`: `orthographic_rays_are_parallel_to_the_view_direction` (rays at two pixels have equal directions equal to `normalize(target - eye)`), `orthographic_rays_and_projection_round_trip` (`project(ray(p).at(t)) == p` for three pixels and t = 500, 3000), `orthographic_pixel_size_is_height_over_viewport_height`, `pose_round_trips_through_the_camera` (`Camera::from_pose(&pose).to_pose(pose.pivot) == pose` for a perspective and an orthographic pose). In `pick/tests.rs`: `first_hit_is_the_nearest_hit_point` and `picking_works_from_each_side_camera` (a sphere of radius 150 at the origin is picked at the view centre of each `side_camera(c, ZERO, 500.0, 4.0 / 3.0)`). The existing camera and pick tests keep passing unchanged except for `fov_y` reads, which become `projection` matches.
- [ ] **Step 2: Run** `cargo test -p seamwright-render view3d::` and confirm the new tests fail.
- [ ] **Step 3: Implement** the projection field, the orthographic paths, `first_hit` (with `pick` sharing its search) and `navigate.rs`. Fix every use of `fov_y` the compiler names in the render crate (the GPU module calls `projection(aspect)`, which keeps its name).
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo test -p seamwright-ui view3d` (the interface still builds and its 3D tests pass), `cargo test --doc -p seamwright-render`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add orthographic cameras, orbit, pan, zoom, framing and pivots

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every function above exists with its tests passing, and the 3D view draws as before.

### Task 4: Registered top bars

The owner asked for a bar of view settings along the top of each view, registered through the interface registry with four item kinds, so mods add items the same way the built-ins do. This task delivers the item kinds, their registration, and their drawing in a row above a panel's view. No panel registers items yet; a test mod proves each kind.

**Files:**
- Create: `src/seamwright-ui/src/top_bar.rs` (item types and drawing), `src/seamwright-ui/src/top_bar/tests.rs`
- Modify: `src/seamwright-ui/src/ui_registry.rs` (registration and lookup), `src/seamwright-ui/src/ui_registry/tests.rs`
- Modify: `src/seamwright-ui/src/dock.rs` (the bar's room above the side grid and the view), `src/seamwright-ui/src/panel_context.rs` (`PanelEnv::interface`, `PanelContext::interface`), `src/seamwright-ui/src/app.rs` (builds the interface settings into the frame's `PanelEnv`), `src/seamwright-ui/src/property_heading.rs` (`unit_list` becomes `pub(crate)`), `src/seamwright-ui/src/lib.rs` (`mod top_bar;`), `src/seamwright-ui/src/strings/tests.rs` (bar dropdown names count as used keys)

**Interfaces:**
- Consumes: `button_row::{draw_button, dropdown}` and `panel_context::command_entry` (reuse them for the toggle and the fixed dropdown); `editors::param_field` (the number field, as `TransformPanelView::ui` uses it, which gives arithmetic and units); `property_heading::unit_list`; `interface_settings` in `canvas/mod.rs` (the frame's `InterfaceSettings`); `CommandDef::start` (the number field's reader); `Session::{is_enabled, check_state}`.
- Produces (the registration methods with the same visibility as `UiRegistrar::panel_toolbar_item`):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarGroup { Start, End }
pub type BarEntriesFn = Arc<dyn Fn(&Session) -> Vec<BarEntry> + Send + Sync>;
pub enum BarEntry {
    Run { command: CommandId, params: ParamValues, label: Option<String> }, // label None: the command's own label
    Separator,
}
pub enum BarEntries { Fixed(Vec<CommandId>), Built(BarEntriesFn) }
pub enum BarItem {
    Button { command: CommandId, icon: Icon },
    Toggle { command: CommandId, icon: Icon },
    Dropdown { name: QualifiedName, label: String, entries: BarEntries }, // label: English fallback of the key "bar.<name>"
    Number { command: CommandId },
}
impl UiRegistrar<'_> {
    fn bar_button(&mut self, panel: &PanelId, group: BarGroup, command: &CommandId, icon: Icon) -> Result<(), UiRegistryError>;
    fn bar_toggle(&mut self, panel: &PanelId, group: BarGroup, command: &CommandId, icon: Icon) -> Result<(), UiRegistryError>;
    fn bar_dropdown(&mut self, panel: &PanelId, group: BarGroup, name: &QualifiedName, label: &str, entries: BarEntries) -> Result<(), UiRegistryError>;
    fn bar_number(&mut self, panel: &PanelId, group: BarGroup, command: &CommandId) -> Result<(), UiRegistryError>;
}
impl UiRegistry { fn bar_items(&self, panel: &PanelId, group: BarGroup) -> &[BarItem]; } // registration order
// new UiRegistryError variants: NotAToggle(CommandId), NotAChoice(CommandId), NotANumberCommand(CommandId)
pub(crate) struct PanelEnv<'a> { /* existing */ pub(crate) interface: &'a InterfaceSettings }
impl PanelContext<'_> { pub(crate) fn interface(&self) -> &InterfaceSettings; }
```

Rules the code must keep:
- **Registration.** An unknown panel gives `UnknownPanel`, an unknown command `UnknownCommand`, the same command twice in one panel's bar `DuplicatePlacement`. A toggle's command must have a `CheckKind::Toggle` check (`NotAToggle`). Every command of a `Fixed` list must have a `CheckKind::Choice` check (`NotAChoice`). A number item's command must have a start function and exactly one parameter, of type `Number` (`NotANumberCommand`).
- **Button:** the icon, named by the command's label, runs the command as a menu does (`PanelEffect::Invoke`).
- **Toggle:** the icon drawn pressed while the command's check is on, as grid buttons are; a click invokes the command.
- **Dropdown:** its button shows the label of the first entry whose command's check is on, or the dropdown's own label when none is, and has the dropdown's label (`bar.<name>` in the strings, falling back to `label`) as its accessible name. Opening it lists the entries: `Fixed` through `command_entry`; `Built` by calling the function each time it opens, a `Run` entry drawing its label with the command's check mark and running `PanelEffect::Run { command, params, gesture: None }` when clicked, a `Separator` as a separator. An entry whose command `Session::is_enabled` refuses is drawn disabled and cannot run. A dropdown whose entries are all disabled draws its button disabled.
- **Number field:** shows the value the command's start function gives for its one parameter, given `PanelContext::interface()`, through `param_field` (arithmetic, display units). Committing a new value runs `PanelEffect::Run` with that one parameter. A length parameter has the unit list of `unit_list` beside it, kept per scope `<panel id>` and property `<command id>` through `PanelContext::unit_override` and `PanelEffect::SetUnitOverride`. The field's accessible name is the command's label.
- **Layout.** A pane whose panel has bar items gets a strip across its full width, at the top, above the side grid and the view, which split the rest. The start group runs from the left edge, the end group ends at the right edge, each in registration order. When one row cannot hold both groups the bar wraps onto further rows (the main tool bar's rule), so no control leaves the window. A panel with no items gets no strip.

- [ ] **Step 1: Write the failing tests.** In `ui_registry/tests.rs`: `bar_items_keep_their_order_per_group`, `a_bar_item_on_an_unknown_panel_is_refused`, `a_bar_toggle_needs_a_toggle_command`, `a_fixed_dropdown_entry_needs_a_choice_command`, `a_bar_number_needs_one_number_parameter_and_a_start`, `the_same_command_twice_in_one_bar_is_refused`. In `top_bar/tests.rs`, with a test mod (namespace `bartest`, as `toolbar_buttons_wrap_instead_of_clipping` in `app/tests/accessibility.rs` builds its mod) that registers commands counting their runs and, on `view3d.main`'s start group and `canvas.pattern`'s end group, one item of each kind:

```rust
#[test] fn a_mod_adds_an_item_to_each_bar() { /* every bartest item is found by its label in both panes */ }
#[test] fn a_bar_button_runs_its_command() { /* click: run count 1 */ }
#[test] fn a_bar_toggle_draws_pressed_while_its_check_is_on() { /* node selected state false, click, true */ }
#[test] fn a_fixed_dropdown_shows_the_checked_entry_and_runs_a_picked_entry() { /* shows "Alpha"; pick "Beta": shows "Beta" */ }
#[test] fn a_built_dropdown_lists_its_entries_each_time_it_opens() { /* entries from a shared counter: second open shows the new entry */ }
#[test] fn a_built_dropdown_entry_runs_its_command_with_its_parameters() { /* run received the given parameter value */ }
#[test] fn a_disabled_dropdown_entry_does_not_run() {}
#[test] fn a_dropdown_whose_entries_are_all_disabled_is_disabled() {}
#[test] fn a_number_field_shows_the_current_value_and_runs_on_commit() { /* shows 25; type "10+5", Enter: run with 15 mm */ }
#[test] fn a_number_field_for_a_length_has_a_unit_list() { /* the unit list's accessible name is present beside the field */ }
#[test] fn the_bar_takes_room_above_the_view() { /* the 3D view's drawn rectangle starts below every bar control */ }
#[test] fn bar_controls_stay_in_reach_in_a_small_window() { /* 800 x 600: controls_out_of_reach() is empty */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui top_bar` and `cargo test -p seamwright-ui ui_registry`; confirm the new tests fail.
- [ ] **Step 3: Implement** the types, the registration, the strip in `DockBehavior::pane_ui`, the drawing in `top_bar.rs` and `PanelEnv::interface` (built in `ShellApp` from `interface_settings(&self.canvas.settings(), &self.preferences.units)` each frame).
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass, including `accessibility`, `menu_size` and `exit`), `cargo test --doc -p seamwright-ui`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add registered top bars with buttons, toggles, dropdowns and number fields

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a mod can put each of the four item kinds on any panel's bar; panels without items look as before.

### Task 5: Named views

The owner asked for named views kept in the document: each stores the camera it was saved from and that camera's position, Save Current View, Update to Current View, Rename and Delete manage them, and applying one makes its camera active at the stored position. This task delivers the `scene.view` kind, the session's last-applied view per open document, the four `scene` commands and the internal `view3d.apply_view`. The camera list that shows them comes in Task 9.

**Files:**
- Create: `src/seamwright-doc/src/scene/view.rs` (kind schema, `NamedView`, `view_of`, `view_values`)
- Modify: `src/seamwright-doc/src/scene/mod.rs` (`mod view;`, re-exports, the view schema in `kind_schemas`; `SceneKinds` unchanged), `src/seamwright-doc/src/scene/tests.rs`
- Modify: `src/seamwright-cmd/src/session.rs` (`OpenDocument::applied_view`), `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/command.rs` (`CommandContext::set_applied_view`)
- Create: `src/seamwright-cmd/src/builtin/scene/views.rs`; modify `src/seamwright-cmd/src/builtin/scene/mod.rs` (registers the commands and two messages) and `src/seamwright-cmd/src/builtin/scene/tests.rs`
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`view3d.apply_view` in `View3dMod`); create `src/seamwright-ui/src/view3d/tests/views.rs` (declare in `view3d/tests/mod.rs`)
- Modify: `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/scene.rs`

**Interfaces:**
- Consumes: Task 1's types; Task 2's `OpenDocument::view_state`, `CommandContext::set_view_state`, `Session::set_view_state`; `ParamType::{Text, Choice, Point3, Number}`; the scene mod's helpers `pn`, `qn`, `message`.
- Produces:

```rust
// seamwright_doc::scene
pub const KIND_VIEW: &str = "scene.view";
pub const GROUP_CAMERA: &str = "scene.camera"; // the view kind's one property group, label "Camera"
#[derive(Debug, Clone, PartialEq)]
pub struct NamedView { pub name: String, pub camera: ViewCamera, pub pose: CameraPose }
pub fn view_of(object: &Object) -> Option<NamedView>; // None: another kind, a missing or mistyped value, a pose CameraPose::check refuses, or a side camera in perspective
pub fn view_values(view: &NamedView) -> Vec<(ParamName, Value)>; // every parameter of the kind
// seamwright_cmd (the four command ids with the same visibility as CMD_TRANSFORM)
impl OpenDocument { pub fn applied_view(&self) -> Option<ObjectId>; }
impl CommandContext<'_> { pub fn set_applied_view(&mut self, view: Option<ObjectId>); } // applied with the run's success, as a selection is
pub const CMD_SAVE_VIEW: &str = "scene.save_view";     // label "Save Current View"
pub const CMD_UPDATE_VIEW: &str = "scene.update_view"; // label "Update to Current View"
pub const CMD_RENAME_VIEW: &str = "scene.rename_view"; // label "Rename View…", parameter "name"
pub const CMD_DELETE_VIEW: &str = "scene.delete_view"; // label "Delete View"
// seamwright_ui::view3d (crate-visible)
pub(crate) const CMD_APPLY_VIEW: &str = "view3d.apply_view"; // internal, label "Apply Named View", parameter "view"
```

Rules the code must keep:
- **Kind parameters** (group `scene.camera`, in this order): `name` Text (one line, at most 200 characters, default "View"); `camera` Choice of the seven `ViewCamera` ids (default "free"); `eye`, `target`, `up`, `pivot` Point3 (defaults: the fixed camera's eye (0, 1000, 2000), the origin, (0, 1, 0), the origin; `up` is a direction, said so in its doc); `projection` Choice "perspective" or "orthographic" (default "perspective"); `height` Number in millimetres from 1 to 1 000 000 (default 2000); `fov` Number in radians from 1° to 179° (default π/4). `view_values` writes the projection's own value and leaves the other at the default.
- **The last-applied view** lives in `OpenDocument`, starts `None`, is not saved, and is cleared when its object no longer exists (by delete, or by undo of the save), in the same pass that prunes the selection.
- **`scene.save_view`:** no parameters; adds one `scene.view` object named "View n" (n: the smallest whole number from 1 that no named view's name uses) from the active camera and its pose; one undo step; leaves the selection and the last-applied view as they are.
- **`scene.update_view`:** no parameters; writes the active camera and its pose into the last-applied view (its `camera` becomes the active camera); one undo step.
- **`scene.rename_view`:** parameter `name` (Text as the kind's), with a start function that fills the last-applied view's name; one undo step.
- **`scene.delete_view`:** no parameters; removes the last-applied view and clears it; one undo step.
- Update, Rename and Delete are disabled with the reason `scene.no_applied_view` ("Apply a named view first.") while no view is applied (`with_enabled_because`).
- **`view3d.apply_view`:** internal; parameter `view`, a `Ref` to `scene.view`; makes the view's camera active at its pose (`ViewState::set_active` through `CommandContext::set_view_state`) and makes it the last-applied view. Not a document edit: no undo step, no modified mark. A reference to an object that `view_of` refuses fails with the message `view3d.not_a_view` ("That object is not a named view.").
- Named views never appear in the object list and never draw (`SceneKinds` and `solid_of` leave them out).

- [ ] **Step 1: Write the failing tests.** In `src/seamwright-doc/src/scene/tests.rs`: `view_values_and_view_of_round_trip` (a Top orthographic and a Free perspective view), `view_of_refuses_a_side_camera_in_perspective`, `view_of_refuses_another_kind`, `the_view_kind_is_not_a_primitive` (`SceneKinds` does not contain `scene.view`; `solid_of` of a view is `None`), `named_views_round_trip_through_the_native_format`. In `src/seamwright-cmd/src/builtin/scene/tests.rs`:

```rust
#[test] fn save_view_adds_view_1_from_the_active_camera() { /* active Top at a pose: one scene.view, name "View 1", view_of == (Top, pose); undo_len + 1 */ }
#[test] fn save_view_takes_the_first_free_number() { /* views "View 1" and "View 3" exist: the new one is "View 2" */ }
#[test] fn save_view_leaves_the_applied_view() { /* applied stays Some(first) */ }
#[test] fn update_view_writes_the_active_camera_into_the_applied_view() { /* applied Front view, active now Free at another pose: view_of == (Free, that pose) */ }
#[test] fn rename_view_renames_the_applied_view() { /* name "Back three quarter" */ }
#[test] fn delete_view_removes_the_applied_view_and_clears_it() {}
#[test] fn update_rename_and_delete_are_disabled_with_no_applied_view() { /* disabled_reason == scene.no_applied_view */ }
#[test] fn undoing_the_save_of_the_applied_view_clears_the_applied_view() {}
#[test] fn each_named_view_command_runs_undoes_and_compares() { /* for each of the four: run, undo, the document equals the one before the run */ }
#[test] fn each_open_document_keeps_its_own_applied_view() {}
```

  In `src/seamwright-ui/src/view3d/tests/views.rs`: `applying_a_view_makes_its_camera_active_at_its_pose` (save from Free, move Free through `Session::set_view_state`, apply: `active_pose()` equals the saved pose, `applied_view() == Some(id)`), `applying_a_view_leaves_the_document_unmodified`, `applying_another_object_fails_with_not_a_view`. Add exit rows to `exit_cases/scene.rs` for the four commands: Save checks one `scene.view` added and one more undo step; Update, Rename and Delete each set up by running `scene.save_view`, applying it with `shell.run_pattern("view3d.apply_view", &[("view", Value::Ref(Some(id)))])` and moving the Free camera through `shell.app_mut().session_mut().set_view_state(..)`, then check their effect (Rename's prompt values: `&[("Name", "Front detail")]`).
- [ ] **Step 2: Run** `cargo test -p seamwright-doc scene::`, `cargo test -p seamwright-cmd scene` and `cargo test -p seamwright-ui view3d`; confirm the new tests fail.
- [ ] **Step 3: Implement.** Add the strings: `kind.scene.view`, each `param.kind.scene.view.*`, the choice keys the strings test names, `property.scene.camera`, `command.scene.save_view` and the other three, `param.command.scene.rename_view.name`, `command.view3d.apply_view`, `param.command.view3d.apply_view.view`, `message.scene.no_applied_view`, `message.view3d.not_a_view`.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`, `cargo test -p seamwright-cmd`, `cargo test -p seamwright-ui` (the exit tests included), `cargo test --doc -p seamwright-doc -p seamwright-cmd`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add named views to the scene

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: views are saved, updated, renamed and deleted as one undo step each, applying one moves the camera without touching the undo history, and every new listed command has an exit row.

### Task 6: Gizmo axes and snap settings

The owner asked for the 3D gizmo to work in world or relative axes, following the last-selected primitive's rotation in Relative, and for move, turn and scale snapping with settable steps and their own toggles, with Ctrl still snapping when a toggle is off. This task delivers both in the gizmo maths, keeps the 3D view working with World axes and the default steps, and repeats the gizmo tests under orthographic and side cameras. The settings that feed them come in Tasks 7 and 10.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gizmo.rs`, `src/seamwright-render/src/view3d/gizmo/tests.rs`, `src/seamwright-render/src/view3d/mod.rs` (re-export `GizmoSnap`)
- Modify: `src/seamwright-ui/src/view3d/view.rs` (build `Gizmo` with `axes: DMat3::IDENTITY` and `snap: GizmoSnap::default()`; pass Ctrl as `ctrl`)

**Interfaces:**
- Consumes: Task 3's `Camera` (orthographic), `side_camera`; `rotation_matrix`.
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GizmoSnap {
    pub move_on: bool, pub move_step: f64,   // millimetres
    pub turn_on: bool, pub turn_step: f64,   // radians
    pub scale_on: bool, pub scale_step: f64, // ratio: 0.1 is 10 %
}
impl Default for GizmoSnap { /* all off; 10.0, PI / 12.0, 0.1 */ }
pub struct Gizmo { pub mode: GizmoMode, pub centre: DVec3, pub axes: DMat3, pub snap: GizmoSnap } // axes: columns are the gizmo's X, Y and Z
pub struct GizmoPointer { pub from: DVec2, pub to: DVec2, pub ctrl: bool } // ctrl replaces step
```

Rules the code must keep:
- Every arrow, plane square, ring and scale box uses the column of `axes` in place of the world axis: hit testing, drawing and dragging. A move moves along that column (or in the plane of two columns), a turn turns about that column through the centre.
- A scale box still changes the shape size it changes today (X: width or radius, Y: height, Z: depth or radius); with `axes` set to a primitive's rotation, the box's drawn direction is that size's own direction.
- A move, turn or scale snaps to its step when `pointer.ctrl` is held or its toggle is on. The constants `MOVE_STEP`, `ROTATE_STEP` and `SCALE_STEP` go: `GizmoSnap::default()` holds their values.

- [ ] **Step 1: Write the failing tests** in `gizmo/tests.rs`:

```rust
#[test] fn relative_axes_follow_a_rotated_primitive() { /* axes = rotation_matrix((0, FRAC_PI_4, 0)): the X arrow's tip projects along the rotated X; dragging it 100 points moves the position along the rotated X only */ }
#[test] fn relative_turn_turns_about_the_rotated_axis() {}
#[test] fn relative_scale_box_is_drawn_along_the_shapes_own_axis() {}
#[test] fn move_snaps_to_the_step_with_the_toggle_on() { /* move_on, move_step 25: the moved x is a multiple of 25 */ }
#[test] fn move_snaps_with_ctrl_and_the_toggle_off() { /* default snap, ctrl: multiple of 10 */ }
#[test] fn turn_snaps_to_a_set_step() { /* turn_on, turn_step 30°: the angle is a multiple of 30° */ }
#[test] fn scale_snaps_to_a_set_step() { /* scale_on, scale_step 0.25: the factor - 1 is a multiple of 0.25 */ }
#[test] fn hit_and_drag_under_an_orthographic_camera() { /* the existing arrow, plane, ring and box hit and drag checks, with Camera { projection: Orthographic { height: 2000.0 }, ..fixed() } */ }
#[test] fn hit_and_drag_from_each_side_camera() { /* the same checks from side_camera(c, centre, 400.0, 4.0 / 3.0) for the six, skipping handles seen edge on as the gizmo itself does */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-render gizmo`; confirm the new tests fail.
- [ ] **Step 3: Implement** the axes and snap fields and update every `Gizmo` and `GizmoPointer` construction in the render and UI crates.
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo test -p seamwright-ui view3d` (the existing 3D gizmo tests pass unchanged), `cargo test --doc -p seamwright-render`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add relative gizmo axes and settable snap steps to the gizmo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the gizmo takes its axes and snap settings as inputs, and the 3D view behaves as before.

### Task 7: Pivot, axes and snap settings, and the 2D bar

The owner asked for the pivot mode, the gizmo axes and the snap toggles and steps to be stored with the canvas's own snap settings, so 2D and 3D snap settings live together, and for the 2D canvas's bar to hold grid snap on or off and the snap step. This task delivers the settings, the requests that change them, the interface settings that report the steps, and the 2D bar's two items. Focus joins the bar in Task 11.

**Files:**
- Modify: `src/seamwright-ui/src/canvas/settings.rs`, `src/seamwright-ui/src/canvas/settings/tests.rs`
- Modify: `src/seamwright-ui/src/canvas/shared.rs` (requests), `src/seamwright-ui/src/canvas/mod.rs` (`interface_settings`, setting names, the 2D bar in `CanvasUiMod`)
- Create: `src/seamwright-ui/src/canvas/tests/bar.rs` (declare in `canvas/tests/mod.rs`)
- Modify: `src/seamwright-ui/src/icons.rs` (`MAGNET`)

**Interfaces:**
- Consumes: Task 3's `PivotMode`, `GizmoAxes`; Task 4's `bar_toggle`, `bar_number`, `BarGroup`; `CMD_TOGGLE_GRID_SNAP`, `CMD_SET_SNAP_STEP`, `PANEL_CANVAS`.
- Produces (crate-visible):

```rust
pub(crate) struct CanvasSettings { /* existing */
    pub(crate) pivot_mode: PivotMode,  // default Origin;  JSON "pivot_mode": "origin" | "selection" | "smart"
    pub(crate) gizmo_axes: GizmoAxes,  // default World;   JSON "gizmo_axes": "world" | "relative"
    pub(crate) move_snap: bool,        // default false;   JSON "move_snap"
    pub(crate) move_step: f64,         // millimetres, default 10;  JSON "move_step"
    pub(crate) turn_snap: bool,        // default false;   JSON "turn_snap"
    pub(crate) turn_step: f64,         // radians, default PI / 12; JSON "turn_step"
    pub(crate) scale_snap: bool,       // default false;   JSON "scale_snap"
    pub(crate) scale_step: f64,        // percent, default 10;      JSON "scale_step"
}
pub(crate) enum CanvasRequest { /* existing */ SetPivotMode(PivotMode), SetGizmoAxes(GizmoAxes),
    ToggleMoveSnap, ToggleTurnSnap, ToggleScaleSnap, SetMoveStep(f64), SetTurnStep(f64), SetScaleStep(f64) }
pub(crate) const SETTING_MOVE_STEP: &str = "view3d.move_step";   // Value::mm
pub(crate) const SETTING_TURN_STEP: &str = "view3d.turn_step";   // a Number in Unit::Radian
pub(crate) const SETTING_SCALE_STEP: &str = "view3d.scale_step"; // a Number in Unit::Dimensionless, percent
```

Rules the code must keep:
- `from_json` gives each new field its default when it is absent, and when its value is not one it allows (an unknown id, a step that is not positive and finite), as the existing fields do; `to_json` writes every field.
- The eight requests are settings requests: `CanvasShared::post` applies them at once and marks the settings changed, as it does `SetSnapStep`, so `canvas.json` is saved by the existing path.
- `interface_settings` adds the three steps under the three setting names.
- `CanvasUiMod` registers on `canvas.pattern`'s end group, in order: `bar_toggle(canvas.toggle_grid_snap, Icon::MAGNET)`, `bar_number(canvas.set_snap_step)`.

- [ ] **Step 1: Write the failing tests.** In `canvas/settings/tests.rs`: `new_settings_have_the_view_defaults` (Origin, World, three toggles off, 10 mm, π/12, 10 %), `view_settings_round_trip_through_json`, `absent_view_settings_take_their_defaults`, `bad_view_settings_take_their_defaults` (`"pivot_mode": "corner"`, `"move_step": -1`). In `canvas/tests/bar.rs`:

```rust
#[test] fn the_canvas_bar_holds_grid_snap_and_the_snap_step() { /* both found by label in the canvas pane, start group empty */ }
#[test] fn the_grid_snap_toggle_follows_and_changes_the_setting() { /* click: settings().snap_grid flips; the node's selected state follows */ }
#[test] fn the_snap_step_field_shows_and_sets_the_step() { /* shows 25; type "40", Enter: settings().snap_step == 40.0 */ }
#[test] fn view_setting_requests_change_the_settings_at_once() { /* post each of the eight: settings() shows it before the next frame, and the changed flag is set */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui canvas::`; confirm the new tests fail.
- [ ] **Step 3: Implement** the fields, requests, setting names and bar registration.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass, `icons` and `accessibility` included), `cargo test --doc -p seamwright-ui`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Store pivot, axes and snap settings with the canvas settings and add the 2D bar

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the canvas pane shows a bar with grid snap and its step, and the 3D settings live in `canvas.json`.

### Task 8: Wireframe, shaded and lit display

The owner asked for wireframe, shaded and lit display modes in the 3D view, with the ground grid, the gizmo and the selection highlight in every mode. This task delivers the three modes in the renderer and makes the 3D view draw in the active project's display mode. The commands that switch it come in Task 9.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs`, `src/seamwright-render/src/view3d/gpu/view3d.wgsl`, `src/seamwright-render/src/view3d/gpu/tests.rs`
- Modify: `src/seamwright-ui/src/view3d/view.rs` (the scene's display mode from the active document; the scene key includes it so a change uploads the scene again)

**Interfaces:**
- Consumes: Task 1's `DisplayMode`; Task 2's `OpenDocument::view_state`.
- Produces:

```rust
pub struct View3dScene { pub solids: Vec<SceneSolid>, pub gizmo: Option<GizmoDrawing>, pub display: DisplayMode }
```

Rules the code must keep:
- **Wireframe:** each solid's draw mesh drawn as its triangle edges (three lines per triangle) in a line-list pipeline with a depth test, no faces. Body colour `[0.70, 0.72, 0.76]`, selected `[0.95, 0.65, 0.20]`, through the flat colour shader entry.
- **Shaded:** the faces in their colour with no light term: a new fragment entry beside `solid_fs` that returns the colour unchanged.
- **Lit:** unchanged (`0.25 + 0.75 · max(0, n · to_eye)`).
- The grid and the gizmo draw after the solids in every mode, as today. Every pipeline stays on one sample and `Depth32Float`.

- [ ] **Step 1: Write the failing tests** in `gpu/tests.rs` (offscreen, `Camera::fixed()`, one 200 mm cube from `default_values` at the origin unless stated):

```rust
#[test] fn wireframe_draws_edges_and_leaves_faces_empty() { /* the pixel of (0, 175, 100) on the front face is the background colour; the pixel of (0, 200, 100) on the front top edge is not */ }
#[test] fn shaded_faces_have_one_colour_without_light() { /* the pixels of (0, 175, 100) on the front face and (0, 200, -50) on the top face are equal in Shaded and differ in Lit */ }
#[test] fn lit_draws_as_before() { /* the existing lit expectation for the front face pixel holds */ }
#[test] fn the_selection_colour_shows_in_every_mode() { /* selected cube: a face pixel (Shaded, Lit) or edge pixel (Wireframe) is nearer the selected colour than the body colour */ }
#[test] fn the_grid_and_gizmo_draw_in_every_mode() { /* a grid line pixel away from the cube and a gizmo arrow pixel are not the background in all three modes */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-render gpu`; confirm the new tests fail.
- [ ] **Step 3: Implement** the pipelines, the shader entry and the upload of edge lines when the scene's mode is Wireframe; set `display` in `view.rs` from `open.view_state().display()` (Lit with no open document).
- [ ] **Step 4: Run** `cargo test -p seamwright-render`, `cargo test -p seamwright-ui view3d`, `cargo test --doc -p seamwright-render`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add wireframe and shaded display to the 3D renderer

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the 3D view draws in the project's display mode, Lit by default, as before.

### Task 9: The 3D view's commands, bar and menus

The owner asked for the camera, projection, display, pivot, axes and snap settings to be registered commands, shown in a bar along the top of the 3D view and reachable from the menus, the palette and the keymap, with the cameras on the digit keys. This task delivers the `view3d` commands, the 3D bar, the menu entries and the shortcuts. Focus joins the bar in Task 11.

**Files:**
- Create: `src/seamwright-ui/src/view3d/commands.rs` (the command definitions, so `view3d/mod.rs` stays small)
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`View3dMod::new(shared, canvas)` registers them; `View3dUiMod` registers the 3D bar; `View3dShared::rect` is no longer test-only)
- Create: `src/seamwright-ui/src/view3d/tests/commands.rs`, `src/seamwright-ui/src/view3d/tests/bar.rs` (declare in `view3d/tests/mod.rs`)
- Modify: `src/seamwright-ui/src/shell_mod.rs` (`assemble_registry` passes the `CanvasShared` to `View3dMod::new`)
- Modify: `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/icons.rs`
- Modify: `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`

**Interfaces:**
- Consumes: Task 1's types; Task 2's `CommandContext::set_view_state`; Task 3's `Camera::{from_pose, to_pose}`, `side_camera`, `bounding_sphere`, `PivotMode`, `GizmoAxes`; Task 4's bar registration; Task 5's `CMD_APPLY_VIEW`, `view_of`, `KIND_VIEW` and the four `scene` commands; Task 7's requests, setting names and fields; `solid_of`.
- Produces (crate-visible ids; labels in quotes; every one a `view3d` command):

| Commands | Check | Shortcut | Effect |
|---|---|---|---|
| `view3d.camera_free` "Free Camera", `camera_top` "Top", `camera_bottom` "Bottom", `camera_front` "Front", `camera_back` "Back", `camera_left` "Left", `camera_right` "Right" | Choice: the active camera | 0, 5, 6, 1, 2, 3, 4 | make the camera active at its pose; a side camera with no pose yet is first set to `side_camera(c, centre, radius, aspect)` of the whole scene's `bounding_sphere`, with the aspect of `View3dShared::rect()` (1 before the view has drawn) and pivot at the sphere centre |
| `view3d.projection_perspective` "Perspective", `projection_orthographic` "Orthographic" | Choice: the active camera's projection kind | none | set Free's projection as the Choices section says; disabled with the reason `view3d.free_only` ("Only the Free camera can change its projection.") unless Free is active |
| `view3d.display_wireframe` "Wireframe", `display_shaded` "Shaded", `display_lit` "Lit" | Choice: the display mode | none | set the display mode |
| `view3d.pivot_origin` "Origin Pivot", `pivot_selection` "Selection Pivot", `pivot_smart` "Smart Pivot" | Choice: `settings().pivot_mode` | none | post `SetPivotMode` |
| `view3d.axes_world` "World Axes", `axes_relative` "Relative Axes" | Choice: `settings().gizmo_axes` | none | post `SetGizmoAxes` |
| `view3d.toggle_move_snap` "Snap Moves", `toggle_turn_snap` "Snap Turns", `toggle_scale_snap` "Snap Scaling" | Toggle: the setting | none | post the toggle request |
| `view3d.set_move_step` "Move Snap Step…" (`step`: Number, mm, 0.001 to 1000), `set_turn_step` "Turn Snap Step…" (`step`: Number, radians, 0.1° to 180°), `set_scale_step` "Scale Snap Step…" (`step`: Number, dimensionless percent, 0.1 to 1000) | none | none | post the step request; each has a start function that reads its setting name from the `InterfaceSettings`, as `snap_step_start` does |

The camera, projection and display commands change the view state only through `CommandContext::set_view_state` (no undo step, no modified mark). With no open document their checks are off and a run changes nothing, as a selection change with no document does.

```rust
// view3d/commands.rs, crate-visible: one const per id above, e.g.
pub(crate) const CMD_CAMERA_FREE: &str = "view3d.camera_free";
pub(crate) fn camera_command(camera: ViewCamera) -> &'static str; // the id of the camera's radio command
// View3dMod
pub(crate) fn new(shared: View3dShared, canvas: CanvasShared) -> View3dMod;
```

**The 3D bar** (`view3d.main`), registered by `View3dUiMod`:
- Start group, in order:
  1. `bar_dropdown(view3d.camera, "Camera", Built)`: the seven camera commands; a separator; one `Run` entry per named view in the active document (object id order; label the view's name; command `view3d.apply_view` with `view` = its id); a separator; `scene.save_view`, `scene.update_view`, `scene.rename_view`, `scene.delete_view`. With no named view the middle part and its separator are left out.
  2. `bar_dropdown(view3d.projection, "Projection", Fixed[perspective, orthographic])`.
  3. `bar_dropdown(view3d.display, "Display", Fixed[wireframe, shaded, lit])`.
- End group, in order: `bar_dropdown(view3d.pivot, "Pivot", Fixed[origin, selection, smart])`; `bar_dropdown(view3d.axes, "Axes", Fixed[world, relative])`; `bar_toggle(toggle_move_snap, Icon::ARROWS_UP_DOWN_LEFT_RIGHT)`, `bar_number(set_move_step)`; `bar_toggle(toggle_turn_snap, Icon::ROTATE)`, `bar_number(set_turn_step)`; `bar_toggle(toggle_scale_snap, Icon::UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER)`, `bar_number(set_scale_step)`.
- The left-edge grid keeps only its add buttons and Transform with its mode dropdown.

**Menus** (`sections.rs` constants, `PLACEABLE` grows by the new placeable sections, `menu_skeleton.rs` slots, `builtin_tree.rs` rows):
- View menu, a new section after `VIEW_DISPLAY` holding three submenus: `Text::MenuCamera` "Camera" (sections: the seven cameras; the two projections; the three pivots), `Text::MenuNamedViews` "Named Views" (save, update, rename, delete), `Text::MenuDisplayMode` "Display Mode" (the three modes).
- Tools menu, the submenu that holds `TRANSFORM_COMMANDS`: a new section after it with the two axes commands.
- View menu, the Snapping submenu: the three snap toggles join `SNAP_TARGETS`; the three step commands join `SNAP_SETTINGS`.

- [ ] **Step 1: Write the failing tests.** In `view3d/tests/commands.rs`:

```rust
#[test] fn each_camera_command_makes_its_camera_active() { /* active() == the camera; check_state is Choice on for it and off for the other six */ }
#[test] fn a_side_camera_is_framed_on_the_scene_at_first_use() { /* a sphere of radius 150 at (0, 150, 0); camera_top: pose target == bounding centre, Orthographic height == 2 * radius * max(1, 1 / aspect) */ }
#[test] fn a_side_camera_keeps_its_pose_when_used_again() { /* Top, move its pose, Free, Top: the moved pose */ }
#[test] fn the_digit_keys_choose_the_cameras() { /* press "0".."6": Free, Front, Back, Left, Right, Top, Bottom */ }
#[test] fn projection_commands_are_disabled_unless_free_is_active() { /* reason view3d.free_only */ }
#[test] fn switching_free_projection_keeps_the_height_seen_at_the_target() { /* perspective -> orthographic: height == 2 * depth * tan(fov / 2); back: fov == FRAC_PI_4 and 2 * depth' * tan(FRAC_PI_8) == that height */ }
#[test] fn display_commands_set_the_display_mode() {}
#[test] fn view_commands_leave_the_document_unmodified() { /* after cameras, projection and display: is_modified false, undo_len unchanged */ }
#[test] fn pivot_axes_and_snap_commands_change_the_canvas_settings() {}
#[test] fn step_commands_set_their_steps_and_start_from_the_current_value() { /* set_move_step 25 mm; the start values give 25 mm */ }
```

  In `view3d/tests/bar.rs`: `the_3d_bar_holds_its_items_in_order` (start: Camera, Projection, Display; end: Pivot, Axes, the three toggle and field pairs), `the_camera_list_shows_the_active_camera` (after applying a view saved from Front the list reads "Front"), `the_camera_list_lists_named_views_and_applies_one`, `update_rename_and_delete_are_disabled_in_the_camera_list_with_no_applied_view`, `the_projection_list_is_disabled_unless_free_is_active`, `the_left_grid_keeps_only_its_tools`. Add exit rows for every new listed command to `exit_cases/view3d.rs` (each checks the state or setting it changes; side cameras set up from another camera; the step rows' values: `&[("Step", "25")]`, the label as the prompt shows it), and update `menu_tree.rs`'s expected tree with the new submenus and entries.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d`; confirm the new tests fail.
- [ ] **Step 3: Implement.** Strings: `command.view3d.*` for every command, `param.command.view3d.set_*_step.step`, `message.view3d.free_only`, `bar.view3d.camera`, `bar.view3d.projection`, `bar.view3d.display`, `bar.view3d.pivot`, `bar.view3d.axes`, and the three `Text` menu titles. Icons: the three named above, each in the list `every_icon_has_a_glyph_in_the_bundled_font` walks.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (all pass: `exit`, `menu_size`, `menu_tree`, `accessibility`, `strings`, `icons` and the keymap clash checks included), `cargo test --doc -p seamwright-ui`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the 3D view's camera, display and snap commands, its bar and menus

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every 3D view setting is a command reachable from the bar, the menus, the palette and (for the cameras) the digit keys, and the menus stay one column at 800 by 600.

### Task 10: The 3D view through the active camera

The owner asked for picking and the gizmo to work under every camera and under orthographic projection, and for the gizmo to use the chosen axes and snap settings. This task delivers a 3D view that draws, picks and drags through the active project's active camera, passes camera changes to the session without an undo step, and feeds the gizmo the axes and snap settings. Mouse navigation comes in Task 12.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/mod.rs` (`View3dUiMod::new(shared, canvas)` hands the `CanvasShared` to the view)
- Modify: `src/seamwright-ui/src/panel_context.rs` (`PanelEffect::SetViewState`, `PanelContext::set_view_state`), `src/seamwright-ui/src/app.rs` (applies the effect; builds `View3dUiMod` with the canvas)
- Modify: `src/seamwright-ui/src/fixtures.rs` (`view3d_point` projects through the active camera)
- Create: `src/seamwright-ui/src/view3d/tests/camera.rs` (declare in `view3d/tests/mod.rs`); modify `src/seamwright-ui/src/view3d/tests/gizmo.rs`

**Interfaces:**
- Consumes: Tasks 1 to 9.
- Produces (crate-visible):

```rust
pub(crate) enum PanelEffect { /* existing */ SetViewState(ViewState) } // applied to the active document by Session::set_view_state
impl PanelContext<'_> { pub(crate) fn set_view_state(&mut self, state: ViewState); }
```

Rules the code must keep:
- The camera of every frame is `Camera::from_pose(open.view_state().active_pose())` of the active document, or `Camera::fixed()` with no document; drawing, the pick ray and the gizmo's hit, drawing and drag all use it.
- The gizmo's `axes` are `DMat3::IDENTITY` under World, and under Relative `rotation_matrix` of the rotation of the last primitive in the selection's order. Its `snap` is built from the canvas settings: `move_step` millimetres, `turn_step` radians, `scale_step / 100` as a ratio, with the three toggles.
- `ShellApp` applies `SetViewState` with `Session::set_view_state` on the active document's handle; nothing else changes.

- [ ] **Step 1: Write the failing tests.** In `view3d/tests/camera.rs`: `the_view_draws_through_the_active_camera` (Top active: `view3d_point(ZERO)` is the view rectangle's centre within 0.5 points), `clicking_a_primitive_from_the_top_camera_selects_it`, `clicking_a_primitive_under_an_orthographic_free_camera_selects_it`, `a_set_view_state_effect_leaves_the_document_unmodified`. In `view3d/tests/gizmo.rs`: `dragging_the_x_arrow_under_an_orthographic_camera_moves_by_the_pointer_travel` (100 points move `100 × height / view height in points` millimetres within 1e-6), `relative_axes_drag_along_the_last_selected_primitives_x_axis` (a cube turned π/4 about Y, Relative Axes: the X arrow drag moves along (cos π/4, 0, −sin π/4)), `the_move_snap_toggle_snaps_a_drag_to_the_move_step` (toggle on, step 25: x is a multiple of 25), `ctrl_snaps_a_drag_with_the_toggle_off`. The existing 3D tests keep passing.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d`; confirm the new tests fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`, `cargo test --doc -p seamwright-ui`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Draw, pick and drag the gizmo through the active camera

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: choosing Top from the bar shows the scene from above, clicks still pick, and the gizmo follows the axes and snap settings.

### Task 11: Focus

The owner asked for one Focus action on F, for 2D and 3D, that frames the selected objects or points in the view under the pointer; Zoom to Selection is replaced by it and Freehand Piece moves to Shift+F. This task delivers `view.focus`, its routing to the view under the pointer (else the focused view), the canvas framing (the Zoom to Selection logic), the 3D framing, and Focus on both bars.

**Files:**
- Create: `src/seamwright-ui/src/view_mod.rs` (`ViewMod`, namespace `view`); modify `src/seamwright-ui/src/lib.rs` (`mod view_mod;`)
- Modify: `src/seamwright-ui/src/shell_mod.rs` (`ShellRequest::FocusView`; `assemble_registry` adds `ViewMod` after `View3dMod`), `src/seamwright-ui/src/app.rs` (handles the request), `src/seamwright-ui/src/dock.rs` (pane rectangles and the frame request), `src/seamwright-ui/src/panel_context.rs` (`PaneFocus::frame`, `PanelContext::take_frame_request`)
- Modify: `src/seamwright-ui/src/canvas/mod.rs` (remove `CMD_ZOOM_SELECTION` and its simple-command row; Focus on the 2D bar), `src/seamwright-ui/src/canvas/shared.rs` (remove `CanvasRequest::ZoomSelection`), `src/seamwright-ui/src/canvas/view.rs` (frame on request; the context entry invokes `view.focus`), `src/seamwright-ui/src/canvas/tests/selection.rs`, `src/seamwright-ui/src/canvas/tests/bar.rs`
- Modify: `src/seamwright-ui/src/view3d/view.rs` (3D framing), `src/seamwright-ui/src/view3d/mod.rs` (Focus on the 3D bar); create `src/seamwright-ui/src/view3d/tests/focus.rs` (declare in `view3d/tests/mod.rs`)
- Modify: `src/seamwright-ui/src/builtin_tree.rs` (the `VIEW_ZOOM` row runs `view.focus` where Zoom to Selection was), `src/seamwright-ui/src/icons.rs` (`EXPAND`), `src/seamwright-ui/strings/en.json`
- Modify: `src/seamwright-ui/src/app/tests/exit_cases/mod.rs` (`mod view;`, its rows in `cases()`), `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs` (drop the Zoom to Selection row); create `src/seamwright-ui/src/app/tests/exit_cases/view.rs`; modify `src/seamwright-ui/src/app/tests/menu_tree.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/tools.rs` (Freehand Piece's default shortcut `Shift+F`) and the cmd tests that name its chord

**Interfaces:**
- Consumes: Task 3's `frame`, `bounding_sphere`; Task 4's `bar_button`; Task 10's `PanelContext::set_view_state`; `ShellBus`; the canvas's `selection_bounds` and `fit`.
- Produces (crate-visible):

```rust
pub(crate) const CMD_FOCUS: &str = "view.focus"; // label "Focus", default shortcut F
pub(crate) struct ViewMod { /* bus: ShellBus */ }
impl ViewMod { pub(crate) fn new(bus: ShellBus) -> ViewMod; }
pub(crate) enum ShellRequest { /* existing */ FocusView }
impl PanelContext<'_> { pub(crate) fn take_frame_request(&mut self) -> bool; } // true once, in the frame the pane is asked to frame
```

Rules the code must keep:
- **Routing.** The dock records each drawn pane's rectangle every frame. `FocusView` picks the pane whose last rectangle holds the pointer's latest position; with none, the focused pane. It asks that pane to frame on the next frame and then forgets the request whether or not the pane took it, so a pane that does not frame (any panel but the two views) does nothing.
- **2D:** the canvas frames the selected pieces, lines or points, or every piece with nothing selected, exactly as `CanvasRequest::ZoomSelection` did; that request, `canvas.zoom_selection` and its `Mod+Shift+0` chord go, and the string `command.canvas.zoom_selection` goes.
- **3D:** the view frames `bounding_sphere` of the selected primitives' solids, or of every primitive with none selected, through `frame` with the view's aspect, keeping the camera's projection (a side camera stays orthographic). Under Selection and Smart pivots the pose's pivot becomes the sphere centre; under Origin it stays the origin. The pose goes to the active camera through `PanelContext::set_view_state`.
- Both bars end with `bar_button(view.focus, Icon::EXPAND)` as the last item of their end group.

- [ ] **Step 1: Write the failing tests.** In `view3d/tests/focus.rs`:

```rust
#[test] fn f_frames_the_selected_primitive_in_the_3d_view_under_the_pointer() { /* a sphere of radius 150 at (500, 150, 0) selected, pointer over the view, press F: target == (500, 150, 0) and the sphere fits as frame() says */ }
#[test] fn f_with_nothing_selected_frames_every_primitive() {}
#[test] fn focus_in_a_side_camera_stays_orthographic() {}
#[test] fn focus_moves_the_pivot_in_selection_and_smart_modes_and_not_in_origin_mode() {}
#[test] fn f_with_the_pointer_over_neither_view_acts_on_the_focused_view() { /* focus the 3D view by a click, pointer over the menu bar, F: the 3D camera framed, the canvas view unchanged */ }
#[test] fn f_does_nothing_when_the_focused_panel_is_not_a_view() { /* object list focused, pointer over the menu bar: both views unchanged */ }
#[test] fn the_focus_button_on_the_3d_bar_frames_the_3d_view() {}
```

  In `canvas/tests/selection.rs`: the test that ran `canvas.zoom_selection` runs `view.focus` with the pointer over the canvas and keeps its expectations; add `f_frames_the_selected_piece_in_the_canvas_under_the_pointer`. In `canvas/tests/bar.rs`: `the_focus_button_on_the_canvas_bar_frames_the_canvas`. In `src/seamwright-cmd/src/builtin/pattern/` tests: `freehand_piece_is_on_shift_f`. In `exit_cases/view.rs`: one row for `view.focus` (setup: a 100 × 50 mm rectangle, three `canvas.zoom_in` runs, a click on empty canvas so the canvas has the focus; check: the canvas view's centre is the rectangle's centre). Update `menu_tree.rs` (Focus in place of Zoom to Selection).
- [ ] **Step 2: Run** `cargo test -p seamwright-ui focus` and `cargo test -p seamwright-cmd freehand`; confirm the new tests fail.
- [ ] **Step 3: Implement.** Strings: `command.view.focus`.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`, `cargo test -p seamwright-ui` (the keymap clash checks, `exit`, `menu_size` and `accessibility` included), the doc tests of both crates, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add Focus on F for the canvas and the 3D view

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: F frames the selection in whichever view the pointer is over, Shift+F starts Freehand Piece, and Zoom to Selection is gone from the code and the menus.

### Task 12: Mouse navigation in the 3D view

The owner asked for right-drag orbit, middle-drag pan and wheel zoom toward the pointer, with a right press and release that does not move past the canvas's click distance staying a click, the three pivot modes for Free, and a preference, off by default, that makes an orbit in a side camera hand over to the Free camera at the side view. This task delivers the mouse handling, the default orbit gesture, the preference and its checkbox.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs`; create `src/seamwright-ui/src/view3d/tests/navigation.rs` (declare in `view3d/tests/mod.rs`)
- Modify: `src/seamwright-ui/src/navigation.rs`, `src/seamwright-ui/src/navigation/tests.rs` (default orbit; the new flag)
- Modify: `src/seamwright-ui/src/prefs/json.rs`, `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/prefs_window.rs`, `src/seamwright-ui/src/prefs_window/tests.rs`
- Modify: `src/seamwright-ui/src/canvas/navigation.rs` (`wheel_factor` becomes `pub(crate)`), `src/seamwright-ui/src/canvas/select.rs` (`CLICK_SLOP_POINTS` becomes `pub(crate)`)
- Modify: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/fixtures.rs` (3D right-drag, middle-drag, right-click and wheel helpers)

**Interfaces:**
- Consumes: Task 3's `orbit`, `pan`, `zoom`, `orbit_pivot`, `first_hit`; Task 10's `set_view_state`; `PanelContext::navigation`; `wheel_factor`; `CLICK_SLOP_POINTS` (4.0 points).
- Produces (crate-visible):

```rust
pub(crate) struct NavigationMap { /* existing */ pub(crate) orbit_side_switches_free: bool } // default false
// NavigationMap::default().orbit == Some(DragGesture { button: Secondary, no modifiers, no held key })
// Text::PrefsOrbitSideSwitchesFree: "Orbiting a side view switches to the Free camera"
```

Rules the code must keep:
- **Gestures.** The view reads the orbit and pan gestures from `cx.navigation()`. A press of the orbit gesture's button is a click until the pointer moves `CLICK_SLOP_POINTS` from the press; a release before that moves no camera. Past it the drag orbits; every frame computes `orbit(camera_at_press, pivot, travel)` from the press, never step by step. The pan gesture pans the same way with `pan` from the camera at the press. A primary press keeps its pick and gizmo behaviour.
- **Wheel.** Each wheel event zooms by `wheel_factor` of its unit and amount toward the pointer, with `first_hit` of the primitives under the pointer as the hit under perspective. The wheel zooms whatever the map's wheel action is.
- **Pivot** (Free only): at the moment a drag becomes an orbit, `orbit_pivot(settings.pivot_mode, camera, viewport, all primitive solids, selected primitive solids)`; the pose's `pivot` field records it.
- **Side cameras.** Pan and zoom work in every camera. An orbit in a side camera does nothing while the preference is off. With it on, at the moment the drag becomes an orbit, Free takes the side camera's eye, target, up and orthographic height exactly, becomes active, and the drag carries on as a Free orbit from that pose (pivot chosen as above).
- **Preference.** `orbit_side_switches_free` is saved in the navigation object of the preferences file as `"orbit_side_switches_free"`. A file without the member reads it as false instead of being refused (the one member of that object allowed to be absent), so an older preferences file keeps its other values. The Preferences window's Navigation page has a checkbox for it labelled by `Text::PrefsOrbitSideSwitchesFree`.
- Every camera change goes through `PanelContext::set_view_state`.

- [ ] **Step 1: Write the failing tests.** In `view3d/tests/navigation.rs`:

```rust
#[test] fn right_drag_orbits_the_free_camera() { /* drag 60 points right: eye.x < 0, |eye - pivot| kept */ }
#[test] fn middle_drag_pans() { /* the world point under the press is under the release point within 0.5 points */ }
#[test] fn wheel_zooms_toward_the_pointer() { /* one notch in over a primitive: the hit stays under the pointer, the eye nearer */ }
#[test] fn a_right_click_without_movement_leaves_the_camera() {}
#[test] fn a_right_drag_of_three_points_is_a_click_and_five_points_orbits() {}
#[test] fn orbit_in_a_side_camera_with_the_preference_off_does_nothing() {}
#[test] fn orbit_in_a_side_camera_with_the_preference_on_hands_free_the_exact_side_view() { /* Right active; drag: active Free, Orthographic with Right's height, and with zero further travel past the slop eye and target equal Right's */ }
#[test] fn selection_pivot_turns_about_the_selection_centre() {}
#[test] fn smart_pivot_turns_about_the_hit_under_the_view_centre() {}
#[test] fn pan_and_zoom_work_in_a_side_camera() {}
#[test] fn mouse_navigation_leaves_the_document_unmodified() {}
```

  In `navigation/tests.rs`: `the_default_orbit_is_a_plain_right_drag`, `the_default_gestures_do_not_conflict`. In `prefs/tests.rs`: `the_orbit_side_switch_round_trips`, `a_preferences_file_without_the_orbit_side_switch_reads_it_as_off`. In `prefs_window/tests.rs`: `the_navigation_page_toggles_the_orbit_side_switch`.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui navigation` and `cargo test -p seamwright-ui prefs`; confirm the new tests fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p seamwright-ui` (the canvas navigation tests still pass with the new default orbit), `cargo test --doc -p seamwright-ui`, and both clippy runs (no warnings).
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Orbit, pan and zoom the 3D view with the mouse

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: right-drag orbits around the chosen pivot, middle-drag pans, the wheel zooms toward the pointer, a right click moves nothing, and the side-view preference works both ways.

### Task 13: Interface test

The owner asked for the camera controls to be proven through the interface: orbit, pan and zoom by mouse, switching to Top and panning, the side-view preference off and on, a named view saved, renamed, switched away from and applied, F in each view, and a save and reopen that keeps the camera, display mode and named views. This task delivers those tests, driven only by real input: pointer events on the views and bars, key presses, menu and preference clicks.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/camera_controls.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod camera_controls;`)

**Interfaces:**
- Consumes: the `Shell` fixtures (`click`, `press`, `type_text`, the 3D drag, wheel and right-click helpers of Task 12, `view3d_point`, `save_close_open` as `app/tests/primitives.rs` does it, `FakeDialogs`), and the session reads for assertions.
- Produces: tests only.

- [ ] **Step 1: Write the tests** (each starts with `Shell::start_with_dialogs()` and adds primitives from the Piece menu's Add Primitive submenu by clicks):

```rust
#[test] fn orbit_pan_and_zoom_with_the_mouse() { /* right-drag: eye moves around the pivot; middle-drag: the point under the press follows the pointer; wheel: eye nearer; is_modified false throughout */ }
#[test] fn switch_to_top_from_the_bar_and_pan() { /* Camera list -> Top: active Top, looking down; middle-drag 80 points right: the origin's screen point moves 80 points right within 0.5 */ }
#[test] fn orbit_in_a_side_camera_with_the_preference_off_and_on() { /* Front, right-drag: no change; tick the Navigation page checkbox; right-drag: active Free, orthographic, turned */ }
#[test] fn save_rename_switch_away_and_apply_a_named_view() { /* Camera list: Save Current View ("View 1"); apply it; Rename -> "Overview"; choose Front; choose "Overview": active camera and pose equal the saved ones */ }
#[test] fn f_frames_the_selection_in_each_view() { /* select a piece on the canvas, pointer over the canvas, F: canvas framed; select a sphere in the 3D view, pointer over it, F: target == sphere centre */ }
#[test] fn save_reopen_and_find_the_same_camera_display_and_views() { /* Right active after a pan, Display -> Wireframe, one named view; save, close, open: active camera, every pose, display and the named view equal */ }
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui camera_controls`: every test passes. A failing test is a defect in Tasks 1 to 12: report it with the failing assertion; do not change production code in this task.
- [ ] **Step 3: Run** both clippy runs (no warnings).
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Test the camera controls through the interface

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: six passing tests that use only real input to reach every behaviour the design's Interface list names.

### Task 14: Exit check

The owner asked for the part to end with a scene of primitives viewed from Free and from each side camera, a named view saved and applied, and the project reopening on the same view. This task delivers that check as one test.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/views_exit.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod views_exit;`)

**Interfaces:**
- Consumes: the same fixtures as Task 13.
- Produces: one test.

- [ ] **Step 1: Write the test** `a_scene_seen_from_every_camera_reopens_on_the_same_named_view`:
  1. Add a cube, a sphere and a cone from the menu; move the sphere to x = 400 mm and the cone to x = −400 mm with typed fields.
  2. Choose each of the seven cameras from the bar's camera list in turn. For each: the active camera is that one; for a side camera the view direction is its table direction and the projection is orthographic; the screen point of each primitive's position lies inside the 3D view's rectangle.
  3. With Left active, save a named view from the camera list, choose Free, apply the view from the list: Left is active at the saved pose.
  4. Save, close and open the project: the active camera is Left, every camera's pose equals its pose before saving, the display mode is unchanged, the named view is listed, and each primitive's screen point equals its point before saving within 0.5 points.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui views_exit`: passes. A failure is a defect in Tasks 1 to 12: report it; do not change production code here.
- [ ] **Step 3: Run** both clippy runs (no warnings).
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add the camera controls exit check

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the exit check passes and covers every camera, a named view and a reopen.

### Task 15: Skills and tracking documents

The project's rules make a plan complete only when the codebase skills describe the changed subsystems and the tracking documents are current. This task delivers both for this part, and the final push-tier gate run. It writes documentation only.

**Files:**
- Modify: `.claude/skills/seamwright-codebase-scene/SKILL.md` and, if it nears the limit, a new `.claude/skills/seamwright-codebase-scene/references/cameras-and-views.md`
- Modify: `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md` with `references/view3d.md`, `references/menus.md` and `references/invoke-shortcuts-tool-bar.md`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map wording)
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md` (each only as the steps say)

**Interfaces:**
- Consumes: the merged branch with Tasks 1 to 14; `.claude/doc-truthfulness-rules.md` (every sentence written here follows it); the core skill's "Keeping skills current".
- Produces: documentation only.

- [ ] **Step 1: Update the skills**, each with what this part changed in its domain and nothing else:
  - **scene:** cameras and poses (`Camera::from_pose`, the projection, `navigate.rs` functions and their rules), the seven cameras and their table, pivot modes, view state per open document outside the undo history, named views (`scene.view`, the four commands, internal `view3d.apply_view`, the last-applied view), display modes, gizmo axes and `GizmoSnap`, mouse navigation and the right-click rule, Focus in 3D. Replace the sentences this part made untrue: the fixed camera as the only camera, picking with `Camera::fixed().ray`, "Ctrl steps a drag" with fixed steps, the fixture list.
  - **doc:** the `view` module, the `view.json` entry and its manifest member, `Loaded::view_state`, `LoadWarning::ViewStateDiscarded`, `native::write`'s view argument, the `scene.view` kind kept out of `SceneKinds`.
  - **cmd:** `WriteFn`'s view argument, `OpenDocument::view_state` and `applied_view`, `Session::set_view_state`, the two `CommandContext` setters, the named-view commands.
  - **render:** the orthographic projection and `pixel_size_at` under it, `navigate.rs`, `first_hit`, the wireframe and shaded pipelines.
  - **ui:** the top bars (item kinds, registration, layout and wrap, the number field reading the start function), `PanelEnv::interface`, `PanelEffect::SetViewState`, `view.focus` and its routing, the 3D View submenus and the new Snapping and Transform entries, the navigation default orbit and the orbit-in-side preference, the `view3d` commands and digit shortcuts.
  - **pattern:** `canvas.zoom_selection` gone, Focus framing through the frame request, Freehand Piece on Shift+F, the new canvas settings fields and the 2D bar.
  - **core:** the crate map rows of doc, render and ui name the view state, the camera maths and the bars.
  Measure every edited `SKILL.md`: `(Get-Item <path>).Length` in PowerShell must be below 20000; if not, move detail into a `references/` file and route to it.
- [ ] **Step 2: Update the tracking documents.**
  - `docs/PLAN.md`: remove the heading `### 3.3 Camera controls and view bars` and its six list items. Write nothing else there.
  - `docs/HISTORY.md`: append at the end a section `## <today's date> — Camera controls and view bars` (`YYYY-MM-DD`, the day the work completes), in past tense, one line per area: view-state types and the project file entry; named views; camera maths and orthographic projection; gizmo axes and snap settings; display modes; registered top bars; the 3D view's commands, bar and menus; drawing and picking through the active camera; Focus and the Freehand Piece shortcut; mouse navigation and the side-view preference; the interface test and exit check; the skills updated.
  - `docs/TODO.md`: add each deferral a task reported, one line each under its heading; remove items this part completed.
  - `docs/OPEN_BUGS.md`: add each bug a task found and left open as `- [Kind] summary`.
  - `docs/POST_WORK_FINDINGS.md`: add each anomaly a task reported for review as `- Title: … Summary: … Status: …`.
  Edit no purpose statement under a title.
- [ ] **Step 3: Run** `pnpm gate:commit` (exit 0), commit:

```
Update the skills and tracking documents for the camera controls

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

- [ ] **Step 4: Run** `pnpm gate:push`: exit 0 with every gate passing. Do not push: the milestone is not complete.

Done looks like: every changed subsystem's skill states the new seams, invariants and gotchas, each `SKILL.md` is under 20,000 characters, part 3.3 is gone from `docs/PLAN.md`, and the push tier passes.
