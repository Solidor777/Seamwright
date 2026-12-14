# The Render Thread Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use mainline-plan-execution to implement this plan task by task (see "Model/Effort directives"). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A thread named `seamwright-render` turns each 3D scene into GPU buffers of its own, so the window thread hands a scene over and draws the newest finished set without preparing anything that grows with the cloth.

**Architecture:** The window thread still describes the 3D scene each frame, but from shared data: a snapshot's positions stay behind the `Arc` the simulation thread published, a piece's triangles behind the `Arc` of its mesh, and each part carries a change number. `RenderLink::hand_over` puts the scene into a slot that holds one value; the render thread's `ScenePreparer` rewrites only the parts whose numbers changed, into a set of buffers nothing else holds, and publishes it. The paint callback takes the newest set in its prepare step and draws it; it uploads only the small things (gizmo, pin markers, lines) itself. The cloth's vertex data is computed in tasks only if a profile shows the tasks gain.

**Tech Stack:** Rust 2024, wgpu 30, eframe and egui 0.37 (interface crate only), glam 0.34, rayon 1, `seamwright-prof` scope timers.

**Spec:** `docs/superpowers/specs/2026-12-14-threading-design.md`, section "The render thread", with "Threads", "Tasks", goals 3 to 6, the non-goals and anti-goals, "What is left to the builder" and "Record". The owner's words are in `temp/threading/users-words.md` of the main checkout. The sections "The solver step" (built) and "Work that leaves the window thread" (meshing, starting and stopping a run, saving) belong to other plans; no task here builds them.

## Model/Effort directives

Execution method: native (mainline-plan-execution)

The tasks build on each other's interfaces across three crates in one order, so they run in order in one session, with one review pair at the end. Before the first task, load the skills `seamwright-codebase-core`, `seamwright-codebase-render`, `seamwright-codebase-scene`, `seamwright-codebase-ui`, `seamwright-codebase-prof` and `seamwright-codebase-sim` (the last for `pin_places`).

## Open points

The spec leaves these open or the code disagrees with it. Each has a pick, and the plan is written for the pick; the owner can overrule any of them.

1. **Where the window thread hands a scene over.** (a) In the 3D view's interface pass, right after the scene is built; (b) in the paint callback's prepare step. Pick: (a). The control layer serves its calls in the interface pass before the panels draw, so with (a) every scene handed before a call arrives is counted when the call checks whether the render thread has caught up; with (b) the scene of the same frame would be handed after the check.
2. **Pin markers.** The spec lists the gizmo, the highlight and the pin lines as the small things that stay on the window thread; it does not place the pin markers, which today are meshed with the solids. Pick: markers go with the small things. They move with the cloth like the pin lines, their number is the number of pins, not the size of the cloth, and keeping them with the solids would rewrite the solids at every snapshot.
3. **Pins over snapshot positions without a copy.** `pin_places(document, cloths)` reads positions out of each `PieceCloth`, which owns them, so placing pins over a snapshot means copying the positions into one. Options: (a) `pin_places` takes the drawn positions as a separate argument; (b) copy the positions of pinned pieces. Pick: (a); the spec says the window thread copies none of a snapshot's positions. It changes a public function of `seamwright-sim` (listed below).
4. **The window thread's document work at each snapshot.** Today `ClothLayer::build` rebuilds the pattern geometry and reads every stored cloth out of the document at every new snapshot. Pick: the layer keeps the piece cloths until the document (its handle and revision) changes, so a new snapshot costs the window thread an `Arc` swap and the pin places. The spec does not say this in words; it follows from "the cloth of each piece changes with every snapshot" and "the window thread copies none of them".
5. **Indexed cloth, unindexed solids.** The spec says the render thread writes "vertex and index data" and uploads a piece's triangles when its mesh changes. Pick: each cloth gets a vertex buffer (rewritten with each snapshot) and two index buffers (triangles and edges, rewritten when the mesh changes); the solids keep today's triangle lists, rewritten only when the solids change.
6. **The pool test helper.** `in_pools` lives in `seamwright-sim`'s private test fixtures. Options: (a) a copy in `seamwright-render`'s private fixtures; (b) a shared crate. Pick: (a). Items under `#[cfg(test)]` are not visible to another crate, and a crate for a ten-line test helper is a new crate layout.
7. **The vertex loop in tasks may not be kept.** The spec says the render thread builds vertex data "in tasks, by piece and by chunk of vertices". Part 1 showed a loop in tasks can be slower than on one thread. Pick: Task 6 measures one thread against tasks and keeps the tasks only if they are no slower; if they are reverted, the spec's words are not met for that loop and the numbers go to the owner.
8. **Which set the paint callback draws.** Pick: the prepare step takes the newest published set and keeps it in the callback resources until the next prepare. The set a frame draws is then held from its prepare until after its submit, so the render thread never rewrites a set a frame still draws; wgpu runs the queue's writes and submissions in order, so a later write cannot reach a submission made before it.

## For the owner to confirm

New dependency edge: `seamwright-render` lists `rayon` (already a workspace dependency used by `seamwright-sim`), only if Task 6 keeps the loop in tasks. No new crate.

New thread: `seamwright-render`, one, while the window has a GPU.

Public items of `seamwright_render::view3d`:
- New: `type SharedPositions = Arc<dyn AsRef<[DVec3]> + Send + Sync>`; `type SharedTriangles = Arc<dyn AsRef<[[u32; 3]]> + Send + Sync>`; `SceneCloth::positions(&self) -> &[DVec3]`; `SceneCloth::triangles(&self) -> &[[u32; 3]]`; struct `SceneBuffers` (no public fields); struct `ScenePreparer` with `new` and `prepare`; `View3dRenderer::upload_overlay`; struct `RenderThread` with `start` and `link`; struct `RenderLink` with `hand_over`, `latest` and `caught_up`.
- Changed: `SceneCloth` fields become `positions: SharedPositions`, `positions_change: u64`, `triangles: SharedTriangles`, `mesh_change: u64`, `selected: bool` (it loses `PartialEq`); `View3dScene` gains `solids_change: u64` (it loses `PartialEq`); `View3dRenderer::paint` and `paint_timed` take the set to draw.
- Removed: `View3dRenderer::upload`.

Public item of `seamwright_sim`, changed: `pin_places(document: &Document, cloths: &[PieceCloth], positions: &[&[DVec3]]) -> Vec<PlacedPin>`.

## Global Constraints

Every task's requirements include these lines.

- Work in the repository root. Run cargo only as `node scripts/limited-cargo.mjs cargo <args>` (it limits compile jobs and test threads to the idle processors). Package tests: `node scripts/limited-cargo.mjs cargo test -p seamwright-render` (likewise `-p seamwright-ui`, `-p seamwright-sim`). Tests that need the scope recorder run as `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile <filter>`.
- Test first: write the test, run it and see the stated result, then write the code. A test that guards an unchanged result passes before the change as well as after; the step says so.
- One commit per task unless the task says otherwise. The commit hook runs `pnpm gate:commit`; never pass `--no-verify`. A commit message ends with the single line `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>` and carries no session link, name, e-mail address or local path. Before each commit run, for each crate the task touched, `node scripts/limited-cargo.mjs cargo clippy -p <crate> --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items` and the same with `--features seamwright/profile` added (the push tier runs both; the commit hook does not). A task that changes code the profile build compiles differently (a scope, `paint_timed`, a test under `#[cfg(feature = "profile")]`) also runs `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile` before its commit. After a change to a `Cargo.toml`, run `pnpm lint:crate-deps` (expected: exit 0).
- Every Rust item, public or private, has a doc comment, struct fields and enum variants included. Every documented `pub` function has a usage example (`no_run` where it needs a GPU device), because `pnpm docs:check-rust-examples` fails without one.
- Test bodies live in sibling files (`#[cfg(test)] mod tests;` with `<stem>/tests.rs`), never inline. A function only tests call sits behind `#[cfg(test)]`, and a test-only accessor is `pub(crate)` or narrower.
- No lint suppression of any kind, no dead code, no throwaway bindings, no `dbg!` or print macro outside test files.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only`.
- Comments, string literals and identifiers (test names included) carry no dates, no task, phase or milestone names, no reference to a repository document, no history ("previously", "replaced"), no names of proprietary software. A comment states what the code does or the standing reason, cites the published source of an algorithm with its year, and states the unit of every physical value. Cite symbols, never file names or line numbers.
- Only the window thread reads or writes a document. The render thread receives values behind an `Arc` and nothing else; no lock is held while a scene is prepared, across a frame or across a file write.
- Only `seamwright-ui` and `seamwright` depend on egui, eframe or a windowing crate. The render thread lives in `seamwright-render` and asks for a repaint through a plain callback.
- A parallel loop's result does not depend on the number of workers: each task writes only the slots of its own items, and anything added together is added afterwards by one thread in item order. Each parallel loop has a test that runs it in pools of 1, 2 and 7 threads and compares bit for bit. A task never takes a lock the thread waiting for it holds and never reads a file.
- Code that runs inside a task opens no scope (`seamwright_prof::scope!`); a parallel loop sits inside one scope on the thread that asked for it. The render thread is not a pool worker: it opens scopes as usual, and they show under `[seamwright-render]` in a profile.
- A timing question is answered with a profile of the build with the feature `profile`, never with a timing loop or a timing test. The calling session takes every profile with its own run helper, which writes `debug/dumps/profile-<tag>.txt`; a profile step names the scene, the tags, the scopes and the numbers to record. Comparisons follow the Record's method: two builds run in turn (before, after, before, after), three runs of each scene for each build, the processor time other programs used written beside each run, and sums compared over the same span of work: from the start of the run to the end of the 645th `solver.step` span in the small scene and of the 150th in the large scene.
- The two scenes, as the Record defines them: one square piece 400 mm above the default cube, particle distance 20 mm, Normal mode, frame cap 60, Simulate on. Small: 500 mm side, 798 vertices. Large: 1,500 mm side, 6,780 vertices, 13,258 triangles.
- GPU tests call `gpu_device()` from `src/seamwright-render/src/fixtures.rs` (it falls back to a software adapter). A test never assumes GPU work has finished without waiting for the device (`block_on` polls it): some CI adapters finish a buffer mapping only when the device is polled. The window tests (`Shell`) have no GPU, so they have no render thread and draw no 3D view.
- Tests compare new code with an oracle computed in the same run, never with stored bytes: platform maths can differ in the last bit between operating systems. Every artifact runs on Windows, macOS and Linux.
- An end-to-end test does the steps it tests through the control layer's simulated input (the `Shell` methods that click, drag and turn the wheel); only its set-up calls commands directly.
- `docs/HISTORY.md` is append-only. `docs/PLAN.md` holds unbuilt work only, as headings and list items; these words fail its gate: done, complete, merged, resolved, already, was, were, because, decision, chosen, why, "instead of". A backticked token with a slash in a tracking document is a path that exists.
- Documentation sentences follow `.claude/doc-truthfulness-rules.md`: a claim is measured or read in the code, and an absolute ("every", "never", "only") is enumerated before it is written. Every `SKILL.md` stays under 20,000 characters, measured with `wc -c` after an edit.
- Scope: build the spec's render-thread section and nothing else. A step that finds the spec wrong stops and reports to the owner of the plan. History is never rewritten: a change that is not kept is undone with `git revert` (a new commit). Temporary files go under `temp/` and are recycled with `trash`.

## Review Focus

1. A set recycled from an older scene that had more or fewer cloths, or other numbers in every part. Expected: the set holds exactly the new scene's parts and draws nothing of the old one. Pinned by `a_recycled_set_is_brought_up_to_every_part_of_the_scene` in Task 3.
2. A frame that draws a set while the render thread prepares the next one. Expected: the set the frame draws is never rewritten before the frame is submitted. Pinned by `a_held_set_is_not_written_again` in Task 3 and by the callback keeping its set in the resources (Task 5).
3. Two open documents whose revision numbers are equal, switched between. Expected: the cloth layer builds the other document's cloth, not the first one's. Pinned by `another_document_at_the_same_revision_is_built_afresh` in Task 2.
4. A control call (a wait for the drawn input, a picture) made right after a change that the render thread has not published yet. Expected: the answer waits until the set for every scene handed before the call is published. Pinned by the wait and picture tests of Task 5.
5. The window closing while the render thread prepares a scene. Expected: the thread ends after that scene and the window closes. Pinned by `dropping_the_render_thread_ends_it` in Task 4.

## File Structure

| File | Change |
|---|---|
| `src/seamwright-render/src/view3d/gpu/mod.rs` | `SharedPositions`, `SharedTriangles`, the new `SceneCloth` and `View3dScene::solids_change`; `View3dRenderer` keeps the pipelines, the grid and the small things (`upload_overlay`) and draws a `SceneBuffers`; the cloth edge pipeline |
| `src/seamwright-render/src/view3d/gpu/buffers.rs` (new) | `SceneBuffers`, `ScenePreparer`, the cloth vertex and index bytes; in Task 6 the loop in tasks |
| `src/seamwright-render/src/view3d/gpu/buffers/tests.rs` (new) | the byte oracle, the recycling tests, the pool test |
| `src/seamwright-render/src/view3d/thread.rs`, `thread/tests.rs` (new) | `RenderThread`, `RenderLink`, the slots |
| `src/seamwright-render/src/view3d/mod.rs` | exports |
| `src/seamwright-render/src/canvas/gpu/mod.rs` | `GrowBuffer::with_usage` |
| `src/seamwright-render/src/view3d/gpu/tests.rs` | the pixel tests draw through a `ScenePreparer` |
| `src/seamwright-render/src/fixtures.rs`, `src/seamwright-render/Cargo.toml`, `Cargo.lock` | `in_pools` and `rayon` (Task 6) |
| `src/seamwright-sim/src/place.rs` and its tests, `src/seamwright-sim/src/control/tests.rs` | `pin_places` takes the drawn positions |
| `src/seamwright-ui/src/view3d/cloth.rs` | `ClothLayer` keeps the piece cloths per document revision and shares positions and triangles |
| `src/seamwright-ui/src/view3d/view.rs` | the solids number, the hand-over |
| `src/seamwright-ui/src/view3d/paint.rs` | the callback draws the newest set |
| `src/seamwright-ui/src/view3d/mod.rs` | `next_number`; `View3dShared` holds the `RenderLink` |
| `src/seamwright-ui/src/app.rs` | `run` starts the render thread; `ShellWindow` owns it |
| `src/seamwright-ui/src/control/input.rs`, `picture.rs`, `mod.rs`, `find.rs` | the waits for the render thread; `find` follows the new `ClothLayer::build` |
| tests: `src/seamwright-ui/src/view3d/tests/cloth.rs`, `view3d/tests/pins.rs`, `app/tests/drape.rs`, `app/tests/drape_exit.rs`, `control/tests/wait.rs`, `control/tests/picture.rs` | |
| `docs/superpowers/specs/2026-12-14-threading-design.md` | Record sections |
| `docs/design/ARCHITECTURE.md`, `docs/PLAN.md`, `docs/HISTORY.md`, the render, scene, ui, prof, sim and cmd skills | the closing task |

---

### Task 1: Measure today's cost of a new snapshot on the window thread

Everything later moves this cost, so it is split into its parts and measured first, before any code moves. Today a new snapshot costs the window thread `ClothLayer::build` in the interface pass and `View3dRenderer::upload` in the paint callback's prepare step.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/cloth.rs` (`ClothLayer::build`)
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs` (`View3dRenderer::upload`)
- Modify: `src/seamwright-ui/src/view3d/tests/cloth.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md` (Record)

**Interfaces:**
- Produces scope names. Group `ui`, inside `view3d.scene`: `view3d.cloth_build` around the whole of `ClothLayer::build`, and inside it `view3d.geometry` (`PatternGeometry::build`), `view3d.cloth_lists` (the locked list, the drawn positions, the `SceneCloth` list and the clone returned) and `view3d.pin_places` (`pin_places`, the pin bodies, the markers and the lines); `sim.piece_cloths` (group `sim`) already opens inside it. Group `render`, inside `upload`: `upload.meshes` (`solid_meshes`), `upload.normals` (`cloth_meshes`), `upload.bytes` (every byte vector) and `upload.write` (every `GrowBuffer::write`).

- [ ] **Step 1: Write the scope test**

In `src/seamwright-ui/src/view3d/tests/cloth.rs`, compiled only with the feature (`#[cfg(feature = "profile")]` on the test). Trigger: a selection change rebuilds the 3D scene (`SceneKey` holds the selection), which runs `ClothLayer::build`.

```rust
/// A frame that rebuilds the scene of a piece records the parts of the cloth build one level
/// below the cloth build, which sits one level below the scene scope. Only the lines of the thread
/// that marks the frame are read: tests that run beside this one draw shells of their own.
#[cfg(feature = "profile")]
#[test]
fn a_scene_build_records_the_parts_of_the_cloth_build() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    let session = seamwright_prof::start(seamwright_prof::SessionConfig {
        groups: Some(vec!["ui".to_owned()]),
        ..seamwright_prof::SessionConfig::default()
    });
    seamwright_prof::frame!();
    shell.select(&[piece]);
    let text = session.finish().unwrap();
    let depth = |name: &str| {
        let head = format!("{name} ui ");
        let line = text
            .lines()
            .skip_while(|line| !line.starts_with("# summary"))
            .skip(1)
            .take_while(|line| !line.is_empty() && !line.starts_with("  ["))
            .find(|line| line.trim_start().starts_with(&head))
            .unwrap_or_else(|| panic!("no summary line for {name}"));
        line.len() - line.trim_start().len()
    };
    let scene = depth("view3d.scene");
    assert_eq!(depth("view3d.cloth_build"), scene + 2);
    for part in ["view3d.geometry", "view3d.cloth_lists", "view3d.pin_places"] {
        assert_eq!(depth(part), scene + 4, "{part}");
    }
}
```

- [ ] **Step 2: Run it and see it fail**

Run: `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile a_scene_build_records_the_parts_of_the_cloth_build`
Expected: FAIL with "no summary line for view3d.cloth_build".

- [ ] **Step 3: Open the scopes in `ClothLayer::build`**

Group `crate::prof::UI`. Each part in its own `{ … }` block in today's order; the returned clone of `self.cloths` moves into the `view3d.cloth_lists` block. What the function computes does not change.

- [ ] **Step 4: Open the scopes in `View3dRenderer::upload`**

Group `crate::prof::RENDER`, four blocks one after another inside the existing `upload` scope: `upload.meshes`, `upload.normals`, `upload.bytes` (all seven byte vectors: solid faces, cloth faces, edges, scene lines, gizmo lines, gizmo triangles), then `upload.write` (the seven writes in today's order). The bytes written do not change; the pixel tests in `src/seamwright-render/src/view3d/gpu/tests.rs` guard that and pass before and after.

- [ ] **Step 5: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`, `node scripts/limited-cargo.mjs cargo test -p seamwright-ui`, then the Step 2 command.
Expected: each `test result: ok`, 0 failed.

- [ ] **Step 6: Profile both scenes**

Build: release with the feature `profile` at this commit's code; this build is the "before" build of Task 7. Three runs of each scene, tags `rt-before-small-1` to `-3` and `rt-before-large-1` to `-3`. For each run record, over the span named in the Global Constraints: the processor time other programs used; the frames; the window thread's median work in a frame; each frame over 16.7 ms with the scope that took most of it; the sum and call count of `interface`, `view3d.scene`, `view3d.cloth_build`, `view3d.geometry`, `sim.piece_cloths`, `view3d.cloth_lists`, `view3d.pin_places`, `view3d.prepare`, `upload`, `upload.meshes`, `upload.normals`, `upload.bytes`, `upload.write`, the toolkit's wait for the next screen image (the scope whose name ends in `get_current_texture`) and `solver.step`. The summary must list all four `upload.` scopes; if one is missing, stop and fix Step 4.

- [ ] **Step 7: Append the Record**

Append to `docs/superpowers/specs/2026-12-14-threading-design.md` a subsection `### Before the render thread` under `## Record`: the build, one table per scene with a column per run and a row per number of Step 6, times in milliseconds, then one line per scene giving the mean cost of a new snapshot on the window thread: `(sum(view3d.cloth_build) + sum(upload)) / calls(upload)`.

- [ ] **Step 8: Commit**

```bash
git add src/seamwright-ui/src/view3d/cloth.rs src/seamwright-ui/src/view3d/tests/cloth.rs src/seamwright-render/src/view3d/gpu/mod.rs docs/superpowers/specs/2026-12-14-threading-design.md
git commit -m "Time the parts of the 3D view's cloth build and upload" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: Share the cloth data the window thread describes

The window thread stops copying cloth: a drawn cloth reads its positions through the snapshot's `Arc` or the layer's `Arc` of piece cloths, and its triangles through the mesh's `Arc`. Each part of the scene gets its change number. Drawing is unchanged after this task.

**Files:**
- Modify: `src/seamwright-sim/src/place.rs` (`pin_places`), `src/seamwright-sim/src/place/tests.rs`, `src/seamwright-sim/src/control/tests.rs`
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs`, `src/seamwright-render/src/view3d/mod.rs`, `src/seamwright-render/src/view3d/gpu/tests.rs`
- Modify: `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/cloth.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/control/find.rs`
- Modify tests: `src/seamwright-ui/src/view3d/tests/cloth.rs`, `src/seamwright-ui/src/view3d/tests/pins.rs`, `src/seamwright-ui/src/app/tests/drape.rs`, `src/seamwright-ui/src/app/tests/drape_exit.rs`

**Interfaces:**
- Produces in `seamwright_sim`: `pub fn pin_places(document: &Document, cloths: &[PieceCloth], positions: &[&[DVec3]]) -> Vec<PlacedPin>`, where `positions[i]` are the drawn world positions in millimetres of `cloths[i]` (one per mesh vertex); `PieceCloth::positions` is no longer read by it.
- Produces in `seamwright_render::view3d`: `pub type SharedPositions = Arc<dyn AsRef<[DVec3]> + Send + Sync>`; `pub type SharedTriangles = Arc<dyn AsRef<[[u32; 3]]> + Send + Sync>`; `#[derive(Clone)] pub struct SceneCloth { pub positions: SharedPositions, pub positions_change: u64, pub triangles: SharedTriangles, pub mesh_change: u64, pub selected: bool }` with a hand-written `Debug` (counts and numbers) and `pub fn positions(&self) -> &[DVec3]`, `pub fn triangles(&self) -> &[[u32; 3]]`; `View3dScene` gains `pub solids_change: u64` (0 in `Default`) and derives `Clone, Debug` only. A change number is the same for the same data and differs once the data changes; a reader compares numbers, never data.
- Produces in `seamwright-ui`: `fn next_number() -> u64` in `view3d/mod.rs` (one process-wide `AtomicU64` starting at 1; it takes the place of `GENERATION` in `view.rs` and gives scene generations and change numbers); `ClothLayer::build(&mut self, (handle, document): (u64, &Document), selection: &Selection, snapshot: Option<&Arc<Snapshot>>) -> (Vec<SceneCloth>, Vec<ScenePin>, Vec<SceneLine>)` where `handle` is `DocumentHandle::raw`; field `Built::change: u64` in `view.rs`, given `next_number()` whenever `follow_document` builds a `Built`, and written to `View3dScene::solids_change` by `refresh_scene`.

- [ ] **Step 1: Write the positions test of `pin_places`**

In `src/seamwright-sim/src/place/tests.rs`. Trigger: while a run is on, the 3D view places pins over the snapshot's positions, which differ from the ones the document stores.

```rust
#[test]
fn a_pin_is_placed_over_the_positions_it_is_given() {
    let mut session = session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    add_pin(&mut session, piece, DVec2::ZERO, None, dvec3(10.0, 50.0, 20.0));
    let cloths = cloths_of(&session);
    let lifted: Vec<DVec3> = cloths[0].positions.iter().map(|p| *p + dvec3(0.0, 100.0, 0.0)).collect();
    let placed = pin_places(document(&session), &cloths, &[lifted.as_slice()]);
    let held = cloths[0].mesh.vertices.iter().position(|v| *v == DVec2::ZERO).unwrap();
    assert_eq!(placed[0].spot, lifted[held]);
}
```

Add `fn stored(cloths: &[PieceCloth]) -> Vec<&[DVec3]>` (each cloth's own positions) to the file and pass `&stored(&cloths)` at every existing call; do the same in `src/seamwright-sim/src/control/tests.rs`.

- [ ] **Step 2: Run it and see it fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim place`
Expected: compile error, `pin_places` takes 2 arguments.

- [ ] **Step 3: Give `pin_places` the positions**

Both reads of `cloths[..].positions` in `pin_places` read `positions[..]` instead; update its doc and example. Run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`; expected `test result: ok`, 0 failed.

- [ ] **Step 4: Write the sharing and numbering tests in the interface crate**

In `src/seamwright-ui/src/view3d/tests/cloth.rs`; `a_snapshot_of_another_mesh_is_not_drawn` changes only to the new `build` arguments (`(1, document)` and `Some(&Arc::new(snapshot(..)))`) and to `positions()`.

Triggers: `ClothLayer::build` clones a snapshot's positions into each drawn cloth today (read in the code); a camera change rebuilds the scene because `DrawKey` holds the camera, and the paint callback then uploads every buffer, solids and cloth included (read in `View3dCallback::prepare`).

```rust
/// A running cloth is drawn from the snapshot's own positions, not a copy of them.
#[test]
fn a_running_piece_is_drawn_from_the_snapshots_positions() {
    // The body of a_running_piece_is_drawn_at_its_snapshot_positions, ending with:
    assert_eq!(drawn.positions().as_ptr(), snapshot.pieces[0].1.as_ptr());
    assert_ne!(drawn.positions(), flat.as_slice());
}

/// A camera change rebuilds the scene and keeps the numbers of the solids and of the cloth.
#[test]
fn a_camera_change_keeps_the_numbers_of_the_solids_and_the_cloth() {
    let mut shell = shell_with_piece();
    super::picking::add(&mut shell, "cube", dvec3(400.0, 0.0, 0.0), None);
    let before = shell.app().view3d_drawn().unwrap().0;
    let middle = shell.app().view3d_rect().unwrap().center();
    shell.wheel_view3d(middle, 100.0);
    let after = shell.app().view3d_drawn().unwrap().0;
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(after.solids_change, before.solids_change);
    assert_eq!(after.cloths[0].positions_change, before.cloths[0].positions_change);
    assert_eq!(after.cloths[0].mesh_change, before.cloths[0].mesh_change);
}

/// A new snapshot gives the drawn cloth a new positions number and keeps its mesh number; the
/// same snapshot again keeps both.
#[test]
fn a_new_snapshot_changes_only_the_positions_number() {
    // Layer, document, piece and the snapshot closure as in a_snapshot_of_another_mesh_is_not_drawn.
    let first = Arc::new(snapshot(lifted.clone()));
    let (a, ..) = layer.build((1, document), &nobody, Some(&first));
    let (b, ..) = layer.build((1, document), &nobody, Some(&first));
    let (c, ..) = layer.build((1, document), &nobody, Some(&Arc::new(snapshot(lifted))));
    assert_eq!((b[0].positions_change, b[0].mesh_change), (a[0].positions_change, a[0].mesh_change));
    assert_ne!(c[0].positions_change, a[0].positions_change);
    assert_eq!(c[0].mesh_change, a[0].mesh_change);
}

/// The layer builds afresh for another document handle at the same revision.
#[test]
fn another_document_at_the_same_revision_is_built_afresh() {
    // Layer, document and nobody as above, no snapshot.
    let (a, ..) = layer.build((1, document), &nobody, None);
    let (b, ..) = layer.build((2, document), &nobody, None);
    assert_ne!(b[0].positions_change, a[0].positions_change);
}
```

`a_running_piece_is_drawn_from_the_snapshots_positions` replaces `a_running_piece_is_drawn_at_its_snapshot_positions` (its body kept, `flat` held as `drawn_cloths(&shell)[0].positions().to_vec()`, `drawn` as the `SceneCloth` itself). Every other reader of `SceneCloth::positions` or `SceneCloth::triangles` in the listed test files calls the methods.

- [ ] **Step 5: Run them and see them fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui view3d`
Expected: compile errors: `build` takes three arguments, no method `positions`, no field `solids_change`.

- [ ] **Step 6: Share the cloth data in the render crate's scene types**

In `src/seamwright-render/src/view3d/gpu/mod.rs`: the types of the Interfaces block; `cloth_meshes` reads `cloth.positions()` and `cloth.triangles()`; export the two type aliases from `view3d/mod.rs`. `square_cloth` in the gpu tests builds its cloth with `Arc::new(vec![..])` and the numbers 1 and 1.

- [ ] **Step 7: Keep the piece cloths per document in `ClothLayer`**

Fields: `meshes: FlatMeshes`; `built_from: Option<(u64, u64)>` (handle and revision the pieces were built from); `pieces: Arc<Vec<PieceCloth>>`; `mesh_changes: Vec<u64>` (one per piece); `source: Option<Arc<Snapshot>>` and `positions_change: u64`; `locked`, `cloths` and `pins` as today; `meshes_built` goes (the meshes are in `pieces`).

`build`:
1. When `(handle, document.revision())` differs from `built_from`: build the geometry and `piece_cloths` as today into a new `pieces`; a piece keeps its mesh number when the old `pieces` had the same piece with an `Arc::ptr_eq` mesh, else it takes `next_number()`; `positions_change` takes `next_number()`; recompute `locked`.
2. When the snapshot differs from `source` (one is `None` and the other not, or not `Arc::ptr_eq`): store it and give `positions_change` `next_number()`.
3. Each drawn cloth: positions from the snapshot entry with the piece's id and the mesh's vertex count, else the stored positions, as a private `enum DrawnPositions { Snapshot(Arc<Snapshot>, usize), Stored(Arc<Vec<PieceCloth>>, usize) }` (index into `Snapshot::pieces` or into `pieces`) that implements `AsRef<[DVec3]>`; triangles as a private `struct MeshTriangles(Arc<PieceMesh>)` that implements `AsRef<[[u32; 3]]>`; `selected` as today.
4. Pins: `pin_places(document, &self.pieces, &drawn)` with `drawn` the positions of step 3 as slices.

Keep the Task 1 scopes on the work they time (`view3d.geometry` now opens only when step 1 runs). The picking methods read `positions()`, `triangles()` and the meshes in `pieces`. `control/find.rs` passes `(handle.raw(), document)` and `snapshot.as_ref()`; `View3dView::refresh_scene` passes the active handle's `raw()`.

- [ ] **Step 8: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`, `... -p seamwright-sim`, `... -p seamwright-ui`.
Expected: each `test result: ok`, 0 failed; no test edited beyond the argument, method and helper changes this task names.

- [ ] **Step 9: Commit**

```bash
git add src/seamwright-sim/src/place.rs src/seamwright-sim/src/place/tests.rs src/seamwright-sim/src/control/tests.rs src/seamwright-render/src/view3d src/seamwright-ui/src/view3d src/seamwright-ui/src/control/find.rs src/seamwright-ui/src/app/tests/drape.rs src/seamwright-ui/src/app/tests/drape_exit.rs
git commit -m "Describe the 3D scene from shared cloth data with change numbers" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: Prepare scenes into sets of buffers, cloth drawn indexed

The work a render thread will own is built and used first on the window thread, inside the paint callback's prepare step, so the program keeps working and the drawing tests prove the pixels did not change. A `ScenePreparer` brings a set of buffers up to a scene, writing only the parts whose numbers changed; the renderer keeps only the small things.

**Files:**
- Create: `src/seamwright-render/src/view3d/gpu/buffers.rs`, `src/seamwright-render/src/view3d/gpu/buffers/tests.rs`
- Modify: `src/seamwright-render/src/view3d/gpu/mod.rs`, `src/seamwright-render/src/view3d/gpu/tests.rs`, `src/seamwright-render/src/view3d/mod.rs`, `src/seamwright-render/src/canvas/gpu/mod.rs`
- Modify: `src/seamwright-ui/src/view3d/paint.rs`

**Interfaces:**
- Consumes: Task 2's `SceneCloth` and `View3dScene::solids_change`.
- Produces:
  - `GrowBuffer::with_usage(label: &'static str, stride: u64, usage: wgpu::BufferUsages) -> GrowBuffer`; `GrowBuffer::new` keeps `VERTEX | COPY_DST`; `COPY_DST` is added to any usage given.
  - In `buffers.rs` (a child module of `view3d::gpu`, so it uses the private helpers there): `const INDEX_STRIDE: u64 = 4`; `fn cloth_vertex_bytes(positions: &[DVec3], triangles: &[[u32; 3]], colour: [f32; 3]) -> Vec<u8>` (28 bytes per mesh vertex in vertex order: position, normal, colour; the normal is today's area-weighted sum in triangle order, normalised with `normalize_or_zero`); `fn triangle_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8>` (the corners as `u32`, native endianness); `fn edge_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8>` (per triangle the pairs (0, 1), (1, 2), (2, 0), today's edge order).
  - `pub struct SceneBuffers`, fields `pub(crate)` or private: `display: DisplayMode`, `solids_change: Option<u64>`, `solids: GrowBuffer` (faces, 28-byte vertices), `solid_wires: GrowBuffer` (edges, 16-byte vertices), `cloths: Vec<ClothBuffers>`; `pub(crate) fn SceneBuffers::new() -> SceneBuffers` (creates no GPU object); `#[cfg(test)] pub(crate) fn numbers(&self) -> (Option<u64>, Vec<(Option<u64>, Option<u64>, bool)>)` (the solids number, then per cloth its mesh number, positions number and selected flag).
  - `struct ClothBuffers { mesh_change: Option<u64>, positions_change: Option<u64>, selected: bool, vertices: GrowBuffer, triangles: GrowBuffer, edges: GrowBuffer }` (vertices with `SOLID_STRIDE` and usage `VERTEX`; the two index buffers with `INDEX_STRIDE` and usage `INDEX`).
  - `pub struct ScenePreparer` with `pub fn new() -> ScenePreparer` (and `Default`), `pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &View3dScene) -> Arc<SceneBuffers>` and `#[cfg(test)] pub(crate) fn set_count(&self) -> usize`.
  - `View3dRenderer`: `pub fn upload_overlay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &View3dScene)` (pin markers as faces, or as edges for wireframe display, the scene lines and the gizmo; it records `scene.display` for the markers); `pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>)`; `#[cfg(feature = "profile")] pub fn paint_timed(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>, timer: &GpuTimer)`; `upload` is removed; new private field `cloth_wire_pipeline` (line list over 28-byte vertices, `solid_vs` with `shaded_fs`, depth test `Less` with writes, as the wire pipeline); the solid, cloth and wire buffers move to `SceneBuffers`; new fields `pins` (28-byte faces) and `pin_wires` (16-byte edges).
  - Scope names (group `render`): `render.scene` around a call of `prepare` that writes, inside it `render.solids` and `render.cloth`, and inside `render.cloth` the blocks `cloth.indices`, `cloth.vertices` (the byte vectors of every cloth whose vertices are rewritten, collected before any write) and `cloth.write`; `upload.overlay` around `upload_overlay`.

- [ ] **Step 1: Write the byte and recycling tests**

Create `buffers/tests.rs` (module doc: the cloth vertex and index bytes against today's triangle list, and the recycling of sets). Triggers: today's cloth triangle list repeats a vertex's 28 bytes at every corner of it (read in `solid_bytes`); a set the paint callback holds is drawn in the frame after the hand-over (the spec's "can be one frame older").

Helpers: `fn bumpy_grid(n: u32) -> (Vec<DVec3>, Vec<[u32; 3]>)`: vertex `r * n + c` at `dvec3(10.0 * c, ((7 * (r * n + c)) % 13) as f64, 10.0 * r)` millimetres, two triangles per cell `[v, v + 1, v + n + 1]` and `[v, v + n + 1, v + n]`; `fn corner_bytes_oracle(positions, triangles, colour) -> Vec<u8>`: the body of `cloth_meshes` as it stands before this task for one cloth, passed to `solid_bytes`; `fn cloth(mesh: u64, positions: u64, selected: bool) -> SceneCloth` (the square of `square_cloth` in the gpu tests); `fn scene(solids_change: u64, cloths: Vec<SceneCloth>) -> View3dScene` (one 200 mm cube, the rest default).

```rust
#[test]
fn cloth_vertex_bytes_match_the_corner_bytes_of_the_triangle_list() {
    let (positions, triangles) = bumpy_grid(30);
    let vertices = cloth_vertex_bytes(&positions, &triangles, CLOTH_COLOUR);
    let corners = corner_bytes_oracle(&positions, &triangles, CLOTH_COLOUR);
    assert_eq!(vertices.len(), positions.len() * 28);
    for (corner, index) in triangles.iter().flatten().enumerate() {
        let i = *index as usize;
        assert_eq!(vertices[i * 28..i * 28 + 28], corners[corner * 28..corner * 28 + 28], "corner {corner}");
    }
}

#[test]
fn the_index_lists_follow_the_triangles() {
    let triangles = [[0, 1, 2], [0, 2, 3]];
    let words = |bytes: Vec<u8>| -> Vec<u32> {
        bytes.chunks(4).map(|b| u32::from_ne_bytes(b.try_into().unwrap())).collect()
    };
    assert_eq!(words(triangle_index_bytes(&triangles)), [0, 1, 2, 0, 2, 3]);
    assert_eq!(words(edge_index_bytes(&triangles)), [0, 1, 1, 2, 2, 0, 0, 2, 2, 3, 3, 0]);
}

#[test]
fn a_scene_that_changes_only_small_things_keeps_its_set() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let first = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 1, false)]));
    let mut moved = scene(1, vec![cloth(1, 1, false)]);
    moved.lines.push(SceneLine { from: DVec3::ZERO, to: DVec3::X });
    moved.pins.push(ScenePin { at: DVec3::Y, selected: false });
    let second = preparer.prepare(&device, &queue, &moved);
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(preparer.set_count(), 1);
}

#[test]
fn a_held_set_is_not_written_again() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let first = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 1, false)]));
    let second = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 2, false)]));
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(first.numbers(), (Some(1), vec![(Some(1), Some(1), false)]));
    assert_eq!(second.numbers(), (Some(1), vec![(Some(1), Some(2), false)]));
}

#[test]
fn a_set_nothing_holds_is_written_again() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    for positions in 1..=5 {
        drop(preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, positions, false)])));
    }
    assert_eq!(preparer.set_count(), 1);
}

#[test]
fn a_recycled_set_is_brought_up_to_every_part_of_the_scene() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let held = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 1, false), cloth(2, 1, false)]));
    let newest = preparer.prepare(&device, &queue, &scene(2, vec![cloth(3, 2, true)]));
    drop(held);
    let third = preparer.prepare(&device, &queue, &scene(3, vec![cloth(4, 3, false)]));
    assert_eq!(preparer.set_count(), 2);
    assert!(!Arc::ptr_eq(&third, &newest));
    assert_eq!(third.numbers(), (Some(3), vec![(Some(4), Some(3), false)]));
}
```

- [ ] **Step 2: Run them and see them fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render buffers`
Expected: compile errors: no module `buffers`, no `ScenePreparer`.

- [ ] **Step 3: Implement the bytes, `SceneBuffers`, `ScenePreparer` and `GrowBuffer::with_usage`**

`ScenePreparer` holds `sets: Vec<Arc<SceneBuffers>>` and `newest: Option<usize>` (an index, so the preparer holds each set once and `Arc::get_mut` tells whether anything else holds it). `prepare`:
1. When the newest set holds every number of `scene` (the solids number, the cloth count, and per cloth its mesh number, positions number and `selected`), return a clone of it and write nothing.
2. Otherwise take the first set `Arc::get_mut` gives, the newest first, then the others in the order they were made; make a new one when every set is held.
3. Bring it to `scene`: when its solids number differs, mesh the solids with `solid_meshes` (solids only; pins go to the overlay) and write faces or, for wireframe display, edges (the other buffer is written empty), and record `display`; resize `cloths` to the scene's count; per cloth, write the two index buffers when its mesh number differs, and its vertex bytes (selected colour as today) when its mesh number, positions number or `selected` differs; record the numbers.
4. Make it the newest and return a clone.

Split `solid_meshes` into the solids part and a `pin_meshes` for the overlay. `paint` with `Some(set)` draws, in today's order: the set's solid faces and the overlay's pin faces; for lit or shaded display each cloth's vertex buffer through its triangle index buffer (`draw_indexed`, `IndexFormat::Uint32`); then the set's solid edges, the overlay's pin edges, for wireframe display each cloth's edge index buffer through `cloth_wire_pipeline`, the scene lines and the grid; then the gizmo. With `None` it draws the overlay, the grid and the gizmo. `paint_timed` keeps its five GPU scopes over the same draws. `cloth_meshes` goes: only the test oracle keeps its body.

- [ ] **Step 4: Draw the pixel tests through a preparer**

In `src/seamwright-render/src/view3d/gpu/tests.rs`, `render_on` makes a `ScenePreparer::new()` for each scene (so scenes with equal numbers are still written), calls `prepare` and `upload_overlay` in place of `upload`, and `paint(&mut pass, Some(&set))`. No test's assertions change: every pixel test passing is the check that the drawing did not change.

- [ ] **Step 5: The paint callback prepares on the window thread**

In `src/seamwright-ui/src/view3d/paint.rs`: `Slot` gains `preparer: ScenePreparer` and `buffers: Option<Arc<SceneBuffers>>`; when the generation is new, `prepare` sets `buffers` from `preparer.prepare` and calls `upload_overlay`; `paint` passes `slot.buffers.as_deref()` to `paint` or `paint_timed`.

- [ ] **Step 6: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`, `... -p seamwright-ui`, and `node scripts/limited-cargo.mjs cargo test --all --features seamwright/profile view3d`.
Expected: each `test result: ok`, 0 failed, the 16 tests of `view3d/gpu/tests.rs` unchanged but `render_on` and `square_cloth`.

- [ ] **Step 7: Commit**

```bash
git add src/seamwright-render/src/view3d src/seamwright-render/src/canvas/gpu/mod.rs src/seamwright-ui/src/view3d/paint.rs
git commit -m "Prepare 3D scenes into recycled buffer sets and draw cloth indexed" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 4: The render thread

The thread and its two slots, in the render crate, with no window code. Nothing starts it yet.

**Files:**
- Create: `src/seamwright-render/src/view3d/thread.rs`, `src/seamwright-render/src/view3d/thread/tests.rs`
- Modify: `src/seamwright-render/src/view3d/mod.rs` (`mod thread; pub use thread::{RenderLink, RenderThread};`)

**Interfaces:**
- Consumes: Task 3's `ScenePreparer`, `SceneBuffers::new`, `SceneBuffers::numbers`.
- Produces:
  - `const THREAD_NAME: &str = "seamwright-render"`.
  - Private `struct Inbox { scene: Option<(u64, Arc<View3dScene>)>, handed: u64, published: u64, stop: bool }` and `struct Shared { inbox: Mutex<Inbox>, wake: Condvar, newest: Mutex<Option<Arc<SceneBuffers>>> }` with `fn new() -> Shared`, `fn hand_over(&self, scene: Arc<View3dScene>)` (counts it in `handed` and replaces a scene not yet taken), `fn take(&self) -> Option<(u64, Arc<View3dScene>)>` (waits for a scene; `None` once `stop` is set), `fn publish(&self, number: u64, set: Arc<SceneBuffers>)` (stores the set, then sets `published` to `number`), `fn caught_up(&self) -> bool` (`published >= handed`).
  - `pub struct RenderThread { shared: Arc<Shared>, thread: Option<JoinHandle<()>> }`: `pub fn start(device: wgpu::Device, queue: wgpu::Queue, repaint: Arc<dyn Fn() + Send + Sync>) -> RenderThread` (spawns `THREAD_NAME`; the loop takes a scene, runs `ScenePreparer::prepare` with no lock held, publishes, calls `repaint`); `pub fn link(&self) -> RenderLink`; `Drop` sets `stop`, wakes the thread, joins it and resumes its panic unless this thread is already unwinding (as `Worker::finish` does).
  - `#[derive(Clone)] pub struct RenderLink { shared: Arc<Shared> }` with a hand-written `Debug` and `pub fn hand_over(&self, scene: Arc<View3dScene>)`, `pub fn latest(&self) -> Option<Arc<SceneBuffers>>`, `pub fn caught_up(&self) -> bool` (true when the newest published set was made from the newest scene handed over, and when none was handed).

- [ ] **Step 1: Write the tests**

Triggers: the window hands over scenes faster than one is prepared while a run is on (a snapshot every frame; `render.scene` is measured in Task 5); the window closes while the thread prepares (an exit at any moment).

```rust
#[test]
fn a_newer_scene_replaces_one_not_yet_taken() {
    let shared = Shared::new();
    shared.hand_over(Arc::new(View3dScene { solids_change: 1, ..View3dScene::default() }));
    shared.hand_over(Arc::new(View3dScene { solids_change: 2, ..View3dScene::default() }));
    let (number, scene) = shared.take().unwrap();
    assert_eq!((number, scene.solids_change), (2, 2));
    assert!(!shared.caught_up());
    shared.publish(number, Arc::new(SceneBuffers::new()));
    assert!(shared.caught_up());
}

#[test]
fn the_render_thread_publishes_the_scene_handed_over() {
    let (device, queue) = gpu_device();
    let repaints = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&repaints);
    let thread = RenderThread::start(device, queue, Arc::new(move || { count.fetch_add(1, Ordering::SeqCst); }));
    let link = thread.link();
    assert!(link.caught_up());
    link.hand_over(Arc::new(scene_with_cloth(7, 9)));
    wait_until_caught_up(&link);
    assert_eq!(link.latest().unwrap().numbers(), (Some(7), vec![(Some(9), Some(9), false)]));
    assert!(repaints.load(Ordering::SeqCst) >= 1);
}

#[test]
fn dropping_the_render_thread_ends_it() {
    let (device, queue) = gpu_device();
    let thread = RenderThread::start(device, queue, Arc::new(|| {}));
    let link = thread.link();
    link.hand_over(Arc::new(scene_with_cloth(1, 1)));
    drop(thread);
    assert!(link.latest().is_none() || link.caught_up());
}
```

Helpers in the test file: `fn scene_with_cloth(solids_change: u64, cloth_numbers: u64) -> View3dScene` (one cube and the square cloth of the gpu tests with mesh and positions numbers `cloth_numbers`); `fn wait_until_caught_up(link: &RenderLink)` (polls every millisecond, panics with "the render thread did not publish within 10 s"). The last assertion holds whether the thread took the scene before the stop or not; the test fails by hanging if the join does not return.

- [ ] **Step 2: Run them and see them fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render thread`
Expected: compile error, no module `thread`.

- [ ] **Step 3: Implement `thread.rs`**

Module doc: the thread that prepares the 3D view's buffers; one value in, one value out; a newer scene replaces one not taken; the thread holds no lock while it prepares; it reads no document. Scopes: the thread's loop opens none of its own; `prepare` opens `render.scene` (Task 3).

- [ ] **Step 4: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`
Expected: `test result: ok`, 0 failed.

- [ ] **Step 5: Commit**

```bash
git add src/seamwright-render/src/view3d/thread.rs src/seamwright-render/src/view3d/thread/tests.rs src/seamwright-render/src/view3d/mod.rs
git commit -m "Add the render thread that prepares 3D scenes into buffer sets" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 5: Start the render thread with the window, and make the control layer wait for it

The window starts the thread when it has a GPU, the 3D view hands each new scene to it, and the paint callback draws the newest set. A wait for the drawn input and a picture wait until the render thread has published every scene handed over before them, so an agent or a test never reads a picture older than its request.

**Files:**
- Modify: `src/seamwright-ui/src/app.rs` (`run`, `ShellWindow`, `ShellApp::serve_control`)
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`State`, `View3dShared`), `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/paint.rs`
- Modify: `src/seamwright-ui/src/control/input.rs` (`Driver::serve`, `Driver::advance_others`), `src/seamwright-ui/src/control/picture.rs` (`Taking`), `src/seamwright-ui/src/control/mod.rs` (`Service::serve`)
- Modify tests: `src/seamwright-ui/src/control/tests/wait.rs`, `src/seamwright-ui/src/control/tests/picture.rs`

**Interfaces:**
- Consumes: Task 4's `RenderThread` and `RenderLink`.
- Produces: `State::render: Option<RenderLink>` and `#[cfg(test)] State::held: bool`; `View3dShared::set_render(&self, link: Option<RenderLink>)`, `View3dShared::render(&self) -> Option<RenderLink>`, `View3dShared::scene_ready(&self) -> bool` (true with no link, else `link.caught_up()`; false while `held`), `#[cfg(test)] View3dShared::hold_scene(&self, held: bool)` (stands in for a render thread that has not published, since the window tests have no GPU); field `ShellWindow::render: Option<RenderThread>` (dropping the window ends and joins the thread); `Driver::serve(&mut self, ctx: &egui::Context, strings: &Strings, service_busy: bool, scene_ready: bool)`; `Taking` gains `asked: bool`, `poll` takes `&mut self`, and `#[cfg(test)] pub(super) fn asked(&self) -> bool`.

- [ ] **Step 1: Start the thread and hand scenes over**

1. In `run`'s creator closure, after `gpu::attach`: with a render state, `RenderThread::start(state.device.clone(), state.queue.clone(), repaint)` where `repaint` calls `request_repaint` on a clone of the creation context's egui context; `app.view3d.set_render(render.as_ref().map(RenderThread::link))`; the thread goes into `ShellWindow::render`.
2. `View3dView::refresh_scene` hands each scene it builds to `self.shared.render()`, when there is one, right after building it (open point 1).
3. `paint_gpu` takes the `RenderLink`; `View3dView::ui` adds the callback only when the link exists (it exists whenever the window has a render state). `Slot` drops `preparer`; `prepare` uploads the overlay when the generation is new and sets `slot.buffers = self.link.latest()` on every call (open point 8).

- [ ] **Step 2: Run the program once and read the hand-over in a profile**

The calling session builds release with the feature `profile` and profiles the large scene once (tag `render-thread-large`). Expected: `render.scene` spans under `[seamwright-render]` and none on the window thread; the cloth falls and drapes on screen as before. Record for three frames that hand over a scene the end of their `view3d.prepare` span and the end of the `render.scene` span of the scene they handed. That a set is published after the frame that handed its scene has drawn is the trigger of the wait tests below; if every set is published before that frame's prepare step, stop and report it with the times.

- [ ] **Step 3: Write the wait tests**

In `src/seamwright-ui/src/control/tests/wait.rs` (add `fn drawn(limit_s: f64) -> ControlRequest { ControlRequest::Wait { until: WaitUntil::InputDrawn, limit_s } }` to the file):

```rust
#[test]
fn a_drawn_wait_waits_for_the_3d_scene_to_be_published() {
    let mut shell = Shell::start();
    shell.app().view3d().hold_scene(true);
    let waiting = begin(&shell, drawn(600.0));
    for _ in 0..10 {
        shell.frame();
    }
    assert!(waiting.lock().unwrap().is_none());
    shell.app().view3d().hold_scene(false);
    assert_eq!(finish(&mut shell, &waiting), Ok(ControlAnswer::Waited { reached: true }));
}

#[test]
fn a_drawn_wait_for_a_scene_never_published_ends_at_its_limit() {
    let mut shell = Shell::start();
    shell.app().view3d().hold_scene(true);
    assert_eq!(call(&mut shell, drawn(0.01)), Ok(ControlAnswer::Waited { reached: false }));
}
```

In `src/seamwright-ui/src/control/tests/picture.rs`:

```rust
#[test]
fn a_picture_is_asked_for_once_the_3d_scene_is_published() {
    let shell = Shell::start();
    shell.app().view3d().hold_scene(true);
    let mut taking = Taking::start(&shell.context(), shell.app(), None, 0.0).unwrap();
    assert!(taking.poll(&shell.context(), shell.app(), 0.1).is_none());
    assert!(!taking.asked());
    shell.app().view3d().hold_scene(false);
    assert!(taking.poll(&shell.context(), shell.app(), 0.2).is_none());
    assert!(taking.asked());
}
```

- [ ] **Step 4: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui control::tests`
Expected: compile errors: no method `hold_scene`, no method `asked`.

- [ ] **Step 5: Wait for the render thread**

`ShellApp::serve_control` passes `self.view3d.scene_ready()` to `Driver::serve`, which passes it to `advance_others`: `Other::Drawn` answers `reached: true` only when `answered >= target` and the scene is ready; at its deadline it answers `reached: false` as today. `Taking::start` no longer asks for the screenshot; `poll` asks for it (`ctx.request_screenshot`, as `start` does today) on the first call that finds `app.view3d().scene_ready()`, and refuses at the deadline as today whether it asked or not. `Service::serve` polls its pictures by `&mut`. Update the doc comments of `Other::Drawn` and `Taking` to say they wait for the 3D view's render thread.

- [ ] **Step 6: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui` and `node scripts/limited-cargo.mjs cargo test -p seamwright-render`
Expected: both `test result: ok`, 0 failed (`a_picture_that_cannot_be_drawn_is_refused` included).

- [ ] **Step 7: Profile both scenes with one thread's vertex loop**

Tags `rt-one-small-1` to `-3` and `rt-one-large-1` to `-3`; this build is the "one thread" build of Task 6. Record per run, over the span: the processor time other programs used; sum and calls of `render.scene`, `render.solids`, `render.cloth`, `cloth.indices`, `cloth.vertices`, `cloth.write`, `view3d.scene`, `view3d.cloth_build`, `view3d.prepare`, `upload.overlay`, `interface`, `solver.step`; the window thread's median work in a frame.

- [ ] **Step 8: Commit**

```bash
git add src/seamwright-ui/src/app.rs src/seamwright-ui/src/view3d src/seamwright-ui/src/control
git commit -m "Start the render thread with the window and wait for it in the control layer" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 6: The cloth vertex loop in tasks, kept only if it gains

The spec splits the vertex data into tasks by piece and by chunk of vertices. A loop moved into tasks is kept only if a profile shows it no slower than on one thread, so this task builds the tasks, sizes them, compares them with Task 5's one-thread build and keeps or reverts them.

**Files:**
- Modify: `Cargo.toml` (no change: `rayon` is in `[workspace.dependencies]`), `src/seamwright-render/Cargo.toml`, `Cargo.lock`
- Modify: `src/seamwright-render/src/view3d/gpu/buffers.rs`, `src/seamwright-render/src/view3d/gpu/buffers/tests.rs`, `src/seamwright-render/src/fixtures.rs`
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md` (Record)

**Interfaces:**
- Consumes: Task 3's `cloth_vertex_bytes` and the `cloth.vertices` block of `ScenePreparer::prepare`.
- Produces: `struct VertexTriangles { start: Vec<u32>, triangles: Vec<u32> }` (for vertex v, `triangles[start[v]..start[v + 1]]` lists one entry per corner at v, in triangle order, so a triangle with a repeated corner is listed twice) and `fn vertex_triangles(vertex_count: usize, triangles: &[[u32; 3]]) -> VertexTriangles`; `ScenePreparer` keeps one `(u64, VertexTriangles)` per cloth slot, rebuilt when the slot's mesh number differs; `fn cloth_vertex_bytes(positions: &[DVec3], triangles: &[[u32; 3]], around: &VertexTriangles, colour: [f32; 3]) -> Vec<u8>`; `const ITEMS_PER_TASK: usize = 1024` (the fewest triangles or vertices a task gets; Step 6 measures it); in `fixtures.rs`: `pub(crate) const POOL_THREADS: [usize; 3] = [1, 2, 7]` and `pub(crate) fn in_pools<R: Send>(run: impl Fn() -> R + Send + Sync) -> Vec<R>`, a copy of `seamwright-sim`'s (open point 6).

- [ ] **Step 1: Write the pool test**

Trigger: the large scene's 6,780 vertices are split into chunks only above `ITEMS_PER_TASK`, so the test mesh is larger than seven chunks.

```rust
#[test]
fn cloth_vertex_bytes_are_the_same_in_pools_of_one_two_and_seven_threads() {
    let (positions, triangles) = bumpy_grid(200);
    let around = vertex_triangles(positions.len(), &triangles);
    let runs = in_pools(|| cloth_vertex_bytes(&positions, &triangles, &around, CLOTH_COLOUR));
    assert!(runs.iter().all(|run| *run == runs[0]));
}
```

`cloth_vertex_bytes_match_the_corner_bytes_of_the_triangle_list` passes `&vertex_triangles(positions.len(), &triangles)` as its new argument and keeps its assertions: it is the check that the gathered normals have today's bits.

- [ ] **Step 2: Run it and see it fail to compile**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render buffers`
Expected: compile error, unresolved `in_pools` and `vertex_triangles`.

- [ ] **Step 3: Split the loop into tasks**

`rayon = { workspace = true }` in `src/seamwright-render/Cargo.toml`; run `pnpm lint:crate-deps`. In `cloth_vertex_bytes`: the area normal of each triangle into its own slot (`par_iter().with_min_len(ITEMS_PER_TASK)`, collected in order); then each vertex's 28 bytes into its own slot (`par_chunks_mut(28).enumerate().with_min_len(ITEMS_PER_TASK)`), its normal the sum of its listed triangles' normals in list order from `DVec3::ZERO`, which adds today's terms in today's order. In the `cloth.vertices` block the cloths are mapped with an indexed parallel iterator, so pieces run side by side; the writes stay on the render thread in `cloth.write`. No scope opens inside a task.

- [ ] **Step 4: Run the tests**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`
Expected: `test result: ok`, 0 failed.

- [ ] **Step 5: Commit**

```bash
git add Cargo.lock src/seamwright-render/Cargo.toml src/seamwright-render/src/view3d/gpu/buffers.rs src/seamwright-render/src/view3d/gpu/buffers/tests.rs src/seamwright-render/src/fixtures.rs
git commit -m "Compute the cloth vertex data in tasks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

- [ ] **Step 6: Size the tasks**

For each of 256, 1,024 and 4,096: set `ITEMS_PER_TASK`, build, three runs of the large scene and three of the small (tags `items-<size>-large-<n>`, `items-<size>-small-<n>`). Record the mean of `cloth.vertices` a call. Set the constant to the size with the lowest mean in the large scene; its doc comment states the three means in milliseconds and the scene.

- [ ] **Step 7: Compare with one thread and decide**

Run the Task 5 build ("one thread") and this build in turn, three runs of each scene each (tags `vertex-one-<scene>-<n>` and `vertex-tasks-<scene>-<n>`), with the other programs' processor time beside each run. Record over the span the sum and calls of `cloth.vertices`, `render.scene` and `solver.step`. Kept when, in both scenes, the mean over the runs of `sum(cloth.vertices) / calls(cloth.vertices)` of the tasks build is at most the one-thread build's, and the mean `solver.step` sum of the tasks build is at most the largest `solver.step` sum of the one-thread runs (the render tasks share the pool with the solver).

Append `### The cloth vertex loop in tasks` to the Record: the Step 6 table, the size, the Step 7 table and "kept" or "reverted".
- Kept: commit the constant and the Record (`git commit -m "Size the tasks of the cloth vertex loop by profile"` with the trailer line).
- Not kept: `git revert --no-edit HEAD` (the Step 5 commit; a new commit), then commit the Record with `git commit -m "Record the cloth vertex loop on one thread against tasks"` and the trailer line. The loop then stays on one thread, and the final report names the spec's words this leaves unmet (open point 7).

---

### Task 7: Close: the comparison profile, documents and skills

**Files:**
- Modify: `docs/superpowers/specs/2026-12-14-threading-design.md`, `docs/design/ARCHITECTURE.md`, `docs/PLAN.md`, `docs/HISTORY.md`
- Modify: `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-scene/SKILL.md`, `.claude/skills/seamwright-codebase-ui/references/view3d.md`, `.claude/skills/seamwright-codebase-ui/references/control-driver.md`, `.claude/skills/seamwright-codebase-prof/SKILL.md`, `.claude/skills/seamwright-codebase-sim/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/references/control-layer.md`, `.claude/skills/seamwright-codebase-scene/references/picking-in-the-3d-view.md`

**Interfaces:**
- Consumes: everything built; the Record.

- [ ] **Step 1: The comparison profile**

The "before" build is Task 1's; the "after" build is the final code. Run them in turn, before, after, before, after, three runs of each scene for each build (tags `rt-cmp-before-<scene>-<n>` and `rt-cmp-after-<scene>-<n>`), the other programs' processor time beside each run. Record per run over the span: frames; the window thread's median work in a frame; each frame over 16.7 ms with the scope that took most of it; the sum and calls of `interface`, `view3d.scene`, `view3d.cloth_build`, `view3d.prepare` and `solver.step` in both builds; `upload` in the before build and `upload.overlay` in the after build; `render.scene`, `render.solids`, `render.cloth`, `cloth.indices`, `cloth.vertices`, `cloth.write` in the after build. Append `### After the render thread` to the Record with one table per scene, then one line per scene: the window thread's cost of a new snapshot before (Task 1's formula) and after (`(sum(view3d.cloth_build) + sum(view3d.prepare)) / calls(render.scene)`), and whether any window frame of the large scene passed 16.7 ms from the 3D view's work (goal 3).

- [ ] **Step 2: Update the architecture document**

In `docs/design/ARCHITECTURE.md` section 18, add to the threads: `seamwright-render`, one while the window has a GPU, started by `RenderThread::start` from the shell's `run`; it turns each 3D scene the window hands over into GPU buffers of its own through clones of the toolkit's device and queue, publishes the newest set and never reads a document; a set is rewritten only when nothing else holds it. Add that the control layer's wait for the drawn input and its pictures wait until the render thread has published every scene handed over before them.

- [ ] **Step 3: Update the skills**

Each claim checked against the code, then `wc -c` on each changed `SKILL.md` (expected under 20000):
- Render skill: the module map gains `view3d::thread` and `view3d::gpu::buffers`; the seam of `View3dRenderer` (small things through `upload_overlay`, the set drawn with `paint`), `ScenePreparer` and `SceneBuffers` (the recycling rule), `RenderThread` and `RenderLink`; cloth drawn indexed; `GrowBuffer::with_usage`; the change numbers a reader compares; in tests and fixtures, `buffers/tests.rs`, `thread/tests.rs` and, if Task 6 kept it, `in_pools`.
- Scene skill: the Renderer seam and "Who calls what": the 3D view hands scenes to the render thread, the paint callback draws the newest set; `SceneCloth` shares its data.
- `seamwright-codebase-ui/references/view3d.md`: `ClothLayer` keeps piece cloths per handle and revision, the numbers, the hand-over in `refresh_scene`; `references/control-driver.md` and the cmd skill's `references/control-layer.md`: `input_drawn` and pictures wait for the render thread; `picking-in-the-3d-view.md`: the `ClothLayer::build` sentence with its new arguments.
- Prof skill: the render thread's scopes show under `[seamwright-render]` and are named `render.scene` and its parts.
- Sim skill: `pin_places(document, cloths, positions)`.

- [ ] **Step 4: Update the roadmap and the work log**

In `docs/PLAN.md`, remove the roadmap item that asks for the render thread and leave the item on work leaving the window thread. Run `pnpm lint:doc-sync`; expected exit 0. Append to `docs/HISTORY.md` a section `## <date> — The render thread`, the date from `date +%Y-%m-%d`: what the render thread prepares and what stays on the window thread, the control layer's waits, whether the vertex loop runs in tasks with its measured numbers, the window thread's cost of a new snapshot before and after in both scenes with the machine and build. Earlier content is not touched.

- [ ] **Step 5: Run the push tier and commit**

Run: `pnpm gate:push` Expected: exit 0.

```bash
git add docs/superpowers/specs/2026-12-14-threading-design.md docs/design/ARCHITECTURE.md docs/PLAN.md docs/HISTORY.md .claude/skills
git commit -m "Record the render thread in the skills, the roadmap and the work log" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

A commit after the green `pnpm gate:push` invalidates its receipt: run `pnpm gate:push` again after this commit before any push. Pushing is the calling session's call.
