# Architecture

Source of truth for Seamwright's engine invariants, technology choices, code style and testing rules. The roadmap is `docs/PLAN.md`. Research that these choices rest on is under `docs/research/`.

Each choice below is marked **Approved** (the project owner ruled on it) or **Proposed** (a recommended default that still needs consent before code depends on it).

## 1. What Seamwright is

Seamwright is a desktop program for drafting flat sewing patterns, sewing them together virtually, and draping the result on a body with a cloth simulation. It aims at feature parity with commercial garment CAD: the same jobs can be done, with Seamwright's own interface and tool design. The list of jobs is `docs/research/commercial-capabilities/manual-inventory.md`.

Out of scope (Approved):

- Accounts, sign-in, licensing, vendor cloud storage, marketplaces and other online services.
- Generative-AI features.
- Integration with named commercial renderers, avatar products, fabric-scanning hardware and proprietary material formats. Open formats and generic equivalents are in scope.
- Mobile and touch-first layouts. A browser build is not a requirement.

## 2. Standing invariants

1. **Modular first.** Every built-in tool, panel, file format, fabric model and solver registers through the same public registries that a third-party mod uses. No built-in feature reaches around a registry. (Approved)
2. **Headless engine.** Everything except the user interface runs without a window, a GPU surface or egui. The interface is one consumer of the engine; tests, scripts and mods are others. (Approved)
3. **One document, one way to change it.** All edits to a document go through commands that the undo system records. Nothing mutates the document directly.
4. **The flat pattern is the truth.** The 2D pattern is the rest state of the cloth. The 3D drape is derived from it and is never used as a rest shape.
5. **Cross-platform.** Every crate builds and passes tests on Windows, macOS and Linux in CI.
6. **Clean provenance.** Every ported file keeps its original copyright and licence header and has an entry in the provenance list. The commercial reference program is studied only through its public manual and its file format; none of its code, text, icons or layouts enter the repository.
7. **Units.** Lengths are stored in millimetres as 64-bit floats. Angles are stored in radians. Simulation uses SI units (metres, kilograms, seconds) and converts at its boundary. Every physical value in a file or panel states its unit.
8. **Parallel loops do not change results.** A parallel loop's result does not depend on the number of workers: each task writes only slots that belong to its own items, and whatever is added together is added afterwards by one thread in the order of the items. Each parallel loop has a test that runs it in pools of one, two and seven threads and compares the results bit for bit. Bit-equal results for equal inputs hold for the processor's cloth solver only: the graphics card's solver gives results that differ slightly from it, and its results may differ between graphics cards (section 8).

## 3. Licence and provenance (Approved)

- Seamwright is GPL-3.0. Seamwright's own files carry the SPDX identifier `GPL-3.0-only`.
- Code may be ported from Valentina and Seamly2D (GPL-3.0-or-later), Blender (mostly GPL-2.0-or-later), OpenCADStudio (GPL-3.0-only) and cadcraft (MIT or Apache-2.0).
- Blender's tree mixes licences. Check each file's SPDX header before copying. MPL-2.0 files (for example the SLIM unwrap code) stay MPL-2.0 with their headers intact.
- Every use of ported code adds a line to the attribution section of the README and to the provenance list in the same commit.
- Sources with no licence, or a non-commercial or non-profit-only licence, are read for ideas only. No code is copied from them.
- The same rule covers data and art. Sample patterns, measurement catalogues, diagrams, icons and fonts with no stated licence of their own are not bundled; Seamwright ships its own.
- **Icons.** Font Awesome Free may be bundled: its icons are CC BY 4.0, its fonts SIL OFL 1.1 and its code MIT. Each use adds a README attribution line. Seamwright uses only the Free set, so anyone can fork the repository and build it with every icon present. Font Awesome Pro icons are not used.

## 4. Crate layout (Approved)

All crates live under the source directory.

| Crate | Holds | May depend on |
|---|---|---|
| `seamwright-prof` | Scope timers: named, nested, grouped scopes that a build with the Cargo feature `profile` records per frame and every other build compiles out | nothing in the workspace, and no outside crate |
| `seamwright-geom` | 2D and 3D geometry: points, lines, arcs, Bezier and spline curves, offsetting, intersection, flattening to polylines, triangulation | prof |
| `seamwright-doc` | The document model, its schema, the undo log, the native file format | prof, geom |
| `seamwright-cmd` | The registries: commands, tools, parameter schemas, keymaps, panels, file formats; the mod registration interface | prof, geom, doc |
| `seamwright-io` | Exchange formats: pattern DXF, SVG, PDF, other drafting programs' files, mesh formats, the commercial project format | prof, geom, doc, cmd |
| `seamwright-sim` | Piece meshing, sewing, the cloth solvers, collision, fit measures | prof, geom, doc, cmd |
| `seamwright-render` | wgpu renderers for the 2D canvas and the 3D view, with no window code | prof, geom, doc |
| `seamwright-mcp` | The MCP server that serves the control layer to other programs over local HTTP, with no window code | prof, cmd |
| `seamwright-ui` | The egui front end: shell, docking, panels, canvas hosts, and the part of the control layer that acts on the window | prof, geom, doc, cmd, io, sim, render |
| `seamwright` | The executable | prof, ui, mcp |

Rules:

- Only `seamwright-ui` and `seamwright` depend on egui, eframe or a windowing crate. A CI check enforces this.
- Dependencies point one way, as in the table. A crate never depends on one listed below it.
- Every other workspace crate may depend on `seamwright-prof`, which depends on no crate. (Approved)
- `seamwright-mcp` depends on `seamwright-cmd` only, and may use `seamwright-prof`. The executable gives it to the shell; `seamwright-ui` does not depend on it. (Approved)
- The placeholder server crate that the repository started with is replaced by this layout. (Approved)

## 5. The document model

A document holds:

- **Measurements and variables.** Named values and formulas that drive geometry.
- **Pieces.** Each has an outline made of points and segments (straight, arc, Bezier, spline), internal lines and shapes, holes, a grainline, notches, annotations, and a seam allowance definition.
- **Construction graph.** Drafting objects depend on each other (a point at a distance along a line, a curve through points). The graph is a dependency graph that recomputes only what an edit affects. This replaces the reparse-everything approach of the open drafting programs studied in `docs/research/open-source/drafting-valentina-seamly2d.md`.
- **Sewing relations.** Pairs or groups of edge spans, with direction, that say what is sewn to what.
- **Fabrics and materials.** Physical values with units, and appearance.
- **3D state.** The avatar reference, piece placement, the simulation mesh and its draped positions, pins and tacks.
- **Sizes and grading rules, trims, graphics, colourways.**

Identity: every object has a stable id that survives save, load, undo and redo. Sewing relations, grading rules and 3D state refer to ids, never to array positions.

The simulation mesh uses the dual vertex model: each piece has 2D vertices in pattern space; the solver sees 3D vertices; several 2D vertices can map to one 3D vertex along a seam. Each triangle keeps both index triples. Source: the cloth-simulation skill, seams and patterns reference, "Flat panels as the rest state, and the dual vertex model".

Mods add their own data in namespaced sections of the document. A document that contains a section from a missing mod still loads and keeps that section untouched.

## 6. Commands, tools and undo

- **Command registry.** Every action is defined once: id, label, default shortcut, enabled test, parameter schema, and the function that runs it. Menus, context menus, the command palette, toolbars and shortcut dispatch are all drawn from the registry. A command can limit its shortcuts to one panel (`CommandDef::shortcut_panel`); such a shortcut acts for the key panel (the pane under the pointer, else the focused panel) and wins there over an unlimited shortcut on the same chord. Source: the desktop UX skill, scenario playbook 8.
- **Parameter schema.** Each tool and each object type declares its parameters once (name, type, unit, range, default). The property panel, the tool options bar, the command line prompt and the file format are all generated from that schema. This avoids the hand-written dialog per tool found in the drafting programs studied in `docs/research/ui/valentina-seamly2d-ui.md`.
- **Tools.** An interactive tool is a small state machine: it asks for picks in order, shows a live preview, and ends by issuing one command. The same command can be issued without the tool, from a script or a test.
- **Undo.** Each command produces a labelled, reversible change. A continuous drag is one undo step. The history is bounded and survives save.
- **Autosave and recovery.** The program writes recovery data on a timer and offers it after a crash.

### Control layer

One set of requests lets an outside caller do what a person does in the window and see the result. A remote program (through `seamwright-mcp`), a mod compiled into the program (through the handle `UiRegistrar::control` gives it at registration) and the window tests all use it. The requests and answers are defined in `seamwright-cmd` (module `control`, free of the interface toolkit) and carried out in `seamwright-ui`. The functions are: list commands, run a command, list tools, set a tool, read the project, select, list controls, mouse, keys, find a point, take a picture and wait. A command that a mod registers is available with no extra work.

- **Commands stay the only way to change a project.** Running a command goes through the same registry and undo step as a menu entry. The mouse and key functions act on the window as a person's input does.
- **Simulated input enters where real input does.** A control that is hidden, covered, switched off or outside the window is not reached, and a call that names such a control is refused with the reason. While a simulated button is held the real mouse is ignored, and a real Escape releases it.
- **Order.** Calls that change something run one at a time in the order sent; a read, list, wait or picture sent after a change waits for it.
- **Off until the user turns it on.** The Remote Control page of Preferences turns it on and off, and "Keep on after a restart" decides whether it is on again at the next start (both must have been set for it to be). The page shows the address and an access key with Copy and Renew buttons. The status bar shows that remote control is on, and that a caller connected within the last 30 seconds.
- **Key and origin.** Every request needs the key as a bearer token. A request that carries an `Origin` header is refused, so no web page can call. The server listens on 127.0.0.1 only, on the first free port from 47630 to 47639, and holds at most 64 connections. The key is saved in the preferences file, which is written readable by its owner only on macOS and Linux.
- **Nothing stays held.** A caller's held button or key is released when its connection closes during a call, when remote control is turned off or the key is renewed, and 30 seconds of input time after the last call ended.
- **What a key allows.** A program with the key can change open projects and open and save files as the user can. Project changes are undoable as usual; saving over a file is not.
- **Rules for features and tests.** A feature with a new kind of place to click adds it to Find point, and an end-to-end test does its tested steps with simulated input; the project rules state both.

## 7. User interface (egui: Approved; details: Proposed)

- egui with eframe, a docking layer for rearrangeable panels, and named workspace layouts with a reset command.
- A 2D pattern canvas and a 3D view, each drawn by `seamwright-render` inside an egui paint callback. Source: `docs/research/ui/cadcraft-opencadstudio-ui.md`.
- One shared selection across the 2D canvas, the 3D view, the object list and the property panel.
- Density and layout follow the desktop and creative-editor UX skills: content is the focus, chrome recedes, every command that is not internal and every tool is reachable by keyboard through the command palette, which lists them; gestures that place or drag (a gizmo handle, a canvas drag) have no keyboard route. The pop-up of a tool slot or hold button opens on a held press or a secondary click, and with keyboard focus on the button it opens on Alt+Down.
- Accessibility support is turned on from the first milestone.
- All user-visible text goes through a string catalogue so the interface can be translated.
- One design language for panels: a panel of rows draws inside `panel_context::scrolled_rows`, which scrolls both ways when the rows do not fit, and a focusable control in it calls `follow_focus` so keyboard focus scrolls into view. Panels stay condensed: the unit is stated once, in the property's heading; a property whose one row is a checkbox has no heading; a value nobody can edit has no row.

## 8. Simulation (order: Approved; methods: Proposed)

The goal is drape that matches measured fabric closely enough for fit judgement. Sources are the cloth-simulation skill's method selection table and `docs/research/simulation/cloth-reference-candidates.md`.

- **Reference solver first.** A CPU solver with implicit time integration (Newton steps with a preconditioned conjugate-gradient linear solve) is the accuracy reference. Every later solver is checked against it.
- **Energies.** Membrane stretch and shear from the deformation gradient with separate warp, weft and shear values; hinge-based bending; strain limiting.
- **Seams.** Seams close with stiff zero-length springs so edges of unequal length can be sewn and gathered. A seam whose two sides match can be welded into shared vertices after closing.
- **Contact.** Body collision uses a signed-distance field of the avatar. Cloth-on-cloth contact, within a piece and between pieces, uses a cubic barrier with continuous collision checks that prevent pass-through (Ando 2024). Layer order is stated by the user and enforced.
- **Static drape.** A quasi-static mode settles a garment without simulating time accurately.
- **Solver registry.** `ClothSolverRegistry` in the simulation crate holds the cloth solvers: the built-in processor and graphics card ones, and any a mod adds through the shell's configuration (`ShellConfig::with_cloth_solver`). An entry is a whole solver behind the `ClothSolver` interface (step, positions, settled, grab, settings), a test of the machine, and the scene size from which Automatic prefers it in each mode.
- **Linear-solve interface.** Each Newton iteration of the built-in solver asks a `LinearSolver` for its linear solve. The processor's conjugate gradient and the card's are the two implementations. Contact geometry of cloth against cloth is asked for through its own interface, below. The solver around the two interfaces is shared: assembly, stiffness, friction, contact with solids, the line search and the clock run on the processor.
- **Contact-geometry interface.** The solver asks a `ContactGeometry` for the pairs of cloth elements near each other and for the safe share of a move; the processor's search and swept check is one implementation and the card's the other. The card finds, in 32-bit numbers, every pair of elements that share no vertex and lie within a widened reach: the reach plus 16 x 2^-24 times the largest coordinate from the middle of the cloth's bounding box, which is more than the rounding of a 32-bit distance. The processor takes out the pairs the pair rules exclude, orders the rest and applies those rules in 64-bit, so the pairs and forces are the processor's own. The safe share comes from the card's swept check and, for pairs near the closest distance, from the processor's; the floor is 3 micrometres, or the widening where that is larger. The card decides a vertex-triangle or edge-edge pair that starts more than twice the floor above the closest distance, and stops it one floor above it. A pair that starts nearer is listed for the processor, which checks it in 64-bit: it stops no nearer than 0.01 micrometre above the closest distance, or, starting less than 1e-14 m above that level or below it, no more than 1e-14 m nearer than it starts.
- **Solve on the graphics card.** A 32-bit conjugate gradient with a block Jacobi preconditioner runs in wgpu compute. The processor takes the residual in 64-bit, takes the net force off each piece, and asks the card for a correction until the residual meets the tolerance (iterative refinement, Higham 2002). The first solve of a request at a tolerance of 5e-3 or looser (Normal's) with no pin between cloths aims at that tolerance, so one solve can be enough; every other inner solve aims at a tenth of the residual. Where a pin joins two cloths the card's tolerance is at most 1e-5.
- **Choice.** The preference names a solver or leaves the choice to Automatic. Automatic takes the card only on a discrete card, for a scene of at least 2,000 cloth vertices, the same in every mode, else the processor. The pick is made when a run starts and the run keeps it.
- **Fallback.** A solve the card does not finish is done again by the processor, and a contact call whose buffers pass a limit of the device is answered by the processor; the card is asked again at the next one. When the card's device fails, or none can be opened, in the linear solve or in the contact work, the run uses the card for neither from then on: it goes on with the processor's solve and contact from the step it is in, and the status bar says why. A chosen solver that cannot run on the machine gives the processor's.
- **GPU solver later.** Assembly, stiffness and the energy test move to the card after the linear solve and the contact geometry, with the same barrier contact. No existing open solver fits wgpu directly, so this is a port of the reference solver's method to wgpu compute.
- **Fabric values.** Entered from standard fabric tests with units, plus a preset library. No dependence on any vendor's measuring kit.

## 9. Avatars (Approved)

Imported avatars come first: a mesh with an optional skeleton. A measurement-driven parametric body comes later, built on an openly licensed body model. Body models with non-commercial licences are not used.

## 10. Rendering

Seamwright has its own renderer: a line and fill renderer for the 2D canvas, and a physically based renderer for the 3D view, both on wgpu. Quality rendering, lights, cameras and image output are built in. No external renderer is integrated.

## 11. Mods (staging: Approved; runtime: open)

- Stage one: a mod is a Rust crate compiled into the program that registers its commands, tools, panels, formats and data sections through `seamwright-cmd`. All built-in features are written this way.
- Stage two (last milestone): a runtime that loads mods without recompiling, with a stable interface and sandboxing. The technology is chosen when that milestone starts.

## 12. File formats

- **Native format (Approved).** A zip container holding a versioned manifest and one JSON text entry per section, with binary blobs (meshes, images) stored as separate entries. Text sections keep the file inspectable and let mods add sections.
- **Exchange formats.** Each is a registered reader or writer in `seamwright-io`. Readers never panic on malformed input; they return errors that name the location.
- **Commercial project format.** Read-only support from the specification in `docs/research/formats/zprj.md`. Fields that the specification marks as protected stay opaque.
- **Other drafting programs.** Valentina and Seamly2D files are imported, not written. Geometry uses exact curve maths, so lengths may differ slightly from those programs.

## 13. Dependencies (Approved)

| Need | Crate | Version line |
|---|---|---|
| Interface | egui and eframe | 0.37 |
| Docking | egui_tiles | 0.18 |
| GPU | wgpu, through eframe; the render and simulation crates depend on it directly | 30 |
| Maths | glam, with 64-bit types for pattern geometry | 0.34 |
| Serialisation | serde, serde_json | 1 |
| Errors | thiserror | current major |
| Diagnostics | tracing | current minor |
| Zip container | zip | 9 |
| Piece meshing (constrained Delaunay triangulation with refinement) | spade | 2 |
| Interface tests | egui_kittest | 0.37 |
| Native file dialogs | rfd | current |
| Icon of the Windows executable, at build time only | embed-resource | 3 |
| Log output | tracing-subscriber | current minor |
| The interface toolkit's own timers as `tracing` spans, in the build with the feature `profile` only | profiling | 1 |
| Splitting work into tasks on a pool of worker threads | rayon | 1 |
| The Windows call that keeps the process unthrottled while a simulation runs, on Windows only | windows-sys | 0.61 |
| Recycle bin, for files the program retires | trash | current major |
| Simulated input and pictures for the control layer (its plugin only, without its own network server) | egui_inspection | 0.37 |
| MCP server for the control layer (server and local web transport only; default features off) | rmcp | 3 |
| Async runtime and HTTP for the MCP server | tokio, hyper, hyper-util, http-body-util | 1, 1, 0.1, 0.1 |
| Picture data in MCP answers, and the random access key | base64, getrandom | 0.23, 0.3 |

Each crate is added at the task that first needs it. No other dependency is added without the project owner's consent.

## 14. Code style

- Follow the comment, lint, file-size and test-module rules in the project rules file.
- No lint suppressions. No `unsafe` outside a module whose purpose is an FFI or GPU boundary, and each use states its invariant.
- Public items in engine crates have doc comments that state units and invariants.
- Errors are typed per crate. Library crates do not panic on bad input.
- Source files never name proprietary software.

## 15. Testing rules

- Engine crates are tested without a window. The card tests of the simulation crate and the GPU tests of the render crate need a graphics adapter, and a software adapter is enough; every other engine test runs without a GPU.
- Geometry is tested against golden data. The seam-allowance fixtures from the open drafting programs are reused where their licence allows.
- Every command has a test that runs it, undoes it and compares the document with the original.
- File formats have round-trip tests and malformed-input tests.
- The solver has analytic checks (energy derivatives against finite differences) and standard scenes (hanging sheet, cantilever bend, drape over a sphere) compared with reference results.
- Interface tests drive the real application state through the interface test harness. An end-to-end test sends its clicks, drags and keys through the control layer.
- Tests that a short limit in real time can fail are named `timed_` and run apart, one at a time. CI runs them on every push; the local push check leaves them out.
- Tests use synthetic data only.

## 16. Open choices

- The mod runtime technology.

## 17. Timing (Approved)

- A question about how long part of the program takes is answered with a profile: a run of the build with the Cargo feature `profile`, which records the scope timers of the groups the run names and writes a text file when the window closes.
- A scope timer is a line in the source (`seamwright_prof::scope!(GROUP, "name")`) that times the rest of its block. Scopes nest, each belongs to a named group, and they stay in the source. The environment variable `SEAMWRIGHT_PROFILE` names the groups a run records; unset, it records every group.
- A frame is one redraw of the window. For every frame a profile holds the time of each scope on the frame thread, the time of scopes on other threads (the cloth worker, the render thread), and the GPU time of the program's own draw calls where the device can time them. The steps the interface toolkit marks in its own code are scopes of the group `toolkit`, nested with the program's.
- The window draws at most as many frames a second as the frame rate cap of the preferences allows: 60 by default, from 10 to 1000. The wait for the cap comes before the frame's mark and is not part of the frame's work. A frame whose work takes longer than a sixtieth of a second on an otherwise idle machine is a red flag to investigate with a profile.
- A build without the feature holds no timer: the timer types have no size and the functions are empty. `pnpm lint:profile-compiled-out` searches the shipping binary for the tag the timer macros put in front of every group and scope name, and for the first line of a profile file.
- A profile is read as text (its summary and its slowest frames come first) or opened in the page under `tools/profile-viewer/`. The page is not part of the program, uses no library and fetches nothing.

## 18. Threads and tasks (Approved under the owner's delegation; the owner has not read it)

- The threads the program starts:
  - The window thread: the operating system's events, the interface pass, every document edit and the painting.
  - `seamwright-sim`, one for each document with a run on, started by `Worker::start`. It owns its `ClothSolver` and never touches a document.
  - `seamwright-mcp`, started by the MCP server's `start_limited` while remote control is on. It serves the control layer to other programs.
  - `file-picker`, started by the executable's `run_on_thread` for as long as a native file dialog is open.
  - `seamwright-writer`, one for each shell, started by `BackgroundWriter::new` when the shell is built and ended when the shell is dropped, after the writes still queued. It writes autosaves, crash copies, the session file and the layouts file. Save, save as, open, close, quit, Recover and Save Layout wait for it (`ShellApp::finish_writes`), and so must any other code that reads or writes one of those files.
  - `seamwright-render`, one while the window has a GPU, started by `RenderThread::start` from the shell's `run` and ended when the window exits. It turns each 3D scene the window thread hands over into GPU buffers of its own, through clones of the toolkit's device and queue, and publishes the newest set. A set is drawn only for the document it was made from. It reads no document. A set of buffers is written again only when nothing else holds it.
- The simulation crate opens a graphics device of its own, apart from the window's, so that a long solve does not wait in the window's queue. The device is on an adapter the window offers (`ClothSolverRegistry::offer_adapters`), and the crate creates no graphics instance of its own. A worker thread opens it at the first solve that needs the card, and the runs share it.
- Work is split into tasks on `rayon`'s global pool, with its default number of threads (the machine's logical processors). The program has one pool. A loop is split with `rayon`'s parallel iterators or `join`.
- A task never takes a lock that the thread waiting for it holds, never reads a file, and waits for another task only through `rayon`'s `join` and scopes.
- A parallel loop is one scope timer on the thread that asked for it. Code that runs in a task opens no scope timer.
- The control layer's wait for the drawn input and its pictures wait until the render thread has published every scene handed over before them.
