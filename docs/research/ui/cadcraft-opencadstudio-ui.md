# CADCraft and Open CAD Studio as UI References for Seamwright

Research input for Seamwright UI planning. It covers the user interface of two working Rust CAD
applications: how they are built, what Seamwright can port from them, and which UI stack Seamwright
should use, given that the same UI must run natively and in desktop and mobile browsers.

Kernel, file-format and architecture questions are covered in other studies. This document
covers the UI only.

## 0. Conventions, Scope and Licence

* **Reference trees.**
  * `cadcraft:<path>` means `<clones>/cadcraft/<path>`, commit `e707ab4` (2026-10-13).
  * `ocs:<path>` means `<clones>/OpenCADStudio/<path>`, commit `07fd162` (2026-10-14).
  * `eframe-0.34.2:<path>` is the eframe source vendored with the local `egui-rust` skill.
    CADCraft pins egui/eframe **0.36**, so claims read from 0.34.2 are marked as such.
* **Evidence labels.** Every claim carries one of:
  * **READ**: taken from the cited file (function, item or line range named).
  * **INFERRED**: my reasoning from what was read. Alternatives are not excluded, so treat it as
    a hypothesis to verify before building on it.
  * **MEASURED**: a count produced by a command over the clone (`wc -l`, `grep -c`), with what
    was counted.
* **Not done.** Neither application was built or run for this study. No claim below about
  runtime behaviour (frame time, mobile usability, crashes) was observed. All such claims are
  INFERRED from code.
* **Licence.**
  * CADCraft is `MIT OR Apache-2.0` (READ `cadcraft:Cargo.toml` `[workspace.package]`,
    `cadcraft:NOTICE`). Porting it into GPL-3.0-or-later Seamwright is permitted. Keep the
    copyright line ("ArtCraft Team and the CADCraft contributors", READ `cadcraft:NOTICE`) on
    ported files and record the source path. The brand assets in `cadcraft:docs/brand/` are
    trademarks and are **not** open source (READ `cadcraft:NOTICE`). Never copy them.
  * Open CAD Studio's root crate ships the GPLv3 text with no "or later" statement, and
    `ocs:Cargo.toml` has no `license` field (READ). Its plugin contract crate states
    `license = "GPL-3.0-only"` (READ `ocs:crates/ocs_plugin_api/Cargo.toml`). INFERRED: code
    ported from Open CAD Studio can go into Seamwright, but those files stay GPL-3.0-only. That pins
    the combined work to GPL v3 and removes its "or later" option. See Question 3 in §9.
  * Some of Open CAD Studio's stroke fonts have a header that says `License: unknown` or
    `... + unknown` (READ `ocs:assets/fonts/*.lff` headers; MEASURED: 3 of 27 files). Its 206 UI
    SVG icons (MEASURED: `ls ocs:assets/icons | wc -l`) have no per-file provenance (READ
    `ocs:assets/icons/area.svg` header: Inkscape metadata only). **Do not copy OCS assets.**
  * CADCraft draws its icons in code. `cadcraft:ATTRIBUTION.md` declares them original (READ),
    and `cargo xtask assets` enforces that (READ, same file).
* **Proprietary names.** Both UIs imitate a commercial CAD package, and their comments name it.
  Seamwright forbids naming proprietary software in source. Before any file is ported, its comments
  need rewriting to describe behaviour rather than the product it copies. INFERRED: this applies
  to most CADCraft UI files read here (for example the `cadcraft:crates/ui-egui/src/context_menu.rs`
  header).

## 1. Headline Findings

1. **The two apps use different UI frameworks.** CADCraft uses egui/eframe 0.36 and draws the
   drawing through an `egui_wgpu` paint callback (READ `cadcraft:Cargo.toml`,
   `cadcraft:crates/ui-egui/src/gpu.rs` header). Open CAD Studio uses iced pinned to a git
   revision, plus a fork of `iced_aw` that follows a **branch** (`agent/fix-iced-fonts`). It
   draws the scene with an iced `shader` widget (READ `ocs:Cargo.toml`,
   `ocs:src/scene/view/viewport_pane.rs:74`).
2. **Both run their Rust UI in the browser, but neither UI works on phones as built.**
   CADCraft's default dock needs at least 220 + 300 + 220 = 740 px of width (READ panel
   minimums in `cadcraft:crates/ui-egui/src/docking.rs` `panel_limits`), and the UI is built
   around its command line. OCS has adaptive chrome: a ribbon that degrades, bars that wrap and
   docks that auto-collapse (READ `ocs:src/ui/ribbon/collapse.rs`, `ocs:src/ui/wrap_bar.rs`,
   `ocs:src/ui/dock.rs`). It has no phone layout either. INFERRED: a layout designed for phones
   first would be new work on either base.
3. **Neither works with screen readers in the browser.** Both draw the whole UI into one canvas.
   eframe's web runner drops AccessKit updates ("not currently implemented", READ
   `eframe-0.34.2:src/web/app_runner.rs:377`). OCS has no AccessKit dependency at all (MEASURED:
   `grep -c accesskit ocs:Cargo.lock` = 0). On native builds, CADCraft turns on eframe's
   `accesskit` feature and labels its custom icon buttons (READ
   `cadcraft:apps/cadcraft/Cargo.toml`, `cadcraft:crates/ui-egui/src/icons.rs:936`).
4. **CADCraft has the stronger UI architecture.** One command registry feeds the menus,
   toolbar, command line, scripts, the JSON control channel and MCP. Each entry is a
   `CommandSpec` with an id, label, menu path, shortcut, aliases, an enabled check, a JSON runner
   and an optional interactive prompt machine (READ `cadcraft:crates/engine/src/cmd/mod.rs:61-75`,
   `cadcraft:docs/architecture.md` "Commands"). The UI crate owns no drawing data (READ
   `cadcraft:crates/ui-egui/src/lib.rs` module doc). `cargo xtask layers` stops anything below
   the UI layer from depending on egui or wgpu (READ `cadcraft:docs/architecture.md`).
5. **OCS shows the better pattern for mods.** Plugins add to the UI by sending **plain data**:
   a ribbon tab made of `RibbonGroup`, `RibbonItem` and `ToolDef` values with `ModuleEvent`
   actions. None of it depends on a UI framework, and plugins run in a separate process (READ
   `ocs:crates/ocs_plugin_api/src/ribbon.rs`, `ocs:docs/plugin-architecture.md`). Plugins cannot
   add panels, dialogs or viewport overlays. The vocabulary has no such item, and `PanelId` is a
   fixed enum (READ `ocs:src/ui/dock.rs:105`). CADCraft has no plugin UI. `Panel` is a fixed
   enum and the command registry is `&'static` (READ `cadcraft:crates/ui-egui/src/docking.rs`,
   `cmd/mod.rs:167`). The only extension points are AutoLISP `c:` commands and the control
   channel or MCP.
6. **OCS's code cannot be ported as it stands.** Two files exceed Seamwright's 10,000-line hard
   limit (MEASURED: `ocs:src/app/plugin_host.rs` 14,202 lines, `ocs:src/app/update/mod.rs`
   12,332). The app state struct has about 550 fields that mix document tabs with UI flags
   (MEASURED: `ocs:src/app/mod.rs` lines 465-1665). The `Message` enum runs to about 2,100 lines
   (MEASURED: lines 2344-4460). CADCraft's largest UI file has 2,657 lines (MEASURED:
   `canvas.rs`).
7. **CADCraft's GPU canvas is the most reusable UI component.** In about 980 lines it:
   * turns a display list into chunked vertex buffers;
   * stores positions as f32 relative to a per-build origin, so large coordinates keep their
     precision;
   * draws wide lines as instanced quads;
   * clips viewports with the stencil buffer;
   * limits its shader to vertex buffers plus one uniform, so it runs on WebGPU **and** WebGL2;
   * falls back to the CPU when there is no GPU.

   (READ `cadcraft:crates/ui-egui/src/gpu.rs` header, `install` and the `CallbackTrait` impl.)
8. **OCS has the better touch and theming work.** Its touch module handles two-finger pan and
   pinch, three-finger orbit, and a two-finger tap for the context menu. It is 242 lines and
   mostly independent of iced (READ `ocs:src/input/touch.rs`). It ships 22 themes and a WCAG
   contrast test suite that covers every UI area (READ `ocs:src/ui/theme_accessibility_tests.rs`
   header).
   INFERRED defect: `touch.rs` calls `std::time::Instant::now()` (READ lines 9, 101, 155), which
   panics on `wasm32-unknown-unknown`. The rest of the app uses `iced::time::Instant` on purpose
   (READ `ocs:src/app/mod.rs:367`; comment at `ocs:src/app/update/file.rs:1082`), and the web
   build subscribes to touch events too (READ `ocs:src/app/view/mod.rs:2725`). Not run; check
   this before reusing the module.
9. **Both store UI state durably and can be driven by automation.** CADCraft's `UiState` is
   serde, validated on restore, capped in size on disk, and settable over JSON with `ui.set`
   (READ `cadcraft:crates/ui-egui/src/lib.rs` `UiState`, `cadcraft:apps/cadcraft/src/workspace.rs`
   `snapshot`). Its control channel can list the visible controls, click, type and take
   screenshots (READ `cadcraft:crates/ui-egui/src/control.rs` header), so an agent can test the
   UI. OCS has a matching automation, MCP and REST surface (READ `ocs:docs/plugin-architecture.md`
   roadmap).
10. **CADCraft tests its UI interactions; OCS barely does.** CADCraft has 35 integration test
    files under `crates/ui-egui/tests`. 17 of them use `egui_kittest::Harness` to simulate
    pointer drags, and there are 157 unit tests in `src` (MEASURED). OCS has 194 `#[test]`
    functions under `src/ui` and 842 under `src/app`, but `iced_test` appears in only 2 files
    (MEASURED). INFERRED: OCS tests mostly check state and model functions, not rendered
    interaction.

## 2. Framework, Rendering and Platform Reach

| Aspect | CADCraft | Open CAD Studio |
|---|---|---|
| Framework | egui/eframe 0.36, `egui-wgpu` 0.36 (READ `cadcraft:Cargo.toml`) | iced at git rev `23604ff`, a branch-tracked fork of `iced_aw`, `iced_test` (READ `ocs:Cargo.toml`) |
| Paradigm | Immediate mode: `CadApp::logic` and `CadApp::ui` run every frame (READ `cadcraft:crates/ui-egui/src/lib.rs`) | Elm architecture: `boot`, `update`, `view`, `subscription` (READ `ocs:src/app/mod.rs:5424-5440`) |
| Crate split | UI lives in `cadcraft-ui-egui`, described as a "swappable front end" over `Session` (READ crate description) | UI and app share one crate of 583k lines (MEASURED over all `ocs:src/**/*.rs`) |
| Native windows | One window. Dialogs are `egui::Window` (MEASURED: 30 uses, 0 `show_viewport`) | Uses `iced::daemon`, but every dialog is now a modal drawn in the main canvas, so the app is "effectively single-window" (READ `ocs:docs/native-vs-web.md`, `ocs:src/ui/modal.rs`) |
| Viewport embedding | A paint callback (`egui_wgpu::CallbackTrait`) inside the dock's Canvas panel. Snap markers, grips, rubber bands and infinite lines are drawn as egui shapes on top (READ `gpu.rs`, `canvas.rs` header) | A `shader::Program` widget for the scene, with `canvas::Program` overlays for the grid, selection and dynamic input (READ `ocs:src/scene/view/viewport_pane.rs`, `ocs:src/ui/overlay.rs`) |
| Multiple viewports | Paper-space viewports clipped with the stencil buffer (READ `gpu.rs` `Stencil`) | One shader with one scissor pass per model tile, using custom tiling (READ `ocs:docs/pane-grid-migration.md`) |
| Web build | `apps/cadcraft-web` built with Trunk and eframe's `WebRunner`. WebGPU, falling back to WebGL2. `?webgl` and `?cpu` URL flags (READ `cadcraft:apps/cadcraft-web/src/main.rs`) | Built with Trunk on `iced::application`. The backend is pinned to OpenGL/WebGL2 (READ `ocs:src/app/mod.rs:5486-5497`) |
| Web gaps | No stencil, so clipped viewports fall back. No autosave, no DWG. Saving downloads a file (READ `main.rs`, `autosave.rs` header) | No plugins. One main thread plus one Web Worker. Fonts are fetched Noto subsets (READ `ocs:docs/native-vs-web.md`) |
| Web embedding | `?host=parent` lets a host page frame the app in an iframe (READ `cadcraft-web/src/main.rs`) | `?file=` deep link (READ `ocs:Cargo.toml` web-sys comment) |

## 3. Layout and Docking

| Element | CADCraft | Open CAD Studio |
|---|---|---|
| Overall layout | Title bar and toolbar, optional in-window menu bar, file tabs, Tool Sets docked left, canvas, a Layers/Properties stack on the right, status bar (READ `lib.rs` `draw`, `docking.rs` `Workspace::default`) | Optional menu bar, a ribbon with quick-access and undo/redo, document tabs, docked palettes, command line, and a status bar with layout tabs (READ `ocs:src/ui/menu_bar.rs`, `wrap_bar.rs` header, `statusbar/mod.rs`) |
| Docking engine | External `craft-ui` crate (`storytold/craft-libs`, git rev `5c874d5`). It provides a tree of splits, tabs and stacks, floating groups, permissions, size limits and serde `Action`s (READ `docking.rs` imports; `cadcraft:Cargo.lock:931`). **Its source is not in the clone**, so its internals were not read | Its own `ui/dock.rs` (1,599 lines). Panels dock on the left or right edge. An icon strip shows one group at a time. Pallets stack with splitters between them and can float, dock, pin or auto-collapse (READ `DockMsg`) |
| Layout model | `Workspace { layout: Layout<Panel>, hidden: Vec<(Panel, Location)> }`. Closed panels remember where they were. Validation stops the canvas from floating, being tabbed or collapsing (READ `docking.rs` `validate`, `set_visible`) | The app stores the layout and owns the drag state while a drag is in progress (READ `dock.rs` header) |
| Panels | 6: Canvas, Tool Sets, QuickCalc, Layers, Properties, External References (READ `Panel`) | 10: Properties, Graphic Attributes, Block Palette, External References, Browser, Node Graph, Point Cloud, Count, Sheet Set, Layers (READ `PanelId::ALL`) |
| Menus | Built from the registry: the `menu` path of each `CommandSpec`, plus `UI_COMMANDS` (READ `menus.rs` `tree`). macOS gets a native menu from the same tree through `muda` (READ `cadcraft:apps/cadcraft/src/native_menu.rs`) | A table of (label, command) entries for each menu. "Every entry runs a command" (READ `ocs:src/ui/menu_bar.rs` header) |
| Toolbar / ribbon | Fixed toolbar groups, fitted by `craft_ui::layout::fit_toolbar`. When the window is too narrow, the toolbar scrolls sideways (READ `chrome.rs:92-120`) | One ribbon tab per `CadModule`. When space runs out, panels shrink to icon columns and then collapse to title buttons, starting from the right (READ `ribbon/collapse.rs` header) |
| Command line | Floating. Typing anywhere goes to it. It has history, clickable prompt keywords, and AutoComplete that includes aliases (READ `cmdline.rs` header, `suggestions`) | A bottom panel with history and recent input (READ `command_line.rs` header) |
| Command palette | None found (searched both trees) | None found (MEASURED: no "command palette" match in OCS `src`) |
| Status bar | Layout tabs and drafting toggles (READ `lib.rs` module doc) | Model and layout tabs, OSNAP toggles, status pills that wrap (READ `statusbar/mod.rs`, `wrap_bar.rs`) |
| Persistence | Native: workspace JSON in the platform config directory, capped at 64 KiB and validated (READ `cadcraft:apps/cadcraft/src/workspace.rs`). Web: only theme, language, save format and recent files are kept, not the dock layout (READ `cadcraft-web/src/main.rs` `save`, `lib.rs` `prefs_json`) | Native: `settings.json`. Web: simple key-value stores in browser storage (READ `ocs:src/app/config.rs` header) |
| Reset | `ui.dock.reset`, "Reset Panel Layout" (READ `menus.rs` `UI_COMMANDS`) | Reset a group's width, or reset its splitters (READ `DockMsg::WidthReset`, `SplitReset`) |

## 4. Interaction Model

| Area | CADCraft | Open CAD Studio |
|---|---|---|
| Tool/command system | 295 engine commands (128 interactive) plus about 30 UI commands in one registry (READ `cadcraft:docs/architecture.md`). Menus, the toolbar, typed input and JSON calls all go through `CadApp::run` or `start` (READ `lib.rs`) | Commands registered with `inventory::submit!` (READ `ocs:src/command.rs:962`). The ribbon definitions supply the labels and icons that shortcuts, context menus and suggestions use (READ `ocs:src/modules/registry.rs` `ribbon_commands`) |
| Modal tool flow | Prompt machines in the engine. "JSON calls never open dialogs" (READ `architecture.md`, `menus.rs` tests) | `InteractiveCommand` with `on_point` and prompt steps. Plugins can use it over IPC (READ `ocs:docs/plugin-architecture.md` "Interactive commands") |
| Dynamic input | Value boxes beside the cursor that only display the command-line text. That text stays the single source of truth (READ `dyninput.rs` header) | `DynInputCanvas` overlay (READ `ocs:src/ui/overlay.rs:4151`) |
| Snapping (UI side) | A marker for each snap mode. Tab cycles through candidates. Shift- or Ctrl-right-click opens a snap menu (READ `cadcraft:docs/ui-parity.md`, `context_menu.rs` header) | OSNAP engine with 13 modes (READ `ocs:src/snap.rs` header) |
| Context menus | Different menus when idle, while a command runs, and for snaps. While a command runs, a quick right-click means Enter and holding the button opens the menu; this is configurable (READ `context_menu.rs` header) | A pure function, `build_context_menu(MenuContext) -> rows`. The view and the keyboard handler use the same rows, so what is shown and what a key selects cannot differ (READ `ocs:src/ui/popup/context_menu.rs` header) |
| Gizmos and navigation | 2D only. Clicks on the ViewCube overlay never reach the drawing underneath (READ `viewcube.rs` header). 3D mouse over HID (READ `cadcraft:apps/cadcraft/src/spacemouse.rs`) | 3D ViewCube gizmo (READ `ocs:src/app/mod.rs:896`), SpaceMouse, and a macOS trackpad pinch monitor (READ `ocs:src/input/trackpad.rs`) |
| Keyboard shortcuts | A hard-coded table in `menus::shortcuts`. Shortcuts from the registry are shown in each OS's style (`⇧⌘Z` vs `Ctrl+Shift+Z`) (READ `menus.rs`). Users can only edit command **aliases**, through an alias file (READ `cadcraft:crates/engine/src/cmd/file/pgp.rs`) | An editable binding table in a CUI/SHORTCUTS dialog. Rebinding SPACE has special handling (READ `ocs:src/app/shortcuts.rs`, `ocs:src/ui/window/shortcuts.rs`) |
| Undo/redo UI | Toolbar buttons plus Cmd/Ctrl+Z/Y. Undo restores whole-drawing copy-on-write snapshots (READ `chrome.rs:19`, `architecture.md` "Data model") | Delta snapshots. History is capped by default at 256 entries or 512 MiB, adjustable through environment variables (READ `ocs:src/app/history.rs:14-37`) |
| Property inspector | One row per property, and each change runs a command. Mixed selections show `*VARIES*` (READ `palettes.rs` `properties_section`, line 826) | `PropertiesPanel` with combo boxes and text inputs, and `*VARIES*` rows (READ `ocs:src/ui/properties.rs` header, line 36) |
| Data tables | Layer Properties Manager: a filter tree, a table edited in place, and per-viewport columns (READ `layers.rs` header) | Layer manager, layer states, sheet sets (READ `ocs:src/ui/window/` listing) |
| Dialogs | `egui::Window` (30) and `egui::Modal` (2) (MEASURED) | One shared modal drawn in the canvas. Clicking the backdrop does nothing; ✕ closes it (READ `ocs:docs/native-vs-web.md`) |
| Close and crash safety | A "Save changes?" prompt, autosave, a Drawing Recovery list after a crash, and a notice when the GPU device is lost (READ `closing.rs` and `autosave.rs` headers, `lib.rs` `gpu_notice`) | A recovery window, and autosave snapshots in OPFS on the web (READ `ocs:src/ui/window/recovery.rs` listing, `ocs:src/app/mod.rs:5469-5480`) |

## 5. Theming, Fonts, Icons, i18n, HiDPI, Accessibility, Touch

| Area | CADCraft | Open CAD Studio |
|---|---|---|
| Theme model | A `Tokens` struct (chrome, panel, canvas, grid, accent and so on) with DARK and LIGHT palettes. `ThemePref::System` follows the OS as it changes. On Linux it asks the XDG portal, because winit reports nothing there (READ `theme.rs`, `cadcraft:apps/cadcraft/src/desktop_theme.rs`) | iced's built-in themes plus a custom pair, 22 in all. Users can set seed colours. Contrast test suite (READ `ocs:src/app/config.rs:255` `all_themes`, `theme_accessibility_tests.rs`) |
| Fonts | Loads system UI and CJK fonts from fixed OS paths, selected by `cfg` (READ `theme.rs` `install_fonts`). An external font repository can optionally be added (READ `ATTRIBUTION.md`) | Native: `fontdb` plus `cosmic-text` shaping, with bidi and Arabic joining. Web: fetched Noto subsets (READ `ocs:docs/native-vs-web.md`) |
| Icons | Drawn in code on a 24×24 grid. Original work under MIT/Apache (READ `icons.rs` header, `ATTRIBUTION.md`) | Inkscape SVGs drawn with iced's `svg`. Chrome glyphs became SVGs because the web font lacked them (READ `ocs:src/ui/icons.rs` header). No per-file licence (READ) |
| i18n | The English string is the lookup key. TSV catalogs hold `context<TAB>English<TAB>translation` with plural forms. 12 catalogs (MEASURED: `src/i18n/*.tsv`) with coverage tests (READ `i18n/mod.rs`, `de.tsv` header). `docs/architecture.md` still lists only English, Ukrainian and German, so it is out of date | Fluent through `i18n-embed` and `i18n.toml`. 22 locale folders, each with an `.ftl` file of about 6,500 lines (MEASURED). The language comes from the system or the browser (READ `ocs:src/i18n.rs`) |
| Right-to-left | Arabic text is shown, but egui keeps left-to-right order and the layout is not mirrored (READ `i18n/mod.rs:186-188`) | Bidi shaping in drawing text and the MText editor (READ `ocs:src/app/mtext_editor.rs:653`). INFERRED: no mirroring of the UI chrome, since `src/ui` has no RTL matches |
| HiDPI / scaling | egui points. Tests run at several `pixels_per_point` values (READ `tests/docking_workflows.rs` harness) | `scale_factor` comes from the user's `ui_scale_percent` (READ `ocs:src/app/mod.rs:5434`) |
| Accessibility | Native AccessKit. Labelled icon buttons. An option to keep the system cursor visible for screen magnifiers. Animations follow the OS reduced-motion setting on Windows, macOS and Linux, and `prefers-reduced-motion` on the web (READ `lib.rs` `UiState.system_cursor`, `animation.rs`, `system_animations.rs`) | WCAG contrast tests across all themes (READ). No screen-reader support (MEASURED: no AccessKit) |
| Touch | Pinch zoom through egui's `multi_touch` (READ `animation.rs:120-127`). Everything else assumes a mouse: the OS cursor is hidden and a crosshair drawn instead, and right-click timing matters (READ `gpu.rs` `surface_config` doc, `context_menu.rs`) | A gesture module: two-finger pan and pinch, three-finger orbit, taps, swipe (READ `ocs:src/input/touch.rs` header). May panic on the web (Finding 8) |
| Mobile viewport tag | `<meta name="viewport" content="width=device-width, initial-scale=1, user-scalable=no">` (READ `cadcraft:apps/cadcraft-web/index.html:5`) | `width=device-width, initial-scale=1` (READ `ocs:web-app.html:6`) |
| Mobile text entry | eframe's web text agent handles IME and mobile keyboards, with fixes for Android and iOS (READ `eframe-0.34.2:src/web/text_agent.rs:2,59,140`) | Not checked in iced's source |

**Honest mobile assessment (INFERRED).** Both apps are desktop CAD tools that also compile for
the browser:

* Neither layout reflows below about 740 px.
* Neither has touch-sized targets by default. OCS rows are 26 px high (READ `ocs:src/ui/mod.rs:3`).
* Both rely on right-click, hover and the keyboard.
* A UI drawn in a canvas has no native form controls: no pickers, no autofill, no OS text
  selection.

Seamwright's mobile users will mostly view patterns, enter measurements and make light edits.
Those needs are core requirements, and neither codebase meets them.

## 6. Plugin / Extension UI Hooks

| | CADCraft | Open CAD Studio |
|---|---|---|
| Mechanism | None for the UI. AutoLISP `(defun c:NAME …)` adds typed commands (READ `cadcraft:crates/engine/src/lisp/mod.rs:2`). The JSON control channel and MCP drive the app (READ `control.rs`) | Plugins are `cdylib` libraries. The host starts a copy of itself in runner mode for each one and talks to it over a local socket, with per-call timeouts. A plugin crash does not take down the host (READ `ocs:docs/plugin-architecture.md` "Loading", "Failure handling") |
| What a plugin can add to the UI | Nothing visual | One ribbon tab of buttons, dropdowns and combo boxes described as data. A file dialog that the host draws (`ModuleEvent::PluginFileDialog`). Command-line output. Notifications when the selection changes (READ `ribbon.rs`, `HostApi` table) |
| Command names | n/a | Each plugin owns its `command_prefixes` (for example `EX_`). The host offers a command to the plugin before handling it itself (READ "Commands") |
| Web | INFERRED: LISP runs on the web (READ `lisp_tick` in `lib.rs`) | No plugins on the web (READ `native-vs-web.md`) |
| Management UI | n/a | A Plugin Manager with a marketplace read from a registry JSON. Install, upgrade, enable, disable (READ `ocs:src/ui/window/plugin_manager.rs`, "Marketplace") |

**What this means for Seamwright (INFERRED).**

* **The idea worth taking from OCS:** plugins describe their UI as data and the host renders it.
  That data crosses a process boundary, a WASM boundary and the web without change, and the host
  keeps control of look, layout and accessibility.
* **Seamwright needs more than a ribbon.** Mods will need panels with property rows, tool modes
  with viewport feedback, and measurement tables.
* **Do not copy the fixed panel enums.** `Panel` and `PanelId` in both apps cannot be extended
  by mods, which is the opposite of what Seamwright needs.
* **OCS's plugin loader cannot be used on the web.** Native `cdylib` plugins cannot run in a
  browser. A Seamwright mod runtime that also works on the web needs WASM modules or a scripting
  language instead.

## 7. Quality Observations

| Topic | CADCraft | Open CAD Studio |
|---|---|---|
| Large documents | The display list is built once per change and uploaded in chunks. A background worker rebuilds it for new views. Picking takes "near 0.001 ms at 200k entities" (READ: claim from `architecture.md`, not measured here; `canvas/rebuild.rs`, `gpu.rs` `CHUNK`) | rayon on native builds, sequential on the web. Benchmarks for the grip budget and the selection overlay. An in-app PERF panel (READ `native-vs-web.md`, `ocs:src/perf.rs`, `ocs:benches/`) |
| Cursor latency | On Linux it chooses a present mode that does not queue frames, because the drawn crosshair would show swapchain lag (READ `gpu.rs` `surface_config` doc) | — |
| UI vs document state | Kept apart: `Session` (engine), `UiState` (serde) and transient egui memory are separate (READ `lib.rs`) | Mixed together: one struct of about 550 fields holds tabs, scene, ribbon, recent files, videos and sponsors (MEASURED/READ `ocs:src/app/mod.rs:465-1665`) |
| Robustness | The UI crate denies `unwrap`, `expect` and `panic`, and failures are reported in the status bar (READ `lib.rs` crate attributes). 7 lint suppressions in UI source (MEASURED) | 37 suppressions in `src/ui` and `src/app`, 16 of them `dead_code` (MEASURED). Seamwright's lint gate would reject each one |
| Known UX weaknesses | <ul><li>The project rates its own UI fidelity at about 48 %. Its dynamic input is a "read-only tooltip" and its keyboard and context-menu score is 25 % (READ `cadcraft:docs/ui-parity.md`). That doc's "no context menus" line contradicts `context_menu.rs`, so parts of it are out of date.</li><li>Shortcuts cannot be rebound (READ `menus.rs`).</li><li>`now_ms()` returns 0.0 on wasm (READ `lib.rs`). INFERRED: anything timed in the UI behaves worse on the web.</li></ul> | <ul><li>iced is pinned to a git revision and `iced_aw` follows a branch that can move (READ `ocs:Cargo.toml`), which makes upgrades risky.</li><li>The viewport tiling cannot float viewports (READ `pane-grid-migration.md`).</li><li>Touch may panic on the web (Finding 8).</li></ul> |
| UI tests | 35 test files. 17 use the `egui_kittest` harness to send real pointer and keyboard events at several widths and scales (MEASURED/READ) | 2 files use `iced_test`. Most UI tests check models or contrast (MEASURED) |

## 8. Verdicts

The effort figures are INFERRED rough estimates for agent-assisted work in Seamwright, including
tests, and assume the stack in §8.2. The verdicts mean:

* **PORT:** copy the code across, keeping its copyright notices.
* **REIMPLEMENT:** use the design but write new code.
* **AVOID:** do not use it.

### 8.1 Per subsystem

| Subsystem | Source | Verdict | Effort | Reason |
|---|---|---|---|---|
| Command registry feeding every surface | CADCraft `CommandSpec` | REIMPLEMENT | 1–2 wk | The design is right, but the registry must accept new commands at runtime so mods can add them. CADCraft's is `&'static` |
| JSON control channel / UI inspection | CADCraft `control.rs` | REIMPLEMENT | 1 wk | Lets agents and tests drive the UI. The method set is CAD-specific |
| Docking model (serde layout tree, actions as data, remembered panel positions, validation) | CADCraft `docking.rs` + `craft-ui` | PORT the model if egui is chosen; otherwise REIMPLEMENT | 3 d / 2 wk | The data model does not depend on a framework. The renderer's source is not available (Question 2) |
| Dock chrome (edge strips, pin/auto-collapse) | OCS `dock.rs` | REIMPLEMENT the ideas | — | Tied to iced. Auto-collapse helps on narrow screens |
| Menus from the registry, shortcut labels per OS | CADCraft `menus.rs` | REIMPLEMENT | 3 d | Small. The shortcut label formatting can be ported as is |
| Native macOS menu | CADCraft `native_menu.rs` (`muda`) | PORT if the native shell is egui | 1 d | Only matters for a native Rust shell |
| Adaptive ribbon | OCS `ribbon/collapse.rs` | AVOID the ribbon; REIMPLEMENT its degrade algorithm for toolbars | 3 d | Ribbons do not suit phones, but shrinking panels from the right is a good idea |
| Command line with AutoComplete and clickable keywords | CADCraft `cmdline.rs` | REIMPLEMENT (optional) | 1 wk | Useful for fast drafting. It needs a keyboard, so it can never be the only way to run a command |
| Typed values at the cursor (displaying the command text) | CADCraft `dyninput.rs` | REIMPLEMENT | 1 wk | Typing lengths at the cursor suits pattern drafting |
| Context-menu model as a pure function | OCS `popup/context_menu.rs` | REIMPLEMENT | 3 d | Easy to test, and the keyboard and the view share the same rows. It can also serve long-press on touch screens |
| GPU 2D canvas | CADCraft `gpu.rs`, `canvas.rs` | PORT the wgpu core | 1–2 wk | The most valuable code (see Finding 7). Port the egui callback glue only if egui is chosen |
| Snap, grip and rubber-band overlays | CADCraft `canvas.rs` | REIMPLEMENT | 2 wk | The geometry is CAD-specific. Pattern points and notches work differently |
| 3D scene viewport | OCS `scene/` | AVOID | — | 140k lines (MEASURED), CAD-specific and tied to iced. The draping viewport is covered by another study |
| ViewCube / 3D navigation widget | OCS (3D), CADCraft (2D) | REIMPLEMENT | 1 wk | Needed for the drape view. Neither version can be ported |
| Touch gestures | OCS `input/touch.rs` | PORT with a fix | 2 d | Small and mostly independent of iced. Replace `std::time::Instant` |
| Undo UI (labelled steps, drags merged into one step) | both | REIMPLEMENT | 1 wk | Tied to each engine. OCS's default history limits are a sensible policy to copy |
| Property inspector with mixed values | both | REIMPLEMENT | 1–2 wk | Pattern pieces have their own set of properties |
| Data tables (layer manager) | both | AVOID | — | CAD-specific. Seamwright's tables (measurements, sizes) are different |
| Dialogs drawn inside the window on every platform | OCS `ui/modal.rs` | REIMPLEMENT the approach | — | One code path for web and native |
| Theme tokens, following the OS, OS setting probes | CADCraft `theme.rs`, `desktop_theme.rs`, `system_animations.rs` | PORT the probes if the native shell is Rust; REIMPLEMENT the tokens | 2 d | The probes are small and correctly gated per platform |
| WCAG contrast test over every theme | OCS `theme_accessibility_tests.rs` | REIMPLEMENT | 2 d | Make it a gate |
| Fonts | CADCraft (fixed OS paths) | AVOID | — | Use a font database instead. OCS's `fontdb` + `cosmic-text` approach is the better reference |
| Icons | both | AVOID the assets; REIMPLEMENT the approach | ongoing | CAD icons do not fit garments, and OCS icons have no provenance |
| i18n | OCS Fluent / CADCraft TSV | REIMPLEMENT with Fluent, and copy CADCraft's coverage tests | 1 wk | Fluent is a standard with CLDR plural rules. Neither app mirrors its UI for right-to-left languages |
| UI state persistence (serde, validated, size-capped) | CADCraft `UiState`, `workspace.rs` | REIMPLEMENT | 3 d | Small and sound |
| Plugin UI described as data | OCS `ocs_plugin_api::ribbon` | REIMPLEMENT with a broader vocabulary | 3–4 wk | The model for mods. Needs panels, tools and viewport feedback |
| Native `cdylib` plugin loader | OCS `plugin/`, `plugin_host.rs` | AVOID | — | Cannot run on the web, and `plugin_host.rs` alone is 14k lines |
| App shell | CADCraft egui shell | Depends on §8.2 | — | — |
| App shell | OCS iced shell | AVOID | — | iced pinned to a git rev with a branch-tracked fork, WebGL only on the web, no accessibility, files over the size limit |
| UI interaction tests | CADCraft `egui_kittest` style | REIMPLEMENT for the chosen stack | ongoing | Simulated drags at several widths and scales is the right standard |

### 8.2 Recommended UI stack (INFERRED; the user must approve this architecture decision)

The project rules set these requirements (READ project `CLAUDE.md`, "Cross-Platform From Day
One"):

* The server binary runs on macOS, Linux and Windows.
* Every page the server serves renders on desktop **and** mobile browsers, reflows to phone
  width, and has touch-sized targets.
* "Native" is therefore met by the server binary plus a browser or webview.

Two options fit. Both keep the viewport in Rust + wgpu:

| | **A. egui everywhere** (CADCraft's approach) | **B. DOM chrome + Rust/wgpu canvas** (recommended) |
|---|---|---|
| Shape | One egui app. Native through eframe, web through eframe's `WebRunner` | A browser client with HTML/DOM chrome (panels, forms, menus, dialogs) around a Rust→wasm wgpu canvas for the pattern and drape views. Native means the same client in a system webview or browser, talking to the local server |
| Evidence it works | CADCraft ships it (READ §2) | These two clones do not show it. INFERRED from what browsers can do |
| Reuse from these clones | High: canvas, docking model, menus, theme, tests | Medium: canvas core (wgpu), registry, docking model, gestures, persistence. egui widgets cannot be reused |
| Mobile reflow and touch | Must be hand-built in immediate mode, with no native pickers | CSS layout reflows. Native inputs, pickers, autofill and long-press |
| Web accessibility | None today (eframe's web build drops AccessKit, READ) | Native DOM semantics and ARIA |
| Text, i18n, right-to-left | egui text, no mirroring | Browser shaping, bidi and `dir="rtl"` |
| Mod UI | The host renders the mod's schema as egui widgets | The host renders the mod's schema as DOM. Mods never ship their own UI code |
| Cost | Lowest initial cost | Two technologies meeting at the canvas/DOM boundary. Higher initial cost |

**Recommendation: B.** The viewport, command registry, docking and layout model, gesture
recognition, undo and mod UI schema should be written in Rust with no dependency on a UI
framework, so the canvas runs the same way in every host.

Why: phone reflow, touch and browser-first are hard requirements for Seamwright. They are exactly
where both clones are weak, and a web UI drawn entirely in a canvas currently has no
accessibility at all.

When A is the better choice: it is the faster route to a desktop-quality editor. Choose it if
you value desktop drafting speed more than mobile use and web accessibility.

This study did not compare DOM frameworks (a TypeScript framework vs a Rust DOM framework).
That is a separate decision.

## 9. Questions for the User

1. **Stack decision:** option A (egui everywhere) or option B (DOM chrome + Rust/wgpu canvas)?
   The answer decides which PORT verdicts apply.
2. **`craft-ui` source:** CADCraft's docking renderer and toolbar fitter live in
   `storytold/craft-libs` (rev `5c874d5`), which is not cloned. Is it your repository, what is
   its licence, and should it be cloned for study?
3. **GPL-3.0-only code:** code ported from Open CAD Studio carries GPL-3.0-only terms (at least
   in the plugin API crate). Accept that, or limit OCS to REIMPLEMENT only?
4. **Command line:** should Seamwright have a typed command line at all, given its mobile users?
   Both apps are built around one.
5. **Mod runtime on the web:** native plugins cannot load in a browser. Is a WASM-module or
   scripting runtime acceptable as the only mod mechanism?
