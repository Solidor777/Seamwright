# 3D View: Box Select, Direct Drag, Drag Readout, Hidden-Handles Line and Transform Tool Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development (the plan's execution method is parallel) to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section and, for a task with a picture step, the Picture procedure section.

Execution method: parallel

**Goal:** In the 3D view a person can drag a box to select, grab a selected object anywhere and move it while Move or Transform is active, read the distance, angle or factor beside the pointer during any drag, read in the status bar why no handles show, and use a fourth tool, Transform (key T), that shows the move arrows, plane squares and rings together.

**Architecture:** The maths stays in the render crate's `view3d` module, which runs without a window or a GPU: a fourth `GizmoMode` with longer arrows, the amount each drag applied (`DragAmount`), a test of solids and cloths against a screen rectangle and the move parallel to the screen. The interface crate decides at each left press, in a fixed order, whether the press belongs to the camera, the Pin tool, a cloth grab, a handle, a direct drag in waiting or a box in waiting; a waiting drag becomes real after 4 points of travel. The box and the readout are drawn with the interface toolkit over the 3D picture; the readout and the status-bar line are labels the control layer lists.

**Tech Stack:** Rust, egui 0.37, egui_kittest, glam, wgpu. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-18-view3d-box-select-direct-drag-readout-design.md`. The owner's words: `temp/view3d-direct-editing/users-words.md`.

## Design conflicts found

1. **The control layer lists only controls a person acts on.** `CONTROL_ROLES` in `src/seamwright-ui/src/control/controls.rs` holds button-like roles and panes; a plain label is not listed, so the design's "the two texts as controls a caller can list" cannot hold for plain labels. This plan adds `Role::Status` to that list and gives the readout and the hidden-handles line that role (Task 5). No existing widget has that role, so no other control appears in the list.
2. **A ring dragged nearly edge on can turn past half a circle.** `ring_tangent_angle` in `src/seamwright-render/src/view3d/gizmo.rs` is not limited to -180 to 180 degrees; the design says the turn runs from -180 to 180. The applied turn is the same either way (a turn of 270 degrees equals one of -90). This plan reports the angle wrapped into (-180, 180] and leaves the applied turn as it is (Task 1).
3. **An exact tie at a crossing is not exact in floating point.** Where a Transform arrow crosses a ring (80 points from the centre), both screen distances are near zero and differ only by rounding, so the strict comparison in `Gizmo::hit` would pick either. The design's tie order (plane square, arrow, ring) needs a tolerance: distances within 1e-6 points count as equal (Task 1). For Move, Rotate and Scale this changes nothing a person can see.

## Choices this plan makes where the design leaves it open

- Command id `view3d.gizmo_transform` (constant `CMD_GIZMO_TRANSFORM`), label "Transform Tool", key `T` limited to the 3D view.
- Box result order: the boxed primitives in document order, then the boxed pieces in drawing order. With Shift: the selection as it was, then the boxed objects not already in it.
- Shift for a box is read as the click reads it: from the modifiers of the primary release event.
- "No drag is under way" (hidden-handles line) means no handle drag, direct drag, real box or cloth grab in the 3D view.
- The hidden-handles line sits left of the 2D cursor text in the status bar's right-hand area and shows only while the 3D view drew in the previous frame (the rule `control/find.rs` uses for a shown view).
- Pictures go to `C:/Dev/Seamwright/temp/view3d-direct-editing/pictures/` and the builder goes on; no step waits for the owner.

## Model/Effort directives

- Builders: `seamwright-coder` (escalation `seamwright-coder-opus`). Group reviews: `seamwright-spec-reviewer` with `seamwright-code-reviewer` as a pair. Final review: `sdd-final-reviewer`.
- The final check after Task 7 lands, run by the controller: `pnpm gate:push` passes.

## Global Constraints

- Load the skills `seamwright-codebase-core`, `seamwright-codebase-scene`, `seamwright-codebase-ui` and `seamwright-codebase-render` before reading code; they hold the seams and invariants of the files this plan touches.
- Run every cargo command as `node scripts/limited-cargo.mjs cargo <args>` from the worktree root; it limits compile jobs and test threads to the idle processors.
- In shell commands do not use `grep`, `egrep`, `fgrep`, `sed` or a heredoc: a hook blocks them, and on this machine they fail without an error. Use the Grep and Read tools, or `rg`.
- No lint suppression of any form: no `#[allow(...)]`, `#[expect(...)]`, crate- or module-level lint change, throwaway binding or fake call site, and no new entry in any file under `.claude/` that excuses a finding. Dead code is deleted, test-only code sits behind `#[cfg(test)]`.
- Test bodies live in sibling files: `#[cfg(test)] mod tests;` with the body in `<stem>/tests.rs`. Window tests of the 3D view go in `src/seamwright-ui/src/view3d/tests/<subject>.rs`, declared in `src/seamwright-ui/src/view3d/tests/mod.rs`.
- Every item, public or private, has a doc comment. Every documented public function has a usage example (a `# Examples` doctest), which `pnpm docs:check-rust-examples` checks.
- Banned in code comments, string literals and identifiers (test names included): dates, work-item names (task, phase, milestone, review round, ticket), references to any repository document (plans, specs, design docs, skills), history narration ("was", "previously", "used to"), and names of proprietary software. Comments state what the code does or why, in the present tense; every physical value names its unit; an algorithm names its published source.
- Line 1 of every new source file is `// SPDX-License-Identifier: GPL-3.0-only`.
- Every file stays under 5,000 lines.
- No new dependency, and no new edge between workspace crates. `seamwright-render` never uses egui; only `seamwright-ui` and `seamwright` use the toolkit.
- Every artifact runs on Windows, macOS and Linux: build paths with `std::path`, no drive letters, no OS shell builtins in scripts.
- No `println!`, `eprintln!` or `dbg!` outside tests; diagnostics go through `tracing`.
- A new `Text` variant is one row in `define_texts!` in `src/seamwright-ui/src/strings.rs` (a doc comment, the variant, its key) plus its line in every built-in table; `src/seamwright-ui/strings/en.json` is the only built-in table. A new command needs its `command.<id>` line in the same file. `strings/tests.rs` fails on a missing key and on an unused one.
- An end-to-end test does the steps it tests with simulated presses, drags and keys through the `Shell` fixtures; only its set-up may call commands or set values directly. A test that a real-time limit of 10 seconds or less can fail, or that waits for the simulation worker, has a name starting `timed_`; run such tests by name with `--test-threads=1`.
- Before a test is kept, check that it fails without the change and passes with it. Set the production files of the change aside with a patch file, never with `git stash` (the stash is shared by every worktree of the repository, and another lane may be using it): `git diff -- <files> > <your lane's folder under temp/view3d-direct-editing/>/change.patch`, then `git apply -R` that patch, run the test, see it fail, then `git apply` the patch and check `git status` shows the files changed again. A compile failure counts only for a test that names an item the change adds.
- A test that asserts nothing happens passes with or without the whole change. Check it another way: take out, for one run, the one condition that keeps the thing from happening, see the test fail, and put the condition back. A test that cannot be made to fail this way is cut, and the report says so.
- Temporary files go under `C:/Dev/Seamwright/temp/view3d-direct-editing/` and are moved to the recycle bin with `trash` when done; never delete permanently.
- Commit each task when its tests and `pnpm gate:commit` pass. Commits use the repository's local git identity, carry no session link, and are never made with `--no-verify`. If a gate fails and the fix needs a suppression, an allowlist entry or a dependency, stop and report.
- No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.

## Review Focus

1. **A box dragged up and to the left.** A person often starts a box at the lower right. The rectangle must be the same as one dragged the other way. Test: Task 1 `spanning_orders_the_corners` and Task 3 `a_box_dragged_up_and_left_selects_what_it_covers`.
2. **A box released outside the 3D view.** The pointer leaves the view while the button is held, and the release lands on the status bar. The box must still end and select what it covers. Test: Task 3 `a_box_released_outside_the_view_selects_what_it_covers`.
3. **A box while a simulation runs.** The design allows it, but no listed test covers it. The box must test the running cloth as drawn. Test: Task 3 `timed_a_box_during_a_simulation_selects_the_running_piece`.
4. **A direct drag under an orthographic camera.** The pressed point must stay under the pointer there too. Test: Task 1 `a_screen_move_keeps_the_pressed_point_under_the_pointer` (both projections) and Task 4 `under_an_orthographic_camera_a_direct_drag_moves_by_the_pointer_travel`.
5. **The status line when the 3D view is not drawn.** With the 2D view's tab in front, a stale line must not stay in the bar. Test: Task 6 `no_line_shows_while_the_3d_view_is_behind_another_tab`.

## Picture procedure

Tasks 2 to 6 run each new behaviour once in the real program window and save a picture for the owner before writing its tests. The owner is away; nothing waits for them. Another task may have its own program window open at the same time: use a key no other task uses (put your task number in it), and talk only to the port that accepts your key. Close your window before the task ends.

1. Build in the lane's worktree: `node scripts/limited-cargo.mjs cargo build -p seamwright`. The program is `seamwright` (`seamwright.exe` on Windows) in the `debug` folder of the Cargo target directory that `cargo metadata --format-version 1 --no-deps` reports as `target_directory`.
2. Make a scratch folder `C:/Dev/Seamwright/temp/view3d-direct-editing/picture-config/<task number>/` holding `appdata/Seamwright/` and `localappdata/`. The program reads its per-user folders from the environment variables `APPDATA` and `LOCALAPPDATA` on Windows (`AppDirs::from_env` in `src/seamwright-ui/src/dirs.rs`).
3. Write `appdata/Seamwright/preferences.json`: the default preferences body as the test `the_default_body_has_the_documented_shape` in `src/seamwright-ui/src/prefs/tests.rs` spells it out, with `"theme": "dark"` and `"remote": {"on": true, "keep_on": true, "key": <a key of the form remote_from in src/seamwright-ui/src/prefs/json.rs accepts>}`.
4. Start the program with those two variables set, through the shell with a short timeout (for example `.timeout(5000)`) so it moves to the background; keep its task id. Wait until it answers.
5. Talk to it with `curl -s -X POST http://127.0.0.1:<port>/mcp -H "Authorization: Bearer <key>" -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" --data-binary @<body file>`, where `<port>` is the first of 47630 to 47639 that answers and each body file is a JSON-RPC 2.0 `tools/call` written with the Write tool into the scratch folder. Send no `Origin` header (the server refuses requests that carry one). Functions: `list_commands`, `run_command {command, params}`, `read_project`, `select {objects}`, `list_controls`, `mouse {press | move | release | click | drag, button, modifiers}` (a place is `{"at": [x, y]}` in window points, or `{"control": "<name>"}`), `keys {press | down | up}`, `find_point {world: [x, y, z]}` (answers the window point of a world point in millimetres), `picture {panel}` and `wait {until | seconds}`.
6. Bring the 3D view (panel `view3d.main`, tab "3D View") to the front with a click on its tab. Build the scene with `run_command` (set-up), then do the behaviour with `mouse` and `keys`. A pressed button stays down between calls (it is let go after 30 seconds without a call), so press, move, then take the picture before the release.
7. `picture` answers with a base64 PNG image block. Decode it to the file name the task gives under `C:/Dev/Seamwright/temp/view3d-direct-editing/pictures/` (PowerShell: `[IO.File]::WriteAllBytes(<path>, [Convert]::FromBase64String(<data>))`) and look at it with Read. A picture that does not show the behaviour is an implementation failure: fix the code and take it again.
8. Run `seamwright.close` with `discard` true, then `shell.quit`, through `run_command`; if the window is still open after 10 seconds, stop the process you started, by its task id. Move the scratch folder to the recycle bin with `trash`; keep the pictures.

## Lanes

Each lane runs in its own git worktree with its own Cargo build folder. The one-at-a-time resource is **the program window**: a real window a task opens to take a picture.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 The render maths | `src/seamwright-render/src/view3d/gizmo.rs`, `src/seamwright-render/src/view3d/gizmo/tests.rs`, `src/seamwright-render/src/view3d/screen.rs` (new), `src/seamwright-render/src/view3d/screen/tests.rs` (new), `src/seamwright-render/src/view3d/camera.rs`, `src/seamwright-render/src/view3d/mod.rs` | none | none | G1 | on landing | no |
| T2 The Transform tool | `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/view3d/tests/tools.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs`, `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`; picture `view3d-transform-handles.png` | the program window | T1 | G2 | on landing | no |
| T3 The left-press rule and box select | `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/cloth.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/view3d/tests/box_select.rs` (new), `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/src/view3d/tests/picking.rs`, `src/seamwright-ui/src/view3d/tests/grab.rs`; picture `view3d-box-in-progress.png` | the program window | T1 | G3 | on landing | yes (the order of the press rules decides which gesture a press starts) |
| T4 Direct drag | `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/tests/direct_drag.rs` (new), `src/seamwright-ui/src/view3d/tests/mod.rs`; picture `view3d-direct-drag.png` | the program window | T2, T3 | G3 | on landing | yes (the same press order, and Escape against a drag that is still waiting) |
| T5 The drag readout | `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/readout.rs` (new), `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/control/controls.rs`, `src/seamwright-ui/src/control/tests/like_real.rs`, `src/seamwright-ui/src/view3d/tests/readout.rs` (new), `src/seamwright-ui/src/view3d/tests/mod.rs`; pictures `view3d-readout-direct-drag.png`, `view3d-readout-ring.png` | the program window | T4 | G4 | on landing | no |
| T6 The hidden-handles line | `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/status.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/control/tests/like_real.rs`, `src/seamwright-ui/src/view3d/tests/hidden_line.rs` (new), `src/seamwright-ui/src/view3d/tests/mod.rs`; picture `status-bar-hidden-handles-line.png` | the program window | T5 | G4 | on landing | no |
| T7 Documents and skills | `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/HISTORY.md`, `.claude/skills/seamwright-codebase-scene/` (`SKILL.md`, `references/cameras-and-views.md`, `references/picking-in-the-3d-view.md`), `.claude/skills/seamwright-codebase-ui/` (`SKILL.md`, `references/view3d.md`, `references/control-driver.md`, `references/menus.md`), `.claude/skills/seamwright-codebase-core/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md` | none | T1, T2, T3, T4, T5, T6 | G5 | on landing | no |

T2 and T3 share no file and may run at the same time; only one of them holds the program window at a time.

| Stop | Where | Kind |
|---|---|---|
| A gate cannot pass without a lint suppression, an allowlist entry or a new dependency | any task, its commit step | stops this lane |
| The same picture shows the behaviour missing or wrong a second time after a fix | T2 to T6, the picture step | stops this lane |
| The program window does not start or answers no control call | T2 to T6, the picture step | stops this lane |
| The design cannot be built as written at a point the task names (report what blocks it; do not redesign) | any task | stops this lane |
| A `SKILL.md` cannot be brought under 20,000 characters by moving text to a reference file | T7 | stops this lane |

---

### Task 1: The render maths

The owner asked for five 3D-view additions. This task builds the maths they rest on, in the render crate, with no window and no GPU: the Transform tool's combined handle set with longer arrows, the amount each drag applied, the test of solids and cloths against a screen rectangle, and the move parallel to the screen. It is test-first.

Rules this task builds, from the design:
- The Transform handle set is the three arrows, the three plane squares and the three rings. No scale handles. The rings keep their radius of 80 points; the arrows are 110 points long in this mode only (Move's stay 90).
- The nearest handle to the pointer wins. On a tie the order is plane square, arrow, ring. Distances within 1e-6 points are a tie.
- The amount a drag applied, after snapping: an arrow gives the signed distance along its axis in millimetres; a plane square gives the straight-line distance moved; a ring gives the signed angle turned in radians, reported in (-pi, pi] (a turn past half a circle reports the equal smaller turn); a scale box or the centre box gives the factor. The gizmo reports what it applied; it does not work it out from moved objects.
- The box takes an object when any part of its drawn shape lies inside or crosses the rectangle on screen. Objects behind others count. Parts behind the camera do not count: each triangle is clipped at the camera's near plane, 10 mm in front of the eye, before it is projected. A solid is tested by its mesh at `MESH_TOLERANCE_MM`; a cloth by its triangles.
- A move parallel to the screen: the plane goes through the pressed point (`anchor`) and faces the camera (normal: the camera's forward direction). The move is the point under the pointer now minus the pointer at the press, both on that plane, so the pressed point stays under the pointer in perspective and orthographic cameras. With Ctrl held or the move snap toggle on, the move's screen-right part and screen-up part are each rounded to the move step.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gizmo.rs` (`GizmoMode::handles`, `Gizmo::hit`, `Gizmo::screen_distance`, `Gizmo::drawing`, new `DragAmount`, `Gizmo::amount`, `wrapped`; `stepped` becomes `pub(super)`)
- Modify: `src/seamwright-render/src/view3d/camera.rs` (`Camera::axes` becomes `pub(crate)`)
- Create: `src/seamwright-render/src/view3d/screen.rs`, test body `src/seamwright-render/src/view3d/screen/tests.rs`
- Modify: `src/seamwright-render/src/view3d/mod.rs` (`mod screen;` and the re-exports)
- Test: `src/seamwright-render/src/view3d/gizmo/tests.rs`, `src/seamwright-render/src/view3d/screen/tests.rs`

**Interfaces:**
- Consumes: `Camera` (`project`, `ray`, `pixel_size_at`, the public fields `eye`, `target`, `near`, private `axes() -> (forward, right, up)`), `Solid::mesh(tolerance) -> TriMesh` (`positions`, `indices`, 3 per triangle), `MESH_TOLERANCE_MM` (0.5 mm), `GizmoSnap`, `GizmoPointer`.
- Produces, all re-exported from `seamwright_render::view3d`:

```rust
pub enum GizmoMode { Move, Rotate, Scale, Transform }   // Transform: "Arrows, plane squares and rings that move and turn."

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragAmount {
    Along(f64),   // signed distance along an arrow's axis, mm
    Moved(f64),   // straight-line distance moved, mm (plane square; the interface also uses it for a direct drag)
    Turned(f64),  // signed angle about the ring's axis, radians, in (-pi, pi]
    Factor(f64),  // ratio of a scale box or the centre box
}

impl Gizmo {
    pub fn amount(&self, handle: Handle, pointer: GizmoPointer, camera: &Camera, viewport: DVec2)
        -> Option<DragAmount>;   // None exactly when Gizmo::drag would return the start unchanged for a parallel ray
}

// screen.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect { pub min: DVec2, pub max: DVec2 }   // points from the viewport's top-left
impl ScreenRect { pub fn spanning(a: DVec2, b: DVec2) -> ScreenRect; }
pub fn solid_in_rect(solid: &Solid, camera: &Camera, viewport: DVec2, rect: ScreenRect) -> bool;
pub fn cloth_in_rect(positions: &[DVec3], triangles: &[[u32; 3]], camera: &Camera, viewport: DVec2, rect: ScreenRect) -> bool;
pub fn screen_move(camera: &Camera, viewport: DVec2, anchor: DVec3, pointer: GizmoPointer, snap: GizmoSnap) -> DVec3;  // mm
```

- [ ] **Step 1: Write the failing gizmo tests** in `gizmo/tests.rs`. Shared set-up: `camera = Camera::fixed()`, `viewport = DVec2::new(800.0, 600.0)`, `unit = camera.pixel_size_at(DVec3::ZERO, viewport)`, `fn gizmo_of(mode: GizmoMode) -> Gizmo` (centre `DVec3::ZERO`, axes `DMat3::IDENTITY`, `GizmoSnap::default()`), `let at = |k: f64| camera.project(DVec3::X * k * unit, viewport).unwrap();` (X runs screen right under this camera, so `at(k)` is k points right of the centre), `fn pointer(a: f64, b: f64, ctrl: bool) -> GizmoPointer` (from the projection of `DVec3::X * a` to that of `DVec3::X * b`, millimetres), `fn from_to(a: DVec3, b: DVec3) -> GizmoPointer` (the projections of two world points, Ctrl up), `fn reach(drawing: &GizmoDrawing) -> f64` (the largest x over every line end and triangle corner) and `fn near(amount: Option<DragAmount>, expected: DragAmount) -> bool` (same variant, values within 1e-6).

```rust
#[test]
fn the_transform_mode_lists_planes_then_arrows_then_rings() {
    let axes = [Axis::X, Axis::Y, Axis::Z];
    let expected: Vec<Handle> = axes.map(Handle::Plane).into_iter()
        .chain(axes.map(Handle::Arrow)).chain(axes.map(Handle::Ring)).collect();
    assert_eq!(GizmoMode::Transform.handles(), expected);
}

#[test]
fn transform_arrows_reach_110_points_and_move_arrows_stay_at_90() {
    assert_eq!(gizmo_of(GizmoMode::Transform).hit(&camera, viewport, at(105.0)), Some(Handle::Arrow(Axis::X)));
    assert_eq!(gizmo_of(GizmoMode::Move).hit(&camera, viewport, at(105.0)), None);
    assert_eq!(gizmo_of(GizmoMode::Move).hit(&camera, viewport, at(85.0)), Some(Handle::Arrow(Axis::X)));
}

#[test]
fn where_an_arrow_crosses_a_ring_the_arrow_wins() {
    // 80 points along X lies on Arrow(X), Ring(Y) and Ring(Z).
    assert_eq!(gizmo_of(GizmoMode::Transform).hit(&camera, viewport, at(80.0)), Some(Handle::Arrow(Axis::X)));
}

#[test]
fn a_transform_ring_is_hit_away_from_the_arrows() {
    let turn = 30f64.to_radians();
    let on_ring = (DVec3::X * turn.cos() + DVec3::Y * turn.sin()) * 80.0 * unit;
    let p = camera.project(on_ring, viewport).unwrap();
    assert_eq!(gizmo_of(GizmoMode::Transform).hit(&camera, viewport, p), Some(Handle::Ring(Axis::Z)));
}

#[test]
fn the_transform_drawing_is_the_move_and_rotate_drawings_with_longer_arrows() {
    let [both, moving, turning] = [GizmoMode::Transform, GizmoMode::Move, GizmoMode::Rotate]
        .map(|mode| gizmo_of(mode).drawing(&camera, viewport, None));
    assert_eq!(both.lines.len(), moving.lines.len() + turning.lines.len());
    assert_eq!(both.triangles.len(), moving.triangles.len() + turning.triangles.len());
    // reach: the largest x over every line end and triangle corner
    assert!((reach(&both) - reach(&moving) - 20.0 * unit).abs() < 1e-9);
}

#[test]
fn an_arrow_drag_reports_the_signed_distance_along_its_axis() {
    // pointer(a, b, ctrl): from camera.project(X * a), to camera.project(X * b), in mm
    assert!(near(gizmo_of(GizmoMode::Move).amount(Handle::Arrow(Axis::X), pointer(100.0, 150.0, false), &camera, viewport), DragAmount::Along(50.0)));
    assert!(near(gizmo_of(GizmoMode::Move).amount(Handle::Arrow(Axis::X), pointer(150.0, 100.0, false), &camera, viewport), DragAmount::Along(-50.0)));
}

#[test]
fn a_ctrl_arrow_drag_reports_the_snapped_distance() {
    assert!(near(gizmo_of(GizmoMode::Move).amount(Handle::Arrow(Axis::X), pointer(100.0, 147.0, true), &camera, viewport), DragAmount::Along(50.0)));
}

#[test]
fn a_plane_square_drag_reports_the_straight_line_distance() {
    // world (100, 0, 0) to (130, 40, 0) on the XY square
    assert!(near(gizmo_of(GizmoMode::Move).amount(Handle::Plane(Axis::Z), from_to(dvec3(100.0, 0.0, 0.0), dvec3(130.0, 40.0, 0.0)), &camera, viewport), DragAmount::Moved(50.0)));
}

#[test]
fn a_ring_drag_reports_the_signed_angle() {
    let ring = Handle::Ring(Axis::Z);
    assert!(near(gizmo_of(GizmoMode::Rotate).amount(ring, from_to(dvec3(100.0, 0.0, 0.0), dvec3(0.0, 100.0, 0.0)), &camera, viewport), DragAmount::Turned(FRAC_PI_2)));
    assert!(near(gizmo_of(GizmoMode::Rotate).amount(ring, from_to(dvec3(0.0, 100.0, 0.0), dvec3(100.0, 0.0, 0.0)), &camera, viewport), DragAmount::Turned(-FRAC_PI_2)));
}

#[test]
fn a_turn_past_half_a_circle_reports_the_equal_smaller_turn() {
    assert!((wrapped(1.5 * PI) + 0.5 * PI).abs() < 1e-12);
    assert!((wrapped(-1.5 * PI) - 0.5 * PI).abs() < 1e-12);
    assert_eq!(wrapped(PI), PI);
    assert_eq!(wrapped(0.25), 0.25);
}

#[test]
fn a_scale_box_drag_reports_the_factor() {
    assert!(near(gizmo_of(GizmoMode::Scale).amount(Handle::ScaleBox(Axis::X), pointer(100.0, 150.0, false), &camera, viewport), DragAmount::Factor(1.5)));
    assert!(near(gizmo_of(GizmoMode::Scale).amount(Handle::ScaleBox(Axis::X), pointer(100.0, 147.0, true), &camera, viewport), DragAmount::Factor(1.5)));
}

#[test]
fn a_centre_box_drag_reports_the_factor() {
    let c = camera.project(DVec3::ZERO, viewport).unwrap();
    let drag = GizmoPointer { from: c + DVec2::new(50.0, 0.0), to: c + DVec2::new(100.0, 0.0), ctrl: false };
    assert!(near(gizmo_of(GizmoMode::Scale).amount(Handle::ScaleCentre, drag, &camera, viewport), DragAmount::Factor(2.0)));
}
```

- [ ] **Step 2: Write the failing screen tests** in `screen/tests.rs`. Set-up: the same `camera` and `viewport`; `ortho = Camera { projection: Projection::Orthographic { height: 2000.0 }, ..Camera::fixed() }`; `fn cube_at(position: DVec3) -> Solid` = a cube 200 mm on each side built with `Solid::new(SolidShape::Cuboid { width: 200.0, height: 200.0, depth: 200.0 }, position, DVec3::ZERO, 1.0).unwrap()`; `cube = cube_at(DVec3::ZERO)`; `whole = ScreenRect { min: DVec2::ZERO, max: viewport }`.

```rust
#[test]
fn spanning_orders_the_corners() {
    assert_eq!(ScreenRect::spanning(DVec2::new(30.0, 20.0), DVec2::new(10.0, 50.0)),
               ScreenRect { min: DVec2::new(10.0, 20.0), max: DVec2::new(30.0, 50.0) });
}

#[test]
fn a_rectangle_over_the_whole_view_holds_a_cube_in_front() {
    for camera in [Camera::fixed(), ortho] { assert!(solid_in_rect(&cube, &camera, viewport, whole)); }
}

#[test]
fn a_rectangle_beside_the_cube_holds_nothing() {
    let corner = ScreenRect { min: DVec2::ZERO, max: DVec2::new(40.0, 40.0) };
    for camera in [Camera::fixed(), ortho] { assert!(!solid_in_rect(&cube, &camera, viewport, corner)); }
}

#[test]
fn a_rectangle_over_one_corner_holds_the_cube() {
    let corner = camera.project(dvec3(100.0, 200.0, 100.0), viewport).unwrap();
    let rect = ScreenRect::spanning(corner + DVec2::new(-2.0, -2.0), corner + DVec2::new(40.0, -40.0));
    assert!(solid_in_rect(&cube, &camera, viewport, rect));
}

#[test]
fn a_thin_rectangle_across_the_cube_holds_it() {
    let y = camera.project(dvec3(0.0, 100.0, 0.0), viewport).unwrap().y;
    let band = ScreenRect { min: DVec2::new(0.0, y - 0.5), max: DVec2::new(800.0, y + 0.5) };
    assert!(solid_in_rect(&cube, &camera, viewport, band));
}

#[test]
fn a_cube_behind_the_camera_is_not_held() {
    // the eye is at (0, 1000, 2000), looking at the origin; this cube is 1000 mm behind it
    let behind = cube_at(dvec3(0.0, 1000.0, 3000.0));
    for camera in [Camera::fixed(), ortho] { assert!(!solid_in_rect(&behind, &camera, viewport, whole)); }
}

#[test]
fn a_triangle_reaching_behind_the_camera_counts_its_front_part() {
    let back = camera.eye + (camera.eye - camera.target).normalize() * 500.0;
    let positions = [dvec3(-50.0, 0.0, 0.0), dvec3(50.0, 0.0, 0.0), back];
    let c = camera.project(DVec3::ZERO, viewport).unwrap();
    let rect = ScreenRect::spanning(c - DVec2::splat(5.0), c + DVec2::splat(5.0));
    assert!(cloth_in_rect(&positions, &[[0, 1, 2]], &camera, viewport, rect));
}

#[test]
fn a_screen_move_keeps_the_pressed_point_under_the_pointer() {
    let anchor = dvec3(0.0, 100.0, 100.0);
    for camera in [Camera::fixed(), ortho] {
        let from = camera.project(anchor, viewport).unwrap();
        let to = DVec2::new(500.0, 200.0);
        let moved = screen_move(&camera, viewport, anchor, GizmoPointer { from, to, ctrl: false }, GizmoSnap::default());
        assert!((camera.project(anchor + moved, viewport).unwrap() - to).length() < 1e-6);
        assert!(moved.dot((camera.target - camera.eye).normalize()).abs() < 1e-6);
    }
}

#[test]
fn ctrl_rounds_the_screen_right_and_up_parts_to_the_move_step() {
    let (_, right, up) = camera.axes();
    let anchor = dvec3(0.0, 100.0, 100.0);
    let from = camera.project(anchor, viewport).unwrap();
    let to = camera.project(anchor + right * 47.0 + up * 23.0, viewport).unwrap();
    let held = screen_move(&camera, viewport, anchor, GizmoPointer { from, to, ctrl: true }, GizmoSnap::default());
    assert!((held - (right * 50.0 + up * 20.0)).length() < 1e-6);
    let toggled = GizmoSnap { move_on: true, ..GizmoSnap::default() };
    let on = screen_move(&camera, viewport, anchor, GizmoPointer { from, to, ctrl: false }, toggled);
    assert!((on - (right * 50.0 + up * 20.0)).length() < 1e-6);
    let free = screen_move(&camera, viewport, anchor, GizmoPointer { from, to, ctrl: false }, GizmoSnap::default());
    assert!((free - (right * 47.0 + up * 23.0)).length() < 1e-6);
}
```

- [ ] **Step 3: Run the tests to see them fail.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render view3d::`. Expected: compile errors naming `GizmoMode::Transform`, `DragAmount`, `amount`, `wrapped`, `ScreenRect`, `solid_in_rect`, `cloth_in_rect`, `screen_move`.

- [ ] **Step 4: Implement the gizmo part in `gizmo.rs`.**
  - `GizmoMode::Transform`; `GizmoMode::handles` returns, for it, Plane X, Y, Z, then Arrow X, Y, Z, then Ring X, Y, Z.
  - `fn arrow_length(self) -> f64` on `GizmoMode`: `TRANSFORM_ARROW_LENGTH` (a new const, 110.0 points; doc: each arrowhead sits wholly outside the rings of radius 80) for Transform, `ARROW_LENGTH` (90) otherwise. `screen_distance` and `drawing` use it for the arrow shaft and head; the scale boxes keep `SCALE_BOX_DISTANCE`.
  - `HIT_TIE` (a new const, 1e-6 points): in `hit` a handle replaces the best so far only when its distance is less than the best minus `HIT_TIE`; update the doc of `hit` to state the tie order plane square, arrow, ring.
  - `DragAmount` and `Gizmo::amount` as in Interfaces, with doc examples. `amount` calls `change` and maps `Change::Move(delta)` to `Along(delta.dot(self.dir(a)))` for an arrow and to `Moved(delta.length())` for a plane square, `Change::Turn(_, angle)` to `Turned(wrapped(angle))`, `Resize(_, f)` and `Rescale(f)` to `Factor(f)`.
  - `fn wrapped(angle: f64) -> f64` (private): the angle in radians brought into (-pi, pi] by whole turns.
  - `stepped` becomes `pub(super)` so `screen.rs` rounds with the same rule.
  The arms that match on `GizmoMode` outside `handles` (`idle_gizmo`, `begin_drag` in the interface crate) have wildcard arms that already treat Transform like Move and Rotate; this task does not touch them.

- [ ] **Step 5: Implement `screen.rs`.** `Camera::axes` becomes `pub(crate)`. A private `fn triangle_in_rect(corners: [DVec3; 3], camera: &Camera, viewport: DVec2, rect: ScreenRect) -> bool` clips the triangle against the plane `(p - camera.eye).dot(forward) >= camera.near` (Source: Sutherland and Hodgman 1974, "Reentrant polygon clipping"), projects what is left with `Camera::project` and tests the convex polygon against the rectangle by separating axes (the rectangle's two axes and each polygon edge's normal; Source: the separating axis theorem for convex polygons, Ericson 2005, "Real-Time Collision Detection"). A polygon with fewer than three corners left is not held. `solid_in_rect` runs it over `solid.mesh(MESH_TOLERANCE_MM)` and `cloth_in_rect` over the given triangles, both stopping at the first triangle held. `screen_move` hits the plane through `anchor` with normal `forward` with both pointer rays (`camera.ray`), takes the difference and, when `snap.move_on || pointer.ctrl`, rebuilds it as `right * stepped(d.dot(right), step, true) + up * stepped(d.dot(up), step, true)` with `(forward, right, up) = camera.axes()`. Each public item gets a doc example. In `mod.rs`: `mod screen;`, `pub use screen::{ScreenRect, cloth_in_rect, screen_move, solid_in_rect};` and `DragAmount` in the `gizmo` re-export.

- [ ] **Step 6: Run the tests to see them pass.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render view3d::` then `node scripts/limited-cargo.mjs cargo test -p seamwright-render --doc view3d`. Expected: every test passes, the existing gizmo, camera and pick tests included.

- [ ] **Step 7: Lint and commit.** Run: `node scripts/limited-cargo.mjs cargo clippy -p seamwright-render --all-targets -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`, expected no warning; then `pnpm gate:commit`, expected every gate passes. Commit the six files with the message "Add the Transform handle set, drag amounts, the screen rectangle test and the screen move to the 3D view maths".

### Task 2: The Transform tool

The owner asked for a fourth tool on the Move, Rotate and Scale button, called Transform, with its own key, showing the arrows and the rings together and no scale handles; Move, Rotate and Scale stay as they are and Move stays the start tool. This task adds that tool to the interface. Its handle set comes from Task 1.

Rules this task builds, from the design:
- A sixth 3D tool, **Transform Tool**. Its key is T, limited to the 3D view like Q, W, E and R. It is the fourth entry of the shared button's menu, after Scale, and of the Tools menu's Transform group, after Scale Tool. Picking it by key, menu or palette makes it the button's face, as for the other three.
- Its handles are the three arrows, the three plane squares and the three rings (`GizmoMode::Transform`). Everything else follows Move and Rotate: it moves and turns pieces as well as primitives, uses the same centre and the World or Relative axes setting, snaps moves to the move step and turns to the turn step, and grabs cloth while a simulation runs. The interface already gives a new gizmo mode the Move and Rotate treatment in `idle_gizmo` and `begin_drag` (their wildcard arms), so `src/seamwright-ui/src/view3d/view.rs` needs no change here.
- Icon: one glyph from the bundled free icon font (`src/seamwright-ui/assets/font-awesome/fa-solid-900.otf`) that shows arrows going round, told apart from Move (U+F0B2), Rotate (U+F2F1) and Scale (U+F424). Pick it from the font's own list, for example `arrows-spin` (U+E4BB), and name the constant after the glyph's name (`Icon::ARROWS_SPIN` for that one). The test `every_icon_has_a_glyph_in_the_bundled_font` checks it.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`CMD_GIZMO_TRANSFORM`, `View3dTool::Transform`, `View3dShared::gizmo_mode`, the tool table in `View3dMod::register`, the slot in `View3dUiMod::register_ui`, the doc comments that count the tools)
- Modify: `src/seamwright-ui/src/icons.rs` (the new icon and `Icon::ALL`, whose length goes from 40 to 41)
- Modify: `src/seamwright-ui/src/builtin_tree.rs` (the `TRANSFORM_COMMANDS` list)
- Modify: `src/seamwright-ui/src/sections.rs` (the doc of `TRANSFORM_COMMANDS` names Transform)
- Modify: `src/seamwright-ui/strings/en.json` (`"command.view3d.gizmo_transform": "Transform Tool"`, after the Scale Tool line)
- Test: `src/seamwright-ui/src/view3d/tests/tools.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs`, `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`

**Interfaces:**
- Consumes: `seamwright_render::view3d::GizmoMode::Transform` (Task 1).
- Produces: `pub(crate) const CMD_GIZMO_TRANSFORM: &str = "view3d.gizmo_transform";` in `src/seamwright-ui/src/view3d/mod.rs`; `View3dTool::Transform` (doc: "Handles that move and turn the selection."); `View3dShared::gizmo_mode()` returns `Some(GizmoMode::Transform)` for it. Task 4 tests that a direct drag works with this tool.

- [ ] **Step 1: Build the tool.** In `View3dMod::register` append `(CMD_GIZMO_TRANSFORM, "Transform Tool", "T", View3dTool::Transform)` to the table after Scale, so `mode_command` makes it a tool-mode command with the key T limited to the panel `view3d.main` and a choice check. In `register_ui` append `(CMD_GIZMO_TRANSFORM, <the new icon>)` as the slot's fourth member. In `builtin_tree.rs` add `Command(CMD_GIZMO_TRANSFORM)` after `Command(CMD_GIZMO_SCALE)` in the `TRANSFORM_COMMANDS` list. Update the doc comments that name the tools: `View3dTool` ("The six tools of the 3D view"), `View3dMod`, `TRANSFORM_COMMANDS`, the module doc of `view3d/tests/tools.rs`. Run `node scripts/limited-cargo.mjs cargo build -p seamwright`; expected: it builds.

- [ ] **Step 2: Picture.** Follow the Picture procedure. Set-up: `run_command` `scene.add_cube` (it adds a cube and selects it). Then move the pointer over the 3D view (`mouse {move}` to its middle) and press T (`keys {press: "T"}`). Take `picture {panel: "view3d.main"}` and save it as `view3d-transform-handles.png`. The picture shows arrows reaching past the three rings and the plane squares. Close the program.

- [ ] **Step 3: Write the tests.** In `view3d/tests/tools.rs` (helpers `piece_shell`, `chosen`, `handles_drawn`, `hold` are already there):

```rust
/// T over the 2D view leaves the 3D tool alone; over the 3D view it chooses Transform, which the slot then shows.
#[test]
fn t_over_the_3d_view_chooses_transform_and_not_over_the_2d_view() {
    let (mut shell, _) = piece_shell();
    shell.show_panel("canvas.pattern");
    shell.press_over("canvas.pattern", "T");
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    shell.show_panel("view3d.main");
    shell.press_over("view3d.main", "T");
    assert!(chosen(&shell, CMD_GIZMO_TRANSFORM));
    assert!(handles_drawn(&shell));
    assert!(shell.has("Transform Tool") && shell.is_selected("Transform Tool"));
}
```

Rename `the_transform_slot_menu_lists_three_tools_with_their_keys` to `the_transform_slot_menu_lists_four_tools_with_their_keys`; its list becomes `[("Move Tool", "W"), ("Rotate Tool", "R"), ("Scale Tool", "E"), ("Transform Tool", "T")]`, and it then clicks "Transform Tool" and asserts `chosen(&shell, CMD_GIZMO_TRANSFORM)` and `shell.has("Transform Tool") && shell.is_selected("Transform Tool")`.

In `view3d/tests/gizmo.rs` (helpers `cone_shell`, `screen_at`, `marked`; `centre_and_unit`, `triple`, `undo_len` from `crate::fixtures`): add `CMD_GIZMO_TRANSFORM` to `marked` after `CMD_GIZMO_SCALE`; add `("T", CMD_GIZMO_TRANSFORM)` to the pairs of `the_tool_keys_choose_one_tool`; and add

```rust
/// With Transform active a Ctrl drag on the X arrow moves 47 mm as 50, and a drag on the Y ring turns the cone.
#[test]
fn with_transform_an_arrow_drag_moves_and_a_ring_drag_turns() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_TRANSFORM);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 60.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (60.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    assert!((triple(&shell, cone, "position").x - 50.0).abs() < 1e-9);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let on_ring = |degrees: f64| {
        let turn = degrees.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let turned_from = triple(&shell, cone, "rotation");
    shell.drag_view3d(screen_at(&shell, on_ring(45.0)), screen_at(&shell, on_ring(75.0)), false, 5);
    assert_ne!(triple(&shell, cone, "rotation"), turned_from);
}

/// A press 105 points out along X, on the arrowhead that only Transform's longer arrows reach, moves the cone.
#[test]
fn with_transform_a_press_on_an_arrowhead_moves() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_TRANSFORM);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = screen_at(&shell, centre + DVec3::X * 105.0 * unit);
    let to = screen_at(&shell, centre + DVec3::X * (105.0 * unit + 47.0));
    shell.drag_view3d(from, to, true, 5);
    assert!((triple(&shell, cone, "position").x - 50.0).abs() < 1e-9);
}
```

In `app/tests/exit_cases/view3d.rs`: add `CMD_GIZMO_TRANSFORM` to the list in `only_marked` and to the list in the `CMD_PIN_TOOL` row's check, and add the row `Case::new(CMD_GIZMO_TRANSFORM).check(|shell, _| only_marked(shell, CMD_GIZMO_TRANSFORM))` after the `CMD_GIZMO_SCALE` row. In `app/tests/menu_tree.rs` insert `"  Transform Tool [command view3d.gizmo_transform]",` after `"  Scale Tool [command view3d.gizmo_scale]",`.

- [ ] **Step 4: Check each new or changed test fails without the change and passes with it** (set aside, by the patch method of the Global Constraints, `src/seamwright-ui/src/view3d/mod.rs`, `builtin_tree.rs` and `en.json`; the tests that name `CMD_GIZMO_TRANSFORM` fail to compile, which counts here because they name the new constant; for `with_transform_a_press_on_an_arrowhead_moves` also check that with `CMD_GIZMO_TRANSFORM` replaced by `CMD_GIZMO_MOVE` in its body it fails, then put it back).

- [ ] **Step 5: Run the related tests.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d::tests::tools view3d::tests::gizmo view3d::tests::row view3d::tests::bar view3d::tests::slots app::tests::menu_tree app::tests::exit app::tests::toolbar icons::tests strings::tests control::tests --skip timed_`. Expected: all pass.

- [ ] **Step 6: Commit** after `pnpm gate:commit` passes, with the message "Add the Transform tool to the 3D view: key T, the fourth slot member, the Tools menu entry and its icon".

### Task 3: The left-press rule and box select

The owner asked for box select: drag a box to select everything it touches. This task builds the rule that decides at each left press what the press does, and the box. Direct drag (rule 5 below) comes in Task 4; until then a press that rule 5 would take falls to rule 6.

Rules this task builds, from the design:
- The rule is decided at the press, in this order; the first line that fits wins:
  1. The camera takes the press (a person mapped orbit or pan to the left button: `self.nav` holds a drag of `PointerButton::Primary`). Nothing else happens.
  2. Pin is active: the Pin tool acts as today.
  3. A simulation runs, a tool with handles is active, and the press is on cloth: the cloth is grabbed, as today (`step_grab`).
  4. The press is on a handle: the handle drag starts at once, as today (`begin_drag`).
  5. (Task 4) Move or Transform is active, no simulation runs, and the nearest unlocked object under the pointer is a selected object a Move handle would move: a direct drag in waiting.
  6. Anything else: a **box in waiting**.
- A drag in waiting becomes real once the pointer has travelled `CLICK_SLOP_POINTS` (4 points) from the press. Until then nothing is drawn and nothing changes. A release before that is a click, with today's click rule. A box or direct drag that became real sets `self.grabbed = true`, so its release is not also a click (the toolkit still reports a click for a move under 6 points).
- While the box is real, a rectangle is drawn over the picture from the press point to the pointer: a thin outline and a faint fill in the theme's selection colour (`ui.visuals().selection`; exact colours are the builder's choice). It is drawn with the view's painter after the 3D picture, and also in a window with no GPU.
- On release, the box takes every unlocked primitive and every unlocked piece any part of whose drawn shape lies inside or crosses the rectangle on screen; objects hidden behind others count; parts behind the camera do not. A piece is tested by the cloth the view draws for it (the running cloth during a run, else its drape, else its flat shape where it is placed). Pins are never taken by a box (a click still selects a pin).
- Without Shift the boxed objects become the selection, in the order primitives (document order) then pieces (drawing order); a box that touches nothing clears the selection. With Shift held at release the boxed objects are added after the current selection and nothing is removed. Shift is read as the click reads it, from the modifiers of the primary release event. The selection is set with `cx.set_selection`, as a click sets it, so the object list and the 2D view follow.
- Escape during the drag drops the box and leaves the selection and the tool as they were. While a box is real the view claims Escape (`claim_escape`), as during a handle drag.
- A box works with Select, Move, Rotate, Scale and Transform, also while a simulation runs. With Pin active no box starts.
- No `View3dTool` name is needed here: "Pin is active" is `self.shared.pin_on()`.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs` (`BoxDrag`, the field `boxing`, `begin_waiting`, `after_box`, the box's release, Escape and drawing; the module doc gains the box)
- Modify: `src/seamwright-ui/src/view3d/cloth.rs` (`ClothLayer::boxed`)
- Modify: `src/seamwright-ui/src/fixtures.rs` (`Shell::drag_view3d_shift`)
- Create: `src/seamwright-ui/src/view3d/tests/box_select.rs`; Modify: `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod box_select;` and the `after_box` unit test)
- Modify: `src/seamwright-ui/src/view3d/tests/picking.rs` (`fn lock` becomes `pub(super)`), `src/seamwright-ui/src/view3d/tests/grab.rs` (`fn snapshot_with_steps` becomes `pub(super)`)

**Interfaces:**
- Consumes (Task 1): `ScreenRect { min, max }`, `ScreenRect::spanning(a, b)`, `solid_in_rect(&Solid, &Camera, DVec2, ScreenRect) -> bool`, `cloth_in_rect(&[DVec3], &[[u32; 3]], &Camera, DVec2, ScreenRect) -> bool`, all from `seamwright_render::view3d`.
- Produces (Task 4 extends them):
  - In `view.rs`: `struct BoxDrag { from: DVec2, to: DVec2, real: bool }` (points from the view's top-left) and the field `View3dView::boxing: Option<BoxDrag>`.
  - `fn begin_waiting(&mut self, at: DVec2, camera: &Camera, viewport: DVec2)` on `View3dView`: called in the frame of a primary press on the view after `begin_drag` and `step_grab`; it starts a box in waiting when rules 1 to 4 did not take the press (`self.drag` and `self.grab` are `None`, Pin is off, no primary-button camera drag). Task 4 adds rule 5 to it, before the box.
  - `pub(super) fn after_box(selection: &[ObjectId], boxed: &[ObjectId], add: bool) -> Vec<ObjectId>` in `view.rs`.
  - `pub(crate) fn boxed(&self, camera: &Camera, viewport: DVec2, rect: ScreenRect) -> Vec<ObjectId>` on `ClothLayer`: the unlocked pieces whose last built cloth `cloth_in_rect` holds, in the order of `cloths`; never a pin.
  - `pub(crate) fn drag_view3d_shift(&mut self, from: egui::Pos2, to: egui::Pos2, steps: usize)` on `Shell`: like `drag_view3d` with Ctrl up, but with `Modifiers { shift: true, ..Modifiers::default() }` through `drag_through`.
  - `pub(super) fn lock(shell: &mut Shell, id: ObjectId)` in `view3d/tests/picking.rs` and `pub(super) fn snapshot_with_steps(shell: &mut Shell) -> Arc<Snapshot>` in `view3d/tests/grab.rs` (visibility only).

- [ ] **Step 1: Build the press rule and the box** in `view.rs` and `cloth.rs` as the rules above say. The box's release runs in the frame where the primary button is up and `boxing` is real: `rect = ScreenRect::spanning(from, to)`; the ids are `built.pickable` filtered by `solid_in_rect`, then `self.cloth.boxed(...)`; the selection is `after_box(&built.key.selection, &ids, shift)`. Keep `with_select_active_no_gizmo_shows`, `the_gizmo_does_not_move_a_locked_primitive` and `a_press_eleven_points_from_a_ring_drags_and_thirteen_does_not` in `view3d/tests/gizmo.rs` passing unchanged: they drag off every handle and assert only that nothing moved. Run `node scripts/limited-cargo.mjs cargo build -p seamwright`; expected: it builds.

- [ ] **Step 2: Picture.** Follow the Picture procedure. Set-up: `run_command` `scene.add_cube` and `scene.add_sphere`, then `scene.transform` with `objects` = [the cube], `position` = [[-300, 0, 0]] and again with [the sphere], [[300, 150, 0]]; `select {objects: []}`. Find the window points of the world points (-600, 600, 0) and (600, -100, 0) with `find_point`. `mouse {press}` at the first, `mouse {move}` in three steps to the second, take `picture {panel: "view3d.main"}` and save it as `view3d-box-in-progress.png`, then `mouse {release}` there and check with `read_project` that the selection holds both objects. The picture shows the rectangle over both objects. Close the program.

- [ ] **Step 3: Write the tests** in `view3d/tests/box_select.rs`. Helpers from `super::picking`: `add`, `selected`, `shell_with_view`, `lock`; from `super::cloth`: `shell_with_piece`, `the_piece`; from `super::grab`: `snapshot_with_steps`; from `crate::fixtures`: `Shell`, `object_ids`, `triple`. Local: `fn two_objects(shell: &mut Shell) -> (ObjectId, ObjectId)` adds a cube at (-300, 0, 0) and a sphere at (300, 150, 0) (default sizes: cube 200 mm, sphere radius 150 mm) and clears the selection; `fn screen(shell: &Shell, x: f64, y: f64, z: f64) -> egui::Pos2` is `shell.view3d_point(dvec3(x, y, z))`; `fn box_over(shell: &mut Shell, at: egui::Pos2, half: f32, shift: bool)` drags from `at - vec2(half, half)` to `at + vec2(half, half)` in 5 steps, with Shift when `shift`.

```rust
#[test]
fn a_box_from_empty_space_selects_two_primitives_with_select_and_with_move() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    for tool in [CMD_SELECT_TOOL, CMD_GIZMO_MOVE] {
        shell.run_command(tool);
        shell.select(&[]);
        let (from, to) = (screen(&shell, -600.0, 600.0, 0.0), screen(&shell, 600.0, -100.0, 0.0));
        shell.drag_view3d(from, to, false, 5);
        assert_eq!(selected(&shell), vec![cube, sphere], "{tool}");
    }
}

#[test]
fn a_box_over_one_corner_selects_the_cube() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[]);
    let corner = screen(&shell, 100.0, 200.0, 100.0);
    shell.drag_view3d(corner + vec2(40.0, -40.0), corner + vec2(-6.0, 6.0), false, 5);
    assert_eq!(selected(&shell), vec![cube]);
}

#[test]
fn a_box_selects_a_primitive_hidden_behind_another() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let ball = add(&mut shell, "sphere", dvec3(0.0, 60.0, -200.0), Some(40.0));
    shell.select(&[]);
    let at = screen(&shell, 0.0, 60.0, -200.0);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cube], "the cube hides the ball at this point");
    shell.select(&[]);
    box_over(&mut shell, at, 8.0, false);
    assert!(selected(&shell).contains(&ball));
}

#[test]
fn shift_adds_the_boxed_objects_to_the_selection() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    shell.select(&[cube]);
    let at = screen(&shell, 300.0, 150.0, 0.0);
    box_over(&mut shell, at, 20.0, true);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

#[test]
fn a_box_over_nothing_clears_the_selection() {
    let mut shell = shell_with_view();
    let (cube, _) = two_objects(&mut shell);
    shell.select(&[cube]);
    let at = screen(&shell, 0.0, 700.0, 0.0);
    box_over(&mut shell, at, 20.0, false);
    assert!(selected(&shell).is_empty());
}

#[test]
fn a_box_leaves_out_a_locked_primitive() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    lock(&mut shell, cube);
    shell.select(&[]);
    shell.drag_view3d(screen(&shell, -600.0, 600.0, 0.0), screen(&shell, 600.0, -100.0, 0.0), false, 5);
    assert_eq!(selected(&shell), vec![sphere]);
}

#[test]
fn a_box_takes_a_piece_but_not_its_pin() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    // set-up: one pin at the piece's flat vertex 0, added as add_pin_at in view3d/tests/pins.rs adds it
    let pin = [("piece", Value::Ref(Some(piece))), ("anchor", Value::Point(DVec2::ZERO)), ("at", Value::Point3(dvec3(0.0, 600.0, 300.0)))];
    shell.run_pattern("sim.add_pin", &pin);
    shell.select(&[]);
    let rect = shell.app().view3d_rect().unwrap();
    shell.drag_view3d(rect.min + vec2(5.0, 5.0), rect.max - vec2(5.0, 5.0), false, 5);
    assert_eq!(selected(&shell), vec![piece]);
}

#[test]
fn escape_drops_the_box_and_keeps_the_selection() {
    let mut shell = shell_with_view();
    let (cube, _) = two_objects(&mut shell);
    shell.select(&[cube]);
    let (from, to) = (screen(&shell, 0.0, 700.0, 0.0), screen(&shell, 600.0, -100.0, 0.0));
    shell.press_view3d(from, false);
    for step in 1..=5 { shell.move_view3d(from + (to - from) * (step as f32 / 5.0)); }
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(selected(&shell), vec![cube]);
    let check = shell.app().session().check_state(&CommandId::parse(CMD_GIZMO_MOVE).unwrap());
    assert_eq!(check, Some((CheckKind::Choice, true)));
}

#[test]
fn a_three_point_drag_is_a_click() {
    let mut shell = shell_with_view();
    let (_, sphere) = two_objects(&mut shell);
    shell.run_command(CMD_SELECT_TOOL);
    let at = screen(&shell, 300.0, 150.0, 0.0);
    shell.press_view3d(at, false);
    shell.move_view3d(at + vec2(3.0, 0.0));
    shell.release_view3d(at + vec2(3.0, 0.0));
    assert_eq!(selected(&shell), vec![sphere]);
}

#[test]
fn with_pin_active_a_drag_selects_nothing() {
    let mut shell = shell_with_view();
    two_objects(&mut shell);
    shell.run_command(CMD_PIN_TOOL);
    let objects = object_ids(&shell).len();
    shell.drag_view3d(screen(&shell, -600.0, 600.0, 0.0), screen(&shell, 600.0, -100.0, 0.0), false, 5);
    assert!(selected(&shell).is_empty());
    assert_eq!(object_ids(&shell).len(), objects);
}

#[test]
fn a_box_dragged_up_and_left_selects_what_it_covers() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    shell.drag_view3d(screen(&shell, 600.0, -100.0, 0.0), screen(&shell, -600.0, 600.0, 0.0), false, 5);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

#[test]
fn a_box_released_outside_the_view_selects_what_it_covers() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    let rect = shell.app().view3d_rect().unwrap();
    let from = screen(&shell, -600.0, 600.0, 0.0);
    let to = egui::pos2(screen(&shell, 600.0, -100.0, 0.0).x, rect.max.y + 30.0);
    shell.drag_view3d(from, to, false, 5);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

#[test]
fn timed_a_box_during_a_simulation_selects_the_running_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[]);
    shell.run(CMD_SIMULATE, ParamValues::new());
    snapshot_with_steps(&mut shell);
    let rect = shell.app().view3d_rect().unwrap();
    shell.drag_view3d(rect.min + vec2(5.0, 5.0), rect.max - vec2(5.0, 5.0), false, 5);
    assert_eq!(selected(&shell), vec![piece]);
}
```

In `view3d/tests/mod.rs`, beside the `after_click` tests (helper `id(raw)` is there):

```rust
#[test]
fn after_box_replaces_the_selection_or_adds_to_it() {
    assert_eq!(after_box(&[id(1)], &[id(2), id(3)], false), vec![id(2), id(3)]);
    assert_eq!(after_box(&[id(1), id(2)], &[id(2), id(3)], true), vec![id(1), id(2), id(3)]);
    assert_eq!(after_box(&[id(1)], &[], false), Vec::<ObjectId>::new());
    assert_eq!(after_box(&[id(1)], &[], true), vec![id(1)]);
}
```

The world points above assume the default Free camera of a new document (eye (0, 1000, 2000), looking at the origin) and the headless 1280 by 800 window. If a point falls off the view or on an object where the test needs empty space, move it and keep the assertion; say so in the report.

- [ ] **Step 4: Check each new test fails without the change and passes with it** (set aside, by the patch method of the Global Constraints, `view.rs` and `cloth.rs`; keep `fixtures.rs` and the visibility changes). Expected without the change: the box tests find the selection unchanged; `after_box_replaces_the_selection_or_adds_to_it` fails to compile, which counts because it names the new function.

- [ ] **Step 5: Run the related tests.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d:: app::tests::primitives app::tests::context_menus control::tests --skip timed_`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- timed_a_box_during_a_simulation_selects_the_running_piece timed_with_select_active_a_press_on_running_cloth timed_dragging_cloth_pulls --test-threads=1`. Expected: all pass.

- [ ] **Step 6: Commit** after `pnpm gate:commit` passes, with the message "Decide each left press in the 3D view in one order and add box select".

### Task 4: Direct drag

The owner asked to grab a selected piece or primitive anywhere and move it without aiming for a handle, only while a tool that moves is active: Move or Transform. The object follows the pointer parallel to the screen (the owner's pick). This task adds rule 5 of the press rule built in Task 3 and the drag itself.

Rules this task builds, from the design:
- Rule 5 of the press rule: Move or Transform is active (`self.shared.tool()` is `View3dTool::Move` or `View3dTool::Transform`), no simulation runs, and the nearest unlocked object under the pointer (`self.cloth.pick_nearest(&built.pickable, &ray, true)`) is a selected primitive in `built.targets` or a selected piece in `built.pieces`: a **direct drag in waiting**, anchored at the hit point (`ray.origin + ray.dir * t`). It comes after the handle (rule 4) and before the box (rule 6). With Select, Rotate, Scale or Pin active, or on any other object, the press falls through to the box as before.
- It becomes real after `CLICK_SLOP_POINTS` (4 points) of travel; a release before that is a click. Escape while it waits drops it; nothing has changed.
- The objects moved are the ones a Move handle moves: `built.targets` and `built.pieces` at the press (locked objects and pieces with no drawn cloth are not in them).
- The move is `screen_move(camera, viewport, anchor, pointer, gizmo.snap)` (Task 1), with `pointer.from` the press point. Primitives get `position + delta`; pieces get `position + delta` and keep their rotation. Ctrl or the move snap toggle rounds the screen-right and screen-up parts to the move step.
- One drag is one undo step: every step sends one `scene.transform` run with `objects` (primitives, then pieces) and `position`, under the drag's `GestureId`, for the current pointer place, as an arrow drag does (`step_drag`, `drag_runs`). Escape restores the objects (`cx.cancel_gesture`).
- The handles are drawn during the drag as they are during a handle drag: the gizmo frozen at the press, with no handle highlighted.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs` (`Grip`, `Drag::grip`, the field `waiting`, rule 5 in `begin_waiting`, `drag_runs`, the highlight, the module doc)
- Create: `src/seamwright-ui/src/view3d/tests/direct_drag.rs`; Modify: `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod direct_drag;`)

**Interfaces:**
- Consumes: `screen_move(&Camera, DVec2, DVec3, GizmoPointer, GizmoSnap) -> DVec3` (Task 1); `View3dTool::Transform`, `CMD_GIZMO_TRANSFORM` (Task 2); `begin_waiting`, `BoxDrag`, `View3dView::boxing`, `lock` in `view3d/tests/picking.rs` (Task 3).
- Produces (Task 5 reads them):
  - In `view.rs`: `enum Grip { Handle(Handle), Screen(DVec3) }` (`Screen` holds the anchor, world millimetres); the field `Drag::handle` becomes `Drag::grip: Grip`; the rest of `Drag` (`gizmo`, `start`, `pieces`, `from`, `last`, `gesture`, `sent`) keeps its meaning. A direct drag is a `Drag` with `grip: Grip::Screen(anchor)`, `gizmo` the idle gizmo at the press, `start: built.targets.clone()`, `pieces: built.pieces.clone()`.
  - The field `View3dView::waiting: Option<(DVec2, DVec3)>`: the press point (view points) and the anchor of a direct drag in waiting.
  - In `view3d/tests/direct_drag.rs`, for the readout tests of Task 5: `pub(super) fn big_cube(shell: &mut Shell) -> ObjectId`, `pub(super) const PRESS: DVec3` and `pub(super) fn off_handles(shell: &Shell, centre: DVec3, world: DVec3) -> egui::Pos2` (described in Step 3).

- [ ] **Step 1: Build the direct drag** as the rules say. `lists_of` stays for handles; a `Grip::Screen` drag changes only `"position"`. Run `node scripts/limited-cargo.mjs cargo build -p seamwright`; expected: it builds.

- [ ] **Step 2: Picture.** Follow the Picture procedure. Set-up: `run_command` `scene.add_cube`, then `scene.transform` with `objects` = [the cube] and `width`, `height`, `depth` = [800] each (a cube 800 mm on each side, selected, Move active). Find the window point of (-350, 50, 400) (on the cube's front face, away from the handles) and of (-250, 50, 400). `mouse {press}` at the first, `mouse {move}` in three steps to the second, take `picture {panel: "view3d.main"}` and save it as `view3d-direct-drag.png`, `mouse {release}`, and check with `read_project` that the cube's position is about (100, 0, 0). Close the program.

- [ ] **Step 3: Write the tests** in `view3d/tests/direct_drag.rs`. Helpers from `super::picking`: `add`, `selected`, `shell_with_view`, `lock`; from `super::cloth`: `drawn_cloths`, `centre_of`; from `crate::fixtures`: `Shell`, `triple`, `undo_len`. Local:
  - `pub(super) fn big_cube(shell: &mut Shell) -> ObjectId`: adds a cube at the origin and sets `width`, `height` and `depth` to `Value::mm(800.0)` through `scene.transform` (set-up); the cube is selected and its centre is (0, 400, 0).
  - `pub(super) const PRESS: DVec3 = DVec3::new(-350.0, 50.0, 400.0);`, a point on that cube's front face.
  - `pub(super) fn off_handles(shell: &Shell, centre: DVec3, world: DVec3) -> egui::Pos2`: the screen point of `world`, after asserting that `Gizmo { mode, centre, axes: DMat3::IDENTITY, snap: GizmoSnap::default() }.hit(...)` is `None` there for each of the four modes (camera from the active pose, viewport and view-local point from `shell.app().view3d_rect()`, as `fixtures::centre_and_unit` builds them). It keeps the tests about direct drag and not about handles.
  - `fn piece_and_press(shell: &mut Shell) -> (ObjectId, DVec3)`: runs `pattern.create_rectangle` with `width` 1000 mm and `height` 800 mm (set-up), selects the piece, and returns it with the point `centre + (corner - centre) * 0.8`, where `centre` is `centre_of` its drawn cloth and `corner` the cloth vertex farthest from it.

```rust
#[test]
fn with_move_a_drag_on_a_selected_cube_moves_it_by_the_pointer_travel_in_one_undo_step() {
    let mut shell = shell_with_view();
    let cube = big_cube(&mut shell);
    let before = undo_len(&shell);
    let from = off_handles(&shell, dvec3(0.0, 400.0, 0.0), PRESS);
    shell.drag_view3d(from, shell.view3d_point(PRESS + DVec3::X * 100.0), false, 5);
    let moved = triple(&shell, cube, "position");
    assert!((moved - dvec3(100.0, 0.0, 0.0)).length() < 0.5, "{moved}");
    assert_eq!(undo_len(&shell), before + 1);
    shell.run_command("seamwright.undo");
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
}

#[test]
fn escape_during_a_direct_drag_restores_the_cube() {
    // set-up as in the first test; then press at PRESS and five moves to PRESS + X * 100
    assert!(triple(&shell, cube, "position").x > 50.0);
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), before);
}

#[test]
fn a_ctrl_direct_drag_snaps_each_screen_part_to_the_move_step() {
    // drag_view3d(PRESS, PRESS + X * 47, ctrl = true, 5); X is the screen-right axis of this camera
    let moved = triple(&shell, cube, "position");
    assert!((moved.x - 50.0).abs() < 1e-9 && moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9, "{moved}");
}

#[test]
fn with_select_rotate_or_scale_a_drag_on_a_selected_cube_moves_nothing() {
    for tool in [CMD_SELECT_TOOL, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE] {
        // shell_with_view, big_cube, run_command(tool), select(&[cube]), drag PRESS -> PRESS + X * 100
        assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO, "{tool}");
        assert_eq!(undo_len(&shell), before, "{tool}");
    }
}

#[test]
fn a_direct_drag_moves_a_selected_piece() {
    // piece_and_press; drag from the press point to press + X * 100
    let moved = triple(&shell, piece, "position");
    assert!((moved - (start + dvec3(100.0, 0.0, 0.0))).length() < 0.5, "{moved}");
}

#[test]
fn a_direct_drag_moves_every_selected_object() {
    // big_cube and a sphere added at (900, 150, 0); select both; drag PRESS -> PRESS + X * 100
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
    assert!((triple(&shell, sphere, "position") - dvec3(1000.0, 150.0, 0.0)).length() < 0.5);
}

#[test]
fn a_direct_drag_leaves_a_selected_locked_object() {
    // big_cube and a sphere at (900, 150, 0), lock(sphere), select both; drag PRESS -> PRESS + X * 100
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
    assert_eq!(triple(&shell, sphere, "position"), dvec3(900.0, 150.0, 0.0));
}

#[test]
fn a_three_point_drag_on_a_selected_cube_is_a_click_and_moves_nothing() {
    // press at PRESS, move 3 points right, release there
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), before);
    assert_eq!(selected(&shell), vec![cube]);
}

#[test]
fn a_press_on_an_unselected_object_starts_a_box_and_moves_nothing() {
    // big_cube selected and a sphere at (900, 150, 0) not selected; drag from the sphere's centre 60 points right
    assert_eq!(triple(&shell, sphere, "position"), dvec3(900.0, 150.0, 0.0));
    assert_eq!(triple(&shell, cube, "position"), DVec3::ZERO);
}

#[test]
fn with_transform_a_direct_drag_moves_the_cube() {
    // run_command(CMD_GIZMO_TRANSFORM), select(&[cube]); drag PRESS -> PRESS + X * 100
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
}

#[test]
fn under_an_orthographic_camera_a_direct_drag_moves_by_the_pointer_travel() {
    // run_command(CMD_PROJECTION_ORTHOGRAPHIC) after big_cube; off_handles again; drag PRESS -> PRESS + X * 100
    assert!((triple(&shell, cube, "position") - dvec3(100.0, 0.0, 0.0)).length() < 0.5);
}
```

A test above whose set-up is a comment builds `shell`, `cube` (or `piece` and its `start` position), `before = undo_len(&shell)` and the screen points as the first test does; its assertions are as written. The world points assume the default Free camera of a new document (eye (0, 1000, 2000), looking at the origin), whose screen-right axis is world X, and the headless 1280 by 800 window. If `off_handles` fails for `PRESS`, pick another point on the front face (z = 400) and keep the assertions; say so in the report.

- [ ] **Step 4: Check each new test fails without the change and passes with it** (set aside, by the patch method of the Global Constraints, `view.rs`; without it the moving tests find the cube where it was, and the tests that assert nothing moved pass both ways only where they guard rule order: `with_select_rotate_or_scale_a_drag_on_a_selected_cube_moves_nothing`, `a_three_point_drag_on_a_selected_cube_is_a_click_and_moves_nothing` and `a_press_on_an_unselected_object_starts_a_box_and_moves_nothing` are checked by taking out the condition each one rests on, as the Global Constraints say).

- [ ] **Step 5: Run the related tests.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d:: app::tests::primitives control::tests --skip timed_`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- timed_a_draped_piece_keeps_its_drape_when_moved timed_the_gizmo_is_hidden_while_simulating --test-threads=1`. Expected: all pass.

- [ ] **Step 6: Commit** after `pnpm gate:commit` passes, with the message "Move selected objects in the 3D view by dragging them, parallel to the screen, with Move or Transform".

### Task 5: The drag readout

The owner asked for the amount of a move, turn or scale to show beside the pointer during a drag. This task adds that readout for every handle drag and for the direct drag of Task 4.

Rules this task builds, from the design:
- During a handle drag and a direct drag, a short text sits beside the pointer and follows it: it appears when the drag starts (the press on a handle; the 4-point threshold for a direct drag) and goes when the drag ends (release or Escape). A box and a cloth grab have no readout.
- What it shows is the amount applied, after snapping, as the gizmo reports it (`Gizmo::amount`, Task 1); the view does not work it out from the moved objects. A direct drag shows `DragAmount::Moved` of the length of the `screen_move` it applied.

| Drag | `DragAmount` | Text (millimetres, degrees) |
|---|---|---|
| Arrow | `Along` | `-125.00 mm` |
| Plane square, direct drag | `Moved` | `125.00 mm` |
| Ring | `Turned` | `45.00 °` |
| Scale box, centre box | `Factor` | `× 1.250` |

- Lengths and angles use the person's display units through `display_number(units, Unit::Millimetre | Unit::Radian, value)` in `src/seamwright-ui/src/units.rs` (the number text the rest of the program uses). The factor is `display_number(units, Unit::Dimensionless, factor)` inside a new translatable text, `Text::View3dReadoutFactor`, English `× {factor}`.
- The text is a real label in an `egui::Area` (id `"view3d.readout"`, order `egui::Order::Tooltip`, not interactable) placed 16 points right of and 16 points below the pointer, so a test and the control layer can read it and it shows in a window with no GPU. It is given the accessibility role `Role::Status`, and `Role::Status` joins the roles the control layer lists, so a caller of `list_controls` sees it with kind `status`. Reason: `CONTROL_ROLES` lists only what a person acts on, and a plain label would not be listed.

**Files:**
- Create: `src/seamwright-ui/src/view3d/readout.rs` (`readout_text`), test body `src/seamwright-ui/src/view3d/readout/tests.rs`
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`mod readout;`)
- Modify: `src/seamwright-ui/src/view3d/view.rs` (the field `readout`, set in `step_drag`, cleared where the drag ends; the label after the paint)
- Modify: `src/seamwright-ui/src/strings.rs` (`define_texts!` row), `src/seamwright-ui/strings/en.json` (`"view3d.readout_factor": "× {factor}"`)
- Modify: `src/seamwright-ui/src/control/controls.rs` (`Role::Status` in `CONTROL_ROLES`, whose length goes to 16; `mark_status`)
- Create: `src/seamwright-ui/src/view3d/tests/readout.rs`; Modify: `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod readout;`), `src/seamwright-ui/src/control/tests/like_real.rs`

**Interfaces:**
- Consumes: `DragAmount`, `Gizmo::amount`, `screen_move` (Task 1); `Grip`, `Drag::grip` (Task 4); `big_cube`, `PRESS`, `off_handles` in `view3d/tests/direct_drag.rs` (Task 4); `display_number`; `PanelContext::units()` and `PanelContext::strings()`.
- Produces:
  - `pub(super) fn readout_text(strings: &Strings, units: &DisplayUnits, amount: DragAmount) -> String` in `src/seamwright-ui/src/view3d/readout.rs`.
  - `Text::View3dReadoutFactor => "view3d.readout_factor"`.
  - `View3dView::readout: Option<(DVec2, DragAmount)>`: the pointer in view points and the amount of the drag under way.
  - `pub(crate) fn mark_status(response: &egui::Response)` in `src/seamwright-ui/src/control/controls.rs`: gives the response's node the role `Role::Status` and its text as label. Task 6 uses it for the status-bar line.

- [ ] **Step 1: Build the readout** as the rules say. Run `node scripts/limited-cargo.mjs cargo build -p seamwright`; expected: it builds.

- [ ] **Step 2: Pictures.** Follow the Picture procedure, with Task 4's set-up (a cube 800 mm on each side, selected, Move active). Press on the point (-350, 50, 400), move in three steps to (-250, 50, 400), take `picture {panel: "view3d.main"}` and save it as `view3d-readout-direct-drag.png`; release. Then run `view3d.gizmo_rotate` (set-up), press on the Y ring 45 degrees round from Z (the world point `centre + (Z cos 45° + X sin 45°) × 80 × unit`, where `unit` is the millimetres per point at the centre that `find_point` shows between the centre and a point 100 mm along X), move to 75 degrees in three steps with Ctrl held (`modifiers` `["ctrl"]`), take the picture and save it as `view3d-readout-ring.png`; release. The pictures show "100.00 mm" (or near it) and "30.00 °" beside the pointer. Close the program.

- [ ] **Step 3: Write the tests.** Unit tests in `view3d/readout/tests.rs`, with `strings = Strings::new(builtin_tables().unwrap(), "en").unwrap()` and `units = DisplayUnits::default()` (millimetres, degrees):

```rust
#[test]
fn an_arrow_amount_reads_as_a_signed_length() {
    assert_eq!(readout_text(&strings, &units, DragAmount::Along(-125.0)), "-125.00 mm");
}

#[test]
fn a_plane_amount_reads_as_a_length() {
    assert_eq!(readout_text(&strings, &units, DragAmount::Moved(125.0)), "125.00 mm");
}

#[test]
fn a_ring_amount_reads_as_degrees() {
    assert_eq!(readout_text(&strings, &units, DragAmount::Turned(FRAC_PI_4)), "45.00 °");
}

#[test]
fn a_scale_amount_reads_as_a_factor() {
    assert_eq!(readout_text(&strings, &units, DragAmount::Factor(1.25)), "× 1.250");
}

#[test]
fn the_readout_follows_the_display_units() {
    let other = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Radian };
    assert_eq!(readout_text(&strings, &other, DragAmount::Along(50.0)), "5.000 cm");
    assert_eq!(readout_text(&strings, &other, DragAmount::Turned(FRAC_PI_6)), "0.5236 rad");
}
```

Window tests in `view3d/tests/readout.rs`. Helpers from `super::picking`: `add`, `shell_with_view`; from `super::direct_drag`: `big_cube`, `PRESS`, `off_handles`; from `crate::fixtures`: `Shell`, `centre_and_unit`. Local: `fn hold_drag(shell: &mut Shell, from: egui::Pos2, to: egui::Pos2, ctrl: bool)` presses at `from` (`press_view3d`) and moves to `to` in 5 steps (`move_view3d`) without releasing; `fn cone(shell: &mut Shell) -> (ObjectId, DVec3, f64)` adds a cone at the origin (selected) and returns it with `centre_and_unit`.

```rust
#[test]
fn a_ctrl_arrow_drag_shows_the_snapped_distance_until_release() {
    let mut shell = shell_with_view();
    let (_, centre, unit) = cone(&mut shell);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + 47.0));
    hold_drag(&mut shell, from, to, true);
    assert!(shell.has("50.00 mm"));
    shell.release_view3d(to);
    assert!(!shell.has("50.00 mm"));
}

#[test]
fn an_arrow_drag_back_along_the_axis_shows_a_negative_distance() {
    // the cone; from = centre + X * 60 * unit, to = centre + X * (60 * unit - 47), Ctrl held
    assert!(shell.has("-50.00 mm"));
}

#[test]
fn a_ctrl_ring_drag_shows_the_snapped_angle() {
    // the cone, run_command(CMD_GIZMO_ROTATE); ring Y from 45 to 75 degrees as in
    // view3d/tests/gizmo.rs, with Ctrl held (a turn step of 15 degrees)
    assert!(shell.has("30.00 °"));
}

#[test]
fn a_ctrl_scale_drag_shows_the_snapped_factor() {
    // the cone, run_command(CMD_GIZMO_SCALE); from = centre + Y * 90 * unit, to = centre + Y * 90 * unit * 1.47, Ctrl held
    assert!(shell.has("× 1.500"));
}

#[test]
fn a_ctrl_direct_drag_shows_the_snapped_distance() {
    let mut shell = shell_with_view();
    big_cube(&mut shell);
    let from = off_handles(&shell, dvec3(0.0, 400.0, 0.0), PRESS);
    hold_drag(&mut shell, from, shell.view3d_point(PRESS + DVec3::X * 47.0), true);
    assert!(shell.has("50.00 mm"));
}
```

In `control/tests/like_real.rs` (helper `controls(shell)` is there):

```rust
/// During a handle drag the readout is listed as a status control a caller can read.
#[test]
fn the_drag_readout_is_listed_as_a_status_control() {
    // set-up: the 3D view in front and a selected cone; then a held Ctrl drag of 47 mm on the X arrow
    let listed = controls(&mut shell);
    assert!(listed.iter().any(|c| c.name == "50.00 mm" && c.kind == "status"), "{listed:?}");
}
```

A test above whose set-up is a comment builds its shell as the first test of its file does; its assertions are as written.

- [ ] **Step 4: Check each new test fails without the change and passes with it** (set aside, by the patch method of the Global Constraints, `view.rs`, `readout.rs` and the `CONTROL_ROLES` change; the unit tests fail to compile, which counts because they name the new function).

- [ ] **Step 5: Run the related tests.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d:: control:: strings::tests units --skip timed_`. Expected: all pass.

- [ ] **Step 6: Commit** after `pnpm gate:commit` passes, with the message "Show the amount of each 3D drag beside the pointer".

### Task 6: The hidden-handles line

The owner asked for a status-bar line that says why no handles show. This task adds it.

Rules this task builds, from the design:
- The line shows in the status bar's right-hand area, left of the 2D cursor text; the left side keeps the last message.
- It shows when all of these hold: a tool with handles is active (Move, Rotate, Scale or Transform), the 3D view drew in the previous frame, the selection is not empty, no handles show, and no drag is under way (no handle drag, direct drag, real box or cloth grab).
- The first line that fits is shown:

| When | `HiddenHandles` | Text |
|---|---|---|
| A simulation runs | `Running` | Handles are hidden while the simulation runs. |
| Scale is active and the selection has an unlocked piece and no unlocked primitive | `ScalePieces` | Scale has no handles for pieces. Set a piece's size in the 2D view. |
| The selection has primitives or pieces and all of them are locked | `Locked` | The selection is locked. |

- In any other case (only a pin selected, say) no line shows.
- The status bar is drawn before the dock in each frame, so it reads what the 3D view set in the previous frame. A line set by a view that did not draw in the previous frame is not shown: `hidden_handles(pass)` returns `None` when `frame + 1 < pass`, the rule `control/find.rs` uses for a shown view. When the view's line changes it requests one more frame (`ui.ctx().request_repaint()`) so the bar catches up at once.
- The line is a label marked with `mark_status` (Task 5), so a caller of `list_controls` sees it with kind `status`.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`HiddenHandles`, the `State` field, `set_hidden_handles`, `hidden_handles`)
- Modify: `src/seamwright-ui/src/view3d/view.rs` (`Built::all_locked`; the line worked out after the gizmo step and handed to `set_hidden_handles`)
- Modify: `src/seamwright-ui/src/status.rs` (`show` takes a third text)
- Modify: `src/seamwright-ui/src/app.rs` (passes the line to `status::show`)
- Modify: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json` (three rows and lines)
- Create: `src/seamwright-ui/src/view3d/tests/hidden_line.rs`; Modify: `src/seamwright-ui/src/view3d/tests/mod.rs` (`mod hidden_line;`), `src/seamwright-ui/src/control/tests/like_real.rs`

**Interfaces:**
- Consumes: `mark_status` (Task 5); `View3dView::boxing` (Task 3); `View3dView::drag`, `View3dView::grab`, `View3dView::running`; `lock` in `view3d/tests/picking.rs` and `snapshot_with_steps` in `view3d/tests/grab.rs` (Task 3 made both `pub(super)`).
- Produces:

```rust
// src/seamwright-ui/src/view3d/mod.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HiddenHandles { Running, ScalePieces, Locked }
impl HiddenHandles { pub(crate) fn text(self) -> Text; }
impl View3dShared {
    pub(crate) fn set_hidden_handles(&self, line: Option<HiddenHandles>) -> bool;  // true when the line changed
    pub(crate) fn hidden_handles(&self, pass: u64) -> Option<HiddenHandles>;      // None when the view did not draw in the pass before this one
}

// src/seamwright-ui/src/status.rs
pub(crate) fn show(
    ui: &mut egui::Ui, strings: &Strings, session: &Session, message: Option<&str>,
    (canvas, view3d, remote): (Option<&str>, Option<&str>, Option<&str>),
    tool_prompt: impl FnOnce(&mut egui::Ui) -> bool,
);
```

- Texts: `StatusHandlesRunning => "status.handles_running"`, `StatusHandlesScalePieces => "status.handles_scale_pieces"`, `StatusHandlesLocked => "status.handles_locked"`, with the English of the table above.
- `Built::all_locked: bool`: the selection holds at least one primitive or piece, and every one of them is locked.

- [ ] **Step 1: Build the line** as the rules say. In `app.rs` the text is `self.view3d.hidden_handles(ui.ctx().cumulative_pass_nr())` mapped through `env.strings.text(line.text())`, passed beside `canvas_text` and `remote_text`. Update the doc of `status::show` and the module doc of `status.rs` to name the 3D text. Run `node scripts/limited-cargo.mjs cargo build -p seamwright`; expected: it builds.

- [ ] **Step 2: Picture.** Follow the Picture procedure. Set-up: `run_command` `pattern.create_rectangle` with `width` and `height` 600 mm (a piece, selected), then `view3d.gizmo_scale`. Bring the 3D view to the front, take `picture` with no `panel` (the whole window) and save it as `status-bar-hidden-handles-line.png`. It shows "Scale has no handles for pieces. Set a piece's size in the 2D view." in the status bar's right-hand area. Close the program.

- [ ] **Step 3: Write the tests** in `view3d/tests/hidden_line.rs`. Helpers from `super::picking`: `add`, `shell_with_view`, `lock`; from `super::cloth`: `shell_with_piece`, `the_piece`; from `super::grab`: `snapshot_with_steps`. Local: `const RUNNING: &str = "Handles are hidden while the simulation runs.";`, `const SCALE_PIECES: &str = "Scale has no handles for pieces. Set a piece's size in the 2D view.";`, `const LOCKED: &str = "The selection is locked.";` and `fn lines(shell: &Shell) -> Vec<&'static str>` (those of the three that `shell.has`).

```rust
#[test]
fn with_scale_and_only_a_piece_selected_the_scale_line_shows() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    shell.run_command(CMD_GIZMO_SCALE);
    assert_eq!(lines(&shell), vec![SCALE_PIECES]);
}

#[test]
fn with_a_locked_selection_the_locked_line_shows() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    lock(&mut shell, cube);
    shell.select(&[cube]);
    assert_eq!(lines(&shell), vec![LOCKED]);
}

#[test]
fn timed_while_a_simulation_runs_the_running_line_shows() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    shell.run(CMD_SIMULATE, ParamValues::new());
    snapshot_with_steps(&mut shell);
    assert_eq!(lines(&shell), vec![RUNNING]);
}

#[test]
fn no_line_shows_while_handles_show() {
    let mut shell = shell_with_view();
    add(&mut shell, "cube", DVec3::ZERO, None);
    for tool in [CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM] {
        shell.run_command(tool);
        assert!(lines(&shell).is_empty(), "{tool}");
    }
}

#[test]
fn with_select_active_no_line_shows() {
    // a locked, selected cube as in with_a_locked_selection_the_locked_line_shows, then run_command(CMD_SELECT_TOOL)
    assert!(lines(&shell).is_empty());
}

#[test]
fn no_line_shows_while_the_3d_view_is_behind_another_tab() {
    // a locked, selected cube; assert_eq!(lines(&shell), vec![LOCKED]); then shell.show_panel("canvas.pattern")
    assert!(lines(&shell).is_empty());
}
```

In `control/tests/like_real.rs`:

```rust
/// The hidden-handles line is listed as a status control a caller can read.
#[test]
fn the_hidden_handles_line_is_listed_as_a_status_control() {
    // set-up: the 3D view in front and a locked, selected cube
    let listed = controls(&mut shell);
    assert!(listed.iter().any(|c| c.name == "The selection is locked." && c.kind == "status"), "{listed:?}");
}
```

A test above whose set-up is a comment builds its shell as the test it names does; its assertions are as written. Check first, after Step 1's build, that `show_panel("canvas.pattern")` puts the 2D view's tab in front of the 3D view's in the default layout (they share a tab group). If they do not share a group, hide the 3D view another way the fixtures offer and say which in the report.

- [ ] **Step 4: Check each new test fails without the change and passes with it** (set aside, by the patch method of the Global Constraints, `view3d/mod.rs`, `view.rs`, `status.rs` and `app.rs`). `no_line_shows_while_handles_show`, `with_select_active_no_line_shows` and `no_line_shows_while_the_3d_view_is_behind_another_tab` pass both ways; check each by taking out the condition it rests on, as the Global Constraints say.

- [ ] **Step 5: Run the related tests.** Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d:: control:: status strings::tests app::tests --skip timed_`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- timed_while_a_simulation_runs_the_running_line_shows --test-threads=1`. Expected: all pass.

- [ ] **Step 6: Commit** after `pnpm gate:commit` passes, with the message "Say in the status bar why the 3D view shows no handles".

### Task 7: Documents and skills

The owner asked for the five additions; this task records them where the project's rules require: the tracking documents and the skills of the scene, interface, render and core areas. It changes no code.

Documentation rules: what a documentation sentence may claim is governed by `.claude/doc-truthfulness-rules.md`; read it first. Each sentence states what the code does now; check each against the code on the branch.

**Files:**
- Modify: `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/HISTORY.md`
- Modify: `.claude/skills/seamwright-codebase-scene/SKILL.md`; Create: `.claude/skills/seamwright-codebase-scene/references/modules-and-sources.md`; Modify: `.claude/skills/seamwright-codebase-scene/references/picking-in-the-3d-view.md`, `.claude/skills/seamwright-codebase-scene/references/cameras-and-views.md`
- Modify: `.claude/skills/seamwright-codebase-ui/SKILL.md`, `.claude/skills/seamwright-codebase-ui/references/view3d.md`, `.claude/skills/seamwright-codebase-ui/references/control-driver.md`, `.claude/skills/seamwright-codebase-ui/references/menus.md`
- Modify: `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md`

**Interfaces:**
- Consumes: the names Tasks 1 to 6 produced: `GizmoMode::Transform`, `TRANSFORM_ARROW_LENGTH`, `HIT_TIE`, `DragAmount`, `Gizmo::amount`, `ScreenRect`, `solid_in_rect`, `cloth_in_rect`, `screen_move`, `CMD_GIZMO_TRANSFORM`, `View3dTool::Transform`, `BoxDrag`, `begin_waiting`, `after_box`, `ClothLayer::boxed`, `Grip`, `readout_text`, `mark_status`, `Role::Status` in `CONTROL_ROLES`, `HiddenHandles`, `set_hidden_handles`, `hidden_handles`, `drag_view3d_shift`.
- Produces: no code.

- [ ] **Step 1: Tracking documents.**
  1. `docs/TODO.md`: remove the two lines "Show why E shows no handles when only a piece is selected: …" and "Show why no handles appear during a simulation or on a locked object; …"; both are built.
  2. `docs/OPEN_BUGS.md`: in the entry about a keymap saved before the 3D tool keys existed, "W, E or R" becomes "W, E, R or T".
  3. `docs/HISTORY.md`: append a section at the end, headed `## <date> — 3D view: box select, direct drag, drag readout, hidden-handles line and the Transform tool`, with `<date>` from `date +%Y-%m-%d`, and one bullet per addition saying what a person can now do, plus one bullet naming the new listed control role. Earlier content is not edited.
  4. `docs/PLAN.md` holds no item for these five; leave it.

- [ ] **Step 2: Scene skill, size first.** Measure `SKILL.md` in characters (PowerShell `[IO.File]::ReadAllText(<path>).Length`). It is about 19,900 characters, under the 20,000 limit by less than what this task adds. Move the whole `## Modules and sources` section into the new reference file `references/modules-and-sources.md` and leave under that heading in `SKILL.md` one line routing to it. Then add: the left-press order (six rules, first match wins, the 4-point threshold, `grabbed` set when a box or direct drag becomes real); box select (what it takes, Shift at release, hidden objects count, pins never, the near-plane clip); direct drag (Move or Transform only, the screen-parallel plane through the pressed point, one `scene.transform` gesture, `Grip::Screen`); the Transform handle set, its 110-point arrows and the tie order with `HIT_TIE`; `DragAmount` and the readout; the hidden-handles line and its one-frame lag. Put the detail in `references/picking-in-the-3d-view.md` and the camera-plane maths of `screen_move` in `references/cameras-and-views.md`; `SKILL.md` gets the invariants and gotchas only. Measure again: under 20,000 characters.

- [ ] **Step 3: Interface, render and core skills.** In the interface skill: the sixth 3D tool and its key T in the tool and slot lists (`references/view3d.md`, `references/menus.md`); `Role::Status` in the listed roles and `mark_status` (`references/control-driver.md`); the third status-bar text (`SKILL.md` if it describes `status::show`, else `references/view3d.md`); the fixture `drag_view3d_shift` where the fixtures are listed. In the render skill: the `screen` module (`ScreenRect`, `solid_in_rect`, `cloth_in_rect`, `screen_move`) and `DragAmount`. In the core skill: only what its crate map or invariants name that changed; if nothing changed there, leave it and say so in the report. Measure every `SKILL.md` you edit after the edit; each stays under 20,000 characters.

- [ ] **Step 4: Check.** Run `pnpm lint:doc-sync`; expected: passes. Run `pnpm gate:commit`; expected: every gate passes.

- [ ] **Step 5: Commit** with the message "Record box select, direct drag, the drag readout, the hidden-handles line and the Transform tool in the skills and docs".
