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
| `seamwright-geom` | 2D and 3D geometry: points, lines, arcs, Bezier and spline curves, offsetting, intersection, flattening to polylines, triangulation | nothing in the workspace |
| `seamwright-doc` | The document model, its schema, the undo log, the native file format | geom |
| `seamwright-cmd` | The registries: commands, tools, parameter schemas, keymaps, panels, file formats; the mod registration interface | geom, doc |
| `seamwright-io` | Exchange formats: pattern DXF, SVG, PDF, other drafting programs' files, mesh formats, the commercial project format | geom, doc, cmd |
| `seamwright-sim` | Piece meshing, sewing, the cloth solvers, collision, fit measures | geom, doc, cmd |
| `seamwright-render` | wgpu renderers for the 2D canvas and the 3D view, with no window code | geom, doc |
| `seamwright-ui` | The egui front end: shell, docking, panels, canvas hosts | all of the above |
| `seamwright` | The executable | ui |

Rules:

- Only `seamwright-ui` and `seamwright` depend on egui, eframe or a windowing crate. A CI check enforces this.
- Dependencies point one way, as in the table. A crate never depends on one listed below it.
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

- **Command registry.** Every action is defined once: id, label, default shortcut, enabled test, parameter schema, and the function that runs it. Menus, context menus, the command palette, toolbars and shortcut dispatch are all drawn from the registry. Source: the desktop UX skill, scenario playbook 8.
- **Parameter schema.** Each tool and each object type declares its parameters once (name, type, unit, range, default). The property panel, the tool options bar, the command line prompt and the file format are all generated from that schema. This avoids the hand-written dialog per tool found in the drafting programs studied in `docs/research/ui/valentina-seamly2d-ui.md`.
- **Tools.** An interactive tool is a small state machine: it asks for picks in order, shows a live preview, and ends by issuing one command. The same command can be issued without the tool, from a script or a test.
- **Undo.** Each command produces a labelled, reversible change. A continuous drag is one undo step. The history is bounded and survives save.
- **Autosave and recovery.** The program writes recovery data on a timer and offers it after a crash.

## 7. User interface (egui: Approved; details: Proposed)

- egui with eframe, a docking layer for rearrangeable panels, and named workspace layouts with a reset command.
- A 2D pattern canvas and a 3D view, each drawn by `seamwright-render` inside an egui paint callback. Source: `docs/research/ui/cadcraft-opencadstudio-ui.md`.
- One shared selection across the 2D canvas, the 3D view, the object list and the property panel.
- Density and layout follow the desktop and creative-editor UX skills: content is the focus, chrome recedes, every action is reachable by keyboard, and the command palette lists every registered action.
- Accessibility support is turned on from the first milestone.
- All user-visible text goes through a string catalogue so the interface can be translated.

## 8. Simulation (order: Approved; methods: Proposed)

The goal is drape that matches measured fabric closely enough for fit judgement. Sources are the cloth-simulation skill's method selection table and `docs/research/simulation/cloth-reference-candidates.md`.

- **Reference solver first.** A CPU solver with implicit time integration (Newton steps with a preconditioned conjugate-gradient linear solve) is the accuracy reference. Every later solver is checked against it.
- **Energies.** Membrane stretch and shear from the deformation gradient with separate warp, weft and shear values; hinge-based bending; strain limiting.
- **Seams.** Seams close with stiff zero-length springs so edges of unequal length can be sewn and gathered. A seam whose two sides match can be welded into shared vertices after closing.
- **Contact.** Body collision uses a signed-distance field of the avatar. Cloth self-collision uses continuous collision detection with a response method that prevents pass-through. Layer order is stated by the user and enforced.
- **Static drape.** A quasi-static mode settles a garment without simulating time accurately.
- **GPU solver later.** A wgpu compute solver gives interactive speed and high resolution. No existing open solver fits wgpu directly, so this is a port or a new build; the method is chosen when that milestone starts.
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
| GPU | wgpu, through eframe | 30 |
| Maths | glam, with 64-bit types for pattern geometry | 0.34 |
| Serialisation | serde, serde_json | 1 |
| Errors | thiserror | current major |
| Diagnostics | tracing | current minor |
| Zip container | zip | 9 |
| Piece meshing (constrained Delaunay triangulation with refinement) | spade | 2 |
| Interface tests | egui_kittest | 0.37 |
| Native file dialogs | rfd | current |
| Log output | tracing-subscriber | current minor |
| Recycle bin, for files the program retires | trash | current major |

Each crate is added at the task that first needs it. No other dependency is added without the project owner's consent.

## 14. Code style

- Follow the comment, lint, file-size and test-module rules in the project rules file.
- No lint suppressions. No `unsafe` outside a module whose purpose is an FFI or GPU boundary, and each use states its invariant.
- Public items in engine crates have doc comments that state units and invariants.
- Errors are typed per crate. Library crates do not panic on bad input.
- Source files never name proprietary software.

## 15. Testing rules

- Engine crates are tested without a window or GPU.
- Geometry is tested against golden data. The seam-allowance fixtures from the open drafting programs are reused where their licence allows.
- Every command has a test that runs it, undoes it and compares the document with the original.
- File formats have round-trip tests and malformed-input tests.
- The solver has analytic checks (energy derivatives against finite differences) and standard scenes (hanging sheet, cantilever bend, drape over a sphere) compared with reference results.
- Interface tests drive the real application state through the interface test harness.
- Tests use synthetic data only.

## 16. Open choices

- The GPU solver method.
- The mod runtime technology.
