# Sewing Two Pieces Together, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development, with the dispatching-sdd-agents skill, to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section, and the "Shared interfaces" entries the task names, because an implementer sees only its brief.

Execution method: parallel

**Goal:** A pattern maker clicks two edges to sew them, and Simulate pulls the edges together and holds them: two squares sewn at one edge hang over a cube, and two flat panels close into a tube round a cone.

**Architecture:** A seam is one object, `sewing.seam`, that names two sides of outlines. One set of functions in the pattern module measures a side; the tools, the drawing, the after-edit rule and the simulation all use it. A built-in mod `sewing` registers the kind, commands, tools and rules. In the solver a seam is a row of springs that shorten at the speed pins close with, and a group of sewn pieces has no gravity until its seams have closed.

**Tech Stack:** Rust, egui, wgpu, glam. No new dependency.

**Spec:** docs/superpowers/specs/2026-12-30-sewing-two-pieces-design.md

The trial code is `seam-trial-2.diff` and its readings `seam-trial-2.md`, git-ignored and read-only, in `.superpowers/sdd/2026-12-24-cloth-solver-on-the-graphics-card-stage-a/` of the main checkout, called "the evidence folder" below.

**Before Task 1** the calling session merges `cloth-contact` into `sewing`, because `sewing` lacks the commit "Let a pinned pair come to rest in Normal", which changes `solver/mod.rs`.

## Shared interfaces

Names and types here are fixed. A task that needs a change stops and reports it. Public items also get doc comments and usage examples.

### Document (Task 1)

```rust
// src/seamwright-doc/src/pattern/side.rs, re-exported from seamwright_doc::pattern
/// The shortest side a seam may have, millimetres.
pub const MIN_SIDE_MM: f64 = 0.01;
/// A place on a contour: a share, 0 to 1, of the length of one segment.
pub struct ContourPlace { pub segment: ObjectId, pub fraction: f64 }
/// A stretch of a contour, walked from `from` to `to`; `forward` is the order of the segments.
pub struct SeamSide { pub contour: ObjectId, pub from: ContourPlace, pub to: ContourPlace, pub forward: bool }
pub struct SidePoint { pub point: DVec2, pub direction: DVec2 } // unit direction of the walk
pub struct SideGeom<'a> { /* the contour, start length, length, direction */ }
impl<'a> SideGeom<'a> {
    /// None when the contour or a segment is missing, or the side is shorter than MIN_SIDE_MM.
    pub fn read(geometry: &'a PatternGeometry, side: &SeamSide) -> Option<SideGeom<'a>>;
    pub fn contour(&self) -> &'a ContourGeom;
    pub fn length_mm(&self) -> f64;
    pub fn at(&self, fraction: f64) -> SidePoint;
    /// The share of the side at a length along its contour; None outside the side.
    pub fn fraction_of(&self, contour_length_mm: f64) -> Option<f64>;
    /// The share of the side nearest to a point, and the distance, millimetres.
    pub fn closest(&self, at: DVec2) -> (f64, f64);
    pub fn polyline(&self, tolerance_mm: f64) -> Vec<DVec2>;
    /// The segments the side covers for more than MIN_SIDE_MM, in walking order.
    pub fn segments(&self) -> Vec<ObjectId>;
    /// Whether the two sides share more than MIN_SIDE_MM of one contour.
    pub fn overlaps(&self, other: &SideGeom<'_>) -> bool;
}
/// The place at a length along the contour. A vertex is the start of the segment after it; the
/// full length is the end of the last segment.
pub fn place_at(contour: &ContourGeom, length_mm: f64) -> ContourPlace;
/// The place nearest to a point, and the distance, millimetres.
pub fn nearest_place(contour: &ContourGeom, at: DVec2) -> (ContourPlace, f64);

// src/seamwright-doc/src/sewing/mod.rs
pub const NAMESPACE: &str = "sewing";
pub const SECTION_VERSION: u32 = 1;
pub const KIND_SEAM: &str = "sewing.seam";
pub struct SewingKinds { pub seam: KindId }           // new(), Default
pub fn kind_schemas() -> Vec<KindSchema>;
pub enum SeamEnd { From, To }
pub struct SeamView { pub sides: [SeamSide; 2], pub locked: bool, pub sewn: bool, pub pulls_n: Vec<f64> }
impl SeamView {
    pub fn read(object: &Object) -> Result<SeamView, SeamError>;
    pub fn values(&self) -> ParamValues;
    /// Both lengths, millimetres; None when a side cannot be read.
    pub fn lengths_mm(&self, geometry: &PatternGeometry) -> Option<[f64; 2]>;
}
/// The values of one side under the parameter names of side 0 or 1.
pub fn side_values(index: usize, side: &SeamSide) -> ParamValues;
```

The parameters are `contour_a, from_a, to_a` (references), `from_at_a, to_at_a` (fractions), `forward_a` (true or false), the same six with `_b`, then `locked`, `sewn` and `pulls`. Side 0 is `a`.

### Tools and slots (Task 2)

```rust
// src/seamwright-cmd/src/tool.rs
pub struct Preview {
    pub shapes: Vec<PreviewShape>,
    /// Text drawn beside a pattern point, millimetres.
    pub note: Option<(DVec2, Message)>,
    /// Why a click here would be refused. The shapes are then drawn in the warning colour.
    pub refused: Option<Message>,
}
pub struct ToolDef { /* the present fields, and: */
    /// What the tool does, in English, for its tooltip; empty for none.
    pub tip: String,
    /// Whether Escape takes back a step while the prompt accepts PickKind::Back.
    pub escape_steps_back: bool,
}
// src/seamwright-ui/src/ui_registry.rs: a slot member is a command or a tool
pub fn panel_toolbar_slot(&mut self, panel: &PanelId, members: &[(Action, Icon)]) -> Result<(), UiRegistryError>;
// src/seamwright-ui/src/strings.rs: the key tip.tool.<tool id>, else the definition's tip
pub fn tool_tip<'a>(&'a self, tool: &'a ToolDef) -> &'a str;
```

### Solver (Task 3)

```rust
// src/seamwright-sim/src/solver/ties.rs, re-exported from seamwright_sim
/// A point of cloth: a triangle of a piece and the barycentric weights in it.
pub struct TieEnd { pub piece: usize, pub corners: [u32; 3], pub weights: DVec3 }
/// `length_mm` is the length of the shorter side this tie holds.
pub struct SimTie { pub ends: [TieEnd; 2], pub length_mm: f64 }
pub struct SimSeam { pub seam: ObjectId, pub ties: Vec<SimTie>, pub sewn: bool, pub pulls_n: Vec<f64> }
/// What a run knows of a seam: whether its sewing phase is over, and the pull of each tie.
pub struct SeamRun { pub seam: ObjectId, pub sewn: bool, pub pulls_n: Vec<f64> }
// SimScene gains: pub seams: Vec<SimSeam>
// trait ClothSolver gains: fn seam_runs(&self) -> Vec<SeamRun>;   in scene order
```

### Sewing commands (Task 4)

```rust
// src/seamwright-cmd/src/builtin/sewing/mod.rs, re-exported from seamwright_cmd::builtin
pub const CMD_SEW: &str = "sewing.sew";           // internal; the twelve side parameters of the kind
pub const CMD_REVERSE_SEAM: &str = "sewing.reverse"; // listed; the selected seams
pub const CMD_MOVE_SEAM_END: &str = "sewing.move_end"; // internal; seam, side (0 or 1), end ("from" or "to"), segment, at
```

### Seams on the canvas (Task 5)

```rust
// src/seamwright-render/src/canvas/seams.rs
pub const SEAM_OFFSET_PT: f64 = 4.0;
pub struct SeamStyle<'a> { pub selected: &'a [ObjectId], /** Allowed difference, millimetres. */ pub check_mm: Option<f64> }
pub struct SeamHit { pub seam: ObjectId, pub side: usize, pub fraction: f64, pub end: Option<SeamEnd>, pub distance_mm: f64 }
pub fn seam_colour(seam: ObjectId, palette: &CanvasPalette) -> [f32; 4];
/// Where the line of a side is drawn at a share of the side, pattern millimetres.
pub fn seam_point(geometry: &PatternGeometry, side: &SideGeom<'_>, fraction: f64, view: &Viewport) -> DVec2;
pub fn seam_lines(document: &Document, geometry: &PatternGeometry, view: &Viewport, style: &SeamStyle<'_>, origin: DVec2, palette: &CanvasPalette) -> Vec<LineInstance>;
/// Ends are hit only on the seams of `selected`.
pub fn pick_seam(document: &Document, geometry: &PatternGeometry, view: &Viewport, at: DVec2, tolerance_mm: f64, selected: &[ObjectId]) -> Option<SeamHit>;
```

### Seams on cloth (Task 6)

```rust
// src/seamwright-sim/src/seams.rs, re-exported from seamwright_sim
pub struct ClothSpotOn { pub piece: ObjectId, pub corners: [u32; 3], pub weights: DVec3 }
pub struct SeamPlaces { pub seam: ObjectId, pub sides: [Vec<ClothSpotOn>; 2] }
/// One place per tie on each side, in walking order. A seam with a piece that has no cloth is left out.
pub fn seam_places(document: &Document, geometry: &PatternGeometry, cloths: &[PieceCloth]) -> Vec<SeamPlaces>;
/// The largest sample distance of each edge that is finer than its piece, millimetres.
pub fn edge_samples(document: &Document, geometry: &PatternGeometry) -> BTreeMap<ObjectId, f64>;
```

## Lanes

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| 1 The seam and its sides | doc `sewing/`, `pattern/{mod,side}.rs`, `pattern/side/`, `lib.rs` | none | none | document | on landing | yes |
| 2 What tools can show, slots for tools | cmd `tool.rs`, `registry.rs`, `fixtures.rs`, `builtin/pattern/tools.rs`; ui `slots.rs`, `button_row.rs`, `ui_registry.rs`, `panel_context.rs`, `app.rs`, `status.rs`, `strings.rs`, `fixtures.rs`, `canvas/{view,shared}.rs`, `view3d/mod.rs`; their tests | none | none | interface | phase end | no |
| 3 Ties and the sewing phase | sim `solver/`, `energy/pin.rs`, `cloth_contact/`, `cloth_solver.rs`, `worker.rs` (examples), `scene.rs` (one field), `lib.rs` | graphics card (one short test) | none | simulation | on landing | yes |
| 4 The sewing mod | cmd `builtin/mod.rs`, `builtin/sewing/{mod,commands,rule}.rs`, `builtin/pattern/clipboard.rs`; ui `strings/en.json`, `builtin_tree.rs`, `sections.rs`, `app/tests/exit_cases/` | none | 1 | document | phase end | no |
| 5 Seam lines and picking in 2D | render `canvas/{mod,seams}.rs`, `canvas/seams/` | none | 1 | interface | phase end | no |
| 6 Ties from the document | sim `seams.rs`, `mesh/`, `cloth.rs`, `scene.rs`, `lib.rs`, `control.rs` (one call) | none | 3, 4 | simulation | phase end | yes |
| 7 Sew and Free Sew | cmd `builtin/sewing/{mod,tools}.rs`; ui `icons.rs`, `canvas/mod.rs`, `builtin_tree.rs`, `strings/en.json` | none | 2, 4 | interface | phase end | no |
| 8 A run keeps its seams | sim `worker.rs`, `control.rs`, `rule.rs`, `sim_mod/` | none | 6 | simulation | phase end | no |
| 9 Seams in the 2D view | ui `canvas/`, `builtin_tree.rs`, `strings/en.json`, `control/find.rs`, `app/tests/exit_cases/`; cmd `control/{mod,json}.rs` | none | 5, 7 | interface | phase end | no |
| 10 Seams in the 3D view | render `view3d/gpu/`; ui `view3d/`, `control/find.rs`; cmd `control/{mod,json}.rs` | none | 6, 9 | interface | phase end | no |
| 11 Object list and properties | ui `object_list.rs`, `properties.rs`, `ui_registry.rs`, `canvas/mod.rs`, `strings.rs`, `strings/en.json` | none | 9 | interface | phase end | no |
| 12 Sewn with clicks, end to end | ui `app/tests/{mod,sewing_exit}.rs` | none | 8, 10, 11 | simulation | phase end | no |
| 13 Skills and tracking files | `.claude/skills/`, `docs/` | heavy-compute token for the full check run | 12 | documents | phase end | no |

At most 4 builders at once; the table needs 3. Start 1, 2 and 3 together. When 1 lands, start 4 and 5. Then 6 and 7 run together, then 8 beside 9, then 10 beside 11. `strings/en.json` passes from 4 to 7 to 9 to 11, and `find.rs` and `control/` from 9 to 10, so no two running tasks write one file. Each lane works in its own worktree on a short-lived branch and lands on `sewing`.

| Stop | Where | Kind |
|---|---|---|
| A trial scene that closed in the readings does not close, or needs more than Normal's 4 iterations | Task 3 | stops this lane; the calling session decides with the numbers |
| The closed squares do not come to rest over the cube | Task 3 | stops this lane; the calling session decides with the numbers |
| The card's pairs differ from the processor's with a seam | Task 3 | stops this lane |
| A gate flags content that can only pass by changing a check or an allowlist | any task | stops this lane |
| A shared interface above cannot be built as written | any task | stops the tasks that wait on it |

**Agents.** `seamwright-coder` builds every task. `seamwright-spec-reviewer` and `seamwright-code-reviewer` review each group as a pair. No model or effort is passed.

## Global Constraints

Every task's requirements include this section.

- **Request served.** The owner asked to sew pattern parts together. The design is docs/superpowers/specs/2026-12-30-sewing-two-pieces-design.md; read the parts your task names.
- **Scope.** No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested. If the design contradicts the code, stop that part and report it with a proposed change.
- **Skills first.** Before reading code, load `seamwright-codebase-core`, then the skill of each crate you touch: `-doc`, `-pattern` (2D pattern code in every crate), `-cmd`, `-sim`, `-render`, `-scene` (the 3D view and the object list), `-ui`.
- **Cargo** runs as `node scripts/limited-cargo.mjs cargo <args>` from the root of the worktree. A new worktree first needs `pnpm install --frozen-lockfile --ignore-scripts`, or the commit hook fails.
- **Shell.** In a Bash command do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc; a hook blocks them. Use the Grep, Read and Edit tools.
- **Tests** cover the task's own subject, one test per situation. Bodies live in sibling files (`<stem>/tests.rs`), never inline. A test that a real-time limit of 10 seconds or less can fail starts with `timed_`. See each new test fail before the code exists. Each task runs only the tests it names, then clippy for the crates it changed: `cargo clippy -p <crate> --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`. The full check runs once, at the end.
- **Every command that is not internal** needs a menu entry or a grid button, its lines in `src/seamwright-ui/strings/en.json` and a row in `src/seamwright-ui/src/app/tests/exit_cases/`.
- **Names in the interface are short.** The longer description goes in a tooltip.
- **Units.** The document holds millimetres, the solver SI units.
- **Same scene, same result.** Nothing may depend on the clock, on hash order or on the number of threads.
- **Code.** Line 1 of every `.rs` file is `// SPDX-License-Identifier: GPL-3.0-only`. Every item, private ones too, has a doc comment, and a public function has a usage example. Every physical value states its unit; every algorithm cites its source. No lint suppression and no dead code. What a doc comment may claim is governed by `.claude/doc-truthfulness-rules.md`.
- **Banned in code, comments, strings and test names:** dates, work-item names or numbers (task, stage, trial), names of plans or designs, history ("previously", "no longer"), source file names and line numbers, and proprietary software. "Phase" is allowed only for the sewing phase of a run; if the comment check flags it, use "sewing" alone.
- **Files.** No absolute local path or personal detail in a tracked file. Delete with `trash`, never with a permanent delete. Temporary files go in `temp/` and are recycled.
- **Commits.** Commit when `pnpm gate:commit` passes (the hook runs it). Never `--no-verify`. The message ends with your co-author line and holds no session link. Do not push.

## Review Focus

- **A side that runs past the start of a closed outline:** a wrong length there puts ties on the wrong stretch. Test in Task 1.
- **An outline edited after sewing:** a split or a deleted corner could lose the seam or move it. Tests in Task 4.
- **A run stopped while the edges are still joining:** the next run must go on, not jump or skip the phase. Test in Task 8.
- **A seam added while Simulate runs on a draped garment:** the drape must stay. Test in Task 8.
- **Three pieces meeting at one corner:** contact between two of them could hold the corner open. Test in Task 3.

---

### Task 1: The seam and its sides

**Serves:** design, "The document" and the side geometry of "The program".

**Files:**
- Create: `src/seamwright-doc/src/sewing/mod.rs`, `sewing/tests.rs`, `src/seamwright-doc/src/pattern/side.rs`, `pattern/side/tests.rs`
- Modify: `src/seamwright-doc/src/lib.rs`, `src/seamwright-doc/src/pattern/mod.rs`

**Reuse:** `pattern/measure.rs` has `contour_position` and the private `point_along` (make it `pub(super)`); `Path::{length_at, point_at_length, closest, flatten}`; `cloth/mod.rs` is the model of a kind module with typed views.

**Interfaces:** Consumes `PatternGeometry`, `ContourGeom`, `EdgeGeom`. Produces the "Document" entry of Shared interfaces.

- [ ] **Step 1: Write the failing tests of a side** on a closed 100 by 60 mm rectangle (segments s0 to s3) and an open inner line of two 50 mm segments:
  - `a_side_runs_over_several_segments`: s0 at 0.5 to s1 at 0.5, forward: length 80, `segments()` is [s0, s1], `at(0.625).point` is the corner between them.
  - `a_side_runs_past_the_start_of_a_closed_outline`: s3 at 0.5 to s0 at 0.2, forward: length 50; the same places backward: length 270.
  - `a_whole_edge_is_one_segment_from_0_to_1`, forward and backward: length 100, and `at(0.0)` of one is `at(1.0)` of the other.
  - `a_side_without_length_or_against_an_open_line_reads_as_none`: equal places; and on the open line `from` after `to` with `forward`.
  - `sides_that_share_a_stretch_overlap`: true for s0 whole with s0 0.5 to s1 0.5; false for s0 whole with s1 whole.
- [ ] **Step 2: Write the failing test of the kind,** `a_seam_reads_back_the_values_it_wrote`: `SeamView::read` of an object made with `SeamView::values()` equals the view, with `sewn: true` and `pulls_n: [1.5, 0.0]`. Every reference in `values()` is a `Value::Ref`, so a copied fragment gives it its new id.
- [ ] **Step 3:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-doc --lib -- side sewing`. Expected: does not compile, the items are missing.
- [ ] **Step 4: Build `side.rs`.** The length of a forward side is the length along the contour at `to` less that at `from`, plus the contour's length when that is negative and the contour is closed. A backward side is the mirror. So a side round a whole outline goes from 0 to the full length, and equal places are no side.
- [ ] **Step 5: Build `sewing/mod.rs`.** The fractions, `forward_*`, `sewn` and `pulls` have the type `ParamType::Any`, because the property panel lists every editable type and none of these is edited there; `SeamView::read` checks them. `locked` is a plain `Bool`, as on a piece. Defaults: `locked` false, `sewn` false, `pulls` an empty list. The label of the kind is "Seam".
- [ ] **Step 6:** Run the command of Step 3, then `node scripts/limited-cargo.mjs cargo test -p seamwright-doc --doc -- side sewing`. Expected: all pass.
- [ ] **Step 7: Commit** `Add seams to the document and measure their sides`.

### Task 2: What tools can show, and slots that hold tools

**Serves:** design, "What the user does": the readout, the red target with its reason, Escape, the tool slot and the tooltip.

**Files:**
- Modify: `src/seamwright-cmd/src/tool.rs`; the `Preview` and `ToolDef` literals in cmd `builtin/pattern/tools.rs`, `fixtures.rs`, `registry.rs`, `registry/tests.rs`, `tool/tests.rs` and ui `fixtures.rs`, `strings.rs`, `canvas/tests/at_pointer.rs`
- Modify: `src/seamwright-ui/src/` `slots.rs`, `button_row.rs`, `ui_registry.rs`, `panel_context.rs`, `app.rs`, `status.rs`, `strings.rs`, `canvas/view.rs`, `canvas/shared.rs`, `view3d/mod.rs`
- Test: `slots/tests.rs`, `ui_registry/tests.rs`, `app/tests/toolbar.rs`, `canvas/tests/`

**Reuse:** the hold menu slots of the 3D view (`SlotState`, `panel_toolbar_slot`, `hold_popup`); `CanvasView::notes` draws text beside a point; `Strings::message` writes lengths in the user's unit.

**Interfaces:** Produces the "Tools and slots" entry of Shared interfaces. `SlotState::ran(&mut self, action: &Action, registry: &UiRegistry)`.

- [ ] **Step 1: Write the failing tests** with a fixture tool that accepts `Back` after one click, refuses at x > 100 and gives a note:
  - `a_slot_holds_tools_and_shows_the_one_started_last`: hold the button, choose the second tool; it starts, and the button then shows its icon and starts it with a click.
  - `escape_takes_back_a_step_when_the_tool_says_so`: with `escape_steps_back`, Escape after one click leaves the tool active with no click; the next Escape ends it. Without the flag the first Escape ends it.
  - `a_refused_target_is_named_in_the_status_bar`: with the pointer at x = 150 the status bar shows the reason, and at x = 50 the tool's prompt.
  - `a_tools_tip_follows_its_name_in_the_tooltip`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -- a_slot_holds_tools escape_takes_back a_refused_target a_tools_tip`. Expected: does not compile.
- [ ] **Step 3: The contract.** Add the fields of Shared interfaces. `Preview` derives `Default`; existing literals take `..Preview::default()`. Existing tools get `tip: String::new()` and `escape_steps_back: false`.
- [ ] **Step 4: Escape.** In `dispatch_shortcuts` a plain Escape sends `ToolInput::Back` when the active tool's definition has the flag and its prompt accepts `Back`, and else cancels the tool as now. Backspace stays.
- [ ] **Step 5: Drawing.** The canvas adds `note` to `notes()`. While `refused` is set, the preview is drawn in `CanvasPalette::warning`, and `CanvasStatus` carries the message in a new field `refused: Option<Message>`, which the status bar shows in place of the prompt. The tooltip of a tool's button is the present text, then the tip on a new line when it is not empty.
- [ ] **Step 6: Slots.** Key and members of a slot become `Action`. The two slots of the 3D view wrap their commands in `Action::Command`. Starting a tool notes it, as running a command does. The registry refuses a slot member that is no registered command or tool, as it does for commands.
- [ ] **Step 7:** Run the command of Step 2, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -- slots ui_registry toolbar canvas::tests` and `... test -p seamwright-cmd --lib -- tool registry`. Expected: all pass.
- [ ] **Step 8: Commit** `Let tools explain themselves and share a slot`.

### Task 3: Ties and the sewing phase

**Serves:** design, "The simulation", except spacing, ripple and what a run stores.

**Files:**
- Create: `src/seamwright-sim/src/solver/ties.rs`, `src/seamwright-sim/src/solver/tests/seams.rs`
- Modify: `solver/mod.rs`, `solver/closing.rs` (visibility), `energy/pin.rs` (visibility), `cloth_contact/mod.rs`, `cloth_contact/search.rs`, `cloth_solver.rs`, `scene.rs` (`seams: Vec::new()`), `lib.rs`, `solver/tests/{mod,card_contact}.rs`; every `SimScene` literal in the crate, examples in `worker.rs` and `cloth_solver.rs` included

**Reuse:** the trial's `solver/ties.rs` in the evidence folder's `seam-trial-2.diff` holds this work with trial switches; take its "form B" and its `Group`, leave out the friction switch and everything only a reading used. `Reel` in `energy/pin.rs` is the spring with a rest length and a limit; `CLOSING_SPEED_M_S` and `WAITING_PULL_IN_WEIGHTS` in `closing.rs` are the law; `add_pin_blocks` adds blocks; the `links` list in `cloth_contact` leaves out linked vertices, and the card's exclusion table is built from `excluded`, so links made before the first step reach the card.

**Interfaces:** Produces the "Solver" entry of Shared interfaces, and `ClothContact::add_links(&mut self, pairs: &[(u32, u32)])`.

- [ ] **Step 1: Write the failing tests** in `solver/tests/seams.rs`, 20 mm particle distance, `SolverSettings::NORMAL`. A helper sews two edges whose vertices match in number, one tie per vertex. The scenes and their sizes are in the trial diff:
  - `a_seam_between_hanging_squares_closes_and_stays_closed`: two 300 mm squares hung 100 mm apart. After 3 s of the run every tie is shorter than 0.5 mm, `sewn` is true, and after 2 s more the ties are still shorter than 0.5 mm.
  - `sewn_squares_come_to_rest_over_the_cube`: 100 mm apart, 300 mm up. Every tie shorter than 0.5 mm, and `is_settled()` within 20 s of the run.
  - `two_flat_panels_close_into_a_tube_round_a_cone`: panels of 450 by 400 mm at z = 140 and -140 mm, sewn at both sides, over a cone of radius 250 and height 1000 mm. `sewn` is true and every tie shorter than 0.5 mm within 3 s. Check once by hand that it fails with gravity left on, and say so in the report.
  - `a_belt_too_short_for_its_post_gets_its_gravity_back`: two 300 mm panels round a post of 200 by 1000 by 200 mm. Within 3 s `sewn` is true while the widest tie is longer than 50 mm.
  - `a_seam_that_was_sewn_starts_with_gravity`: a scene with `sewn: true` and the pulls of a finished run. The free edge falls in the first step as it does with no seam, and an open tie's pull after that step is within 5 percent of the one given.
  - `three_pieces_close_at_a_shared_corner`: seams a-b and b-c end at one corner, and the corners of a and c start 30 mm apart. All three corners end within 0.5 mm.
  - In `card_contact.rs`: `the_card_finds_the_same_pairs_with_a_seam`, the two squares over the cube through the file's `Compared` wrapper.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib seams`. Expected: does not compile.
- [ ] **Step 3: The tie.** A tie is a `Reel` between its two ends, each a sum of the corners with a weight above 0. Strength in N/m is 150,000 N/m per metre times `length_mm` in metres. The limit of the pull is `WAITING_PULL_IN_WEIGHTS` times the weight of the heavier of the two pieces, times the tie's share of the seam's length. At the start the rest length is the gap less pull over strength, at least 0; with no pulls, or a list of another length, it is the gap. A tie that has once reached rest length 0 is closed and has no limit.
- [ ] **Step 4: The phase.** Pieces joined by seams, directly or through others, form a group. A group with a seam that is not `sewn` has no gravity, in `energy` and in `assemble`. The phase ends when every tie of the group is closed, or when in 0.5 s of the run no tie became 5 mm shorter; then every seam of the group is `sewn`. Friction and the iteration limit do not change. A run is not settled while a phase is on or a tie is closing; a tie that waits at its limit does not hold it up.
- [ ] **Step 5: Contact.** Link the vertices of each tie's two ends, and all vertices of the ties at one shared corner with each other. Ends share a corner when they name a common vertex. Then add the links before the first pairs are asked for.
- [ ] **Step 6: The matrix.** Add the blocks of every tie to the block pattern once and to `assemble` and `elastic_matrix` in each iteration. Seams leave `SolveRequest::cloth_pins` as it is.
- [ ] **Step 7:** Run the command of Step 2, then `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- solver::tests cloth_contact` and `... test -p seamwright-sim --doc`. Expected: all pass, and no expected value of an existing test is edited. Name the card's adapter in the report.
- [ ] **Step 8: Commit** `Close seams in the solver with gravity off`.

### Task 4: The sewing mod: commands, after-edit rule, delete and copy

**Serves:** design, "After an edit", the copy and lock lines, and "The program".

**Files:**
- Create: `src/seamwright-cmd/src/builtin/sewing/{mod,commands,rule}.rs` and `builtin/sewing/tests.rs`
- Modify: `builtin/mod.rs` (`SewingMod` after `PatternMod`; its example lists the namespaces), `builtin/pattern/clipboard.rs` and its tests
- Modify in `src/seamwright-ui/`: `strings/en.json`, `src/sections.rs`, `src/builtin_tree.rs`, `src/app/tests/exit_cases/mod.rs`; create `exit_cases/sewing.rs`

**Reuse:** `builtin/pattern/mod.rs` shows how a mod registers its section, kinds and error messages; `builtin/pattern/lock.rs` an internal command; `DeleteRule`; `Registrar::after_edit`, as `seamwright-sim/src/rule.rs` uses it; `Fragment::extract`.

**Interfaces:** Consumes the "Document" entry of Shared interfaces. Produces the "Sewing commands" entry.

- [ ] **Step 1: Write the failing tests** in `sewing/tests.rs` on two rectangles sewn at one whole edge:
  - `sewing_makes_one_seam_and_undo_removes_it`, and the sewn document reads back equal after save and load.
  - `a_split_of_a_sewn_edge_leaves_the_seam_where_it_was`: a point added at 0.3 of the edge; both side lengths and `at(0.0)`, `at(1.0)` of each side are unchanged.
  - `a_deleted_corner_moves_an_end_to_the_nearest_place`: the old end is nearest to the new end's place among all places on the new outline.
  - `a_lengthened_edge_stays_sewn_whole`: ids and fractions unchanged, the length is the new one.
  - `removing_a_piece_removes_its_seam_in_the_same_step`: one undo brings both back.
  - `reverse_swaps_which_ends_meet`: side 1 runs the other way over the same stretch, side 0 is unchanged, and `sewn` and `pulls` are cleared.
  - `a_locked_seam_refuses_reverse_move_and_delete`, with the document unchanged.
  - `a_copy_of_both_pieces_copies_the_seam`: plain and mirrored paste give a seam between the two new pieces with matching ends and no record; the selection holds the pieces only. `a_copy_of_one_piece_copies_no_seam`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-cmd --lib sewing`. Expected: does not compile.
- [ ] **Step 3: Commands.** `sewing.sew` inserts a seam and selects it. It refuses with a message: `sewing.no_length` (a side reads as none), `sewing.overlap` (the sides overlap). `sewing.reverse` acts on the selected seams, in one step, and is enabled when an unlocked seam is selected; it swaps `from` and `to` of side 1 and turns `forward` over. `sewing.move_end` sets one end on the side's own contour, refuses a side with no length and an overlap, and supports a gesture as the handle command does. All three refuse a locked seam with `sewing.locked`; a locked piece does not matter. Reverse and move clear `sewn` and `pulls`. The delete rule removes unlocked seams.
- [ ] **Step 4: The rule.** After an edit that touched a pattern object, for each seam: a missing contour removes it. When the contour's list of segment ids differs from the list before the edit, each end becomes `nearest_place` of the world of its old point, read from the geometry before; a side that covered a whole closed outline goes from the new outline's start to its end. A side that then reads as none removes the seam. The rule leaves `sewn` alone and writes nothing when nothing changed. It treats locked seams as it does others.
- [ ] **Step 5: Copy and paste.** `run_copy` adds, as roots after the pieces, the seams whose two contours belong to copied pieces. `run_paste` accepts them, does not move them, clears their record and leaves them out of the new selection.
- [ ] **Step 6: Interface lines.** "Reverse Seam" in a new menu section `TOOLS_SEW` after `TOOLS_MODIFY`; the strings of the kind, its parameters, the commands and the messages; the exit row, whose set-up sews two rectangles.
- [ ] **Step 7:** Run the command of Step 2, then `... test -p seamwright-cmd --lib -- clipboard builtin` and `... test -p seamwright-ui --lib -- exit menu strings`. Expected: all pass.
- [ ] **Step 8: Commit** `Sew two edges with a command and keep seams through edits`.

### Task 5: Seam lines and picking on the 2D canvas

**Serves:** design, the coloured lines with a notch, Check Seams' colour, and picking.

**Files:**
- Create: `src/seamwright-render/src/canvas/seams.rs`, `canvas/seams/tests.rs`
- Modify: `src/seamwright-render/src/canvas/mod.rs`

**Reuse:** `guide_lines` in `canvas/scene.rs` is the model of a line layer that depends on the zoom; `flatten_tolerance`; the hue to colour conversion of `random_fill` in `canvas/style.rs`.

**Interfaces:** Consumes the "Document" entry of Shared interfaces. Produces the "Seams on the canvas" entry. `PickTarget` does not change: a seam is picked by its own function.

- [ ] **Step 1: Write the failing tests** on two rectangles with a seam:
  - `a_seam_line_runs_inside_its_edge_with_a_notch_at_the_start`: each side's line is 4 points from its edge at two zooms, inside the piece, and one more line crosses it at `at(0.0)`.
  - `a_seam_whose_sides_differ_too_much_takes_the_warning_colour`: sides of 100 and 104 mm, with `check_mm` 3 the warning colour, with 5 and with `None` the seam's own.
  - `a_click_on_the_line_hits_the_seam_and_an_end_only_when_selected`.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-render --lib seams`. Expected: does not compile.
- [ ] **Step 3: Build.** Line width 2 points, 3 for a selected seam. The notch is 8 points long, across the line. A selected seam also shows a 6 point square at each end. Inside is the cloth's side of an outline or hole, from the signed area of the contour; an inner line takes its left. The hue is the seam id times 137.508 degrees, so seams made one after another differ; lightness and chroma are fixed per palette so that the line stands out from the fills. `pick_seam` measures to the drawn line and returns the nearest seam within the tolerance; an end within the tolerance wins over the line, and the lower id wins a tie.
- [ ] **Step 4:** Run the command of Step 2. Expected: all pass.
- [ ] **Step 5: Commit** `Draw and pick seams on the canvas`.

### Task 6: Ties from the document

**Serves:** design, "Spacing", "Exactly flat pieces" and the first line of "The program" on side geometry.

**Files:**
- Create: `src/seamwright-sim/src/seams.rs`, `seams/tests.rs`
- Modify: `mesh/mod.rs` (`sample_contour` and one new function), `cloth.rs` (`FlatMeshes::mesh`, `piece_cloths`), `scene.rs`, `lib.rs`, and the call of `sim_scene` in `control.rs`; their tests

**Reuse:** `place.rs` `locate` gives the triangle and weights of a pattern point; `FlatMeshes` caches by rings and distance; `sim_scene`.

**Interfaces:** Consumes the "Document" and "Solver" entries of Shared interfaces. Produces the "Seams on cloth" entry. `sampled_rings(piece: &PieceGeom, particle_mm: f64, finer: &BTreeMap<ObjectId, f64>) -> PieceRings` in `mesh/mod.rs`; `piece_rings(piece, particle_mm)` keeps its signature and calls it with an empty map; `FlatMeshes::mesh` takes the map as a third parameter. `piece_cloths` and `sim_scene` keep their callers' view: `piece_cloths` works out `edge_samples` itself, and `sim_scene(document, geometry, cloths)` gains the geometry.

- [ ] **Step 1: Write the failing tests:**
  - `equal_sides_get_a_tie_at_each_vertex`: two 300 mm edges at 20 mm: 16 ties, the first and last `length_mm` 10, the others 20.
  - `a_longer_side_is_sampled_so_that_two_vertices_lie_between_ties`: 450 mm to 300 mm at 20 mm: 16 ties, 46 vertices on the long edge, and every other edge of that piece as without the seam.
  - `a_seam_does_not_change_the_mesh_of_a_stored_drape`: a piece with a stored cloth keeps it, and its ties lie on its outline within 0.01 mm.
  - `a_flat_piece_ripples_only_when_its_sewing_starts`: at most 1 mm out of the plane, more than 0.1 mm somewhere, equal in two calls; none with `sewn: true`, none for a piece with no seam, and two layers 3 mm apart in parallel planes keep 3 mm at each matching point.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib seams::`. Expected: does not compile.
- [ ] **Step 3: Spacing.** Sides are nearly equal when they differ by at most 2 percent of the shorter. The leading side is then the one with more mesh vertices, side 0 in a tie; else it is the shorter side. Ties sit at both ends of the seam and at each mesh vertex of the leading side more than 0.01 mm from an end, at equal fractions on the other side. `length_mm` is half the way to each neighbour, on the shorter side. `edge_samples` gives an edge of the longer side the longer length over three times the number of segments that the shorter side has at its own piece's particle distance, only where that is finer than the edge's own piece. An edge in several seams takes the smallest. It reads particle distances only, so the order of seams does not matter.
- [ ] **Step 4: Comparing shapes.** `control.rs` and `rule.rs` go on comparing `piece_rings`, which knows nothing of seams, so a seam never looks like a changed outline and never clears a drape. The doc comment of `piece_rings` says so.
- [ ] **Step 5: Ripple.** For each piece in a group with a seam that is not `sewn`, whose start positions all lie within 0.001 mm of one plane, add 1 mm times sin(u / 50 mm) times cos(v / 70 mm) along the plane's normal. The normal points to the positive side of its largest component. u and v are the world position along two axes that depend only on that normal.
- [ ] **Step 6:** Run the command of Step 2, then `... test -p seamwright-sim --lib -- mesh cloth scene rule control`. Expected: all pass.
- [ ] **Step 7: Commit** `Lay the ties of each seam along its cloth`.

### Task 7: The tools Sew and Free Sew

**Serves:** design, "What the user does", the first two items.

**Files:**
- Create: `src/seamwright-cmd/src/builtin/sewing/tools.rs`, `builtin/sewing/tools/tests.rs`
- Modify: `builtin/sewing/mod.rs`; ui `src/icons.rs`, `src/canvas/mod.rs` (the slot), `src/builtin_tree.rs`, `strings/en.json`

**Reuse:** `PolygonTool` in `builtin/pattern/tools.rs`: a typed length, `Back`, `is_click`, prompts; the slot of Task 2.

**Interfaces:** Consumes `Preview`, `ToolDef` and `panel_toolbar_slot` from "Tools and slots", `CMD_SEW`, and the "Document" entry of Shared interfaces. Produces `TOOL_SEW: &str = "sewing.sew_tool"` and `TOOL_FREE_SEW: &str = "sewing.free_sew_tool"`.

- [ ] **Step 1: Write the failing tests,** driving each tool with `ToolInput::Pointer`:
  - `clicks_near_matching_ends_sew_without_a_twist`: two facing edges clicked near their upper ends: both sides start at the upper end. A click near the lower end of the second starts it there.
  - `the_first_edge_again_is_refused`: `preview.refused` is set over the first edge, a click there is `ToolError::Rejected`, and the tool keeps its first click.
  - `back_takes_back_one_click`, for both tools.
  - `four_clicks_sew_two_stretches`, on a locked piece and an unlocked one.
  - `the_fourth_click_snaps_to_the_first_length`: within the tolerance of the equal length the sides are equal; farther away the click counts as it is.
  - `a_typed_length_needs_only_a_direction`: 40 mm typed after the third click.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-cmd --lib sewing::tools`. Expected: does not compile.
- [ ] **Step 3: Sew.** Each click takes the edge nearest to the pointer within `PointerInput::tolerance`, on any contour, locked or not. The side is the whole segment and starts at the end nearer to the click. Refusals, as messages: `sewing.no_edge` (a click with no edge near; the preview then shows nothing red), `sewing.same_edge`, `sewing.overlap`. The second click finishes with the parameters of `CMD_SEW`.
- [ ] **Step 4: Free Sew.** Clicks 1 and 3 take the nearest place on any contour within the tolerance; clicks 2 and 4 the nearest place on the same contour at any distance. On a closed contour the side runs the shorter way, forward on a tie. A typed `length` (label "Length") sets the length of the side being drawn, and the next click gives only its direction. Without one, click 4 takes the first side's length when that place is within the tolerance of the pointer. A length past the end of an open line, or over half of a closed outline, is refused with `sewing.too_long`. `sewing.no_length` and `sewing.overlap` are refused too.
- [ ] **Step 5: The preview** lights the edge or stretch under the pointer and the side already chosen, with an arrow at the middle of each in its direction, 3 tolerances long. On the first side of Free Sew the note gives its length. Over the second side the note gives both lengths and the difference: `{a} / {b}, difference {d}`.
- [ ] **Step 6: Register.** Labels "Sew" and "Free Sew", no shortcut, `escape_steps_back: true`. Tips: "Click an edge, then the edge it is sewn to. Click near the ends that meet." and "Click the start and end of a stretch, then the start and end of the stretch it is sewn to." The slot goes in the canvas grid after Round Corner with the icons link (U+F0C1) and arrows-left-right-to-line (U+E4BA); the icon test shows whether the bundled font has them. Both tools go in the menu section `TOOLS_SEW` before Reverse Seam.
- [ ] **Step 7:** Run the command of Step 2, then `... test -p seamwright-ui --lib -- icons menu strings toolbar exit`. Expected: all pass.
- [ ] **Step 8: Commit** `Sew edges and stretches with two tools`.

### Task 8: A run keeps its seams

**Serves:** design, the record of a seam, "A finished run reloads calm" and "An edit to a seam does not clear a drape".

**Files:**
- Modify: `src/seamwright-sim/src/` `worker.rs`, `control.rs`, `rule.rs`, `sim_mod/mod.rs` and their tests

**Reuse:** the path of a pin's pull: `Snapshot::pin_pulls_n`, `Write::Pull`, `writes_for`, `apply`; `reset` and `keep_cloth_in_step` clear pulls and cloth today.

**Interfaces:** Consumes `SeamRun` and `ClothSolver::seam_runs` from "Solver", `SeamView` from "Document". Produces `Snapshot::seams: Vec<SeamRun>` and `Write::Seam`.

- [ ] **Step 1: Write the failing tests:**
  - `a_run_stores_its_seams_with_the_cloth_in_one_undo_step`: after the run `sewn` is true with one pull per tie; one undo clears both cloth and record.
  - `a_run_stopped_while_sewing_goes_on_where_it_was`: stopped after 0.1 s: `sewn` is false, the pulls are stored, and the scene of the next run has them.
  - `a_seam_added_during_a_run_keeps_the_drape`: the restarted run starts from the draped positions, within 0.01 mm.
  - `reset_and_a_changed_outline_clear_the_record`: Reset Cloth on one sewn piece; and an outline edit that drops its cloth.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --lib -- a_run_stores a_run_stopped a_seam_added reset_and`. Expected: does not compile.
- [ ] **Step 3: Build.** `snapshot_of` copies `seam_runs()`. `writes_for` gives a `Write::Seam` for each seam whose flag or pulls differ from the document. `reset`, and `keep_cloth_in_step` in both places where it removes a piece's cloth, set `sewn` false and `pulls` empty on each seam with a side on that piece, and write nothing where they are already so. The module comment of `control.rs` says what a run writes: add the seams.
- [ ] **Step 4:** Run the command of Step 2, then `... test -p seamwright-sim --lib -- worker control rule sim_mod`. Expected: all pass.
- [ ] **Step 5: Commit** `Store with a drape how far its seams are sewn`.

### Task 9: Seams in the 2D view

**Serves:** design: selecting, dragging an end, Show Seams, Check Seams, and Find point in the 2D view.

**Files:**
- Modify: `src/seamwright-ui/src/canvas/{view,select,drag,settings,shared,mod}.rs` and `canvas/tests/`, `builtin_tree.rs`, `control/find.rs`, `app/tests/exit_cases/{view,canvas}.rs`, `strings/en.json`; `src/seamwright-cmd/src/control/{mod,json}.rs`

**Reuse:** `guide_lines` is spliced into the overlay in `CanvasView::layers`; `handle_step` in `canvas/drag.rs` runs a command per frame in one gesture; `SIMPLE_COMMANDS` and `set_grid_spacing` are the models of a toggle and of a length setting.

**Interfaces:** Consumes the "Seams on the canvas" entry of Shared interfaces and `CMD_MOVE_SEAM_END`. Produces `CanvasSettings::{show_seams: bool, check_seams: bool, seam_difference_mm: f64}`, defaults true, false and 3.0; `CanvasSettings::seam_check_mm(&self) -> Option<f64>`; commands `canvas.toggle_seams` "Show Seams", `canvas.toggle_check_seams` "Check Seams", `canvas.set_seam_difference` "Seam Difference…" (0.1 to 1000 mm); `FindPlace::Seam { seam: ObjectId, side: usize, at: f64 }`, in JSON the target `"seam"`.

- [ ] **Step 1: Write the failing tests:**
  - `a_click_on_a_seam_selects_it_and_delete_removes_it`.
  - `a_click_nearer_to_the_edge_selects_the_piece`: with the seam line and the edge both within the tolerance.
  - `a_dragged_end_moves_along_the_outline_in_one_undo_step`, and a drag past the other end stops before it.
  - `hidden_seams_are_neither_drawn_nor_clicked`.
  - `find_point_gives_a_place_on_a_seam`: a click at the point found for `at` 0.5 selects the seam; 0 and 1 are the ends.
  - The three rows in the exit cases, and the settings read back from their file.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -- seam`. Expected: the new tests fail.
- [ ] **Step 3: Draw** `seam_lines` with the overlay, whose key gains the three settings. A box never selects a seam.
- [ ] **Step 4: Pick.** In the piece and point modes a point or handle within the tolerance wins, then the nearer of the seam's drawn line and the outline's edge, then the piece's inside. A hovered seam is lit as a selected one. The context menu of a seam offers Reverse Seam and Delete.
- [ ] **Step 5: Drag an end** with `sewing.move_end` at `nearest_place` of the pointer on the side's contour, one gesture. The view sends no move that changes the side's length by more than half of the contour in one frame, so an end does not jump past the other.
- [ ] **Step 6: Settings and menu.** Show Seams and Check Seams go in `SHOW_LAYERS`, Seam Difference… in `SHOW_SETTINGS`.
- [ ] **Step 7:** Run the command of Step 2, then `... test -p seamwright-ui --lib -- canvas exit menu control` and `... test -p seamwright-cmd --lib control`. Expected: all pass.
- [ ] **Step 8: Commit** `Select, drag and check seams in the 2D view`.

### Task 10: Seams in the 3D view

**Serves:** design: lines on the cloth, selecting there, and Find point in the 3D view.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gpu/{mod,buffers}.rs` and tests; `src/seamwright-ui/src/view3d/{cloth,view}.rs` and `view3d/tests/cloth.rs`; `src/seamwright-ui/src/control/find.rs`; `src/seamwright-cmd/src/control/{mod,json}.rs`

**Reuse:** `ClothLayer::build` gives the pin lines as `SceneLine`; `cloth_point` in sim `place.rs` places a spot on drawn cloth; `pick_nearest`.

**Interfaces:** Consumes `seam_places` from "Seams on cloth", `seam_colour` from "Seams on the canvas", and `CanvasSettings::{show_seams, seam_check_mm}`. Produces `SceneLine { from: DVec3, to: DVec3, colour: [f32; 4] }`; `FindPlace::ClothSeam { seam: ObjectId, side: usize, at: f64 }`, in JSON the target `"cloth_seam"`.

- [ ] **Step 1: Write the failing tests:**
  - `a_seam_is_drawn_along_both_sides_on_the_cloth`: with a stored drape every line end lies within 1 mm of the draped edge, in the seam's colour; none with Show Seams off; the warning colour when Check Seams flags it.
  - `a_click_on_a_seam_in_3d_selects_it`, at the point that `FindPlace::ClothSeam` gives; a seam behind other cloth is not hit.
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -- view3d::tests::cloth`. Expected: the new tests fail.
- [ ] **Step 3: Draw.** Give each `SceneLine` its colour; pin lines keep `PIN_COLOUR`, and a selected seam takes the selection colour. Lift the seam line 0.5 mm off the cloth on both faces, so that the depth test does not hide it: one line along each face.
- [ ] **Step 4: Pick.** A seam is hit when its line passes within 6 points of the pointer on screen and is no more than 5 mm behind the nearest cloth or solid on the ray. A pin wins over a seam, and a seam over the cloth.
- [ ] **Step 5:** Run the command of Step 2, then `... test -p seamwright-ui --lib -- view3d control` and `... test -p seamwright-render --lib view3d`. Expected: all pass.
- [ ] **Step 6: Commit** `Show seams on the cloth in the 3D view`.

### Task 11: Seams in the object list and the properties

**Serves:** design: "selected ... in the object list" and "Its properties are both lengths and their difference (read only) and Reverse".

**Files:**
- Modify: `src/seamwright-ui/src/` `object_list.rs`, `properties.rs`, `ui_registry.rs`, `canvas/mod.rs` (registers the seam's details), `strings.rs`, their tests; `strings/en.json`; callers of `list_rows` in `canvas/view.rs`

**Reuse:** `list_rows` and `Text::ObjectsNumbered`; `PanelContext::command_menu_item` and `invoke`; `Strings::message` for lengths in the user's unit.

**Interfaces:** Consumes `SeamView::lengths_mm` and `CMD_REVERSE_SEAM`. Produces:

```rust
/// What the properties show for one object of a kind beside its editable values.
pub struct KindDetails {
    /// Lines of text about the object.
    pub lines: fn(&Document, ObjectId) -> Vec<Message>,
    /// Commands on the selected object, as buttons.
    pub commands: Vec<CommandId>,
}
impl UiRegistrar<'_> { pub fn kind_details(&mut self, kind: &KindId, details: KindDetails) -> Result<(), UiRegistryError>; }
// object_list.rs
pub(crate) struct ListRows { pub(crate) pieces: Vec<ListRow>, pub(crate) primitives: Vec<ListRow>, pub(crate) seams: Vec<ListRow> }
```

- [ ] **Step 1: Write the failing tests:** `a_seam_has_a_row_in_the_object_list_that_selects_it` ("Seam 1" under "Seams"; no heading while there is no seam); `the_properties_of_a_seam_show_both_lengths_and_reverse_it` (100 and 104 mm: three lines, "Length A", "Length B" and "Difference", in the user's unit; a click on Reverse swaps the side; the Locked box is there and greys the button).
- [ ] **Step 2:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib -- a_seam_has the_properties_of_a_seam`. Expected: the new tests fail.
- [ ] **Step 3: Build.** Details are drawn above the parameter rows when exactly one object is selected. The registry refuses a second entry for a kind and a command that is not registered. A button is disabled while its command is, so `sewing.reverse` is disabled for a locked seam. The button reads "Reverse"; the menu keeps "Reverse Seam".
- [ ] **Step 4:** Run the command of Step 2, then `... test -p seamwright-ui --lib -- object_list properties ui_registry strings`. Expected: all pass.
- [ ] **Step 5: Commit** `List seams and show their lengths`.

### Task 12: Two squares sewn with clicks, end to end

**Serves:** design, "End to end"; the roadmap's exit "two squares sewn at one edge hang over a cube".

**Files:**
- Create: `src/seamwright-ui/src/app/tests/sewing_exit.rs`; modify `app/tests/mod.rs`

**Reuse:** `app/tests/drape_exit.rs` is the model: a shell without a window, driven through the control layer.

- [ ] **Step 1: Write the test** `two_squares_sewn_with_clicks_hang_over_a_cube`. Set-up by commands: two 300 mm squares, level, 100 mm apart, 300 mm above the ground, with the middle of the gap over the middle of a 200 mm cube. The steps under test are clicks: the Sew button of the 2D grid, one edge, the facing edge near its matching end, both found with Find point; then the hotkey of Simulate. Wait for `Snapshot::settled` with the bound of `drape_exit.rs`, 120 s, then stop Simulate with its hotkey.

```rust
let seam = the_only_seam(&shell); // SeamView of the one sewing.seam object
assert!(seam.sewn);
assert!(widest_gap_mm(&shell) < 0.5);          // over seam_places on the stored cloths
assert!(seam_middle_height_mm(&shell) > 195.0); // the seam lies on the cube's top, 200 mm up
assert!(lowest_mm(&shell, 0) < 100.0 && lowest_mm(&shell, 1) < 100.0); // each square hangs on its side
```

  Then click the seam in the 3D view at its Find point, press Delete, and assert that no seam is left and that both cloths are unchanged.
- [ ] **Step 2: See it fail** once with the click on the second edge left out, so that the test shows it depends on the clicks. Put the click back.
- [ ] **Step 3:** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --lib sewing_exit`. Expected: passes.
- [ ] **Step 4: Look at it.** Run the program, sew two squares over a cube by hand through the control layer, and save a picture of both views to `debug/dumps/` for the calling session. Name the files in the report.
- [ ] **Step 5: Commit** `Test sewing from the clicks to the drape`.

### Task 13: Skills and tracking files

**Serves:** the project's rule that skills and tracking files are current when a plan ends.

**Files:**
- Create: `.claude/skills/seamwright-codebase-sewing/SKILL.md`
- Modify: `.claude/skills/seamwright-codebase-core/{SKILL.md,skill-map.json}`; reference files of `-sim` and `-ui`; `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/POST_WORK_FINDINGS.md`; `docs/design/ARCHITECTURE.md` only where a statement in it is now untrue

- [ ] **Step 1: The sewing skill,** by the procedure in the core skill: the seam kind and side geometry, the mod, the after-edit rule and its order before the cloth rule, ties and the sewing phase, the record and who clears it, finer edges, drawing and picking in both views, and where the tests are. It maps to doc `sewing/` and `pattern/side.rs`, cmd `builtin/sewing/`, render `canvas/seams.rs`, sim `seams.rs` and `solver/ties.rs`. The cmd, pattern, ui and scene skills are within 900 characters of the 20,000 limit, so new text about them goes in this skill or in a reference file. Measure every changed `SKILL.md`: under 20,000 characters.
- [ ] **Step 2: Other skills.** Correct each statement that is now untrue: slots hold commands only, `SceneLine` has one colour, a run writes positions and pulls only, Escape ends every tool.
- [ ] **Step 3: Tracking files.** `PLAN.md`: remove 3.5; in 3.6 keep only that the tube follows a 2D edit; correct "Order of work". `HISTORY.md`: one dated section. `TODO.md`, `OPEN_BUGS.md` and `POST_WORK_FINDINGS.md`: what the task reports left open, and nothing else.
- [ ] **Step 4:** Run `pnpm gate:push` with the heavy-compute token held. Expected: every gate passes. A failure in code goes back to the calling session with its first error.
- [ ] **Step 5: Commit** `Bring the skills and tracking files up to date with sewing`.
