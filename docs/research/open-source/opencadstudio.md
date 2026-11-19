# Open CAD Studio as a Reference for 2D Drafting, Rendering and Plugins

Research input for Seamwright milestone planning. Subject: what the Open CAD Studio (OCS) Rust code
base offers Seamwright for 2D pattern drafting, CAD file exchange (DXF, including the AAMA/ASTM
pattern dialect), GPU rendering through `wgpu`, the browser build, and a plugin/modding system;
and which parts to port, re-implement or skip.

## 0. Conventions, Scope and Licence

* **Reference tree.** A shallow clone of OCS `main` at commit `07fd162` (commit date 2026-10-14,
  app version `2026.41.0` in `Cargo.toml`). Paths are written `OpenCADStudio:<path>`, meaning
  `<clones>/OpenCADStudio/<path>`. The clone was not modified.
* **Evidence labels.** Every claim carries one of:
  * **READ** — taken from the cited file (or measured with `ls`/`wc`/`grep` over the cited path).
  * **INFERRED** — my reasoning from what was read; alternatives not excluded. Verify before
    building on it.
  * **REMOTE** — read from GitHub's API for a repository that is *not* in the clone (the three
    external crates below). Not inspected as source.
* **Line counts** are raw `wc -l` over `*.rs` (comments, blank lines and tests included).
* **Licence.**
  * OCS root: `OpenCADStudio:LICENSE` is the GPL v3 text; `OpenCADStudio:README.md` "License"
    says "GNU General Public License v3.0" with no "or later" wording; the root `Cargo.toml` has no
    `license` field (READ). No source file carries a copyright or SPDX header (READ: `grep` for
    `Copyright|SPDX` over `src/` and `crates/` returns nothing).
  * `OpenCADStudio:crates/ocs_plugin_api/Cargo.toml` and
    `OpenCADStudio:plugins/opencad-python/Cargo.toml` declare `GPL-3.0-only` (READ).
  * `OpenCADStudio:crates/dwg-thumbnailer` and `dwg-thumbnailer-win` declare
    `MIT OR Apache-2.0` (READ).
  * **Consequence (INFERRED legal reading, confirm with the user):** Seamwright is
    `GPL-3.0-or-later`. GPL-3.0-only code can be combined into it, but every file containing
    ported OCS code must stay GPL-3.0-only, so the combined binary is effectively GPL-3.0-only
    until that code is removed. This is different from the Blender study, where GPL-2.0-or-later
    made "or later" free. Provenance for a port must name the OCS repository, commit `07fd162`,
    the source file, and "Copyright Open CAD Studio contributors" (the only attribution the tree
    gives, READ `OpenCADStudio:docs/plugin-architecture.md` header "Author: Open CAD Studio
    contributors").
  * **The CAD engine is not in the clone.** DWG/DXF I/O, the geometry kernel, the constraint
    solver and the node graph are external git dependencies pinned in `OpenCADStudio:Cargo.toml`:
    `opencadcodec` (rev `3bdc002`), `opencadkernel` and `opencadkernel-constraints` (rev
    `a496394`), `opencadgraph` (rev `04ca67c`) (READ). All three repositories are
    **MPL-2.0** per GitHub's licence detection; `opencadcodec` is a fork of `hakanaktt/acadrust`
    (REMOTE). MPL-2.0 is GPL-compatible through its Secondary License clause unless a file is
    marked "Incompatible With Secondary Licenses" (INFERRED; file headers not inspected). These
    crates are better candidates for Seamwright than OCS itself because they are separately
    versioned libraries with a weaker, file-level copyleft.
  * Bundled assets with third-party origin: `OpenCADStudio:assets/linetypes/OpenCADStudio.lin`
    opens with ";; H7CAD linetypes for metric system (from QCAD)" (READ);
    `OpenCADStudio:assets/fonts/*.lff` are LibreCAD-format stroke fonts (INFERRED from the `.lff`
    extension and file names; their origin and licence are not recorded in the tree).

---

## 1. Headline Findings

1. **OCS is one 583,099-line application crate, not a layered workspace.** `src/` holds 706 `.rs`
   files; the five workspace crates together hold 18,018 lines, of which `ocs_plugin_api` is
   16,934 (READ, `wc -l`). Kernel, UI and rendering are separated by *module*, not by crate:
   `scene/` (139,614 lines) imports `iced` and `wgpu`, `app/` (172,276) is the iced Elm-style
   update loop, and `command.rs` imports `crate::scene::Scene` (READ). There is no reusable
   headless "drafting core" crate inside OCS.
2. **The reusable engine lives outside the clone, in three MPL-2.0 crates.** OCS calls
   `codec::` from 411 files and `kernel::` from 121 files (READ, `grep -l`). Its document model
   *is* `opencadcodec::CadDocument` and its entity set *is* the closed `codec::EntityType` enum
   (48 variants, READ `OpenCADStudio:docs/plugin-host-model.md`). OCS adds behaviour through
   traits in `OpenCADStudio:src/entities/traits.rs` (`RenderConvertible`, `Grippable`,
   `PropertyEditable`, `Transformable`, …).
3. **DXF/DWG I/O is a hand-written pure-Rust reader/writer (opencadcodec), and it claims DXF R12
   (AC1009) read/write** (REMOTE, codec README "File Version Support" table). That is the DXF
   version AAMA/ASTM pattern files use. OCS itself has **no AAMA/ASTM awareness at all**: `grep -i
   "aama|astm|D6673"` over the tree finds nothing (READ). OCS's own save targets start at R14
   (READ `OpenCADStudio:README.md` "File workflows").
4. **The 2D parametric constraint stack is the most relevant capability for pattern drafting.**
   `OpenCADStudio:src/scene/parametric_solve.rs` (5,019 lines) maps drawing entities into an
   `opencadkernel-constraints` `System` and solves it with Levenberg–Marquardt (`solve_lm`) or
   dogleg (`solve_dl`), with constraint kinds covering point-line, circle/arc, conic, B-spline and
   generic curve value, plus redundancy diagnosis (`kernel_constraints::diagnosis`) (READ, imports
   at the top of the file). Named parameters and an expression evaluator exist
   (`scene/named_parameters.rs`, `app/expr_eval.rs`, READ).
5. **Rendering is `wgpu` through iced's `shader` widget, with analytic GPU primitives.**
   25 WGSL shaders in `OpenCADStudio:src/shaders/` (READ). `wire.wgsl` draws every 1-D segment as
   an instanced screen-space quad with linetype dashes evaluated on the GPU from cumulative arc
   length; `circle.wgsl` draws circles analytically with `fwidth` anti-aliasing and no
   tessellation (READ, file headers). This is directly applicable to drawing pattern outlines,
   seam lines and dashed grain/fold lines.
6. **One source tree builds native and WebAssembly.** `trunk` builds `web-app.html` to
   `wasm32-unknown-unknown`; the web build uses WebGL2 (wgpu GL backend), a single window with
   in-canvas modals, one Web Worker for DWG/DXF parse and save, and fetched Noto font subsets
   (READ `OpenCADStudio:Trunk.toml`, `docs/native-vs-web.md`). CI type-checks the wasm target on
   every change (READ `.github/workflows/web-check.yml`). OCS has **no server**: the web app is a
   static client.
7. **Touch is gesture-level only; the UI is a desktop ribbon.** `OpenCADStudio:src/input/touch.rs`
   (242 lines) maps 2-finger pan/pinch, 3-finger orbit, and taps; the ribbon degrades panel by
   panel on narrow widths (`ui/ribbon/collapse.rs`, READ). I found no phone-specific layout
   (INFERRED from `grep` for phone/compact layouts finding only one comment in
   `ui/ribbon/mod.rs`). Not a model for Seamwright's mobile requirement.
8. **The plugin system is out-of-process native `cdylib`s with no sandbox and a fragile ABI.**
   The host spawns itself in runner mode, the runner `dlopen`s the plugin and talks back over a
   local socket; plugins must match the host's exact `rustc` version and `opencadcodec` source or
   are refused; it does not run on the web; "Process isolation … is not a security sandbox"
   (READ `OpenCADStudio:docs/plugin-architecture.md`). API version 8, minimum supported 3 (READ
   `crates/ocs_plugin_api/src/manifest.rs`). Plugins add ribbon tabs, prefixed commands,
   interactive point-pick commands and XDATA records; they **cannot add entity kinds, renderers or
   file formats** (INFERRED from the `HostApi` table and the closed `EntityType` enum).
9. **Scripting is RustPython inside a plugin process; automation is a JSON protocol exposed over
   stdio, TCP, localhost HTTP and MCP.** (READ `docs/plugin-host-model.md`,
   `plugins/opencad-python/Cargo.toml`, `src/rest.rs`, `docs/automation/README.md`.) The design
   rule worth copying: "The host owns the drawing" — every script request is validated, made one
   undo step, and refused atomically (READ `docs/plugin-host-model.md`).
10. **Maturity: very fast-moving, feature-broad, structurally heavy.** Weekly releases versioned
    `vYEAR.WEEK` (READ `docs/releases.md`); 2,399 `#[test]` functions in `src/`, 128 in `tests/`,
    126 in `crates/`, 43 in `plugins/` (READ, `grep -c`); CI runs `cargo test --workspace` on
    Ubuntu, Windows and macOS plus `fmt` and `clippy` (READ `.github/workflows/ci.yml`). Against
    Seamwright's own gates it would fail: 131 `#[allow(dead_code|clippy…)]` suppressions in `src/`,
    files up to 15,290 lines (`scene/mod.rs`), 12,332 (`app/update/mod.rs`) and 14,202
    (`app/plugin_host.rs`), and inline `#[cfg(test)]` modules (e.g. `snap.rs` line 4020) (READ).
    Ported code must be split and cleaned, not copied.

---

## 2. Workspace and Crate Architecture

### 2.1 Catalogue

| Unit | Kind | Size (`.rs` lines) | Role | Evidence |
|---|---|---|---|---|
| `OpenCADStudio` (root, `src/`) | bin + lib | 583,099 / 706 files | Entire application: UI, scene, commands, I/O glue, automation | READ |
| `crates/ocs_plugin_api` | lib | 16,934 / 27 files | Plugin contract: manifest, ribbon vocabulary, `HostApi`, IPC, runner, shared memory, entity coverage catalog | READ |
| `crates/ocs_save` | lib | 290 | Shared DWG/DXF save serialization + worker wire format | READ (header) |
| `crates/ocs_web_worker` | wasm lib | 219 | Web Worker: DWG/DXF parse, SHA-256, serialize | READ (header) |
| `crates/dwg-thumbnailer` | lib | 290 | Extract DWG embedded preview image; depends only on `image` | READ (header) |
| `crates/dwg-thumbnailer-win` | cdylib | 285 | Windows Explorer `IThumbnailProvider` COM server | READ (header) |
| `plugins/opencad-python` | cdylib (own workspace) | 8,156 incl. a 993-line `.py` | RustPython scripting plugin | READ |
| `opencadcodec` (external) | lib | — | DWG/DXF/ACIS document model + reader/writer | REMOTE |
| `opencadkernel` (external) | lib | — | `geom2d` curves/intersection/offset/tessellation; `brep`; `acis` | REMOTE (README) |
| `opencadkernel-constraints` (external) | lib | — | 2D geometric constraint system + LM/dogleg solvers | READ (imports only) |
| `opencadgraph` (external) | lib | — | Node-graph dataflow over object property ports | REMOTE (description) |

### 2.2 `src/` modules by size (READ, `wc -l`)

| Module | Lines | Contents |
|---|---|---|
| `app/` | 172,276 | iced application state, `update` handlers, commands, history (undo), document, plugin host, docking |
| `scene/` | 139,614 | Render model, GPU pipelines, tessellation, picking (quadtree), text, hatch boundary, parametric constraints, layouts |
| `modules/` | 97,067 | Ribbon tabs and per-command implementations (`draw`, `annotate`, `parametric`, `model`, `insert`, `view`, `manage`, `layout`, `block_editor`) |
| `ui/` | 61,203 | iced widgets: ribbon, dock, command line, properties, style managers |
| `entities/` | 53,072 | Per-entity behaviour traits over `codec` entity types (42 files) |
| `io/` | 26,170 | PDF/SVG/STL/STEP/OBJ export, plot styles, xrefs, web file access, recovery |
| `snap.rs` | 5,650 | Object snap engine |
| `mcp.rs` + `mcp_ops.rs` + `rest.rs` | 8,053 | Automation transports |

### 2.3 Dependency direction

* Root crate → `opencadcodec`, `opencadkernel`, `opencadkernel-constraints`, `opencadgraph`,
  `iced` (pinned git rev), `iced_aw` (author fork), `wgpu` via iced, `cosmic-text`, `printpdf`,
  `lyon_tessellation`, `i18n-embed` (READ `Cargo.toml`).
* `ocs_plugin_api` default features are dependency-free except `serde`; the `host` feature pulls
  `opencadcodec`, `interprocess`, `bincode`, `rkyv`, `memmap2`, `libloading` (READ its
  `Cargo.toml`).
* `opencadkernel` → `opencadcodec` only under its `acis` feature; `geom2d` "compiles alone, and
  pulls in nothing" (REMOTE, kernel README).
* **Kernel/UI/render separation (INFERRED):** clean at the external-crate boundary (codec and
  kernel know nothing of iced or wgpu), absent inside OCS (scene, commands and UI are mutually
  coupled through `crate::` paths in one crate).

---

## 3. CAD and Drafting Capability

### 3.1 Feature catalogue

| Area | What exists | Evidence | Pattern-drafting relevance |
|---|---|---|---|
| Entity set | 48 `EntityType` variants (43 canvas kinds); files for line, arc, circle, ellipse, spline, lwpolyline, polyline, hatch, insert, dimension, leader/multileader, text/mtext, table, viewport, raster image, solids, mesh, … | READ `src/entities/`, `docs/plugin-host-model.md` | Line/arc/spline/polyline/text/insert cover pattern geometry; the rest is CAD overhead |
| Draw commands | `line`, `arc`, `circle`, `ellipse`, `spline`, `polyline`, `point`, `hatch`, `sketch`, `revcloud`, `centerline`, … | READ `src/modules/draw/draw/` | Reference UX for pick-driven drawing |
| Modify commands | `offset`, `trim`, `fillet`, `blend`, `join`, `lengthen`, `mirror`, `rotate`, `scale`, `stretch`, `break`, `array`, `explode`, `splinedit`, `pedit`, `overkill`, … | READ `src/modules/draw/modify/` | `offset` (seam allowance), `trim`, `blend` (curve smoothing), `mirror` (fold symmetry) are core pattern operations |
| Offset | `OFFSET` on line/arc/circle/lwpolyline via `kernel::geom2d::offset_polyline` / `offset_curve` (NURBS result) | READ `src/modules/draw/modify/offset.rs` (1,330 lines) | Seam allowance; corner treatments (mitre, reverse-fold) are *not* present (INFERRED) |
| Object snap | 22 `SnapType` variants incl. endpoint, midpoint, centre, quadrant, intersection, extension, perpendicular, tangent, nearest, apparent intersection, parallel, grid, and 3D B-rep snaps | READ `src/snap.rs` `enum SnapType` (from line 29) | Directly relevant; Seamwright needs a subset |
| Constraints | Geometric (coincident, concentric, equal, fixed, horizontal, perpendicular, tangent, symmetric, smooth, point-on-entity) and dimensional constraints, parameters table, DWG-native constraint import | READ `src/modules/parametric/`, `src/scene/parametric_*.rs`, `dwg_native_constraints.rs` | High: parametric pattern drafting is a constraint problem |
| Layers | Layer manager, group layers, per-viewport layer overrides (`vplayer`) | READ `src/app/layers.rs`, `scene/group_layer.rs`, `modules/layout/vplayer.rs` | Medium: pattern files use layers for piece/grade/annotation |
| Dimensioning | Linear, aligned, angular, arc-length, radius, diameter, ordinate, baseline, continue, jogged; associative dimensions | READ `src/modules/annotate/`, `scene/dimension_assoc*.rs` | Medium: measurement annotation on patterns |
| Hatching | `.pat` parser over `assets/patterns/OpenCADStudio.pat`; GPU solid/pattern/gradient hatch with a WebGL2 texture fallback; boundary detection via `kernel::geom2d::bounded_faces` | READ `src/io/patterns.rs`, `docs/native-vs-web.md`, `scene/boundary.rs` | Low for hatch; **closed-region detection** is relevant for finding piece outlines |
| Blocks | Create/insert/edit blocks, WBLOCK, attributes (ATTDEF), block editor tab, cycle protection | READ `src/modules/insert/`, `modules/block_editor/`, `CHANGELOG.md` | **High for AAMA**: an AAMA DXF stores each pattern piece as a block |
| XDATA / XRecords | Per-entity application data keyed by APPID, round-tripped through DWG/DXF | READ `docs/plugin-architecture.md` "XDATA" | Seamwright-specific attributes could survive DXF export the same way |
| Linetypes | `.lin` parser, complex linetypes, GPU dash evaluation | READ `src/io/linetypes.rs`, `shaders/wire.wgsl` | Seam, fold, grain, stitch lines |
| Plotting / export | PDF (desktop and web), SVG, printer, CTB/STB plot styles, page setup, layouts/viewports, sheet sets | READ `src/io/pdf_export.rs` (3,186), `svg_export.rs` (1,007), `plot_style.rs`, `print_to_printer.rs` | **High**: tiled 1:1 home printing and plotter output of patterns |
| Other formats | OBJ import, LandXML points, STL/STEP AP203 export, FBX, CSV data extraction, PDF/DWF/DGN underlays | READ `README.md`, `src/io/` | Low |

### 3.2 DXF/DWG reader provenance

* OCS does not contain a DXF/DWG parser; it uses `opencadcodec`, a pure-Rust crate described as
  handling "ASCII and binary DXF plus native binary DWG without requiring an installed CAD
  application", DXF R12 through R2018+, DWG R13 through R2018+ (REMOTE, codec README). It is a
  fork of `acadrust` (REMOTE) and is published on crates.io as `opencadcodec` 0.6.0 per its
  README (REMOTE; not checked on crates.io).
* OCS actively finds and tracks codec round-trip defects with executable "canaries" that assert
  today's wrong result: `OpenCADStudio:docs/cadcodec-reader-gaps.md` lists open gaps (ATTDEF
  `lock_position` not written to DXF, LEADER true-colour override, `TextStyle::true_type_font`)
  (READ). **ATTDEF/attribute fidelity matters for AAMA**, which carries piece metadata in text
  entities (INFERRED from general knowledge of the format; not verified against the ASTM D6673
  text in this study).

### 3.3 Relevance to AAMA/ASTM pattern exchange (INFERRED throughout)

* What OCS/codec gives: a document model with blocks, inserts, layers, text and polylines, and an
  R12 writer. That is the container layer an AAMA reader/writer sits on.
* What is missing: the AAMA/ASTM layer semantics (layer numbers for boundary, internal lines,
  grain line, notches, drill holes, grade reference/alternate grade lines, mirror line,
  annotation), the piece-per-block convention, grade-rule tables (RUL files), notch types, and
  validation. None of it exists in OCS (READ: zero grep hits).
* Recommendation: depend on or port `opencadcodec` for the DXF container, and write Seamwright's own
  `aama` module that maps Seamwright pieces to and from that container. Do not take OCS's document
  model as Seamwright's own; it is AutoCAD's object model (tables, dictionaries, handles, layouts).

---

## 4. Rendering and UI Stack

| Aspect | Finding | Evidence |
|---|---|---|
| UI toolkit | `iced` pinned to a git revision, plus an author fork of `iced_aw`; Elm-style message/update; the drawing view is an iced `shader::Program` | READ `Cargo.toml`; `grep` finds 7 `shader::Program` uses |
| GPU | `wgpu` through iced; Vulkan/DX12/Metal native, WebGL2 on web | READ `docs/native-vs-web.md` |
| Backend selection | Probes each backend in a short-lived `--gpu-probe` child process (device, mapped upload, pipeline creation, offscreen render), keeps a crash sentinel, falls back to a software adapter, and switches to a "packed compatibility renderer" on GPUs without storage buffers | READ `src/gpu_backend.rs` header (1,624 lines) |
| Primitives | 25 WGSL shaders: instanced wire quads with GPU linetypes, analytic circle/ellipse, hatch (storage-buffer and texture variants), SDF text, images, meshes, viewcube | READ `src/shaders/`, `wire.wgsl`, `circle.wgsl` |
| Text | Embedded LFF and SHX stroke fonts, system TrueType via `fontdb`/`ttf-parser`, shaping and bidi via `cosmic-text`, SDF atlas | READ `src/scene/text/`, `docs/native-vs-web.md` |
| Picking | Quadtree over `f64` WCS AABBs, independent of the render offset | READ `src/scene/pick/quadtree.rs` header |
| Precision | Drawings at survey coordinates: kernel lifts inputs into a translation-only local frame; render uses a `world_offset` | REMOTE (kernel README "Local frames"); READ (quadtree header) |
| Web build | `trunk build` of `web-app.html` (viewport meta present), post-build hook builds the worker, COOP/COEP headers for threads, PWA manifest and service worker in `web/` | READ `Trunk.toml`, `web-app.html`, `web/sw.js`, `web/app.webmanifest` |
| Web limits | Single window, no native plugins, main thread + one worker unless cross-origin isolated | READ `docs/native-vs-web.md` |
| Touch / mobile | Gesture recogniser (pan, pinch, orbit, taps); adaptive ribbon collapse; no phone layout found | READ `src/input/touch.rs`, `ui/ribbon/collapse.rs`; INFERRED for absence |
| i18n | Fluent via `i18n-embed`; 22 locales; `en-US` catalogue 6,503 lines; `t!` macro | READ `i18n.toml`, `locales/` |
| Theming | iced `Theme` styling functions; `COLORSCHEME` command with named themes (e.g. DARK, LIGHT, DRACULA) and `prefers-color-scheme` on web | READ `src/app/commands/view.rs` lines 528-570, `Cargo.toml` web-sys feature comment |

Assessment (INFERRED): the GPU techniques are portable regardless of UI toolkit because they are
plain `wgpu` pipelines and WGSL. The iced coupling makes the surrounding code (pipeline setup,
`Primitive` preparation, message routing) non-portable unless Seamwright also chooses iced.

---

## 5. Plugin and Extension System

### 5.1 Mechanism (READ `OpenCADStudio:docs/plugin-architecture.md` unless noted)

* **Layers.** A: host. B: plugin `cdylib` in its own repo, depends only on `ocs_plugin_api`.
  C: optional `std`-only domain engine crate usable from WASM/CLI. Hard rules: the host imports no
  plugin code; engine crates import neither iced nor the codec.
* **Entry point.** `export_plugin!` emits `ocs_plugin_api_version() -> u32` (checked first) and
  `ocs_plugin_register() -> *mut Box<dyn BuiltinPlugin>`. `BuiltinPlugin` has `manifest`,
  `ribbon`, `dispatch(host, cmd)` and `on_load`.
* **Process model.** For each plugin the host spawns itself with `--ocs-plugin-runner <socket>
  <cdylib>`; the runner loads the library and talks to the host over an `interprocess` local
  socket, length-framed, 64 MiB cap; spawn and per-call timeouts kill a stuck runner. Panics are
  caught in the runner. Shared memory snapshots (`crates/ocs_plugin_api/src/shm.rs`, 752 lines,
  READ) let readers avoid full-document IPC copies.
* **ABI.** A `Box<dyn Trait>` crosses the `dlopen` boundary, so API v4+ requires identical
  `rustc_version` and `opencadcodec` git source in `plugin.toml`; a `#[repr(C)]` vtable is listed
  as future hardening.
* **Surface.** `HostApi`: cached `CadDocument` copy, `add_entity`, XDATA read/write, command-line
  output, undo/dirty, selection notifications, interactive point/object-pick commands, file
  dialogs. API v7/v8 (READ `docs/plugin-host-model.md`) add validated entity transactions,
  selection set/get, kernel solid operations, table operations, XRecords, `run_command` and two
  system variables. Every write is validated per entity kind from a generated coverage catalog
  (`crates/ocs_plugin_api/src/entity_coverage.rs`, 3,855 lines, READ) and becomes one undo step.
* **Distribution.** A curated `plugins/registry.json` (6 entries, READ) fetched from GitHub at
  runtime; the Plugin Manager downloads per-platform release assets. "Installing a plugin runs its
  native code; users install at their own risk" (READ `plugins/README.md`). No signature
  verification (non-goal).
* **Languages.** Rust natively; Python via the RustPython plugin (`rustpython-vm` 0.5, READ
  `plugins/opencad-python/Cargo.toml`); anything that speaks the JSON automation protocol
  externally (MCP, stdio, TCP, HTTP).

### 5.2 Assessment against Seamwright's modding goal (INFERRED)

| Property | OCS | Implication for Seamwright |
|---|---|---|
| Mods run on the web client | No | Seamwright needs browser and mobile mods, so native `cdylib` plugins are the wrong primitive |
| Sandboxed | No (process isolation only) | Mod distribution through a registry needs a real sandbox (e.g. WASM component runtime) |
| Stable ABI | No (exact rustc match) | Every Seamwright release would orphan every mod |
| Mods can add data types | No; only XDATA on fixed entity kinds | Seamwright "modding as first class" implies extensible piece/feature/tool types |
| Mods can add renderers, importers, exporters | No | Same |
| Host-validated, atomic, undoable mutations | Yes | **Copy this rule** |
| Engine crates independent of host | Yes (layer C) | **Copy this rule** |
| Generated per-type coverage ledger and per-kind round-trip audit | Yes | Good practice for an API surface over many entity kinds |

Maturity: deep on the host-validation side (API v8, per-kind audit, coverage ledger, timeouts,
crash isolation), shallow on extensibility of the model itself, and absent on the web (READ and
INFERRED as above). The ecosystem is small: 6 registry entries, two from one author (READ).

---

## 6. Application Architecture

| Area | Finding | Evidence |
|---|---|---|
| Commands | `CadCommand` trait (`prompt`, `options`, `on_live_input`, point/text/pick handlers); returns `CmdResult` tokens (`NeedPoint`, `Preview(WireModel)`, `CommitEntity`, `CommitEntities`, `CommitAndExit`, `CommitDimension`, …). One active command per tab; the same command is drivable from the viewport, the command line and the automation API | READ `src/command.rs` lines 1516-1580, 2540-2580; `docs/plugin-architecture.md` "Interactive commands" |
| Command registry | Core modules registered statically in `modules/registry.rs::all_modules()`; ribbon definitions double as the command/label/icon index | READ `src/modules/registry.rs` |
| Undo/redo | Per-tab history of snapshots and deltas (entity, table, layer, text-style, structure deltas); limits 256 entries / 512 MiB (env-overridable); old entries dropped on a background thread | READ `src/app/history.rs` lines 1-110 |
| Document model | `opencadcodec::CadDocument` (AutoCAD object model: tables, blocks, handles, layouts, dictionaries) | READ (imports throughout) |
| Node graph | Dataflow graph over entity property ports, evaluated by `opencadgraph` | READ `src/app/node_graph.rs` header |
| Scripting | `.scr` command scripts (`--script`), RustPython plugin, JSON automation | READ `src/cli.rs`, `docs/plugin-host-model.md` |
| Automation | One `automation_op` dispatcher behind `--serve` (stdio/TCP), `--http` (loopback, bearer token), `--mcp` (stdio MCP server with 4 tools) | READ `src/rest.rs` header, `docs/automation/README.md` |
| Packaging | MSI (WiX), portable exe, AppImage, Flatpak via FlatPark, Snap (`core22`, strict), Homebrew, signed macOS `.app` (Apple Silicon only), freedesktop metainfo | READ `packaging/`, `snap/snapcraft.yaml`, `README.md`, `.github/workflows/release.yml` |
| CI | Test matrix ubuntu-22.04/windows-latest/macos-14; fmt + clippy; wasm32 check; Pages deploy of web build; MCP conformance; Python host check on Linux/Windows; weekly release | READ `.github/workflows/*.yml` |
| Benches | `benches/performance_benchmarks.rs`, `benches/command_benchmarks.rs` (custom harness) | READ `Cargo.toml`, `benches/` |
| Tests | 2,399 unit tests in `src/`, 128 integration tests in 26 files under `tests/` (round-trips, plot/PDF checks, shader limits, constraint solve, zoom extents), 4 fixture entries | READ `grep -c "#\[test\]"`, `ls tests` |
| Docs | Design notes for plugins, tessellation, viewport dimensions, trackpad, SpaceMouse, native vs web; per-release changelogs | READ `docs/`, `changelogs/` |

---

## 7. Portability Verdicts

| Unit | Verdict | Reason | Maturity / tests |
|---|---|---|---|
| `opencadcodec` (external, MPL-2.0) | **PORT or DEPEND** (for DXF I/O only) | Pure Rust, wasm-capable (OCS web build uses it), claims R12 R/W; MPL-2.0 is the lightest licence here. Use it as the DXF container under a Seamwright-owned AAMA layer; do not adopt `CadDocument` as Seamwright's model | Wide format coverage; OCS documents open round-trip gaps (`docs/cadcodec-reader-gaps.md`). Own tests not inspected |
| `opencadkernel` `geom2d` + `offset` (external, MPL-2.0) | **EVALUATE then PORT/DEPEND** | Curve intersection, containment, bounded faces, signed area, triangulation, offset — exactly the 2D operations pattern drafting needs; dependency-free default feature | Self-described "Early … most of the operations are not written yet" (REMOTE, README). Verify coverage before relying on it |
| `opencadkernel-constraints` (external, MPL-2.0) | **EVALUATE then PORT/DEPEND** | 2D constraint system with LM/dogleg and redundancy diagnosis; directly applicable to parametric patterns | Used by OCS for its `GEOMCONSTRAINT` feature; `tests/parametric_constraints_solve.rs` exists (READ). Source not inspected |
| `opencadkernel` `brep`/`acis` | SKIP | Solid modelling is outside pattern drafting | — |
| `opencadgraph` | SKIP (for now) | A node graph could later drive parametric pattern rules, but it is a 45 KB early repo (REMOTE size) | — |
| `src/shaders/wire.wgsl`, `circle.wgsl`, `ellipse.wgsl` + `scene/pipeline/wire_gpu.rs` | **PORT (adapt)** | Instanced screen-space lines with GPU linetypes and analytic arcs suit pattern outlines at any zoom; WGSL is toolkit-neutral | Pipeline code is iced-bound and large (`scene/pipeline/mod.rs` 6,276 lines); take the shaders and the technique |
| `src/gpu_backend.rs` | **REIMPLEMENT** (idea) | Child-process backend probing plus crash sentinel is a good robustness pattern for desktop; tied to iced boot and CLI flags | Desktop only |
| `src/snap.rs` | **REIMPLEMENT** | Right concepts (snap kinds, override keywords, priority), but 5,650 lines bound to `codec` types and the scene; Seamwright needs a smaller set over its own model | Inline test module |
| `src/scene/pick/quadtree.rs` | PORT (small) | Simple `f64` quadtree keyed by handle; independent of render offset | — |
| `src/modules/draw/modify/offset.rs`, `trim.rs`, `fillet.rs`, `blend.rs` | REIMPLEMENT | Algorithms live mostly in the kernel; the command files are UX glue over `codec` entities (`trim.rs` alone is 5,869 lines) | — |
| `src/scene/parametric_*.rs` | REIMPLEMENT | Shows how to map entities to a constraint system; Seamwright's piece model differs | 16,672 lines across five files (READ) |
| `src/command.rs` `CadCommand`/`CmdResult` | REIMPLEMENT (design) | The "one command, three drivers (pointer, command line, automation)" pattern is worth copying; the concrete enum is AutoCAD-specific | — |
| `src/app/history.rs` | REIMPLEMENT (design) | Snapshot+delta undo with memory caps; bound to `CadDocument` | — |
| `src/io/pdf_export.rs`, `svg_export.rs`, `plot_style.rs` | REIMPLEMENT (reference) | Seamwright needs 1:1 tiled printing and plotter output; OCS shows `printpdf` + `allsorts` subsetting working on native and wasm | Tests `pdf_export_*_check.rs` (READ) |
| `src/io/patterns.rs`, `linetypes.rs` | PORT (small) if `.pat`/`.lin` are wanted | Small parsers | Asset provenance (QCAD/H7CAD) must be resolved first |
| `crates/ocs_plugin_api` | SKIP (code); REIMPLEMENT (rules) | Native-only, no sandbox, exact-rustc ABI, GPL-3.0-only; but its rules (validated atomic writes, generated coverage ledger, timeouts) are good | API v8, extensive validation |
| `plugins/opencad-python` | SKIP | RustPython in a native plugin process; not a fit for a web/mobile mod system | — |
| Automation (`mcp.rs`, `rest.rs`, `--serve`) | REIMPLEMENT (later) | One dispatcher behind many transports is the right shape; Seamwright's server binary is the natural host | — |
| `crates/ocs_save`, `ocs_web_worker` | REIMPLEMENT (pattern) | Single shared serializer used inline and in a Web Worker | Small |
| `crates/dwg-thumbnailer*` | SKIP | DWG-specific | MIT/Apache |
| `src/input/touch.rs` | REIMPLEMENT | Small, clear gesture mapping; iced-typed | — |
| UI (`ui/`, `app/`), ribbon, docking | SKIP | Desktop CAD ribbon on iced; Seamwright's client must be mobile-first | — |
| i18n (Fluent via `i18n-embed`) | REIMPLEMENT (choice) | Fluent catalogues per locale work on native and wasm; worth adopting as a technique | 22 locales |

---

## 8. Recommendations for Seamwright's First Milestones

1. **Decide the licence posture first** (see Questions). If GPL-3.0-only contamination is
   unwanted, take code only from the MPL-2.0 external crates and treat OCS itself as a design
   reference, not a code source.
2. **Evaluate `opencadkernel::geom2d` and `opencadkernel-constraints` as Seamwright's 2D math
   foundation** before writing curve intersection, offset, region detection and a constraint
   solver from scratch. Concretely: clone both at rev `a496394`, check SPDX headers, run their
   tests, and measure coverage of the operations a pattern needs (line/arc/cubic Bézier/spline
   offset with corner handling, curve–curve intersection, length along curve, split at length,
   closed-region detection). The README's own "most of the operations are not written yet"
   (REMOTE) makes this a measured decision, not an assumption.
3. **Keep Seamwright's own pattern model; use `opencadcodec` only behind an AAMA/ASTM adapter.**
   Build the first exchange milestone as: Seamwright pieces → AAMA layer map + piece blocks → codec
   R12 writer, plus the reverse; verify by round-tripping and by opening the output in at least
   one independent DXF reader. Track codec round-trip gaps with executable canaries the way OCS
   does (`docs/cadcodec-reader-gaps.md`).
4. **Port the line/arc rendering technique for the pattern canvas:** instanced screen-space
   segment quads, GPU dash patterns from cumulative arc length, analytic circles/arcs with
   `fwidth` anti-aliasing, and a `world_offset` for precision. Verify on the WebGL2 path early,
   since OCS needed a texture fallback where vertex-stage storage buffers are missing.
5. **Adopt the "host owns the document" mod rule from day one:** every mod/script mutation is a
   typed, host-validated, atomic, single-undo-step transaction, and derived state is always
   recomputed by the host. Pair it with a sandbox that runs in the browser (OCS's native-process
   model does not, READ `docs/native-vs-web.md`).
6. **Adopt "one command, many drivers":** each drafting tool is a state machine driven
   identically by pointer/touch input, a typed command line, and the server's automation API.
   This also makes tools testable headlessly.
7. **Mirror OCS's CI breadth, which already matches Seamwright's directive:** a three-OS test matrix
   plus a `wasm32-unknown-unknown` check on every change, and a deployed web build.
8. **Do not inherit OCS's structure:** a single 583k-line crate with 10k–15k-line files and 131
   lint suppressions would fail Seamwright's file-size and suppression gates. Split kernel, document,
   renderer, client UI and server into crates from the start.

---

## 9. Questions for the User

1. OCS is GPL-3.0-only (crate metadata) and silent on "or later" at the root. Porting any OCS file
   would make that part of Seamwright GPL-3.0-only. Accept that, or restrict code reuse to the
   MPL-2.0 external crates (`opencadcodec`, `opencadkernel`, `opencadkernel-constraints`)?
2. Should Seamwright *depend on* the external crates (git or crates.io) or vendor/port them into
   `src/`? Depending keeps upstream fixes; vendoring gives control and satisfies "all source in
   `src/`".
3. Should a follow-up study clone and read `opencadkernel` and `opencadkernel-constraints` source
   (licence headers, test coverage, operation completeness)? This study only saw their README and
   OCS's call sites.
4. Is iced a candidate UI toolkit for Seamwright's native client? If not, OCS's rendering code is
   reusable only at the WGSL/technique level.
5. Which AAMA/ASTM target is wanted first (ASTM D6673 DXF only, or also RUL grade-rule files),
   and is DWG exchange in scope at all?
