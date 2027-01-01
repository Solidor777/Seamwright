# History

> Completed milestones and work log. Append-only: add new dated sections at the end and never edit an earlier one.

## 2026-10-14 — Project bootstrap

- Created the package manifest, the private GitHub repository and the noreply commit identity.
- Added the gate system: commit and push tiers with a tree-keyed push receipt, git hooks, CI matrix, and the file-size, inline-test, suppression, comment, module-doc, identity, privacy and documentation-sync checks.
- Added the git-bypass guard for agent sessions.
- Created the Rust workspace with the `seamwright` server binary and the Rust gate steps.
- Extended the agent guard to deny force pushes, hard resets, amends, rebases and history-destroying plumbing.
- Added the documentation-sync gate (tracking-document categories, append-only work log, logged deferrals, path references) and the debug-code gate.

## 2026-11-12 — Research, roadmap and workspace setup

- Added studies of the open reference programs under `docs/research/`: drafting (Valentina, Seamly2D), draping and UV unwrapping (Blender), Rust CAD structure (cadcraft, OpenCADStudio), and the interface of each.
- Added a specification of the commercial project file format from sample-file analysis.
- Added a capability inventory of 501 entries from the commercial program's 828 public manual pages, with a scope tag on each entry.
- Added a ranked list of cloth simulation reference candidates.
- Wrote the architecture document and a roadmap of 16 milestones mapped to the inventory.
- Rewrote the project instruction file from the development kit template, with a table of every gate.
- Added the core codebase skill, a hook that names the owning skill for a touched path, and coder, spec-reviewer and code-reviewer agents with escalation twins.
- Removed the mobile requirement from the project rules.

## 2026-11-13 — Gate tooling gaps and licence setup

- Added the shared comment pattern file and its loader, and a write-time comment guard that reads the same file.
- Widened the comment scan to every string literal, declared identifier and file name.
- Added a tracked exemption list for the comment scan and removed the in-source line marker.
- Added the test-seam gate for public items named like test helpers.
- Added a test that fails on a permanent-delete call in any tracked script.
- Added the documentation truthfulness rules and named them in the project instruction file.
- Added the checker harness: every checker has a self-test, prints a ruleset ID beside its result and exits with a fault when it scans nothing.
- Added the licence header gate with the provenance list, the SPDX line on every authored source file, the GPL-3.0 text, the licence metadata in the manifests and the README.
- Added the shared folder helper for temporary files.
- Logged the gate audit against the development kit specification to the deferral backlog.
- Read the required status checks on the remote: the result is UNKNOWN, because the hosting plan does not expose branch rules for a private repository.

## 2026-11-19 — Milestone 1: Foundations

- Created the eight workspace crates and the crate dependency gate, which keeps the interface toolkit out of the engine crates and enforces the allowed direction between workspace crates.
- Built the document core, the registries, the mod interface, translatable engine messages and the native file format.
- Built the application shell: window, menu bar, docking panels, named layouts, layout reset, command palette, shortcut dispatch, context menus, closing documents with an unsaved-changes prompt, and a toolbar with Font Awesome Free icons.
- Built the schema-driven property panel.
- Added autosave, crash recovery (stale copies moved to the recycle bin), recent files and session restore.
- Added preferences: theme, language, units, keymap editing and navigation mapping.
- Added the English string catalogue, engine message rendering, and accessibility support, with tests that reach each control by keyboard.
- Added the executable's native file pickers, log file, and a console hidden in Windows release builds.
- Wrote the codebase skills for the document, command and interface crates.
- Added the exit tests: an empty document opens, saves and reloads, and every shell action runs from menu, palette and shortcut, in the default window and in an 800 by 600 window.

## 2026-11-30 — Milestone 2: 2D pattern core

- Built the geometry crate: lines, Bezier, conic and spline curves, length, intersection, offset, flattening and side extremes.
- Built the pattern model in the document crate: points, segments, contours, pieces and guides, with their schemas and typed views.
- Added piece creation: polygon, rectangle, ellipse, spiral and freehand curve, by tool and by typed values.
- Built the 2D canvas renderer and its host panel: pan, zoom, zoom to fit, zoom to selection, grid, rulers and guide lines.
- Added internal lines and shapes, holes, and replication with count and interval.
- Added selection of pieces, points and segments by click, box and lasso, select all, invert, select same, and lock.
- Added transforms: move, rotate, scale, flip, pivot, typed values, arrow-key nudge, align and distribute.
- Added point and curve editing: add point, split by length or ratio, intersection points, convert point type, handle and curvature edit, smooth corner, round corner and reduce point count.
- Added snapping to geometry, grid and guides with smart guides; the grid snap step is its own setting, typed with fractions.
- Added 2D measurement and the edge-walking length comparison.
- Added copy, paste, mirror paste and delete with dependents handled; every paste reads the system clipboard first.
- Engine additions: list values and parameters, gesture cancel, pointer tool input, `ToolDef::values`, `Fragment` with `Transaction::insert_fragment`, the session clipboard, `CommandDef::with_prompt`, `CommandDef::with_system_clipboard_read`, `CommandDef::with_start` with `InterfaceSettings`, and `ToolView`.
- Shell additions: the canvas panel and its modes, the parameter prompt layout, the system clipboard bridge and the snap step field.
- Wrote the geometry, render and pattern codebase skills and updated the document, command and interface skills.
- Added the exit tests: a bodice block is drawn by hand, edited, saved and reloaded with identical geometry.
- CI installs a software Vulkan driver on Linux so the canvas tests render there.

## 2026-12-04 — Menu organisation

- Rebuilt the menu bar as eight menus (File, Edit, View, Tools, Piece, Draft, Window, Help) from a fixed skeleton of named sections and submenus, with one separator between sections; `menu_skeleton` pins the bar order, that every placeable section is named once and that no submenu holds a submenu.
- Added section and tool placement: `UiRegistrar::menu_item` and `tool_item` take a `Menu` or a `MenuSection`, the built-in tree places every built-in command and tool (`builtin_tree`), a mod places into a built-in section, and what no mod placed shows in an automatic Tools submenu per namespace. `menu_tree` has one outline test per menu.
- Added check and radio marks: `CommandDef::with_checked` and `Session::check_state`; the canvas toggles, modes and walk choices carry them (`canvas/tests/checks.rs`).
- Added disabled reasons: `CommandDef::with_enabled_because` and `Session::disabled_reason`; Save, Save As, Close, Undo and Redo give theirs as hover text and in the status line.
- Made View stay open after a marked entry is clicked, and kept the entry alignment of marked and plain entries and submenus in one drawer (`menu::entry`).
- Listed panels by name with checks, saved layouts, recent files and, in Window, the open documents (the internal command `shell.activate_document`).
- `app/tests/menu_size.rs` pins one column for every menu and submenu at 800 by 600 pixels.
- Wrote `references/menus.md` in the interface skill and updated the command and pattern skills.

## 2026-12-04 — Primitives and the 3D view

- Added exact solids in the geometry crate: cone, cuboid, capsule and sphere placed by position, three rotation angles and a uniform scale, with meshes at a stated tolerance, closed-form ray hits and bounds, and `rotation_matrix` and `rotation_angles` for the world X, Y, Z rotation order.
- Added the 3D point and rotation values to the document, with their file forms `point3_mm` and `rotation_rad`; the native format version stays 1.
- Added property groups to parameter schemas (`ParamGroup`, `OPTIONS_GROUP`, `grouped_as_options`); every schema is grouped and the interface draws each group under a heading.
- Added the components `x`, `y` and `z` to `seamwright.set_param`, so one coordinate of a 3D point or one angle of a rotation changes alone.
- Replaced the pattern delete with one shared Delete (`seamwright.delete`) that asks the delete rule each kind registered with `Registrar::delete_rule`; a selection of pieces and primitives deletes in one undo step.
- Added the scene mod: cone, cube, capsule and sphere kinds, the four add commands in an Add Primitive submenu of Piece, the internal `scene.transform`, and the `scene.objects` panel.
- Added the 3D renderer (`View3dRenderer`: lit solids, a ground grid, a depth buffer shared with the canvas pipelines), a fixed camera, CPU picking and the 3D view panel.
- Added the Transform tool: a gizmo with move, rotate and scale handles in world axes, shown while the tool is on and the selection holds a primitive; `view3d.transform_tool` and the mode commands on G, T and S; one drag is one undo step and Escape cancels it. The Tools menu holds one Transform submenu.
- Added arithmetic in every number, length, angle and point field and in the snap step, with refused text kept in the error colour.
- Added a unit choice per length property (mm, cm, in) kept with the layout, and the layouts file version 2; each settings file carries its own version.
- Added the object list panel of pieces and primitives, sharing one selection with the 2D canvas and the 3D view.
- Added a shared row of seven icon buttons under the menu bar and a grid of icon buttons along the outer edge of each view (`UiRegistrar::panel_toolbar_item`, `panel_tool_item`, `panel_toolbar_edge`, `toolbar_dropdown`); the 2D canvas's grid holds the drafting tools and the point-adding commands, the 3D view's the four primitives and the Transform tool with a dropdown of its modes.
- Made Paste place the copied objects at the pointer through `ToolDef::places_at_pointer`, and kept the paste at the original position as Paste in Place.
- Added the exit tests: a document with one of each primitive, placed with the gizmo and typed fields, saves and reopens unchanged.
- Wrote the scene skill and updated the core, geometry, document, command, render, interface and pattern skills; moved text out of the command and interface skills into reference files to keep each under its size limit.

## 2026-12-06 — Camera controls and view bars

- Added the view-state types to the document crate (`ViewState`, `CameraPose`, `ViewCamera`, `DisplayMode`) and a `view.json` entry of the project file, listed by the manifest member `view`; `Loaded::view_state`, `LoadWarning::ViewStateDiscarded`, a view argument on `native::write` and `WriteFn`, and a view state in each open document that no undo step or modified mark touches.
- Added named views: the kind `scene.view`, the commands `scene.save_view`, `update_view`, `rename_view` and `delete_view`, the internal `view3d.apply_view` and the last-applied view of each open document.
- Added the camera maths: orthographic projection, `Camera::from_pose`, `pixel_size_at` under both projections, `first_hit`, and the navigation functions `orbit`, `pan`, `zoom`, `frame`, `side_camera` and `orbit_pivot` with the Origin, Selection and Smart pivots.
- Added world and relative gizmo axes and settable move, turn and scale snap steps (`GizmoAxes`, `GizmoSnap`), kept in the canvas settings file with the pivot mode.
- Added the wireframe, shaded and lit display modes to the 3D renderer, saved with the view state.
- Added registered top bars: four item kinds (button, toggle, dropdown, number field) registered through `UiRegistrar`, every item backed by a command, laid out whole-control by whole-control with the end group at the right edge when it fits; the 2D canvas bar holds grid snap, the snap step and Focus.
- Added the 3D view's cameras, projection, display, pivot, axes and snap-step commands, its bar, the View submenus (Camera, Named Views, Display Mode) and the Snapping and Transform menu entries, with the digit keys choosing the cameras.
- Drew, picked and dragged the gizmo through the active camera instead of the fixed one.
- Added the Focus command on F, which frames the selection in the pane under the pointer (the 2D canvas or the 3D view), in place of `canvas.zoom_selection`, and moved the Freehand Piece shortcut to Shift+F.
- Added mouse navigation in the 3D view (right drag orbits, middle drag pans, the wheel zooms; a right press that moves less than the click distance is a click) and the preference that lets an orbit in a side camera hand over to the Free camera.
- Added the interface test of the camera controls (`app/tests/camera_controls.rs`) and the exit check (`app/tests/views_exit.rs`): a scene seen from every camera, a named view saved and applied, and the project reopened on the same view.
- Updated the scene, document, command, render, interface, pattern and core skills, with a new scene reference for the cameras and a command reference for the view state.

## 2026-12-07 — Right-click menus and locked primitives

- Added a Locked setting to the four primitive kinds (`GROUP_LOCK`, `is_locked`), saved in the project file; files saved before it open with every primitive unlocked.
- Extended the lock commands to primitives (`pattern.lock`, `pattern.unlock`, Lock Selected, Lock All and Unlock All) and added the Primitives category; Delete refuses a locked primitive.
- Extended copy and paste to primitives: a pasted primitive lands on its original, and Mirror Paste refuses primitives.
- Added Copy, Paste in Place, Delete and Lock Selected to the 2D canvas menu, a right-click that selects an unselected unlocked object, and a menu on empty canvas with Paste in Place and the shared entries.
- Added a right-click menu to the 3D view, opened by a right press released within the 4-point click distance (a longer drag still orbits): Copy, Paste in Place, Delete, Lock Selected and Focus for an unlocked primitive, Paste in Place and Unlock for a locked one, Paste in Place on empty space.
- Made left clicks and the transform gizmo skip locked primitives; a right-click still finds them.
- Gave a pane the panel focus on a secondary press as well as a primary one, so Focus from a menu frames the pane clicked.
- Added the interface test `app/tests/context_menus.rs`, which drives both menus through the window.
- Updated the scene, document, pattern and interface skills.

## 2026-12-07 — Copy and Focus on a locked primitive's menu

- Made a right-click on a locked primitive in the 3D view select it when the selection does not hold it, and added Copy and Focus to its menu: Copy, Paste in Place, Unlock and Focus. Left clicks, the gizmo and Delete still skip or refuse a locked primitive.
- Updated the interface skill's 3D view reference.

## 2026-12-10 — Part 3.4: one piece draped on a cube

- Added the `seamwright-sim` crate: piece meshing (constrained Delaunay triangulation of outlines, internal lines and holes at the piece's particle distance, with the `spade` crate as a new dependency of the crate), the CPU cloth solver (backward Euler with Newton steps and a line search, an orthotropic Saint Venant-Kirchhoff membrane, hinge bending, penalty contact with the primitives and smoothed Coulomb friction, conjugate gradients with a block Gauss-Seidel preconditioner), three modes (Normal, Fitting, Animation), the worker thread and the run control behind Simulate.
- Added the cloth kinds `sim.cloth` and `sim.pin` to the document crate with a load check that drops a cloth that no longer fits its piece, and `Transaction::before`, `Transaction::touched` and `Editor::open_gesture`.
- Added after-edit rules and pending edits to the command crate: a rigid 2D motion of a piece keeps it still in 3D, any other 2D edit flattens it, and a run's result is written as one undo step at the next command.
- Added a typed 3D position and rotation of a piece, the particle distance per piece, pins, the Simulate button with a hold pop-up of the three modes, Reset Cloth, the Pin tool, the grab drag, cloth and pin drawing and picking, and the preferences for resuming after a 2D edit and for the solver mode.
- Measured on the sheet scenes: a hanging sheet strains at most 0.0215 principal away from the pins; a sphere drape sits within 0.5 mm of the surface at worst and its mirror offset is about 15 mm; the cube top stays within 0.4 times the particle distance of the cube face (measured 5.2 mm in Normal mode at 20 mm and 8.9 mm in Fitting mode at 30 mm); the cantilever tip deflection is within 10 percent of beam theory (7.45 mm) and halves when the bending stiffness doubles.
- Measured step time on a piece of 637 vertices in a release build: Normal mode about 8.3 ms, Fitting mode about 17.3 ms. The 4.2 ms target of Normal mode is not reached on the CPU and moves to the GPU solver milestone, which is now the next milestone after Milestone 3.
- Added the skill `seamwright-codebase-sim` and updated the core, command, document, pattern, scene, render and interface skills.
- Exit check through the window: a square piece drapes over a cube and settles.

## 2026-12-10 — Part 3.4: corrections to the measured values

- The hanging sheet's 0.0215 is the largest principal strain over every triangle; away from the pins the measured strains are |E11| 0.00086 and |E22| 0.00340.
- The sphere drape check is that no vertex sits deeper than 0.5 mm inside the sphere; it does not bound the distance above the surface.
- The cantilever's 7.45 mm tip deflection is at a bending stiffness of 1e-2 N·m.
- The GPU solver is the next work after part 3.4, ahead of the remaining parts of Milestone 3.

## 2026-12-13 — The control layer

- Added the control layer: the module `control` of the command crate defines the requests and answers (list commands, run a command, list tools, set a tool, read the project, select, list controls, mouse, keys, find a point, take a picture, wait), the call channel (`ControlHandle`, `ControlQueue`), their JSON forms and the `RemoteServer` trait, and the interface crate carries them out in the frame loop. Lengths are millimetres, angles radians and window positions egui points.
- Added simulated input through the toolkit's input plugin: mouse (move, press, release, click, double click, drag, wheel, any button, with modifiers), keys and typed text, naming a control or a position; a hidden, covered or disabled control is refused with the reason. A real pointer is ignored while a simulated button is held, a real Escape releases it, and what a caller holds is released when its connection closes, when remote control is turned off or renewed, and 30 seconds after the last call.
- Added Find point for a place in the pattern, in the 3D world or on a piece's cloth, the picture of the window or of one panel, and waits for the drawn input, for the cloth to settle or for a time.
- Added `CommandDef::as_tool_mode` for the commands that turn a tool mode on or off (`view3d.transform_tool`, `view3d.pin_tool`), and the handle `UiRegistrar::control` that gives a mod the same requests.
- Added the crate `seamwright-mcp`: an MCP server on 127.0.0.1 (first free port from 47630 to 47639, path `/mcp`) with one tool per function, a bearer access key, a refusal of any request that carries an `Origin` header and a limit of 64 connections. The dependencies `egui_inspection`, `rmcp`, `tokio`, `hyper`, `hyper-util`, `http-body-util`, `base64` and `getrandom` are new.
- Added the Remote Control page of Preferences (off until turned on, keep on after a restart, address, access key with Copy and Renew, a note on what a key allows), the status bar text for remote control and a connected caller, and the owner-only mode of the settings files on macOS and Linux.
- Sent the window tests' clicks, drags, keys and wheel through the control layer, so a test presses what a person would; set-up still calls commands. One test starts the real server over the window-test fixture, connects as a caller, draws a piece, pins it to a sphere and simulates.
- Wrote the project rule that a feature with a new kind of place to click adds it to Find point and that an end-to-end test does its tested steps with simulated input, the control layer section and the new dependencies in the architecture document, the skill `seamwright-codebase-mcp`, and updated the core, command, document, interface and scene skills.
- Named in the README the system library Linux needs at start.

## 2026-12-13 — Scrolling and condensed panels

- Made every panel of rows draw inside `panel_context::scrolled_rows`, which scrolls both ways only where the rows do not fit, and made focusable controls scroll into view when they take the keyboard focus (`follow_focus`).
- Condensed the Properties and Transform panels: the unit list shows the unit in use, a property with only a checkbox has no heading, a first property named like the kind has none, rows nobody can edit are left out, point, 3D point and rotation fields show bare numbers, and in the Transform panel X and Y share a line and W and H the next.
- Let the toolbar wrap, kept wrapped property fields from overlapping the next row, and kept the second column of a tool grid inside its pane.
- Wrote the panel rule in the architecture document and updated the interface skill.

## 2026-12-13 — Scope timers and the profile viewer

- Added the crate `seamwright-prof`: `group!`, `scope!` and `frame!` declare named, nested, grouped scope timers. With the Cargo feature `profile` a session records them per thread and per frame and writes a text profile (format 1: a summary, the slowest frames, a line a frame, names, threads, spans); without the feature the timer types have no size and the functions are empty.
- Wrapped the frame loop and its stages, the panels, the preparation and painting of the canvas and the 3D view, commands and their edit rules, saving and loading, piece meshing, the cloth worker and the parts of a solver step in scopes of the groups `ui`, `render`, `cmd`, `io`, `mesh` and `sim`.
- Added GPU timing of the program's own draw calls (`GpuTimer` in the render crate: timestamp queries read back in a later frame) as the `gpu` track of a profile; the header of a profile says when the device cannot time.
- Made the executable start a session from `SEAMWRIGHT_PROFILE` and `SEAMWRIGHT_PROFILE_OUT`, write the file after the window closes, and write what is recorded so far from the panic hook.
- Added the page `tools/profile-viewer/`: it reads a profile file and shows a strip of the frames, a track for each thread with its nested spans, the scope table of the run or of one frame, and one scope's time over the frames. It uses no library and fetches nothing.
- Added the gate `pnpm lint:profile-compiled-out` and the clippy and test runs with the feature on, and brought `tools/` under the comment, licence-header, debug-code and script-test gates.
- Measured a drape run of 190 s with every group on: 826,554 spans, a file of 21.9 MB, 75 ns for a recorded scope, 2.5 ns for a scope of a group that is off, no cost in a build without the feature. Set the default span budget to 2,000,000 spans (48 MB) from that run.
- Wrote the timing section of the architecture document, the rule on timing questions in the project rules, the skill `seamwright-codebase-prof`, and updated the core, command, document, simulation, render and interface skills.

## 2026-12-14 — Toolkit timers, the frame rate cap and the timer name tag

- Put one tag in front of every group and scope name (`NAME_TAG`, the `tagged!` and `site!` macros). `pnpm lint:profile-compiled-out` searches the shipping binary for that tag, where it searched for each name it had collected from the source.
- Recorded the interface toolkit's own timers as scopes of the group `toolkit`: the interface crate's `profile` feature turns on the `profiling` crate's `tracing` output, and a `tracing` layer (`toolkit_timers`) opens a scope for each toolkit span from the frame mark until the outermost span of the frame ends. The dependency `profiling` is new and optional.
- Added the frame rate cap: the preference `frame_rate_cap` (10 to 1000 frames a second, 60 by default) with a number field on the Appearance page of Preferences. The window sleeps before a frame that would start early.
- Moved the frame mark to the first pass of the toolkit's frame, once a frame.
- Measured a drape run of 958 frames with the cap at 60: the median time between frames was 16.54 ms and the mean 16.67 ms while the window drew without a pause, and the frame thread's unnamed time was 1.0 ms of 1,782.5 ms. A run without the cap showed that the time the earlier profiles left unnamed was the wait for the next screen image (11,760 ms of the painter's 12,136 ms over 828 frames).
- Split the Rust gates in CI into three jobs (`rust`, `rust-release`, `rust-profile`): as one job they passed the 45-minute limit on the Windows runner, where the tests took 24 minutes and the release build 11.
- Wrote the frame rate lines of the architecture document and the project rules, the design note for the toolkit timers and the cap, and updated the scope-timer, interface and render skills.

## 2026-12-14 — The frame rate cap measured against no cap, and the review's fixes

- Corrects the section above. Its sentence on a run without the cap rests on a trial build that counted the time between frames as work, and it sets the capped rate against an earlier profile these runs do not explain. The dependency change is also larger than it says: `profiling` brings `profiling-procmacros` and an edge to `tracing` into the lock file, and the interface crate lists `tracing-subscriber` as an optional dependency.
- Measured two drape runs of one scene with one build, on a display that reported 59 Hz. With the cap at 60 (1,064 frames) the median time between frames was 16.54 ms, the mean frame work 1.74 ms and the frame thread's unnamed time 1.0 ms of 1,855 ms. With the cap at 1000 (1,071 frames) the median was 16.66 ms: the wait for the next screen image (`get_current_texture`, 15,304 ms of the painter's 15,876 ms) held the rate and counted as frame work, mean 19.62 ms. The cap moved the wait out of the frame; these runs show no frame rate it lowered.
- Started a frame at the first interface pass, where it had started at the toolkit's logic step: a window that is not shown runs that step alone, which marked a frame that never drew.
- Made the frame rate field give its value when a drag is let go, and made a raised cap take effect at the next frame.
- Gave each of the three Rust jobs in CI only the setup its steps use.
- Notes on the numbers above. The mean frame work of 19.62 ms at a cap of 1000 includes the run's last frame of 4,068 ms; the median was 16.45 ms, against 1.52 ms at a cap of 60. The 59 Hz is what Windows reported for the display adapter, read once after the runs; that the display held the rate at a cap of 1000 is inferred from the 14.3 ms a frame spent waiting for the next screen image. In CI the release and profiling jobs lost the nightly toolchain and the release job the Mesa driver; other setup stayed.

## 2026-12-14 — The solver step in tasks

- Added the dependency `rayon` to the workspace and to `seamwright-sim`; the lock file gains `rayon`, `rayon-core`, `crossbeam-deque` and `crossbeam-epoch`. Parallel loops run on its global pool.
- Wrote the threading design (`docs/superpowers/specs/2026-12-14-threading-design.md`) under the owner's delegation: no entity-component library, tasks on one pool, a render thread that prepares what the 3D view draws, and work that leaves the window thread. This section covers its first part; the roadmap holds the other two.
- Built a solver's block pattern once (`BlockPattern`) and stored the block positions of every membrane, hinge and cloth pin, so a step looks no position up.
- Moved into tasks the membrane terms of the assembly (256 triangles a task) and the membrane and hinge energies of the line search (4,096 elements a task). Each task writes its own slots and one thread adds them in element order. Tests compare the assembly and the energy with plain loops over the elements bit for bit and run them in pools of one, two and seven threads.
- Added the scopes `membrane.compute`, `membrane.add`, `linear.setup`, `linear.multiply` and `linear.precondition`.
- Measured on the development machine (24 logical processors), release build with the feature `profile`, Normal mode, the old and the new build run in turn and compared over the same steps while other programs used 5.6 to 10 processors. Large scene (a 1,500 mm square, 6,780 vertices), first 150 steps: 22.2 to 22.4 s before, 11.8 to 14.9 s after. Small scene (a 500 mm square, 798 vertices), 645 steps: 10.5 to 10.6 s before, 5.4 to 6.7 s after. The release timing check on 637 vertices reads 4.9 ms for a Normal step.
- Built, measured and took out again: the matrix product row by row in tasks (slower in the small scene, no gain in the large one) and a Gauss-Seidel preconditioner over a colouring with the rows of a colour in tasks (the large scene's first 70 steps took 20.0 to 26.2 s against 9.5 and 11.5 s). Below their thresholds and not built: adding the membrane terms by destination (the adding is 0.125 to 0.136 of the assembly; threshold 1/5) and sweeps by levels (21 rows a level; threshold 256).
- Withdrew the first table of solver times in the design: one run of each scene on a busy machine had overstated the old code up to threefold. The design's record and the scope-timer skill state how two builds are compared.
- Made the GPU timer's test of frames that are never submitted wait for the device before the frame it reads; it failed on the Windows software adapter in CI, where a buffer is mapped only when the device is polled.
- Wrote the architecture document's parallel-loop invariant, its section on threads and tasks and the dependency row, and updated the simulation, scope-timer and core skills and the roadmap.
- After the review of this part: took the membrane and hinge energies of the line search out of tasks again, since the profiles show no gain for them in either scene (the constant of 4,096 elements a task and its two tests went with them); what runs in tasks is the membrane terms of the assembly. The pool tests now run on a scene whose membrane loop splits into eight tasks and assert that it does, and a test adds blocks below the diagonal and compares the product with a dense matrix. The release timing check reads 5.0 ms for a Normal step at this code.

## 2026-12-14 — The render thread

- Added the thread `seamwright-render` (`RenderThread`, `RenderLink`): the window thread hands it each 3D scene, it writes the solids and the cloth into GPU buffers of its own and publishes the newest set, and the paint callback draws that set. Pins, lines and the gizmo stay on the window thread, so they follow the pointer without delay. The cloth on screen can be a frame or more older than the newest scene.
- Gave every part of a 3D scene a change number and shared the cloth's positions and triangles instead of copying them; a camera move uploads no cloth and no solid. Cloth is drawn indexed, one vertex per mesh vertex.
- Made the control layer's wait for the drawn input and its pictures wait until the render thread has published every scene handed over before them.
- Public interface changes: `View3dRenderer::upload` is gone; `upload_overlay`, `SceneBuffers`, `ScenePreparer`, `RenderThread` and `RenderLink` are new; `paint` and `paint_timed` take a set of buffers; `SceneCloth` holds shared data with change numbers; `pin_places` takes the drawn positions.
- Measured on the development machine (24 logical processors), release build with the feature `profile`: the window thread's cost of a new snapshot went from 1.2 to 1.5 ms to 0.02 to 0.12 ms in the large scene (a 1,500 mm square, 6,780 vertices) and from 0.16 to 0.21 ms to 0.015 ms in the small one (a 500 mm square, 798 vertices). The solver's times varied up to threefold with the machine's state in both builds; in the pair with equal load they are equal within 3 percent.
- Built, measured and took out again: the cloth vertex loop in tasks on the worker pool. It was slower than one thread in every pair (1.26 against 0.23 ms a call in the large scene, 0.064 against 0.029 ms in the small one).
- Updated the architecture document's section on threads, the threading design's record, the roadmap and the render, scene, interface, command, simulation, scope-timer and core skills.
- After the review of this part: the 3D view draws a set of buffers only for the document it was made from (before that, a change of document could show the shapes of the one before for a frame or more); a panic on the render thread is resumed on the window thread at the next frame, where it used to surface only at exit; the control layer's wait for the drawn input and its pictures leave one more frame, so the scene of the last change is handed over before they look; `RenderLink::latest` takes the document's number, `RenderThread::has_ended` and `View3dScene::document` are new.
- Correction to "The solver step in tasks": the loop of the pool test is long enough for eight tasks; the pools of one and two threads split it into fewer.

## 2026-12-16 — Cloth contact between vertices

- Added contacts at the deepest point of every mesh edge and triangle against each solid, on top of the vertex contacts, with the same penalty and friction, in `seamwright-sim`. The points are found again at every Newton iteration; a shortcut that holds for convex solids skips most searches. No public interface, setting or file format changed.
- Measured in Normal mode at 20 mm particle distance, sampling points inside every triangle: a 500 mm square over the 200 mm cube went from 4.96 mm inside to 1.95 mm outside, and over a cone from 9.64 mm inside to 1.88 mm outside; a 1,500 mm square over the cube, and 500 mm squares over a sphere and a capsule, rest 1.76 to 1.92 mm outside. All settle.
- Measured step cost (scope timers, median of 6 alternating rounds on a machine with other work on it): 5.18 to 5.77 ms at 20 mm and 27.3 to 28.4 ms at 10 mm.
- Found by the measurements and logged as open bugs: at 10 mm particle distance a Normal drape over a cube often does not settle, and the tip of a cone stays inside a fine or a large cloth.
- Measured in a throwaway build and not built: a push remembered per contact (augmented Lagrangian). It keeps the cone out in every case measured, the large cloth included, and leaves some drapes unsettled. The design document holds the readings and the open decision.
- Not run: the tests that open a window or use the graphics processor.
- Updated the simulation skill and its reference on element contacts.

## 2026-12-16 — Normal mode at four short Newton solves

- Normal mode takes up to 4 Newton iterations with a conjugate gradient tolerance of 3e-2, where it took 2 with 1e-2. This is way A of the cloth contact design; the remembered push is not built.
- Measured over the 200 mm cube with a 500 mm square, new start positions, 2,400 steps: at 10 mm particle distance 8 of 8 settle (steps 1,105 to 1,402), where 6 of 8 did (1,637 to 1,898); at 20 mm 3 of 4 settle, as before, from different start positions.
- Measured step cost (scope timers, median of 4 alternating rounds over 1,200 steps, on a busy machine): from 10.4 ms with the old settings to 11.8 ms with the new at 20 mm, and from 52.7 to 65.9 ms at 10 mm. The old settings read 5.8 and 28.4 ms in the entry before; the cause of that difference is not known, so compare only within one run. A Normal step still takes less than half the time of a Fitting step (10.8 against 22.8 ms on the 637-vertex timing piece).
- Correction to "Cloth contact between vertices": the 10 mm drapes named there as not settling were stopped at 1,800 steps. One of them, run longer, settles at step 2,025.
- Not run: the tests that open a window or use the graphics processor.
- Updated the simulation skill and its reference on element contacts.

## 2026-12-17 — Timing tests run apart on a quiet machine

- 58 tests that depend on real time are named `timed_`: a limit of 10 seconds or less can fail them, or they compare real times that close together. Every push check and CI run takes the other tests first, then these one at a time, in both builds.
- On a developer machine `scripts/limited-cargo.mjs` waits until the machine is 80 percent idle for 10 seconds before the timing tests. After 10 minutes it fails without running them, so the push check stays red.
- The set-up that the six run-every-command tests share waits up to 60 seconds for the cloth, where it was 10.
- The design is `docs/superpowers/specs/2026-12-17-timing-test-split-design.md`. Updated the project rules, the architecture document's testing rules, and the core and simulation skills.

## 2026-12-17 — The cloth beside a cube's edge

- The first run of the window tests with the edge and triangle contacts failed one: a 30 mm cloth in Fitting mode stood 13.3 mm above its resting height over the cube top, where the limit was 12 mm. The contacts hold the stiff triangles off the cube's edge, which lifts the cloth just inside it. The owner accepts the higher rim; the limit is 0.5 times the particle distance, where it was 0.4.
- Measured over 16 drapes with each contact: the cube cut into the cloth in 16 with vertex contacts and in none with the built ones; the highest top over the cube went from 6.8 to 9.1 mm at 20 mm particle distance and from 13.8 to 18.1 mm at 30 mm.
- Found by the measurements and logged as an open bug: 3 of 8 Fitting drapes at 30 mm do not settle within 10 s.
- Updated the cloth contact design and the simulation skill's reference on element contacts.

## 2026-12-17 — 3D tools, tool slots and shortcuts

- The 3D view has five tools (Select, Move, Rotate, Scale, Pin); one is always active and Move is active at start.
- Q, W, E and R choose Select, Move, Scale and Rotate while the pointer is over the 3D view (or it is the focused panel); a command can limit its shortcuts to one panel (`CommandDef::shortcut_panel`), and the keymap holds a limited and an unlimited action on one chord.
- Space switches Simulate on or off; a plain Space goes to a focused widget first.
- Tool slots (`UiRegistrar::panel_toolbar_slot`) hold several commands in one grid cell and show the one run last; the 3D grid has two, Move, Rotate and Scale, and the four primitives.
- The toolbar dropdown is removed, and its registrar function is removed from the interface registry's public interface; hold buttons and slots open their pop-ups on a held press or a secondary click.
- A gizmo handle is taken within 12 points of the pointer, a band 24 points wide.
- The 2D piece fill is darker than the background by at least 20 lightness units, and the light and dark palette colours are adjusted to keep their contrast against it.
- The 2D grid is drawn as its own layer under the pieces.
- Three limits are known and logged in the deferred-work backlog: no handles for Scale on a piece alone, no message when handles are hidden, and no keyboard route to a slot's menu.
- Design: `docs/superpowers/specs/2026-12-17-view3d-tools-slots-and-shortcuts-design.md`.
- Updated the command, interface, scene, render, pattern and simulation skills, the architecture document, the deferred-work backlog, the open bugs and the post-work findings.
- Correction to the line on Q, W, E and R above: the keys act while the pointer is over the 3D view, or over no panel while the 3D view has the panel focus.
- Correction to the line on the 2D piece fill above: the fill differs from the background by at least 20 lightness units (CIE L*) in both palettes; in the dark palette it is the lighter of the two.
- Correction to the line on the three limits above: the design's three known limits are no handles for Scale on a piece alone and no message when handles are hidden (both in the deferred-work backlog), and Space as the held key of a pan gesture also switching Simulate (in the open bugs). The missing keyboard route to a slot's menu is a further backlog entry.

## 2026-12-18 — Timing tests leave the local push check

- The two timing-test steps are `ci-only` in the gate manifest: CI runs them on every push, and `pnpm gate:push` no longer runs them or waits for a quiet machine.
- Run by hand through `scripts/limited-cargo.mjs`, they still wait for a quiet machine first.

## 2026-12-18 — 3D view: box select, direct drag, drag readout, hidden-handles line and the Transform tool

- Box select: a press in the 3D view that no handle, pin, cloth grab or direct drag takes, dragged 4 points or more, draws a rectangle; its release selects every unlocked primitive and piece whose drawn shape touches it, hidden ones included and never a pin, and Shift at the release adds to the selection. Escape drops the rectangle and keeps the selection.
- Direct drag: with Move or Transform active and no simulation running, a press on a selected primitive or piece, dragged, moves every selected object parallel to the screen as one undo step; Ctrl or a move snap rounds the move to the move step, and Escape restores the objects.
- Drag readout: during a handle drag or a direct drag the amount applied shows beside the pointer, a length or an angle in the display units or a factor.
- Hidden-handles line: the status bar says why the 3D view shows no handles while a tool with handles is active and something is selected: the simulation runs, Scale has no handles for pieces, or the selection is locked. The two backlog lines about missing messages are removed.
- Transform tool: a fourth tool in the Move, Rotate and Scale slot of the 3D view's grid, key T and a Tools menu entry, shows the arrows, plane squares and rings together with no scale boxes; Move and Rotate behave as before.
- The control layer lists the status text of the drag readout and of the hidden-handles line as controls of kind `status`.

## 2026-12-19 — Saved key removals, a key for tool button menus, the tool-off answer and piece fills

- Saved key changes: a removed key binding is saved with its chord and its action, so loading it removes that one binding and every other action on the chord stays, including one added to the defaults later. A preferences file with a removal in the earlier form, a chord alone, still loads with its earlier meaning: every action on that chord is removed. The bug entry is in the closed list.
- Tool button menus: with keyboard focus on a tool button that has a menu, Alt+Down opens the menu with focus on a row, for a slot the row of its active member. Up and Down move between rows, Enter or Space chooses a row as a click does, and Escape closes the menu and returns focus to the button. A menu row with keyboard focus carries the focus outline. A plain arrow key runs no shortcut while a pop-up is open. The backlog line about a keyboard route is removed.
- Control layer: a request to turn off a tool mode that is still on afterwards is refused with a text that says the tool cannot be turned off. One of the 3D view's Select, Move, Rotate, Scale and Transform tools is always on, so turning the active one off is such a request.
- Piece fills: the Monochrome fill is at least 20 lightness units (CIE L*) from the canvas background in both palettes, and the Random Colour fill has the lightness of the default fill for every hue. The backlog line about these fills is removed.
- Script tests: the test that starts the document checker and the tests that drive real git commands each have a time limit of 120 seconds.

## 2026-12-23 — Cloth-on-cloth contact on the CPU solver

- Cloth no longer passes through cloth, within a piece or between pieces, in every mode. The pieces are a pair search in each Newton iteration over a shared candidate set, a cubic barrier with a stiffness worked out per pair (Ando 2024), a swept check that caps each move, friction between cloths, and a scan of the start positions that leaves crossed or too-close cloth out of contact.
- The barrier starts at the fabric's thickness (2 mm) and no move brings two surfaces closer than half of it. A step whose first move is cut and that does not converge covers part of its time, and the next step makes up at most one time step. The linear solve is deflated by the translations of each piece. A pin to cloth aims on the side of its target where the pinned vertex is, and the run's snapshot carries that side. The grab's target is raised above the floor.
- Translated files from ppf-contact-solver (branch sigasia-2024, commit 5708074184c1e3cd206b08982ada63311f32b6c4, Apache-2.0): `distance.rs`, `proximity.rs`, `cubic.rs`, `barrier.rs`, `accd.rs` and `friction.rs` under `src/seamwright-sim/src/cloth_contact/`, with the licence text beside them.
- Iteration rule: Normal keeps 4 Newton iterations at a linear-solve tolerance of 5e-3; Fitting and Animation run up to 40 at 1e-6 and stop when converged; a cloth pin raises the limit to 40 in every mode.
- Existing tests that bring cloth near cloth: 35 (30 in the simulation crate, 5 in the interface crate), each kept in the reading before contact was built. Later rulings: two zero-strength pin tests pull with 0.05 N/m; the free-fall pin test runs its stiff case in Fitting; a dropped square pinned across itself may dip less than 2 mm under the floor in its first step; the cube drape's top-height band is 12 mm instead of 8 mm; the window drape test allows the top 0.65 of the particle distance instead of 0.5; the window test of a grab onto cloth is not built.
- Rest speed: in the window drape scene (792 vertices, Normal), over 25 drop heights 1 mm apart, 5 took more than 10 s to settle (worst 16.6 s) with cloth counted at rest below 2e-6 J/kg, and none (worst 9.76 s) below 4e-6 J/kg, the value now used.
- Cost, mean time of a step over 400 steps on a release build with profiling, 637 and 6115 vertices over a cube. Before contact, with about 39 percent other load: Normal 14.9 and 175 ms, Fitting 29.5 and 488 ms. With contact, with 38 to 45 percent other load: Normal 12.1 and 128 ms, Fitting 38.9 and 849 ms. The solver settings and the linear solve changed in between, so the difference is not the cost of contact, and one Fitting run on the larger mesh read 689 ms where the next read 849 ms. Both contact readings were taken before the rest speed was raised and before cut steps covered part of their time.
- Share of a step in the contact scopes, Normal and Fitting: the 637-vertex drape 20 and 10 percent; the 6115-vertex drape 13 and 4; a sheet over a cube corner (1123 vertices) 25 and 11; a piece on a piece (433 vertices) 55 and 38; a stack of five (715 vertices) 54 and 31. The swept check cut at most 0.50 percent of Newton moves, and no iteration was left without a safe move.
- Design: `docs/superpowers/specs/2026-12-19-cloth-on-cloth-contact-design.md`. The simulation skill has a new reference for cloth contact.
- In Normal with 4 Newton iterations, a sheet folded over a cube's corner with cloth pairs in contact settles within the test's 4,800 steps and never crosses itself.

## 2026-12-30 — Pins as a plain force, the cloth solver on the graphics card, and the program icon

- A pin is a force towards its target with one strength, and a split shares a cloth-to-cloth pin's pull between its two sides. A pin closes at 250 mm/s, stops winding in at twice the weight that can hang from it and waits there while the cloth is stuck, and counts the pieces that other pins hang from its own.
- Contacts of cloth edges and triangles with solids fade in over the first 0.5 mm of depth, so that drapes and pins come to rest.
- Preferences has a Cloth solver choice: Automatic, Processor or Graphics card. Automatic takes a discrete card for a scene of 2,000 cloth vertices or more in every mode. The status bar names the solver in use.
- With the card solver, the linear solve, the search for near cloth pairs and the swept check run on the graphics card; the rest of the step runs on the processor. A call the card cannot take for its size is answered by the processor; when the card's device fails, the run goes on with the processor and says why.
- Measured step in ms, processor / card: one RTX 5080 (Vulkan), release build with profiling, machine shared with other work, no pins, median of three runs over steps 41 to 60 (Normal) or 41 to 45 (Fitting, Animation). A 500 mm square over a cube at 5,897 vertices: Normal 305.9 / 134.2, Fitting 5977.9 / 2576.8, Animation 3071.1 / 1218.8. A stack of five squares at 5,920: 1151.2 / 439.3, 4884.2 / 774.4, 2873.8 / 542.5. At 650 vertices on the square the card is slower: 17.7 / 27.3 in Normal.
- Open: some pins between two pieces over a cube stay open, an uneven split pushes a pinned pair along, weight lying loose on a pinned piece is not counted, and in Normal a light vertex can keep swinging. The open-bug list has the readings. The card is unmeasured on weak and built-in graphics, macOS and Linux.
- A crash at start in the graphics driver is fixed: only the window creates a graphics instance. A simulation in an unfocused window on Windows keeps the process unthrottled.
- The program has its own icon on the window and in the Windows executable. It has not been built on Linux or macOS.
- Designs: `docs/superpowers/specs/2026-12-24-pins-that-close-gradually-design.md`, `docs/superpowers/specs/2026-12-25-smooth-contact-with-solids-design.md`, `docs/superpowers/specs/2026-12-24-cloth-solver-on-the-graphics-card-design.md` and `docs/superpowers/specs/2026-12-26-cloth-contact-search-on-the-graphics-card-design.md`.
- Correction to the line on the shared candidate set above: it holds for the processor's contact work. The card builds its grid at every search and keeps no candidate set.
- Correction to the line on the translated files above: `card/contact.wgsl` in the same folder also holds translated code, parts of `distance.hpp` and `accd.hpp` in WGSL.

## 2026-12-30 — Two pieces sewn

- A seam is a document object with two sides, each a stretch of a piece's outline or line. The Sew and Free Sew tools make one, Reverse Seam and a drag of an end change it, and an after-edit rule keeps it in step with 2D edits. A new Sewing menu holds the commands.
- Seams are drawn and picked in the 2D and 3D views, listed in the object list, and show both lengths and their difference in the properties. Show Seams, Check Seams and Seam Difference are view settings.
- A simulation pulls the sides together with ties. Pieces being sewn have no gravity until their seams close or stop closing.
- Known limits: a seam that makes a piece turn over seldom closes (1 of 6 in the trial), a gathered seam can leave up to 4 of 16 ties open by up to 6.3 mm, and 3D seam lines run straight between ties.
- Design: `docs/superpowers/specs/2026-12-30-sewing-two-pieces-design.md`.

## 2026-12-31 — The drape follows a 2D edit

- A 2D edit that changes a piece's shape or particle distance keeps the drape. The cloth stays where it is in 3D at the edit, sewn seams stay sewn and pins are kept; a simulation then settles the cloth to the new pattern. The stored mesh is moved with the outline, or made again and laid on the old drape when the edit needs it. A piece turned over still goes flat.
- A tube skirt of two 450 x 400 mm rectangles sewn at the sides hangs on a cone (radius 250 mm, height 1000 mm) at 20 mm particle distance with the middle of its hems at 420 mm and its seam gaps at 0.3 mm. After a simulation following each edit (one run each, release build with profiling, Normal mode, automatic solver choice): front hem 100 mm down, hems at 403 mm front and 428 mm back, widest gap 1.8 mm; both hems 100 mm down, 398 and 400 mm, gap 1.2 mm; front side 40 mm out, 395 and 403 mm, gap 0.5 mm. A straight tube slides down a cone until its hem fits, so added length mostly raises its top.
- Frame time during a drag in the 2D view, from a profile: a 500 x 500 mm piece at 20 mm (792 vertices) draped on a 200 mm cube, Simulate off, three runs of two drags of 78 frames each, release build with profiling, window never in front, machine loaded by other work (20 to 100 percent of 24 processors). The wait for the screen image, about 250 ms a frame in these runs, is left out. Median frame 4.1 to 6.3 ms, of which keeping the cloth in step takes 1.5 to 2.7 ms in the median frame. 5 of 468 frames passed 16.7 ms: one with an autosave (66 ms) and four without (up to 30 ms). No drag meshed the piece again.
- A frame that meshes again: keeping the cloth in step took 7.3 to 7.8 ms in three edits of a skirt panel of about 580 vertices (another run, release build with profiling).
- Known limits: a sewn side that was lengthened gets its finer edge points only when the piece is meshed again; an outline dragged across a hole or an internal line lays the piece flat until it is undone.
- Design: `docs/superpowers/specs/2026-12-31-drape-follows-2d-edit-design.md`.

## 2026-12-31 — Reset Cloth goes back to the start

- Reset Cloth returns a piece to where it was before it was first simulated, flat, also after moves in 3D. One undo brings back the drape and the place. A 2D edit does not move that start in the world.
- The 3D view's top bar has a Reset Cloth button; the grid's button stays.
- A drape saved without a start resets flat at the piece's present place. A flip, or a new mesh that cannot be made, lays a piece flat and ends its start.
- Design: `docs/superpowers/specs/2026-12-31-reset-to-the-start-design.md`.

## 2026-12-31 — Autosave to numbered files or the project, in the background

- A project that has a file and has changed is autosaved every 15 minutes (1 to 1,440), either to a new numbered file beside it, the default, or to the project's own file. A cap on the numbered files a project keeps, blank for all, moves the oldest to the recycle bin.
- Crash copies have their own interval, 2 minutes by default. The four settings are on the Saving page of Preferences.
- One writer thread writes autosaves, crash copies, the session and the layouts; the interface thread takes the snapshots. Save, close, open and quit wait for it.
- Profile of a release build, draped piece of 856 vertices, unsaved changes: the longest autosave in a frame was 68 ms before and 5.5 ms after. A document snapshot took 0.45 ms and 1.05 ms on average in the two groups of calls, with single calls of 4.0 and 8.4 ms on a loaded machine. With 256 undo steps that move the draped piece it took 7.7 to 12.1 ms.
- Design: `docs/superpowers/specs/2026-12-31-autosave-design.md`.

## 2026-12-31 — A pull from the distance alone

- Seams and pins pull by how far apart their two spots are now: strength times distance up to 5 mm, from 10 mm on at most twice the weight the pull may have to carry, and on a straight line between. A pin also damps the speed at which its gap changes, worked out at the start of each step from the pull there, so that a far gap closes at about 1 m/s at most and the last millimetres are calm. Seams have no damping.
- Gravity acts on every piece at every step, also while it is sewn. Nothing is kept between steps, and a run rests when the cloth has been calm for a quarter of a second, whether or not every pin and seam is closed.
- The pull of a pin, the pulls of a seam, the seam's "sewn" mark and the unit newton are no longer stored. A run writes only cloth.
- Older files open with the same cloth, pins and seams. The simulation section goes from version 3 to 4 and the sewing section from 1 to 2, and the reader drops the old values. The undo steps saved in such a file are dropped, and the program says so. An older program refuses a file of the new version.
- Accepted costs: a pin whose split gives all the pull to one side can stay 2 to 4 mm open; a seam that cannot close drags its cloth 5 to 6 mm; falling pieces joined by many pins crumple while the pins close (with 30 pins each 300 mm square spans 23 to 27 mm in height after 1 s); seams snap shut in under 0.1 s, at higher speeds and with more solver work where pins close over the floor.
- Animation mode, one run each, release build of the simulation tests, processor solver, 300 mm squares at 20 mm particle distance, as time until the widest gap is first under 2 mm, gap at the end, top speed and time to rest: a tube of two panels round a cone 0.046 s, 0.22 mm, 9.14 m/s, 1.41 s; two hanging squares 0.138 s, 0.01 mm, 3.83 m/s, 0.91 s; two sewn squares over a cube 0.069 s, 0.00 mm, 4.28 m/s, 3.85 s; a pair over a cube joined by 5 pins 0.075 s, 0.19 mm, 4.21 m/s, 1.92 s. No edge passed through a triangle.
- Design: `docs/superpowers/specs/2026-12-31-pull-from-distance-design.md`.
- Two corrections to the lines above. The 1 m/s is the limit of the pin's own pull; gravity or another force that helps the pin can take it faster, and a far pin that closes straight down was measured at 1.32 m/s. Seams snap shut in 0.14 s or less in the scenes read above, not under 0.1 s.
- The pull of a pin and of a seam now counts the weight of everything sewn or pinned together, not only what pins join and the two pieces of a seam. A skirt on a waistband held by 4 pins, read in a release build with this count, fell to the floor before when its pins were dragged (pins 1.2 to 1.5 m open) and now holds (pins 0.15 mm, lowest point 887 mm). Cost: pins on a small piece of a large garment pull many times harder than the small piece weighs.
- The garment reading above is of a simulation test scene that moves the places of the pins and starts the run again, in a trial build of the same rule, not of a drag in the window.
