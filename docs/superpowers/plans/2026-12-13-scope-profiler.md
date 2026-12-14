# Scope Profiler Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Named, nested, grouped scope timers that are always in the source, compile to nothing in a shipping build, and in a profiling build write a per-frame text profile (processor and GPU time) that a small page outside the program draws as a timeline.

**Architecture:** A new dependency-free crate, `seamwright-prof`, holds the macros, the per-thread span recorder, the frame marks and the file writer behind one Cargo feature, `profile`. The other crates call its macros; the render crate adds GPU timestamp queries and the interface crate requests the device features, both behind a forwarding feature. A page under `tools/profile-viewer/` parses the file.

**Tech Stack:** Rust (std only in the recorder), wgpu 30 timestamp queries, eframe/egui-wgpu 0.37 paint callbacks, plain browser JavaScript on a canvas, vitest for the parser.

**Spec:** `docs/superpowers/specs/2026-12-13-scope-profiler-design.md`

## Global Constraints

- Every cargo build, test, clippy and doc command runs as `node scripts/limited-cargo.mjs cargo <args>`.
- The recorder crate depends on the standard library only. No new outside dependency anywhere.
- Nothing is shown inside the program: no panel, overlay, menu entry, command or control-layer tool.
- With the `profile` feature off, the macros type-check their arguments and leave no code, no data and no names in the binary.
- Source files, comments, strings and identifiers never name proprietary software, dates, work items or repository documents.
- Line 1 of every authored source file is the SPDX licence line in the form its file type takes.
- Every Rust item has a doc comment; every documented function has a usage example; test bodies live in sibling `tests.rs` files; no lint suppression of any kind.
- Scope and group names are fixed text, lower case, with no white space (`[a-z0-9_.]+`).
- Times are stored in nanoseconds and printed in milliseconds with three decimals. A frame's start is printed with six, which is exact.
- Group selection: environment variable `SEAMWRIGHT_PROFILE` (comma-separated; unset or `all` records every group). Output path: `SEAMWRIGHT_PROFILE_OUT`; unset, `debug/dumps/profile.txt` under the current directory.
- Commit trailers carry no session link. Commit each task when `pnpm gate:commit` passes.

## Model/Effort directives

- Plan written mainline by the session that ran the design (the owner asked for autonomous execution; that session holds the design conversation and the code reading).
- Execution method: native (`mainline-plan-execution`). The tasks share one small interface (the recorder's macros and the file format) and build on each other; the viewer (Task 7) reads only the file format and may be dispatched to `seamwright-coder` beside the main line.
- Reviews: the project's spec and code reviewer pair on the finished branch, then `sdd-final-reviewer` once.

## Buddy-check directives

- Plan buddy check: not offered. The owner asked for the design and the plan to be executed autonomously, so no question was put.
- Flagged tasks: none.
- Unflagged tasks showing risk signals: single-review (the branch review named above). Signals present at plan time: thread synchronisation in the recorder (Task 1) and a new file format (Task 2). Both are covered by tests named in those tasks.

## Review Focus

1. A scope is still open when the session ends (the cloth worker mid-step, or a panic unwinding): the file is still written, the open scope is left out, nothing deadlocks. Test in Task 1.
2. A thread ends before the session does: its spans are kept. Test in Task 1.
3. The output path cannot be written: the failure is logged through `tracing`, the program exits as it would have, nothing panics. Test in Task 4.
4. A run with no frame marks at all (a headless test): the file is valid, says `frames 0`, and the summary still lists every span. Test in Task 2.
5. A file the viewer cannot read (unknown format number, cut off mid-line, not a profile): the page says what is wrong and stays usable. Test in Task 7.

## File map

| Path | Holds |
|---|---|
| `src/seamwright-prof/Cargo.toml` | the crate, feature `profile` |
| `src/seamwright-prof/src/lib.rs` | crate docs, the three macros, re-exports of the on or off module |
| `src/seamwright-prof/src/off.rs` | the zero-size stand-ins used with the feature off |
| `src/seamwright-prof/src/on/mod.rs` | groups, sites, scope guard, thread buffers, session, frame marks, track spans |
| `src/seamwright-prof/src/on/aggregate.rs` | per-frame folding of spans into the tree, the frame rows and the slowest list; the span budget |
| `src/seamwright-prof/src/on/write.rs` | the text file |
| `src/seamwright-prof/src/{off,on,on/aggregate,on/write}/tests.rs` | tests |
| `src/seamwright-render/src/gpu_timer.rs` (+ `gpu_timer/tests.rs`) | timestamp queries, read-back, reporting GPU spans (feature `profile`) |
| `tools/profile-viewer/index.html`, `viewer.css`, `parse.js`, `layout.js`, `viewer.js` | the viewer |
| `tools/profile-viewer/parse.test.mjs`, `layout.test.mjs` | its tests |
| `scripts/check-profile-compiled-out.mjs` (+ test) | the shipping-binary check |
| `.claude/skills/seamwright-codebase-prof/SKILL.md` | the crate's skill |

## The file format (version 1)

Both the writer (Task 2) and the viewer (Task 7) follow this. Fields on a line are separated by one or more spaces; names contain none.

```
# seamwright profile 1
# build release; groups all; scope cost 31 ns; gpu timing yes
# frames 5400; frames without spans 0; groups not seen none
# sections: summary 6; slowest 31; frames 150; names 5560; threads 5600; spans 5606

# summary (ms): scope group calls total self mean min max worst-frame
frame - 5400 61020.000 1210.000 11.300 6.900 21.400 212
  interface ui 5400 14900.000 3100.000 2.759 1.900 6.200 3051
    ...
  render render 21600 10800.000 900.000 0.500 0.100 4.100 212
  [gpu] - 10800 25900.000 0 2.398 0.900 6.000 212
    view3d.paint gpu ...
  [sim] - 5120 42496.000 0 8.300 7.100 14.100 212
    physics sim ...
  [not-covered] - 5400 1210.000 1210.000 0.224 0.010 2.000 77

# slowest frames (10): scope calls ms
frame 212 21.400
  interface 1 3.100
  ...

# frames (ms): frame start work wait, then the columns
# columns: interface interface/panels render [gpu] [gpu]/view3d.paint [sim] [sim]/physics ...
0 0.000 8.300 0.400 2.700 1.900 2.000 0 0 8.300 8.300

# names: id group name
0 ui interface

# threads: id name
0 main
1 seamwright-sim
2 gpu

# spans: thread name depth start-delta-ns length-ns [sender]
0 0 0 0 8312000
```

- Header line 2: `build` is `debug` or `release`; `gpu timing` is `yes`, `no` (never asked for) or `unavailable` (the card lacks the features).
- `sections` gives the 1-based line number of each section's `#` line.
- Summary: indentation is two spaces per level. Line `frame` is the root (calls = frame count, total = summed work, self = not covered). Main-thread scopes hang directly under it. Each other track is a bracketed line whose total is the sum of its top-level spans. `worst-frame` is the frame holding the longest single call, or `-`. Spans outside every frame are listed after the root under a root line `none`.
- Frames: `start` is milliseconds from the run's start; a zero value is printed as `0`. The columns line names every summary-tree scope by its path, parts joined with `/`, in tree order.
- Spans: grouped by thread, sorted by start; `start-delta-ns` is the difference from the previous span line of the same thread (the first is from the run's start). `sender` is absent in this version's output and reserved for a span id on another thread.
- Frames whose spans were dropped by the budget keep their line in the frames table and have no span lines.

---

### Task 1: The recorder crate

**Files:**
- Create: `src/seamwright-prof/Cargo.toml`, `src/seamwright-prof/src/lib.rs`, `src/seamwright-prof/src/off.rs`, `src/seamwright-prof/src/off/tests.rs`, `src/seamwright-prof/src/on/mod.rs`, `src/seamwright-prof/src/on/tests.rs`
- Modify: `Cargo.toml` (workspace member), `scripts/check-crate-deps.mjs` (`ALLOWED_WORKSPACE_DEPS`: new key `"seamwright-prof": []`, and `"seamwright-prof"` added to every other crate's list) and its test

**Interfaces:**
- Produces (same names with the feature on and off):
  - `seamwright_prof::group!(vis IDENT, "name")` declares `static IDENT: Group`.
  - `seamwright_prof::scope!(GROUP, "name")` binds a guard that lives to the end of the enclosing block.
  - `seamwright_prof::frame!()` calls `mark_frame()`.
  - `pub const ENABLED: bool`
  - `pub struct Group` with `pub const fn new(name: &'static str) -> Group`; `pub struct Site` with `pub const fn new(name: &'static str) -> Site`; `pub struct ScopeGuard` with `pub fn enter(group: &'static Group, site: &'static Site) -> ScopeGuard`.
  - `pub struct SessionConfig { pub groups: Option<Vec<String>>, pub output: Option<PathBuf>, pub span_budget: usize }` with `Default` (all groups, no file, `DEFAULT_SPAN_BUDGET`).
  - `pub fn start(config: SessionConfig) -> Session`; `impl Session { pub fn finish(self) -> Option<String> }` returns the file text with the feature on (and writes it to `output` when set), `None` with it off. Dropping a session finishes it.
  - `pub fn write_now()`: writes the running session's file without ending it (for the panic hook).
  - `pub fn mark_frame()`, `pub fn now_ns() -> u64` (nanoseconds since the process's first use; 0 with the feature off), `pub fn record_track_span(track: &'static str, group: &'static Group, site: &'static Site, depth: u16, start_ns: u64, len_ns: u64)`.
- In this task `finish` returns a minimal text: the first header line and the spans section only. Task 2 replaces the body.

- [ ] **Step 1: Crate skeleton and the off state, test first.** `off/tests.rs`: `off_state_types_have_no_size` asserts `size_of::<Group>() == 0`, `size_of::<Site>() == 0`, `size_of::<ScopeGuard>() == 0`, `size_of::<Session>() == 0`, `!needs_drop::<ScopeGuard>()`; `off_state_session_returns_nothing` runs a group, two nested scopes and a frame mark inside a started session and asserts `finish()` is `None` and `now_ns() == 0`. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-prof`: fails to compile. Implement `lib.rs` (macros, `#[cfg(feature = "profile")] mod on; #[cfg(not(feature = "profile"))] mod off;` and the re-exports) and `off.rs` (every function `#[inline(always)]` and empty). Run again: passes.
- [ ] **Step 2: The on state, tests first** (`on/tests.rs`, run with `--features profile`). Each test uses scope names of its own and a session with `output: None`:
  - `nested_scopes_record_depth_and_order`: outer scope holding two inner scopes in turn; the returned text's span lines for this thread are outer depth 0, inner depth 1 twice, each inner start at or after the outer start and inner end at or before the outer end.
  - `a_group_that_is_off_records_nothing_and_does_not_break_the_chain`: groups A (on), B (off), scopes A:a > B:b > A:c; the text holds a at depth 0 and c at depth 1 and no b.
  - `scopes_outside_a_session_record_nothing`: a scope run before `start` is absent from the text.
  - `a_second_session_waits_for_the_first`: a thread calling `start` while a session is open returns only after the first `finish` (checked with a channel and a bounded wait).
  - `spans_of_a_finished_thread_are_kept` (Review Focus 2): a spawned and joined thread's scope is in the text under its thread name.
  - `an_open_scope_is_left_out_and_finish_does_not_block` (Review Focus 1): a thread holds a scope open across `finish` (released afterwards through a channel); `finish` returns within a bounded wait and the text lacks that scope.
  - `groups_are_resolved_again_for_each_session`: group off in session one, on in session two; its scope appears only in the second text.
  - `track_spans_land_on_their_track`: `record_track_span("gpu", ...)` appears under a thread line named `gpu`.
- [ ] **Step 3: Implement `on/mod.rs`.** Decisions the tests do not fix:
  - A process-wide session generation (`AtomicU32`, 0 = none). `ScopeGuard::enter` reads it first and returns an inactive guard when it is 0, so a profiling build that is not recording pays one atomic read per scope.
  - A group caches `(generation, on/off)` in one atomic and resolves it against the session's filter on first use in each session; resolving also notes the group as seen.
  - A site caches its name id per generation the same way.
  - Each thread owns an `Arc<Mutex<ThreadBuffer>>` held in a thread-local and listed in a process-wide registry, so `finish` can read the buffers of threads that still run or have ended. A span is pushed when its guard drops. Depth is a thread-local counter of recorded scopes.
  - Each buffer also publishes the start time of its oldest open top-level scope (an atomic, `u64::MAX` when none) for Task 2's budget.
  - One session at a time: `start` takes a process-wide lock that the `Session` holds until it finishes.
  - Clock: `std::time::Instant` against a process-wide epoch.
- [ ] **Step 4: Run both configurations.** `node scripts/limited-cargo.mjs cargo test -p seamwright-prof` and `node scripts/limited-cargo.mjs cargo test -p seamwright-prof --features profile`: both pass. `node scripts/limited-cargo.mjs cargo clippy -p seamwright-prof --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items` with and without `--features profile`: clean.
- [ ] **Step 5: Dependency gate.** Update `ALLOWED_WORKSPACE_DEPS` and the checker's test expectations; `pnpm lint:crate-deps` and `pnpm run test:scripts` pass.
- [ ] **Step 6: Commit** ("Add the scope recorder crate with groups, nested scopes and frame marks").

### Task 2: Folding spans into frames, and the file

**Files:**
- Create: `src/seamwright-prof/src/on/aggregate.rs`, `on/aggregate/tests.rs`, `on/write.rs`, `on/write/tests.rs`
- Modify: `src/seamwright-prof/src/on/mod.rs` (finish and write_now call the writer; frame marks trigger the budget; scope-cost measurement at start)

**Interfaces:**
- Consumes: the thread buffers, frame marks, seen groups and track spans of Task 1.
- Produces: `Session::finish` and `write_now` output in the file format above; `pub const DEFAULT_SPAN_BUDGET: usize` (2,000,000, set from the measured run of Task 8); `pub const FORMAT_VERSION: u32 = 1`.
- Internal: `aggregate::Aggregator` with `fn ingest_frame(&mut self, frame: FrameWindow, spans_by_track: &[(TrackId, &[Span])])` (additive, callable in any frame order) and `fn finish(self) -> Folded`; `write::render(folded: &Folded, header: &Header, spans: &SpanDump) -> String`.

- [ ] **Step 1: Aggregator tests** (`on/aggregate/tests.rs`, built from hand-made spans in nanoseconds, no clock):
  - `a_frame_ends_at_its_last_main_thread_span`: marks at 0 and 100 ms, main-thread spans ending at 30 ms: work 30 ms, wait 70 ms.
  - `a_worker_span_belongs_to_the_frame_it_starts_in`: a worker span starting at 90 ms and ending at 140 ms counts in frame 0, in full.
  - `same_path_spans_merge_and_self_time_excludes_children`: two `render` top-level spans with children merge into one node with calls 2; self = total minus children.
  - `not_covered_is_work_minus_main_top_level_time`.
  - `worst_frame_is_the_frame_of_the_longest_single_call`.
  - `spans_before_the_first_mark_fall_under_none`.
  - `no_marks_at_all_gives_zero_frames_and_a_full_summary` (Review Focus 4).
  - `the_ten_slowest_frames_are_kept_by_work_time`: twelve frames; the list holds the ten with the largest work, largest first.
  - `ingesting_frames_out_of_order_gives_the_same_result`.
- [ ] **Step 2: Implement `aggregate.rs`.** A scope's path is rebuilt from depth order within one track sorted by start (ties: lower depth first).
- [ ] **Step 3: Budget tests and implementation** (in `on/tests.rs`): `the_budget_drops_the_spans_of_the_fastest_frames_first`: budget 40 spans, twenty frames of four spans each where frames 5 and 6 are made slow with a sleep; the text keeps span lines for frames 5 and 6, the header says how many frames lost spans, and every frame keeps its line in the frames table. `a_frame_with_an_open_scope_on_any_thread_is_not_dropped`. Rule: at a frame mark, when the buffered span count passes the budget, closed frames (those ending before every thread's oldest open top-level scope) are folded into the aggregator and their spans removed, fastest first, until the count is at most half the budget.
- [ ] **Step 4: Writer tests** (`on/write/tests.rs`): `the_file_matches_the_documented_layout` renders a small fixed `Folded` and compares the whole text with an expected string that follows the format section of this plan line for line; `section_line_numbers_point_at_their_headings`; `a_zero_value_prints_as_0_and_others_with_three_decimals`; `span_starts_are_deltas_per_thread`. Implement `write.rs`.
- [ ] **Step 5: Scope cost.** At session start, time 20,000 scopes of an internal group that is always on, discard their spans, and put the mean in the header. Test `the_header_states_a_scope_cost`: the header value parses as an integer below 100,000.
- [ ] **Step 6: Run** `node scripts/limited-cargo.mjs cargo test -p seamwright-prof --features profile` and the clippy pair from Task 1: pass and clean.
- [ ] **Step 7: Commit** ("Fold recorded spans into frames and write the profile file").

### Task 3: The executable, the frame, and the interface scopes

**Files:**
- Modify: `src/seamwright/Cargo.toml` (dependency on `seamwright-prof`; `[features] profile = ["seamwright-prof/profile", "seamwright-ui/profile"]`), `src/seamwright/src/main.rs`, `src/seamwright/src/logging.rs`, `src/seamwright-ui/Cargo.toml` (dependency; `[features] profile = ["seamwright-prof/profile", "seamwright-render/profile"]`), `src/seamwright-render/Cargo.toml` (dependency; `[features] profile = ["seamwright-prof/profile"]`), `src/seamwright-ui/src/app.rs`, the panel hosts under `src/seamwright-ui/src/` (dock, canvas view, 3D view, property panel, object list, top bars, tool grids), `src/seamwright-cmd/Cargo.toml` and `src/seamwright-cmd/src/session.rs` (command execution and the pending edit)
- Test: `src/seamwright-ui/src/app/tests/` (one new file `profile.rs`, compiled only with the feature)

**Interfaces:**
- Consumes: Task 1 macros, `start`, `start_from_env`, `write_now`.
- Produces: groups `seamwright_ui::prof::UI` ("ui") and `RENDER` ("render") in a small `prof.rs` module of the interface crate (crate-visible); group "cmd" in the command crate. The frame mark is the first statement of `ShellWindow::ui`. The whole of `ShellApp::frame` is the scope `interface`.

- [ ] **Step 1: Session at launch.** In `main`, after `logging::init`: `let session = seamwright_prof::start(seamwright_prof::SessionConfig::from_env());` held until `main` returns. `logging::install_panic_hook` calls `seamwright_prof::write_now()` after logging the panic. A write failure is reported with `tracing::error!` by the recorder's caller: `Session::finish` gains no new return type; instead `start`'s config takes the path and the recorder exposes `pub fn last_write_error() -> Option<String>` that `main` logs after finishing. Test (Review Focus 3, in `seamwright-prof` `on/tests.rs`): `an_unwritable_output_path_is_reported_not_panicked`: output under a path whose parent is a file; `finish` returns the text and `last_write_error()` is `Some`.
- [ ] **Step 2: Frame mark and interface scopes.** `frame!()` in `ShellWindow::ui`; scopes in `ShellApp::frame`: `interface` around the body, and inside it `sim.sync`, `control`, `shortcuts`, `draw`, `answers`, `actions` (the chosen actions, effects and bus requests), `settle` (canvas, pick, save), `clipboard`, `autosave`. In `draw`: `menu_bar`, `toolbar`, `tool_options`, `status_bar`, `dock`, `dialogs`. In the dock: one scope per panel kind at the point each panel's `ui` is called, named `panel.<panel id>` from a fixed table of the built-in panel ids (a mod's panel uses `panel.other`). In the 3D view and the canvas: the scene build (`view3d.scene`, `canvas.scene`), picking (`view3d.pick`, `canvas.pick`) and overlay drawing.
- [ ] **Step 3: Commands.** Group "cmd": `command` around a command's execution in the session, `after_edit` around the after-edit rules, `pending_edit` around the pending edit's write.
- [ ] **Step 4: Test** `a_window_frame_records_the_interface_tree` (`--features profile`): build a `ShellApp` as the existing app tests do, start a session, run three frames each preceded by `frame!()`, finish; the text says `frames 3`, the summary has `interface` under `frame` with calls 3 and a `dock` line beneath `draw`.
- [ ] **Step 5: Run** `node scripts/limited-cargo.mjs cargo test -p seamwright-ui --features profile profile`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -p seamwright-cmd -p seamwright` (feature off: nothing changed in behaviour). Both pass.
- [ ] **Step 6: Commit** ("Mark frames and time the interface and commands").

### Task 4: Physics, meshing and file scopes

**Files:**
- Modify: `src/seamwright-sim/Cargo.toml`, `src/seamwright-sim/src/lib.rs` (group), `worker.rs`, `solver/mod.rs`, `linear.rs`, `mesh/mod.rs`, `cloth.rs`, `control.rs`; `src/seamwright-doc/Cargo.toml`, `src/seamwright-doc/src/native/mod.rs`
- Test: `src/seamwright-sim/src/solver/tests/` (new file `profile.rs`, compiled only when the recorder is on: `#[cfg(feature = ...)]` is not available in this crate, so the test asserts on `seamwright_prof::ENABLED` and is a no-op check when it is false)

**Interfaces:**
- Produces: group `SIM` ("sim"), `MESH` ("mesh") in the sim crate; group "io" in the doc crate. Scope names:
  - worker: `physics` around one loop pass that steps (the step and the snapshot hand-over), with `snapshot` inside it. The waits are not scoped (a wait is not work).
  - `Solver::step`: `solver.step`, and inside it `predict` (prediction, contact targets, friction and pin places), `newton` per iteration, inside which `assemble`, `linear.solve`, `line_search`, `update`; after the loop `finish_step`.
  - `assemble`: `assemble.inertia_contact`, `assemble.pins`, `assemble.membrane`, `assemble.bending`, `assemble.grab`.
  - `line_search`: `energy` per evaluation.
  - meshing: `mesh.piece` per piece; reading pieces into a scene: `sim.scene`.
  - main-thread run control: `sim.start`, `sim.read_snapshot`.
  - native format: `io.load`, `io.save`.
- No scope sits inside a per-vertex or per-triangle loop body.

- [ ] **Step 1: Test first** `a_solver_step_records_its_parts`: with `ENABLED`, start a session, call `frame!()` then `solver.step()` five times on the existing hanging-square fixture, finish; the summary holds `solver.step` with calls 5 and beneath it `newton` > `assemble` > `assemble.membrane`, and `linear.solve`; the frames table has five lines. With `ENABLED` false the test asserts `finish()` is `None`.
- [ ] **Step 2: Add the scopes.** Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim --features seamwright-prof/profile profile` and `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -p seamwright-doc`: pass.
- [ ] **Step 3: Solver results unchanged.** The existing solver tests (determinism, drape scenes) pass untouched in both configurations; no existing test is edited.
- [ ] **Step 4: Commit** ("Time the solver step, meshing and the native file format").

### Task 5: Render scopes and GPU time

**Files:**
- Create: `src/seamwright-render/src/gpu_timer.rs`, `src/seamwright-render/src/gpu_timer/tests.rs`
- Modify: `src/seamwright-render/src/lib.rs`, `view3d/gpu/mod.rs`, `canvas/gpu/mod.rs`, `src/seamwright-ui/src/view3d/paint.rs`, `src/seamwright-ui/src/canvas/paint.rs`, `src/seamwright-ui/src/gpu.rs`, `src/seamwright-ui/src/app.rs` (`run`: device features)

**Interfaces:**
- Consumes: `seamwright_prof::{record_track_span, now_ns, ENABLED}`, group `RENDER`.
- Produces (render crate, all `#[cfg(feature = "profile")]`): `pub fn timer_features(adapter: wgpu::Features) -> wgpu::Features` (`TIMESTAMP_QUERY | TIMESTAMP_QUERY_INSIDE_PASSES` when the adapter has both, else empty); `pub struct GpuTimer` with `pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<GpuTimer>` (None when the device lacks the features), `pub fn begin_frame(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder)` (resolves the queries of earlier frames, reads back finished ones and reports them; a second call in the same frame does nothing), `pub fn scope<'a>(&'a self, pass: &mut wgpu::RenderPass<'_>, site: &'static seamwright_prof::Site) -> GpuScope<'a>` and `GpuScope::end(self, pass: &mut wgpu::RenderPass<'_>)`. Group "gpu". `seamwright_prof::set_gpu_timing(state)` (added to the recorder here) feeds the header's `gpu timing` field.
- Processor scopes (always present): each paint callback's `prepare` and `paint` open `render` and inside it `canvas.prepare`, `canvas.paint`, `view3d.prepare`, `view3d.paint`; inside prepare, `upload` around a scene upload.

- [ ] **Step 1: Measure before building (a reading, no verdict).** A throwaway test in the render crate's GPU tests prints the adapter's name, backend, and whether it has `TIMESTAMP_QUERY`, `TIMESTAMP_QUERY_INSIDE_ENCODERS` and `TIMESTAMP_QUERY_INSIDE_PASSES`; then, with the features requested, writes two timestamps around a draw inside a render pass, resolves them, maps the buffer and prints the difference in nanoseconds. Record the output in the task notes and remove the throwaway test. If the pass timestamps do not resolve on this machine, stop this task's GPU half and report to the owner (the spec's rule); the processor scopes still land.
- [ ] **Step 2: Processor scopes** in the four callbacks and the two renderers' `upload`.
- [ ] **Step 3: GPU timer tests** (`gpu_timer/tests.rs`, feature on, using the device helper the render tests already have, asked for `timer_features`): `timer_features_needs_both_features` (pure, on feature sets); `a_scope_around_a_draw_reports_one_gpu_span`: one frame with a scope around a draw into an offscreen pass, then two more `begin_frame` calls with a device poll between; the recorder's text holds a `gpu` thread line and one span of the site with a length above zero; `a_device_without_the_features_has_no_timer`: `GpuTimer::new` on a default-feature device is `None`.
- [ ] **Step 4: Implement `gpu_timer.rs`.** One query set of 64 timestamps and a ring of four read-back slots; a frame's queries are resolved on the next frame's `begin_frame` and mapped after that; a slot still mapped when the ring wraps drops that frame's GPU spans (counted, reported once through `tracing::debug!`). A span's place on the `gpu` track is the processor time its scope was issued plus its GPU offset from the frame's first timestamp; its length is the GPU difference times `Queue::get_timestamp_period`.
- [ ] **Step 5: Wire it.** In `seamwright_ui::run` with the feature on, `NativeOptions::wgpu_options.wgpu_setup` is a `WgpuSetup::CreateNew` whose `device_descriptor` wraps the default one and adds `timer_features(adapter.features())`. `gpu::attach` puts a `GpuTimer` into the callback resources when one can be made. The callbacks call `begin_frame` in `prepare` and wrap the renderer's draws in `paint`: `view3d.paint` with inner `view3d.solids`, `view3d.cloth`, `view3d.lines`, `view3d.pins` where the renderer draws them as separate groups of draw calls, and `canvas.document`, `canvas.overlay`.
- [ ] **Step 6: Run** `node scripts/limited-cargo.mjs cargo test -p seamwright-render --features profile` and `node scripts/limited-cargo.mjs cargo test -p seamwright-render -p seamwright-ui`: pass.
- [ ] **Step 7: Commit** ("Time rendering on the processor and the GPU").

### Task 6: Gates for the profiling build

**Files:**
- Create: `scripts/check-profile-compiled-out.mjs`, `scripts/check-profile-compiled-out.test.mjs`
- Modify: `.github/workflows/ci.yml`, `scripts/gates.toml`, `package.json`, `.claude/CLAUDE.md` (gate table)

**Interfaces:**
- Produces three push-tier gates in the `rust` job, after `cargo build --release`:
  - `cargo clippy --all-targets --features seamwright/profile -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`
  - `cargo test --all --features seamwright/profile` (if the measured local run of this gate passes 12 minutes, it is narrowed to the crates that hold profiling-only tests: `-p seamwright-prof -p seamwright-render -p seamwright-sim -p seamwright-ui`, each test filter `profile`; record the measured time in the commit message)
  - `pnpm lint:profile-compiled-out`

- [ ] **Step 1: Checker test first.** `findNames(sources)` collects the string literal of every `scope!(` and `group!(` call under `src/`; `leaked(binaryBytes, names)` returns the names that contain a dot and occur in the bytes, plus the marker `# seamwright profile` when it occurs. Tests: a fabricated binary holding `solver.step` is a finding; one without is clean; a name without a dot is not searched for; zero collected names exits 2 (the harness rule). The checker uses `scripts/lib/checker-harness.mjs` like its neighbours and reads the release binary path the way `check-binary-size.mjs` does.
- [ ] **Step 2: Implement, add the npm script `lint:profile-compiled-out`, the CI steps, the `gates.toml` entries and the CLAUDE.md table rows.** `pnpm lint:gate-manifest` passes.
- [ ] **Step 3: Run the three gates locally** and `node scripts/limited-cargo.mjs cargo build --release` first. Expected: clippy clean, tests pass, the checker reports the scanned name count and no leak. If a name leaks, move the switch into the macros (the spec's stated fallback) before going on.
- [ ] **Step 4: Commit** ("Gate the profiling build and check that a shipping binary holds no timers").

### Task 7: The viewer

**Files:**
- Create: `tools/profile-viewer/index.html`, `viewer.css`, `parse.js`, `layout.js`, `viewer.js`, `parse.test.mjs`, `layout.test.mjs`, no sample file of its own (the tests read `src/seamwright-prof/src/on/write/sample-profile.txt`, the file the writer's test compares with)
- Modify: `scripts/lib/gate-corpus.mjs` (`ROOTS` gains `tools`; `COVERED_EXTS` gains `.html`), `scripts/check-license-headers.mjs` (`.html` takes the HTML-comment form) and the tests that list these, `scripts/check-debug-code.mjs` (its script scan also covers `tools/`), `vitest.config.mjs` (`include` gains `tools/**/*.test.mjs`), `package.json` (`test:scripts`: `vitest run scripts/ tools/`), `.claude/CLAUDE.md` (the wording of the gates whose reach grew)

**Interfaces:**
- Consumes: the file format section of this plan.
- Produces: `parse.js` and `layout.js` are classic scripts (no `import`/`export`, so the page opens from disk) that each add functions to one global object, `globalThis.SeamwrightProfile`: `parse(text) -> { ok: true, profile } | { ok: false, error }`, where `profile` has `header`, `frames` (arrays `start`, `work`, `wait`, in milliseconds), `columns`, `rows` (per-frame column values), `names`, `threads`, and per-thread span arrays (`start`, `length` in nanoseconds, `name`, `depth`); `visibleRange(starts, lengths, from, to)`, `frameAt(frames, timeMs)`, `scopeTable(profile, frameIndex | null, hiddenGroups)`, `scopeSeries(profile, columnIndex)`. The tests load the scripts for their side effect and read the global.

- [ ] **Step 1: Parser tests first** (`parse.test.mjs`): the sample file parses to the expected header, frame count, names, threads and absolute span starts (deltas summed per thread); a first line with format number 2 gives `{ ok: false }` with a message naming the number; a file cut in the middle of the spans section gives the spans read so far and a warning; a text that is not a profile gives `{ ok: false }` (Review Focus 5). Implement `parse.js`.
- [ ] **Step 2: Layout tests first** (`layout.test.mjs`): `visibleRange` returns the index range of spans overlapping a time window by binary search; `frameAt` finds the frame holding a time; `scopeTable` for one frame equals that frame's row, and for the whole run equals the summary totals; hiding a group removes its scopes; `scopeSeries` returns one value per frame. Implement `layout.js`.
- [ ] **Step 3: The page** (`index.html`, `viewer.css`, `viewer.js`), following the spec's sketch: a file button and drop target; the frame strip (one bar per frame, height by work time, click selects); one track per thread and the `gpu` track with nested bars labelled with name and milliseconds, wheel zoom about the pointer, drag pan, hover read-out of name, group, start and length; the sortable, searchable scope table for the selected frame or the whole run (calls, total, self, mean, min, max); a graph of the selected scope's time per frame; group checkboxes. Bars narrower than a pixel are merged when drawn. Colours come from a fixed palette indexed by a hash of the scope name. A parse failure shows its message in a banner and leaves the last good profile on screen. No network access and no outside library.
- [ ] **Step 4: Checks reach `tools/`.** Update the corpus, the header forms, the debug-code scan, the vitest include and the affected checker tests. `pnpm gate:commit` passes, and the licence and comment gates report the viewer's files among those scanned.
- [ ] **Step 5: Look at it.** Open the page on the sample file and on a real profile from Task 8 in a browser, capture a screenshot of each, and read them: frame strip, tracks, table and graph all show data.
- [ ] **Step 6: Commit** ("Add the profile viewer page and bring the tools folder under the checks").

### Task 8: A real run, and the numbers

**Files:**
- Modify: `src/seamwright-prof/src/on/mod.rs` (`DEFAULT_SPAN_BUDGET`, from the measurement), `docs/superpowers/specs/2026-12-13-scope-profiler-design.md` (the measured values, in its "Measured first" section)

- [ ] **Step 1: Build** `node scripts/limited-cargo.mjs cargo build --release -p seamwright --features profile`.
- [ ] **Step 2: Run the real program for about a minute of simulation** through the control layer (set up a 500 mm square piece over a cube with commands, press Simulate, wait, close the window), with `SEAMWRIGHT_PROFILE_OUT` set to a file under `debug/dumps/`.
- [ ] **Step 3: Read the file.** Record: the header's scope cost; the cost of a scope in a group that is off (a second short run with `SEAMWRIGHT_PROFILE=io`, comparing the solver step mean with the first run's and with a build without the feature); span count and file size; whether GPU spans are present; the share of frame time that is not covered. Add scopes where "not covered" is large and the code is ours.
- [ ] **Step 4: Set `DEFAULT_SPAN_BUDGET`** to the smallest round number that holds two minutes of that run, and say in its doc comment what it holds in memory (bytes per span times the budget).
- [ ] **Step 5: Show it.** Put the summary and one slowest-frame tree from the real file, and the viewer screenshot, in the report to the owner.
- [ ] **Step 6: Commit** ("Set the span budget from a measured run").

### Task 9: Documents, skills and tracking files

**Files:**
- Create: `.claude/skills/seamwright-codebase-prof/SKILL.md`
- Modify: `.claude/skills/seamwright-codebase-core/SKILL.md` and `skill-map.json`; the sim, render, ui and cmd skills (one line each on wrapping new code and on the group that crate owns); `docs/design/ARCHITECTURE.md` (crate table row and dependency column, the technology table untouched, a short "Timing" section: timing questions are answered with a profile, how to make one, what a shipping build contains); `.claude/CLAUDE.md` (a line under Workflow on answering timing questions with a profile); `docs/PLAN.md` (the threading design as unbuilt work: a render thread, a task pool, the entity-component question answered with profile numbers); `docs/HISTORY.md` (a dated section, appended); `docs/TODO.md` if anything was deferred

- [ ] **Step 1: Write them**, following `.claude/doc-truthfulness-rules.md`: each sentence states what the code does and was checked against it.
- [ ] **Step 2: `pnpm gate:commit`** passes (doc-sync, settings-privacy, comments).
- [ ] **Step 3: Commit** ("Record the profiler in the architecture, the skills and the tracking files").

### Finish

- [ ] `pnpm gate:push` passes on the final commit.
- [ ] Review: `seamwright-spec-reviewer` and `seamwright-code-reviewer` as a pair on the branch diff against `control-layer` (the spec reviewer also confirms the skill diffs), then `sdd-final-reviewer` once. Fix what they find; at most three fix rounds before a drift check.
- [ ] Update the project memory (the profiler exists and how to use it; the hand-off note).

## As built

Where the work differs from the tasks above:

- The session is started from the environment by `seamwright_prof::start_from_env()`; `SessionConfig` has no `from_env`.
- The aggregator takes a frame in three calls (`ingest_frame`, `ingest_others`, `ingest_unframed`), and the folding of frames lives in `on/fold.rs`.
- The frames table has a column for each scope path and a `[not-covered]` column. Sibling scopes are listed in the order they first ran.
- The scope cost in the header is measured in a session of its own that is thrown away at each start.
- Each crate declares its groups in a `prof` module; the document crate declares `io` beside the native format. `RENDER` lives in the render crate and the interface crate uses it. The render and interface crates forward the `profile` feature.
- Scopes beyond the listed ones: `panel.top_bar`, `panel.tool_grid`, `view3d.pick_cloth`, `canvas.overlay`, `canvas.submit`, `view3d.submit`, `sim.piece_cloths`. Panel scopes are named `panel_draw.<panel id>`.
- GPU timer: `begin_frame` takes no device; buffers are mapped with `map_buffer_on_submit`; a frame or scope that cannot be timed is logged once; `Group::recorded` and `GpuTiming` (with `set_gpu_timing`) joined the recorder's interface. The GPU time of the interface library's own drawing is not measured.
- The compiled-out gate also collects `Site::new` and `Group::new` names and does not read test files. Eight scope names that other strings of the program started with got new names.
- The viewer has helpers beyond the listed ones (`rowsByDepth`, `spanPath`, `ticks`, `formatMs`, `colourIndex`, `stripColumns`, `columnOfFrame`), and a dark theme only. The table of one frame takes its call counts and its smallest and largest call from the frame's spans, so a frame whose spans were dropped at the span budget shows totals only.
- Task 8, Step 3: the cost of a scope in a group that is off was measured with a probe of ten million scopes in each build, not by comparing the solver step mean of two runs. A step of 15 ms holds 24 scopes, so the difference to find is about 2 µs a step, which is below the spread between runs. No scope was added for the uncovered time: it lies inside the interface library's painter.
- Contact detection is the scope `contact.detect` inside `predict`. The worker's wait has no scope (Task 4: a wait is not work); it shows as the gap between `physics` spans on the worker's track.
- One more GPU scope than listed: `view3d.gizmo_draw`.
- The GPU timer keeps a handle to its device: a read-back buffer whose frame was never submitted (the window skips a frame when it has no image to draw to) is replaced after eight timed frames.
- The compiled-out gate searches for one tag, which the macros put in front of every group and scope name (`NAME_TAG`, the `tagged!` and `site!` macros). `Group::new` and `Site::new` take only a tagged name. The gate no longer collects names from the source.
- The interface toolkit's own timers are recorded as scopes of the group `toolkit`, and the window caps its frame rate; `docs/superpowers/specs/2026-12-14-toolkit-timers-and-frame-cap-design.md` holds that design. The window marks a frame in `ShellWindow::start_frame`, at the first pass of the toolkit's frame.
- CI runs the Rust gates as three jobs (`rust`, `rust-release`, `rust-profile`): as one job they passed the 45-minute job limit on the Windows runner.
