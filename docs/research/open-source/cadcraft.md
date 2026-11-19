# CADCraft: what Seamwright can reuse or learn

Research into the CADCraft 2D CAD application, written to decide what Seamwright (pattern drafting and
draping, Rust + WGPU, server binary plus a desktop and mobile browser client, built for mods) can
port, reimplement or skip.

## Provenance and method

| Item | Value | Source |
|---|---|---|
| Clone location | `<clones>/cadcraft/` (read-only, shallow, one commit visible) | READ: `git log` |
| Commit analysed | `e707ab4d7cc10102e550ad4c5bcecef1084a9baa` ("cargo fmt after the #903 merge"), committed 2026-10-13 | READ: `git rev-parse HEAD`, `git log -1` |
| Workspace version | 0.6.2, edition 2024, MSRV 1.90 (the UI crate needs 1.95) | READ: `cadcraft:Cargo.toml`, `cadcraft:crates/ui-egui/Cargo.toml` |
| Licence | MIT OR Apache-2.0. Copyright "ArtCraft Team and the CADCraft contributors" | READ: `cadcraft:NOTICE`, `cadcraft:LICENSE-MIT`, `cadcraft:LICENSE-APACHE` |
| Upstream | `github.com/storytold/cadcraft` | READ: `cadcraft:Cargo.toml` `repository` |

Every claim below is labelled **READ** (taken from the cited file or from a command run over the
clone) or **INFERRED** (my judgment, not measured). Paths are relative to the clone and written
`cadcraft:<path>`. Line counts come from `wc -l` over every `.rs` file under each crate (tests
included); test counts come from counting `#[test]` occurrences.

**Licence compatibility.** MIT and Apache-2.0 code can go into a GPL-3.0-or-later work. Ported files
must keep the CADCraft copyright and licence notice, and Apache-2.0 also requires keeping the
`NOTICE` text when the Apache option is taken (INFERRED from the licence terms, not legal advice).
One dependency is MPL-2.0: `acadrust`, used only by `cadcraft:crates/dwg` (READ: `cadcraft:NOTICE`).

**Clean-room caveat for porting.** CADCraft targets parity with a proprietary CAD product and names
it throughout its comments, command ids and docs (READ: `cadcraft:CLAUDE.md`, for example the
comment in `cadcraft:crates/geom/src/spline_fit.rs` that describes the fit options "as AutoCAD's
SPLINE Fit method offers them"). Seamwright's rules forbid naming proprietary software in source
files, so every ported file needs its comments rewritten to cite the mathematics or paper instead
(INFERRED). CADCraft's own rules say it never read GPL/LGPL CAD sources and that its file formats
come from public specifications (READ: `cadcraft:CLAUDE.md` "Clean-room"), which is the provenance
claim a port inherits.

## 1. Workspace and crate architecture

### Crate catalogue

| Crate | Layer | Role | `.rs` files | Lines | `#[test]` | Workspace deps | Notable external deps |
|---|---|---|---:|---:|---:|---|---|
| `geom` | L0 | f64 2D/3D math: vectors, `Mat3`/`Mat4`, bounds, line/arc/circle/ellipse, bulge polylines, rational B-splines, NURBS editing, spline fitting, intersections, tangent circles, planar region tracing | 13 | 4,985 | 84 | none | `serde` |
| `dxf` | standalone | DXF tag reader/writer, ASCII and binary, code pages | 4 | 1,171 | 18 | none | `encoding_rs`, `thiserror`, `log` |
| `dwg` | standalone | DWG to/from DXF bytes through `acadrust`; native only | 1 | 456 | 2 | none | `acadrust` (MPL-2.0) |
| `color` | L0 | indexed CAD colour palette, true colour, ByLayer/ByBlock | 1 | 268 | 3 | none | `serde` |
| `doc` | L1 | drawing database: header, symbol tables, blocks, layouts, entities, constraints, copy-on-write `EntityStore`, own hatch and linetype library | 28 | 10,616 | 64 | geom, color | `serde_json` |
| `constraints` | L2 | own parametric solver (damped Gauss–Newton), DOF analysis, expressions, auto-constrain | 10 | 4,158 | 36 | geom, doc | none |
| `fonts` | L2 | own single-stroke drafting font, TrueType/OpenType outlines, TEXT/MTEXT layout, bidi and shaping | 11 | 4,715 | 62 | geom | `skrifa`, `harfrust`, `unicode-bidi` |
| `render` | L2 | display-list builder (linetypes, hatches, text, blocks, dimensions) and a CPU rasteriser | 37 | 9,156 | 134 | geom, color, doc, fonts | `tiny-skia`, `lyon_tessellation`, `rayon` (native) |
| `io` | L3 | DXF mapping, SVG/SVGZ import, SVG/PNG/PDF export | 75 | 22,196 | 291 | geom, color, doc, dxf, dwg, render, fonts | `quick-xml`, `miniz_oxide` |
| `engine` | L4 | `Session`, command registry, prompt machines, snaps, selection, grips, undo, R-tree index, AutoLISP interpreter | 280 | 92,408 | 948 | geom, color, doc, dxf, constraints, fonts, render | `rstar` |
| `ui-egui` | L5 | egui front end, wgpu canvas, menus, palettes, docking, i18n, JSON control channel | 83 | 27,664 | 264 | geom, color, doc, render, engine, fonts | `egui`, `egui-wgpu`, `craft-ui` (git) |
| `mcp` | L5 | MCP server over stdio (headless or bridged to a running app) | 8 | 1,055 | 17 | engine, render, io | none |
| `apps/cadcraft` | app | desktop binary (eframe/wgpu) | 11 | 2,614 | 44 | engine, ui-egui, io | `eframe`, `winit`, `muda`, `hidapi` (per OS) |
| `apps/cadcraft-cli` | app | `info`, `convert`, `run`, `commands`, `mcp` | 5 | 1,132 | 22 | engine, io, mcp, render | none |
| `apps/cadcraft-web` | app | WASM build of the same egui UI | 4 | 549 | 1 | engine, ui-egui, io | `eframe` (wgpu), `wasm-bindgen`, `web-sys` |
| `xtask` | tool | `ci`, `layers`, `assets`, `wasm`, `parity`, `stats`, `version`, `ico` | 7 | 1,097 | 28 | none | `serde_json` |

READ: each `cadcraft:crates/*/Cargo.toml` and `cadcraft:apps/*/Cargo.toml`; layers from
`cadcraft:xtask/src/layers.rs`; counts measured with `wc -l` and `grep -c '#\[test\]'`. Total: about
179,000 lines across `crates/` (READ: `wc -l` total 178,848).

**Stale self-description.** `cadcraft:docs/architecture.md` says "about 57,000 lines" and gives
`engine` 25,090 lines and 295 commands, counted 2026-10-10 (READ). The measured `engine/src` alone is
72,781 lines and there are 410 `CommandSpec::new(` call sites (READ: `wc -l`, `grep`). The project
roughly tripled in three days or the doc counted differently; either way its numbers are not
current (INFERRED).

### Layering and separation

- The dependency layering L0 `geom`/`color` → L1 `doc` → L2 `fonts`/`render`/`constraints` → L3 `io`
  → L4 `engine` → L5 `ui-egui`/`mcp` → apps is enforced mechanically by `cargo xtask layers`, which
  reads `cargo metadata` and fails on a violation (READ: `cadcraft:xtask/src/layers.rs`,
  `cadcraft:xtask/src/main.rs` `cmd_layers`).
- Nothing below L5 depends on egui, eframe, winit, wgpu or rfd (READ: `cadcraft:CLAUDE.md`
  "Layering"; confirmed by the dependency lists above). wgpu is reached only through `egui-wgpu`
  inside `ui-egui` (READ: `cadcraft:crates/ui-egui/src/gpu.rs` imports `egui_wgpu::wgpu`).
- `cargo xtask wasm` runs `cargo check --target wasm32-unknown-unknown` on every crate at L4 or
  below plus `ui-egui` (READ: `cadcraft:xtask/src/main.rs` `wasm_set`, `cmd_wasm`).
- The geometry layer is clean: `geom` depends only on `serde` (READ). The solver is not: it imports
  `Drawing`, `EntityKind` and `Handle` from `doc` (READ: `cadcraft:crates/constraints/src/model.rs`,
  `lib.rs`, `dof.rs`), but its numerical core `lm.rs` and the expression language `expr.rs` import
  nothing from `doc` (READ: their `use` lines).
- Public surface: `geom` re-exports about 30 items from `cadcraft:crates/geom/src/lib.rs`; `engine`
  exposes 18 public modules and re-exports `doc`, `geom` and `render` wholesale (READ:
  `cadcraft:crates/engine/src/lib.rs`). The engine is a broad surface, not a curated API (INFERRED).

## 2. Geometry and CAD kernel

### What exists

| Capability | Where | State |
|---|---|---|
| `Vec2`, `Vec3`, `Mat3`, `Mat4`, `Bounds2` | `cadcraft:crates/geom/src/vec.rs`, `mat.rs`, `bounds.rs` | READ: present |
| Line, Arc, Circle, Ellipse, bulge `Polyline`, `Segment` enum | `cadcraft:crates/geom/src/curve.rs` | READ: closest point, bounds, tessellation, 3-point arc/circle, tangent points, common tangents |
| Rational B-spline, evaluation, tessellation | `cadcraft:crates/geom/src/spline.rs` | READ |
| NURBS editing: derivative, Boehm knot insertion, split, sub-curve, clamp, reverse, degree elevation, join, rational arcs/ellipses, extension, arc length and inverse | `cadcraft:crates/geom/src/nurbs.rs` (772 lines) | READ: "Every loop is capped and degenerate input gives `None`" |
| Fit-point interpolation and least-squares approximation, knot parametrisation (chord, sqrt, uniform) | `cadcraft:crates/geom/src/spline_fit.rs` (897 lines) | READ: cites Piegl & Tiller, *The NURBS Book*, ch. 9 |
| Intersections: line–line, line–circle, circle–circle, segment–segment | `cadcraft:crates/geom/src/intersect.rs` (128 lines) | READ: closed form only |
| Tangent circles to two curves (fillet), including ellipse/spline | `cadcraft:crates/geom/src/fillet.rs` | READ: sampled offsets then Newton refinement |
| Planar region tracing (enclosing loop, islands, gap closing) | `cadcraft:crates/geom/src/region.rs` (714 lines) | READ: split at crossings, merge vertices, "sharpest left turn" face walk, capped input |
| Even-odd triangulation (slab decomposition) | `cadcraft:crates/render/src/fill.rs` | READ |
| Offsets | `cadcraft:crates/engine/src/cmd/modify.rs` `offset_kind`, `offset_polyline` | READ: in the engine, not in `geom` |
| Trim / extend / break / join | `cadcraft:crates/engine/src/cmd/modify.rs`, `modify2.rs`, `trimextend.rs` | READ: in the engine |
| Region booleans (union, subtract, intersect) | `cadcraft:crates/engine/src/cmd/inquiry/regions.rs` | READ: only for regions whose boundaries do not cross or touch; overlapping boundaries report "not available yet" |
| Parametric constraints: 12 geometric kinds plus distance, angle, radius, diameter | `cadcraft:crates/doc/src/constraint.rs`, `cadcraft:crates/constraints/` | READ |
| 3D | `Polyline3d` and `Face3d` entities only | READ: `cadcraft:crates/doc/src/entity.rs`; no meshes or solids (READ: `cadcraft:docs/architecture.md` "Data model"); 3D parity 2% (READ: `cadcraft:ROADMAP.md`) |

### Numerical robustness

- One absolute tolerance `EPS = 1e-9` (READ: `cadcraft:crates/geom/src/lib.rs`). The project's own
  audit lists ad-hoc absolute tolerances (1e-12, 1e-14, 1e-3/1e-4 world units), **no robust
  predicates**, and untested large-coordinate behaviour (READ: `cadcraft:docs/geometry-parity.md`
  "Numbers and tolerances").
- Robustness is pursued as never-panic, not as exactness: non-finite angles normalise to 0, segment
  counts are clamped to 4,096, loops and allocations are capped, degenerate input returns `None`
  (READ: `cadcraft:crates/geom/src/lib.rs` `norm_angle`, `arc_segments`; module docs of `nurbs.rs`,
  `region.rs`, `fillet.rs`).
- Property tests use a hand-written fixed-seed xorshift generator, a few thousand cases per
  property, with known-answer checks at 1e6–1e7 coordinates (READ:
  `cadcraft:crates/geom/src/property_tests.rs`).
- Edits that would produce NaN or infinite coordinates are refused and the drawing is kept (READ:
  `cadcraft:crates/engine/src/finite.rs`).

### Known weak points (from CADCraft's own audit)

READ: `cadcraft:docs/geometry-parity.md` "Intersections" and "Offsets".

- Line/arc against ellipse or spline intersections are found on tessellations; ellipse–ellipse,
  ellipse–spline and spline–spline are "polygon approximations only".
- **No self-intersection routine** for curves or offset loops.
- Spline offset: tessellate, offset the vertices along normals, keep about 40 points, refit — the
  doc calls it "lossy" (also READ in code: `decimate(&off, 40)` in
  `cadcraft:crates/engine/src/cmd/modify.rs`).
- Polyline offset: arc bulges are not recomputed after endpoints move, **no loop cleanup**, collapsed
  segments not removed.

### Relevance to Seamwright

- **2D pattern geometry** (INFERRED): pattern pieces are closed loops of lines, arcs and splines;
  the core operations are seam-allowance offsets of mixed loops, intersections of those offsets,
  arc-length walking (notch placement, seam-length matching), splitting curves at a length, and
  smooth spline construction through points. CADCraft gives exact versions of the arc-length,
  split, join and fit pieces (`nurbs.rs`, `spline_fit.rs`), but its offset is exactly the part a
  pattern tool cannot use: seam allowance on a curved piece needs a tolerance-bounded spline offset
  with loop cleanup, which CADCraft lacks.
- **Constraint solver** (INFERRED): a minimal-movement, conflict-reporting Gauss–Newton solver with
  DOF reporting maps well onto parametric pattern drafting (measurements drive a draft). Its
  numerical core is small (`lm.rs` 360 lines, `dof.rs` 195, `expr.rs` 324; READ: `wc -l`), but its
  model layer is tied to CADCraft's `Drawing`.
- **3D meshes**: nothing to take. Seamwright's draping needs triangle meshes, cloth simulation and
  collision; CADCraft has none of these (READ: entity list above).

## 3. Rendering and UI stack

| Area | What CADCraft does | Maturity |
|---|---|---|
| Render pipeline | `render::build` turns a drawing space into a `DisplayList` of world-space polylines, triangles and points tagged with entity handle and colour; linetypes, hatches, text, blocks and dimensions are expanded on the CPU (READ: `cadcraft:crates/render/src/lib.rs` module doc) | Mature for 2D |
| GPU | One `egui_wgpu` paint callback; vertex data rebuilt per (document, revision, tessellation band, background, lineweight, origin) and uploaded once; per frame only a view uniform changes. Batches: triangles, 1-px hairlines, instanced screen-space quads for wide lines and points. Positions are f32 relative to a per-build origin that follows the view at deep zoom (READ: `cadcraft:crates/ui-egui/src/gpu.rs` module doc, `choose_origin`) | Solid, simple; no render graph, no depth, no 3D |
| Shader portability | Inline WGSL using only vertex buffers and one uniform buffer, "so it runs on WebGPU and WebGL2" (READ: `gpu.rs`) | — |
| Device loss | `GpuFaults` records wgpu errors and device loss; the canvas falls back to the CPU path when no wgpu state is present (READ: `gpu.rs` `error`, `device_lost`, module doc) | Present |
| CPU raster | `tiny-skia` rasteriser for PNG export, plot preview and tests (READ: `cadcraft:crates/render/src/lib.rs`) | Present |
| Picking | R-tree over entity bounds (`rstar`), cached per space keyed by copy-on-write chunk identity so a stale index cannot be returned; hit tests on tessellated polylines (READ: `cadcraft:crates/engine/src/spatial.rs`, `select.rs`) | Good design |
| Snaps / grips / overlays | Object snaps, polar tracking, ortho; grips; crosshair, rubber bands, snap markers, ViewCube drawn as egui shapes over the canvas (READ: `cadcraft:crates/engine/src/snap.rs`, `grips.rs`; `cadcraft:crates/ui-egui/src/canvas.rs` module doc) | Mature for 2D |
| UI framework | egui 0.36 via eframe; docking from the external `craft-ui` crate pinned by git rev (READ: `cadcraft:Cargo.toml`, `cadcraft:crates/ui-egui/src/docking.rs`) | Mature desktop UI |
| i18n | TSV catalogues, 10+ languages at roughly 1,000–1,250 rows each (READ: `cadcraft:crates/ui-egui/src/i18n/*.tsv` line counts) | Present |
| UI tests | `egui_kittest` with the `wgpu` and `snapshot` features (READ: `cadcraft:crates/ui-egui/Cargo.toml`) | Present |
| Web | The whole egui app compiled to WASM with eframe's web runner, WebGPU with WebGL2 fallback, built by Trunk; one full-screen canvas; responsive viewport meta declared (READ: `cadcraft:apps/cadcraft-web/index.html`, `Trunk.toml`, `Cargo.toml`) | Works; no server |
| Touch / mobile | Pinch zoom through `egui::InputState::multi_touch` (READ: `cadcraft:crates/ui-egui/src/animation.rs`). No phone layout or touch-first interaction found by grep for mobile/phone/narrow/compact (READ: grep; absence is INFERRED from that search only) | Desktop-first |

## 4. Application architecture

### Command system

- **Everything is a command.** A `CommandSpec` holds a static id, label, menu path, shortcut,
  aliases, a params doc string, an `enabled` check, a JSON `run: fn(&mut Session, &Value)`, an
  `undoable` flag, an optional interactive prompt machine factory and a `transparent` flag (READ:
  `cadcraft:crates/engine/src/cmd/mod.rs`). The command line, menus, toolbar, scripts, CLI, control
  channel and MCP all dispatch to the same specs (READ: `cadcraft:CLAUDE.md`).
- **Two entry paths.** `Session::execute(id, params)` runs the JSON form with no dialogs;
  `Session::start` / `input` / `cmdline` drive an `Interactive` state machine with `prompt`,
  `input`, `begin`, `preview` (rubber band) and `drag` (READ: `cadcraft:crates/engine/src/lib.rs`,
  `cadcraft:crates/engine/src/prompt.rs` `trait Interactive`).
- **The registry is closed.** `command_specs()` is a `OnceLock<Vec<CommandSpec>>` built from a
  hard-coded list of per-module `specs()` calls; fields are `&'static str` and `fn` pointers (READ:
  `cadcraft:crates/engine/src/cmd/mod.rs`). There is no runtime registration path (INFERRED from the
  code: adding a command means editing this list and rebuilding).
- **Crash guard.** `Session::execute` wraps `run` in `catch_unwind`, restores the pre-command
  drawing and selection on panic and returns `EngineError::Internal`; the interactive machine's
  factory, `begin`, `prompt` and `preview` are wrapped too (READ: `cadcraft:crates/engine/src/lib.rs`
  `execute`, `cadcraft:crates/engine/src/guard.rs`).

### Undo/redo and document model

- Undo is whole-document snapshots: `Snapshot { label, doc: Arc<Drawing>, selection }` pushed on
  an undo stack after any undoable command that changed the document pointer (READ:
  `cadcraft:crates/engine/src/lib.rs` `Snapshot`, `DocState`, `execute`, `undo`, `redo`).
- It is cheap because `EntityStore` is chunked copy-on-write (`Arc<Chunk>` of `Arc<Entity>` plus a
  sharded handle index): a clone copies pointers, an edit copies one chunk and one shard (READ:
  `cadcraft:crates/doc/src/store.rs`). Undo groups and marks live in `undoctl.rs` (READ: module list).
- The same chunk identity keys the spatial-index cache (READ: `spatial.rs`), so undo back to a
  cached state reuses its index.
- **No native file format.** `Drawing` is not `Serialize`; DXF is the save format and autosave
  writes DXF too (READ: `cadcraft:crates/doc/src/lib.rs` `#[derive(Clone, Debug, PartialEq)] pub
  struct Drawing`; `cadcraft:crates/engine/src/autosave.rs`).
- No collaboration, server or multi-user model (READ: "Collaboration and cloud 5%" in
  `cadcraft:ROADMAP.md`).

### Extension and scripting

- **No plug-in API.** A Rust/WASM plug-in API is listed as unbuilt work, 30–50 h, "owner decision:
  Rust/WASM plug-ins" (READ: `cadcraft:docs/gaps.md` row E4). grep for `plugin`, `libloading`,
  `wasmtime`, `mlua`, `rhai` over `crates/` and `apps/` finds nothing (READ).
- **AutoLISP interpreter** (5,523 lines): explicit-stack evaluator that can suspend for input
  (`getpoint`, `pause`) and resume next frame, per-drawing symbol tables, a run is one undo step,
  bounded recursion, long loops sliced per frame so the UI stays live (READ:
  `cadcraft:crates/engine/src/lisp/mod.rs`, `cadcraft:docs/autolisp.md`). Startup files load from a
  per-user support folder; a drawing's own folder is never searched (READ: `cadcraft:docs/autolisp.md`).
- **External control.** A JSON-lines control channel on `127.0.0.1:PORT` (`cmdline.input`,
  `engine.execute`, `ui.screenshot`, ...), with an explicit timeout contract that says whether a
  retry is safe (`not-run` vs `may-have-run`) (READ: `cadcraft:docs/control-protocol.md`). An MCP
  server over stdio drives a headless session or a running app (READ:
  `cadcraft:crates/mcp/src/lib.rs`).

### File formats

| Format | Direction | Where | Notes |
|---|---|---|---|
| DXF (ASCII, binary, pre-2007 code pages) | read/write | `cadcraft:crates/dxf/` (tags), `cadcraft:crates/io/src/dxf_read*`, `dxf_write.rs` | Tag layer is standalone and from the published reference (READ). Unknown entities and objects are kept and written back (READ: `cadcraft:docs/gaps.md` FF1) |
| DWG | read/write | `cadcraft:crates/dwg/` | Via `acadrust` (MPL-2.0) to DXF bytes; native only (READ) |
| SVG / SVGZ | import | `cadcraft:crates/io/src/svg_read.rs` (945 lines) | `quick-xml`, no entity expansion beyond the predefined five (READ: `cadcraft:Cargo.toml` comment) |
| SVG | export | `cadcraft:crates/io/src/svg.rs` (107 lines) | Fitted to extents or a window (READ) |
| PDF | export | `cadcraft:crates/io/src/pdf.rs`, `pdf/fonts.rs` | Own minimal writer, no file access (web-safe), one page per sheet, layers as optional-content groups, plot scale 1:1 on paper (READ: module doc) |
| PNG | export | `cadcraft:crates/io/src/lib.rs` `png*` | CPU raster (READ) |

## 5. Project conventions

| Convention | What CADCraft does | Adopt / avoid for Seamwright |
|---|---|---|
| Never-crash policy | `#![deny(clippy::unwrap_used, expect_used, panic, unimplemented, todo, unreachable)]` at every crate and app root (READ: grep found it in all 15 roots); `unsafe_code = "forbid"` workspace-wide (READ: `cadcraft:Cargo.toml`); hostile-input regression tests such as `hostile_dxf_does_not_panic` (READ: `cadcraft:CLAUDE.md`) | **Adopt.** A pattern file from another user, or a mod, is hostile input (INFERRED) |
| Layering gate | `cargo xtask layers` from `cargo metadata` (READ) | **Adopt** the idea as a Seamwright gate (kernel crates may not depend on wgpu/UI/server crates) |
| WASM gate | `cargo xtask wasm` checks the lower layers for `wasm32-unknown-unknown` (READ) | **Adopt**: Seamwright's browser client needs the same guarantee for shared geometry crates |
| Asset attribution gate | `cargo xtask assets` fails when an asset file has no row in `ATTRIBUTION.md` (READ: `cadcraft:ATTRIBUTION.md` header) | **Adopt**: mods and bundled block patterns will bring assets (INFERRED) |
| Test layout | Sibling test files are used (`#[cfg(test)] mod tests;` in `cadcraft:crates/geom/src/lib.rs`), but 114 inline `#[cfg(test)] mod x {` bodies remain (READ: grep) | Seamwright already forbids inline bodies; ported files must be split (INFERRED) |
| Lint suppressions | `clippy::too_many_arguments = "allow"` and `type_complexity = "allow"` workspace-wide; 28 `#[allow(...)]` attributes in source, 19 of them `too_many_arguments` (READ: `cadcraft:Cargo.toml`, grep) | **Avoid.** Each would fail Seamwright's suppression gate; ported code must be refactored, not carried with its allows |
| CI | Only two workflows: `packaging-lint.yml` and `release.yml`, both delegating to `storytold/craft-common-actions@main`. **No workflow runs build, clippy or tests**; the roadmap's first item is "run `cargo xtask ci` on every PR" (READ: `cadcraft:.github/workflows/`, `cadcraft:ROADMAP.md` "Upcoming") | **Avoid.** Seamwright's per-OS CI matrix is stricter; CADCraft's roughly 2,000 tests are enforced only locally |
| Unpinned shared actions | Shared workflows tracked at `@main` on purpose (READ: comment in `packaging-lint.yml`) | **Avoid** for Seamwright (INFERRED: supply-chain and reproducibility risk) |
| Agent files | `CLAUDE.md` and `AGENTS.md` are near-identical; they point at a gitignored `plan/` folder and an external `craftrules` repo (READ) | **Avoid** the split: instructions an agent cannot see in the repo cannot be followed or reviewed (INFERRED) |
| Progress docs | `ROADMAP.md` with parity percentages and agent-hour estimates; `docs/gaps.md` work list; per-dimension parity checklists; `cargo xtask parity` regenerates a menu-breadth checklist (READ) | Partial adopt: the generated checklist is a measured metric; the hand-estimated "% ready" numbers are not (INFERRED) |
| Packaging | `packaging/{linux,macos,windows,web}`, icon generation script, Flatpak/AppStream lint, signed macOS/Windows releases through shared actions (READ: `cadcraft:packaging/`, `release.yml`) | Reference when Seamwright ships desktop builds |
| Formatting | `max_width = 150`, `use_small_heuristics = "Max"` (READ: `cadcraft:rustfmt.toml`) | Neutral |

## 6. Portability verdicts

| Crate / module | Verdict | Reason |
|---|---|---|
| `geom` `vec.rs`, `mat.rs`, `bounds.rs` | **PORT** | Small, dependency-free, panic-free f64 math (READ). Rewrite comments; consider whether Seamwright standardises on an existing math crate instead (question below) |
| `geom` `curve.rs`, `intersect.rs` | **PORT** | Exact closed-form line/arc/circle work and bulge conversion that pattern pieces need (READ). Absolute tolerances must become a tolerance context before large-scale use (INFERRED) |
| `geom` `spline.rs`, `nurbs.rs`, `spline_fit.rs` | **PORT** | Textbook NURBS (knot insertion, split, join, elevation, arc length and its inverse, Piegl & Tiller fitting) with capped loops (READ). Directly serves seam-length matching, notch walking and smooth curve drafting (INFERRED). 84 tests in the crate (READ) |
| `geom` `fillet.rs` | **REIMPLEMENT** | Sampled-offset plus Newton approach (READ) is a reasonable reference, but Seamwright needs it on a robust offset foundation, not on tessellations (INFERRED) |
| `geom` `region.rs` | **REIMPLEMENT** | Face-walk with gap closing is useful for "find the piece outline from loose curves" (READ), but it works on polylines with absolute tolerances (READ); Seamwright piece outlines should stay curve-exact (INFERRED) |
| `geom` `property_tests.rs` approach | **PORT** (the technique) | Dependency-free seeded property tests at large coordinates (READ) |
| Offsets, trim/extend, booleans (in `engine/cmd`) | **SKIP** | Lossy spline offset, no loop cleanup, no self-intersection, booleans only for non-crossing regions (READ: `cadcraft:docs/geometry-parity.md`, `regions.rs`). Seam allowance is Seamwright's core operation and needs a correct implementation from the literature |
| `constraints` `lm.rs`, `dof.rs`, `expr.rs` | **PORT** (core) | Minimal-norm damped Gauss–Newton with conflict and redundancy reporting and DOF via QR (READ: module docs); `lm.rs` and `expr.rs` have no `doc` coupling (READ) |
| `constraints` `model.rs`, `residual.rs`, `auto.rs` | **REIMPLEMENT** | Tied to CADCraft's `Drawing`, `EntityKind`, `GeomRef` (READ); rewrite against Seamwright's pattern model using the ported core |
| `doc` `store.rs` (`EntityStore`) | **PORT** (design and likely code) | Chunked copy-on-write store giving cheap undo snapshots and cache keys (READ). 367 lines (READ). Needs adaptation to Seamwright's entity type (INFERRED) |
| `doc` rest (entities, tables, headers, plot styles, GD&T) | **SKIP** | Drafting-product data model (READ: entity list); not a pattern model |
| `dxf` (tag layer) | **PORT** | Standalone, from the published reference, no workspace deps, hostile-input limits (READ). DXF is the transport for pattern-interchange formats (INFERRED) |
| `io` DXF mapping | **REIMPLEMENT** | Maps to CADCraft's drawing model (READ); Seamwright needs its own mapping for its piece model and the pattern-interchange conventions |
| `io` PDF writer | **PORT** (with changes) | Own, web-safe PDF writer with layers and 1:1 paper scale (READ). Seamwright needs tiled print-at-home output on top (INFERRED) |
| `io` SVG import/export | **REIMPLEMENT** (use as reference) | Small export (107 lines) and a hostile-input-aware importer (READ); tied to the drawing model |
| `dwg` | **SKIP** | Drafting interchange Seamwright does not need; MPL-2.0 dependency, native only (READ) |
| `color` | **SKIP** | CAD colour index palette (READ) |
| `fonts` stroke font and layout | **PORT** (stroke font), **SKIP** (MTEXT) | An original public-domain single-stroke font (READ: `cadcraft:crates/fonts/src/stroke.rs`) suits labels plotted or cut on pen plotters and cutters (INFERRED). MTEXT formatting is drafting-specific |
| `render` display list and CPU raster | **REIMPLEMENT** | The handle-tagged display-list idea and the f32-relative-origin trick are worth copying (READ: `render/src/lib.rs`, `gpu.rs`); the content (linetypes, hatches, dimensions) is drafting-specific. CPU raster is useful for server-side thumbnails (INFERRED) |
| `render` `fill.rs` | **PORT** | Robust even-odd slab triangulation, capped (READ); fills pattern pieces with holes |
| `engine` `Session`/`CommandSpec`/`Interactive` | **REIMPLEMENT** | The command-as-single-entry-point design is right for Seamwright (INFERRED), but the registry is static `fn` pointers in a hard-coded list (READ), which cannot host mods |
| `engine` `spatial.rs` | **PORT** (design) | R-tree with copy-on-write identity keys (READ) |
| `engine` `guard.rs` / `finite.rs` | **PORT** (design) | Panic restore and non-finite refusal (READ); both matter more once mods run inside the session (INFERRED) |
| `engine` snaps, grips | **REIMPLEMENT** | 2D drafting snaps are relevant (endpoint, midpoint, intersection, tangent) but are tied to CADCraft entities (READ: module imports) |
| `engine` `lisp/` | **SKIP** | A language chosen for compatibility with a proprietary ecosystem (READ); the suspend/resume-for-input and per-frame slicing design is worth studying for any Seamwright scripting runtime (INFERRED) |
| `ui-egui` | **SKIP** (reference only) | Desktop-first egui; Seamwright's client must be touch-first on phones (CLAUDE.md). `gpu.rs` is a useful reference for a WebGPU/WebGL2-safe 2D line/fill pipeline (READ) |
| `mcp`, control channel | **REIMPLEMENT** | The control protocol's retry-safety contract and the headless/remote split are good ideas (READ) for Seamwright's server; the code is bound to the CADCraft engine |
| `xtask` `layers`, `wasm`, `assets` | **PORT** (adapt) | Small (READ), and directly match Seamwright gates it lacks (INFERRED). Seamwright's gates are pnpm/Node scripts, so this may be reimplemented in that runner instead (question below) |
| `apps/*` | **SKIP** | Product shells |

**Test coverage observations.** About 2,000 `#[test]` functions in total (2,018 by count), concentrated in `engine`
(948), `io` (291) and `ui-egui` (264) (READ: counts above). No coverage measurement was run, and
none is configured (READ: no coverage tooling in `Cargo.toml` or workflows). The tests have no CI
enforcement (READ: workflows). I did not build or run the test suite (not verified that it passes).

## 7. Recommendations for Seamwright's first milestones

1. **Start the geometry kernel from CADCraft's `geom`** (vectors, curves, exact intersections,
   NURBS editing, fitting) rather than from zero, and record provenance per file. Rewrite comments
   to cite the mathematics, split inline test modules, and remove every lint suppression on the way
   in (INFERRED).
2. **Do not port the offset, trim or boolean code.** Build seam-allowance offset, self-intersection
   removal and curve booleans as Seamwright's own first-class kernel work, with a tolerance context
   instead of a global `EPS`, because CADCraft's audit marks exactly these as its weakest parts
   (READ: `cadcraft:docs/geometry-parity.md`; recommendation INFERRED).
3. **Adopt the "everything is a command" architecture, but with an open registry.** Commands keyed
   by string id, a JSON parameter form and an interactive form, one dispatch path for UI, scripts,
   server API and agents, with panic restore around every call. Unlike CADCraft, registration must
   be runtime and data-driven so mods add commands without editing a central list (INFERRED from
   the closed `OnceLock` registry, READ).
4. **Adopt copy-on-write document snapshots for undo** (`EntityStore` design) early, because it
   also keys caches and makes "restore on failed command" free (READ: `store.rs`, `spatial.rs`).
   Decide early how this interacts with server-side collaboration, which CADCraft never had to
   solve (INFERRED).
5. **Define a native, versioned pattern file format from the start.** CADCraft has none and uses
   DXF as its save format (READ), which forced it into a large "round-trip what we don't model"
   effort (READ: `cadcraft:docs/gaps.md` FF1). Use the ported `dxf` tag crate only for interchange.
6. **Copy the gates, not the CI.** Add layering and WASM-check gates and an asset-attribution gate
   to Seamwright's gate tiers; keep Seamwright's per-OS CI matrix, which CADCraft lacks (READ/INFERRED).
7. **Take the parametric solver core** (`lm.rs`, `dof.rs`, `expr.rs`) for measurement-driven
   drafting once the piece model exists; write the residual model against Seamwright's types.
8. **Do not use CADCraft for 3D or for the mobile client.** Nothing in it addresses meshes, cloth
   or touch-first layout (READ: entity list, UI grep).

## Open questions for the user

1. The task brief calls CADCraft the user's own repository; its `NOTICE` credits "ArtCraft Team and
   the CADCraft contributors" at `storytold/cadcraft`. Should ported files carry that notice as
   written, or does the user hold copyright to the parts being ported (which would change the
   notice Seamwright records)?
2. Port CADCraft's own `Vec2`/`Mat3` math, or standardise Seamwright on an established math crate
   (and port only the curve and NURBS algorithms onto it)?
3. Seamwright's gates run under pnpm/Node. Should the layering and WASM checks be written there, or
   is a Rust `xtask` acceptable alongside them?
4. Is the egui `gpu.rs` approach (one 2D line/fill pipeline in a paint callback) acceptable as a
   reference for Seamwright's 2D pattern view, or does Seamwright want a render graph from the start
   because the same client must also show 3D draping?
