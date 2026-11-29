# 2D Pattern Core, Part B: Pattern Editing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish Milestone 2: internal shapes, internal lines and holes; the remaining selection features and locking; transforms with pivots, typed values, nudging, align and distribute; point and curve editing; snapping, smart guides, grid snap, rulers and guidelines; 2D measurement and the edge-walking length comparison; copy, paste, mirror paste and delete with dependents; the pattern-domain skill; the bodice exit test; and the tracking documents.

**Architecture:**
- **Builds on Part A.** `docs/plans/m2a-geometry-canvas-pieces.md` must be complete. Every name in its Public interface summary is used here exactly as written. The design choices listed in its Architecture section hold here.
- **Internal contours belong to one piece.** Internal shapes, internal lines and holes are `pattern.contour` objects with role `internal` or `hole`, listed in their piece's `internals`. Commands that add them take an optional `piece` parameter; when it is empty they use the piece that owns the selection's primary object (rejected: a separate "active piece" state, which would be invisible to scripts).
- **Placement from the outline's exact bounds.** Typed internal shapes are placed by a distance from the left, centre or right of the outline's exact bounding box, and from its top, centre or bottom, so the numbers match what the pattern maker measures.
- **Inside-ness is checked when a contour is created or changes role.** A new internal contour must lie inside or on the outline, and a new hole strictly inside it. Later edits that move a contour outside are allowed and drawn in the warning colour (a `Warning` issue from `PatternGeometry`), so reshaping an outline is never blocked by an internal line it crosses (rejected: refusing every edit that leaves a contour outside).
- **Selection-based commands.** Every editing command takes `objects: RefList` (or a single `Ref`) whose empty default means the active selection, so the same command runs from the canvas, the palette and a script.
- **Transforms move points once.** A transform resolves its objects to a set of point ids (a piece gives every point it owns, a segment its end points and curve points), so selecting a piece and one of its own points moves that point once. Handles are offsets, so a translation changes no handle; rotation, scale and flip apply their linear part to the handles at transformed end points.
- **Locking is a document property.** Objects carry `locked`. Locked objects (and everything owned by a locked piece or contour) cannot be picked, and every editing command refuses them with `PatternError::Locked`, changing nothing.
- **Drags are gestures.** A canvas drag runs its command every frame with one `GestureId`, so it is one undo step. Escape during a drag calls `Session::cancel_gesture`, which restores the document exactly and leaves no redo entry.
- **Snapping in one place.** `seamwright_render::canvas::snap` gathers every candidate (vertices, curve points, midpoints, intersections, nearest point on a segment, guides, guide crossings, grid) and one arbiter picks the winner by priority, then distance. Smart guides align x or y with nearby vertices when no point wins. Snapping applies on release for drags and on every pointer input for tools; the Shift angle constraint applies even with snapping off.
- **Measurement and walking change no document.** The measure and walk modes are canvas view state backed by headless functions in `seamwright_doc::pattern::measure` (rejected: measurement objects in the document, which belong to the points-of-measure milestone).
- **Clipboard as document fragments.** The engine gains `Fragment` (a reference-closed set of objects with JSON text) and a session clipboard (Engine addition, Task 13). The shell copies fragments to the system clipboard as text and reads them back on paste (Shell addition, Task 15), so pieces paste between two running copies of Seamwright. Clipboard text from another program is refused with a status message and never pastes a stale fragment.
- **Delete keeps every reference valid.** Deleting a piece takes everything it owns; deleting a vertex merges its two segments; deleting a curve point shortens its curve's list; deleting a segment opens or splits an internal line. An outline is never left with fewer than three vertices or an open chain: such a delete is refused.
- **Spline splitting keeps the shape and length.** After a spline segment is split, each half is walked outward from the cut, and each sample is compared with the original curve at the matching position along its length. The walk covers the whole of each half, not only the part near the cut. Where the gap passes the margin, a curve point is added at the original curve's position there. Because an added point can move the curve elsewhere, the whole half is walked again after each pass that adds points, and the split ends only when a full pass finds every sample within the margin. So the number of added points grows with how much the cut changes the curve, with no fixed cap. Each half's length also stays within the margin of the matching part of the original. The margin is chosen by measuring added-point counts on curves of different tightness, and the chosen value is reported to the owner. The owner chose 0.5 mm.

**Tech Stack:** as Part A: Rust 2024 edition; `glam` 0.34; `wgpu` 30 (render crate only); egui, eframe and egui_kittest 0.37, egui_tiles 0.18; `serde_json` 1, `thiserror` 2, `tracing` 0.1, `zip` 9.

**Spec:** `docs/PLAN.md` Milestone 2 (lines 39-52) items 4 (internal lines and shapes, holes, replication), 5 (selection), 6 (transforms), 7 (point and curve editing), 8 (snapping, guides, grid, rulers), 9 (measurement and walking), 10 (clipboard and delete), 11 (the pattern-domain skill and the skill updates), 12 (exit check) and 13 (tracking documents); `docs/design/ARCHITECTURE.md` sections 5, 6 and 15; `docs/research/commercial-capabilities/manual-inventory.md` areas drafting, pattern-edit, measurement and display (entries placed in the tasks below); `docs/research/ui/` (canvas interaction rules). Project rules: `.claude/CLAUDE.md`.

**Execution method:** parallel

**Runs after:** `docs/plans/m2a-geometry-canvas-pieces.md`.

**Work log:** Task 18 writes the dated Milestone 2 section of `docs/HISTORY.md`. No other task writes to it.

## Public interface summary

Part A's Public interface summary is unchanged and in force; copy the blocks a task consumes into its brief. These are Part B's additions. All lengths are millimetres (`f64`), all angles radians (`f64`), y up.

### Pattern model (`seamwright_doc::pattern`)

- Module `measure` (Task 12): `ContourPosition { pub contour: ObjectId, pub length: f64 }` (`Copy`; length from the contour's first vertex along its path); `contour_position(geom: &PatternGeometry, contour: ObjectId, at: DVec2) -> Option<ContourPosition>`; `AlongLengths { pub forward: f64, pub backward: Option<f64> }`; `length_along(geom: &PatternGeometry, from: ContourPosition, to: ContourPosition) -> Result<AlongLengths, PatternError>`; `DistanceMode`: `ToOutline`, `ToCentre`; `InternalDistances { pub left: Option<f64>, pub right: Option<f64>, pub top: Option<f64>, pub bottom: Option<f64> }`; `internal_distances(geom: &PatternGeometry, object: ObjectId, mode: DistanceMode) -> Result<InternalDistances, PatternError>`; `WalkSetup { pub fixed: ContourPosition, pub moving: ContourPosition, pub reverse: bool, pub mirror: bool }`; `WalkPose { pub transform: DAffine2, pub fixed_point: DVec2, pub moving_point: DVec2, pub fixed_marks: Vec<(ObjectId, f64)>, pub moving_marks: Vec<(ObjectId, f64)> }`; `walk_pose(geom: &PatternGeometry, setup: &WalkSetup, walked: f64) -> Result<WalkPose, PatternError>`.

### Engine additions (`seamwright_doc`, `seamwright_cmd`, Task 13)

- `Fragment` (`Clone`, `PartialEq`): `extract(doc: &Document, roots: &[ObjectId]) -> Result<Fragment, EditError>`, `roots(&self) -> &[ObjectId]`, `objects(&self) -> &[FragmentObject]`, `to_json(&self) -> String`, `from_json(text: &str, catalog: &Catalog) -> Result<Fragment, ReadError>`; `FragmentObject { pub id: ObjectId, pub kind: KindId, pub values: ParamValues }`; `FRAGMENT_FORMAT_TAG = "seamwright-fragment"`, `FRAGMENT_FORMAT_VERSION: u32 = 1`, `MAX_FRAGMENT_BYTES: usize = 64 << 20`.
- `ReadErrorKind::DanglingReference(ObjectId)`.
- `Transaction::insert_fragment(&mut self, fragment: &Fragment) -> Result<BTreeMap<ObjectId, ObjectId>, EditError>` (old id to new id).
- `Session::clipboard(&self) -> Option<&Fragment>`, `Session::set_clipboard(&mut self, fragment: Fragment)`, `Session::clipboard_serial(&self) -> u64`, `CommandContext::set_clipboard(&mut self, fragment: Fragment)`.

### Pattern commands (`seamwright_cmd::builtin::pattern`)

- Commands (constant `CMD_<ID IN CAPITALS>` for each), by task: internal shapes `add_internal_rectangle`, `add_internal_ellipse`, `add_internal_circle`, `add_internal_polygon`, `set_contour_role` (Task 1); `add_perpendicular_line` (Task 2); `select_all_pieces`, `invert_selection`, `select_same`, `lock_selection`, `lock_all`, `unlock_all` (Task 3); `move`, `rotate`, `scale`, `flip` (Task 4); `align`, `distribute` (Task 5); `add_point`, `split_segment`, `add_point_at_intersection`, `add_curve_point`, `straighten_segment`, `convert_point`, `curve_to_curve_points` (Task 6); `set_handle` (Task 7); `bend_segment`, `scale_curvature`, `smooth_corner`, `reduce_points` (Task 8); `delete` (Task 10); `add_guide`, `add_guide_along_segment`, `add_guide_through_points`, `move_guide`, `flip_guide`, `offset_guides`, `delete_all_guides` (Task 11); `copy`, `paste`, `mirror_paste` (Task 14). All ids are `pattern.<name>`.
- Tools: `pattern.internal_polygon`, `pattern.internal_rectangle`, `pattern.internal_ellipse`, `pattern.perpendicular_line` (Task 2), `pattern.round_corner` (Task 8), `pattern.paste_here` (Task 14).
- `ops` additions: `targets(cx: &CommandContext<'_>, params: &ParamValues, name: &str) -> Result<Vec<ObjectId>, CommandError>` (the explicit list, or the active selection, or `NothingSelected`); `target_piece(cx: &CommandContext<'_>, params: &ParamValues) -> Result<ObjectId, CommandError>` (the `piece` parameter, or the piece owning the selection's primary, or `NoPiece`); `ensure_unlocked(geom: &PatternGeometry, doc: &Document, objects: &[ObjectId]) -> Result<(), PatternError>`; `resolve_points(geom: &PatternGeometry, objects: &[ObjectId]) -> BTreeSet<ObjectId>`; `transform_points(tx: &mut Transaction<'_>, geom: &PatternGeometry, points: &BTreeSet<ObjectId>, affine: &DAffine2) -> Result<(), CommandError>`; `objects_bounds(geom: &PatternGeometry, objects: &[ObjectId]) -> Option<Aabb>`; `place_inside(outline: &Aabb, shape: &Aabb, placement: &Placement) -> DVec2` with `Placement { pub horizontal_from: HorizontalFrom, pub horizontal_distance: f64, pub vertical_from: VerticalFrom, pub vertical_distance: f64 }`, `HorizontalFrom`: `Left`, `Centre`, `Right`, `VerticalFrom`: `Top`, `Centre`, `Bottom`; `check_inside(geom: &PatternGeometry, piece: ObjectId, contour: ObjectId) -> Result<(), PatternError>`.

### Canvas (`seamwright_render::canvas`)

- Module `snap` (`constrain_angle` in Task 4, the rest in Task 9): `SnapSettings { pub geometry: bool, pub grid: bool, pub grid_spacing: f64, pub smart_guides: bool, pub guides: bool, pub tolerance_px: f64 }`; `SnapKind`: `Vertex`, `Intersection`, `Midpoint`, `CurvePoint`, `GuideCrossing`, `Guide`, `OnSegment`, `Grid`; `SnapHit { pub at: DVec2, pub kind: SnapKind, pub target: Option<ObjectId> }`; `SmartGuide { pub from: DVec2, pub to: DVec2 }`; `SnapOutcome { pub point: DVec2, pub hit: Option<SnapHit>, pub guides: Vec<SmartGuide> }`; `snap(geom: &PatternGeometry, cursor: DVec2, view: &Viewport, settings: &SnapSettings, exclude: &BTreeSet<ObjectId>) -> SnapOutcome`; `constrain_angle(anchor: DVec2, point: DVec2, step: f64) -> DVec2`.
- `build_scene` draws guides from `PatternGeometry::guides` across the visible area (Task 11).

### Interface (`seamwright_ui`, crate-private)

- Canvas modes gain `Curvature` (Task 8), `Measure` and `Walk` (Task 12). New `canvas.*` commands per task. Panel `canvas.transform` "Transform" (`DockSide::Right`, Task 5).

## Global Constraints

Every task brief carries this section and the Public interface summary blocks for the crates it touches. An implementer starts without the project instruction file.

- **Dependencies.** Use only these crates, each declared once under `[workspace.dependencies]` in the root `Cargo.toml`: `glam` 0.34 (64-bit types), `wgpu` 30, `egui`/`eframe`/`egui_kittest` 0.37, `egui_tiles` 0.18, `serde` 1, `serde_json` 1, `thiserror` 2, `tracing` 0.1, `zip` 9. Any other crate needs the project owner's consent: stop and report.
- **Dependency direction.** `seamwright-geom`: no workspace crate. `seamwright-doc`: geom. `seamwright-cmd`: geom, doc. `seamwright-render`: geom, doc. `seamwright-ui`: all of these. `seamwright`: ui. Only `seamwright-ui` and `seamwright` depend on egui, eframe, egui_tiles, egui_kittest or a windowing crate. `seamwright-render` uses `wgpu` and holds no window or egui code.
- **Headless tests.** Geometry, document and command code is tested without a window or GPU. Only tests in `seamwright_render::canvas::gpu` need a GPU adapter. Interface tests drive the real `ShellApp` through the `Shell` fixture with no GPU; the canvas draws on its CPU path there.
- **Licence header.** Line 1 of every authored `.rs`, `.wgsl` and `.mjs` file is `// SPDX-License-Identifier: GPL-3.0-only`.
- **Test layout.** Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside a `mod.rs`); a large suite splits into `<stem>/tests/<subject>.rs` with shared fixtures in `<stem>/tests/mod.rs`. No inline test module bodies.
- **Test fixtures.** A crate's shared test fixtures live in a private `#[cfg(test)] mod fixtures;`. Never name a public item `test_*`, `*_for_test`, `*_for_tests` or `*_for_testing`. A method only tests need is `#[cfg(test)] pub(crate)`.
- **Scratch files.** Tests that write files use `Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").join(format!("<crate>-{}-{}", std::process::id(), n))` with `n` from a static `AtomicU64`. Agents move `temp/` contents to the recycle bin with `trash` when a task ends.
- **Docs.** Every item, public or private, has a doc comment, test functions and test helpers included. A module's documentation is its inner `//!` block; a `mod` declaration carries no outer doc comment. Every public function, method, struct, enum and trait has an `# Examples` block that runs as a doctest.
- **No suppressions and no dead code.** No `#[allow]` or `#[expect]` in any form, no lowered lint levels, no throwaway bindings, no fake call sites. A type with a no-argument `new` also implements `Default`.
- **Comments, string literals, identifiers and file names** carry none of: dates; milestone, task, phase, ticket or review names or numbers; references to repository documents; history narration; proprietary software names; the word "spec" in prose.
- **Banned token shapes.** A capital A, C, F, H, R or V followed by a single digit, and a capital D, I, T or W followed by digits, fail anywhere in code. Function keys are built from `Key::Function(n)`.
- **Comment content.** Present tense, what or why. Cite type and function names, never file names or line numbers. Every physical value states its unit. Every algorithm the signature and tests do not determine names its published source.
- **Units.** Stored lengths are millimetres in `f64`, stored angles radians in `f64`. Analytic and golden tests state their tolerance in millimetres. Display units convert only inside field editors, the status line and canvas labels.
- **Errors.** Library code returns typed errors and never panics on data from a file, a caller or a mod. Pattern commands return `CommandError::Failed(PatternError::... .message())`. Diagnostics go through `tracing`. No print macros, no `dbg!`.
- **Portability.** Build paths with `std::path`. Platform differences go through `Platform`. Code runs on Windows, macOS and Linux.
- **Deletion.** Never delete permanently: no `std::fs::remove_*` in product code or tests. Agents remove files with `trash <path>`.
- **Commands.** Every command has a test that runs it, undoes it and compares `document().content()` with the original. A command that changes no document has a test that it records no undo step and leaves the content equal. A failing command changes nothing (the edit rolls back). A continuous drag runs its command with one `GestureId`.
- **Locked objects.** Every editing command refuses a target that is locked, or owned by a locked piece or contour, with `PatternError::Locked(id)` and changes nothing.
- **Validation.** Every pattern command ends by calling `ops::check_pieces` on the pieces it touched.
- **Tools.** Every tool finishes with the parameters of exactly one registered command, and that command also runs from the palette without the tool.
- **Interface reach.** Every user-visible string goes through the string catalogue. Every action is a command. Icons are Font Awesome Free glyphs from the bundled font only; a new `Icon` constant is named after its icon and confirmed by the glyph test.
- **Registry labels and strings.** A parameter's English label is its name with the first letter capitalised and underscores shown as spaces, unless the task gives one; a choice option's likewise from its id. Every task that registers items adds their derived keys to `src/seamwright-ui/strings/en.json` and one exit case per new non-internal command to `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs` or `canvas.rs` (built with `Case::new(..).setup(..).values(..).check(..)`). A new non-centre panel adds a toggle command, which gets a row in `exit_cases/shell.rs`.
- **Shortcuts.** New default shortcuts never reuse a bound chord. Bound before this plan: Mod+N, Mod+O, Mod+S, Mod+Shift+S, Mod+Z, Mod+Shift+Z, Mod+Q, Mod+PageDown, Mod+PageUp, Mod+Alt+0, Mod+Alt+1, the sixth function key, Mod+Shift+P, Mod+Equals, Mod+Minus, Mod+0, Mod+Shift+0, Mod+1, V, D, P, R, E, F, Mod+CloseBracket, Mod+OpenBracket, Mod+Shift+A.
- **egui and wgpu versions.** Confirm each call against the registry sources and the toolkit notes in `.claude/skills/seamwright-codebase-ui/SKILL.md`.
- **Gates.** Each task ends with `pnpm gate:commit` passing and exactly one commit. A Rust task also runs, each passing: `cargo clippy --all-targets -- -D warnings`; `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`; `cargo test --all`; `pnpm docs:api:rust`; `pnpm docs:check-rust-examples`.
- **Commits.** One imperative sentence, no trailers, no session links. Nothing is pushed.
- **File size.** No code file passes 5,000 lines. Split test files by subject before they near it.
- **Codebase skills.** Load the skill that owns a directory before changing it (`.claude/skills/seamwright-codebase-core/skill-map.json`, longest prefix wins). A task that changes a seam, invariant or gotcha updates that skill in the same commit. Every `SKILL.md` stays under 20,000 characters (measure after each edit).
- **Tracking documents.** `docs/PLAN.md` body lines are headings and list items only, and fail on words such as done, complete, was, were, because, chosen, decision, instead of and why. A backticked token with a slash in `docs/PLAN.md` or `docs/TODO.md` must be an existing path.
- **Shell commands.** Do not use `grep`, `sed` or heredocs in Bash. Use the Grep and Read tools.

## Review Focus

These five inputs are the most likely to bite a pattern maker in Part B. The spec implies them, but no spec item tests them. Each has a test in the named task.

1. **Escape in the middle of a drag, or a very long drag.** The piece must return exactly to where it was, with no undo or redo entry left; a long drag must stay one undo step. Tests: `escape_during_a_drag_restores_the_piece` and `a_long_drag_is_one_undo_step` (Task 4).
2. **Clipboard text from another program, or from a newer Seamwright.** It must be refused with a message and paste nothing, not even the last in-app copy. Tests: `foreign_or_newer_fragments_are_refused` (Task 13), `foreign_clipboard_text_pastes_nothing` (Task 15).
3. **Deleting a point that the outline needs, or a mixed selection.** Deleting a vertex of a triangle, or a piece together with its own points, must never leave a dangling reference or a broken outline. Tests: `deleting_a_triangle_vertex_is_refused` and `every_delete_leaves_no_dangling_reference` (Task 10).
4. **A selection holding a piece and some of its own points.** A move, rotate or scale must move each point once. Test: `a_piece_and_its_own_point_move_once` (Task 4).
5. **A locked object inside a multi-selection.** The whole command must be refused with nothing changed, not applied to the unlocked part. Tests: `locked_targets_refuse_the_whole_command` (Task 3) and `transforms_refuse_a_selection_with_a_locked_piece` (Task 4).

## Plan notes

- Tasks run in order. Each builds alone and leaves every gate green. The program runs after every task.
- **Engine addition:** Task 13 (fragments, the session clipboard, `ReadErrorKind::DanglingReference`). **Shell addition:** Task 15 (system clipboard).
- **Owner consent:** no task needs a new crate.
- **Owner rulings on the items first left out:** notches added while walking move to Milestone 4, which adds notches (written into `docs/PLAN.md` Milestone 4 and `docs/TODO.md`). The width-height ratio link in typed shape prompts (Task 19), the perpendicular line's end-at segment (Task 2) and the suggested amount in point reduction (Task 8) are built here. Task 19 runs after Task 1 and before Task 16.
- **Shared test helpers.** Pattern command test helpers (Part A's `pattern_session`, `run`, `geometry`, `snapshot`, `undo`, `points`, `choices`, and every helper a task below names as "documented") live in `src/seamwright-cmd/src/builtin/pattern/fixtures.rs`, declared `#[cfg(test)] mod fixtures;` in the pattern module, items `pub(crate)`, so every pattern test module uses one copy. Task 1 moves Part A's helpers there from `create/tests/mod.rs`. Interface test helpers and `Shell` methods go in `src/seamwright-ui/src/fixtures.rs`. Before adding a helper, search both files: several tasks name the same helper (`rect`, `lock`, `selected`, `undo_len`, `shell_rect`), and it is written once.
- **Task size:** the largest are Task 4 (transforms and canvas drags) and Task 12 (measurement and walking). Each reads the pattern command module, the canvas module and its brief, under 300,000 characters.

---

## File Structure

```
src/seamwright-doc/src/
  pattern/measure.rs, measure/tests.rs           ContourPosition, length_along, internal_distances, walk_pose
  fragment.rs, fragment/tests.rs                 Fragment, FragmentObject, insert_fragment
  read error and editor files (modified)         DanglingReference, Transaction::insert_fragment
src/seamwright-cmd/src/
  session.rs, command.rs (modified)              clipboard
  builtin/pattern/ops.rs (modified)              targets, target_piece, ensure_unlocked, resolve_points, transform_points, placement
  builtin/pattern/internals.rs                   internal shape commands, set_contour_role, perpendicular line
  builtin/pattern/select.rs                      selection and lock commands
  builtin/pattern/transform.rs                   move, rotate, scale, flip, align, distribute
  builtin/pattern/points.rs                      point editing commands, set_handle
  builtin/pattern/curves.rs                      bend, scale curvature, smooth corner, reduce
  builtin/pattern/delete.rs                      delete with dependents
  builtin/pattern/guides.rs                      guide commands
  builtin/pattern/clipboard.rs                   copy, paste, mirror paste
  builtin/pattern/tools.rs (modified)            internal, perpendicular, round corner and paste tools
  builtin/pattern/<module>/tests.rs or tests/<subject>.rs for each module above
  builtin/pattern/exit/tests.rs                  headless bodice block
src/seamwright-render/src/canvas/
  snap.rs, snap/tests.rs                         snapping and smart guides
  scene.rs (modified)                            guides
src/seamwright-ui/src/
  canvas/{drag.rs, transform_frame.rs, transform_panel.rs, rulers.rs, guides.rs, measure.rs, walk.rs, overlap.rs, snapping.rs}
  canvas/tests/{transform,points,curves,snapping,guides,measure,walk,clipboard,bodice}.rs
  clipboard.rs, clipboard/tests.rs               system clipboard sync
  icons.rs (modified)                            new tool icons
  strings/en.json (modified)
.claude/skills/seamwright-codebase-pattern/SKILL.md (finished), seamwright-codebase-{geom,render,doc,cmd,ui,core}/SKILL.md (updated)
docs/PLAN.md, docs/HISTORY.md, docs/TODO.md
```

---

### Task 1: Internal shapes, internal lines and holes

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/internals.rs`, `src/seamwright-cmd/src/builtin/pattern/internals/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/fixtures.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs}`, `src/seamwright-cmd/src/builtin/pattern/ops/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/create/tests/{mod.rs, shapes.rs}` and the other Part A pattern test files that use its helpers, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs, create.rs}`, `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`.

**Interfaces:**
- Consumes: Part A `ops` (`ContourDesc`, `insert_contour`, `check_pieces`, `replica_offsets`, `extent_along`), `PatternGeometry`, `ellipse`, the polygon vertex rules of `pattern.create_polygon` (reuse its builder, do not copy it).
- Produces: `ops::targets`, `ops::target_piece`, `ops::ensure_unlocked`, `ops::Placement`, `ops::HorizontalFrom`, `ops::VerticalFrom`, `ops::place_inside`, `ops::check_inside` (Public interface summary), and these commands. Shared parameters: `piece` (`Ref { kinds: [pattern.piece], optional: true }`, default null); `role` (`Choice` `internal`, `hole`; default `internal`); placement `horizontal_from` (`Choice` `left`, `centre`, `right`; default `left`), `horizontal_distance` (mm `−1e6..=1e6`, default 10), `vertical_from` (`Choice` `top`, `centre`, `bottom`; default `top`), `vertical_distance` (mm, default 10); `count`, `interval`, `angle` as in the creation commands.

| Id | Label | Other parameters |
|---|---|---|
| `pattern.add_internal_rectangle` | "Add Internal Rectangle…" | `width`, `height` (sizes, required) |
| `pattern.add_internal_ellipse` | "Add Internal Ellipse…" | `width`, `height` |
| `pattern.add_internal_circle` | "Add Internal Circle…" | `size_by`, `size` (as `pattern.create_circle`) |
| `pattern.add_internal_polygon` | "Add Internal Polygon…" | `vertices` (`List` of `Point`, 2 to 10000, required), `kinds`, `handles`, `mirror` (as `pattern.create_polygon`), `closed` (`Bool`, default true) |
| `pattern.set_contour_role` | "Make Hole or Shape…" | `contour` (`Ref { kinds: [pattern.contour], optional: true }`, default null: the selection's primary contour, or the contour owning the primary), `role` (`Choice` `internal`, `hole`, required) |

  - `place_inside` returns the translation that moves `shape` so that: `left` puts its left edge at `outline.min.x + distance`; `right` puts its right edge at `outline.max.x − distance`; `centre` puts its centre x at `outline.centre().x + distance`; `top` puts its top edge at `outline.max.y − distance`; `bottom` puts its bottom edge at `outline.min.y + distance`; `centre` puts its centre y at `outline.centre().y + distance`. `outline` is the piece outline's exact bounds.
  - A typed shape is built at the origin, placed with `place_inside`, then replicated with `replica_offsets`; each copy is a new internal contour of the piece, in order. `add_internal_polygon` uses its vertices as given (no placement, no replication); `closed = false` makes an open internal line (role `hole` with an open line gives `OpenHole`).
  - `check_inside` gives `OutsideOutline(contour)` when a point of the contour, flattened at 0.01 mm, lies outside the closed outline by more than 0.01 mm; for role `hole` it also fails when any point lies within 0.01 mm of the outline. Every command here calls it for each new contour and `set_contour_role` calls it when making a hole.
  - `set_contour_role` on an outline contour gives `BadValue { object: contour, param: "role" }`; on an open contour with `hole` gives `OpenHole(contour)`.
  - `target_piece` gives `Locked(piece)` for a locked piece. The commands select the new contours.

- [ ] **Step 0: Move the shared helpers.** Move Part A's pattern test helpers from `create/tests/mod.rs` into a new `pattern/fixtures.rs` (`#[cfg(test)] mod fixtures;` in `pattern/mod.rs`, items `pub(crate)`, each keeping its doc comment) and import them where they were used. Run `cargo test -p seamwright-cmd pattern`. Expected: PASS with the same test count as before the move.
- [ ] **Step 1: Write the failing tests** (`internals/tests.rs`; helpers from `pattern/fixtures.rs` plus, added there, documented `piece_200x100(s: &mut Session) -> ObjectId`, which creates a 200 × 100 mm rectangle at the origin, and `internal_bounds(s: &Session, piece: ObjectId) -> Vec<Aabb>`):

```rust
#[test]
fn every_internal_command_runs_undoes_and_compares() {
    for (id, params) in [
        ("pattern.add_internal_rectangle", vec![("width", Value::mm(20.0)), ("height", Value::mm(10.0))]),
        ("pattern.add_internal_ellipse", vec![("width", Value::mm(20.0)), ("height", Value::mm(10.0))]),
        ("pattern.add_internal_circle", vec![("size", Value::mm(20.0))]),
        ("pattern.add_internal_polygon", vec![("vertices", points(&[(20.0, 20.0), (60.0, 20.0)])), ("closed", Value::Bool(false))]),
    ] {
        let mut s = pattern_session();
        piece_200x100(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn placement_measures_from_the_outline_bounds() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0))]).unwrap();
    run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0)), ("horizontal_from", Value::Choice("centre".into())), ("horizontal_distance", Value::mm(0.0)), ("vertical_from", Value::Choice("centre".into())), ("vertical_distance", Value::mm(0.0))]).unwrap();
    run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0)), ("horizontal_from", Value::Choice("right".into())), ("horizontal_distance", Value::mm(5.0)), ("vertical_from", Value::Choice("bottom".into())), ("vertical_distance", Value::mm(5.0))]).unwrap();
    let b = internal_bounds(&s, piece);
    assert_point_close(b[0].min, dvec2(10.0, 80.0), 1e-9);
    assert_point_close(b[1].centre(), dvec2(100.0, 50.0), 1e-9);
    assert_point_close(b[2].max, dvec2(195.0, 15.0), 1e-9);
}

#[test]
fn replicated_internal_shapes_follow_the_interval() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(20.0)), ("count", Value::Int(3)), ("interval", Value::mm(5.0))]).unwrap();
    let xs: Vec<f64> = internal_bounds(&s, piece).iter().map(|b| b.min.x).collect();
    for (x, want) in xs.iter().zip([10.0, 35.0, 60.0]) { assert_close(*x, want, 1e-9); }
}

#[test]
fn holes_must_lie_strictly_inside() {
    let mut s = pattern_session();
    piece_200x100(&mut s);
    let err = run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0)), ("horizontal_distance", Value::mm(0.0)), ("role", Value::Choice("hole".into()))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_outside_outline"));
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 1);
}

#[test]
fn a_shape_becomes_a_hole_and_back() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0))]).unwrap();
    run(&mut s, "pattern.set_contour_role", &[("role", Value::Choice("hole".into()))]).unwrap();
    assert_eq!(geometry(&s).piece(piece).unwrap().internals[0].role, ContourRole::Hole);
    run(&mut s, "pattern.set_contour_role", &[("role", Value::Choice("internal".into()))]).unwrap();
    run(&mut s, "pattern.add_internal_polygon", &[("vertices", points(&[(20.0, 20.0), (60.0, 20.0)])), ("closed", Value::Bool(false))]).unwrap();
    let err = run(&mut s, "pattern.set_contour_role", &[("role", Value::Choice("hole".into()))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_open_hole"));
}

#[test]
fn the_piece_comes_from_the_selection_and_locked_pieces_refuse() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    s.set_selection(s.active().unwrap(), Selection::new());
    let err = run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(10.0))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_no_piece"));
    run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(10.0)), ("piece", Value::Ref(Some(piece)))]).unwrap();
    lock(&mut s, piece);
    let err = run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(10.0)), ("piece", Value::Ref(Some(piece)))]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::Locked(piece).message()));
}
```

`lock(s, id)` sets `locked` through `seamwright.set_param` and is a documented helper. In `ops/tests.rs`: `place_inside_follows_each_rule` (the six cases above as pure function checks).
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd internals`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases.** `en.json` lines; exit rows with setup creating a 200 × 100 rectangle (selected) and values `[("Width", "20"), ("Height", "10")]`, `[("Size", "20")]`, `[("Vertices", "20 20; 60 20; 40 60")]`, and for `set_contour_role` a setup that also adds an internal rectangle and values `[("Role", "Hole")]`; checks: one more contour in the piece, or the role changed.
- [ ] **Step 5: Update the pattern skill:** internal contours, placement rule, inside check only at creation and role change, `target_piece`.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add internal shapes, internal lines and holes"`.

---

### Task 2: Perpendicular internal lines and the internal drawing tools

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/pattern/{internals.rs, tools.rs, mod.rs}`, `src/seamwright-cmd/src/builtin/pattern/internals/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/tools/tests.rs`, `src/seamwright-ui/src/canvas/{tool_input.rs, view.rs}`, `src/seamwright-ui/src/canvas/tests/tools.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/icons/tests.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/{internals.rs, tools.rs}`, `src/seamwright-ui/src/canvas/{tool_input.rs, view.rs}`.

**Interfaces:**
- Consumes: Task 1; Part A tools and canvas tool input; `Path::intersections`.
- Produces:
  - `pattern.add_perpendicular_line` "Add Perpendicular Line…": `source` (`Ref { kinds: [pattern.point, pattern.segment], optional: true }`, default null: the selection's primary), `angle` (rad `−2π..=2π`, default π/2), `reference` (`Choice` `local`, `x_axis`, `y_axis`; default `local`), `length` (mm `0.01..=1e6`, default 50), `extend_to_outline` (`Bool`, default false), `end_at` (`Ref { kinds: [pattern.segment], optional: true }`, default null), `both_sides` (`Bool`, default false), `reverse` (`Bool`, default false), `at_middle` (`Bool`, default true), `distance` (mm `0..=1e6`, default 0).
    - Base point: a point source's position; a segment source's point at half its length (`at_middle`) or at `distance` from its start (`distance` beyond the length gives `OutOfRange { what: "length" }`).
    - Direction: `local` is the unit tangent at the base point (for a vertex, the start tangent of its outgoing segment; for a via, the curve's tangent there) rotated by `angle`; `x_axis` is `(1, 0)` rotated by `angle`; `y_axis` is `(0, 1)` rotated by `angle`; `reverse` negates it.
    - The line runs from the base point to `base + length · dir`; `both_sides` makes it run from `base − length · dir`. With `extend_to_outline`, each free end lies instead at the first crossing farther than 1e-6 mm of the ray with the piece outline (none gives `NoIntersection`). With `end_at` set (a segment of the same piece, outline or internal; another piece's segment gives `BadValue { object: segment, param: "end_at" }`), each free end lies at the first crossing farther than 1e-6 mm of the ray with that segment's curves, passing any other segment on the way (none gives `NoIntersection`); `end_at` takes precedence over `extend_to_outline`.
    - The result is an open internal contour of two nodes (a line) on the source's piece, selected.
  - Tools (each a reuse of Part A's tool code with a different command, not a copy):

| Id | Label | Shortcut | Command | Options |
|---|---|---|---|---|
| `pattern.internal_polygon` | "Internal Polygon" | Shift+P | `pattern.add_internal_polygon` | `closed`, `mirror`, `role` |
| `pattern.internal_rectangle` | "Internal Rectangle" | Shift+R | `pattern.add_internal_rectangle` | `role`, `count`, `interval`, `angle` |
| `pattern.internal_ellipse` | "Internal Ellipse" | Shift+E | `pattern.add_internal_ellipse` | `role`, `count`, `interval`, `angle` |
| `pattern.perpendicular_line` | "Perpendicular Line" | | `pattern.add_perpendicular_line` | every parameter but `source` and `end_at` |

    - The internal tools take their piece from the first pointer input: the unlocked piece whose outline contains `press` (the topmost), else the selection's piece, else they reject with `NoPiece`. Engine addition (owner ruling): a running tool reads the active document's selection as well as the document, through the same call that gives it the document; the selection is read-only to the tool. The polygon tool with `closed = false` finishes on `Confirm` with 2 or more vertices; clicking the first vertex closes only when `closed` is true.
    - The internal rectangle and ellipse tools finish with `horizontal_from = left`, `horizontal_distance = shape.min.x − outline.min.x`, `vertical_from = top`, `vertical_distance = outline.max.y − shape.max.y`, so the command recreates the drawn shape.
    - The perpendicular line tool's prompt is `PickKind::Object { kinds: [pattern.point, pattern.segment] }` with message `pattern.prompt_pick_point_or_segment` "Pick a point or a segment."; an object input stores `source` and the prompt becomes message `pattern.prompt_pick_end_segment` "Pick the edge to end at, or press Enter to stop at the length or outline." accepting `PickKind::Object { kinds: [pattern.segment] }` and `Confirm`; a segment input finishes with `source`, `end_at` and the options, `Confirm` finishes with `source` and the options.
  - Canvas: when the active prompt accepts `PickKind::Object { kinds }`, a primary click picks with a filter restricted to those kinds and sends `ToolInput::Object(id)`; a miss does nothing.
  - Tool strip buttons for the four tools, with icons `Icon::PEN_NIB` (`'\u{f5ad}'`), `SQUARE_PLUS` (`'\u{f0fe}'`), `CIRCLE_PLUS` (`'\u{f055}'`), `RULER_COMBINED` (`'\u{f546}'`). Unverified code points; the glyph test confirms them (correct a failing one from the bundled release's icon list).

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn a_perpendicular_line_from_a_segment_middle() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let bottom = outline_segment(&s, piece, 0);
    run(&mut s, "pattern.add_perpendicular_line", &[("source", Value::Ref(Some(bottom))), ("length", Value::mm(30.0))]).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].start(), dvec2(100.0, 0.0), 1e-9);
    assert_point_close(line.path.curves()[0].end(), dvec2(100.0, 30.0), 1e-9);
}

#[test]
fn perpendicular_lines_extend_to_the_outline_on_both_sides() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    run(&mut s, "pattern.add_internal_polygon", &[("vertices", points(&[(50.0, 50.0), (150.0, 50.0)])), ("closed", Value::Bool(false))]).unwrap();
    let seg = last_internal(&s, piece).edges[0].segment;
    run(&mut s, "pattern.add_perpendicular_line", &[("source", Value::Ref(Some(seg))), ("extend_to_outline", Value::Bool(true)), ("both_sides", Value::Bool(true))]).unwrap();
    let line = last_internal(&s, piece);
    assert_close(line.path.length(), 100.0, 1e-9);
}

#[test]
fn x_axis_reference_ignores_the_segment_direction() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    let right = outline_segment(&s, piece, 1);
    run(&mut s, "pattern.add_perpendicular_line", &[("source", Value::Ref(Some(right))), ("reference", Value::Choice("x_axis".into())), ("angle", Value::rad(std::f64::consts::PI)), ("length", Value::mm(40.0))]).unwrap();
    let line = last_internal(&s, piece);
    assert_point_close(line.path.curves()[0].end(), dvec2(160.0, 50.0), 1e-9);
    let err = run(&mut s, "pattern.add_perpendicular_line", &[("source", Value::Ref(Some(right))), ("at_middle", Value::Bool(false)), ("distance", Value::mm(500.0))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_out_of_range"));
}

#[test]
fn the_internal_rectangle_tool_recreates_the_drawn_shape() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    s.start_tool(&tool("pattern.internal_rectangle"), &ParamValues::new()).unwrap();
    s.tool_input(drag(dvec2(30.0, 20.0), dvec2(70.0, 60.0), Modifiers::default())).unwrap();
    let b = internal_bounds(&s, piece)[0];
    assert_point_close(b.min, dvec2(30.0, 20.0), 1e-9);
    assert_point_close(b.max, dvec2(70.0, 60.0), 1e-9);
}

#[test]
fn an_open_internal_line_finishes_on_confirm() {
    let mut s = pattern_session();
    let piece = piece_200x100(&mut s);
    s.start_tool(&tool("pattern.internal_polygon"), &[(pn("closed"), Value::Bool(false))].into()).unwrap();
    s.tool_input(click(dvec2(20.0, 20.0))).unwrap();
    s.tool_input(click(dvec2(80.0, 40.0))).unwrap();
    assert_eq!(s.tool_input(ToolInput::Confirm).unwrap(), ToolProgress::Finished);
    assert!(!last_internal(&s, piece).closed);
}
```

`outline_segment(s, piece, index) -> ObjectId` and `last_internal(s, piece) -> ContourGeom` are documented helpers. In `src/seamwright-ui/src/canvas/tests/tools.rs`, `the_perpendicular_tool_picks_a_segment_on_the_canvas`: start `pattern.perpendicular_line`, `canvas_click` on the middle of a rectangle's bottom edge, and an internal line exists.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd` and `cargo test -p seamwright-ui canvas`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (`add_perpendicular_line`: setup creates the rectangle and selects its bottom segment; check: one more internal contour).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add perpendicular internal lines and the internal drawing tools"`.

---

### Task 3: Selection commands, lasso, the overlap list and locking

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/select.rs`, `src/seamwright-cmd/src/builtin/pattern/select/tests.rs`, `src/seamwright-ui/src/canvas/overlap.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs}`, `src/seamwright-ui/src/canvas/{mod.rs, select.rs, view.rs, settings.rs}`, `src/seamwright-ui/src/canvas/tests/selection.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, both exit case tables, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/ops.rs`, `src/seamwright-ui/src/canvas/{select.rs, view.rs}`, `src/seamwright-render/src/canvas/pick.rs`.

**Interfaces:**
- Consumes: Part A selection, picking (`pick_all`, `lasso_select`), `CommandContext::set_selection`; Task 1 `ops::ensure_unlocked`.
- Produces:
  - `ops::ensure_unlocked` gives `Locked(id)` for the first (lowest id) object that is locked or owned by a locked piece or contour.
  - Commands (selection commands record no undo step; lock commands are one document edit):

| Id | Label | Shortcut | Parameters | Effect |
|---|---|---|---|---|
| `pattern.select_all_pieces` | "Select All Pieces" | Mod+A | | every unlocked piece, ascending id |
| `pattern.invert_selection` | "Invert Selection" | Mod+I | | every unlocked piece that neither is selected nor owns a selected object |
| `pattern.select_same` | "Select Same…" | | `param` (`Text`, max 64, required) | every unlocked object of the primary's kind whose value of `param` equals the primary's; no primary gives `NothingSelected`; a name the kind lacks gives `BadValue { object: primary, param: "param" }` |
| `pattern.lock_selection` | "Lock Selected" | Mod+L | | sets `locked` on each selected object, then clears the selection |
| `pattern.lock` | "Lock" | | `objects` (`RefList` of the pattern kinds, required) | sets `locked` on each listed object; the canvas right-click menu offers it as "Lock" for an unlocked target, beside Part A's "Unlock" for a locked one |
| `pattern.lock_all` | "Lock All…" | | `category` (`Choice` `pieces`, `internals`, `guides`, required) | sets `locked` on every object of the category |
| `pattern.unlock_all` | "Unlock All" | Mod+Shift+L | `category` (`Choice` `all`, `pieces`, `internals`, `guides`, `points`; default `all`) | clears `locked` on every object of the category (`internals` is contours with role internal or hole; `points` is points and segments) |

  - Canvas: `canvas.toggle_lasso` "Lasso Selection" (shortcut L) flips `CanvasSettings::lasso` (default false). With it on, a drag from empty canvas draws a freehand polygon (`RubberBand::Lasso`, a sample every 2 points of movement) and selects with `lasso_select` on release.
  - Canvas: Alt+click opens a popup listing every `pick_all` hit under the pointer (current mode's filter), labelled `Text::CanvasHitPiece` "Piece {name}", `CanvasHitContour` "Internal shape", `CanvasHitPoint` "Point", `CanvasHitSegment` "Segment"; choosing one selects it (Shift adds); Escape closes the popup.
  - Locked objects draw in `palette.locked`, as Part A's scene does.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn select_all_and_invert_skip_locked_pieces() {
    let mut s = pattern_session();
    let (a, b, c) = three_pieces(&mut s);
    lock(&mut s, c);
    run(&mut s, "pattern.select_all_pieces", &[]).unwrap();
    assert_eq!(selected(&s), vec![a, b]);
    set_selected(&mut s, &[a]);
    run(&mut s, "pattern.invert_selection", &[]).unwrap();
    assert_eq!(selected(&s), vec![b]);
    assert_eq!(undo_len(&s), 4);
}

#[test]
fn select_same_matches_the_primary_value() {
    let mut s = pattern_session();
    let (a, b, c) = three_pieces_named(&mut s, ["Sleeve", "Back", "Sleeve"]);
    set_selected(&mut s, &[a]);
    run(&mut s, "pattern.select_same", &[("param", Value::Text("name".into()))]).unwrap();
    assert_eq!(selected(&s), vec![a, c]);
    let err = run(&mut s, "pattern.select_same", &[("param", Value::Text("colour".into()))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_bad_value"));
    assert!(!selected(&s).contains(&b));
}

#[test]
fn locked_targets_refuse_the_whole_command() {
    let mut s = pattern_session();
    let (a, b, _) = three_pieces(&mut s);
    lock(&mut s, b);
    let before = snapshot(&s);
    set_selected_unchecked(&mut s, &[a, b]);
    let err = run(&mut s, "pattern.lock_selection", &[]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::Locked(b).message()));
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn lock_and_unlock_by_category() {
    let mut s = pattern_session();
    let (a, _, _) = three_pieces(&mut s);
    run(&mut s, "pattern.lock_all", &[("category", Value::Choice("pieces".into()))]).unwrap();
    assert!(piece_locked(&s, a));
    run(&mut s, "pattern.unlock_all", &[]).unwrap();
    assert!(!piece_locked(&s, a));
}
```

Documented helpers in `pattern/fixtures.rs`: `three_pieces`, `three_pieces_named`, `selected` (ascending id), `set_selected` (through `Session::set_selection`; the last id given is the primary), `set_selected_unchecked` (the same; locked ids are allowed in a selection), `piece_locked`, `undo_len`. Note `lock_selection` with a locked object in the selection is refused, as every editing command is. Canvas tests in `selection.rs`: `the_lasso_selects_only_enclosed_pieces` (toggle lasso with L, drag a polygon around one of two pieces); `alt_click_lists_overlapping_hits` (two overlapping rectangles; Alt+click on the overlap shows two "Piece" entries; choosing the second selects it); `locked_pieces_cannot_be_clicked` (lock a piece, click it, selection stays empty).
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd select` and `cargo test -p seamwright-ui selection`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (setup: three pieces; `select_same` values `[("Param", "name")]`; `lock_all` values `[("Category", "Pieces")]`; checks per the Effect column).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add selection commands, lasso, the overlap list and locking"`.

---

### Task 4: Move, rotate, scale and flip, with canvas drags and the transform frame

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/transform.rs`, `src/seamwright-cmd/src/builtin/pattern/transform/tests.rs`, `src/seamwright-render/src/canvas/snap.rs`, `src/seamwright-render/src/canvas/snap/tests.rs`, `src/seamwright-ui/src/canvas/{drag.rs, transform_frame.rs}`, `src/seamwright-ui/src/canvas/tests/transform.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs}`, `src/seamwright-render/src/canvas/mod.rs`, `src/seamwright-ui/src/canvas/{view.rs, select.rs, tool_input.rs}`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/ops.rs`, `src/seamwright-ui/src/canvas/{view.rs, select.rs, navigation.rs}`, `src/seamwright-render/src/canvas/overlay.rs`.

**Interfaces:**
- Consumes: Tasks 1 and 3; `seamwright_geom::{rotation_about, scale_about, reflection_across}`; `Session::cancel_gesture`.
- Produces:
  - Module `seamwright_render::canvas::snap` (new file `src/seamwright-render/src/canvas/snap.rs`, test file `snap/tests.rs`, declared in `canvas/mod.rs`) with only `constrain_angle(anchor: DVec2, point: DVec2, step: f64) -> DVec2`: the point at the same distance from `anchor` on the nearest direction that is a multiple of `step` radians (`anchor` itself when `point == anchor`). Test `constrain_angle_keeps_distance_and_snaps_direction`. Task 9 adds the rest of the module. The Part A tool-input Shift rule calls it too, so one rule serves tools and drags.
  - `ops::resolve_points`: a piece gives every vertex and via of its outline and kept internals; a contour gives its vertices and vias; a segment gives its start, end and vias; a point gives itself; guides give nothing.
  - `ops::transform_points` sets each point's `at` to `affine` applied to it and, for each segment of a touched piece whose `start` (or `end`) point is in the set, sets `handle_start` (or `handle_end`) to the linear part of `affine` applied to it. A handle that is zero stays zero.
  - `ops::objects_bounds`: union of exact bounds (a piece's bounds, a contour's path bounds, a segment's curves' bounds, a point's position, a guide's origin).
  - Commands (shared: `objects` `RefList { kinds: [] }` default empty meaning the selection; `pivot_mode` `Choice` `centre`, `point` default `centre`; `pivot` `Point` default origin; the centre is `objects_bounds(objects).centre()`):

| Id | Label | Parameters | Transform |
|---|---|---|---|
| `pattern.move` | "Move…" | `objects`, `delta` (`Point`, required) | translation by `delta` |
| `pattern.rotate` | "Rotate…" | `objects`, `angle` (rad `−2π..=2π`, required), `pivot_mode`, `pivot` | `rotation_about(pivot, angle)` |
| `pattern.scale` | "Scale…" | `objects`, `x`, `y` (dimensionless `0.001..=1000`, required), `pivot_mode`, `pivot` | `scale_about(pivot, x, y)` |
| `pattern.flip` | "Flip…" | `objects`, `axis` (`Choice` `horizontal`, `vertical`, required), `pivot_mode`, `pivot` | `horizontal` mirrors x across the vertical line through the pivot; `vertical` mirrors y |

  - Guides among the objects: `move` moves the origin; `rotate` rotates the origin about the pivot and adds `angle` to the guide angle (normalised to `[0, π)`); `scale` scales the origin; `flip` mirrors the origin and maps the angle to `π − angle` for a horizontal flip and `−angle` for a vertical flip (normalised).
  - Each command calls `ensure_unlocked` on its objects first, then `check_pieces` on every touched piece.
  - **Canvas drags.** In pieces mode, a primary drag starting on a piece or internal contour selects it first if unselected, then moves the selection: each frame runs `pattern.move { delta: frame delta }` with one `GestureId`. In points mode a drag on a point, via or segment moves those points the same way (a segment drag moves its end points and vias). Shift constrains the total offset with `constrain_angle(press, cursor, π/4)`. Escape during a drag calls `cancel_gesture` and ends it. A drag shorter than 4 points is a click.
  - **Transform frame.** In pieces mode with one or more pieces selected, the overlay draws the selection bounds with eight square scale handles, one round rotate handle 24 points above the top edge, and a pivot marker (a `Ring`) at the bounds centre. The pivot can be dragged (view state, reset when the selection changes). Dragging a corner handle runs `pattern.scale` each frame with the incremental factors about the pivot, an edge handle scales one axis; Shift keeps the factors equal. Dragging the rotate handle runs `pattern.rotate` each frame with the incremental angle about the pivot; Shift snaps the total angle to 15° steps. Handles are hit-tested before pieces.

- [ ] **Step 1: Write the failing tests.** `transform/tests.rs`:

```rust
#[test]
fn every_transform_runs_undoes_and_compares() {
    for (id, params) in [
        ("pattern.move", vec![("delta", Value::Point(dvec2(5.0, -3.0)))]),
        ("pattern.rotate", vec![("angle", Value::rad(0.3))]),
        ("pattern.scale", vec![("x", Value::number(2.0)), ("y", Value::number(0.5))]),
        ("pattern.flip", vec![("axis", Value::Choice("horizontal".into()))]),
    ] {
        let mut s = pattern_session();
        bezier_triangle(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn rotation_about_the_centre_keeps_lengths_and_turns_handles() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let len = outline_length(&s, piece);
    let h = handle_start(&s, seg);
    run(&mut s, "pattern.rotate", &[("angle", Value::rad(std::f64::consts::FRAC_PI_2))]).unwrap();
    assert_close(outline_length(&s, piece), len, 1e-9);
    assert_point_close(handle_start(&s, seg), dvec2(-h.y, h.x), 1e-9);
}

#[test]
fn scale_about_a_pivot_point() {
    let mut s = pattern_session();
    let piece = rect(&mut s, dvec2(10.0, 10.0), dvec2(20.0, 10.0));
    run(&mut s, "pattern.scale", &[("x", Value::number(2.0)), ("y", Value::number(3.0)), ("pivot_mode", Value::Choice("point".into())), ("pivot", Value::Point(dvec2(10.0, 10.0)))]).unwrap();
    let b = geometry(&s).piece(piece).unwrap().bounds;
    assert_point_close(b.min, dvec2(10.0, 10.0), 1e-9);
    assert_point_close(b.max, dvec2(50.0, 40.0), 1e-9);
}

#[test]
fn flip_mirrors_points_handles_and_guides() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let guide = add_guide(&mut s, dvec2(0.0, 0.0), 0.25);
    let h = handle_start(&s, seg);
    let c = geometry(&s).piece(piece).unwrap().bounds.centre();
    set_selected(&mut s, &[piece, guide]);
    run(&mut s, "pattern.flip", &[("axis", Value::Choice("horizontal".into())), ("pivot_mode", Value::Choice("point".into())), ("pivot", Value::Point(c))]).unwrap();
    assert_point_close(handle_start(&s, seg), dvec2(-h.x, h.y), 1e-9);
    assert_close(guide_angle(&s, guide), std::f64::consts::PI - 0.25, 1e-12);
}

#[test]
fn a_piece_and_its_own_point_move_once() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let corner = vertex(&s, piece, 0);
    set_selected(&mut s, &[piece, corner]);
    run(&mut s, "pattern.move", &[("delta", Value::Point(dvec2(5.0, 0.0)))]).unwrap();
    assert_point_close(point_at(&s, corner), dvec2(5.0, 0.0), 0.0);
}

#[test]
fn transforms_refuse_a_selection_with_a_locked_piece() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(20.0, 0.0), dvec2(10.0, 10.0));
    lock(&mut s, b);
    let before = snapshot(&s);
    set_selected_unchecked(&mut s, &[a, b]);
    let err = run(&mut s, "pattern.move", &[("delta", Value::Point(dvec2(1.0, 0.0)))]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::Locked(b).message()));
    assert_eq!(snapshot(&s).content(), before.content());
}
```

Documented helpers: `bezier_triangle(s) -> (ObjectId, ObjectId)` (a selected triangle whose first segment is a Bezier with `handle_start = (10, 20)`; returns the piece and that segment), `rect(s, min, size) -> ObjectId`, `outline_length`, `handle_start`, `add_guide`, `guide_angle`, `vertex(s, piece, i)`, `point_at`. `src/seamwright-ui/src/canvas/tests/transform.rs`:

```rust
#[test]
fn a_long_drag_is_one_undo_step() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    let undo = undo_len(&shell);
    shell.canvas_drag_steps(dvec2(50.0, 25.0), dvec2(250.0, 125.0), 400);
    assert_eq!(undo_len(&shell), undo + 1);
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(200.0, 100.0), 1e-6);
}

#[test]
fn escape_during_a_drag_restores_the_piece() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    let before = active_document(&shell);
    let undo = undo_len(&shell);
    shell.canvas_drag_then(dvec2(50.0, 25.0), dvec2(150.0, 75.0), |sh| sh.press("Escape"));
    assert_eq!(active_document(&shell).content(), before.content());
    assert_eq!(undo_len(&shell), undo);
    assert_eq!(redo_len(&shell), 0);
    assert_point_close(piece_bounds(&shell, piece).min, DVec2::ZERO, 0.0);
}

#[test]
fn the_rotate_handle_snaps_to_fifteen_degrees_with_shift() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.canvas_drag_rotate_handle(0.30, Modifiers { shift: true, ..Modifiers::default() });
    assert_close(piece_rotation(&shell, piece), 15f64.to_radians(), 1e-9);
}
```

Documented fixtures: `Shell::canvas_drag_steps(&mut self, from, to, steps: usize)`, `Shell::canvas_drag_then(&mut self, from, to, before_release: impl FnOnce(&mut Shell))`, `Shell::canvas_drag_rotate_handle(&mut self, radians: f64, modifiers: Modifiers)` (drags the rotate handle so the pointer turns that angle about the pivot), `shell_rect`, `piece_bounds`, `active_document`, `redo_len`, `piece_rotation` (the angle of the first outline edge). `escape_during_a_drag_restores_the_piece` checks that Escape ends the drag; the drag does not resume when the pointer moves on. In `src/seamwright-render/src/canvas/snap/tests.rs`:

```rust
#[test]
fn constrain_angle_keeps_distance_and_snaps_direction() {
    let c = constrain_angle(DVec2::ZERO, dvec2(10.0, 9.0), std::f64::consts::FRAC_PI_4);
    assert_close(c.x, c.y, 1e-12);
    assert_close(c.length(), dvec2(10.0, 9.0).length(), 1e-12);
    assert_point_close(constrain_angle(dvec2(5.0, 5.0), dvec2(5.0, 5.0), 0.1), dvec2(5.0, 5.0), 0.0);
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd transform` and `cargo test -p seamwright-ui transform`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (setup: a selected rectangle; values `[("Delta", "5 0")]`, `[("Angle", "30")]`, `[("X", "2"), ("Y", "2")]`, `[("Axis", "Horizontal")]`; check: one more undo step and the piece bounds changed).
- [ ] **Step 5: Update the pattern skill:** point resolution, handle rule, guide transforms, drags as gestures, Escape and `cancel_gesture`, the transform frame.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add move, rotate, scale and flip with canvas drags"`.

---

### Task 5: Align, distribute, arrow-key nudging and the transform panel

**Files:**
- Create: `src/seamwright-ui/src/canvas/transform_panel.rs`, `src/seamwright-ui/src/canvas/tests/transform_panel.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/transform.rs`, `src/seamwright-cmd/src/builtin/pattern/transform/tests.rs`, `src/seamwright-ui/src/canvas/{mod.rs, shared.rs, settings.rs, view.rs}`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, the three exit case tables, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/transform.rs`, `src/seamwright-ui/src/canvas/{mod.rs, settings.rs}`, `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/properties.rs` (a right-docked panel).

**Interfaces:**
- Consumes: Task 4; m1c `param_field`, `FieldValue`, `EditorEnv`, `PanelContext::run_command`.
- Produces:
  - `pattern.align` "Align…": `objects`, `mode` (`Choice` `left`, `centre_x`, `right`, `top`, `centre_y`, `bottom`, required), `reference` (`Choice` `selection`, `primary`; default `selection`). Each object (bounds per `objects_bounds` of that one object) is translated along one axis so its matching edge or centre equals the reference's (the union bounds of all objects, or the primary's bounds). Fewer than 2 objects gives `TooFewPoints { needed: 2, found }`.
  - `pattern.distribute` "Distribute…": `objects`, `axis` (`Choice` `x`, `y`, required), `mode` (`Choice` `centres`, `gaps`; default `centres`). The objects sorted by their bounds centre on the axis keep the first and last in place; `centres` spaces the centres evenly; `gaps` makes the gaps between consecutive bounds equal. Fewer than 3 gives `TooFewPoints { needed: 3, found }`.
  - Canvas settings gain `nudge_step` (mm, default 1) and `nudge_large_step` (mm, default 10).
  - Canvas commands, each running `pattern.move { delta }` on the selection (one undo step per press):

| Id | Label | Shortcut | Delta |
|---|---|---|---|
| `canvas.nudge_left` / `canvas.nudge_right` | "Nudge Left" / "Nudge Right" | ArrowLeft / Right | `(∓nudge_step, 0)` |
| `canvas.nudge_up` / `canvas.nudge_down` | "Nudge Up" / "Nudge Down" | ArrowUp / ArrowDown | `(0, ±nudge_step)` |
| `canvas.nudge_left_large` / `canvas.nudge_right_large` | "Nudge Left Far" / "Nudge Right Far" | Shift+ArrowLeft / Shift+Right | `(∓nudge_large_step, 0)` |
| `canvas.nudge_up_large` / `canvas.nudge_down_large` | "Nudge Up Far" / "Nudge Down Far" | Shift+Up / Shift+ArrowDown | `(0, ±nudge_large_step)` |
| `canvas.set_nudge_steps` | "Nudge Steps…" | | `step`, `large_step` (mm `0.001..=1000`, required); sets the settings |

  - Panel `canvas.transform` "Transform" (`DockSide::Right`), registered by `CanvasMod` with a view from `CanvasUiMod`. With a non-empty selection it shows: an anchor choice (`Text::TransformAnchor`, nine options `top_left` … `bottom_right` plus `centre`, panel state, default `centre`), fields X and Y (the anchor point of `objects_bounds`; for a single point its position), W and H (the bounds size; disabled for a single point), Angle (shows 0), and a lock-aspect toggle (`Text::TransformKeepRatio`, default on). Edits: X or Y runs `pattern.move` with the difference; W or H runs `pattern.scale` about the anchor with `new / old` (both factors equal when keep-ratio is on); Angle runs `pattern.rotate` about the anchor by the typed angle and the field returns to 0. A number drag passes one `GestureId`. Fields use `param_field` with millimetre and radian `ParamDef`s, so display units apply. With an empty selection the fields are disabled. Strings: `Text::TransformX` "X", `TransformY` "Y", `TransformWidth` "W", `TransformHeight` "H", `TransformAngle` "Angle", plus the anchor option labels.

- [ ] **Step 1: Write the failing tests.** In `transform/tests.rs`:

```rust
#[test]
fn align_left_to_the_selection_and_to_the_primary() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(10.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(40.0, 30.0), dvec2(20.0, 10.0));
    set_selected(&mut s, &[a, b]);
    run(&mut s, "pattern.align", &[("mode", Value::Choice("left".into()))]).unwrap();
    assert_close(bounds(&s, b).min.x, 10.0, 1e-9);
    run(&mut s, "pattern.align", &[("mode", Value::Choice("top".into())), ("reference", Value::Choice("primary".into()))]).unwrap();
    assert_close(bounds(&s, a).max.y, 40.0, 1e-9);
}

#[test]
fn distribute_centres_and_gaps() {
    let mut s = pattern_session();
    let a = rect(&mut s, dvec2(0.0, 0.0), dvec2(10.0, 10.0));
    let b = rect(&mut s, dvec2(15.0, 0.0), dvec2(30.0, 10.0));
    let c = rect(&mut s, dvec2(90.0, 0.0), dvec2(10.0, 10.0));
    set_selected(&mut s, &[a, b, c]);
    run(&mut s, "pattern.distribute", &[("axis", Value::Choice("x".into()))]).unwrap();
    assert_close(bounds(&s, b).centre().x, 50.0, 1e-9);
    run(&mut s, "pattern.distribute", &[("axis", Value::Choice("x".into())), ("mode", Value::Choice("gaps".into()))]).unwrap();
    assert_close(bounds(&s, b).min.x - 10.0, 90.0 - bounds(&s, b).max.x, 1e-9);
    set_selected(&mut s, &[a, b]);
    assert!(run(&mut s, "pattern.distribute", &[("axis", Value::Choice("x".into()))]).is_err());
}
```

`src/seamwright-ui/src/canvas/tests/transform_panel.rs`:

```rust
#[test]
fn arrow_keys_nudge_by_the_configured_steps() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Right");
    shell.press("Shift+Up");
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(1.0, 10.0), 1e-9);
    assert_eq!(undo_len(&shell), 3);
}

#[test]
fn typed_values_in_the_transform_panel_move_and_scale() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.show_panel("canvas.transform");
    shell.choose("Anchor", "Bottom left");
    shell.enter_value("X", "20");
    assert_point_close(piece_bounds(&shell, piece).min, dvec2(20.0, 0.0), 1e-9);
    shell.enter_value("W", "200");
    assert_point_close(piece_bounds(&shell, piece).max, dvec2(220.0, 100.0), 1e-9);
}
```

`Shell::show_panel(&mut self, id: &str)` (runs the panel's toggle command when hidden) and `Shell::choose(&mut self, label: &str, option: &str)` are documented fixtures (add them if missing).
- [ ] **Step 2: Run** the two test groups. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases.** Rows for `align`, `distribute` (setup: three rectangles selected), each nudge (check: bounds moved by the step), `set_nudge_steps` (values `[("Step", "2"), ("Large step", "20")]`), and the new panel's toggle command in `exit_cases/shell.rs`.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add align, distribute, nudging and the transform panel"`.

---

### Task 6: Point editing commands: add, split, intersect, curve points, convert

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/points.rs`, `src/seamwright-cmd/src/builtin/pattern/points/tests/{mod.rs, split.rs, convert.rs}`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs}`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/ops.rs`, `src/seamwright-doc/src/pattern/{views.rs, geometry.rs}`, `.claude/skills/seamwright-codebase-geom/SKILL.md`.

**Interfaces:**
- Consumes: `Curve::split`, `Curve::t_at_length`, `Curve::intersect`, `catmull_rom`; `ops::targets`, `ensure_unlocked`, `check_pieces`.
- Produces commands. Shared: `segment` (`Ref { kinds: [pattern.segment], optional: true }`, default null: the selection's primary segment, else `NothingSelected`); `point` likewise for `pattern.point`.

| Id | Label | Parameters |
|---|---|---|
| `pattern.add_point` | "Add Point…" | `segment`, `distance` (mm `0..=1e6`, required), `from` (`Choice` `start`, `end`; default `start`) |
| `pattern.split_segment` | "Split Segment…" | `segment`, `mode` (`Choice` `at_length`, `at_ratio`, `every_length`, `equal_parts`; default `at_ratio`), `length` (mm `0.001..=1e6`, default 10), `ratio` (dimensionless `0.000001..=0.999999`, default 0.5), `count` (`Int` 1..=1000, default 2), `from` (`Choice` `start`, `end`, `centre`; default `start`) |
| `pattern.add_point_at_intersection` | "Add Point at Intersection…" | `first`, `second` (`Ref` segment, optional, default null: the selection's last two segments, primary as `second`), `both` (`Bool`, default true) |
| `pattern.add_curve_point` | "Add Curve Point…" | `segment`, `at` (`Point`, required) |
| `pattern.straighten_segment` | "Straighten Segment" | `segment` |
| `pattern.convert_point` | "Convert Point…" | `point`, `to` (`Choice` `corner`, `smooth`, `curve`, required), `keep_shape` (`Bool`, default true) |
| `pattern.curve_to_curve_points` | "Bezier to Curve Points…" | `segment`, `count` (`Int` 1..=100, default 3) |

  - **Splitting at a length** `s` in `(0, L)` (outside gives `OutOfRange { what: "length" }`): a new vertex at the point at length `s`, which becomes the end of the first part and the start of the second, both in the contour's segment list in order. Lines split into lines; Beziers and conics split exactly (`Curve::split` at `t_at_length`), handles from the halves' control points; the new vertex is smooth unless the segment is a line. A spline splits at the point: vias before it stay in the first part and vias after it in the second; the first part's `handle_end` and the second part's `handle_start` become the control offsets of the original cubic span split at that point (de Casteljau), and each outer end whose handle was automatic gets the original span's control offset, so the halves keep the original tangents. The via next to the cut no longer has its original neighbour, so each half also gains up to two vias on the original curve between that via and the cut (at the fewest that bring the half within 0.1 mm of the original, sampled at 64 points per span), placed by length.
  - `add_point`: one split at `distance` from the chosen end.
  - `split_segment` split positions (lengths from the start; each must lie in `(0, L)`): `at_length` one at `length` (`from = end`: at `L − length`; `centre`: at `L/2 ± length/2`, two splits); `at_ratio` one at `ratio × L` (`end`: `(1 − ratio) × L`); `every_length` `count` parts of `length` from the start (`k × length`, k = 1..=count), from the end (`L − k × length`), or centred (`L/2 − count × length/2 + k × length`, k = 0..=count, keeping those strictly inside); `equal_parts` `count` equal parts (`k × L / count`, k = 1..count).
  - `add_point_at_intersection`: a vertex on `first` at each crossing with `second` (and on `second` too when `both`), splitting at the crossing's length; none gives `NoIntersection`.
  - `add_curve_point`: on a line the segment becomes a spline with one via at the closest point to `at`; on a spline a via is inserted at the closest point, in order by length; a Bezier or conic gives `ConvertFirst(segment)`.
  - `straighten_segment`: shape `line`, handles zero, vias removed from the document.
  - `convert_point`: `corner` clears `smooth`; `smooth` sets it and, where both segments at the vertex have handles there, aligns them to the bisector of their directions (the out-handle direction and the negated in-handle direction, averaged), keeping each length (a line at the vertex first becomes a Bezier with handles of one third of its chord along it); `curve` turns an interior vertex into a via: its two segments merge into one spline from the previous vertex to the next with the vertex (and their vias) as vias, plus, when `keep_shape`, a via at the midpoint by length of each merged segment that was not a spline. An outline that would keep fewer than 3 vertices gives `WouldDegenerate(point)`. A via converted to `corner` splits its spline there, as a length split does.
  - `curve_to_curve_points`: a Bezier or conic becomes a spline with `count` vias at equal lengths and its end handles set to the original's end control offsets; a line or spline gives `ConvertFirst(segment)`.

- [ ] **Step 1: Write the failing tests** (`points/tests/mod.rs` documented helpers: `line_piece(s) -> (ObjectId, ObjectId)` (100 × 50 rectangle; returns the piece and its bottom segment), `bezier_piece_segment(s) -> ObjectId`, `spline_piece_segment(s) -> ObjectId` (a closed piece whose first segment is the spline (0,0)→(100,0) through vias (30, 40) and (70, 40)), `edge_lengths(s, piece) -> Vec<f64>`, `contour_of(s, segment) -> ContourGeom`):

```rust
#[test]
fn every_point_command_runs_undoes_and_compares() {
    let cases: Vec<(&str, fn(&mut Session) -> Vec<(&'static str, Value)>)> = vec![
        ("pattern.add_point", |s| { let (_, seg) = line_piece(s); vec![("segment", Value::Ref(Some(seg))), ("distance", Value::mm(30.0))] }),
        ("pattern.split_segment", |s| { let (_, seg) = line_piece(s); vec![("segment", Value::Ref(Some(seg)))] }),
        ("pattern.add_curve_point", |s| { let (_, seg) = line_piece(s); vec![("segment", Value::Ref(Some(seg))), ("at", Value::Point(dvec2(50.0, 5.0)))] }),
        ("pattern.straighten_segment", |s| vec![("segment", Value::Ref(Some(spline_piece_segment(s))))]),
        ("pattern.curve_to_curve_points", |s| vec![("segment", Value::Ref(Some(bezier_piece_segment(s))))]),
    ];
    for (id, setup) in cases {
        let mut s = pattern_session();
        let params = setup(&mut s);
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn adding_a_point_splits_a_line_exactly() {
    let mut s = pattern_session();
    let (piece, seg) = line_piece(&mut s);
    run(&mut s, "pattern.add_point", &[("segment", Value::Ref(Some(seg))), ("distance", Value::mm(30.0))]).unwrap();
    assert_eq!(edge_lengths(&s, piece), vec![30.0, 70.0, 50.0, 100.0, 50.0]);
}

#[test]
fn splitting_a_bezier_keeps_its_shape_and_length() {
    let mut s = pattern_session();
    let seg = bezier_piece_segment(&mut s);
    let before = contour_of(&s, seg).path.clone();
    run(&mut s, "pattern.add_point", &[("segment", Value::Ref(Some(seg))), ("distance", Value::mm(40.0))]).unwrap();
    let after = contour_of(&s, seg).path.clone();
    assert_close(after.length(), before.length(), 1e-6);
    for p in before.flatten(0.01) { assert!(after.closest(p).distance < 1e-6); }
}

#[test]
fn split_modes_place_points_where_stated() {
    for (mode, extra, want) in [
        ("at_ratio", vec![("ratio", Value::number(0.25))], vec![25.0, 75.0]),
        ("every_length", vec![("length", Value::mm(30.0)), ("count", Value::Int(3))], vec![30.0, 30.0, 30.0, 10.0]),
        ("every_length", vec![("length", Value::mm(30.0)), ("count", Value::Int(3)), ("from", Value::Choice("end".into()))], vec![10.0, 30.0, 30.0, 30.0]),
        ("every_length", vec![("length", Value::mm(30.0)), ("count", Value::Int(2)), ("from", Value::Choice("centre".into()))], vec![20.0, 30.0, 30.0, 20.0]),
        ("equal_parts", vec![("count", Value::Int(4))], vec![25.0, 25.0, 25.0, 25.0]),
    ] {
        let mut s = pattern_session();
        let (piece, seg) = line_piece(&mut s);
        let mut params = vec![("segment", Value::Ref(Some(seg))), ("mode", Value::Choice(mode.into()))];
        params.extend(extra);
        run(&mut s, "pattern.split_segment", &params).unwrap();
        let lens = edge_lengths(&s, piece);
        for (got, w) in lens.iter().zip(&want) { assert_close(*got, *w, 1e-9); }
    }
}

#[test]
fn a_split_spline_stays_within_a_tenth_of_a_millimetre() {
    let mut s = pattern_session();
    let seg = spline_piece_segment(&mut s);
    let before = contour_of(&s, seg).path.clone();
    let half = contour_of(&s, seg).edges[0].length / 2.0;
    run(&mut s, "pattern.add_point", &[("segment", Value::Ref(Some(seg))), ("distance", Value::mm(half))]).unwrap();
    let after = contour_of(&s, seg).path.clone();
    for p in before.flatten(0.01) { assert!(after.closest(p).distance < 0.1); }
}

#[test]
fn out_of_range_splits_and_bezier_curve_points_are_refused() {
    let mut s = pattern_session();
    let (_, seg) = line_piece(&mut s);
    assert!(matches!(run(&mut s, "pattern.add_point", &[("segment", Value::Ref(Some(seg))), ("distance", Value::mm(100.0))]), Err(CommandError::Failed(m)) if m.key().local() == "error_out_of_range"));
    let b = bezier_piece_segment(&mut s);
    assert_eq!(run(&mut s, "pattern.add_curve_point", &[("segment", Value::Ref(Some(b))), ("at", Value::Point(dvec2(10.0, 10.0)))]).unwrap_err(), CommandError::Failed(PatternError::ConvertFirst(b).message()));
}
```

`points/tests/convert.rs`: `a_corner_becomes_a_curve_point_and_back` (rectangle vertex to `curve` leaves 3 vertices and one spline with 3 vias when `keep_shape`; converting that via back to `corner` gives 4 vertices); `smoothing_aligns_both_handles` (after `smooth`, the two handles at the vertex are antiparallel within 1e-9 rad and keep their lengths); `a_triangle_vertex_cannot_become_a_curve_point` (`WouldDegenerate`); `intersections_add_points_on_both_segments` (an internal line crossing a rectangle's interior internal line: both get a vertex at the crossing); `curve_points_from_a_bezier_keep_its_end_tangents`.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd points`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (setup: a rectangle with its bottom segment selected, or a rectangle vertex selected for `convert_point`; values as in the tests).
- [ ] **Step 5: Update the pattern skill:** split rules, the spline split tangent rule, convert rules.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add point editing: add, split, intersect, curve points and convert"`.

---

### Task 7: Canvas point editing: handles, curve points, insertion and the original outline

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/pattern/points.rs`, `src/seamwright-cmd/src/builtin/pattern/points/tests/mod.rs`, `src/seamwright-ui/src/canvas/{drag.rs, view.rs, settings.rs, mod.rs}`, `src/seamwright-ui/src/canvas/tests/points.rs` (create), `src/seamwright-ui/strings/en.json`, both exit case tables, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-ui/src/canvas/{drag.rs, select.rs, view.rs}`, `src/seamwright-cmd/src/builtin/pattern/points.rs`.

**Interfaces:**
- Consumes: Tasks 4 and 6; Part A overlay `show_handles`, `PickTarget::Handle`.
- Produces:
  - `pattern.set_handle` "Set Handle…": `segment`, `end` (`Choice` `start`, `end`, required), `offset` (`Point`, required). Sets that handle. When the vertex at that end is smooth, the other segment's handle at the same vertex is turned to point opposite, keeping its own length. A line gives `ConvertFirst(segment)`; a conic with `end = end` gives `ConvertFirst(segment)`; a spline sets its end handle override.
  - Canvas, points mode: selected Bezier and conic segments show their handles (`show_handles`, handles passed to `pick_all`). Dragging a handle runs `pattern.set_handle` each frame with one gesture. Dragging a via moves it with `pattern.move`. Double-clicking on a segment (not on a point) runs `pattern.add_point` at the clicked length from the start. With Alt held, a click on a line or spline runs `pattern.add_curve_point` at the click.
  - `CanvasSettings::show_reference_outline` (default true) and `canvas.toggle_reference_outline` "Show Original Outline While Editing": during a points-mode drag the overlay draws, in `palette.preview`, the dragged pieces' outlines as they were when the drag started.

- [ ] **Step 1: Write the failing tests.** In `points/tests/mod.rs`, `set_handle_keeps_a_smooth_vertex_smooth` (an ellipse piece; set the first segment's start handle to `(0, 80)`; the last segment's end handle is antiparallel and keeps its length) and `set_handle_refuses_lines` (`ConvertFirst`); plus run/undo/compare for `set_handle`. `src/seamwright-ui/src/canvas/tests/points.rs`:

```rust
#[test]
fn dragging_a_handle_is_one_undo_step() {
    let mut shell = Shell::start();
    let (piece, seg) = shell_bezier_triangle(&mut shell);
    shell.press("D");
    shell.select(&[seg]);
    let h = handle_world(&shell, seg);
    let undo = undo_len(&shell);
    shell.canvas_drag(h, h + dvec2(10.0, 0.0), Modifiers::default());
    assert_eq!(undo_len(&shell), undo + 1);
    assert_point_close(handle_world(&shell, seg), h + dvec2(10.0, 0.0), 1e-3);
    assert!(piece_exists(&shell, piece));
}

#[test]
fn double_click_on_a_segment_adds_a_point() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("D");
    shell.canvas_double_click(dvec2(40.0, 0.0));
    assert_eq!(vertex_count(&shell, piece), 5);
}

#[test]
fn the_original_outline_shows_during_a_point_drag() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("D");
    let lines = shell.canvas_drag_inspect(dvec2(100.0, 50.0), dvec2(120.0, 60.0), |sh| sh.app().canvas_status().unwrap().overlay_lines);
    assert!(lines >= 4);
    assert!(piece_exists(&shell, piece));
}
```

`CanvasStatus` gains `overlay_lines: usize` (the overlay scene's line count, used by the status readout of drawn items and by this test). Documented fixtures: `shell_bezier_triangle`, `Shell::select(&mut self, ids: &[ObjectId])`, `handle_world`, `piece_exists`, `vertex_count`, `Shell::canvas_drag_inspect<R>(&mut self, from, to, inspect: impl FnOnce(&Shell) -> R) -> R` (reads state before release).
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (`set_handle`: the setup creates a Bezier triangle and selects its Bezier segment, which fills the `segment` default; values `[("End", "Start"), ("Offset", "0 30")]`; `toggle_reference_outline`: the flag flipped).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Edit handles, curve points and point insertion on the canvas"`.

---

### Task 8: Curve editing: bend, curvature scale, rounded corners and point reduction

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/curves.rs`, `src/seamwright-cmd/src/builtin/pattern/curves/tests.rs`, `src/seamwright-ui/src/canvas/tests/curves.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, tools.rs}`, `src/seamwright-cmd/src/builtin/pattern/tools/tests.rs`, `src/seamwright-ui/src/canvas/{mod.rs, shared.rs, drag.rs, view.rs, tool_input.rs}`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/icons/tests.rs`, `src/seamwright-ui/strings/en.json`, both exit case tables, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-geom/SKILL.md` (reduction), `src/seamwright-cmd/src/builtin/pattern/{points.rs, ops.rs}`, `src/seamwright-ui/src/canvas/drag.rs`.

**Interfaces:**
- Consumes: Tasks 6 and 7; `reduce_spline_vias`, `reduce_cubic_chain`, `ReduceTarget`.
- Produces commands:

| Id | Label | Parameters |
|---|---|---|
| `pattern.bend_segment` | "Bend Segment…" | `segment`, `t` (dimensionless `0..=1`, required), `to` (`Point`, required) |
| `pattern.scale_curvature` | "Scale Curvature…" | `segment`, `factor` (dimensionless `0..=10`, required) |
| `pattern.smooth_corner` | "Round Corner…" | `point`, `length` (mm `0.01..=1e5`, default 10), `curvature` (dimensionless `0..=2`, default 0.55) |
| `pattern.reduce_points` | "Reduce Curve Points…" | `segments` (`RefList { kinds: [pattern.segment, pattern.contour, pattern.piece] }`, default empty: the selection, or every piece when the selection is empty), `mode` (`Choice` `ratio`, `tolerance`; default `ratio`), `ratio` (`0..=1`, default 0.5), `tolerance` (mm `0.001..=100`, default 0.2) |

  - **Bend.** `t` is clamped to `[0.05, 0.95]` and is a length fraction along the segment. Let `Δ = to − B(t)`. A line first becomes a Bezier with handles at one and two thirds of its chord. A Bezier moves `P1 += k(1 − t)Δ` and `P2 += k t Δ` with `k = 1 / (3t(1 − t)((1 − t)² + t²))`, so the curve passes through `to` at the same parameter (here `t` is the curve parameter at that length fraction). A conic moves its control point by `Δ · D(t) / (2w t (1 − t))`, `D(t) = (1 − t)² + 2w t(1 − t) + t²`. A spline moves its via nearest to `B(t)` (by length) by `Δ`.
  - **Scale curvature.** A Bezier scales both handles by `factor`; a conic moves its control point to `M + factor · (P1 − M)` with `M` the chord midpoint; a spline scales each via's offset from the chord line (perpendicular component) by `factor`; a line gives `NotCurved(segment)`.
  - **Round corner.** The vertex's two segments are cut at `length` from the vertex along each (exact split; `length` at or beyond either segment's length gives `OutOfRange { what: "length" }`); the vertex and the two short parts are removed; a Bezier joins the two new points with handles along the cut curves' tangents toward the old vertex, each of length `curvature × length`. A vertex of an open contour's end gives `OutOfRange { what: "point" }`. A vertex left with fewer than 3 outline vertices cannot occur (rounding adds a vertex).
  - **Reduce.** Each selected spline segment keeps the vias `reduce_spline_vias` returns (removed via points leave the document). Each maximal run of consecutive Bezier segments in a contour joined at smooth, unlocked vertices is reduced with `reduce_cubic_chain` (locked vertices are pinned); removed vertices leave the document and the merged segments take the returned cubics' handles. Corners, locked points and line segments never change.
  - **Suggested amount.** Engine addition: `CommandDef` gains `suggest: Option<SuggestFn>`, `type SuggestFn = fn(&Document, &Selection, &ParamValues) -> Option<ParamValues>`; every `CommandDef` sets it (`None` for all but this command). When the parameter prompt's command has one, the prompt shows a button `Text::PromptSuggest` "Suggest"; clicking it calls the function with the active document, its selection and the prompt's current values and replaces the fields it returns. `pattern.reduce_points` suggests `mode = ratio` and the `ratio` that keeps the same number of points as `tolerance` mode at 0.2 mm keeps on the same segments (under `ReduceTarget::Ratio`'s meaning), or `None` when nothing would be removed. A test checks the suggested ratio run gives the same point count as the 0.2 mm tolerance run on the test curve, and a shell test clicks Suggest and checks the ratio field.
  - Canvas mode `canvas.mode_curvature` "Edit Curvature" (shortcut C, `CanvasMode::Curvature`): a drag on a segment runs `pattern.bend_segment` each frame with the press's length fraction as `t` and the cursor as `to`, one gesture.
  - Tool `pattern.round_corner` "Round Corner" (no shortcut; new icon `Icon::CIRCLE_HALF_STROKE` (`'\u{f042}'`, unverified, confirmed by the glyph test), shown in the tool strip): prompt `Object { kinds: [pattern.point] }` with message `pattern.prompt_pick_corner` "Pick a corner to round."; then `Pointer` and `Value { name: length }` with message `pattern.prompt_round_length` "Click or type the rounding length."; a pointer input uses the distance from the corner to `press`. Finishes `pattern.smooth_corner` with `point`, `length` and its `curvature` option.

- [ ] **Step 1: Write the failing tests** (`curves/tests.rs`):

```rust
#[test]
fn bending_passes_the_curve_through_the_target() {
    for make in [line_segment_piece as fn(&mut Session) -> ObjectId, bezier_piece_segment, conic_piece_segment] {
        let mut s = pattern_session();
        let seg = make(&mut s);
        run(&mut s, "pattern.bend_segment", &[("segment", Value::Ref(Some(seg))), ("t", Value::number(0.5)), ("to", Value::Point(dvec2(50.0, 30.0)))]).unwrap();
        assert!(segment_path(&s, seg).closest(dvec2(50.0, 30.0)).distance < 1e-6);
    }
}

#[test]
fn curvature_scales_and_lines_refuse() {
    let mut s = pattern_session();
    let seg = bezier_piece_segment(&mut s);
    let h = handle_start(&s, seg);
    run(&mut s, "pattern.scale_curvature", &[("segment", Value::Ref(Some(seg))), ("factor", Value::number(0.5))]).unwrap();
    assert_point_close(handle_start(&s, seg), h * 0.5, 1e-12);
    let line = line_segment_piece(&mut s);
    assert_eq!(run(&mut s, "pattern.scale_curvature", &[("segment", Value::Ref(Some(line))), ("factor", Value::number(2.0))]).unwrap_err(), CommandError::Failed(PatternError::NotCurved(line).message()));
}

#[test]
fn rounding_a_rectangle_corner() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let corner = vertex(&s, piece, 1);
    run(&mut s, "pattern.smooth_corner", &[("point", Value::Ref(Some(corner)))]).unwrap();
    let g = geometry(&s);
    let o = &g.piece(piece).unwrap().outline;
    assert_eq!(o.vertices().len(), 5);
    assert!(o.vertices().iter().any(|v| g.point(*v).unwrap().distance(dvec2(90.0, 0.0)) < 1e-9));
    assert!(o.vertices().iter().any(|v| g.point(*v).unwrap().distance(dvec2(100.0, 10.0)) < 1e-9));
    let err = run(&mut s, "pattern.smooth_corner", &[("point", Value::Ref(Some(vertex(&s, piece, 3)))), ("length", Value::mm(60.0))]).unwrap_err();
    assert!(matches!(err, CommandError::Failed(m) if m.key().local() == "error_out_of_range"));
}

#[test]
fn reducing_a_freehand_outline_keeps_its_shape() {
    let mut s = pattern_session();
    let piece = dense_freehand_circle(&mut s);
    let before = outline_path(&s, piece);
    let n = vertex_count_of(&s, piece);
    run(&mut s, "pattern.reduce_points", &[("mode", Value::Choice("tolerance".into())), ("tolerance", Value::mm(0.2))]).unwrap();
    assert!(vertex_count_of(&s, piece) < n);
    let after = outline_path(&s, piece);
    for p in before.flatten(0.05) { assert!(after.closest(p).distance <= 0.2 + 1e-6); }
}

#[test]
fn reduction_keeps_corners_and_locked_points() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let before = snapshot(&s);
    run(&mut s, "pattern.reduce_points", &[("segments", Value::RefList(vec![piece])), ("ratio", Value::number(0.0))]).unwrap();
    assert_eq!(snapshot(&s).content(), before.content());
}
```

Documented helpers: `line_segment_piece`, `conic_piece_segment` (a piece whose first segment is a conic from (0,0) to (100,0) with control (50, 50) and weight 0.8), `segment_path`, `dense_freehand_circle` (a freehand circle of radius 50 with tolerance 0.01, so it has many vertices), `outline_path`, `vertex_count_of`. Add run/undo/compare for all four commands. In `tools/tests.rs`: `the_round_corner_tool_uses_the_typed_length`. In `canvas/tests/curves.rs`: `a_curvature_drag_bends_a_line_in_one_step` (mode C, drag the middle of a rectangle's bottom edge down by 10 mm; one undo step; the segment passes within 1e-3 mm of the release point).
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (each command with a setup that selects a suitable segment or point; `mode_curvature`: the mode changed).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add curve bending, curvature scaling, rounded corners and point reduction"`.

---

### Task 9: Snapping and smart guides

**Files:**
- Create: `src/seamwright-ui/src/canvas/snapping.rs`, `src/seamwright-ui/src/canvas/tests/snapping.rs`
- Modify: `src/seamwright-render/src/canvas/snap.rs`, `src/seamwright-render/src/canvas/snap/tests.rs`, `src/seamwright-ui/src/canvas/{mod.rs, settings.rs, drag.rs, tool_input.rs, view.rs}`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-render/SKILL.md`, `src/seamwright-render/src/canvas/{pick.rs, scene.rs, snap.rs}`, `src/seamwright-ui/src/canvas/{drag.rs, tool_input.rs}`.

**Interfaces:**
- Consumes: `PatternGeometry`, `Viewport`, `Curve::intersect`, `Path::closest`.
- Produces: the `snap` items of the Public interface summary, with these rules:
  - Candidates within `tolerance_px / zoom` mm of the cursor, skipping objects in `exclude` and anything locked: with `geometry`, vertices (`Vertex`), vias (`CurvePoint`), each edge's half-length point (`Midpoint`), crossings between edges whose bounds lie within the tolerance box (`Intersection`), and the nearest point on an edge (`OnSegment`); with `guides`, the nearest point on a guide (`Guide`) and guide-guide crossings (`GuideCrossing`); with `grid`, the nearest multiple of the snap step (`Grid`; owner rulings: the snap step is its own setting, typed by the user with fractions accepted, default 25 mm, independent of zoom and of the drawn grid; active whenever Snap to Grid is on, whether or not the grid is shown; the drawn grid size is metric, default 10 mm, and resizes with zoom).
  - The arbiter picks by kind priority `Vertex`, `Intersection`, `Midpoint`, `CurvePoint`, `GuideCrossing`, `Guide`, `OnSegment`, `Grid`, then by distance.
  - Smart guides apply when no candidate of a kind above `OnSegment` wins and `smart_guides` is on: the cursor's x becomes the x of the nearest vertex whose x lies within the tolerance (and likewise y, independently), and each alignment adds a `SmartGuide` from that vertex to the result.
  - Canvas settings gain `snap_geometry` (true), `snap_grid` (false), `smart_guides` (true), `snap_guides` (true). Commands `canvas.toggle_snap` "Snap to Pattern", `canvas.toggle_grid_snap` "Snap to Grid", `canvas.toggle_smart_guides` "Smart Guides", `canvas.toggle_guide_snap` "Snap to Guides". The tolerance is 8 points.
  - Canvas use: tool pointer inputs (press, release; not freehand samples) are snapped before sending, with the tool's own new objects excluded. Drags (pieces, points, handles) show the live candidate for the grabbed point (owner ruling: the pressed point's own position moved by the drag when the press lands on a vertex, curve point or handle; otherwise the press position plus the offset) and apply it on release as a final correction in the same gesture, excluding the dragged objects. Holding Mod during a drag or tool input turns snapping off for it. Shift constraints (`constrain_angle`, 45° step, from Task 4) apply even when snapping is off, before snapping.
  - The overlay shows a `Marker` at the snapped point (shape by kind: `Square` vertex, `Ring` midpoint and curve point, `Disc` others), the smart guides as preview lines, and a label `Text::SnapLabel` "{source} to {target}" where source is the grabbed item (`Text::SnapSourcePoint` "Point", `SnapSourcePiece` "Piece", `SnapSourceCursor` "Cursor") and target the kind (`Text::SnapVertex` "point", `SnapIntersection` "intersection", `SnapMidpoint` "midpoint", `SnapCurvePoint` "curve point", `SnapGuideCrossing` "guide crossing", `SnapGuide` "guide", `SnapOnSegment` "line", `SnapGrid` "grid").

- [ ] **Step 1: Write the failing tests** (`snap/tests.rs`, with the Part A render fixtures):

```rust
fn settings() -> SnapSettings { SnapSettings { geometry: true, grid: true, grid_spacing: 10.0, smart_guides: true, guides: true, tolerance_px: 8.0 } }
fn view() -> Viewport { Viewport { centre: DVec2::ZERO, zoom: 2.0, size: dvec2(800.0, 800.0) } }

#[test]
fn vertices_beat_midpoints_lines_and_grid() {
    let (g, _) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let o = snap(&g, dvec2(1.5, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(o.hit.map(|h| h.kind), Some(SnapKind::Vertex));
    assert_point_close(o.point, DVec2::ZERO, 0.0);
    let m = snap(&g, dvec2(51.0, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(m.hit.map(|h| h.kind), Some(SnapKind::Midpoint));
    let l = snap(&g, dvec2(30.0, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(l.hit.map(|h| h.kind), Some(SnapKind::OnSegment));
    assert_point_close(l.point, dvec2(30.0, 0.0), 1e-9);
}

#[test]
fn excluded_objects_and_far_cursors_do_not_snap() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let all: BTreeSet<ObjectId> = std::iter::once(piece).chain(owned_by(&g, piece)).collect();
    let s = SnapSettings { grid: false, smart_guides: false, ..settings() };
    assert_eq!(snap(&g, dvec2(1.0, 1.0), &view(), &s, &all).hit, None);
    assert_eq!(snap(&g, dvec2(30.0, 20.0), &view(), &s, &BTreeSet::new()).hit, None);
}

#[test]
fn smart_guides_align_with_nearby_vertices() {
    let (g, _) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let s = SnapSettings { grid: false, ..settings() };
    let o = snap(&g, dvec2(101.5, 200.0), &view(), &s, &BTreeSet::new());
    assert_eq!(o.hit, None);
    assert_close(o.point.x, 100.0, 0.0);
    assert_close(o.point.y, 200.0, 0.0);
    assert_eq!(o.guides.len(), 1);
}

#[test]
fn grid_snap_and_angle_constraint() {
    let (g, _) = geometry_and(|_tx| ());
    let o = snap(&g, dvec2(12.0, -18.5), &view(), &settings(), &BTreeSet::new());
    assert_eq!(o.hit.map(|h| h.kind), Some(SnapKind::Grid));
    assert_point_close(o.point, dvec2(10.0, -20.0), 0.0);
}
```

`owned_by(&PatternGeometry, piece) -> Vec<ObjectId>` is a documented fixture. Canvas tests (`canvas/tests/snapping.rs`): `polygon_clicks_snap_to_existing_vertices` (draw a polygon whose first click lands 1 mm from a rectangle corner; the vertex equals the corner exactly); `a_dragged_piece_snaps_on_release` (drag a rectangle so its corner ends 1 mm from another's corner; after release the corners coincide, one undo step); `mod_disables_snapping_for_one_drag`; `snap_toggles_record_no_undo_step`.
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** for the four toggles.
- [ ] **Step 5: Update the skills:** render (the arbiter and priorities), pattern (snap on release, tool inputs snapped, Mod disables, Shift constraint independent of snapping).
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add snapping with one arbiter and smart guides"`.

---

### Task 10: Delete with dependents

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/delete.rs`, `src/seamwright-cmd/src/builtin/pattern/delete/tests.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/mod.rs`, `src/seamwright-ui/src/canvas/view.rs` (Delete key comes through the keymap; nothing else), `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/{ops.rs, points.rs}`.

**Interfaces:**
- Consumes: Tasks 1, 3 and 6 (`ensure_unlocked`, the segment merge and split helpers in `points.rs`).
- Produces `pattern.delete` "Delete" (shortcut Delete), parameter `objects` (`RefList { kinds: [] }`, default empty: the selection). Objects are handled pieces first, then guides, contours, segments, points, each group in ascending id, skipping objects an earlier step already removed:
  - **Piece:** the piece and every point, segment and contour it owns.
  - **Guide:** the guide.
  - **Contour:** an internal contour leaves its piece's `internals` and the document with its segments and points. An outline contour gives `WouldDegenerate(contour)`.
  - **Vertex point:** its two segments merge into one from the previous vertex to the next: two lines give a line; two splines give a spline whose vias are both lists in order; otherwise a Bezier whose handles are the outer control offsets of the two segments in cubic form (a line's `(B − A)/3`; a Bezier's handle; a conic's `2w/(1 + w) · (P1 − P0)`; a spline's first or last cubic span's offset). An outline left with fewer than 3 vertices gives `WouldDegenerate(point)`. A closed internal contour left with fewer than 3 vertices is deleted whole. At either end of an open contour, the end segment and the point are removed, and an open contour left with no segment is deleted whole.
  - **Via point:** it leaves its segment's `via` list; a spline with no vias left becomes a Bezier with its end handles, or a line when both are automatic.
  - **Segment:** an outline segment gives `WouldDegenerate(segment)`. A segment of a closed internal contour or hole opens the contour at that segment (the chain starts after it; `closed` false; a hole becomes `internal`). A segment of an open contour splits it into two open contours in the same piece (an empty side is dropped), and points left with no segment are removed.
  - The selection is empty afterwards. Every removed object leaves no reference to it anywhere in the document.
  - **Curves (owner ruling):** parameter `curves` (`Choice` `change`, `keep_shape`; default `change`). When the objects include a via point, or a vertex whose two segments are not both lines, the Delete prompt opens and asks how to treat the curves: "Change the curve" (`change`, the rules above), "Keep the shape" (`keep_shape`) or Cancel (nothing changes, no undo step). With `keep_shape`, each changed segment becomes a spline, and curve points are added by the walk that spline splitting uses: the whole segment is compared with the original path at matching positions along it, a point is added where the gap passes the margin, and the walk repeats until a full pass finds every sample within it. A delete that changes no curve does not open the prompt. Tests: deleting a via with `keep_shape` stays within the margin of the original path; with `change` it matches the rules above; Cancel leaves the document and undo history unchanged.
  - **When Delete asks (owner ruling):** the decision whether the prompt opens, and what it offers, is a general part of a command's definition, so a mod's command can do the same; the shell has no special case for Delete. Engine addition (owner consent): `CommandDef` gains an optional function, set by a builder method, that decides from the session whether the parameter prompt opens before a run and which fields and choices it shows. A command without one keeps today's rule (the prompt opens when a parameter is missing or the command has a suggestion function). `pattern.delete` uses it: no prompt when no curve changes; the `curves` field alone when one does.
  - **Sharp corners (owner ruling):** when a deleted vertex is a sharp corner (the curve does not pass smoothly through it), "Keep the shape" is not offered: the prompt offers "Change the curve" or Cancel. Tests: deleting a sharp corner shows only "Change the curve"; deleting a smooth vertex shows both answers.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn deleting_a_piece_takes_everything_it_owns() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(10.0)), ("piece", Value::Ref(Some(piece)))]).unwrap();
    let before = snapshot(&s);
    run(&mut s, "pattern.delete", &[("objects", Value::RefList(vec![piece]))]).unwrap();
    assert!(document(&s).is_empty());
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn deleting_a_vertex_merges_its_segments() {
    let mut s = pattern_session();
    let piece = polygon(&mut s, &[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
    let mid = vertex(&s, piece, 1);
    run(&mut s, "pattern.delete", &[("objects", Value::RefList(vec![mid]))]).unwrap();
    let g = geometry(&s);
    let o = &g.piece(piece).unwrap().outline;
    assert_eq!(o.vertices().len(), 4);
    assert_eq!(o.edges[0].shape, SegmentShape::Line);
    assert_close(o.edges[0].length, 100.0, 1e-12);
}

#[test]
fn deleting_a_triangle_vertex_is_refused() {
    let mut s = pattern_session();
    let piece = polygon(&mut s, &[(0.0, 0.0), (50.0, 0.0), (0.0, 50.0)]);
    let v = vertex(&s, piece, 0);
    let before = snapshot(&s);
    assert_eq!(run(&mut s, "pattern.delete", &[("objects", Value::RefList(vec![v]))]).unwrap_err(), CommandError::Failed(PatternError::WouldDegenerate(v).message()));
    assert_eq!(snapshot(&s).content(), before.content());
}

#[test]
fn deleting_internal_segments_opens_or_splits() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    run(&mut s, "pattern.add_internal_rectangle", &[("width", Value::mm(20.0)), ("height", Value::mm(10.0)), ("piece", Value::Ref(Some(piece))), ("role", Value::Choice("hole".into()))]).unwrap();
    let hole = internal(&s, piece, 0);
    run(&mut s, "pattern.delete", &[("objects", Value::RefList(vec![hole.edges[0].segment]))]).unwrap();
    let opened = internal(&s, piece, 0);
    assert!(!opened.closed);
    assert_eq!(opened.role, ContourRole::Internal);
    assert_eq!(opened.edges.len(), 3);
    run(&mut s, "pattern.delete", &[("objects", Value::RefList(vec![opened.edges[1].segment]))]).unwrap();
    assert_eq!(internals_len(&s, piece), 2);
}

#[test]
fn every_delete_leaves_no_dangling_reference() {
    for target in deletable_targets() {
        let mut s = pattern_session();
        let ids = bodice_like_document(&mut s);
        let objects = (target)(&s, &ids);
        let _ = run(&mut s, "pattern.delete", &[("objects", Value::RefList(objects))]);
        assert!(dangling_references(document(&s)).is_empty());
        assert!(geometry(&s).issues().iter().all(|i| i.severity != Severity::Error));
    }
}
```

Documented helpers: `polygon(s, &[(f64, f64)]) -> ObjectId`, `document(s) -> &Document`, `internal(s, piece, i) -> ContourGeom`, `internals_len`, `bodice_like_document(s) -> FixtureIds` (a piece with curves, a via, an internal line, an internal shape, a hole and a guide; returns their ids), `deletable_targets() -> Vec<fn(&Session, &FixtureIds) -> Vec<ObjectId>>` (each single object kind, a piece with its own points, a vertex plus its segment, every object at once), `dangling_references(&Document) -> Vec<(ObjectId, ParamName)>` (every `Ref` and `RefList` entry whose target is missing). Also test the via and spline rules (`deleting_the_last_via_makes_a_bezier_or_line`) and `deleting_an_outline_segment_is_refused`.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd delete`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit case** (setup: a selected rectangle; check: no pieces left, one more undo step).
- [ ] **Step 5: Update the pattern skill** with the dependents rules.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Delete pattern objects with their dependents"`.

---

### Task 11: Guidelines, rulers and grid display

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/guides.rs`, `src/seamwright-cmd/src/builtin/pattern/guides/tests.rs`, `src/seamwright-ui/src/canvas/{rulers.rs, guides.rs}`, `src/seamwright-ui/src/canvas/rulers/tests.rs`, `src/seamwright-ui/src/canvas/tests/guides.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/mod.rs`, `src/seamwright-render/src/canvas/scene.rs`, `src/seamwright-render/src/canvas/scene/tests.rs`, `src/seamwright-ui/src/canvas/{mod.rs, view.rs, settings.rs}`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, both exit case tables, `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-doc/src/pattern/views.rs` (`GuideView`), `src/seamwright-render/src/canvas/scene.rs`, `src/seamwright-ui/src/canvas/{view.rs, drag.rs, snapping.rs}`, `src/seamwright-ui/src/units.rs`.

**Interfaces:**
- Consumes: Tasks 3 (lock), 4 (guide transforms), 9 (guide snapping), 10 (`pattern.delete` removes guides).
- Produces commands (`guide` is `Ref { kinds: [pattern.guide], optional: true }`, default null: the selection's primary guide):

| Id | Label | Parameters | Effect |
|---|---|---|---|
| `pattern.add_guide` | "Add Guide…" | `origin` (`Point`, required), `angle` (rad `0..=π`, default 0) | a new guide, selected |
| `pattern.add_guide_along_segment` | "Guide Along Segment" | `segment` (default the primary segment) | a guide through the segment's start and end |
| `pattern.add_guide_through_points` | "Guide Through Points" | `first`, `second` (`Ref` point, default the selection's last two points) | coincident points give `OutOfRange { what: "point" }` |
| `pattern.move_guide` | "Move Guide…" | `guide`, `distance` (mm, required) | origin moves by `distance` along the guide's left normal |
| `pattern.flip_guide` | "Flip Guide" | `guide` | angle `+ π/2`, normalised to `[0, π)`, about the origin |
| `pattern.offset_guides` | "Offset Guide…" | `guide`, `interval` (mm, required), `count` (`Int` 1..=1000, default 1) | `count` new guides at `k × interval` along the left normal |
| `pattern.delete_all_guides` | "Delete All Guides" | | every unlocked guide |

  - Locked guides refuse every command and drag (Global Constraints).
  - `build_scene` draws each guide as a line across `view.visible()` in `palette.guide` (locked in `palette.locked`) when `DisplayOptions::show_guides` (new field, default true); guides are view-dependent, so they join the overlay scene, not the document scene key.
  - **Rulers.** With `show_rulers`, strips 20 points wide along the canvas's top and left edges. Ticks: major spacing is the smallest of 1, 2 or 5 × 10^k display units at least 60 points apart, and each major interval is divided into 5 equal parts (2 parts for a "2" spacing), a minor tick at each inner division; labels in display units relative to the ruler origin (view state, default the pattern origin). Dragging from the square where the strips meet sets the ruler origin; double-clicking that square resets it. Crate-private pure helper `ruler_ticks(view_start: f64, view_end: f64, points_per_unit: f64) -> Vec<Tick>` with `Tick { pub at: f64, pub major: bool }`.
  - **Guide gestures.** Pressing on the top ruler and dragging into the canvas previews a horizontal guide; releasing inside runs `pattern.add_guide { origin: (0, y), angle: 0 }`; the left ruler gives a vertical guide (`angle = π/2`, origin `(x, 0)`). Shift snaps the guide to the nearest ruler tick. In pieces mode, dragging an unlocked guide moves it with `pattern.move_guide` in one gesture; releasing it over a ruler or outside the canvas cancels the gesture and runs `pattern.delete { objects: [guide] }`.
  - `canvas.toggle_guides` "Show Guides". Strings: `Text::CanvasRulerCorner` "Ruler origin" (accessible name of the corner square).

- [ ] **Step 1: Write the failing tests.** `guides/tests.rs`: run/undo/compare for each command; `guides_move_flip_and_offset` (a horizontal guide at y = 10 moved by 5 is at y = 15; flipped it is vertical; `offset_guides` with interval 10 and count 3 adds guides at y = 25, 35, 45); `guides_through_points_and_along_segments` (angles and origins); `delete_all_guides_skips_locked_ones`. `rulers/tests.rs`:

```rust
#[test]
fn ruler_ticks_pick_readable_spacing() {
    let ticks = ruler_ticks(0.0, 100.0, 4.0);
    let majors: Vec<f64> = ticks.iter().filter(|t| t.major).map(|t| t.at).collect();
    assert_eq!(majors, vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    assert_eq!(ticks.iter().filter(|t| !t.major).count(), 5);
}
```

(At 4 points per unit, a 10-unit spacing is 40 points, under 60; a 20-unit spacing is 80 points. A "2" spacing divides each interval in 2, so the 5 intervals give 5 minor ticks, at 10, 30, 50, 70 and 90.) `canvas/tests/guides.rs`: `dragging_from_the_top_ruler_adds_a_horizontal_guide`; `dragging_a_guide_off_the_canvas_deletes_it` (one undo step, no guide left); `locked_guides_refuse_drags`; `guides_snap_tool_clicks` (with `snap_guides`, a polygon click 1 mm from a guide lands on it).
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (setup: one guide, selected, or a rectangle with a selected segment; values such as `[("Origin", "0 10")]`, `[("Distance", "5")]`, `[("Interval", "10")]`).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add guidelines, rulers and guide gestures"`.

---

### Task 12: 2D measurement, internal distances and walking pieces

**Files:**
- Create: `src/seamwright-doc/src/pattern/measure.rs`, `src/seamwright-doc/src/pattern/measure/tests.rs`, `src/seamwright-ui/src/canvas/{measure.rs, walk.rs}`, `src/seamwright-ui/src/canvas/tests/{measure.rs, walk.rs}`
- Modify: `src/seamwright-doc/src/pattern/mod.rs`, `src/seamwright-ui/src/canvas/{mod.rs, shared.rs, view.rs}`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-doc/src/pattern/geometry.rs`, `src/seamwright-ui/src/canvas/{view.rs, snapping.rs, shared.rs}`, `src/seamwright-geom/src/path.rs`.

**Interfaces:**
- Consumes: `PatternGeometry`, `Path::point_at_length`, `Path::closest`, `Path::intersections`, snapping (Task 9).
- Produces the `measure` items of the Public interface summary, with these rules:
  - `contour_position` is the closest point of the contour's path to `at`, as a length from its first vertex; `None` for an unknown contour.
  - `length_along`: positions on different contours give `NotOnContour(to.contour)`. On a closed contour `forward` is the length from `from` to `to` in the path's direction, wrapping, and `backward = total − forward`; on an open one `forward = |to.length − from.length|` and `backward` is `None`.
  - `internal_distances`: for an internal or hole contour with `ToOutline`, `left` is the distance from the contour's leftmost point (on its exact bounds' left side) leftward along a horizontal ray to the first crossing with the outline, and likewise `right`, `top` (upward from the topmost point) and `bottom`; with `ToCentre` the rays start at the contour's bounds centre. For a point or an open internal line only `ToCentre` applies (`ToOutline` gives `OutOfRange { what: "mode" }`); a point's rays start at the point. A ray that meets no outline gives `None`. An object not in a piece gives `MissingObject`.
  - `walk_pose`: let `F` be the point at `fixed.length + walked` along the fixed contour and `M` the point at `moving.length + walked` (or `− walked` when `reverse`) along the moving contour, wrapping on closed contours and clamped on open ones. `transform` is the rigid motion (preceded by a reflection across the moving tangent line at `M` when `mirror`) that takes `M` to `F` and the moving contour's walking-direction tangent at `M` to the fixed one's at `F`. `fixed_marks` lists each vertex of the fixed contour passed so far with its walked distance (`0..=walked`), likewise `moving_marks`.
  - Canvas mode `canvas.mode_measure` "Measure" (shortcut M, `CanvasMode::Measure`): the first and second clicks (snapped) set two points; the overlay draws a line between them and a label `Text::MeasureReadout` "{distance}  dx {dx}  dy {dy}  {angle}" in display units; when both points snap onto the same contour it adds `Text::MeasureAlong` "along {forward} / {backward}". A third click starts again; Escape clears. `CanvasStatus` gains `measurement: Option<(f64, Option<AlongLengths>)>`.
  - Canvas mode `canvas.mode_walk` "Walk Pieces" (shortcut W, `CanvasMode::Walk`): the first click on an outline sets the fixed start, the second on another outline the moving start; dragging along the fixed outline sets `walked` to the length from the fixed start to the cursor's closest point, snapping to marks within the snap tolerance. Commands `canvas.walk_forward` "Walk Forward" (Period) and `canvas.walk_back` "Walk Back" (Comma) change `walked` by `nudge_step`; `canvas.walk_reverse` "Reverse Walk Direction" and `canvas.walk_mirror` "Mirror Walking Piece" flip the setup flags. The overlay draws the moving piece's outline under `transform` in `palette.preview`, the marks on both outlines, and a readout `Text::WalkReadout` "walked {walked}  next mark gap {gap}" (the gap between the next fixed mark and the nearest moving mark). The document never changes. `CanvasStatus` gains `walk: Option<WalkPose>`.
  - `canvas.set_distance_display` "Internal Distances…" with `mode` (`Choice` `off`, `outline`, `centre`, required) sets a setting; while not `off`, every selected internal contour or point shows its four distances as dimension lines with labels (an unsupported combination shows nothing for that object).

- [ ] **Step 1: Write the failing tests** (`measure/tests.rs`, with the doc fixtures):

```rust
#[test]
fn lengths_along_a_closed_outline_go_both_ways() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "P"));
    let g = PatternGeometry::build(&doc);
    let c = g.piece(piece).unwrap().outline.id;
    let a = contour_position(&g, c, dvec2(50.0, -1.0)).unwrap();
    let b = contour_position(&g, c, dvec2(101.0, 25.0)).unwrap();
    let l = length_along(&g, a, b).unwrap();
    assert_close(l.forward, 75.0, 1e-9);
    assert_close(l.backward.unwrap(), 225.0, 1e-9);
}

#[test]
fn internal_distances_to_the_outline_and_from_the_centre() {
    let (doc, (piece, shape)) = doc_with_pair(|tx| { let p = insert_rect_piece(tx, DVec2::ZERO, dvec2(200.0, 100.0), "P"); (p, insert_internal_rect(tx, p, dvec2(20.0, 30.0), dvec2(40.0, 20.0), "internal")) });
    let g = PatternGeometry::build(&doc);
    let d = internal_distances(&g, shape, DistanceMode::ToOutline).unwrap();
    assert_eq!((d.left, d.right, d.top, d.bottom), (Some(20.0), Some(140.0), Some(50.0), Some(30.0)));
    let c = internal_distances(&g, shape, DistanceMode::ToCentre).unwrap();
    assert_eq!((c.left, c.top), (Some(40.0), Some(60.0)));
    assert!(g.piece(piece).is_some());
}

#[test]
fn walking_aligns_the_moving_point_and_lists_marks() {
    let (doc, (a, b)) = doc_with_pair(|tx| (insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "A"), insert_rect_piece(tx, dvec2(0.0, 100.0), dvec2(80.0, 40.0), "B")));
    let g = PatternGeometry::build(&doc);
    let fixed = ContourPosition { contour: g.piece(a).unwrap().outline.id, length: 0.0 };
    let moving = ContourPosition { contour: g.piece(b).unwrap().outline.id, length: 0.0 };
    let pose = walk_pose(&g, &WalkSetup { fixed, moving, reverse: false, mirror: false }, 90.0).unwrap();
    assert_point_close(pose.transform.transform_point2(pose.moving_point), pose.fixed_point, 1e-9);
    assert_point_close(pose.fixed_point, dvec2(90.0, 0.0), 1e-9);
    assert_eq!(pose.fixed_marks.len(), 1);
    assert_eq!(pose.moving_marks.len(), 2);
    assert_close(pose.moving_marks[1].1, 80.0, 1e-9);
}
```

`doc_with_pair` is a documented helper (like `doc_with`, returning the closure's value). Also `positions_on_different_contours_are_refused` and `open_lines_only_measure_from_the_centre`. Canvas tests: `measure_mode_reads_distance_and_along_lengths` (two clicks on a rectangle's outline; `canvas_status().measurement` holds the straight distance and both along lengths; no undo step); `walk_mode_steps_with_the_keyboard` (set up a walk with two clicks, press Period three times with nudge step 1, `walk` pose walked is 3; the document is unchanged).
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** for every new `canvas.*` command (checks: mode or setting changed, or walk state changed after a setup that starts a walk; no undo step).
- [ ] **Step 5: Update the pattern skill:** measurement and walking are view state over `measure` functions; the walk pose rule.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add 2D measurement, internal distances and piece walking"`.

---

### Task 13: Engine addition: document fragments and the session clipboard

**Files:**
- Create: `src/seamwright-doc/src/fragment.rs`, `src/seamwright-doc/src/fragment/tests.rs`
- Modify: `src/seamwright-doc/src/lib.rs`, the `seamwright-doc` files holding `ReadErrorKind` and `Transaction`, the `seamwright-cmd` files holding `Session` and `CommandContext` and their tests, every exhaustive match on `ReadErrorKind` (including the interface's error text), `src/seamwright-ui/strings/en.json` if read errors have keyed text, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, the native codec (value encoding and its limits), `Transaction`, `Session`.

**Interfaces:**
- Consumes: m1b native value encoding, `Catalog`, `ParamDef::check`, `Transaction::insert`.
- Produces the Engine additions of the Public interface summary, with these rules:
  - `Fragment::extract` takes the roots and every object reachable from them through `Ref` and `RefList` values, in ascending id order; `roots()` keeps the given order without duplicates; an unknown root gives `EditError::UnknownObject`.
  - `to_json` writes `{"format": "seamwright-fragment", "version": 1, "roots": [<id>...], "objects": [{"id": <id>, "kind": "<kind>", "values": {<name>: <value>...}}...]}` with values in the native value encoding.
  - `from_json` checks, in order: size at most `MAX_FRAGMENT_BYTES` (`EntryTooLarge { limit }`), JSON (`Json`), shape (`Shape`), tag (`WrongFormatTag`), version (`UnsupportedFormatVersion` for a version above 1), kinds known to the catalog (`UnknownKind`), each object's values against its kind's schema (`Schema`), duplicate ids (`DuplicateObject`), and every reference and root pointing inside the fragment (`DanglingReference(id)`). Locations name the JSON pointer of the failing part.
  - `insert_fragment` inserts every object with a fresh id, rewriting `Ref` and `RefList` values through the old-to-new map, in an order where each object's reference targets are inserted before it; a reference cycle gives `EditError::RefTarget`. It returns the map.
  - `Session::set_clipboard` stores the fragment and increments `clipboard_serial`. `CommandContext::set_clipboard` records the fragment during a run; the session applies it, as `set_clipboard` does, only when the run succeeds.

- [ ] **Step 1: Write the failing tests** (`fragment/tests.rs`, with the doc pattern fixtures):

```rust
#[test]
fn a_fragment_holds_the_reference_closure() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P"));
    let f = Fragment::extract(&doc, &[piece]).unwrap();
    assert_eq!(f.roots(), &[piece]);
    assert_eq!(f.objects().len(), 1 + 1 + 4 + 4);
}

#[test]
fn fragments_round_trip_through_json_and_insert_with_new_ids() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "P"));
    let cat = pattern_catalog();
    let f = Fragment::extract(&doc, &[piece]).unwrap();
    let back = Fragment::from_json(&f.to_json(), &cat).unwrap();
    assert_eq!(back, f);
    let mut ed = Editor::from_parts(doc.clone(), History::default(), cat.clone());
    let map = ed.edit(&label(), None, |tx| tx.insert_fragment(&back)).unwrap();
    let new_piece = map[&piece];
    assert_ne!(new_piece, piece);
    let g = PatternGeometry::build(ed.document());
    assert_eq!(g.pieces().len(), 2);
    assert!(g.issues().is_empty());
}

#[test]
fn foreign_or_newer_fragments_are_refused() {
    let cat = pattern_catalog();
    for (text, kind) in [
        ("hello", "json"),
        (r#"{"format": "something-else", "version": 1, "roots": [], "objects": []}"#, "tag"),
        (r#"{"format": "seamwright-fragment", "version": 2, "roots": [], "objects": []}"#, "version"),
        (r#"{"format": "seamwright-fragment", "version": 1, "roots": [9], "objects": []}"#, "dangling"),
    ] {
        let err = Fragment::from_json(text, &cat).unwrap_err();
        let ok = match kind {
            "json" => matches!(err.kind, ReadErrorKind::Json { .. }),
            "tag" => matches!(err.kind, ReadErrorKind::WrongFormatTag { .. }),
            "version" => matches!(err.kind, ReadErrorKind::UnsupportedFormatVersion { .. }),
            _ => matches!(err.kind, ReadErrorKind::DanglingReference(_)),
        };
        assert!(ok, "{kind}: {err}");
    }
    assert!(matches!(Fragment::from_json(&" ".repeat(MAX_FRAGMENT_BYTES + 1), &cat).unwrap_err().kind, ReadErrorKind::EntryTooLarge { .. }));
}
```

In `seamwright-cmd` session tests: `the_clipboard_serial_counts_sets` and `a_failed_run_does_not_set_the_clipboard` (a fixture command that sets the clipboard and then fails).
- [ ] **Step 2: Run** `cargo test -p seamwright-doc -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Update the skills** (doc: fragments and their checks; cmd: the session clipboard).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add document fragments and a session clipboard"`.

---

### Task 14: Copy, paste and mirror paste

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/clipboard.rs`, `src/seamwright-cmd/src/builtin/pattern/clipboard/tests.rs`, `src/seamwright-ui/src/canvas/tests/clipboard.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, tools.rs, fixtures.rs}`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/icons/tests.rs`, `src/seamwright-ui/src/canvas/view.rs` (tool strip), `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/{ops.rs, transform.rs}`, `src/seamwright-doc/src/fragment.rs`.

**Interfaces:**
- Consumes: Task 13; `ops::replica_offsets`, `extent_along`, `transform_points`, `check_inside`, `target_piece`.
- Produces:

| Id | Label | Shortcut | Parameters |
|---|---|---|---|
| `pattern.copy` | "Copy" | Mod+C | |
| `pattern.paste` | "Paste" | Mod+V | `placement` (`Choice` `offset`, `at_point`; default `offset`), `at` (`Point`, default origin), `count`, `interval`, `angle` |
| `pattern.mirror_paste` | "Mirror Paste" | Mod+Shift+V | the same, plus `axis` (`Choice` `horizontal`, `vertical`; default `horizontal`, named as in `pattern.flip`) |

  - `copy` takes the selected pieces; with none, the internal contours that are selected or own a selected object. It sets the clipboard to their fragment and records no undo step. Nothing suitable gives `NothingSelected`.
  - `paste` inserts the clipboard `count` times. Copy `k` is translated by the base offset plus `replica_offsets(extent, count, interval, angle)[k]`, where `extent` is the copied set's exact extent along `angle`; the base offset is `(10, −10)` mm for `offset` and, for `at_point`, the vector from the copied set's bounds centre to `at`. Pieces paste as new pieces. Contours paste into `target_piece` (each must pass `check_inside`). A root of another kind gives `WrongKind { object, expected: "piece" }`; an empty clipboard gives `ClipboardEmpty`. The new pieces or contours are selected.
  - `mirror_paste` also reflects each copy through its own bounds centre, handles included, as `pattern.flip` does: `horizontal` mirrors x (across the vertical line), `vertical` mirrors y.
  - Tool `pattern.paste_here` "Paste Here": prompt `Pointer { stream: false, anchor: None }` with message `pattern.prompt_paste_here` "Click where the copy goes."; finishes `pattern.paste { placement: at_point, at: press }`. It appears in the tool strip with `Icon::PASTE` (`'\u{f0ea}'`, unverified, confirmed by the glyph test).

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn copy_then_paste_offsets_the_copy_and_selects_it() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    run(&mut s, "pattern.copy", &[]).unwrap();
    assert_eq!(undo_len(&s), 1);
    run(&mut s, "pattern.paste", &[]).unwrap();
    let sel = selected(&s);
    assert_eq!(sel.len(), 1);
    assert_ne!(sel[0], piece);
    assert_point_close(bounds(&s, sel[0]).min, dvec2(10.0, -10.0), 1e-9);
}

#[test]
fn paste_repeats_with_count_and_interval_at_a_point() {
    let mut s = pattern_session();
    rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    run(&mut s, "pattern.copy", &[]).unwrap();
    run(&mut s, "pattern.paste", &[("placement", Value::Choice("at_point".into())), ("at", Value::Point(dvec2(500.0, 0.0))), ("count", Value::Int(3)), ("interval", Value::mm(10.0))]).unwrap();
    let xs: Vec<f64> = selected(&s).iter().map(|id| bounds(&s, *id).centre().x).collect();
    assert_eq!(xs.len(), 3);
    for (x, want) in xs.iter().zip([500.0, 610.0, 720.0]) { assert_close(*x, want, 1e-9); }
}

#[test]
fn mirror_paste_reflects_each_copy_in_place() {
    let mut s = pattern_session();
    let (piece, seg) = bezier_triangle(&mut s);
    let h = handle_start(&s, seg);
    run(&mut s, "pattern.copy", &[]).unwrap();
    run(&mut s, "pattern.mirror_paste", &[]).unwrap();
    let copy = selected(&s)[0];
    assert_point_close(bounds(&s, copy).min, bounds(&s, piece).min + dvec2(10.0, -10.0), 1e-9);
    let copied_seg = first_segment(&s, copy);
    assert_point_close(handle_start(&s, copied_seg), dvec2(-h.x, h.y), 1e-9);
}

#[test]
fn internal_shapes_paste_into_the_selected_piece() {
    let mut s = pattern_session();
    let a = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    run(&mut s, "pattern.add_internal_circle", &[("size", Value::mm(10.0)), ("piece", Value::Ref(Some(a)))]).unwrap();
    run(&mut s, "pattern.copy", &[]).unwrap();
    let b = rect(&mut s, dvec2(300.0, 0.0), dvec2(200.0, 100.0));
    run(&mut s, "pattern.paste", &[("placement", Value::Choice("at_point".into())), ("at", Value::Point(dvec2(400.0, 50.0)))]).unwrap();
    assert_eq!(internals_len(&s, b), 1);
}

#[test]
fn an_empty_clipboard_is_refused() {
    let mut s = pattern_session();
    assert_eq!(run(&mut s, "pattern.paste", &[]).unwrap_err(), CommandError::Failed(PatternError::ClipboardEmpty.message()));
}
```

`first_segment(s, piece) -> ObjectId` is a documented helper. Run/undo/compare for `paste` and `mirror_paste`; `copy` records no undo step. Canvas test (`canvas/tests/clipboard.rs`): `copy_and_paste_by_keyboard_between_two_documents` (select a rectangle, Mod+C, Mod+N, Mod+V: the new document has one piece) and `paste_here_places_the_copy_at_the_click`.
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** (setup: a selected rectangle, copied for the paste commands; checks: piece count grew, or clipboard serial grew for `copy`).
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add copy, paste and mirror paste for pieces and internal shapes"`.

---

### Task 15: Shell addition: the system clipboard

**Files:**
- Create: `src/seamwright-ui/src/clipboard.rs`, `src/seamwright-ui/src/clipboard/tests.rs`
- Modify: `src/seamwright-ui/src/{app.rs, shortcuts.rs, lib.rs, strings.rs, fixtures.rs}`, `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md` (toolkit notes on copy and paste events), `src/seamwright-ui/src/shortcuts.rs` (how `Event::Copy`, `Event::Cut` and `Event::Paste` become chords), `src/seamwright-ui/src/app.rs`.

**Interfaces:**
- Consumes: Task 13 (`Fragment`, `Session::clipboard`, `set_clipboard`, `clipboard_serial`); Task 14 (`pattern.copy` on Mod+C, `pattern.paste` on Mod+V).
- Produces:
  - After every command run, when `clipboard_serial` changed, the shell writes the clipboard fragment's `to_json` text to the system clipboard through the egui context's copy-text output.
  - On `Event::Paste(text)` outside a focused text field: when `Fragment::from_json(text, catalog)` succeeds, the shell calls `set_clipboard` and then dispatches the Mod+V chord through the keymap as for any key press; when it fails, the shell shows `Text::StatusClipboardNotPattern` "The clipboard holds no pattern pieces." in the status line and dispatches nothing, so a stale in-app fragment never pastes in place of the user's text. A paste event inside a focused text field stays with the text field.
  - `Shell::paste_text(&mut self, text: &str)` (sends `Event::Paste`) and `Shell::copied_text(&self) -> Option<String>` (the last copy-text output) are documented fixtures.

- [ ] **Step 1: Write the failing tests** (`clipboard/tests.rs`):

```rust
#[test]
fn copying_writes_the_fragment_text_to_the_system_clipboard() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    assert!(text.contains("\"seamwright-fragment\""));
}

#[test]
fn pasting_fragment_text_from_another_instance_inserts_it() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let text = shell.copied_text().unwrap();
    let mut other = Shell::start();
    other.paste_text(&text);
    assert_eq!(piece_count(&other), 1);
}

#[test]
fn foreign_clipboard_text_pastes_nothing() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.press("Mod+C");
    let before = piece_count(&shell);
    shell.paste_text("plain words from a mail program");
    assert_eq!(piece_count(&shell), before);
    assert!(shell.has("The clipboard holds no pattern pieces."));
}
```

`piece_count(&Shell) -> usize` (pieces in the active document) is a documented helper. `foreign_clipboard_text_pastes_nothing` covers the stale-fragment case: an in-app copy exists, and the foreign text still pastes nothing.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui clipboard`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block. Record the copy-text call in the toolkit notes.
- [ ] **Step 4: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui .claude/skills` then `git commit -m "Share pattern fragments through the system clipboard"`.

---

### Task 19: Keep proportions in typed shape prompts

**Files:**
- Modify: `src/seamwright-doc/src/schema.rs` and its tests, `src/seamwright-cmd/src/builtin/pattern/{create.rs, internals.rs}` and their tests, the parameter prompt in `src/seamwright-ui/src/` (`invoke.rs`, `editors.rs`) and its tests, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `src/seamwright-doc/src/schema.rs` (`ParamSchema`), `src/seamwright-ui/src/invoke.rs`.

**Interfaces:**
- Consumes: Task 1 (`pattern.add_internal_rectangle`, `pattern.add_internal_ellipse`); Part A `pattern.create_rectangle`, `pattern.create_ellipse`.
- Produces:
  - Engine addition: `ParamSchema::with_ratio_link(self, a: ParamName, b: ParamName) -> Result<ParamSchema, SchemaError>` marks two parameters of the schema as a proportional pair; both must exist and be `Number` types of the same unit, else `SchemaError::InvalidDefinition` with reason `invalid_ratio_link`. `ParamSchema::ratio_links(&self) -> &[(ParamName, ParamName)]`. The link changes no check and no run: a command still gets each value as given.
  - The four shape commands link `width` and `height`.
  - Parameter prompt: between the fields of a linked pair it shows a toggle `Text::PromptKeepRatio` "Keep proportions", off when the prompt opens. While it is on, committing a new value `v` in one field sets the other to `other × v / old`, where `old` and `other` are the two values before the edit; when `old` is 0 or either value is unset, the other field is left as it is.
- [ ] **Step 1: Write the failing tests:** schema tests for `with_ratio_link` (a valid pair, an unknown name, a non-number, mixed units); a shell test that opens "Add Internal Rectangle…" on a selected piece, types width 20 and height 10, turns on Keep proportions, types width 40 and checks height reads 20, then applies and checks a 40 × 20 contour.
- [ ] **Step 2: Implement** until they pass.
- [ ] **Step 3: Skills.** The doc skill states the ratio link and that it changes no check; the ui skill states the prompt toggle; the pattern skill lists the linked commands.
- [ ] **Step 4: Commit.** `git commit -m "Keep proportions between linked fields in parameter prompts"`.

---

### Task 16: The pattern-domain skill and the skill updates

**Files:**
- Modify: `.claude/skills/seamwright-codebase-pattern/SKILL.md` (plus `references/` files if the size limit needs them), `.claude/skills/seamwright-codebase-geom/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md`, `.claude/skills/seamwright-codebase-core/skill-map.json`
- Read: `.claude/skills/seamwright-codebase-core/SKILL.md` (`## Creating a domain skill`), every file under `src/seamwright-doc/src/pattern/`, `src/seamwright-cmd/src/builtin/pattern/`, `src/seamwright-ui/src/canvas/`, and the module lists of `src/seamwright-geom/src/` and `src/seamwright-render/src/canvas/`. Split the reading over several passes if needed; the skill text is written from the code, not from this plan.

**Interfaces:**
- Consumes: Tasks 1-15 and Part A.
- Produces: a finished `seamwright-codebase-pattern` skill and updated sibling skills. No code changes.

- [ ] **Step 1: Write the pattern skill** from the code, pointing to types and functions by name:
  - **Seams:** the five kinds and their parameters; `PatternGeometry::build` and issues; `ops` (descriptions, insert and read, `check_pieces`, `targets`, `target_piece`, `ensure_unlocked`, `resolve_points`, `transform_points`, placement); the command families by module; the tools; `measure`; the canvas modes, `CanvasShared` requests, snapping use and drags as gestures.
  - **Invariants:** one object per point, segment, contour and piece, each owned once; handles are offsets from their end points; every command checks touched pieces last and refuses locked targets; inside checks only at creation and role change; delete never leaves a reference dangling or an outline under three vertices; drags are one gesture and Escape cancels exactly; measurement and walking never change the document.
  - **Gotchas:** spline handles of zero mean automatic; the spline split keeps tangents but is approximate; conic bend and curvature formulas; the exit case tables need a row per new command; the y-up model against the y-down screen.
  - Measure the file; if it passes 20,000 characters, move the command reference tables into `references/commands.md` and route to it.
- [ ] **Step 2: Update the sibling skills.** geom: the users of each algorithm. render: snapping, guides in the overlay, rulers drawn by the interface. doc: fragments, `measure`. cmd: the clipboard, the pattern mod's place among built-in mods. ui: the system clipboard, the transform panel, the case tables. core: the crate map states for geom, doc, cmd, render and ui, and the pattern domain row. Confirm `skill-map.json` maps `src/seamwright-doc/src/pattern/`, `src/seamwright-cmd/src/builtin/pattern/` and `src/seamwright-ui/src/canvas/` to `seamwright-codebase-pattern`. Measure each `SKILL.md` edited.
- [ ] **Step 3: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 4: Commit.** `git add .claude/skills` then `git commit -m "Finish the pattern skill and update the codebase skills"`.

---

### Task 17: Exit check: a bodice block drawn by hand, edited, saved and reloaded

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/exit/tests.rs` (declared from `src/seamwright-cmd/src/builtin/pattern/mod.rs` as `#[cfg(test)] mod exit;` with a `mod.rs` holding only `#[cfg(test)] mod tests;` if the layout gate needs it), `src/seamwright-ui/src/canvas/tests/bodice.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/mod.rs`, `src/seamwright-ui/src/canvas/tests/mod.rs`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`, `src/seamwright-ui/src/canvas/tests/mod.rs`, `src/seamwright-ui/src/fixtures.rs`.

**Interfaces:**
- Consumes: everything above.
- Produces the milestone exit tests. The bodice is a front half block, in mm, y up: centre-front waist A (0, 0), side waist B (230, 0), underarm C (245, 220), armhole curve point D (200, 260), shoulder tip E (185, 395), neck point F (75, 420), neck curve point G (30, 395), centre-front neck H (0, 350). D and G are curve points, the rest corners. No production code changes unless a test exposes a defect (fix it in the module at fault and say which in the report).

- [ ] **Step 1: Write the headless test** (`exit/tests.rs`):

```rust
#[test]
fn a_bodice_block_round_trips_with_identical_geometry() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_polygon", &[
        ("vertices", points(&[(0.0, 0.0), (230.0, 0.0), (245.0, 220.0), (200.0, 260.0), (185.0, 395.0), (75.0, 420.0), (30.0, 395.0), (0.0, 350.0)])),
        ("kinds", choices(&["corner", "corner", "corner", "curve", "corner", "corner", "curve", "corner"])),
        ("name", Value::Text("Front bodice".into())),
    ]).unwrap();
    let piece = selected(&s)[0];
    let shoulder_tip = vertex_at(&s, piece, dvec2(185.0, 395.0));
    run(&mut s, "pattern.move", &[("objects", Value::RefList(vec![shoulder_tip])), ("delta", Value::Point(dvec2(5.0, -3.0)))]).unwrap();
    let waist = segment_between(&s, piece, dvec2(0.0, 0.0), dvec2(230.0, 0.0));
    run(&mut s, "pattern.split_segment", &[("segment", Value::Ref(Some(waist))), ("mode", Value::Choice("at_ratio".into()))]).unwrap();
    let side = segment_between(&s, piece, dvec2(230.0, 0.0), dvec2(245.0, 220.0));
    run(&mut s, "pattern.bend_segment", &[("segment", Value::Ref(Some(side))), ("t", Value::number(0.5)), ("to", Value::Point(dvec2(233.0, 110.0)))]).unwrap();
    let waist_mid = vertex_at(&s, piece, dvec2(115.0, 0.0));
    run(&mut s, "pattern.add_perpendicular_line", &[("source", Value::Ref(Some(waist_mid))), ("reference", Value::Choice("x_axis".into())), ("length", Value::mm(300.0))]).unwrap();
    run(&mut s, "pattern.smooth_corner", &[("point", Value::Ref(Some(vertex_at(&s, piece, dvec2(245.0, 220.0))))), ("length", Value::mm(8.0))]).unwrap();
    let g = geometry(&s);
    let p = g.piece(piece).unwrap();
    assert_eq!(p.name, "Front bodice");
    assert_eq!(p.internals.len(), 1);
    assert!(g.issues().iter().all(|i| i.severity != Severity::Error));
    let doc = snapshot(&s);
    let catalog = s.registry().catalog().clone();
    let loaded = native::read(&native::write(&doc, None, &catalog).unwrap(), &catalog).unwrap();
    assert_eq!(loaded.document.content(), doc.content());
    let (a, b) = (PatternGeometry::build(&doc), PatternGeometry::build(&loaded.document));
    let (pa, pb) = (a.piece(piece).unwrap(), b.piece(piece).unwrap());
    assert_eq!(pa.outline.path.length().to_bits(), pb.outline.path.length().to_bits());
    assert_eq!(pa.outline.path.flatten(0.01), pb.outline.path.flatten(0.01));
    for v in pa.outline.vertices() {
        assert_eq!(a.point(v).unwrap().to_array().map(f64::to_bits), b.point(v).unwrap().to_array().map(f64::to_bits));
    }
}
```

`vertex_at(s, piece, at) -> ObjectId` and `segment_between(s, piece, a, b) -> ObjectId` (by vertex positions within 1e-9 mm) are documented helpers. The split at ratio 0.5 puts the new waist vertex at (115, 0); after the move, the shoulder tip is at (190, 392).
- [ ] **Step 2: Write the interface test** (`canvas/tests/bodice.rs`): the same block drawn by hand.

```rust
#[test]
fn a_bodice_block_drawn_on_the_canvas_saves_and_reloads_identically() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.press("P");
    let alt = Modifiers { alt: true, ..Modifiers::default() };
    for (at, curve) in [((0.0, 0.0), false), ((230.0, 0.0), false), ((245.0, 220.0), false), ((200.0, 260.0), true), ((185.0, 395.0), false), ((75.0, 420.0), false), ((30.0, 395.0), true), ((0.0, 350.0), false)] {
        let at = dvec2(at.0, at.1);
        if curve { shell.canvas_click_with(at, alt) } else { shell.canvas_click(at) }
    }
    shell.canvas_click(dvec2(0.0, 0.0));
    let piece = selection(&shell)[0];
    shell.press("D");
    let tip = shell_vertex_near(&shell, piece, dvec2(185.0, 395.0));
    shell.canvas_drag(tip, tip + dvec2(5.0, -3.0), Modifiers { command: true, ..Modifiers::default() });
    shell.select(&[shell_segment_near(&shell, piece, dvec2(115.0, 0.0))]);
    shell.answer_command("pattern.split_segment", &[]);
    shell.press("C");
    shell.canvas_drag(dvec2(237.5, 110.0), dvec2(233.0, 110.0), Modifiers::default());
    shell.press("Shift+P");
    let no_snap = Modifiers { command: true, ..Modifiers::default() };
    for at in [(100.0, 50.0), (150.0, 50.0), (125.0, 100.0), (100.0, 50.0)] { shell.canvas_click_with(dvec2(at.0, at.1), no_snap); }
    let path = shell.root().join("bodice.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    dialogs.answer_open(Some(path));
    shell.click("File");
    shell.click("Open…");
    let docs: Vec<Document> = shell.app().session().documents().map(|(_, d)| d.editor().document().clone()).collect();
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].content(), docs[1].content());
    let (a, b) = (PatternGeometry::build(&docs[0]), PatternGeometry::build(&docs[1]));
    assert_eq!(a.pieces().len(), 1);
    assert_eq!(a.pieces()[0].internals.len(), 1);
    assert_eq!(a.pieces()[0].outline.vertices().len(), 7);
    assert_eq!(a.pieces()[0].outline.path.flatten(0.01), b.pieces()[0].outline.path.flatten(0.01));
}
```

`shell_vertex_near(&Shell, piece, at) -> DVec2` (the position of the vertex nearest `at`) and `shell_segment_near(&Shell, piece, at) -> ObjectId` are documented fixtures. The drag and the internal-shape clicks hold Mod so snapping and smart guides do not move them onto other geometry at any zoom; the last internal click lands on the shape's first vertex and closes it. The split command takes its defaults (ratio 0.5) from the palette prompt. The outline has 7 vertices: the 6 corners (the two curve clicks are curve points, not vertices) plus the split point.
- [ ] **Step 3: Run** `cargo test -p seamwright-cmd exit` and `cargo test -p seamwright-ui bodice`. Expected: PASS. A failure is a defect in earlier code: fix it there, never in the test's expectations.
- [ ] **Step 4: Run** `cargo test --all` (including every exit case of the shell harness), the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS. Report the wall time of `cargo test -p seamwright-ui exit`.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src` then `git commit -m "Prove a hand-drawn bodice block edits, saves and reloads identically"`.

---

### Task 18: Tracking documents and the push gate

**Files:**
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md` and `docs/POST_WORK_FINDINGS.md` only if this plan's work left an entry for them
- Read first: each of those files (the purpose statement under each title is canonical and stays as it is), `.claude/skills/seamwright-codebase-core/SKILL.md` (gate pitfalls).

**Interfaces:**
- Consumes: the finished milestone.
- Produces the updated tracking documents. Nothing is pushed.

- [ ] **Step 1: `docs/PLAN.md`.** Remove the Milestone 2 heading and its items (the "2D pattern core" section). Leave every other section unchanged. Headings and list items only.
- [ ] **Step 2: `docs/HISTORY.md`.** Append a section headed with today's date and "Milestone 2: 2D pattern core", listing what was built (geometry crate, pattern model, piece creation, canvas renderer and panel, internals and holes, selection and lock, transforms, point and curve editing, snapping and guides, measurement and walking, clipboard and delete, the three skills, the exit tests), the Engine and Shell additions by name, and the CI change (Linux software Vulkan). Do not edit earlier content.
- [ ] **Step 3: `docs/TODO.md`.** Add one entry per item in this plan's "Not built in this milestone" list that the owner confirmed as deferred at handoff (the dispatcher passes the confirmed list in this task's brief; with no confirmed list, stop and ask). Remove entries this milestone completed. Any `TODO:` comment added in code during the milestone has an entry.
- [ ] **Step 4: Run** `pnpm gate:commit`. Expected: PASS (`pnpm lint:doc-sync` checks the tracking rules).
- [ ] **Step 5: Commit.** `git add docs` then `git commit -m "Record the 2D pattern core in the tracking documents"`.
- [ ] **Step 6: Run** `pnpm gate:push`. Expected: PASS with a fresh receipt. If any gate fails, fix forward with a new commit and run `pnpm gate:push` again; never bypass a hook. Do not push.
- [ ] **Step 7: Clean up** this plan's scratch folders with `trash` on the `temp/` subfolders the tests created, and report every tracking document changed.

---

## Model/Effort directives

- Execution method: parallel (parallel-subagent-development).
- Loop owner: the mainline session.
- Builders: `seamwright-coder`, escalating to `seamwright-coder-opus`. Group reviews: `seamwright-spec-reviewer` and `seamwright-code-reviewer` as a pair. Final review: `sdd-final-reviewer`. No dispatch passes a model or effort.

## Stop kinds

- A crate outside the Global Constraints dependency list is needed: stops this lane.

## Buddy-check directives

- No task is flagged. A task that shows high-risk signals stops its lane and goes to the owner.
