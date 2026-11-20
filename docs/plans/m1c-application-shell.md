# Application Shell, Property Panel, Preferences and Recovery Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the interface half of Milestone 1: the egui application shell in `seamwright-ui` and the `seamwright` executable, the schema-driven property panel, autosave with crash recovery, recent files and session restore, preferences, the string catalogue, accessibility, bundled icons, the `seamwright-codebase-ui` skill, and the milestone exit tests. The central document area is a registered, empty panel that the 2D pattern canvas plan fills.

**Architecture:**
- **One action path.** Every action the user can take is an engine command (`CommandDef` in `seamwright_cmd::Registry`). Menus, the palette, toolbars, context menus and shortcuts only name command ids and call `Session::run`. Shell actions (palette, preferences, quit, layouts, panel toggles, focus cycling, document cycling) are commands registered by a built-in `ShellMod` through the same `Mod` interface. Their run functions post a `ShellRequest` onto a shared queue (`ShellBus`) that the shell drains after each run, because a command's run function sees only the session, not the window.
- **Two registries.** The engine `Registry` holds what a headless consumer needs. A second, interface-only `UiRegistry` holds what only a window needs: panel views (egui drawing code for a registered `PanelDef`), menu placement and toolbar items. A mod with interface code implements `UiMod` beside its `Mod`. Every built-in feature registers through both, so a third-party mod uses the same path.
- **Two-build registry.** Toggle commands need the list of panels, which is known only after every mod has registered. The shell builds the engine registry once with a panel-less `ShellMod`, reads the panel list, and builds it again with a `ShellMod` that holds one toggle command per non-central panel. Mod registration is a pure function of the mod, so building twice is safe.
- **Toggle command ids.** A panel id such as `seamwright.properties` cannot be part of a command's local name (no dots, 64 characters at most). The toggle id is `shell.toggle_panel_<16 hex digits>`, the FNV-1a 64-bit hash of the panel id text. A readable mangled name was rejected because underscores in namespaces make it ambiguous.
- **Internal commands.** `seamwright.set_param` and `seamwright.open_recovered` need arguments only the property panel or the recovery dialog can supply. They carry a new `CommandDef::internal` flag, and menus, the palette and the keymap editor skip internal commands. Listing them with a prompt the user cannot fill was rejected.
- **Selection.** One `Selection` per open document lives in the engine `Session` (`OpenDocument::selection`), so the later canvas, 3D view, object list and property panel share it, and a command's enabled test (which sees only `&Session`) can read it. It is not undoable. Holding the selection in the interface crate was rejected because enabled tests could not see it.
- **Property edits.** The property panel writes through `seamwright.set_param` (objects, parameter name, value, and a component: whole, x or y). One run sets the value on every selected object, so a multi-selection edit is one undo step. A component edit sets only x or only y of a point on each object, keeping each object's other coordinate. A number-field drag passes one `GestureId` for its whole length, and the engine coalesces runs that share a gesture.
- **Panel views draw, the shell acts.** A `PanelView` gets `&mut egui::Ui` and a `PanelContext` that lends `&Session` read-only and queues effects (run a command, invoke a command with prompts, set the selection, send tool input). The shell applies the queue after the frame. Panels therefore never mutate the session while drawing.
- **Docking.** `egui_tiles::Tree<Pane>`, where a pane holds a panel id. The default layout is built from each panel's `DockSide`. The engine gains `DockSide::Center`; centre panels are tabs in the middle and cannot be closed. The built-in `shell.document` centre panel is the empty document host; it is left out of the default layout as soon as another centre panel (the later canvas) exists.
- **Layouts on disk.** Named layouts and the current layout are stored as egui_tiles trees in one JSON file. A stored tree that names an unregistered panel or lacks a registered one is not repaired: the default layout is used and a status message says so. Partial repair was rejected because inserting a panel into an arbitrary user tree has no single right place.
- **Strings.** An enum `Text` names every fixed interface string, with a dotted key (`menu.file`). Registry items use derived keys (`command.seamwright.save`, `param.kind.pad.note.width`). Tables are JSON files compiled in with `include_str!`; only English ships. A lookup falls back to English, then to the mod's own label, then to the key. Fluent was rejected because it needs crates that are not approved; English-as-key was rejected because it breaks when English wording changes.
- **Engine messages.** The engine hands run-time text to the interface as `Message` values (a key plus named `Value` arguments): undo labels, tool prompts, command and tool failures, panel headings and panel text. `Strings::message` renders one. Its catalogue key is `message.<key>`, except that a message whose key is a registered command id uses that command's own `command.<id>` key, so a translator sees each command label once. It falls back to the English the mod registered with `Registrar::message`, and fills each `{name}` placeholder from the arguments, showing lengths and angles in the display units.
- **Units.** Values stay millimetres and radians. Display units (mm, cm or inch; degree or radian) convert only at the field boundary. A field that is not touched writes nothing, so display rounding never rewrites a stored value.
- **Per-user folders.** `AppDirs` resolves the config and data folders from standard environment variables, chosen by `Platform`: `APPDATA` and `LOCALAPPDATA` on Windows, `HOME/Library/Application Support` on macOS, the XDG variables with their `HOME` fallbacks on Linux and other Unix. This needs no new crate. The `directories` crate was rejected because it needs the owner's consent for three environment lookups; eframe's `storage_dir` was rejected because it puts Linux preferences in the data folder.
- **Settings files.** Every settings file (preferences, layouts, recent files, session) is a JSON envelope `{"format": <tag>, "version": 1, ...}` written atomically through a temporary file and a rename. A file that is unreadable, larger than 1 MiB, or written by a newer version is never overwritten during that run; defaults are used and the status line names the file.
- **Recovery.** A headless `RecoveryStore` in `seamwright-cmd` writes each modified document into a per-run slot folder, holding an exclusive file lock on the slot for the run's lifetime. A slot whose lock can be taken and whose manifest says `running` belongs to a crashed run. Slots are reused. A copy the slot no longer needs is moved to the recycle bin with the `trash` crate, through the one crate-private helper the document save already uses, so nothing is deleted permanently and no stale copy is offered later. Holding the lock is what tells a crash apart from a second running instance.
- **Recovery before restore.** At start the recovery dialog comes first. Session restore runs after the user answers it and skips any path whose recovered copy was accepted.
- **File pickers.** A `FileDialogs` trait supplies native pickers. When a command's only missing parameter is a file path and a provider is set, the picker opens directly; otherwise the schema-driven parameter prompt shows a path field with a Browse button when a provider exists. The executable's native provider uses `rfd` (Task 16). Without a provider, as in the interface tests, the prompt's path field is the fallback.
- **Closing.** File, then Close (and its shortcut `Mod+W`) runs the engine's `seamwright.close`. For a modified document it returns `CommandError::UnsavedChanges`; the shell then asks Save and Close, Close Without Saving, or Cancel. Save runs `seamwright.save` (and `seamwright.save_as` when the document has no path) and closes once the document is saved; Close Without Saving runs `seamwright.close` again with `discard` true. The shell defines no close of its own. Closing the last document leaves no document open.
- **Log file and console.** The executable sends `tracing` output at INFO and above to `<data>/seamwright.log` through `tracing-subscriber`. At start an existing log is renamed to `seamwright.previous.log`, so the log of a crashed run survives one restart. Release builds on Windows have no console window (`windows_subsystem = "windows"`), so errors reach the user's machine only through this file.
- **Navigation defaults.** Pan is a middle-button drag, orbit is a Shift+middle-button drag, zoom has no drag gesture, and the wheel zooms. Orbit on the secondary button was rejected because a right click opens context menus.
- **Shell commands arrive with their feature.** `ShellMod` starts with quit and document cycling (Task 6). Each later task adds its own shell commands with the code that handles them: layouts, panel toggles and panel focus (Task 8), the palette (Task 11), preferences (Task 12). So no command ever exists without a handler.
- **Toolkit notes come with the first egui code.** The string catalogue, units and preferences (Tasks 4 and 5) need no egui. Task 6 adds the toolkit crates, reads their release notes and records the changed calls before any egui code is written.
- **No document switching UI beyond commands.** `shell.next_document` and `shell.previous_document` (Mod+PageDown and Mod+PageUp) cycle the active document. The spec names no document switcher, but without one a second open document is unreachable.

**Tech Stack:** Rust 2024 edition; egui 0.37, eframe 0.37 (wgpu backend, wgpu 30), egui_tiles 0.18, egui_kittest 0.37 (tests), serde 1 with derive, serde_json 1, thiserror 2, tracing 0.1; `trash` (already in `seamwright-cmd`); `rfd` and `tracing-subscriber` 0.3 in the executable; Font Awesome Free (one font file).

**Spec:** `docs/PLAN.md` Milestone 1, the interface items (application shell, property panel, autosave and recovery, preferences, string catalogue and accessibility, the exit check, inventory areas preferences and other); `docs/design/ARCHITECTURE.md` sections 2, 3 (icons), 4, 6, 7, 13, 14 and 15. Project rules: `.claude/CLAUDE.md`.

**Runs after:** `docs/plans/m1a-gates-and-licence.md` and `docs/plans/m1b-workspace-document-registries.md`. This plan assumes their results exist: the eight workspace crates, the `seamwright_doc` and `seamwright_cmd` public interface exactly as in the m1b Public interface summary (including `Message`, `MessageDef`, `Registrar::message`, `Modifiers::control`, `Keymap::from_registry(&Registry, Platform)`, `builtin::CMD_CLOSE` and `CommandError::UnsavedChanges`), the crate-private `seamwright-cmd` test fixture `scratch_dir()` and the private recycle-bin helper `recycle` in `builtin/document.rs`, the crate dependency gate (`pnpm lint:crate-deps`, script `scripts/check-crate-deps.mjs`, direction table `ALLOWED_WORKSPACE_DEPS`), the licence-header gate, the comment-scan allowlist `.claude/comment-scan-allowlist.toml`, `docs/PROVENANCE.md`, a README with `## Licence` and `## Attribution` sections, the comment scan over string literals, identifiers and file names, and the test-seam gate.

**A later plan** (the 2D pattern canvas and drawing tools) learns this crate's API only from the Public interface summary and the Interfaces blocks below. Keep every name and signature exactly as written.

**Work log:** Task 19 writes the dated Milestone 1 section of `docs/HISTORY.md`. No other task writes to it.

## Public interface summary

All lengths are millimetres (`f64`) and all angles are radians (`f64`), as in the engine.

### Engine additions (`seamwright_cmd`, re-exported at the crate root)

- `Selection`: `Clone`, `PartialEq`, `Eq`, `Debug`, `Default`. An ordered list of distinct `ObjectId`s; the last one is the primary.
  - `new() -> Selection`, `from_ids(impl IntoIterator<Item = ObjectId>) -> Selection` (keeps the first occurrence of each id).
  - `ids(&self) -> &[ObjectId]`, `contains(&self, ObjectId) -> bool`, `len(&self) -> usize`, `is_empty(&self) -> bool`, `primary(&self) -> Option<ObjectId>`.
- `OpenDocument::selection(&self) -> &Selection`.
- `Session::set_selection(&mut self, DocumentHandle, Selection) -> bool`: drops ids not in that document; false for an unknown handle. `Session::run` drops ids of removed objects from every document's selection after each run.
- `DocumentHandle::raw(self) -> u64`: the handle's number, unique for the session's lifetime.
- `DockSide::Center` (added beside `Left`, `Right`, `Bottom`).
- `CommandDef::internal: bool` (public field, default false) and builder `internal(self) -> Self`. Internal commands are run by interface code and scripts and are not listed in menus, the palette or the keymap editor.
- `builtin::CMD_SET_PARAM = "seamwright.set_param"` and `builtin::CMD_OPEN_RECOVERED = "seamwright.open_recovered"` (both internal), registered after `seamwright.redo`. `DocumentMod` command order: `seamwright.new`, `seamwright.open`, `seamwright.save`, `seamwright.save_as`, `seamwright.close`, `seamwright.undo`, `seamwright.redo`, `seamwright.set_param`, `seamwright.open_recovered`.
- `DocumentMod` messages (keys in namespace `seamwright`, English through `Registrar::message`): `seamwright.set_param_bad_name` ("{name} is not a parameter name", argument `name: Text`), `seamwright.set_param_needs_length` ("A coordinate edit needs a length in millimetres"), `seamwright.set_param_needs_point` ("A coordinate edit needs a point parameter").
- Module `seamwright_cmd::recovery`: `RecoveryStore` (`open`, `slot_dir`, `write_modified`, `close`), `CrashedRun` (`documents`, `resolve`), `RecoveredDocument { pub file: PathBuf, pub original: Option<PathBuf> }`, `RecoveryError`, `RECOVERY_FORMAT_TAG = "seamwright-recovery"`, `RECOVERY_FORMAT_VERSION = 1`.

### `seamwright-ui` (crate `seamwright_ui`; every item re-exported at the crate root)

Hosting a panel (how the canvas plan adds its panel):
- The canvas mod registers a `PanelDef` with `default_dock: DockSide::Center` through its engine `Mod`, and a view for it through a `UiMod`.
- `trait UiMod { fn namespace(&self) -> &str; fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError>; }`
- `UiRegistrar<'a>`: `namespace(&self) -> &Namespace`; `panel_view(&mut self, panel: &PanelId, factory: PanelViewFactory) -> Result<(), UiRegistryError>` (the panel must be registered in the engine registry and lie in this mod's namespace); `menu_item(&mut self, menu: Menu, command: &CommandId) -> Result<(), UiRegistryError>`; `toolbar_item(&mut self, command: &CommandId, icon: Icon) -> Result<(), UiRegistryError>`.
- `type PanelViewFactory = Arc<dyn Fn() -> Box<dyn PanelView> + Send + Sync>`.
- `trait PanelView { fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>); }`. The view gets the whole pane: its area is `ui.max_rect()`, and pointer and key input arrive through `ui` as for any egui widget. One view instance lives per pane while the pane exists.
- `Menu`: `File`, `Edit`, `View`, `Tools`, `Window`.
- `UiRegistry`: `build(registry: &Registry, mods: &[&dyn UiMod]) -> Result<UiRegistry, UiRegistryError>`, `panel_view(&self, &PanelId) -> Option<&PanelViewFactory>`, `menu_items(&self, Menu) -> &[CommandId]`, `toolbar_items(&self) -> &[(CommandId, Icon)]`, `is_placed(&self, &CommandId) -> bool`.
- `UiRegistryError`: `InvalidNamespace { namespace: String, error: NameError }`, `DuplicateMod(Namespace)`, `OutsideNamespace { namespace: Namespace, id: String }`, `UnknownPanel(PanelId)`, `UnknownCommand(CommandId)`, `DuplicateView(PanelId)`, `DuplicatePlacement(CommandId)`.

What a panel view can read and do (`PanelContext<'a>`):
- `panel(&self) -> &PanelId`, `session(&self) -> &Session`, `strings(&self) -> &Strings`, `units(&self) -> &DisplayUnits`, `navigation(&self) -> &NavigationMap`, `platform(&self) -> Platform`.
- Shared selection: read `cx.session().active_document().map(|d| d.selection())`; write `set_selection(&mut self, Selection)` (applied to the active document after the frame).
- Commands: `run_command(&mut self, command: CommandId, params: ParamValues, gesture: Option<GestureId>)` runs as given; `invoke(&mut self, command: CommandId)` runs the full shell flow (enabled check, file picker or parameter prompt for missing parameters, error to the status line). `command_menu_item(&mut self, ui: &mut egui::Ui, command: &CommandId)` draws one context-menu entry for a command (translated label, shortcut text, enabled state) and invokes it on click.
- Tools: `tool_input(&mut self, input: ToolInput)` and `cancel_tool(&mut self)`, both applied after the frame. The prompt and preview are read from `cx.session().tool_prompt()` and `cx.session().tool_preview(cursor_mm)`.
- Focus: `has_panel_focus(&self) -> bool` (the pane chosen by F6 or the last click), `take_focus_request(&mut self) -> bool` (true once, on the frame after the pane receives focus by keyboard).
- Not provided here: GPU render state. The canvas plan adds the `PanelContext` access it needs for wgpu paint callbacks.

Tool prompts and options (drawn by the shell, nothing for a panel to do):
- While a tool is active, the shell draws its options bar from `ToolDef::options` with the schema field editors, and its prompt (`Session::tool_prompt`) in the status bar, with a value field for a `PickKind::Value` pick and a Confirm button for `PickKind::Confirm`. Escape cancels the tool.

Schema field editors (reused by the canvas plan's own forms):
- `FieldValue`: `Single(Value)`, `Mixed(Value)` (the first object's value), `MixedPoint { x: Option<f64>, y: Option<f64>, first: DVec2 }` (mm; `None` where objects differ; `first` is the first object's point), `Missing`. `from_values(values: &[&Value]) -> FieldValue`.
- `EditorEnv<'a> { pub strings: &'a Strings, pub units: &'a DisplayUnits, pub owner: SchemaOwner<'a>, pub enabled: bool }`.
- `ParamEdit`: `Set(Value)`, `PointX(f64)`, `PointY(f64)` (mm). `ParamChange { pub edit: ParamEdit, pub gesture: Option<GestureId> }`.
- `param_field(ui: &mut egui::Ui, def: &ParamDef, value: &FieldValue, env: &EditorEnv<'_>) -> Option<ParamChange>`.

Strings:
- `Text`: one variant per fixed interface string. `Text::ALL: &[Text]`, `key(self) -> &'static str`.
- `SchemaOwner<'a>`: `Kind(&'a KindId)`, `Command(&'a CommandId)`, `Tool(&'a ToolId)`.
- `Strings`: `new(tables: Vec<StringTable>, language: &str) -> Result<Strings, StringsError>`, `text(&self, Text) -> &str`, `format(&self, Text, args: &[(&str, &str)]) -> String`, `command_label(&self, &CommandDef) -> String`, `tool_label(&self, &ToolDef) -> String`, `panel_label(&self, &PanelDef) -> String`, `kind_label(&self, &KindSchema) -> String`, `format_label(&self, &FormatDef) -> String`, `param_label(&self, SchemaOwner<'_>, &ParamDef) -> String`, `choice_label(&self, SchemaOwner<'_>, &ParamDef, &ChoiceOption) -> String`, `namespace_label(&self, &Namespace) -> String`, `message(&self, registry: &Registry, message: &Message, units: &DisplayUnits) -> String`, `set_language(&mut self, &str) -> bool`, `language(&self) -> &str`, `languages(&self) -> Vec<(String, String)>` (code, name).
  - `message` renders an engine `Message`: the catalogue key `message.<key>`, or `command.<key>` when the key is a registered command id; then the mod's registered English (`Registry::message`); then the key text. Placeholders are filled from the arguments (rules in Task 5).
- `StringTable`: `parse(json: &str) -> Result<StringTable, StringsError>`, `language(&self) -> &str`, `name(&self) -> &str`, `get(&self, key: &str) -> Option<&str>`, `keys(&self) -> impl Iterator<Item = &str>`. `builtin_tables() -> Result<Vec<StringTable>, StringsError>`.
- `StringsError`: `Json { message: String }`, `Shape { expected: &'static str }`, `MissingEnglish`, `DuplicateLanguage(String)`.
- A later plan adds a `Text` variant and its English line in `src/seamwright-ui/strings/en.json` for each new fixed string, and English lines for its registry items' derived keys and its messages' `message.<key>` keys.

Units and navigation:
- `LengthUnit`: `Millimetre`, `Centimetre`, `Inch`. `AngleUnit`: `Degree`, `Radian`. `DisplayUnits { pub length: LengthUnit, pub angle: AngleUnit }` (`Default`: mm, degree): `to_display(&self, Unit, f64) -> f64`, `from_display(&self, Unit, f64) -> f64`, `decimals(&self, Unit) -> usize`, `suffix(&self, Unit) -> &'static str`.
- `PointerButton`: `Primary`, `Middle`, `Secondary`. `DragGesture { pub button: PointerButton, pub modifiers: Modifiers, pub held_key: Option<Key> }` (`Modifiers` is the engine's `{ command, control, alt, shift }`). `WheelAction`: `Zoom`, `Pan`. `NavAction`: `Pan`, `Zoom`, `Orbit`. `NavigationMap { pub pan: Option<DragGesture>, pub zoom: Option<DragGesture>, pub orbit: Option<DragGesture>, pub wheel: WheelAction }` (`Default` as in Architecture): `gesture(&self, NavAction) -> Option<&DragGesture>`, `set_gesture(&mut self, NavAction, Option<DragGesture>)`, `conflicts(&self) -> Vec<(NavAction, NavAction)>`.

Application:
- `AppDirs { pub config: PathBuf, pub data: PathBuf }`: `resolve() -> Result<AppDirs, DirsError>`, `from_env(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Result<AppDirs, DirsError>`, `at(root: &Path) -> AppDirs`. `DirsError`: `Missing(&'static str)`.
- `trait FileDialogs { fn pick_open(&self, title: &str, extensions: &[String]) -> Option<PathBuf>; fn pick_save(&self, title: &str, extensions: &[String], suggested_name: &str) -> Option<PathBuf>; }`
- `ShellConfig`: `new(dirs: AppDirs) -> ShellConfig`, `with_mod(self, Box<dyn Mod>) -> Self`, `with_ui_mod(self, Box<dyn UiMod>) -> Self`, `with_file_dialogs(self, Box<dyn FileDialogs>) -> Self`.
- `ShellApp`: `new(config: ShellConfig) -> Result<ShellApp, ShellError>`, `frame(&mut self, ui: &mut egui::Ui)`, `session(&self) -> &Session`, `strings(&self) -> &Strings`, `preferences(&self) -> &Preferences`, `should_close(&self) -> bool`.
- `run(config: ShellConfig) -> Result<(), ShellError>` opens the window.
- `ShellError`: `Registry(RegistryError)`, `UiRegistry(UiRegistryError)`, `Strings(StringsError)`, `Dirs(DirsError)`, `Window(String)`.
- `Preferences { pub theme: ThemeChoice, pub language: String, pub units: DisplayUnits, pub keymap: KeymapOverrides, pub navigation: NavigationMap }`, `ThemeChoice`: `System`, `Light`, `Dark`. `KeymapOverrides { pub bound: Vec<(KeyChord, Action)>, pub unbound: Vec<KeyChord> }`.
- `Icon(pub char)` with constants `Icon::NEW`, `OPEN`, `SAVE`, `UNDO`, `REDO`, `PALETTE`, `PREFERENCES`.

## Global Constraints

Every task brief carries this section and the Public interface summary block for the crates it touches. An implementer starts without the project instruction file.

- **Dependencies.** Use only these crates, each added at the task that first needs it, with the version declared once under `[workspace.dependencies]` in the root `Cargo.toml`:
  - `egui` 0.37, `eframe` 0.37 (`default-features = false`, features `accesskit`, `default_fonts`, `wgpu`, `wayland`, `x11`), `egui_tiles` 0.18 (feature `serde`), `egui_kittest` 0.37 (dev-dependency, no `wgpu` feature);
  - `serde` 1 (feature `derive`), `serde_json` 1, `thiserror` 2, `tracing` 0.1, `glam` 0.34 (already used by the engine).
  - `trash` (current major, already declared by the engine): only in `seamwright-cmd`, and only for files the program itself retires (stale recovery copies and leftover temporary files).
  - `rfd` (current major) and `tracing-subscriber` (current minor, 0.3): only in the `seamwright` executable, added in Task 16.
  - Any other crate needs the owner's consent: stop and report.
- **Toolkit boundary.** Only `seamwright-ui` and `seamwright` depend on egui, eframe, egui_tiles, egui_kittest, rfd or a windowing crate. `pnpm lint:crate-deps` (`scripts/check-crate-deps.mjs`) enforces this for egui, eframe, every `egui_*` or `egui-*` crate and the windowing crates; `rfd` is held to the executable by its manifest. The interface crate holds no document logic: it changes documents only by running engine commands.
- **Dependency direction.** `seamwright-geom`: none. `seamwright-doc`: geom. `seamwright-cmd`: geom, doc. `seamwright-io`, `seamwright-sim`: geom, doc, cmd. `seamwright-render`: geom, doc. `seamwright-ui`: all of these. `seamwright`: ui. `pnpm lint:crate-deps` fails any other edge between workspace crates, and any workspace crate missing from its direction table `ALLOWED_WORKSPACE_DEPS`. This plan adds no workspace crate, so the table does not change.
- **Licence metadata.** Every crate takes the workspace licence `license = "GPL-3.0-only"`. Keep the licence field each crate manifest already has (`license.workspace = true`, or the same value written out) when editing a manifest.
- **Licence header.** Line 1 of every authored `.rs` and `.mjs` file is `// SPDX-License-Identifier: GPL-3.0-only`. A `.css` file starts with `/* SPDX-License-Identifier: GPL-3.0-only */`.
- **Test layout.** Test bodies live in sibling files: a production file declares `#[cfg(test)] mod tests;` and the body goes in `<stem>/tests.rs` (or `tests.rs` beside a `mod.rs`); a large suite splits into `<stem>/tests/<subject>.rs` with shared fixtures in `<stem>/tests/mod.rs`. No inline test module bodies.
- **Test fixtures.** A crate's shared test fixtures live in a private `#[cfg(test)] mod fixtures;` declared in `lib.rs`. Never name a public item `test_*`, `*_for_test`, `*_for_tests` or `*_for_testing`. A method that only tests need is `#[cfg(test)] pub(crate)`.
- **Interface tests.** Tests drive the real `ShellApp` through `egui_kittest` and its AccessKit tree, through the `Shell` fixture in `src/seamwright-ui/src/fixtures.rs`. No test needs a GPU: the harness runs without its `wgpu` feature, so `cargo test --all` runs every test on the Windows, macOS and Linux CI runners as they are.
- **Scratch files.** Tests write files only under the workspace `temp/` folder (git ignores it), in a fresh subfolder per test run, and never under `std::env::temp_dir()`. The folder comes from a crate-private fixture `scratch_dir() -> PathBuf` that returns `Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").join(format!("<crate name>-{}-{}", std::process::id(), n))`, with `n` from a static `AtomicU64`, created with `create_dir_all`. Crate manifests sit two folders below the workspace root, so this is the workspace `temp/`.
  - `seamwright-cmd` tests use the engine's existing `crate::fixtures::scratch_dir()` (prefix `seamwright-cmd`). Do not write a second one in that crate.
  - `seamwright-ui` tests use their own `crate::fixtures::scratch_dir()` (prefix `seamwright-ui`, Task 5), and the executable's tests a private helper of the same shape (prefix `seamwright`, Task 16). A `#[cfg(test)]` fixture of one crate is not compiled for another crate's tests, and a public helper would ship a test seam, so each crate that writes files in tests holds its own copy of these few lines.
  - Nothing in product code or tests removes these folders. Each task's last step moves `temp/` to the recycle bin with `trash`.
- **Docs.** Every item, public or private, has a doc comment, test functions and test helpers included. A module's documentation is its inner `//!` block; a `mod` declaration carries no outer doc comment. Every public function, method, struct, enum and trait has an `# Examples` block. Examples that draw with egui build an `egui::Context::default()` and run one headless pass; `run` uses a `no_run` example.
- **No suppressions and no dead code.** No `#[allow]` or `#[expect]` in any form, no lowered lint levels, no throwaway bindings. A type with a no-argument `new` also implements `Default`.
- **Comments, string literals, identifiers and file names** carry none of: dates; milestone, task, phase, ticket or review names or numbers; references to repository documents; history narration; proprietary software names; the word "spec" in prose.
- **Banned token shapes.** The comment scan reads every string literal, declared identifier and file base name. A capital A, C, F, H, R or V followed by a single digit, and a capital D, I, T or W followed by digits, fail anywhere in code or comments.
  - Never split, assemble, escape or reword text to hide it from the scan.
  - Building a key's name from a `Key` value or a number with `format!`, or reading a name egui reports at run time, is ordinary code.
  - Where an honest literal trips the scan, add a proposed entry to `.claude/comment-scan-allowlist.toml` for that file path and exact literal text, with a one-line reason saying why the text is not a work-item reference. Use the entry layout the file already uses. List each entry in the task report under "Entries awaiting owner approval", and continue.
- **Comment content.** Present tense, what or why. Cite type and function names, never file names or line numbers. Every physical value states its unit.
- **Units.** Stored lengths are millimetres in `f64`, stored angles radians in `f64`. Display units convert only inside the field editors and the status line.
- **Errors and diagnostics.** Library code returns typed errors and never panics on data from a file, a caller or a mod: no `unwrap`, `expect`, unchecked indexing or `panic!` on such data. Diagnostics go through `tracing`. No print macros, no `dbg!`.
- **Portability.** Build paths with `std::path` (`dir.join(name)`). Platform differences in shortcuts go through `Platform` and `KeyChord::label`. Per-user folders come only from `AppDirs`.
- **Deletion.** Never delete permanently: no `std::fs::remove_*` in product code or tests. Files are replaced by writing `<name>.tmp` beside the target and renaming it over the target. Product code retires a file only by moving it to the recycle bin with the `trash` crate, through the crate-private `seamwright-cmd` helper `retire::recycle` (Task 3). Agents remove files with `trash <path>`.
- **User-visible text.** No text that reaches the user is composed as English prose at run time. A mod's run-time text (a command failure, a tool prompt, panel text) is a `Message` whose key is in that mod's namespace, with its English registered once through `Registrar::message`; test-only mods do the same. The interface renders every `Message` through `Strings::message`, and every fixed interface string through `Text`.
- **Every command** has a test that runs it, undoes it and compares the document with the original.
- **egui version.** Calls in this plan are named by purpose. Confirm each against the egui, eframe, egui_tiles and egui_kittest sources under the cargo registry (`cargo metadata` gives their paths) and against the toolkit notes in `.claude/skills/seamwright-codebase-ui/SKILL.md`, which Task 4 writes. Do not copy signatures from older egui documentation.
- **Gates.** Each task ends with `pnpm gate:commit` passing and exactly one commit. A Rust task also runs these push-tier commands before committing, each passing: `cargo clippy --all-targets -- -D warnings`; `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`; `cargo test --all`; `pnpm docs:api:rust`; `pnpm docs:check-rust-examples`.
- **Commits.** A commit message is one imperative sentence, carries no session links and no other trailers, and ends with the line `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Each commit step writes it as `git commit -m "<sentence>" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`. Nothing is pushed.
- **Temporary files.** An agent's own scratch files go in `temp/<task name>/` at the workspace root. Each task ends, after its commit, by moving `temp/` to the recycle bin with `trash` and confirming it is gone, because tests and agents leave files there.
- **File size.** No code file passes 5,000 lines. Split test files by subject before they near it.
- **Tracking documents.** `docs/PLAN.md` body lines are headings and list items only, and fail on words such as done, complete, was, were, because, chosen, decision, instead of and why. A backticked token with a slash in `docs/PLAN.md` or `docs/TODO.md` must be an existing path.
- **Shell commands.** Do not use `grep`, `sed` or heredocs in Bash (a hook blocks them). Use the Grep and Read tools.

## Review Focus

These five inputs are the most likely to bite a pattern maker. The spec implies them, but no spec item tests them. Each has a test in the named task.

1. **A multi-selection whose points differ.** Editing only X of three points with different coordinates must set each X and keep each object's own Y, as one undo step. Writing the first object's whole point to all of them silently moves the others. Test: `editing_x_of_differing_points_keeps_each_y` (Task 9), with the engine half `component_edit_keeps_each_objects_other_coordinate` (Task 2).
2. **A field the user touches without changing.** Focusing a number shown in centimetres with three decimals and leaving it, or starting a drag that does not move, must record no undo step and leave the stored millimetre value bit-identical. Test: `untouched_fields_record_no_undo_step` (Task 9).
3. **A damaged, oversized or newer settings file.** The file must stay byte-identical on disk for the whole run, the defaults must be used, and the status line must name the file. Tests: `unreadable_file_is_kept_and_never_overwritten` (Task 5) and `unusable_saved_layout_falls_back_to_default_and_keeps_the_file` (Task 8).
4. **Two copies of Seamwright running at once.** The second copy must not offer the first copy's live recovery slot as a crash, and must never write into it. Test: `live_run_is_not_reported_as_crashed` (Task 3).
5. **A shortcut pressed while typing, or held down.** Typing `s` or pressing Mod+Z in a text field must not save or undo the document; a held key must run its command once. Tests: `shortcuts_do_not_fire_while_a_text_field_has_focus` and `a_held_key_runs_its_command_once` (Task 10).

## Plan notes

- Tasks run in order. Each one builds alone and leaves every gate green.
- **Engine additions:** Tasks 1, 2 and 3 extend `seamwright-cmd`. They are the only engine changes.
- **Approved crates:** `rfd`, `tracing-subscriber` and `trash` are approved by the owner and listed in the architecture document's dependency table. Task 16 adds the first two to the executable; `trash` is already in `seamwright-cmd`.
- **Owner approval:** a task that adds a proposed entry to `.claude/comment-scan-allowlist.toml` lists it in its report under "Entries awaiting owner approval". The dispatcher passes those lists to the owner.
- **GPU and CI:** no test needs a GPU. `cargo build --release` links wgpu through eframe; Task 7 measures the binary against the 60 MiB budget. Unverified: whether the Linux CI runner builds eframe's `wayland` and `x11` features without extra system packages; nothing in this plan is pushed, so the first CI run on macOS and Linux happens at the owner's push.
- **Task size:** the largest are Task 7 (shell app), Task 10 (invocation, shortcuts, tools) and Task 13 (autosave, recovery, recent files, session restore, closing and quitting). Each reads only the interface crate, the m1b summary and this brief, under 200,000 characters.
- **Network:** Task 6 and Task 8 read toolkit changelogs, and Task 14 downloads the Font Awesome Free release. All three need network access.

---

## File Structure

```
Cargo.toml                                       workspace dependency versions for the toolkit crates
src/seamwright-cmd/src/
  selection.rs, selection/tests.rs               Selection
  session.rs, session/tests.rs                   selection per document, pruning after run, DocumentHandle::raw (modified)
  panel.rs                                       DockSide::Center (modified)
  command.rs                                     CommandDef::internal (modified)
  builtin/document.rs, builtin/document/tests.rs set_param, open_recovered and their messages (modified); its recycle helper moves to retire.rs
  retire.rs                                      recycle: the one crate-private move to the recycle bin (moved from builtin/document.rs)
  recovery.rs, recovery/tests.rs                 RecoveryStore, CrashedRun, RecoveredDocument, RecoveryError
  fixtures.rs                                    geo.marker kind and geo.add_marker command (modified); scratch_dir is reused as it is
src/seamwright-ui/
  Cargo.toml
  strings/en.json                                English string table
  assets/font-awesome/fa-solid-900.otf, LICENSE.txt
  src/lib.rs                                     modules, re-exports, `#[cfg(test)] mod fixtures;`
  src/fixtures.rs                                PadMod, PadUiMod, FakeDialogs, Shell harness wrapper, scratch_dir
  src/strings.rs, strings/tests.rs               Text, StringTable, Strings, SchemaOwner, StringsError, builtin_tables
  src/units.rs, units/tests.rs                   LengthUnit, AngleUnit, DisplayUnits
  src/navigation.rs, navigation/tests.rs         PointerButton, DragGesture, WheelAction, NavAction, NavigationMap
  src/dirs.rs, dirs/tests.rs                     AppDirs, DirsError
  src/settings_file.rs, settings_file/tests.rs   SettingsFile (crate-private JSON envelope, atomic write)
  src/prefs.rs, prefs/tests.rs                   Preferences, ThemeChoice, KeymapOverrides, preferences JSON
  src/shell_mod.rs, shell_mod/tests.rs           ShellMod, ShellBus, ShellRequest, toggle_panel_command (crate-private)
  src/ui_registry.rs, ui_registry/tests.rs       UiMod, UiRegistrar, UiRegistry, UiRegistryError, Menu, PanelView, PanelViewFactory
  src/panel_context.rs                           PanelContext, PanelEffect (crate-private)
  src/labels.rs, labels/tests.rs                 command_text, shortcut_text, command_error_text, tool_error_text (crate-private)
  src/app.rs                                     ShellApp, ShellConfig, ShellError, run
  src/app/tests/mod.rs                           interface suites: startup, menus, layouts, lifecycle, toolbar, accessibility, exit
  src/app/tests/{startup,menus,layouts,lifecycle,toolbar,accessibility,exit}.rs
  src/panel_context/tests.rs                     effect queue and command menu items
  src/shell_ui_mod.rs                            ShellUiMod: built-in menu placements, toolbar items, shell panel views
  src/menu.rs                                    menu bar drawing
  src/status.rs                                  status bar
  src/document_area.rs                           DocumentAreaView (empty host, context menu)
  src/dock.rs, dock/tests.rs                     Dock, Pane, default layout, layouts file
  src/generic_panel.rs                           renderer for PanelContent
  src/editors.rs, editors/tests.rs               FieldValue, EditorEnv, ParamEdit, ParamChange, param_field
  src/properties.rs, properties/tests.rs         PropertiesView, common_params
  src/invoke.rs, invoke/tests.rs                 FileDialogs, invoke flow, ParamPrompt
  src/shortcuts.rs, shortcuts/tests.rs           egui key events to KeyChord, dispatch
  src/tool_bar.rs, tool_bar/tests.rs             tool options bar and prompt
  src/palette.rs, palette/tests.rs               PaletteEntry, fuzzy_score, palette window
  src/prefs_window.rs, prefs_window/tests.rs     preferences window and keymap editor
  src/theme.rs, theme/tests.rs                   shell_visuals, contrast_ratio
  src/recovery_ui.rs, recovery_ui/tests.rs       autosave timer, recovery dialog, recent files, session file, close and quit flows
  src/icons.rs, icons/tests.rs                   Icon, icon font registration
src/seamwright/src/main.rs                          opens the shell, hides the release console on Windows (modified)
src/seamwright/src/dialogs.rs                       NativeFileDialogs
src/seamwright/src/logging.rs, logging/tests.rs     log file under the data folder
.claude/skills/seamwright-codebase-ui/SKILL.md      interface crate skill
```

Modified elsewhere: `.claude/skills/seamwright-codebase-core/SKILL.md`, `.claude/skills/seamwright-codebase-core/skill-map.json`, `README.md`, `docs/PROVENANCE.md`, `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `Cargo.lock`.

---

### Task 1: Engine addition: shared selection, document handle numbers and the centre dock side

The canvas, the 3D view, the object list and the property panel must share one selection, and a command's enabled test sees only `&Session`. So the selection lives in the engine session, one per open document.

**Files:**
- Create: `src/seamwright-cmd/src/selection.rs`, `src/seamwright-cmd/src/selection/tests.rs`
- Modify: `src/seamwright-cmd/src/lib.rs` (module and re-export), `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/panel.rs`, `src/seamwright-cmd/src/registry/tests.rs`
- Read first: `.claude/skills/seamwright-codebase-cmd/SKILL.md`, then `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/panel.rs`, `src/seamwright-cmd/src/fixtures.rs`.

**Interfaces:**
- Consumes: `seamwright_doc::ObjectId`; `Session`, `OpenDocument`, `DocumentHandle`, `DockSide`, `PanelDef`, `Registry`, the `fixtures` module (`GeoMod`, `geo_session`, `cmd`, `pn`) and `builtin::DocumentMod`.
- Produces:
  - `pub struct Selection` with the methods in the Public interface summary. Derives `Clone`, `Debug`, `Default`, `PartialEq`, `Eq`.
  - `OpenDocument::selection(&self) -> &Selection` (a new `selection` field, empty when the document is added).
  - `Session::set_selection(&mut self, document: DocumentHandle, selection: Selection) -> bool`.
  - `DocumentHandle::raw(self) -> u64`.
  - `DockSide::Center`.
- Behaviour:
  - `set_selection` keeps, in order, only ids for which the document has an object, and returns false (changing nothing) for an unknown handle. It records no undo step.
  - `Session::run`, after the command returns (success or error), drops from every open document's selection the ids that document no longer holds.
  - `DocumentHandle::raw` returns the number the session assigned; numbers increase and are never reused within a session.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-cmd/src/selection/tests.rs`, with a documented helper `id(n: u64) -> ObjectId` (`ObjectId::from_raw(n).unwrap()`):

```rust
#[test]
fn from_ids_keeps_first_occurrences_in_order_and_the_last_is_primary() {
    let (a, b, c) = (id(1), id(2), id(3));
    let s = Selection::from_ids([b, a, b, c]);
    assert_eq!(s.ids(), &[b, a, c]);
    assert_eq!(s.primary(), Some(c));
    assert!(s.contains(a));
    assert!(!s.contains(id(4)));
    assert_eq!(s.len(), 3);
    assert!(Selection::new().is_empty());
    assert_eq!(Selection::new().primary(), None);
    assert_eq!(Selection::default(), Selection::new());
}
```

Add to `src/seamwright-cmd/src/session/tests.rs` (helpers, documented: `doc_session() -> Session` over `Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod])` with one new active document; `first_object(&Session) -> ObjectId`):

```rust
#[test]
fn set_selection_keeps_only_objects_of_that_document() {
    let mut s = doc_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None).unwrap();
    let note = first_object(&s);
    let doc = s.active().unwrap();
    assert!(s.set_selection(doc, Selection::from_ids([ObjectId::from_raw(9_999).unwrap(), note])));
    assert_eq!(s.active_document().unwrap().selection().ids(), &[note]);
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 1);
}

#[test]
fn set_selection_on_an_unknown_document_is_refused() {
    let mut s = doc_session();
    let mut other = doc_session();
    let unknown = other.add_document(other.new_editor(), None, Vec::new());
    assert!(!s.set_selection(unknown, Selection::new()));
}

#[test]
fn undo_that_removes_a_selected_object_drops_it_from_the_selection() {
    let mut s = doc_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None).unwrap();
    let doc = s.active().unwrap();
    s.set_selection(doc, Selection::from_ids([first_object(&s)]));
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None).unwrap();
    assert!(s.active_document().unwrap().selection().is_empty());
}

#[test]
fn document_handles_have_increasing_numbers() {
    let mut s = doc_session();
    let first = s.active().unwrap();
    let second = s.add_document(s.new_editor(), None, Vec::new());
    assert!(second.raw() > first.raw());
}
```

Add to `src/seamwright-cmd/src/registry/tests.rs` a documented one-off `CentreMod` (namespace `centre`, section version 1, panel `centre.view` with `default_dock: DockSide::Center` and a build returning `PanelContent { items: vec![] }`):

```rust
#[test]
fn a_panel_can_dock_in_the_centre() {
    let registry = Registry::from_mods([&CentreMod as &dyn Mod]).unwrap();
    let panel = registry.panel(&PanelId::parse("centre.view").unwrap()).unwrap();
    assert_eq!(panel.default_dock, DockSide::Center);
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `selection.rs` and the session and panel changes to the Interfaces block. Fix any `match` on `DockSide` that the new variant makes non-exhaustive by handling `Center` explicitly.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-cmd` then `git commit -m "Share one selection per document through the session" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 2: Engine addition: the set-parameter and open-recovered commands, and internal commands

The property panel needs one command that sets a parameter on many objects as one undo step, including one coordinate of a point. The recovery dialog needs a command that opens a recovered copy under its original path. Neither belongs in menus or the palette, so commands gain an `internal` flag.

**Files:**
- Modify: `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`, `src/seamwright-cmd/src/fixtures.rs`, `src/seamwright-cmd/src/registry/tests.rs` (the fixture command list), and every other test that asserts GeoMod's exact command or kind list
- Read first: `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/fixtures.rs`.

**Interfaces:**
- Consumes: Task 1; `seamwright_doc::{ParamDef, ParamSchema, ParamType, ParamName, ChoiceOption, Value, Unit, Message, QualifiedName}`; `CommandContext::{edit_active, add_document, active_editor_mut}`; `Registrar::message`, `MessageDef::new(QualifiedName, &str)`; `CommandError::Failed(Message)`; the existing open command's read path; the test fixtures `crate::fixtures::{GeoMod, msg, pn, scratch_dir}` and the `builtin/document/tests.rs` helpers `session_with_note`, `run`, `path_param` and `content`.
- Produces:
  - `CommandDef` gains `pub internal: bool` (false from `CommandDef::new`) and `pub fn internal(self) -> Self` (sets it true).
  - `builtin::CMD_SET_PARAM: &str = "seamwright.set_param"` and `builtin::CMD_OPEN_RECOVERED: &str = "seamwright.open_recovered"`, both registered by `DocumentMod` after the existing seven (`seamwright.new`, `seamwright.open`, `seamwright.save`, `seamwright.save_as`, `seamwright.close`, `seamwright.undo`, `seamwright.redo`), in that order, both internal.
  - Three `DocumentMod` messages, registered through `Registrar::message` after `seamwright.open_recovered`, in this order:
    - `seamwright.set_param_bad_name`, English `"{name} is not a parameter name"`, with argument `name: Value::Text(<the given param text>)`;
    - `seamwright.set_param_needs_length`, English `"A coordinate edit needs a length in millimetres"`;
    - `seamwright.set_param_needs_point`, English `"A coordinate edit needs a point parameter"`.
  - Fixture: `GeoMod` gains, registered after everything it already registers, kind `geo.marker` with `at: Point` default `Value::Point(DVec2::ZERO)` and `size: Number { unit: Millimetre, min: 0.0, max: 1000.0 }` default `Value::mm(10.0)`, and command `geo.add_marker` (label `"Add marker"`, no shortcut, params `at` and `size` with the same types and defaults) that inserts one marker with the given values.

| Id | Label | Params | Enabled when | Run |
|---|---|---|---|---|
| `seamwright.set_param` | `Set property` | `objects`: `RefList { kinds: [] }` required; `param`: `Text { multiline: false, max_chars: 64 }` required; `value`: `Any` required; `component`: `Choice` of `whole` ("Whole value"), `x` ("X"), `y` ("Y"), default `whole` | an active document exists | see below |
| `seamwright.open_recovered` | `Open recovered copy` | `path`: `FilePath { save: false, extensions: ["seamwright"] }` required; `original`: `FilePath { save: true, extensions: ["seamwright"] }` default `Value::Path(PathBuf::new())` | always | see below |

- **Set property:**
  - `param` must parse as a `ParamName`, else `CommandError::Failed` carrying the message `seamwright.set_param_bad_name` with the argument `name`.
  - An empty `objects` list returns `Ok(())` without calling `edit_active`, so no undo step is recorded.
  - Otherwise one `edit_active` call sets the value on every listed object in list order. Any error returns from inside the closure, so nothing is recorded.
  - `whole`: `tx.set(object, &param, value.clone())`.
  - `x` or `y`: `value` must be `Value::Number { unit: Unit::Millimetre, .. }`, else `Failed` with the message `seamwright.set_param_needs_length`. The object's current value of `param` must be `Value::Point`, else `Failed` with the message `seamwright.set_param_needs_point`. The new point replaces only that coordinate.
  - The undo label is the engine's: the message keyed by the command id.
- **Open recovered copy:** read `path` exactly as `seamwright.open` does (share one private helper with it), add the document with path `original`, or no path when `original` is empty, then call `mark_unsaved` on its editor through `active_editor_mut` (the added document is active). The loaded history is kept.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/builtin/document/tests.rs`.
  - Scratch folders come from the engine's existing `crate::fixtures::scratch_dir()`, which already follows the Scratch files rule in Global Constraints. Add no other scratch helper.
  - Change `every_document_command_and_the_native_format_register_through_the_mod` to expect the commands `[CMD_NEW, CMD_OPEN, CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE, CMD_UNDO, CMD_REDO, CMD_SET_PARAM, CMD_OPEN_RECOVERED]`, and the message keys `[CMD_NEW, CMD_OPEN, CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE, CMD_UNDO, CMD_REDO, CMD_SET_PARAM, CMD_OPEN_RECOVERED, "seamwright.set_param_bad_name", "seamwright.set_param_needs_length", "seamwright.set_param_needs_point"]`. Keep its other assertions.
  - New documented helpers: `session_with_markers(n: usize) -> (Session, Vec<ObjectId>, Document)` (a session over `DocumentMod` and `GeoMod`; runs `seamwright.new`, then `geo.add_marker` `n` times with `at = (10.0 * i, 100.0 + i)` mm; returns the ids in order and a clone of the document after the inserts); `set_params(ids: &[ObjectId], param: &str, value: Value, component: &str) -> ParamValues`; `value_of(s: &Session, id: ObjectId, param: &str) -> Value`; `undo_len(s: &Session) -> usize`.

```rust
#[test]
fn set_param_sets_every_object_in_one_undo_step() {
    let (mut s, ids, before) = session_with_markers(3);
    let steps = undo_len(&s);
    run(&mut s, CMD_SET_PARAM, set_params(&ids, "size", Value::mm(25.0), "whole")).unwrap();
    for id in &ids {
        assert_eq!(value_of(&s, *id, "size"), Value::mm(25.0));
    }
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn component_edit_keeps_each_objects_other_coordinate() {
    let (mut s, ids, before) = session_with_markers(3);
    run(&mut s, CMD_SET_PARAM, set_params(&ids, "at", Value::mm(5.0), "x")).unwrap();
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(value_of(&s, *id, "at"), Value::Point(DVec2::new(5.0, 100.0 + i as f64)));
    }
    run(&mut s, CMD_SET_PARAM, set_params(&ids, "at", Value::mm(-2.0), "y")).unwrap();
    assert_eq!(value_of(&s, ids[1], "at"), Value::Point(DVec2::new(5.0, -2.0)));
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn set_param_refuses_bad_input_and_leaves_the_document_unchanged() {
    let (mut s, ids, before) = session_with_markers(2);
    let steps = undo_len(&s);
    let bad = [
        set_params(&ids, "Not A Name", Value::mm(1.0), "whole"),
        set_params(&ids, "size", Value::mm(1.0), "x"),
        set_params(&ids, "at", Value::rad(1.0), "x"),
        set_params(&ids, "size", Value::Text("wide".into()), "whole"),
        set_params(&ids, "size", Value::mm(5000.0), "whole"),
    ];
    for params in bad {
        assert!(run(&mut s, CMD_SET_PARAM, params).is_err());
        assert_eq!(content(&s).content(), before.content());
        assert_eq!(undo_len(&s), steps);
    }
}

#[test]
fn set_param_failures_carry_registered_messages() {
    let (mut s, ids, _) = session_with_markers(1);
    let bad_name = msg("seamwright.set_param_bad_name").with_arg(pn("name"), Value::Text("Not A Name".into()));
    assert_eq!(run(&mut s, CMD_SET_PARAM, set_params(&ids, "Not A Name", Value::mm(1.0), "whole")), Err(CommandError::Failed(bad_name)));
    assert_eq!(run(&mut s, CMD_SET_PARAM, set_params(&ids, "at", Value::rad(1.0), "x")), Err(CommandError::Failed(msg("seamwright.set_param_needs_length"))));
    assert_eq!(run(&mut s, CMD_SET_PARAM, set_params(&ids, "size", Value::mm(1.0), "x")), Err(CommandError::Failed(msg("seamwright.set_param_needs_point"))));
    let registry = s.registry();
    for key in ["seamwright.set_param_bad_name", "seamwright.set_param_needs_length", "seamwright.set_param_needs_point"] {
        assert!(registry.message(&QualifiedName::parse(key).unwrap()).is_some(), "{key}");
    }
}

#[test]
fn set_param_with_no_objects_records_nothing() {
    let (mut s, _, before) = session_with_markers(1);
    let steps = undo_len(&s);
    run(&mut s, CMD_SET_PARAM, set_params(&[], "size", Value::mm(1.0), "whole")).unwrap();
    assert_eq!(undo_len(&s), steps);
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn set_param_runs_sharing_a_gesture_are_one_undo_step() {
    let (mut s, ids, before) = session_with_markers(2);
    let steps = undo_len(&s);
    let gesture = GestureId::fresh();
    for size in [11.0, 12.0, 13.0] {
        let params = set_params(&ids, "size", Value::mm(size), "whole");
        s.run(&CommandId::parse(CMD_SET_PARAM).unwrap(), &params, Some(gesture)).unwrap();
    }
    assert_eq!(undo_len(&s), steps + 1);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn open_recovered_keeps_the_original_path_and_marks_the_document_modified() {
    let (mut s, before, after) = session_with_note();
    let dir = scratch_dir();
    let copy = dir.join("doc-1.seamwright");
    let original = dir.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&copy)).unwrap();
    let params = ParamValues::from([(pn("path"), Value::Path(copy)), (pn("original"), Value::Path(original.clone()))]);
    run(&mut s, CMD_OPEN_RECOVERED, params).unwrap();
    assert_eq!(s.documents().count(), 2);
    assert_eq!(s.active_document().unwrap().path(), Some(original.as_path()));
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn open_recovered_without_an_original_has_no_path() {
    let (mut s, _, _) = session_with_note();
    let copy = scratch_dir().join("doc-1.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&copy)).unwrap();
    run(&mut s, CMD_OPEN_RECOVERED, path_param(&copy)).unwrap();
    assert_eq!(s.active_document().unwrap().path(), None);
    assert!(s.active_document().unwrap().editor().is_modified());
}

#[test]
fn only_the_two_editing_helpers_are_internal() {
    let registry = builtin_registry().unwrap();
    let internal: Vec<String> = registry.commands().filter(|c| c.internal).map(|c| c.id.to_string()).collect();
    assert_eq!(internal, [CMD_SET_PARAM, CMD_OPEN_RECOVERED]);
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** the flag, the fixture kind and command, the two commands and the three messages to the table and rules above. Update every test that lists GeoMod's commands, kinds or messages exactly, adding `geo.add_marker` and `geo.marker` last, where GeoMod now registers them.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-cmd` then `git commit -m "Add the set-parameter and open-recovered commands" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 3: Engine addition: the recovery store

Autosave must survive a crash and must not mistake a second running copy for a crash. The store is headless so scripts and tests use it without a window.

**Files:**
- Create: `src/seamwright-cmd/src/recovery.rs`, `src/seamwright-cmd/src/recovery/tests.rs`, `src/seamwright-cmd/src/retire.rs`
- Modify: `src/seamwright-cmd/src/lib.rs` (`pub mod recovery;`, the private `mod retire;`, re-exports), `src/seamwright-cmd/src/builtin/document.rs` (its private `recycle` moves to `retire.rs`), `src/seamwright-cmd/Cargo.toml` (add `serde_json` from the workspace if it is not already a dependency; `trash` is already there)
- Read first: `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/builtin/document.rs` (the temporary-file save and its `recycle` helper), `src/seamwright-cmd/src/fixtures.rs` (`scratch_dir`).

**Interfaces:**
- Consumes: Tasks 1 and 2; `Session::{documents, registry}`, `OpenDocument::{editor, path}`, `DocumentHandle::raw`, `Registry::format`, `FormatId`, `builtin::FORMAT_NATIVE`, `builtin::builtin_mods`, `seamwright_doc::WriteError`; the test fixtures `crate::fixtures::{GeoMod, scratch_dir}`.
- Produces the crate-private module `retire` with `pub(crate) fn recycle(path: &Path)`. This is the existing private `recycle` from `builtin/document.rs`, moved unchanged so the document save and the recovery store share one move to the recycle bin: two `cfg` bodies, `#[cfg(target_os = "macos")]` with a `trash::TrashContext` set to the `NsFileManager` delete method (through `trash::macos::TrashContextExtMacos`), because the crate's default Finder method needs an automation permission a headless run lacks, and `#[cfg(not(target_os = "macos"))]` with `trash::delete`. A failure is logged with `tracing::warn!` naming the path, and the caller's result does not change. The document save calls `crate::retire::recycle` where it called its own copy; its tests (`failed_save_leaves_no_temporary_file` among them) keep passing unchanged.
- Produces (module `seamwright_cmd::recovery`, re-exported at the crate root):
  - `pub const RECOVERY_FORMAT_TAG: &str = "seamwright-recovery"`, `pub const RECOVERY_FORMAT_VERSION: u32 = 1`.
  - `pub struct RecoveryStore`: `open(root: &Path) -> Result<(RecoveryStore, Vec<CrashedRun>), RecoveryError>`, `slot_dir(&self) -> &Path`, `write_modified(&mut self, session: &Session) -> Result<usize, RecoveryError>`, `close(self) -> Result<(), RecoveryError>`.
  - `pub struct CrashedRun`: `documents(&self) -> &[RecoveredDocument]`, `resolve(self) -> Result<(), RecoveryError>`.
  - `pub struct RecoveredDocument { pub file: PathBuf, pub original: Option<PathBuf> }` (`Clone`, `Debug`, `PartialEq`).
  - `pub enum RecoveryError { Io { path: PathBuf, message: String }, Write { path: PathBuf, error: WriteError }, NoNativeFormat }` (`thiserror`).
- Layout on disk, under `root`:
  - One folder per run slot, named `slot-<n>` (`n` a decimal `u64`).
  - Each slot holds `lock` (an empty file the owning run keeps exclusively locked), `recovery.json`, and `doc-<raw>.seamwright` files where `<raw>` is `DocumentHandle::raw`.
  - `recovery.json` is `{"format": "seamwright-recovery", "version": 1, "state": "running" | "closed" | "resolved", "documents": [{"file": "doc-3.seamwright", "original": "<path>" | null}]}`. `file` is relative to the slot. An `original` path that is not valid UTF-8 is written as `null`, with a `tracing::warn!`.
- Behaviour:
  - **Lock.** Open `lock` with read, write and create (no truncate) and call `std::fs::File::try_lock` (stable since Rust 1.89; Unverified: confirm with `rustc --version` and the standard library docs before relying on it, and stop and report if the toolchain is older). A slot whose lock fails with `WouldBlock` belongs to a live run or to a crashed run another process is holding; skip it entirely. The `File` is kept inside the `RecoveryStore` or `CrashedRun` that owns the slot, so dropping it releases the lock.
  - **Open.** Create `root` if needed. For each `slot-<n>` in ascending `n` whose lock is taken: a manifest that cannot be read, has a different tag, or has a version above 1 makes the slot untouchable (release its lock, `tracing::warn!`, never write to it or retire anything in it); `running` with at least one document becomes a `CrashedRun` (keeping the lock); `running` with no documents, `closed` and `resolved` are reusable, and the first one becomes this run's slot (the others release their locks). With no reusable slot, create `slot-<max + 1>` (or `slot-0`). In a reused slot, every file other than `lock` and `recovery.json` (old `doc-*.seamwright` copies and leftover `*.tmp` files) is retired with `retire::recycle`. Then write this run's manifest as `running` with no documents.
  - **Write modified.** For every document in the session whose editor `is_modified()`, in session order, write the native format (writer from `Registry::format(FORMAT_NATIVE)`, else `NoNativeFormat`; the document, `Some(history)` and the catalog) to `doc-<raw>.seamwright.tmp`, then rename it over `doc-<raw>.seamwright`. After every document is written, write the manifest listing exactly those documents the same way (`recovery.json.tmp`, then rename). On any error, retire the `.tmp` file that write left behind (when it exists, checked with `std::fs::symlink_metadata`) and return the error before the manifest is written, so the previous manifest stays valid. After the manifest is written, retire every `doc-*.seamwright` in the slot that it does not list (a document saved, closed or no longer modified). Returns the number of documents written.
  - **Close and resolve.** `close` writes the manifest with state `closed` and the documents it already lists; `resolve` writes state `resolved`, then retires the run's `doc-*.seamwright` copies. Dropping a `RecoveryStore` without `close` writes nothing, which is exactly what a crash leaves behind. Dropping a `CrashedRun` without `resolve` (the user's "decide later") retires nothing.
  - **Retiring.** Every file the store no longer needs goes to the recycle bin through `retire::recycle`, never through permanent deletion, so a copy can still be restored by hand from the recycle bin. A failure to recycle is logged and changes no result.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/recovery/tests.rs`. Scratch roots come from the engine's `crate::fixtures::scratch_dir()`; add no other scratch helper. Documented helpers: `modified_session() -> Session` (over `builtin_mods()` plus `GeoMod`; `seamwright.new`, then `geo.add_note`); `slot_names(root: &Path) -> Vec<String>` (sorted folder names starting with `slot-`); `file_names(dir: &Path) -> Vec<String>` (sorted).

```rust
#[test]
fn a_run_that_ends_without_close_is_offered_after_restart() {
    let root = scratch_dir();
    let (mut store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    let session = modified_session();
    assert_eq!(store.write_modified(&session).unwrap(), 1);
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert_eq!(crashed.len(), 1);
    let docs = crashed[0].documents();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].original, None);
    let loaded = seamwright_doc::native::read(&std::fs::read(&docs[0].file).unwrap(), session.registry().catalog()).unwrap();
    assert_eq!(loaded.document.content(), session.active_document().unwrap().editor().document().content());
    assert_eq!(loaded.history.undo_len(), 1);
}

#[test]
fn closed_and_resolved_runs_are_not_offered() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    store.close().unwrap();
    let (mut store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_store, mut crashed) = RecoveryStore::open(&root).unwrap();
    crashed.remove(0).resolve().unwrap();
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

#[test]
fn live_run_is_not_reported_as_crashed() {
    let root = scratch_dir();
    let (mut first, _) = RecoveryStore::open(&root).unwrap();
    first.write_modified(&modified_session()).unwrap();
    let manifest = std::fs::read(first.slot_dir().join("recovery.json")).unwrap();
    let (second, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    assert_ne!(second.slot_dir(), first.slot_dir());
    second.close().unwrap();
    assert_eq!(std::fs::read(first.slot_dir().join("recovery.json")).unwrap(), manifest);
}

#[test]
fn a_crashed_run_awaiting_an_answer_is_not_offered_twice() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_second, held) = RecoveryStore::open(&root).unwrap();
    assert_eq!(held.len(), 1);
    let (_third, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

#[test]
fn saved_documents_leave_the_manifest() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    let mut session = modified_session();
    store.write_modified(&session).unwrap();
    let path = scratch_dir().join("front.seamwright");
    session.run(&CommandId::parse(CMD_SAVE_AS).unwrap(), &ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path))]), None).unwrap();
    assert_eq!(store.write_modified(&session).unwrap(), 0);
    assert!(file_names(store.slot_dir()).iter().all(|n| !n.starts_with("doc-")), "{:?}", file_names(store.slot_dir()));
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
}

#[test]
fn resolving_a_crashed_run_retires_its_copies() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    drop(store);
    let (_store, mut crashed) = RecoveryStore::open(&root).unwrap();
    let copy = crashed[0].documents()[0].file.clone();
    assert!(copy.is_file());
    crashed.remove(0).resolve().unwrap();
    assert!(!copy.exists());
}

#[test]
fn a_reused_slot_keeps_only_its_lock_and_manifest() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    std::fs::write(store.slot_dir().join("doc-99.seamwright.tmp"), b"left over").unwrap();
    store.close().unwrap();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    assert_eq!(file_names(store.slot_dir()), ["lock", "recovery.json"]);
}

#[test]
fn the_original_path_of_a_changed_saved_document_is_recorded() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    let mut session = modified_session();
    let path = scratch_dir().join("front.seamwright");
    session.run(&CommandId::parse(CMD_SAVE_AS).unwrap(), &ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path.clone()))]), None).unwrap();
    session.run(&CommandId::parse("geo.add_note").unwrap(), &ParamValues::new(), None).unwrap();
    store.write_modified(&session).unwrap();
    drop(store);
    let (_store, crashed) = RecoveryStore::open(&root).unwrap();
    assert_eq!(crashed[0].documents()[0].original, Some(path));
}

#[test]
fn slots_are_reused_after_a_clean_close() {
    let root = scratch_dir();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    let slot = store.slot_dir().to_path_buf();
    store.close().unwrap();
    let (store, _) = RecoveryStore::open(&root).unwrap();
    assert_eq!(store.slot_dir(), slot.as_path());
    assert_eq!(slot_names(&root), ["slot-0"]);
}

#[test]
fn an_unreadable_manifest_is_left_alone() {
    let root = scratch_dir();
    std::fs::create_dir_all(root.join("slot-0")).unwrap();
    std::fs::write(root.join("slot-0").join("recovery.json"), b"not json").unwrap();
    let (store, crashed) = RecoveryStore::open(&root).unwrap();
    assert!(crashed.is_empty());
    assert_ne!(store.slot_dir(), root.join("slot-0").as_path());
    assert_eq!(std::fs::read(root.join("slot-0").join("recovery.json")).unwrap(), b"not json");
}

#[test]
fn a_written_slot_holds_no_temporary_files() {
    let root = scratch_dir();
    let (mut store, _) = RecoveryStore::open(&root).unwrap();
    store.write_modified(&modified_session()).unwrap();
    let names = file_names(store.slot_dir());
    assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
    assert!(names.contains(&"recovery.json".to_string()));
    assert!(names.contains(&"lock".to_string()));
}
```
The retiring tests move the test's own scratch files to the recycle bin of the machine running them, as the engine's failed-save test already does.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd recovery`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `retire.rs` (moving `recycle` out of `builtin/document.rs`) and `recovery.rs` to the Interfaces block. Read and write the manifest as `serde_json::Value`; reject a manifest whose shape differs from the layout above as unreadable.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS, on a second run as well (the scratch folders are fresh each run), including every existing `builtin` test. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-cmd Cargo.lock` then `git commit -m "Add a recovery store that tells crashed runs from live ones" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 4: Interface crate skill and the string catalogue

Every user-visible string goes through a catalogue so the interface can be translated, and a test fails when a key is missing. This is the first work in `seamwright-ui`, so its codebase skill starts here.

**Files:**
- Create: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/src/strings/tests.rs`, `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Modify: `src/seamwright-ui/Cargo.toml` (add `serde_json`, `thiserror`, `tracing` from the workspace), `src/seamwright-ui/src/lib.rs`, `Cargo.toml` (workspace dependency entries only if missing), `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map row)
- Read first: `.claude/skills/seamwright-codebase-core/SKILL.md` (section `## Creating a domain skill`), `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-cmd/src/lib.rs`.

**Interfaces:**
- Consumes: `seamwright_cmd::{Registry, CommandDef, ToolDef, PanelDef, FormatDef, MessageDef, CommandId, ToolId, builtin::builtin_registry}` (`Registry::messages()` lists every `MessageDef`, command labels included), `seamwright_doc::{KindSchema, KindId, ParamDef, ChoiceOption, Namespace, ParamType, QualifiedName}`.
- Produces the Strings items of the Public interface summary, with these rules:
  - **`Text`.** Declared through one private `macro_rules! define_texts` whose rows are `$(#[doc = $doc:literal])* $variant:ident => $key:literal`. The macro emits the enum (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`, `Hash`), `pub const ALL: &'static [Text]` in declaration order, and `pub fn key(self) -> &'static str`, so `ALL` cannot miss a variant. Keys are dotted lower-case names, `<area>.<name>`.
  - **First variants:** `AppTitle => "app.title"` ("Seamwright"), `DocumentUntitled => "document.untitled"` ("Untitled"), `DocumentModified => "document.modified"` ("{title} (modified)").
  - **Table file.** `{"language": "en", "name": "English", "strings": {"<key>": "<text>", ...}}`. `StringTable::parse` returns `Json` for invalid JSON and `Shape` for any other shape (a missing field, a non-string value). `builtin_tables` parses `include_str!("../strings/en.json")`.
  - **`Strings::new`.** Needs exactly one table per language (`DuplicateLanguage`) and one with language `en` (`MissingEnglish`). An unknown starting language selects English with a `tracing::warn!`.
  - **Lookup order:** the active table, then the English table, then the fallback: the key itself for `text`, the mod's own label for registry items, the namespace text for `namespace_label`.
  - **Derived keys:** `command.<id>`, `tool.<id>`, `panel.<id>`, `kind.<id>`, `format.<id>`, `namespace.<namespace>`, `param.<owner>.<owner id>.<param>` and `choice.<owner>.<owner id>.<param>.<option id>`, where `<owner>` is `kind`, `command` or `tool` from `SchemaOwner`. A registered message (`Registry::messages()`) whose key is not a command id has the key `message.<key>`. A message whose key is a command id has no key of its own: it is translated through `command.<id>`, so a translator sees each command label once. `Strings::message`, which reads these keys, arrives in Task 5 with the display units it needs for arguments.
  - **`format`.** Replaces each `{name}` whose name is in `args` with its value, scanning the template once, so a value containing braces is never expanded again. A placeholder with no argument stays as written.
  - **`set_language`.** Returns false and changes nothing for a language with no table. The next lookup uses the new language, so a switch applies without a restart.
- `en.json` holds every `Text` key and every derived key of `builtin_registry()`: the nine `seamwright.*` commands (`new`, `open`, `save`, `save_as`, `close`, `undo`, `redo`, `set_param`, `open_recovered`) and their parameters (`close`'s `discard` among them), the `component` choice options, the three `message.seamwright.set_param_*` messages, the native format, and the `seamwright` namespace. Use the registry's own English labels and message texts as the text, placeholders included.

- [ ] **Step 1: Write the skill.** Create `.claude/skills/seamwright-codebase-ui/SKILL.md` by the core skill's procedure.
  - Frontmatter: `name: seamwright-codebase-ui`; a `description` saying to load it before reading, planning, implementing or reviewing code under `src/seamwright-ui/` or `src/seamwright/`, or code that adds panels, menus, strings or preferences.
  - **Seams:** the interface changes documents only through `Session::run`; strings come from `Strings`.
  - **Invariants:** no user-visible literal outside `strings/en.json`; every `Text` key and built-in registry key is in every table.
  - **Gotchas:** the banned literal shapes in Global Constraints, and that an honest literal which trips the comment scan gets a proposed entry in `.claude/comment-scan-allowlist.toml` rather than a reworded or assembled string; a message keyed by a command id is translated through the command's `command.<id>` key.
  - A heading `## Toolkit notes` with the line `Filled in when the toolkit crates are added.`
  - Add `"src/seamwright-ui/": "seamwright-codebase-ui"` and `"src/seamwright/": "seamwright-codebase-ui"` to `skill-map.json`. In the core skill's crate map, set the `seamwright-ui` row's state to `string catalogue` and its owner to `seamwright-codebase-ui`, and the `seamwright` row's owner to `seamwright-codebase-ui`.
- [ ] **Step 2: Write the failing tests** in `src/seamwright-ui/src/strings/tests.rs`. Documented helpers:
  - `english() -> Strings` (`Strings::new(builtin_tables().unwrap(), "en").unwrap()`);
  - `table(json: &str) -> StringTable`;
  - `registry_keys(registry: &Registry) -> Vec<String>`, which lists every derived key of every command, tool, panel, kind, format and namespace, their parameters and choice options, and the `message.<key>` key of every registered message whose key is not a command id;
  - a documented one-off mod `LoneMod` (namespace `lone`) with section version 1, kind `lone.thing` (label `"Thing"`) holding `size: Number { unit: Millimetre, min: 0.0, max: 10.0 }` (label `"Size"`, default 1 mm) and `shade: Choice` with option `dark` (`"Dark"`), and command `lone.wave` (label `"Wave"`).

```rust
#[test]
fn every_text_key_exists_in_every_table() {
    for t in builtin_tables().unwrap() {
        for text in Text::ALL {
            assert!(t.get(text.key()).is_some(), "{} lacks {}", t.language(), text.key());
        }
    }
}

#[test]
fn every_builtin_registry_name_has_a_key_in_every_table() {
    let registry = builtin_registry().unwrap();
    for t in builtin_tables().unwrap() {
        for key in registry_keys(&registry) {
            assert!(t.get(&key).is_some(), "{} lacks {key}", t.language());
        }
    }
}

#[test]
fn the_english_table_has_no_unused_keys() {
    let used: BTreeSet<String> = Text::ALL.iter().map(|t| t.key().to_string()).chain(registry_keys(&builtin_registry().unwrap())).collect();
    let en = builtin_tables().unwrap().into_iter().find(|t| t.language() == "en").unwrap();
    let unused: Vec<&str> = en.keys().filter(|k| !used.contains(*k)).collect();
    assert!(unused.is_empty(), "{unused:?}");
}

#[test]
fn text_keys_are_distinct_dotted_names() {
    let keys: BTreeSet<&str> = Text::ALL.iter().map(|t| t.key()).collect();
    assert_eq!(keys.len(), Text::ALL.len());
    for key in keys {
        let parts: Vec<&str> = key.split('.').collect();
        assert!(parts.len() >= 2, "{key}");
        for part in parts {
            assert!(part.starts_with(|c: char| c.is_ascii_lowercase()), "{key}");
            assert!(part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{key}");
        }
    }
}

#[test]
fn switching_language_applies_to_the_next_lookup_and_falls_back_to_english() {
    let mut tables = builtin_tables().unwrap();
    tables.push(table(r#"{"language":"xx","name":"Test language","strings":{"app.title":"Xapp"}}"#));
    let mut s = Strings::new(tables, "en").unwrap();
    assert_eq!(s.text(Text::AppTitle), "Seamwright");
    assert!(s.set_language("xx"));
    assert_eq!(s.text(Text::AppTitle), "Xapp");
    assert_eq!(s.text(Text::DocumentUntitled), "Untitled");
    assert!(!s.set_language("zz"));
    assert_eq!(s.language(), "xx");
    assert_eq!(s.languages(), [("en".to_string(), "English".to_string()), ("xx".to_string(), "Test language".to_string())]);
}

#[test]
fn format_fills_named_placeholders_once() {
    let s = english();
    assert_eq!(s.format(Text::DocumentModified, &[("title", "Skirt")]), "Skirt (modified)");
    assert_eq!(s.format(Text::DocumentModified, &[("title", "{title}")]), "{title} (modified)");
    assert_eq!(s.format(Text::DocumentModified, &[]), "{title} (modified)");
}

#[test]
fn registry_names_use_the_table_then_the_mod_label() {
    let s = english();
    let builtin = builtin_registry().unwrap();
    assert_eq!(s.command_label(builtin.command(&CommandId::parse("seamwright.save").unwrap()).unwrap()), "Save");
    let lone = Registry::from_mods([&LoneMod as &dyn Mod]).unwrap();
    let wave = lone.command(&CommandId::parse("lone.wave").unwrap()).unwrap();
    assert_eq!(s.command_label(wave), "Wave");
    let kind = lone.catalog().kind(&KindId::parse("lone.thing").unwrap()).unwrap();
    assert_eq!(s.kind_label(kind), "Thing");
    let size = kind.params.get(&ParamName::new("size").unwrap()).unwrap();
    assert_eq!(s.param_label(SchemaOwner::Kind(&kind.id), size), "Size");
    let shade = kind.params.get(&ParamName::new("shade").unwrap()).unwrap();
    let ParamType::Choice { options } = &shade.ty else { panic!("shade is a choice") };
    assert_eq!(s.choice_label(SchemaOwner::Kind(&kind.id), shade, &options[0]), "Dark");
    assert_eq!(s.namespace_label(&Namespace::new("lone").unwrap()), "lone");
}

#[test]
fn a_key_missing_everywhere_shows_the_key() {
    let s = Strings::new(vec![table(r#"{"language":"en","name":"English","strings":{}}"#)], "en").unwrap();
    assert_eq!(s.text(Text::AppTitle), "app.title");
}

#[test]
fn malformed_tables_and_table_sets_are_refused() {
    assert!(matches!(StringTable::parse("{"), Err(StringsError::Json { .. })));
    assert!(matches!(StringTable::parse("[]"), Err(StringsError::Shape { .. })));
    assert!(matches!(StringTable::parse(r#"{"language":"en","name":"English"}"#), Err(StringsError::Shape { .. })));
    assert!(matches!(StringTable::parse(r#"{"language":"en","name":"English","strings":{"a.b":1}}"#), Err(StringsError::Shape { .. })));
    let xx = || table(r#"{"language":"xx","name":"X","strings":{}}"#);
    assert_eq!(Strings::new(vec![xx()], "xx").err(), Some(StringsError::MissingEnglish));
    let mut twice = builtin_tables().unwrap();
    twice.extend(builtin_tables().unwrap());
    assert_eq!(Strings::new(twice, "en").err(), Some(StringsError::DuplicateLanguage("en".into())));
    assert_eq!(Strings::new(builtin_tables().unwrap(), "zz").unwrap().language(), "en");
}
```
- [ ] **Step 3: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** `strings.rs` and `en.json` to the Interfaces block. `StringsError` derives `PartialEq` and uses `thiserror`.
- [ ] **Step 5: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Measure the skill.** Run `wc -c .claude/skills/seamwright-codebase-ui/SKILL.md`. Expected: under 20000.
- [ ] **Step 7: Run** `pnpm lint:settings-privacy` and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src/seamwright-ui Cargo.toml Cargo.lock .claude/skills` then `git commit -m "Add the interface string catalogue and its codebase skill" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 5: Display units, navigation mapping, per-user folders, settings files, preferences and engine message rendering

Preferences, layouts, recent files and the session are small JSON files in per-user folders. A damaged file must never cost the user the file itself.

**Files:**
- Create: `src/seamwright-ui/src/units.rs`, `src/seamwright-ui/src/units/tests.rs`, `src/seamwright-ui/src/navigation.rs`, `src/seamwright-ui/src/navigation/tests.rs`, `src/seamwright-ui/src/dirs.rs`, `src/seamwright-ui/src/dirs/tests.rs`, `src/seamwright-ui/src/settings_file.rs`, `src/seamwright-ui/src/settings_file/tests.rs`, `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/fixtures.rs`
- Modify: `src/seamwright-ui/Cargo.toml` (add `glam = { workspace = true }`, for `DVec2` point values; later tasks use it too), `src/seamwright-ui/src/lib.rs` (modules, re-exports, `#[cfg(test)] mod fixtures;`), `src/seamwright-ui/src/strings.rs` (`Strings::message` and new `Text` rows), `src/seamwright-ui/src/strings/tests.rs`, `src/seamwright-ui/strings/en.json`

**Interfaces:**
- Consumes: Task 4; `seamwright_cmd::{Platform, Key, KeyChord, Modifiers, Keymap, Action, Registry, CommandId, ToolId, Mod, Registrar, MessageDef}`, `seamwright_doc::{Unit, Message, Value, ObjectId, QualifiedName}`. `Modifiers` is `{ command, control, alt, shift }`; `Keymap::from_registry(&Registry, Platform) -> (Keymap, Vec<KeymapConflict>)` builds a keymap for one platform and normalizes every chord it is given.
- Produces:
  - The Units and navigation items of the Public interface summary. `LengthUnit` and `AngleUnit` also have `ALL: [Self; N]`, `id(self) -> &'static str` (`mm`, `cm`, `in`; `deg`, `rad`) and `from_id(&str) -> Option<Self>`. `NavAction` has `ALL: [NavAction; 3]` (`Pan`, `Zoom`, `Orbit`).
  - `DisplayUnits` conversions: cm is mm / 10, inch is mm / 25.4, degree is radian * 180 / π. Decimals: mm 2, cm 3, inch 4, degree 2, radian 4, dimensionless 3. Suffixes: `mm`, `cm`, `in`, `°`, `rad`, and `""` for dimensionless.
  - Crate-private `pub(crate) fn display_number(units: &DisplayUnits, unit: Unit, value: f64) -> String` in `units.rs`: `to_display(unit, value)` with `decimals(unit)` places, then a space and the suffix, or no space when the suffix is empty. The field editors (Task 9) and message arguments share it, so a number reads the same everywhere.
  - `Strings::message(&self, registry: &Registry, message: &Message, units: &DisplayUnits) -> String`:
    - **Template.** When the message key names a registered command (`registry.command(&CommandId::parse(&key.to_string()))`), the template is `command_label` of that command. Otherwise it is `message.<key>` in the active table, then in the English table, then `registry.message(key)`'s `english`, then the key text itself.
    - **Arguments.** Each `{name}` whose name is an argument is replaced with the argument's text, scanning the template once like `format` (share one private helper with it); a placeholder with no argument stays as written. Argument text: `Number { value, unit }` gives `display_number`; `Point(p)` gives `display_number` of x and of y in millimetres joined by `", "`; `Int(i)` its decimal digits; `Text(s)` and `Choice(s)` the string; `Path(p)` `p.display()`; `Bool` `Text::ValueYes` or `Text::ValueNo`; `Ref(Some(id))` `#` and the id; `Ref(None)` `Text::FieldNone`; `RefList(ids)` `Text::FieldItems` with `count`; `Blob(b)` `Text::FieldBytes` with `count` (bytes).
  - `NavigationMap::default()`: pan `Middle` with no modifiers, orbit `Middle` with Shift, zoom `None`, wheel `Zoom`. `conflicts` returns each pair of actions, in `NavAction::ALL` order, whose gestures are both set and equal.
  - `AppDirs` (`Clone`, `Debug`, `PartialEq`) and `DirsError` (`Debug`, `PartialEq`, `thiserror`) as in the Public interface summary. A variable that is unset, empty or not an absolute path counts as missing.
    - `Windows`: config `APPDATA/Seamwright`, data `LOCALAPPDATA/Seamwright`.
    - `MacOs`: both `HOME/Library/Application Support/Seamwright`.
    - `Linux`: config `XDG_CONFIG_HOME/seamwright`, else `HOME/.config/seamwright`; data `XDG_DATA_HOME/seamwright`, else `HOME/.local/share/seamwright`.
    - `Missing` names the first variable that was needed and missing: `"APPDATA"`, `"LOCALAPPDATA"` or `"HOME"`.
    - `resolve()` calls `from_env(Platform::current(), |name| std::env::var_os(name))`. `at(root)` gives `root/config` and `root/data`.
  - Crate-private `settings_file` module:
    - `pub(crate) const MAX_SETTINGS_BYTES: u64 = 1 << 20` (1 MiB) and `pub(crate) const SETTINGS_VERSION: u32 = 1`.
    - `pub(crate) struct SettingsFile` with `new(path: PathBuf, tag: &'static str) -> SettingsFile`, `path(&self) -> &Path` and `is_writable(&self) -> bool`.
    - `load<T>(&mut self, parse: impl FnOnce(&serde_json::Map<String, serde_json::Value>) -> Result<T, String>) -> SettingsLoad<T>`.
    - `save(&self, body: serde_json::Map<String, serde_json::Value>) -> Result<bool, SettingsError>`.
    - `pub(crate) enum SettingsLoad<T> { Missing, Loaded(T), Unusable { message: String } }`.
    - `pub(crate) enum SettingsError { Io { path: PathBuf, message: String } }`.
  - Settings file rules:
    - **Unusable.** A file larger than `MAX_SETTINGS_BYTES` (checked from metadata before reading), not a JSON object, with a `format` other than `tag`, with a `version` that is not a number from 1 to `SETTINGS_VERSION`, or refused by `parse`. The file becomes not writable, so `save` returns `Ok(false)` without touching it for the rest of the run.
    - **Save.** Writes `{"format": tag, "version": 1}` plus the body's fields, pretty-printed. It creates the parent folders, writes `<name>.tmp` beside the file, and renames it over the file.
  - `Preferences`, `ThemeChoice` (`System`, `Light`, `Dark`) and `KeymapOverrides` as in the Public interface summary, all `Clone`, `Debug`, `PartialEq`, with `Default` (`System`, `"en"`, default units, empty overrides, default navigation).
    - `KeymapOverrides::diff(defaults: &Keymap, current: &Keymap) -> KeymapOverrides`: `bound` lists each chord of `current` whose action differs from `defaults` or is absent there; `unbound` lists each chord of `defaults` absent from `current`. Both are in chord order.
    - `KeymapOverrides::apply(&self, keymap: &mut Keymap, registry: &Registry)`: unbinds every `unbound` chord, then binds every `bound` pair whose command or tool is registered. A pair naming an unregistered action is skipped with a `tracing::warn!`.
    - `KeymapOverrides::is_empty(&self) -> bool`.
  - Crate-private `prefs::to_json(&Preferences) -> serde_json::Map<String, serde_json::Value>` and `prefs::from_json(&serde_json::Map<String, serde_json::Value>) -> Result<Preferences, String>`. `pub(crate) const PREFERENCES_FILE: &str = "preferences.json"`, `pub(crate) const PREFERENCES_TAG: &str = "seamwright-preferences"`. The body shape is fixed:

```json
{
  "theme": "system",
  "language": "en",
  "units": { "length": "mm", "angle": "deg" },
  "keymap": { "bound": [{ "chord": "Mod+K", "action": "command:seamwright.new" }], "unbound": ["Mod+S"] },
  "navigation": {
    "pan": { "button": "middle", "command": false, "control": false, "alt": false, "shift": false, "held_key": null },
    "zoom": null,
    "orbit": { "button": "middle", "command": false, "control": false, "alt": false, "shift": true, "held_key": null },
    "wheel": "zoom"
  }
}
```

  The four modifier fields are the four fields of `Modifiers`. Themes are `system`, `light` and `dark`. Buttons are `primary`, `middle` and `secondary`. Wheel actions are `zoom` and `pan`. A chord is `KeyChord`'s canonical text. `held_key` is the canonical text of a chord with that key and no modifiers, or `null`. An action is `command:<id>` or `tool:<id>`. Any other value makes `from_json` return an error that names the field.
  - `KeymapOverrides` holds chords as the keymap stores them, normalized for the keymap's platform, and `apply` binds through `Keymap::bind`, which normalizes again.
- New `Text` rows (key, English): `ValueYes` `value.yes` "Yes"; `ValueNo` `value.no` "No"; `FieldNone` `field.none` "None"; `FieldItems` `field.items` "{count} items"; `FieldBytes` `field.bytes` "{count} bytes". Task 9's read-only field editors reuse the last three.
- Test fixtures, in `src/seamwright-ui/src/fixtures.rs` (each documented): `scratch_dir() -> PathBuf` (the Scratch files rule, with the folder prefix `seamwright-ui`). It cannot reuse the engine's fixture of the same name, which is compiled only for `seamwright-cmd`'s own tests.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/units/tests.rs`:

```rust
#[test]
fn lengths_and_angles_convert_between_display_and_stored_units() {
    let inch = DisplayUnits { length: LengthUnit::Inch, angle: AngleUnit::Degree };
    assert_eq!(inch.to_display(Unit::Millimetre, 25.4), 1.0);
    assert_eq!(inch.from_display(Unit::Millimetre, 2.0), 50.8);
    let cm = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Radian };
    assert_eq!(cm.to_display(Unit::Millimetre, 123.0), 12.3);
    assert_eq!(cm.to_display(Unit::Radian, 1.5), 1.5);
    assert!((inch.to_display(Unit::Radian, std::f64::consts::PI) - 180.0).abs() < 1e-12);
    assert!((inch.from_display(Unit::Radian, 90.0) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(inch.to_display(Unit::Dimensionless, 0.5), 0.5);
}

#[test]
fn a_round_trip_through_display_units_keeps_the_stored_value() {
    for length in LengthUnit::ALL {
        let u = DisplayUnits { length, angle: AngleUnit::Degree };
        for v in [0.1, 12.345678, 999.9] {
            assert!((u.from_display(Unit::Millimetre, u.to_display(Unit::Millimetre, v)) - v).abs() < 1e-9);
        }
    }
}

#[test]
fn decimals_suffixes_and_ids_follow_the_unit() {
    let mm = DisplayUnits::default();
    assert_eq!((mm.decimals(Unit::Millimetre), mm.suffix(Unit::Millimetre)), (2, "mm"));
    assert_eq!((mm.decimals(Unit::Radian), mm.suffix(Unit::Radian)), (2, "°"));
    assert_eq!((mm.decimals(Unit::Dimensionless), mm.suffix(Unit::Dimensionless)), (3, ""));
    let other = DisplayUnits { length: LengthUnit::Inch, angle: AngleUnit::Radian };
    assert_eq!((other.decimals(Unit::Millimetre), other.suffix(Unit::Millimetre)), (4, "in"));
    assert_eq!((other.decimals(Unit::Radian), other.suffix(Unit::Radian)), (4, "rad"));
    for unit in LengthUnit::ALL {
        assert_eq!(LengthUnit::from_id(unit.id()), Some(unit));
    }
    assert_eq!(AngleUnit::from_id("grad"), None);
}

#[test]
fn display_number_shows_decimals_and_suffix() {
    let cm = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
    assert_eq!(display_number(&cm, Unit::Millimetre, 123.4), "12.340 cm");
    assert_eq!(display_number(&cm, Unit::Radian, std::f64::consts::PI), "180.00 °");
    assert_eq!(display_number(&cm, Unit::Dimensionless, 0.5), "0.500");
}
```

Add to `src/seamwright-ui/src/strings/tests.rs` a documented one-off mod `SayMod` (namespace `say`): command `say.wave` (label `"Wave"`) and messages `say.sized` (English `"Width {width} at {at}, {count} times, closed {closed}"`) and `say.plain` (English `"Nothing to fill: {missing}"`). Helper `say_registry() -> Registry` is `Registry::from_mods([&SayMod as &dyn Mod]).unwrap()`, and `say(key: &str) -> Message` is `Message::parse(key).unwrap()`.

```rust
#[test]
fn messages_use_the_registered_english_and_fill_arguments_in_display_units() {
    let s = english();
    let registry = say_registry();
    let cm = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
    let m = say("say.sized")
        .with_arg(ParamName::new("width").unwrap(), Value::mm(25.0))
        .with_arg(ParamName::new("at").unwrap(), Value::Point(DVec2::new(10.0, 20.0)))
        .with_arg(ParamName::new("count").unwrap(), Value::Int(3))
        .with_arg(ParamName::new("closed").unwrap(), Value::Bool(true));
    assert_eq!(s.message(&registry, &m, &cm), "Width 2.500 cm at 1.000 cm, 2.000 cm, 3 times, closed Yes");
    assert_eq!(s.message(&registry, &say("say.plain"), &cm), "Nothing to fill: {missing}");
    assert_eq!(s.message(&registry, &say("say.absent"), &cm), "say.absent");
}

#[test]
fn a_message_keyed_by_a_command_reads_the_command_label() {
    let mut tables = builtin_tables().unwrap();
    tables.push(table(r#"{"language":"xx","name":"Test language","strings":{"command.say.wave":"Xwave","message.say.plain":"Xplain"}}"#));
    let mut s = Strings::new(tables, "en").unwrap();
    let registry = say_registry();
    let units = DisplayUnits::default();
    assert_eq!(s.message(&registry, &say("say.wave"), &units), "Wave");
    assert!(s.set_language("xx"));
    assert_eq!(s.message(&registry, &say("say.wave"), &units), "Xwave");
    assert_eq!(s.message(&registry, &say("say.plain"), &units), "Xplain");
}
```

`src/seamwright-ui/src/navigation/tests.rs`:

```rust
#[test]
fn defaults_pan_with_the_middle_button_and_orbit_with_shift() {
    let n = NavigationMap::default();
    assert_eq!(n.pan, Some(DragGesture { button: PointerButton::Middle, modifiers: Modifiers::default(), held_key: None }));
    let shift = Modifiers { shift: true, ..Modifiers::default() };
    assert_eq!(n.orbit, Some(DragGesture { button: PointerButton::Middle, modifiers: shift, held_key: None }));
    assert_eq!(n.zoom, None);
    assert_eq!(n.wheel, WheelAction::Zoom);
    assert!(n.conflicts().is_empty());
}

#[test]
fn equal_gestures_are_reported_as_conflicts() {
    let mut n = NavigationMap::default();
    n.set_gesture(NavAction::Orbit, n.pan);
    assert_eq!(n.gesture(NavAction::Orbit), n.gesture(NavAction::Pan));
    assert_eq!(n.conflicts(), [(NavAction::Pan, NavAction::Orbit)]);
    n.set_gesture(NavAction::Zoom, n.pan);
    assert_eq!(n.conflicts(), [(NavAction::Pan, NavAction::Zoom), (NavAction::Pan, NavAction::Orbit), (NavAction::Zoom, NavAction::Orbit)]);
}
```

`src/seamwright-ui/src/dirs/tests.rs` (documented helper `env(pairs: Vec<(&'static str, PathBuf)>) -> impl Fn(&str) -> Option<OsString>`):

```rust
#[test]
fn windows_keeps_config_roaming_and_data_local() {
    let base = scratch_dir();
    let dirs = AppDirs::from_env(Platform::Windows, env(vec![("APPDATA", base.join("roaming")), ("LOCALAPPDATA", base.join("local"))])).unwrap();
    assert_eq!(dirs.config, base.join("roaming").join("Seamwright"));
    assert_eq!(dirs.data, base.join("local").join("Seamwright"));
}

#[test]
fn macos_uses_application_support_for_both() {
    let home = scratch_dir();
    let dirs = AppDirs::from_env(Platform::MacOs, env(vec![("HOME", home.clone())])).unwrap();
    let expected = home.join("Library").join("Application Support").join("Seamwright");
    assert_eq!((dirs.config, dirs.data), (expected.clone(), expected));
}

#[test]
fn linux_prefers_absolute_xdg_folders_and_falls_back_to_home() {
    let home = scratch_dir();
    let dirs = AppDirs::from_env(Platform::Linux, env(vec![("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join("cfg")), ("XDG_DATA_HOME", home.join("dat"))])).unwrap();
    assert_eq!((dirs.config, dirs.data), (home.join("cfg").join("seamwright"), home.join("dat").join("seamwright")));
    let dirs = AppDirs::from_env(Platform::Linux, env(vec![("HOME", home.clone()), ("XDG_CONFIG_HOME", PathBuf::from("relative"))])).unwrap();
    assert_eq!(dirs.config, home.join(".config").join("seamwright"));
    assert_eq!(dirs.data, home.join(".local").join("share").join("seamwright"));
}

#[test]
fn a_missing_variable_is_named() {
    assert_eq!(AppDirs::from_env(Platform::Windows, env(vec![])).err(), Some(DirsError::Missing("APPDATA")));
    assert_eq!(AppDirs::from_env(Platform::Linux, env(vec![])).err(), Some(DirsError::Missing("HOME")));
}

#[test]
fn at_places_both_folders_under_one_root() {
    let root = scratch_dir();
    assert_eq!(AppDirs::at(&root), AppDirs { config: root.join("config"), data: root.join("data") });
}
```

`src/seamwright-ui/src/settings_file/tests.rs`:

```rust
#[test]
fn saved_settings_load_back_and_a_missing_file_is_writable() {
    let path = scratch_dir().join("nested").join("settings.json");
    let mut file = SettingsFile::new(path.clone(), "seamwright-test");
    assert!(matches!(file.load(|_| Ok(())), SettingsLoad::Missing));
    let body = serde_json::json!({ "colour": "red" }).as_object().unwrap().clone();
    assert_eq!(file.save(body).unwrap(), true);
    let loaded = file.load(|m| m.get("colour").and_then(|v| v.as_str()).map(str::to_string).ok_or("colour".to_string()));
    assert!(matches!(loaded, SettingsLoad::Loaded(ref c) if c == "red"));
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["settings.json"]);
}

#[test]
fn unreadable_file_is_kept_and_never_overwritten() {
    let cases: Vec<Vec<u8>> = vec![
        b"{not json".to_vec(),
        br#"["a list"]"#.to_vec(),
        br#"{"format":"seamwright-test","version":2}"#.to_vec(),
        br#"{"format":"other","version":1}"#.to_vec(),
        vec![b' '; (MAX_SETTINGS_BYTES + 1) as usize],
    ];
    for bytes in cases {
        let path = scratch_dir().join("settings.json");
        std::fs::write(&path, &bytes).unwrap();
        let mut file = SettingsFile::new(path.clone(), "seamwright-test");
        assert!(matches!(file.load(|_| Ok(())), SettingsLoad::Unusable { .. }));
        assert!(!file.is_writable());
        assert_eq!(file.save(serde_json::Map::new()).unwrap(), false);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn a_body_the_parser_refuses_makes_the_file_unusable() {
    let path = scratch_dir().join("settings.json");
    std::fs::write(&path, br#"{"format":"seamwright-test","version":1,"colour":5}"#).unwrap();
    let mut file = SettingsFile::new(path, "seamwright-test");
    assert!(matches!(file.load(|_| Err::<(), _>("colour".to_string())), SettingsLoad::Unusable { ref message } if message.contains("colour")));
    assert!(!file.is_writable());
}
```

`src/seamwright-ui/src/prefs/tests.rs` (documented helpers `chord(&str) -> KeyChord`, `command(&str) -> Action`):

```rust
#[test]
fn preferences_round_trip_through_json() {
    let mut p = Preferences::default();
    p.theme = ThemeChoice::Dark;
    p.language = "xx".into();
    p.units = DisplayUnits { length: LengthUnit::Inch, angle: AngleUnit::Radian };
    p.keymap = KeymapOverrides { bound: vec![(chord("Mod+K"), command("seamwright.new"))], unbound: vec![chord("Mod+S")] };
    p.navigation.zoom = Some(DragGesture { button: PointerButton::Primary, modifiers: Modifiers { alt: true, ..Modifiers::default() }, held_key: Some(Key::Space) });
    p.navigation.wheel = WheelAction::Pan;
    assert_eq!(from_json(&to_json(&p)), Ok(p));
}

#[test]
fn the_default_body_has_the_documented_shape() {
    let expected = serde_json::json!({
        "theme": "system", "language": "en",
        "units": { "length": "mm", "angle": "deg" },
        "keymap": { "bound": [], "unbound": [] },
        "navigation": {
            "pan": { "button": "middle", "command": false, "control": false, "alt": false, "shift": false, "held_key": null },
            "zoom": null,
            "orbit": { "button": "middle", "command": false, "control": false, "alt": false, "shift": true, "held_key": null },
            "wheel": "zoom"
        }
    });
    assert_eq!(serde_json::Value::Object(to_json(&Preferences::default())), expected);
}

#[test]
fn bad_fields_are_refused_by_name() {
    let mut body = to_json(&Preferences::default());
    body.insert("theme".into(), "purple".into());
    assert!(from_json(&body).unwrap_err().contains("theme"));
    let mut body = to_json(&Preferences::default());
    body.insert("keymap".into(), serde_json::json!({ "bound": [{ "chord": "Mod+Nope", "action": "command:seamwright.new" }], "unbound": [] }));
    assert!(from_json(&body).unwrap_err().contains("keymap"));
    let mut body = to_json(&Preferences::default());
    body.insert("keymap".into(), serde_json::json!({ "bound": [{ "chord": "Mod+K", "action": "verb:seamwright.new" }], "unbound": [] }));
    assert!(from_json(&body).unwrap_err().contains("keymap"));
}

#[test]
fn keymap_overrides_record_only_differences_and_reapply_them() {
    let registry = builtin_registry().unwrap();
    let defaults = Keymap::from_registry(&registry, Platform::current()).0;
    let mut current = Keymap::from_registry(&registry, Platform::current()).0;
    current.unbind(&chord("Mod+S"));
    current.bind(chord("Mod+K"), command("seamwright.save"));
    let overrides = KeymapOverrides::diff(&defaults, &current);
    assert_eq!(overrides.unbound, [chord("Mod+S")]);
    assert_eq!(overrides.bound, [(chord("Mod+K"), command("seamwright.save"))]);
    let mut rebuilt = Keymap::from_registry(&registry, Platform::current()).0;
    overrides.apply(&mut rebuilt, &registry);
    assert_eq!(rebuilt.bindings().collect::<Vec<_>>(), current.bindings().collect::<Vec<_>>());
    assert!(KeymapOverrides::diff(&defaults, &defaults).is_empty());
}

#[test]
fn overrides_for_unregistered_actions_are_skipped() {
    let registry = builtin_registry().unwrap();
    let mut keymap = Keymap::from_registry(&registry, Platform::current()).0;
    let overrides = KeymapOverrides { bound: vec![(chord("Mod+K"), command("ghost.wave"))], unbound: vec![] };
    overrides.apply(&mut keymap, &registry);
    assert_eq!(keymap.lookup(&chord("Mod+K")), None);
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** the five modules, `Strings::message`, the new `Text` rows with their `en.json` lines, and the fixture to the Interfaces block.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui Cargo.lock` then `git commit -m "Add display units, navigation mapping, per-user folders, preferences and message rendering" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 6: Toolkit crates and notes, the interface registry, panel context and the shell mod

The toolkit crates arrive here, with the first code that draws. The pinned versions are newer than the reference material, so the changed calls are read and recorded first.

**Files:**
- Create: `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/panel_context/tests.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/src/labels.rs`, `src/seamwright-ui/src/labels/tests.rs`
- Modify: `Cargo.toml` (workspace entries for `egui`, `eframe`, `egui_kittest`), `src/seamwright-ui/Cargo.toml`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/strings.rs` (new `Text` rows), `src/seamwright-ui/src/strings/tests.rs` (`registry_keys` covers the shell registry), `.claude/skills/seamwright-codebase-ui/SKILL.md`, `docs/TODO.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; the `egui-rust` skill (`~/.claude/plugins/local/personal-skills/desktop-ui/skills/egui-rust/SKILL.md` and its `references/egui-0.36-deltas.md`, `references/testing-app-harness-and-input.md`, `references/tiles-tabs-and-docking.md`), which describe egui 0.34 and 0.36 and are background only.

**Interfaces:**
- Consumes: Tasks 1 to 5 (including `Strings::message`); `seamwright_cmd::{Mod, Registrar, Registry, RegistryError, CommandDef, CommandError, ToolError, CommandId, PanelId, PanelDef, PanelContent, PanelItem, DockSide, Session, Selection, ToolInput, KeyChord, Key, Modifiers, Platform, Action}`, `seamwright_doc::{GestureId, Message, Namespace, NameError, ParamValues}`. `CommandError::Failed(Message)` and `ToolError::Rejected(Message)` carry a mod's message; `ToolError::Command(CommandError)` wraps a command's error.
- Produces:
  - The hosting items of the Public interface summary: `UiMod`, `UiRegistrar` (`namespace`, `panel_view`, `menu_item`), `UiRegistry` (`build`, `panel_view`, `menu_items`, `is_placed`), `UiRegistryError`, `Menu`, `PanelView`, `PanelViewFactory`. `toolbar_item` and `toolbar_items` arrive in Task 14.
  - `PanelContext<'a>` with every method in the Public interface summary. Its constructor is crate-private. It holds read-only references to the session, strings, display units, navigation map and toggle map, plus the platform, the pane's focus state, and a `&mut Vec<PanelEffect>`.
  - Crate-private `PanelEffect`: `Run { command: CommandId, params: ParamValues, gesture: Option<GestureId> }`, `Invoke(CommandId)`, `SetSelection(Selection)`, `ToolInput(ToolInput)`, `CancelTool`. Each `PanelContext` method pushes exactly one effect.
  - Crate-private `shell_mod` module:
    - `ShellBus`: `Clone`, `Default`, wrapping `Arc<Mutex<Vec<ShellRequest>>>`, with `push(&self, ShellRequest)` and `drain(&self) -> Vec<ShellRequest>`. A poisoned lock is recovered with `PoisonError::into_inner`.
    - `ShellRequest`: `Quit`, `NextDocument`, `PreviousDocument` (`Clone`, `Debug`, `PartialEq`).
    - `ShellMod::new(bus: ShellBus) -> ShellMod`, a `Mod` with namespace `shell`. Constants `CMD_QUIT = "shell.quit"`, `CMD_NEXT_DOCUMENT = "shell.next_document"`, `CMD_PREVIOUS_DOCUMENT = "shell.previous_document"`, `PANEL_DOCUMENT = "shell.document"`, `PANEL_PROPERTIES = "shell.properties"`.
  - Crate-private `labels` module:
    - `command_text(strings: &Strings, registry: &Registry, toggles: &BTreeMap<CommandId, PanelId>, def: &CommandDef) -> String`. For a command in `toggles` it formats `Text::LabelTogglePanel` with `panel` set to the panel's translated label; otherwise it returns `strings.command_label(def)`.
    - `shortcut_text(session: &Session, action: &Action, platform: Platform) -> Option<String>` gives the first chord from `chords_for`, as `KeyChord::label(platform)`.
    - `command_error_text(strings: &Strings, registry: &Registry, units: &DisplayUnits, error: &CommandError) -> String`. `Failed(message)` gives `strings.message(registry, message, units)`. Every other variant gives its `Display` text, the engine's English log text; translating those variants from their fields is backlog work, not part of this function.
    - `tool_error_text(strings: &Strings, registry: &Registry, units: &DisplayUnits, error: &ToolError) -> String`. `Rejected(message)` gives `strings.message`; `Command(e)` gives `command_error_text` of `e`; every other variant gives its `Display` text.
    - The status line's `detail` argument for a failed command or tool always comes from these two functions.

`ShellMod` registers, in this order (section version 1):

| Id | Label | Default shortcut | Params | Enabled when | Run |
|---|---|---|---|---|---|
| `shell.quit` | `Quit` | `Mod+Q` | none | always | push `Quit` |
| `shell.next_document` | `Next Document` | `Mod+PageDown` | none | two or more documents are open | push `NextDocument` |
| `shell.previous_document` | `Previous Document` | `Mod+PageUp` | none | two or more documents are open | push `PreviousDocument` |
| panel `shell.document` | `Document` | dock `Center` | | | build returns no items |
| panel `shell.properties` | `Properties` | dock `Right` | | | build returns one `PanelItem::Properties { object }` per id in the active document's selection |

Interface registry rules:
- `UiRegistry::build` validates each `UiMod::namespace` (`InvalidNamespace`), refuses a repeated namespace (`DuplicateMod`), and hands each mod a `UiRegistrar` scoped to it.
- `panel_view`: the panel must be registered (`UnknownPanel`) and lie in the mod's namespace (`OutsideNamespace`). A second view for the same panel is `DuplicateView`.
- `menu_item`: the command must be registered (`UnknownCommand`). A command may appear at most once across all menus (`DuplicatePlacement`). Any mod may place any command.
- `menu_items` keeps registration order. `is_placed` is true for any command given to `menu_item`.

New `Text` rows: `LabelTogglePanel => "label.toggle_panel"` ("Show or Hide {panel}"). Add `en.json` lines for the three shell commands, the two panels and the `shell` namespace ("Shell").

- [ ] **Step 1: Add the toolkit crates.**
  - Workspace entries: `egui = "0.37"`; `eframe = { version = "0.37", default-features = false, features = ["accesskit", "default_fonts", "wgpu", "wayland", "x11"] }`; `egui_kittest = "0.37"`.
  - `seamwright-ui` depends on `egui` and `eframe`, and has `egui_kittest` as a dev-dependency. `egui_tiles` arrives in Task 8, when docking first needs it.
  - Run `cargo build -p seamwright-ui`. Then run `cargo tree -p seamwright-ui -d`. Expected: no second version of `egui`, `epaint` or `wgpu`.
  - Run `cargo tree -p seamwright-ui -i wgpu`. Expected: the first line starts with `wgpu v30.`.
  - If either check fails, stop and report the versions: the approved pins disagree.
  - Run `pnpm lint:crate-deps`. Expected: PASS (`0 violation(s)`).
- [ ] **Step 2: Read the release notes and record the toolkit notes.**
  - Read egui's changelog entries for 0.35.0, 0.36.0 and every 0.37 release in the egui repository's `CHANGELOG.md`, and the `CHANGELOG.md` files of eframe and egui_kittest in the cargo registry sources (`cargo metadata --format-version 1` gives each package's manifest path). egui_tiles' notes are Task 8's, when that crate is added.
  - Then confirm each call below in the registry source.
  - Under `## Toolkit notes` in `.claude/skills/seamwright-codebase-ui/SKILL.md`, record for egui 0.37 and egui_kittest 0.37 the exact current name and signature of each of these:
    - the eframe app hook and `run_native`;
    - top, bottom, side and central panels;
    - the menu bar, menu buttons and submenus;
    - context menus;
    - modal windows and `Window`;
    - `DragValue` (range, speed, decimals, suffix, `update_while_editing`, `clamp_existing_to_range`, custom formatter and parser, drag start and stop);
    - checkboxes with an indeterminate state;
    - `TextEdit` character limit and hint text;
    - `ComboBox`;
    - the theme preference and the per-theme visuals setter;
    - focus (`request_focus`, `has_focus`, `surrender_focus`, the call that says egui wants keyboard input);
    - input events (`Key`, `Copy`, `Cut`, `Paste`, the key-repeat flag, the `ctrl`, `mac_cmd` and `command` modifier fields, and `egui::Key::name()`);
    - consuming a key event;
    - the viewport close request and `CancelClose`;
    - `request_repaint_after`;
    - temporary memory data;
    - accessibility (`labelled_by`, `widget_info`);
    - font definitions and a named font family;
    - the egui_kittest harness builder, running frames, finding nodes by label and role, reading a node's value, focus and disabled state, clicking, typing, key presses with modifiers, raw pointer events, and access to the app state;
    - running one headless `Context` pass in a doctest.
  - List each item that changed since egui 0.34 under a sub-heading `Changed since 0.34`. Remove the matching item ("Read the interface toolkit's release notes...") from `## Workspace` in `docs/TODO.md`.
- [ ] **Step 3: Write the failing tests.**
  - `src/seamwright-ui/src/ui_registry/tests.rs` defines documented one-off items: `ViewMod` (an engine `Mod`, namespace `view`, section version 1, panel `view.list` docked `Left`, command `view.wave` labelled `"Wave"`); `BlankView` (a `PanelView` that draws nothing); and UI mods `GoodUi` (namespace `view`: view for `view.list`, `menu_item(Menu::Tools, view.wave)`), `ForeignUi` (namespace `other`: view for `view.list`), `GhostPanelUi` (namespace `view`: view for `view.ghost`), `GhostCommandUi` (namespace `view`: `menu_item(Menu::File, view.ghost)`), `TwiceUi` (namespace `view`: `view.wave` placed in `File` and in `Tools`) and `BadNameUi` (namespace `"Bad-Name"`).

```rust
#[test]
fn views_and_menu_items_register_in_order() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&GoodUi as &dyn UiMod]).unwrap();
    assert!(ui.panel_view(&PanelId::parse("view.list").unwrap()).is_some());
    assert_eq!(ui.menu_items(Menu::Tools), [CommandId::parse("view.wave").unwrap()]);
    assert!(ui.menu_items(Menu::File).is_empty());
    assert!(ui.is_placed(&CommandId::parse("view.wave").unwrap()));
}

#[test]
fn bad_registrations_are_refused() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let build = |m: &dyn UiMod| UiRegistry::build(&registry, &[m]).err();
    assert!(matches!(build(&ForeignUi), Some(UiRegistryError::OutsideNamespace { .. })));
    assert!(matches!(build(&GhostPanelUi), Some(UiRegistryError::UnknownPanel(_))));
    assert!(matches!(build(&GhostCommandUi), Some(UiRegistryError::UnknownCommand(_))));
    assert!(matches!(build(&TwiceUi), Some(UiRegistryError::DuplicatePlacement(_))));
    assert!(matches!(build(&BadNameUi), Some(UiRegistryError::InvalidNamespace { .. })));
    assert!(matches!(UiRegistry::build(&registry, &[&GoodUi as &dyn UiMod, &GoodUi]).err(), Some(UiRegistryError::DuplicateMod(_))));
}
```

`src/seamwright-ui/src/shell_mod/tests.rs` (documented helper `shell_session() -> (Session, ShellBus)`: a session over `builtin_mods()` plus `ShellMod::new(bus.clone())`, with one new document):

```rust
#[test]
fn shell_commands_and_panels_register_through_the_shell_mod() {
    let (s, _) = shell_session();
    let ids: Vec<String> = s.registry().commands().filter(|c| c.id.namespace().as_str() == "shell").map(|c| c.id.to_string()).collect();
    assert_eq!(ids, [CMD_QUIT, CMD_NEXT_DOCUMENT, CMD_PREVIOUS_DOCUMENT]);
    let panels: Vec<(String, DockSide)> = s.registry().panels().map(|p| (p.id.to_string(), p.default_dock)).collect();
    assert_eq!(panels, [(PANEL_DOCUMENT.to_string(), DockSide::Center), (PANEL_PROPERTIES.to_string(), DockSide::Right)]);
}

#[test]
fn shell_commands_post_their_request_and_leave_the_document_alone() {
    let (mut s, bus) = shell_session();
    s.run(&CommandId::parse("seamwright.new").unwrap(), &ParamValues::new(), None).unwrap();
    let before = s.active_document().unwrap().editor().document().clone();
    for (id, request) in [(CMD_QUIT, ShellRequest::Quit), (CMD_NEXT_DOCUMENT, ShellRequest::NextDocument), (CMD_PREVIOUS_DOCUMENT, ShellRequest::PreviousDocument)] {
        s.run(&CommandId::parse(id).unwrap(), &ParamValues::new(), None).unwrap();
        assert_eq!(bus.drain(), [request]);
        assert_eq!(s.active_document().unwrap().editor().document().content(), before.content());
        assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 0);
    }
}

#[test]
fn document_cycling_needs_two_documents() {
    let (mut s, _) = shell_session();
    assert!(!s.is_enabled(&CommandId::parse(CMD_NEXT_DOCUMENT).unwrap()));
    s.run(&CommandId::parse("seamwright.new").unwrap(), &ParamValues::new(), None).unwrap();
    assert!(s.is_enabled(&CommandId::parse(CMD_NEXT_DOCUMENT).unwrap()));
    assert!(s.is_enabled(&CommandId::parse(CMD_PREVIOUS_DOCUMENT).unwrap()));
}

#[test]
fn the_properties_panel_content_is_empty_without_a_selection() {
    let (s, _) = shell_session();
    let content = s.panel_content(&PanelId::parse(PANEL_PROPERTIES).unwrap()).unwrap();
    assert!(content.items.is_empty());
}
```

`src/seamwright-ui/src/panel_context/tests.rs` drives a `PanelContext` inside an `egui_kittest` harness that draws one `command_menu_item` for `seamwright.new` and one for `seamwright.undo`. Documented helper: `context_harness() -> (Harness, Rc<RefCell<Vec<PanelEffect>>>)`.

```rust
#[test]
fn each_context_method_queues_one_effect() {
    let effects = queue_all_methods();
    assert_eq!(effects.len(), 5);
    assert!(matches!(effects[0], PanelEffect::Run { .. }));
    assert!(matches!(effects[1], PanelEffect::Invoke(_)));
    assert!(matches!(effects[2], PanelEffect::SetSelection(_)));
    assert!(matches!(effects[3], PanelEffect::ToolInput(_)));
    assert!(matches!(effects[4], PanelEffect::CancelTool));
}

#[test]
fn a_command_menu_item_invokes_its_command_only_when_enabled() {
    let (mut harness, effects) = context_harness();
    harness.get_by_label("New").click();
    harness.run();
    assert_eq!(*effects.borrow(), [PanelEffect::Invoke(CommandId::parse("seamwright.new").unwrap())]);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(effects.borrow().len(), 1);
}
```

`queue_all_methods() -> Vec<PanelEffect>` is a documented helper that builds a context over a fresh session and calls `run_command`, `invoke`, `set_selection`, `tool_input` (`ToolInput::Confirm`) and `cancel_tool` once each. `PanelEffect` derives `Debug` and `PartialEq` for these tests. Confirm the harness query and click names in Step 2's notes; `get_by_label` and `click` stand for them here.

`src/seamwright-ui/src/labels/tests.rs`:

```rust
#[test]
fn toggle_commands_name_their_panel_and_others_use_their_label() {
    let s = labels_session();
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let new = s.registry().command(&CommandId::parse("seamwright.new").unwrap()).unwrap();
    assert_eq!(command_text(&strings, s.registry(), &BTreeMap::new(), new), "New");
    let toggles = BTreeMap::from([(CommandId::parse("seamwright.new").unwrap(), PanelId::parse(PANEL_PROPERTIES).unwrap())]);
    assert_eq!(command_text(&strings, s.registry(), &toggles, new), "Show or Hide Properties");
    let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    assert_eq!(shortcut_text(&s, &save, Platform::Windows).as_deref(), Some(KeyChord::parse("Mod+S").unwrap().label(Platform::Windows).as_str()));
}

#[test]
fn error_text_renders_a_failure_message_and_wraps_tool_errors() {
    let s = labels_session();
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let units = DisplayUnits::default();
    let failed = CommandError::Failed(Message::parse("seamwright.set_param_needs_point").unwrap());
    assert_eq!(command_error_text(&strings, s.registry(), &units, &failed), "A coordinate edit needs a point parameter");
    let wrapped = ToolError::Command(failed.clone());
    assert_eq!(tool_error_text(&strings, s.registry(), &units, &wrapped), "A coordinate edit needs a point parameter");
    let rejected = ToolError::Rejected(Message::parse("seamwright.set_param_needs_length").unwrap());
    assert_eq!(tool_error_text(&strings, s.registry(), &units, &rejected), "A coordinate edit needs a length in millimetres");
    assert_eq!(command_error_text(&strings, s.registry(), &units, &CommandError::NoPath), CommandError::NoPath.to_string());
}
```

`labels_session() -> Session` is a documented helper in `labels/tests.rs` over the same mods as `shell_session`, with one new document. Also extend `strings/tests.rs`: `every_builtin_registry_name_has_a_key_in_every_table` and `the_english_table_has_no_unused_keys` now build their registry from `builtin_mods()` plus `ShellMod::new(ShellBus::default())`.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 5: Implement** `ui_registry.rs`, `panel_context.rs`, `shell_mod.rs` and `labels.rs` to the Interfaces block. `command_menu_item` draws a menu button labelled with `command_text`, shows `shortcut_text` as its shortcut text, is enabled only when `session.is_enabled(command)`, and pushes `Invoke` when clicked.
- [ ] **Step 6: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands, then `pnpm lint:crate-deps`. Expected: PASS.
- [ ] **Step 7: Measure the skill** with `wc -c .claude/skills/seamwright-codebase-ui/SKILL.md`. Expected: under 20000. If it is over, move the toolkit notes into `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and link it from the skill.
- [ ] **Step 8: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 9: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-ui .claude/skills docs/TODO.md` then `git commit -m "Add the interface registry, panel context and shell mod" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 10: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 7: The shell application, menu bar, status bar and executable

**Files:**
- Create: `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/app/tests/startup.rs`, `src/seamwright-ui/src/app/tests/menus.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/status.rs`, `src/seamwright-ui/src/document_area.rs`
- Modify: `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright/Cargo.toml`, `src/seamwright/src/main.rs`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md` (toolkit notes), `src/seamwright-ui/src/` (all of it), the `seamwright_cmd` Public interface summary.

**Interfaces:**
- Consumes: Tasks 1 to 6 (including `Strings::message`, `labels::command_error_text` and `labels::tool_error_text`); `seamwright_cmd::{builtin::builtin_mods, Session, Registry, ToolDef, Tool, Prompt, PickKind, ToolInput, ToolStep, Preview, ToolFactory, PanelItem, MessageDef, CommandError, ToolError}`, `seamwright_doc::Message`. `History::undo_label` and `redo_label` return `Option<&Message>`; `Prompt::message` is a `Message`; `PanelItem::Heading` and `Text` hold a `Message`.
- Produces:
  - `ShellConfig::new(dirs: AppDirs) -> ShellConfig`, `with_mod(self, Box<dyn Mod>) -> Self`, `with_ui_mod(self, Box<dyn UiMod>) -> Self`; `#[cfg(test)] pub(crate) fn with_string_table(self, StringTable) -> Self` (adds a table after the built-in ones).
  - `ShellApp::new(config: ShellConfig) -> Result<ShellApp, ShellError>`, `frame(&mut self, ui: &mut egui::Ui)`, `session(&self) -> &Session`, `strings(&self) -> &Strings`, `preferences(&self) -> &Preferences`, `should_close(&self) -> bool`.
  - Test-only accessors, each `#[cfg(test)] pub(crate)`: `session_mut(&mut self) -> &mut Session`, `preferences_mut(&mut self) -> &mut Preferences`, `status_message(&self) -> Option<&str>`.
  - `ShellError` as in the Public interface summary (`thiserror`).
  - `run(config: ShellConfig) -> Result<(), ShellError>`: opens a window titled with `Text::AppTitle`, initial inner size 1280 x 800 logical pixels, and drives `ShellApp::frame` from the eframe app hook. A creation or event-loop error becomes `ShellError::Window(message)`. Close requests are handled inside `frame` (step 1 below); once `should_close()` is true, the window is closed.
  - Crate-private `ShellUiMod` (namespace `shell`). It places, in this order: `File`: `seamwright.new`, `seamwright.open`, `seamwright.save`, `seamwright.save_as`, `seamwright.close`, `shell.quit`; `Edit`: `seamwright.undo`, `seamwright.redo`; `Window`: `shell.next_document`, `shell.previous_document`. It registers `DocumentAreaView` for `shell.document`. That view fills its pane and draws nothing.
- Behaviour of `ShellApp::new`:
  1. Strings from `builtin_tables()` plus any test tables, starting in English.
  2. Engine registry from `builtin_mods()`, then `ShellMod`, then each `with_mod` mod, in that order. Interface registry from `ShellUiMod`, then each `with_ui_mod` mod.
  3. Preferences from `<config>/preferences.json` (`SettingsFile`, tag `PREFERENCES_TAG`). Missing gives defaults. Unusable gives defaults plus a status message `Text::StatusSettingsUnusable` naming the file. Then apply the language (`set_language`, keeping English when unknown) and `KeymapOverrides::apply` to `session.keymap_mut()`.
  4. Run `seamwright.new`, so one empty untitled document is open.
- Behaviour of `ShellApp::frame`, in order:
  1. Read the window close request; when `should_close()` is false, cancel it and handle `ShellRequest::Quit`.
  2. Draw the menu bar in a top panel, the status bar in a bottom panel, and the `shell.document` view in the central panel. The view is built from its factory once and kept. A `PanelContext` is lent for the draw.
  3. Apply the queued `PanelEffect`s in order:
     - `Run` calls `Session::run`;
     - `Invoke` calls `invoke`;
     - `SetSelection` calls `set_selection` on the active document;
     - `ToolInput` calls `tool_input`;
     - `CancelTool` calls `cancel_tool`.
     Each error becomes a status message.
  4. Drain the `ShellBus` and handle each request:
     - `Quit` sets the close flag;
     - `NextDocument` and `PreviousDocument` move the active document one step through `documents()` order, wrapping round.
- **Invoking** (crate-private `ShellApp::invoke(&mut self, command: &CommandId)`):
  - A disabled command sets `Text::StatusUnavailable`.
  - Otherwise `Session::run(command, &ParamValues::new(), None)`. An error sets `Text::StatusFailed`, with `command` set to `command_text` and `detail` set to `command_error_text` of the error.
  - A tool entry calls `Session::start_tool(tool, &ParamValues::new())`; an error sets `Text::StatusFailed`, with `command` set to `tool_label` and `detail` set to `tool_error_text`.
  - Task 10 replaces this simple path with the full flow.
- **Menus.** Menus are drawn in the order `File`, `Edit`, `View`, `Tools`, `Window`. A menu with no entries is not drawn.
  - Each entry: label from `command_text`, shortcut from `shortcut_text`, enabled from `is_enabled`. A click queues `Invoke`.
  - Internal commands are never drawn.
  - `seamwright.undo` and `seamwright.redo` show `Text::MenuUndoNamed` and `Text::MenuRedoNamed`, with `label` set to `strings.message` of the active history's undo or redo label, when one exists. A command run's label is the message keyed by its command id, so it reads as the command's translated label.
  - `Tools` lists every tool in registry order, then every command that is neither placed, internal nor a toggle. These are grouped in one submenu per namespace, labelled with `namespace_label`, in registry order.
- **Status bar.**
  - Left: the last status message, else `Text::StatusReady`.
  - Right: the active document's title (its file name, else `Text::DocumentUntitled`), formatted with `Text::DocumentModified` when modified, and with `Text::StatusDocumentIndex` when two or more documents are open. With no document open (after the last one is closed) the right side is empty.

New `Text` rows (key, English): `MenuFile` `menu.file` "File"; `MenuEdit` `menu.edit` "Edit"; `MenuView` `menu.view` "View"; `MenuTools` `menu.tools` "Tools"; `MenuWindow` `menu.window` "Window"; `MenuUndoNamed` `menu.undo_named` "Undo {label}"; `MenuRedoNamed` `menu.redo_named` "Redo {label}"; `StatusReady` `status.ready` "Ready"; `StatusUnavailable` `status.unavailable` "{command} is not available now"; `StatusFailed` `status.failed` "{command} failed: {detail}"; `StatusSettingsUnusable` `status.settings_unusable` "{file} could not be read and will be left unchanged: {detail}"; `StatusDocumentIndex` `status.document_index` "{title} ({index} of {count})".

Test fixtures added to `src/seamwright-ui/src/fixtures.rs` (each documented):
- `PadMod`, an engine `Mod` with namespace `pad` and section version 1:
  - Kind `pad.note`: `width: Number { Millimetre, 0.0, 10000.0 }` default 100 mm; `angle: Number { Radian, -2π, 2π }` default 0 rad; `title: Text { multiline: false, max_chars: 32 }` default `""`; `pinned: Bool` default false; `style: Choice` of `plain` ("Plain") and `bold` ("Bold"), default `plain`; `anchor: Point` default origin; `count: Int { 0, 99 }` default 1.
  - Kind `pad.pin`: `width` (the same type as the note's `width`) default 50 mm; `label: Text { multiline: false, max_chars: 32 }` default `""`.
  - Command `pad.add_note` ("Add Note"; params `anchor: Point` default origin and `count: Int { 0, 99 }` default 1; enabled with an active document): inserts a note with those values and every other default.
  - Command `pad.add_pin` ("Add Pin"): inserts a pin.
  - Command `pad.fail` ("Fail"): returns `CommandError::Failed` with the message `pad.refused`.
  - Messages, registered through `Registrar::message` with `MessageDef::new`: `pad.refused` ("The pad refused this"), `pad.stamp_prompt` ("Pick a point or confirm"), `pad.note_list` ("Note list") and `pad.object_count` ("Objects: {count}").
  - Tool `pad.stamp` ("Stamp"; no shortcut; options `count: Int { 1, 9 }` default 1; command `pad.add_note`). Its prompt message is `pad.stamp_prompt`, accepting `Point`, `Value { name: anchor }` and `Confirm`. `Point(p)` finishes with `anchor = p`, `Value { anchor, v }` finishes with `anchor = v`, and `Confirm` finishes with the origin. Every finish passes the option `count`. Other input is `ToolError::UnexpectedInput`.
  - Every PadMod parameter's label is its name with the first letter capitalised (`width` gives `Width`, `anchor` gives `Anchor`).
  - Panel `pad.notes` ("Notes", `Left`): `Heading` of the message `pad.note_list`, `Text` of the message `pad.object_count` with the argument `count: Value::Int(n)`, where `n` is the number of objects in the active document (0 with no document), and `CommandButton { command: pad.add_pin }`. These texts differ from every menu and tab label, so a label finds one node. `PadMod` is not in the built-in tables, so its texts show the English it registered.
- `Shell`, wrapping an `egui_kittest` harness of 1280 x 800 logical pixels that calls `ShellApp::frame`, plus its root folder:
  - `start() -> Shell` uses a fresh `scratch_dir()`.
  - `start_at(root: &Path, configure: impl FnOnce(ShellConfig) -> ShellConfig) -> Shell` builds `ShellConfig::new(AppDirs::at(root)).with_mod(Box::new(PadMod))`, passes it through `configure`, and runs frames until idle.
  - `root(&self) -> &Path`, `app(&self) -> &ShellApp`, `app_mut(&mut self) -> &mut ShellApp`.
  - `step(&mut self)` runs frames until idle.
  - `has(&self, label: &str) -> bool`.
  - `click(&mut self, label: &str)` clicks the one interactive node with that label, failing the test when there are none or several, then steps. An interactive node has the role of a button, checkbox, text field, spin button, combo box, menu item or tab; plain text nodes with the same label are ignored.
  - `is_enabled(&self, label: &str) -> bool`.
  - `run(&mut self, command: &str, params: ParamValues)` runs through `session_mut().run`, unwraps, then steps.
  - `status(&self) -> String` returns `status_message()`, or `""`.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/app/tests/mod.rs` declares `mod startup;` and `mod menus;`. `startup.rs` (documented helper `chord(&str) -> KeyChord`):

```rust
#[test]
fn the_shell_starts_with_one_empty_untitled_document() {
    let shell = Shell::start();
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 1);
    assert!(s.active_document().unwrap().editor().document().is_empty());
    assert!(shell.has("Untitled"));
    assert!(shell.has("Ready"));
}

#[test]
fn preferences_on_disk_set_the_keymap_at_start() {
    let root = scratch_dir();
    let prefs = Preferences { keymap: KeymapOverrides { bound: vec![], unbound: vec![chord("Mod+N")] }, ..Preferences::default() };
    SettingsFile::new(AppDirs::at(&root).config.join(PREFERENCES_FILE), PREFERENCES_TAG).save(prefs::to_json(&prefs)).unwrap();
    let shell = Shell::start_at(&root, |c| c);
    assert_eq!(shell.app().session().keymap().lookup(&chord("Mod+N")), None);
    assert_eq!(shell.app().preferences(), &prefs);
}

#[test]
fn an_unreadable_preferences_file_is_named_and_kept() {
    let root = scratch_dir();
    let path = AppDirs::at(&root).config.join(PREFERENCES_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    let shell = Shell::start_at(&root, |c| c);
    assert!(shell.status().contains(PREFERENCES_FILE), "{}", shell.status());
    assert_eq!(shell.app().preferences(), &Preferences::default());
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}
```

`menus.rs`:

```rust
#[test]
fn the_file_menu_lists_the_document_commands() {
    let mut shell = Shell::start();
    for menu in ["File", "Edit", "Tools", "Window"] {
        assert!(shell.has(menu), "{menu}");
    }
    shell.click("File");
    for item in ["New", "Open…", "Save", "Save As…", "Close", "Quit"] {
        assert!(shell.has(item), "{item}");
    }
}

#[test]
fn choosing_a_menu_entry_runs_its_command() {
    let mut shell = Shell::start();
    shell.click("File");
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
}

#[test]
fn tools_and_unplaced_commands_appear_under_tools() {
    let mut shell = Shell::start();
    shell.click("Tools");
    assert!(shell.has("Stamp"));
    shell.click("pad");
    assert!(shell.has("Fail"));
    shell.click("Add Note");
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 1);
}

#[test]
fn starting_a_tool_from_the_tools_menu_makes_it_active() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("Stamp");
    assert_eq!(shell.app().session().active_tool().map(ToString::to_string).as_deref(), Some("pad.stamp"));
}

#[test]
fn undo_and_redo_name_the_step_they_revert() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.click("Edit");
    shell.click("Undo Add Note");
    assert!(shell.app().session().active_document().unwrap().editor().document().is_empty());
    shell.click("Edit");
    assert!(shell.has("Redo Add Note"));
}

#[test]
fn a_disabled_entry_cannot_be_chosen() {
    let mut shell = Shell::start();
    shell.click("Edit");
    assert!(!shell.is_enabled("Undo"));
    shell.click("Undo");
    assert_eq!(shell.status(), "");
}

#[test]
fn a_failed_command_reports_in_the_status_bar() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Fail");
    assert_eq!(shell.status(), "Fail failed: The pad refused this");
}

#[test]
fn quit_asks_the_window_to_close() {
    let mut shell = Shell::start();
    shell.click("File");
    shell.click("Quit");
    assert!(shell.app().should_close());
}

#[test]
fn next_and_previous_document_cycle_the_active_document() {
    let mut shell = Shell::start();
    let first = shell.app().session().active().unwrap();
    shell.run("seamwright.new", ParamValues::new());
    let second = shell.app().session().active().unwrap();
    shell.click("Window");
    shell.click("Next Document");
    assert_eq!(shell.app().session().active(), Some(first));
    shell.click("Window");
    shell.click("Previous Document");
    assert_eq!(shell.app().session().active(), Some(second));
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-ui app`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** the modules, the fixtures and `run` to the Interfaces block. Then set `src/seamwright/src/main.rs` to: the SPDX line; a `//!` block naming the executable; and a documented `fn main() -> Result<(), seamwright_ui::ShellError>` that resolves `AppDirs::resolve()` (mapping the error to `ShellError::Dirs`) and returns `seamwright_ui::run(ShellConfig::new(dirs))`. Returning the error from `main` makes the process report it and exit with failure.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `cargo build --release` and `pnpm lint:binary-size`. Expected: both pass, and the size line names `target/release/seamwright` (with `.exe` on Windows) under the budget. Do not launch the window from an agent session: it blocks until a person closes it.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-ui src/seamwright Cargo.lock` then `git commit -m "Open the application shell with its menu bar and status bar" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 8: Docking panels, named layouts, panel toggles, panel focus and the tab menu

**Files:**
- Create: `src/seamwright-ui/src/dock.rs`, `src/seamwright-ui/src/dock/tests.rs`, `src/seamwright-ui/src/generic_panel.rs`, `src/seamwright-ui/src/app/tests/layouts.rs`
- Modify: `Cargo.toml` (workspace `egui_tiles = { version = "0.18", features = ["serde"] }` and `serde = { version = "1", features = ["derive"] }`), `src/seamwright-ui/Cargo.toml`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/strings/tests.rs`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/menu.rs`, the `egui-rust` skill's `references/tiles-tabs-and-docking.md` (egui_tiles 0.15 background).

**Interfaces:**
- Consumes: Tasks 5 to 7 (including `Strings::message`); `seamwright_doc::{Message, QualifiedName}`, `seamwright_cmd::{MessageDef, CommandError}`; `egui_tiles::{Tree, Tiles, TileId, Behavior, Container, Linear, Tabs}`.
- Produces:
  - `ShellMod::new(bus: ShellBus, panels: Vec<(PanelId, String)>) -> ShellMod`, replacing the one-argument form. `panels` holds the id and label of every panel whose dock side is not `Center`.
  - New `ShellRequest` variants: `ResetLayout`, `SaveLayout(String)`, `UseLayout(String)`, `TogglePanel(PanelId)`, `FocusNextPanel`.
  - `pub(crate) fn fnv1a64(bytes: &[u8]) -> u64` (offset basis `0xcbf2_9ce4_8422_2325`, prime `0x0000_0100_0000_01b3`).
  - `pub(crate) fn toggle_panel_command(panel: &PanelId) -> CommandId`: `shell.toggle_panel_` followed by the 16 lower-case hex digits of `fnv1a64` over the panel id text.
  - `pub(crate) fn assemble_registry(extra: &[&dyn Mod], bus: &ShellBus) -> Result<(Registry, BTreeMap<CommandId, PanelId>), RegistryError>`. It builds once from `builtin_mods()`, `ShellMod::new(bus, vec![])` and `extra`, and reads the non-centre panels. It then builds again with `ShellMod::new(bus, panels)` and returns the registry and the toggle-to-panel map. `ShellApp::new` uses it.
  - Crate-private `dock` module:
    - `Pane { panel: String }` (`Serialize`, `Deserialize`, `Clone`, `Debug`, `PartialEq`).
    - `Dock` with `load(path: PathBuf, registry: &Registry) -> (Dock, Vec<String>)` (the strings are status messages), `reset(&mut self, registry: &Registry)`, `toggle(&mut self, panel: &PanelId) -> bool`, `is_visible(&self, panel: &PanelId) -> bool`, `visible_panels(&self) -> Vec<PanelId>` (tree order), `save_named(&mut self, name: &str)`, `use_named(&mut self, name: &str, registry: &Registry) -> Result<(), LayoutProblem>`, `names(&self) -> Vec<String>` (sorted), `focus_next(&mut self)`, `focused(&self) -> Option<&PanelId>`, `save(&self) -> Result<bool, SettingsError>`, and a `ui` method that draws the tree.
    - `#[cfg(test)] pub(crate) fn same_tab_group(&self, a: &PanelId, b: &PanelId) -> bool`.
    - `LayoutProblem`: `Unknown`, `Mismatch`.
    - `pub(crate) const LAYOUTS_FILE: &str = "layouts.json"`, `pub(crate) const LAYOUTS_TAG: &str = "seamwright-layouts"`.
  - Crate-private `generic_panel::draw_content(ui: &mut egui::Ui, cx: &mut PanelContext<'_>, content: &PanelContent)`.
  - Test-only accessors on `ShellApp`, each `#[cfg(test)] pub(crate)`: `visible_panels(&self) -> Vec<PanelId>` and `focused_panel(&self) -> Option<PanelId>`.

New `ShellMod` commands, after `shell.previous_document`, in this order:

| Id | Label | Default shortcut | Params | Run |
|---|---|---|---|---|
| `shell.reset_layout` | `Reset Layout` | `Mod+Alt+0` | none | push `ResetLayout` |
| `shell.save_layout` | `Save Layout…` | none | `name`: `Text { multiline: false, max_chars: 64 }` required | trimmed name; empty gives `CommandError::Failed` with the message `shell.layout_needs_name`; else push `SaveLayout(name)` |
| `shell.use_layout` | `Use Layout…` | none | `name`, as above | push `UseLayout(name)` |
| `shell.focus_next_panel` | `Focus Next Panel` | `KeyChord::new(Key::Function(6), Modifiers::default())` | none | push `FocusNextPanel` |
| `shell.toggle_panel_<hash>`, one per entry of `panels`, in order | `Show or Hide <label>` | `Mod+Alt+1` for `shell.properties`, none for the others | none | push `TogglePanel(panel)` |

All are always enabled. `ShellMod` also registers, after these commands, the message `shell.layout_needs_name` (English `"A layout needs a name"`) through `Registrar::message`.

Layout rules:
- **Default tree.** The root is a horizontal `Linear` of: a `Tabs` of the `Left` panels; a vertical `Linear` of a `Tabs` of the centre panels and a `Tabs` of the `Bottom` panels; and a `Tabs` of the `Right` panels. A container with no panel is left out. Shares are 0.2, 0.6 and 0.2 horizontally, and 0.75 and 0.25 vertically. Panels go in registration order.
- **Centre panels.** Every `Center` panel except `shell.document`. When there is none, `shell.document` alone.
- **Usable tree.** Its panes name each expected panel exactly once and nothing else. "Expected" is every non-centre panel plus the centre panels above.
- **File shape.** `{"format": "seamwright-layouts", "version": 1, "current": L, "named": {"<name>": L, ...}}`. Each `L` is `{"tree": <egui_tiles tree as serde JSON>, "hidden": ["<panel id>", ...]}`. `hidden` is applied after the tree is read, so visibility does not depend on egui_tiles' own serialisation of it.
- **Loading.**
  - A missing file gives the default.
  - An unusable file (`SettingsFile` rules, or a `current` that does not parse as `L`) gives the default, a `Text::StatusSettingsUnusable` message, and a file that is never written this run.
  - A `current` that parses but is not usable gives the default and `Text::StatusLayoutDefault`; the file stays writable.
  - Named entries are kept as raw JSON and checked when used: `use_named` gives `Unknown` for an absent name and `Mismatch` for an unusable tree, leaving the current layout unchanged either way.
- **Saving.** The layouts file is saved after `SaveLayout` and when `Quit` is handled.
- **Toggling.** `toggle` hides or shows the pane in place and returns true. It returns false and changes nothing for a centre panel or an unknown one.
- **Drawing.**
  - Tab titles come from `panel_label`. No tab shows a close button.
  - A secondary click on a tab opens a context menu with `command_menu_item` for the panel's toggle command (non-centre panels only) and for `shell.reset_layout`.
  - Each pane draws its registered view, created once per pane from its factory. A pane with no view draws `draw_content` with `session.panel_content`.
- **Focus.**
  - A primary press inside a pane makes it the focused panel.
  - `focus_next` moves the focus to the next visible panel in tree order, wrapping round. It makes that pane's tab active and sets the one-frame focus request that `PanelContext::take_focus_request` returns.
  - The focused pane is outlined with the current visuals' `widgets.active.bg_stroke`.
- **Generic content.**
  - `Heading(message)` draws a heading and `Text(message)` draws a label, each with the text `strings.message(session.registry(), message, units)`.
  - `CommandButton` draws a button labelled `command_text`, enabled from `is_enabled`, that queues `Invoke`. On a focus request the first such button takes keyboard focus.
  - `Properties { object }` draws a label `Text::PanelObject` with the kind label and id; Task 9 replaces this with the property editor.
- **App requests.**
  - `ResetLayout` calls `reset`; `TogglePanel` calls `toggle`; `FocusNextPanel` calls `focus_next`.
  - `SaveLayout(name)` calls `save_named` and `save`, and sets `Text::StatusLayoutSaved`.
  - `UseLayout(name)` sets `Text::StatusLayoutUnknown` or `Text::StatusLayoutMismatch` on failure.
  - `Quit` saves the layouts file before setting the close flag.
- **Menus.**
  - `ShellUiMod` adds `View`: `shell.save_layout`, `shell.use_layout`, `shell.reset_layout`, `shell.focus_next_panel`.
  - The View menu also draws two submenus: `Text::MenuPanels`, listing every toggle command, and `Text::MenuLayouts`, listing each saved layout name. A name queues `Run` of `shell.use_layout` with that name. With no saved layouts the submenu shows a disabled `Text::MenuNoLayouts`.

New `Text` rows: `MenuPanels` `menu.panels` "Panels"; `MenuLayouts` `menu.layouts` "Layouts"; `MenuNoLayouts` `menu.no_layouts` "No saved layouts"; `StatusLayoutDefault` `status.layout_default` "The saved layout does not match the installed panels; using the default layout"; `StatusLayoutSaved` `status.layout_saved` "Saved layout {name}"; `StatusLayoutUnknown` `status.layout_unknown` "No layout named {name}"; `StatusLayoutMismatch` `status.layout_mismatch` "Layout {name} does not match the installed panels"; `PanelObject` `panel.object` "{kind} #{id}". Add `en.json` lines for the new shell commands, their `name` parameters (English "Name") and `message.shell.layout_needs_name`. `registry_keys` in `strings/tests.rs` skips toggle commands, whose text is `Text::LabelTogglePanel`.

Fixtures: `Shell::secondary_click(&mut self, label: &str)`, and `Shell::run` accepts any registry command. Documented one-off mods for `dock/tests.rs`: `ExtraMod` (namespace `extra`: a `Left` panel `extra.tree` and a `Bottom` panel `extra.log`) and `CanvasMod` (namespace `canvas`: a `Center` panel `canvas.view`). Each has section version 1 and builds empty content.

- [ ] **Step 1: Add the crates and the docking notes.** Add the two workspace entries, and depend on them from `seamwright-ui`. Run `cargo build -p seamwright-ui` and `pnpm lint:crate-deps`. Expected: PASS. Read egui_tiles' `CHANGELOG.md` up to 0.18 in the registry source. Under `## Toolkit notes` in the skill, record the current names and signatures of `Tree`, `Tiles`, `TileId`, the `Behavior` hooks used here (`pane_ui`, `tab_title_for_pane`, `is_tab_closable`, `on_tab_button`, `simplification_options`), visibility, making a tab active, the container constructors and shares, and serde support. Note the changes since 0.15.
- [ ] **Step 2: Write the failing tests.** `src/seamwright-ui/src/dock/tests.rs` (documented helpers: `registry_with(extra: &[&dyn Mod]) -> Registry`, which calls `assemble_registry` with `PadMod` followed by `extra`; `p(&str) -> PanelId`; `fresh_dock(registry: &Registry) -> Dock`, which loads from a missing file in a new `scratch_dir()`):

```rust
#[test]
fn the_default_layout_orders_panels_left_centre_bottom_right() {
    let registry = registry_with(&[&ExtraMod]);
    let dock = fresh_dock(&registry);
    assert_eq!(dock.visible_panels(), [p("pad.notes"), p("extra.tree"), p("shell.document"), p("extra.log"), p("shell.properties")]);
    assert!(dock.same_tab_group(&p("pad.notes"), &p("extra.tree")));
    assert!(!dock.same_tab_group(&p("pad.notes"), &p("shell.properties")));
}

#[test]
fn the_document_host_steps_aside_for_another_centre_panel() {
    let dock = fresh_dock(&registry_with(&[&CanvasMod]));
    assert!(dock.visible_panels().contains(&p("canvas.view")));
    assert!(!dock.visible_panels().contains(&p("shell.document")));
}

#[test]
fn toggling_hides_and_shows_a_panel_in_place() {
    let mut dock = fresh_dock(&registry_with(&[]));
    let before = dock.visible_panels();
    assert!(dock.toggle(&p("pad.notes")));
    assert!(!dock.is_visible(&p("pad.notes")));
    assert!(dock.toggle(&p("pad.notes")));
    assert_eq!(dock.visible_panels(), before);
    assert!(!dock.toggle(&p("shell.document")));
    assert!(dock.is_visible(&p("shell.document")));
}

#[test]
fn named_layouts_save_apply_and_reset() {
    let registry = registry_with(&[]);
    let mut dock = fresh_dock(&registry);
    let default = dock.visible_panels();
    dock.toggle(&p("pad.notes"));
    dock.save_named("Cutting");
    dock.reset(&registry);
    assert_eq!(dock.visible_panels(), default);
    assert_eq!(dock.use_named("Cutting", &registry), Ok(()));
    assert!(!dock.is_visible(&p("pad.notes")));
    assert_eq!(dock.names(), ["Cutting"]);
    assert_eq!(dock.use_named("Ghost", &registry), Err(LayoutProblem::Unknown));
}

#[test]
fn layouts_round_trip_through_the_file() {
    let registry = registry_with(&[]);
    let path = scratch_dir().join(LAYOUTS_FILE);
    let (mut dock, messages) = Dock::load(path.clone(), &registry);
    assert!(messages.is_empty());
    dock.toggle(&p("shell.properties"));
    dock.save_named("Fitting");
    assert_eq!(dock.save().unwrap(), true);
    let (again, _) = Dock::load(path, &registry);
    assert_eq!(again.visible_panels(), dock.visible_panels());
    assert_eq!(again.names(), ["Fitting"]);
}

#[test]
fn a_layout_saved_for_other_panels_is_not_used() {
    let path = scratch_dir().join(LAYOUTS_FILE);
    let (mut dock, _) = Dock::load(path.clone(), &registry_with(&[&ExtraMod]));
    dock.save_named("Wide");
    dock.save().unwrap();
    let registry = registry_with(&[]);
    let (mut narrow, messages) = Dock::load(path, &registry);
    assert_eq!(messages.len(), 1);
    assert_eq!(narrow.visible_panels(), fresh_dock(&registry).visible_panels());
    assert_eq!(narrow.use_named("Wide", &registry), Err(LayoutProblem::Mismatch));
}

#[test]
fn unusable_saved_layout_falls_back_to_default_and_keeps_the_file() {
    let registry = registry_with(&[]);
    let path = scratch_dir().join(LAYOUTS_FILE);
    std::fs::write(&path, br#"{"format":"seamwright-layouts","version":1,"current":7,"named":{}}"#).unwrap();
    let (mut dock, messages) = Dock::load(path.clone(), &registry);
    assert!(messages.iter().any(|m| m.contains(LAYOUTS_FILE)), "{messages:?}");
    assert_eq!(dock.visible_panels(), fresh_dock(&registry).visible_panels());
    dock.save_named("Lost");
    assert_eq!(dock.save().unwrap(), false);
    assert_eq!(std::fs::read(&path).unwrap(), br#"{"format":"seamwright-layouts","version":1,"current":7,"named":{}}"#);
}

#[test]
fn focus_moves_through_visible_panels_in_order() {
    let mut dock = fresh_dock(&registry_with(&[]));
    assert_eq!(dock.focused(), None);
    let mut seen = Vec::new();
    for _ in 0..4 {
        dock.focus_next();
        seen.push(dock.focused().cloned().unwrap());
    }
    assert_eq!(seen, [p("pad.notes"), p("shell.document"), p("shell.properties"), p("pad.notes")]);
    dock.toggle(&p("shell.document"));
    dock.focus_next();
    assert_eq!(dock.focused(), Some(&p("shell.properties")));
}
```

Add to `src/seamwright-ui/src/shell_mod/tests.rs`:

```rust
#[test]
fn every_non_central_panel_gets_one_stable_toggle_command() {
    let (registry, toggles) = assemble_registry(&[&PadMod], &ShellBus::default()).unwrap();
    let expected: BTreeMap<CommandId, PanelId> = ["pad.notes", "shell.properties"].iter().map(|id| {
        let panel = PanelId::parse(id).unwrap();
        (toggle_panel_command(&panel), panel)
    }).collect();
    assert_eq!(toggles, expected);
    for command in toggles.keys() {
        assert!(registry.command(command).is_some());
        assert_eq!(command.to_string().len(), "shell.toggle_panel_".len() + 16);
    }
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(toggle_panel_command(&PanelId::parse("pad.notes").unwrap()), toggle_panel_command(&PanelId::parse("pad.notes").unwrap()));
}

#[test]
fn layout_and_focus_commands_post_their_requests() {
    let bus = ShellBus::default();
    let (registry, toggles) = assemble_registry(&[], &bus).unwrap();
    let mut s = Session::new(Arc::new(registry));
    s.run(&CommandId::parse("seamwright.new").unwrap(), &ParamValues::new(), None).unwrap();
    let name = |n: &str| ParamValues::from([(ParamName::new("name").unwrap(), Value::Text(n.into()))]);
    let toggle = toggles.keys().next().unwrap().to_string();
    let cases = [
        ("shell.reset_layout", ParamValues::new(), ShellRequest::ResetLayout),
        ("shell.save_layout", name("  Cutting "), ShellRequest::SaveLayout("Cutting".into())),
        ("shell.use_layout", name("Cutting"), ShellRequest::UseLayout("Cutting".into())),
        ("shell.focus_next_panel", ParamValues::new(), ShellRequest::FocusNextPanel),
        (toggle.as_str(), ParamValues::new(), ShellRequest::TogglePanel(PanelId::parse("shell.properties").unwrap())),
    ];
    for (id, params, request) in cases {
        s.run(&CommandId::parse(id).unwrap(), &params, None).unwrap();
        assert_eq!(bus.drain(), [request]);
        assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 0);
    }
    assert_eq!(s.run(&CommandId::parse("shell.save_layout").unwrap(), &name("   "), None), Err(CommandError::Failed(Message::parse("shell.layout_needs_name").unwrap())));
    assert!(s.registry().message(&QualifiedName::parse("shell.layout_needs_name").unwrap()).is_some());
    assert!(bus.drain().is_empty());
}
```

Change `shell_commands_and_panels_register_through_the_shell_mod` to build through `assemble_registry(&[], &bus)` and to expect, in order, `shell.quit`, `shell.next_document`, `shell.previous_document`, `shell.reset_layout`, `shell.save_layout`, `shell.use_layout`, `shell.focus_next_panel`, and the toggle for `shell.properties`.

`src/seamwright-ui/src/app/tests/layouts.rs` (add `mod layouts;` to `app/tests/mod.rs`):

```rust
#[test]
fn the_view_menu_lists_panels_layouts_and_layout_commands() {
    let mut shell = Shell::start();
    shell.click("View");
    for item in ["Save Layout…", "Use Layout…", "Reset Layout", "Focus Next Panel", "Panels", "Layouts"] {
        assert!(shell.has(item), "{item}");
    }
    shell.click("Panels");
    assert!(shell.has("Show or Hide Notes"));
    assert!(shell.has("Show or Hide Properties"));
}

#[test]
fn hiding_a_panel_from_its_tab_menu_runs_its_toggle() {
    let mut shell = Shell::start();
    shell.secondary_click("Notes");
    shell.click("Show or Hide Notes");
    assert!(!shell.app().visible_panels().contains(&PanelId::parse("pad.notes").unwrap()));
}

#[test]
fn a_saved_layout_is_offered_in_the_layouts_menu_and_applies() {
    let mut shell = Shell::start();
    shell.run(&toggle_of("pad.notes"), ParamValues::new());
    shell.run("shell.save_layout", ParamValues::from([(ParamName::new("name").unwrap(), Value::Text("Cutting".into()))]));
    assert!(shell.status().contains("Cutting"));
    shell.run("shell.reset_layout", ParamValues::new());
    shell.click("View");
    shell.click("Layouts");
    shell.click("Cutting");
    assert!(!shell.app().visible_panels().contains(&PanelId::parse("pad.notes").unwrap()));
}

#[test]
fn the_layout_survives_a_restart() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    shell.run(&toggle_of("pad.notes"), ParamValues::new());
    shell.click("File");
    shell.click("Quit");
    let shell = Shell::start_at(&root, |c| c);
    assert!(!shell.app().visible_panels().contains(&PanelId::parse("pad.notes").unwrap()));
}

#[test]
fn panels_without_a_view_draw_their_content() {
    let mut shell = Shell::start();
    assert!(shell.has("Note list"));
    assert!(shell.has("Objects: 0"));
    shell.click("Add Pin");
    assert!(shell.has("Objects: 1"));
}

#[test]
fn the_focus_command_outlines_the_next_panel() {
    let mut shell = Shell::start();
    shell.run("shell.focus_next_panel", ParamValues::new());
    assert_eq!(shell.app().focused_panel(), Some(PanelId::parse("pad.notes").unwrap()));
}
```

`toggle_of(panel: &str) -> String` is a documented helper returning `toggle_panel_command(&PanelId::parse(panel).unwrap()).to_string()`.
- [ ] **Step 3: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** to the Interfaces block and the layout rules.
- [ ] **Step 5: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-ui .claude/skills` then `git commit -m "Add docking panels, named layouts and panel toggles" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 9: Schema field editors and the property panel

The property panel is generated from each kind's parameter schema. It handles mixed values across a selection, and it writes only through `seamwright.set_param`, so every edit can be undone and a drag is one step.

**Files:**
- Create: `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/editors/tests.rs`, `src/seamwright-ui/src/properties.rs`, `src/seamwright-ui/src/properties/tests.rs`
- Modify: `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/generic_panel.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/generic_panel.rs`, `src/seamwright-ui/src/units.rs`; the `egui-rust` skill's `references/property-inspector-patterns.md` (background on mixed values and drag fields).

**Interfaces:**
- Consumes: Tasks 1, 2, 5, 6, 8; `seamwright_cmd::builtin::CMD_SET_PARAM`; `seamwright_doc::{Object, Catalog, ParamDef, ParamType, Value, Unit, GestureId}`.
- Produces:
  - The schema field editor items of the Public interface summary (`FieldValue`, `EditorEnv`, `ParamEdit`, `ParamChange`, `param_field`). `FieldValue`, `ParamEdit` and `ParamChange` derive `Clone`, `Debug` and `PartialEq`.
  - Crate-private helpers in `editors.rs`:
    - `number_text(value: Option<f64>, unit: Unit, units: &DisplayUnits, strings: &Strings) -> String`. It gives `units::display_number(units, unit, v)` for `Some(v)` (the stored value in display units with `decimals` places and a space and the suffix, no space when the suffix is empty), or `Text::FieldMixed` for `None`.
    - `common_params<'a>(objects: &[&'a Object], catalog: &'a Catalog) -> Vec<&'a ParamDef>`: the first object's kind parameters, in schema order, that every other object's kind also has under the same name with an equal `ParamType`.
    - `set_param_args(objects: &[ObjectId], param: &ParamName, edit: &ParamEdit) -> ParamValues`. `Set(v)` gives component `whole` and value `v`; `PointX(x)` gives `x` and `Value::mm(x)`; `PointY(y)` gives `y` and `Value::mm(y)`.
  - `PropertiesView`, registered by `ShellUiMod` for `shell.properties`.
  - `generic_panel` draws `PanelItem::Properties { object }` with the same editor for that one object, replacing the `Text::PanelObject` label. Remove that `Text` row and its `en.json` line.
- `FieldValue::from_values` rules:
  - An empty slice gives `Missing`.
  - Equal values give `Single`.
  - Points that differ give `MixedPoint`, with `x` set when every x is equal and `y` set when every y is equal.
  - Any other difference gives `Mixed`.
- Editor rules for `param_field` (each field carries the accessible name `param_label(env.owner, def)`; the two point fields carry `Text::FieldPointX` and `Text::FieldPointY` with `param` set to that label; every editor is disabled when `env.enabled` is false):
  - **Number.**
    - A drag field over display units: range is the schema's min and max in display units; decimals and suffix from `DisplayUnits`.
    - Speed per pixel: 0.1 mm, 0.5 degree, or 0.01 for dimensionless, each converted to display units.
    - It never rewrites a value outside its range (no clamping of the existing value) and commits typed text only on Enter or focus loss.
    - The custom formatter shows `number_text`. A `Mixed` value shows `Text::FieldMixed`, and the field holds the first object's value as its starting number.
    - It returns a change only when the field reports a change and the new display value differs from the old display value rounded to `decimals` places. The returned value is `from_display` of the new display value.
  - **Drag gestures.**
    - On drag start, store a fresh `GestureId` in egui temporary memory under the field's id. Every change during that drag returns `gesture: Some(id)`. On drag stop, remove it.
    - Typed commits return `gesture: None`.
  - **Int.** The same drag field over `i64`: speed 0.25 per pixel, range from the schema, no suffix.
  - **Point.** Two number fields in millimetres for x and y, giving `PointX` and `PointY`. Each shows `Text::FieldMixed` when its coordinate differs.
  - **Bool.** A checkbox drawn without its own text (the row label names it), indeterminate when `Mixed`. A click gives `Set(Bool(true))` when mixed, otherwise the negation.
  - **Text.**
    - A single-line or multi-line text field limited to `max_chars` characters. Mixed shows empty text with `Text::FieldMixed` as hint text.
    - The edit buffer lives in egui temporary memory while focused. It is committed on Enter (single-line only) or focus loss, and only when it differs from the original.
  - **Choice.** A combo box of `choice_label`s showing the current label, or `Text::FieldMixed`. Choosing the current single value returns nothing.
  - **FilePath.** A single-line text field over the path text, committed like Text, giving `Set(Path)`.
  - **Read-only, drawn disabled.** `Ref` shows `#<id>` or `Text::FieldNone`; `RefList` shows `Text::FieldItems`; `Blob` shows `Text::FieldBytes`; `Any` shows `Text::FieldMixed`.
- Property panel rules:
  - Objects are the active document's selection ids that exist, in selection order.
  - With none, the panel shows `Text::PropertiesNothingSelected`. With one, its heading is the kind label. With several, the heading is `Text::PropertiesObjects` with `count`.
  - One row per `common_params` entry: the label, then `param_field` with `FieldValue::from_values` over the objects' values and `owner = SchemaOwner::Kind(first object's kind)`.
  - A returned change queues `PanelContext::run_command(seamwright.set_param, set_param_args(..), change.gesture)`.
  - The row label is plain text that labels the field (`labelled_by`). A secondary click on the field opens a context menu with `Text::PropertiesResetToDefault`. Choosing it queues `set_param` with the parameter's default value and component `whole`; it is disabled when the parameter has no default.
  - On a focus request, the first editable field takes keyboard focus.

New `Text` rows: `FieldMixed` `field.mixed` "—"; `FieldPointX` `field.point_x` "{param} X"; `FieldPointY` `field.point_y` "{param} Y"; `PropertiesNothingSelected` `properties.nothing_selected` "Nothing selected"; `PropertiesObjects` `properties.objects` "{count} objects"; `PropertiesResetToDefault` `properties.reset_to_default` "Reset to Default". `Text::FieldNone`, `FieldItems` and `FieldBytes`, used by the read-only editors, already exist.

Fixtures added to `Shell` (documented):
- `select_all(&mut self) -> Vec<ObjectId>` selects every object of the active document in id order, then steps.
- `enter_value(&mut self, label: &str, text: &str)` clicks the field, selects its whole text, types `text` and presses Enter.
- `blur_after_focus(&mut self, label: &str)` clicks the field and presses Tab.
- `drag(&mut self, label: &str, dx: f32, steps: usize)` presses the primary button on the field, moves right by `dx` logical pixels in `steps` equal moves, one frame each, and releases.
- `is_checked(&self, label: &str) -> Option<bool>` returns `None` for an indeterminate checkbox.
- `choose(&mut self, combo: &str, option: &str)`.
- Free helpers `value_of(shell: &Shell, id: ObjectId, param: &str) -> Value` and `undo_len(shell: &Shell) -> usize`.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/editors/tests.rs`:

```rust
#[test]
fn field_values_report_agreement_and_mixture() {
    let (a, b) = (Value::mm(1.0), Value::mm(2.0));
    assert_eq!(FieldValue::from_values(&[]), FieldValue::Missing);
    assert_eq!(FieldValue::from_values(&[&a, &a]), FieldValue::Single(a.clone()));
    assert_eq!(FieldValue::from_values(&[&a, &b]), FieldValue::Mixed(a.clone()));
    let (p, q) = (Value::Point(DVec2::new(1.0, 2.0)), Value::Point(DVec2::new(1.0, 3.0)));
    assert_eq!(FieldValue::from_values(&[&p, &q]), FieldValue::MixedPoint { x: Some(1.0), y: None, first: DVec2::new(1.0, 2.0) });
    assert_eq!(FieldValue::from_values(&[&p, &p]), FieldValue::Single(p.clone()));
}

#[test]
fn number_text_uses_display_units_and_a_dash_for_mixed() {
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let cm = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
    assert_eq!(number_text(Some(123.4), Unit::Millimetre, &cm, &strings), "12.340 cm");
    assert_eq!(number_text(Some(std::f64::consts::PI), Unit::Radian, &cm, &strings), "180.00 °");
    assert_eq!(number_text(Some(0.5), Unit::Dimensionless, &cm, &strings), "0.500");
    assert_eq!(number_text(None, Unit::Millimetre, &cm, &strings), "—");
}

#[test]
fn set_param_args_name_the_component() {
    let ids = [ObjectId::from_raw(1).unwrap()];
    let width = ParamName::new("width").unwrap();
    let args = set_param_args(&ids, &width, &ParamEdit::PointX(5.0));
    assert_eq!(args.get(&ParamName::new("component").unwrap()), Some(&Value::Choice("x".into())));
    assert_eq!(args.get(&ParamName::new("value").unwrap()), Some(&Value::mm(5.0)));
    assert_eq!(args.get(&ParamName::new("objects").unwrap()), Some(&Value::RefList(ids.to_vec())));
    assert_eq!(args.get(&ParamName::new("param").unwrap()), Some(&Value::Text("width".into())));
    let whole = set_param_args(&ids, &width, &ParamEdit::Set(Value::Bool(true)));
    assert_eq!(whole.get(&ParamName::new("component").unwrap()), Some(&Value::Choice("whole".into())));
}
```

Add to the same file a test `common_params_keep_shared_names_with_equal_types`. It builds a session over `PadMod`, inserts one `pad.note` and one `pad.pin`, and asserts that `common_params` of the two gives exactly `["width"]`, and of the note alone gives the note's seven parameter names in schema order.

`src/seamwright-ui/src/properties/tests.rs` (documented helper `notes_shell(n: usize) -> (Shell, Vec<ObjectId>)`: `Shell::start()`, then `pad.add_note` `n` times with `anchor = (10.0 * i, 100.0 + i)` mm, then `select_all`):

```rust
#[test]
fn the_panel_lists_the_parameters_of_the_selection() {
    let (shell, _) = notes_shell(1);
    for label in ["Width", "Angle", "Title", "Pinned", "Style", "Anchor X", "Anchor Y", "Count"] {
        assert!(shell.has(label), "{label}");
    }
}

#[test]
fn nothing_selected_says_so() {
    assert!(Shell::start().has("Nothing selected"));
}

#[test]
fn typing_a_number_sets_it_on_every_selected_object_as_one_step() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Width", "25");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(25.0));
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn display_units_convert_typed_values() {
    let (mut shell, ids) = notes_shell(1);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    shell.step();
    shell.enter_value("Width", "2.5");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(25.0));
}

#[test]
fn editing_x_of_differing_points_keeps_each_y() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Anchor X", "5");
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(value_of(&shell, *id, "anchor"), Value::Point(DVec2::new(5.0, 100.0 + i as f64)));
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn untouched_fields_record_no_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    shell.run("seamwright.set_param", set_param_args(&ids, &ParamName::new("width").unwrap(), &ParamEdit::Set(Value::mm(10.123456))));
    let steps = undo_len(&shell);
    shell.blur_after_focus("Width");
    shell.drag("Width", 0.0, 2);
    shell.blur_after_focus("Title");
    assert_eq!(undo_len(&shell), steps);
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(10.123456));
    }
}

#[test]
fn a_number_drag_is_one_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.drag("Width", 40.0, 4);
    assert_eq!(undo_len(&shell), steps + 1);
    assert_ne!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
    assert_eq!(value_of(&shell, ids[0], "width"), value_of(&shell, ids[1], "width"));
}

#[test]
fn checkbox_choice_and_text_fields_write_through_commands() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.click("Pinned");
    shell.choose("Style", "Bold");
    shell.enter_value("Title", "Hem");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "pinned"), Value::Bool(true));
        assert_eq!(value_of(&shell, *id, "style"), Value::Choice("bold".into()));
        assert_eq!(value_of(&shell, *id, "title"), Value::Text("Hem".into()));
    }
    assert_eq!(undo_len(&shell), steps + 3);
}

#[test]
fn a_mixed_checkbox_is_indeterminate_and_a_click_sets_true() {
    let (mut shell, ids) = notes_shell(2);
    shell.run("seamwright.set_param", set_param_args(&ids[..1], &ParamName::new("pinned").unwrap(), &ParamEdit::Set(Value::Bool(true))));
    assert_eq!(shell.is_checked("Pinned"), None);
    shell.click("Pinned");
    assert_eq!(value_of(&shell, ids[1], "pinned"), Value::Bool(true));
}

#[test]
fn reset_to_default_from_the_row_menu() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Width", "30");
    shell.secondary_click("Width");
    shell.click("Reset to Default");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
}

#[test]
fn objects_of_different_kinds_show_only_shared_parameters() {
    let (mut shell, _) = notes_shell(1);
    shell.run("pad.add_pin", ParamValues::new());
    shell.select_all();
    assert!(shell.has("2 objects"));
    assert!(shell.has("Width"));
    assert!(!shell.has("Angle"));
}

#[test]
fn text_longer_than_the_limit_cannot_be_typed() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Title", &"a".repeat(40));
    assert_eq!(value_of(&shell, ids[0], "title"), Value::Text("a".repeat(32)));
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `editors.rs`, `properties.rs` and the fixture methods to the rules above.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Add the schema-driven property panel" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 10: Command invocation, parameter prompts, shortcut dispatch and the tool bar

One invocation path serves menus, the palette, toolbars, context menus and shortcuts. It asks for missing parameters through a native picker or a prompt generated from the command's schema. Tools show their options and prompt while active.

**Files:**
- Create: `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/shortcuts.rs`, `src/seamwright-ui/src/shortcuts/tests.rs`, `src/seamwright-ui/src/tool_bar.rs`, `src/seamwright-ui/src/tool_bar/tests.rs`
- Modify: `src/seamwright-ui/src/app.rs` (replace the simple `invoke`, add dispatch and the tool bar to `frame`), `src/seamwright-ui/src/status.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/panel_context.rs`.

**Interfaces:**
- Consumes: Tasks 6 to 9 (including `Strings::message`, `labels::command_error_text` and `labels::tool_error_text`); `seamwright_cmd::{Keymap, Action, KeyChord, Key, Modifiers, Platform, ToolDef, Prompt, PickKind, ToolInput, ToolProgress, CommandError, ToolError, builtin::{CMD_SAVE, CMD_SAVE_AS}}`. `Modifiers` is `{ command, control, alt, shift }`; `Keymap::lookup` normalizes the chord it is given for the keymap's platform.
- Produces:
  - `pub trait FileDialogs` exactly as in the Public interface summary, and `ShellConfig::with_file_dialogs(self, Box<dyn FileDialogs>) -> Self`.
  - Crate-private `ShellApp::invoke(&mut self, command: &CommandId)` and `ShellApp::start_tool(&mut self, tool: &ToolId)`, used by menus, panels, the palette, toolbars and shortcuts.
  - Crate-private `shortcuts::chord_from_key(key: egui::Key, modifiers: egui::Modifiers, platform: Platform) -> Option<KeyChord>`.
- **Invocation rules:**
  1. An unknown or disabled command sets `Text::StatusUnavailable`.
  2. The missing parameters are those whose `default` is `None`. With none, run with no parameters.
  3. When the only missing parameter is a `FilePath` and a `FileDialogs` provider is set, call `pick_open` (when `save` is false) or `pick_save` (when true). The title is the command's `command_text`, and `extensions` come from the schema. `suggested_name` is the active document's file name, else `Text::DocumentUntitled` plus `.` and the first extension. `None` means the user cancelled, and nothing runs. `Some(path)` runs with that parameter.
  4. Otherwise open the parameter prompt (below).
  5. **Extension rule.** A path for a `FilePath { save: true, .. }` with no extension gets the schema's first extension, added with `Path::with_extension`.
  6. **After a run.** `Err(CommandError::NoPath)` from `seamwright.save` invokes `seamwright.save_as`. Any other error sets `Text::StatusFailed`, with `command` set to `command_text` and `detail` set to `labels::command_error_text`. Success clears the status message.
- **Parameter prompt.**
  - A modal window titled with `command_text`. One row per parameter in schema order, drawn with `param_field` (owner `SchemaOwner::Command`). It starts from each default, or `FieldValue::Missing` for a required parameter.
  - `FilePath` rows also show a `Text::PromptBrowse` button when a provider exists; it fills the row from the picker.
  - Buttons `Text::PromptRun` and `Text::PromptCancel`. Enter runs and Escape cancels, unless a multi-line text field has focus.
  - Run first commits the field being edited. A required parameter still missing shows `Text::PromptMissing` inside the prompt, which stays open. Then the extension rule applies, then `ParamSchema::resolve`, whose error also shows inside the prompt. Otherwise the prompt closes and the command runs, with the after-run rules above.
  - The first field takes keyboard focus when the prompt opens.
- **Shortcut dispatch** runs at the start of `frame`, before any panel draws.
  - It is skipped entirely while egui wants keyboard input (a text field has focus), or while a modal window or the palette is open.
  - For each key-press event that is not a repeat, `chord_from_key` and `Keymap::lookup` give an action. A found action consumes the event: a command is invoked, a tool is started.
  - `Copy`, `Cut` and `Paste` events are treated as `Mod+C`, `Mod+X` and `Mod+V`, and consumed only when bound.
  - Before the keymap, while a tool is active, Escape cancels it, and Enter sends `ToolInput::Confirm` when the prompt accepts `Confirm`.
- **`chord_from_key` rules.**
  - Letters, digits, named keys and punctuation map to the matching `Key`.
  - A function key is recognised from `egui::Key::name()` at run time: a name that is `F` followed by a number from 1 to 24 gives `Key::Function(n)`. One parse covers all 24 keys, because egui names them in that form.
  - Any other key gives `None`.
  - On `MacOs`, `command` is the Cmd key (`mac_cmd`) and `control` is the Control key (`ctrl`), so `Ctrl+S` and `Mod+S` are different chords there.
  - On `Windows` and `Linux`, `command` is the Control key, `control` is false, and the Cmd/Windows key is ignored. The chord is then already normalized for those platforms, as `KeyChord::normalized` would leave it.
  - `alt` and `shift` map directly.
- **Tool bar.** While a tool is active, a top panel under the menu bar shows the tool's label and one `param_field` per `ToolDef::options` parameter (owner `SchemaOwner::Tool`).
  - Option values are remembered per tool for the session, starting from the defaults. A change stores the new value and restarts the tool with `Session::start_tool(tool, remembered)`.
  - Option changes in a frame are applied before that frame's prompt buttons.
  - Starting a tool from anywhere uses its remembered options.
- **Prompt in the status bar.** While a tool is active, the status bar's left side shows `strings.message` of the tool's `Prompt::message`, then:
  - for a `PickKind::Value { name }`, a `param_field` for the tool command's parameter `name` and a `Text::ToolApply` button that sends `ToolInput::Value`;
  - for `Confirm`, a `Text::ToolConfirm` button;
  - always a `Text::ToolCancel` button.
  - Tool errors set `Text::StatusFailed`, with `command` set to the tool label and `detail` set to `labels::tool_error_text`.

New `Text` rows: `PromptRun` `prompt.run` "Run"; `PromptCancel` `prompt.cancel` "Cancel"; `PromptBrowse` `prompt.browse` "Browse…"; `PromptMissing` `prompt.missing` "{param} is required"; `ToolApply` `tool.apply` "Apply"; `ToolConfirm` `tool.confirm` "Confirm"; `ToolCancel` `tool.cancel` "Cancel Tool".

Fixtures added (documented):
- `FakeDialogs`, a `Clone` `FileDialogs` sharing `Arc<Mutex<..>>` state, with `answer_open(&self, Option<PathBuf>)`, `answer_save(&self, Option<PathBuf>)` (queued answers; an empty queue answers `None`) and `calls(&self) -> Vec<DialogCall>`.
- `DialogCall`: `Open { title: String, extensions: Vec<String> }`, `Save { title: String, extensions: Vec<String>, suggested: String }`.
- `Shell::start_with_dialogs() -> (Shell, FakeDialogs)`.
- `Shell::press(&mut self, chord: &str)` sends one press and one release with the modifiers of `Platform::current()`: `command` is `mac_cmd` on macOS and `ctrl` elsewhere (with egui's `command` flag set in both cases), `control` is `ctrl` on every platform, and `alt` and `shift` map directly.
- `Shell::press_held(&mut self, chord: &str, repeats: usize)` sends one press, `repeats` repeat presses and one release.
- `Shell::send(&mut self, event: egui::Event)`.
- `Shell::type_text(&mut self, text: &str)` types into the focused widget.
- `Shell::type_into(&mut self, label: &str, text: &str)` clicks the field, selects all and types, without Enter.
- `egui_key(key: Key) -> egui::Key`, the reverse of `chord_from_key` for tests, and `all_keys() -> Vec<Key>` (every `Key` variant, with `Function(1..=24)`).
- PadMod gains command `pad.label_file` ("Label File…"; `path: FilePath { save: false, extensions: ["txt"] }` required and `label: Text { multiline: false, max_chars: 32 }` required). It inserts a note whose `title` is `label`.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/invoke/tests.rs` (documented helper `param_text(shell: &Shell, command: &str, param: &str) -> String`, which returns the prompt label `Strings::param_label` gives that command parameter):

```rust
#[test]
fn a_command_missing_only_a_file_path_opens_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.click("File");
    shell.click("Save As…");
    assert!(path.is_file());
    assert_eq!(dialogs.calls(), [DialogCall::Save { title: "Save As…".into(), extensions: vec!["seamwright".into()], suggested: "Untitled.seamwright".into() }]);
    assert_eq!(shell.app().session().active_document().unwrap().path(), Some(path.as_path()));
}

#[test]
fn cancelling_the_picker_runs_nothing() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Save As…");
    assert_eq!(shell.app().session().active_document().unwrap().path(), None);
    assert_eq!(shell.status(), "");
}

#[test]
fn save_without_a_path_continues_as_save_as() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Save { .. }]));
}

#[test]
fn a_save_path_without_an_extension_gets_the_first_one() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(Some(shell.root().join("front")));
    shell.press("Mod+Shift+S");
    assert!(shell.root().join("front.seamwright").is_file());
}

#[test]
fn without_a_picker_the_prompt_asks_for_the_path() {
    let mut shell = Shell::start();
    let path = shell.root().join("front.seamwright");
    shell.run("seamwright.save_as", ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path.clone()))]));
    shell.click("File");
    shell.click("Open…");
    let label = param_text(&shell, "seamwright.open", "path");
    shell.type_into(&label, path.to_str().unwrap());
    shell.click("Run");
    assert_eq!(shell.app().session().documents().count(), 2);
    assert!(!shell.has("Run"));
}

#[test]
fn the_prompt_asks_for_missing_text_and_runs_on_enter() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Enter");
    assert!(shell.status().contains("Cutting"));
    assert!(!shell.has("Run"));
}

#[test]
fn run_with_a_required_value_missing_explains_inside_the_prompt() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.click("Run");
    assert!(shell.has("Name is required"));
    assert!(shell.has("Run"));
}

#[test]
fn escape_closes_the_prompt_without_running() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Escape");
    assert!(!shell.has("Run"));
    assert_eq!(shell.status(), "");
}

#[test]
fn browse_fills_a_path_row_from_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    shell.click("Browse…");
    shell.type_into(&param_text(&shell, "pad.label_file", "label"), "Hem");
    shell.click("Run");
    let doc = shell.app().session().active_document().unwrap().editor().document();
    assert_eq!(doc.objects().next().unwrap().value(&ParamName::new("title").unwrap()), Some(&Value::Text("Hem".into())));
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Open { .. }]));
}
```

`src/seamwright-ui/src/shortcuts/tests.rs`:

```rust
#[test]
fn every_key_round_trips_through_the_toolkit_key() {
    for key in all_keys() {
        let chord = chord_from_key(egui_key(key), egui::Modifiers::NONE, Platform::Linux);
        assert_eq!(chord, Some(KeyChord::new(key, Modifiers::default()).unwrap()), "{key:?}");
    }
}

#[test]
fn the_command_modifier_follows_the_platform() {
    let ctrl = egui::Modifiers { ctrl: true, ..egui::Modifiers::NONE };
    let cmd = egui::Modifiers { mac_cmd: true, ..egui::Modifiers::NONE };
    let mod_s = KeyChord::parse("Mod+S").unwrap();
    assert_eq!(chord_from_key(egui::Key::S, ctrl, Platform::Windows), Some(mod_s));
    assert_eq!(chord_from_key(egui::Key::S, ctrl, Platform::Linux), Some(mod_s));
    assert_eq!(chord_from_key(egui::Key::S, cmd, Platform::MacOs), Some(mod_s));
    let ctrl_s = KeyChord::parse("Ctrl+S").unwrap();
    assert_eq!(chord_from_key(egui::Key::S, ctrl, Platform::MacOs), Some(ctrl_s));
    assert_ne!(ctrl_s, mod_s);
    let both = egui::Modifiers { ctrl: true, mac_cmd: true, ..egui::Modifiers::NONE };
    assert_eq!(chord_from_key(egui::Key::S, both, Platform::MacOs), KeyChord::parse("Mod+Ctrl+S").ok());
    assert_eq!(chord_from_key(egui::Key::S, both, Platform::Windows), Some(mod_s));
}

#[test]
fn the_keymap_runs_the_bound_command_and_starts_bound_tools() {
    let mut shell = Shell::start();
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
    let tool = ToolId::parse("pad.stamp").unwrap();
    shell.app_mut().session_mut().keymap_mut().bind(KeyChord::parse("Mod+K").unwrap(), Action::Tool(tool.clone()));
    shell.press("Mod+K");
    assert_eq!(shell.app().session().active_tool(), Some(&tool));
}

#[test]
fn shortcuts_do_not_fire_while_a_text_field_has_focus() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.select_all();
    shell.click("Title");
    shell.type_text("s");
    shell.press("Mod+N");
    shell.press("Mod+Z");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 1);
}

#[test]
fn a_held_key_runs_its_command_once() {
    let mut shell = Shell::start();
    shell.press_held("Mod+N", 3);
    assert_eq!(shell.app().session().documents().count(), 2);
}

#[test]
fn copy_cut_and_paste_events_reach_the_keymap() {
    let mut shell = Shell::start();
    let add = Action::Command(CommandId::parse("pad.add_note").unwrap());
    shell.app_mut().session_mut().keymap_mut().bind(KeyChord::parse("Mod+C").unwrap(), add.clone());
    shell.app_mut().session_mut().keymap_mut().bind(KeyChord::parse("Mod+V").unwrap(), add);
    shell.send(egui::Event::Copy);
    shell.send(egui::Event::Paste("text".into()));
    shell.send(egui::Event::Cut);
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 2);
}

#[test]
fn shortcuts_wait_while_a_prompt_is_open() {
    let mut shell = Shell::start();
    shell.click("View");
    shell.click("Save Layout…");
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
}
```

`src/seamwright-ui/src/tool_bar/tests.rs` (documented helper `stamp_shell() -> Shell`: `Shell::start()`, then Tools, then Stamp):

```rust
#[test]
fn an_active_tool_shows_its_prompt_options_and_buttons() {
    let shell = stamp_shell();
    for label in ["Pick a point or confirm", "Count", "Anchor X", "Anchor Y", "Apply", "Confirm", "Cancel Tool"] {
        assert!(shell.has(label), "{label}");
    }
}

#[test]
fn confirm_finishes_the_tool_through_its_command() {
    let mut shell = stamp_shell();
    shell.click("Confirm");
    let s = shell.app().session();
    assert_eq!(s.active_tool(), None);
    assert_eq!(s.active_document().unwrap().editor().document().len(), 1);
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 1);
}

#[test]
fn enter_confirms_and_escape_cancels() {
    let mut shell = stamp_shell();
    shell.press("Enter");
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 1);
    shell.click("Tools");
    shell.click("Stamp");
    shell.press("Escape");
    assert_eq!(shell.app().session().active_tool(), None);
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 1);
}

#[test]
fn a_value_pick_is_typed_in_the_prompt() {
    let mut shell = stamp_shell();
    shell.type_into("Anchor X", "5");
    shell.type_into("Anchor Y", "7");
    shell.click("Apply");
    let doc = shell.app().session().active_document().unwrap().editor().document();
    assert_eq!(doc.objects().next().unwrap().value(&ParamName::new("anchor").unwrap()), Some(&Value::Point(DVec2::new(5.0, 7.0))));
}

#[test]
fn changing_an_option_restarts_the_tool_and_is_remembered() {
    let mut shell = stamp_shell();
    shell.type_into("Count", "3");
    shell.click("Confirm");
    shell.click("Tools");
    shell.click("Stamp");
    shell.click("Confirm");
    let doc = shell.app().session().active_document().unwrap().editor().document();
    let counts: Vec<_> = doc.objects().map(|o| o.value(&ParamName::new("count").unwrap()).cloned()).collect();
    assert_eq!(counts, [Some(Value::Int(3)), Some(Value::Int(3))]);
}
```
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** the three modules and the fixtures to the rules above. Route `PanelEffect::Invoke`, menu clicks and the Tools menu's tool entries through `ShellApp::invoke` and `ShellApp::start_tool`.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS, including every earlier interface test. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Invoke commands with prompts, dispatch shortcuts and show the tool bar" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 11: The command palette and the document area context menu

**Files:**
- Create: `src/seamwright-ui/src/palette.rs`, `src/seamwright-ui/src/palette/tests.rs`
- Modify: `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/document_area.rs`, `src/seamwright-ui/src/shortcuts.rs` (skip dispatch while the palette is open), `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/labels.rs`.

**Interfaces:**
- Consumes: Tasks 6 to 10.
- Produces:
  - A `ShellMod` command `shell.command_palette` ("Command Palette…", `Mod+Shift+P`, always enabled), registered first among the shell commands, that pushes a new `ShellRequest::OpenPalette`. `ShellUiMod` places it first in `View`.
  - Crate-private `pub(crate) fn fuzzy_score(query: &str, label: &str) -> Option<u32>`:
    - Case-insensitive.
    - Matches the query's characters, spaces skipped, left to right, each at its leftmost position after the previous match.
    - Each matched character scores 1, plus 5 when it starts a word (index 0, or the previous character is not alphanumeric), plus 3 when it directly follows the previous matched character.
    - `None` when a character cannot be matched. An empty query scores `Some(0)`.
  - Crate-private `pub(crate) fn rank(labels: &[&str], query: &str) -> Vec<usize>`: indices of the matching labels. Labels equal to the query, ignoring case and surrounding spaces, come first; the rest follow by score, highest first. Ties keep the input order.
  - Crate-private `PaletteEntry { label: String, detail: Option<String>, enabled: bool, action: PaletteAction }` and `PaletteAction`: `Command(CommandId)`, `Tool(ToolId)`, `Layout(String)`.
  - Test-only accessors on `ShellApp`, each `#[cfg(test)] pub(crate)`: `palette_labels(&self) -> Option<Vec<String>>` (`None` when closed; the shown entries in order) and `palette_choice(&self) -> Option<usize>`.
- **Entries**, in this order:
  - every non-internal command in registry order (label `command_text`; detail `shortcut_text`; enabled `is_enabled`);
  - every tool (label `tool_label`; detail its shortcut);
  - every saved layout name (label `Text::PaletteLayout`; always enabled).
- **Palette window.**
  - It opens near the top centre of the window with a query field that has keyboard focus (accessible name `Text::PaletteQuery`). It lists the ranked entries, highlighting the current choice, and shows each entry's label, detail and enabled state. Disabled entries are drawn greyed.
  - The choice starts at 0 and resets to 0 when the query changes. Up and Down move it within the list.
  - Enter or a click chooses an entry:
    - a command is invoked;
    - a tool is started;
    - a layout queues `Run` of `shell.use_layout` with its name;
    - a disabled entry sets `Text::StatusUnavailable` and runs nothing.
  - Choosing closes the palette, and so does Escape.
- **Document area context menu.** A secondary click in the `shell.document` pane opens `command_menu_item` entries for `seamwright.new`, `seamwright.open` and `shell.command_palette`. The pane's interactive area carries the accessible name `Text::DocumentArea`.

New `Text` rows: `PaletteQuery` `palette.query` "Search commands"; `PaletteLayout` `palette.layout` "Layout: {name}"; `DocumentArea` `document.area` "Document area". Add the `en.json` line for `command.shell.command_palette`.

Fixture: `Shell::secondary_click_document_area(&mut self)` sends a secondary press and release at the centre of the rectangle of the node labelled "Document area", whatever its role, then steps.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/palette/tests.rs`:

```rust
#[test]
fn fuzzy_score_prefers_word_starts_and_runs() {
    assert_eq!(fuzzy_score("", "Save"), Some(0));
    assert_eq!(fuzzy_score("save", "Save"), Some(18));
    assert_eq!(fuzzy_score("sa", "Save As…"), Some(10));
    assert_eq!(fuzzy_score("sa", "Reset Layout"), Some(2));
    assert_eq!(fuzzy_score("SL", "Save Layout…"), Some(12));
    assert_eq!(fuzzy_score("s l", "Save Layout…"), Some(12));
    assert_eq!(fuzzy_score("xyz", "Save"), None);
}

#[test]
fn ranking_orders_by_score_and_keeps_input_order_on_ties() {
    assert_eq!(rank(&["Reset Layout", "Save As…", "Save", "Quit"], "sa"), [1, 2, 0]);
    assert_eq!(rank(&["Save As…", "Save Layout…", "Save"], "save"), [2, 0, 1]);
    assert_eq!(rank(&["B", "A"], ""), [0, 1]);
}

#[test]
fn the_palette_lists_every_listed_command_tool_and_layout() {
    let mut shell = Shell::start();
    shell.run("shell.save_layout", ParamValues::from([(ParamName::new("name").unwrap(), Value::Text("Cutting".into()))]));
    shell.press("Mod+Shift+P");
    let labels = shell.app().palette_labels().unwrap();
    for expected in ["New", "Open…", "Save", "Quit", "Command Palette…", "Show or Hide Notes", "Add Note", "Stamp", "Layout: Cutting"] {
        assert!(labels.iter().any(|l| l == expected), "{expected} in {labels:?}");
    }
    assert!(!labels.iter().any(|l| l == "Set property" || l == "Open recovered copy"));
}

#[test]
fn typing_filters_and_enter_runs_the_top_entry() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("add no");
    assert_eq!(shell.app().palette_labels().unwrap()[0], "Add Note");
    shell.press("Enter");
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().len(), 1);
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn arrow_keys_move_the_choice_and_escape_closes() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    assert_eq!(shell.app().palette_choice(), Some(0));
    shell.press("Down");
    shell.press("Down");
    shell.press("Up");
    assert_eq!(shell.app().palette_choice(), Some(1));
    shell.press("Escape");
    assert_eq!(shell.app().palette_labels(), None);
    assert_eq!(shell.app().session().documents().count(), 1);
}

#[test]
fn a_disabled_entry_is_shown_and_does_not_run() {
    let mut shell = Shell::start();
    shell.press("Mod+Shift+P");
    shell.type_text("undo");
    assert_eq!(shell.app().palette_labels().unwrap()[0], "Undo");
    shell.press("Enter");
    assert_eq!(shell.status(), "Undo is not available now");
    assert_eq!(shell.app().palette_labels(), None);
}

#[test]
fn the_document_area_context_menu_offers_new_open_and_the_palette() {
    let mut shell = Shell::start();
    shell.secondary_click_document_area();
    for item in ["New", "Open…", "Command Palette…"] {
        assert!(shell.has(item), "{item}");
    }
    shell.click("Command Palette…");
    assert!(shell.app().palette_labels().is_some());
}
```

Add to `shell_mod/tests.rs`: a test that running `shell.command_palette` posts `OpenPalette` and leaves the document unchanged. Update `shell_commands_and_panels_register_through_the_shell_mod` for the new first command.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Add the command palette and the document area context menu" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 12: Preferences window, themes and the keymap editor

**Files:**
- Create: `src/seamwright-ui/src/prefs_window.rs`, `src/seamwright-ui/src/prefs_window/tests.rs`, `src/seamwright-ui/src/theme.rs`, `src/seamwright-ui/src/theme/tests.rs`
- Modify: `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/shortcuts.rs` (skip dispatch while a shortcut is being captured), `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/navigation.rs`, `src/seamwright-ui/src/units.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/shortcuts.rs`.

**Interfaces:**
- Consumes: Tasks 5 to 11.
- Produces:
  - A `ShellMod` command `shell.preferences` ("Preferences…", `Mod+Comma`, always enabled), registered after `shell.command_palette`, pushing a new `ShellRequest::OpenPreferences`. `ShellUiMod` places it in `Edit` after `seamwright.redo`.
  - Crate-private `theme` module:
    - `contrast_ratio(a: egui::Color32, b: egui::Color32) -> f64` uses the WCAG 2.x formula. Linearise each sRGB channel (c / 255): `c / 12.92` when c ≤ 0.04045, else `((c + 0.055) / 1.055)^2.4`. Then `L = 0.2126 R + 0.7152 G + 0.0722 B`, and the ratio is `(L_light + 0.05) / (L_dark + 0.05)`.
    - `shell_visuals(dark: bool) -> egui::Visuals` starts from egui's dark or light visuals and sets `widgets.active.bg_stroke` to width 2.0 logical pixels, coloured `Color32::from_rgb(110, 170, 255)` when dark and `Color32::from_rgb(0, 90, 200)` when light. egui draws a focused widget with its `active` visuals, so this stroke is the focus outline.
    - `apply_theme(ctx: &egui::Context, choice: ThemeChoice)` installs `shell_visuals` for both themes and sets the theme preference (system, light or dark).
  - Test-only `ShellApp` accessor `#[cfg(test)] pub(crate) fn preferences_open(&self) -> bool`, and fixture `Shell::is_dark(&self) -> bool`, which reads the harness context's current visuals.
- **Startup and changes.** The theme is applied on the first frame, and again whenever it changes. Each change in the window updates `Preferences`, applies at once, and saves the preferences file. A not-writable file stays untouched, and its message was already shown at start.
- **Window.** A window titled `Text::PrefsTitle`, with a page list on the left (selectable entries `Text::PrefsAppearance`, `PrefsLanguage`, `PrefsUnits`, `PrefsKeyboard`, `PrefsNavigation`) and the page on the right. Escape closes it unless a shortcut is being captured.
- **Appearance.** Three radio buttons: `Text::PrefsThemeSystem`, `PrefsThemeLight`, `PrefsThemeDark`.
- **Language.** One radio button per `Strings::languages()` entry, labelled with its name. Choosing one calls `set_language`, so every string changes on the next frame.
- **Units.**
  - Combo `Text::PrefsLength` with `Text::UnitMillimetres`, `UnitCentimetres`, `UnitInches`.
  - Combo `Text::PrefsAngle` with `Text::UnitDegrees`, `UnitRadians`.
- **Keyboard.**
  - **Filter.** A field (`Text::PrefsFilter`) keeps the rows whose label contains the filter text, ignoring case.
  - **Registry conflicts.** Each `Session::keymap_conflicts()` entry is listed as `Text::PrefsRegistryConflict`.
  - **Rows.** One row per non-internal command (label `command_text`), then per tool. Each row shows the action label, one button per chord (showing `KeyChord::label(platform)`; accessible name `Text::PrefsRemoveShortcut` with `chord` and `action`) that unbinds that chord, and a button `Text::PrefsAddShortcut` with `action`.
  - **Capture.** Add starts capture and shows `Text::PrefsPressKeys`. While capturing, shortcut dispatch is skipped. The next non-repeat key press becomes the chord through `chord_from_key`; Escape cancels.
  - **Taken chord.** A chord bound to another action shows `Text::PrefsAlreadyUsed` with `chord` and the other action's label, and buttons `Text::PrefsReplace` (bind, replacing it) and `Text::PromptCancel`. A free chord is bound at once.
  - **Reset.** `Text::PrefsResetShortcuts` rebuilds the keymap from the registry defaults with `Keymap::from_registry(registry, platform)`, where `platform` is the shell's `Platform::current()`.
  - **Saving.** After every keymap change, `prefs.keymap = KeymapOverrides::diff(defaults, current)` is saved.
- **Navigation.**
  - For each `NavAction`:
    - a combo `Text::PrefsNavButton` with `action`, offering `Text::PrefsButtonNone`, `PrefsButtonPrimary`, `PrefsButtonMiddle`, `PrefsButtonSecondary`;
    - three checkboxes `Text::PrefsNavModifier` with `modifier` and `action`, for the command key (`Modifiers::command`), Alt and Shift. The window offers no checkbox for `Modifiers::control`: on Windows and Linux it is the command key, and on macOS a Control-click is the system's secondary click. A gesture keeps the `control` value it was loaded with;
    - a combo `Text::PrefsNavHeldKey` with `action`, offering `Text::PrefsButtonNone` and the Space key's `KeyChord::label`.
  - Modifier names: `Text::ModifierCtrl` and `ModifierAlt` on Windows and Linux; `ModifierCmd` and `ModifierOption` on macOS; `ModifierShift` everywhere.
  - A combo `Text::PrefsNavWheel` offers `Text::NavZoom` and `NavPan`.
  - Each pair from `NavigationMap::conflicts` is listed as `Text::PrefsNavConflict`.
  - Choosing `None` as the button clears the gesture. Choosing a button for a cleared gesture creates one with no modifiers and no held key.

New `Text` rows (key, English): `PrefsTitle` `prefs.title` "Preferences"; `PrefsAppearance` `prefs.appearance` "Appearance"; `PrefsLanguage` `prefs.language` "Language"; `PrefsUnits` `prefs.units` "Units"; `PrefsKeyboard` `prefs.keyboard` "Keyboard"; `PrefsNavigation` `prefs.navigation` "Navigation"; `PrefsThemeSystem` `prefs.theme_system` "Follow System"; `PrefsThemeLight` `prefs.theme_light` "Light"; `PrefsThemeDark` `prefs.theme_dark` "Dark"; `PrefsLength` `prefs.length` "Length"; `PrefsAngle` `prefs.angle` "Angle"; `UnitMillimetres` `unit.millimetres` "Millimetres"; `UnitCentimetres` `unit.centimetres` "Centimetres"; `UnitInches` `unit.inches` "Inches"; `UnitDegrees` `unit.degrees` "Degrees"; `UnitRadians` `unit.radians` "Radians"; `PrefsFilter` `prefs.filter` "Filter"; `PrefsRegistryConflict` `prefs.registry_conflict` "{chord}: {kept} keeps it; {dropped} has no shortcut"; `PrefsRemoveShortcut` `prefs.remove_shortcut` "Remove {chord} from {action}"; `PrefsAddShortcut` `prefs.add_shortcut` "Add Shortcut for {action}"; `PrefsPressKeys` `prefs.press_keys` "Press the new shortcut, or Escape to cancel"; `PrefsAlreadyUsed` `prefs.already_used` "{chord} is already used by {action}"; `PrefsReplace` `prefs.replace` "Replace"; `PrefsResetShortcuts` `prefs.reset_shortcuts` "Reset All Shortcuts"; `PrefsNavButton` `prefs.nav_button` "Button for {action}"; `PrefsNavModifier` `prefs.nav_modifier` "{modifier} for {action}"; `PrefsNavHeldKey` `prefs.nav_held_key` "Held Key for {action}"; `PrefsNavWheel` `prefs.nav_wheel` "Mouse Wheel"; `PrefsNavConflict` `prefs.nav_conflict` "{first} and {second} use the same gesture"; `PrefsButtonNone` `prefs.button_none` "None"; `PrefsButtonPrimary` `prefs.button_primary` "Primary Button"; `PrefsButtonMiddle` `prefs.button_middle` "Middle Button"; `PrefsButtonSecondary` `prefs.button_secondary` "Secondary Button"; `NavPan` `nav.pan` "Pan"; `NavZoom` `nav.zoom` "Zoom"; `NavOrbit` `nav.orbit` "Orbit"; `ModifierCtrl` `modifier.ctrl` "Ctrl"; `ModifierCmd` `modifier.cmd` "Cmd"; `ModifierAlt` `modifier.alt` "Alt"; `ModifierOption` `modifier.option` "Option"; `ModifierShift` `modifier.shift` "Shift". Add the `en.json` line for `command.shell.preferences`.

Fixture: a documented one-off engine mod `ClashMod` (namespace `clash`, section version 1, command `clash.again` labelled `"Again"` with default shortcut `Mod+N`).

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/theme/tests.rs`:

```rust
#[test]
fn contrast_ratio_matches_the_wcag_formula() {
    assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(Color32::from_rgb(119, 119, 119), Color32::WHITE) - 4.48).abs() < 0.01);
    assert!((contrast_ratio(Color32::RED, Color32::RED) - 1.0).abs() < 1e-9);
}

#[test]
fn the_focus_outline_is_wide_and_visible_in_both_themes() {
    for dark in [false, true] {
        let v = shell_visuals(dark);
        let stroke = v.widgets.active.bg_stroke;
        assert!(stroke.width >= 2.0);
        assert!(contrast_ratio(stroke.color, v.panel_fill) >= 3.0, "dark {dark}");
        assert!(contrast_ratio(stroke.color, v.window_fill) >= 3.0, "dark {dark}");
    }
}
```

`src/seamwright-ui/src/prefs_window/tests.rs` (documented helpers: `open_page(shell: &mut Shell, page: &str)` clicks Edit, then Preferences…, then the page; `stored_prefs(shell: &Shell) -> Preferences` reads `preferences.json` from disk through `SettingsFile` and `prefs::from_json`; `chord_label(text: &str) -> String` is `KeyChord::parse(text).unwrap().label(Platform::current())`):

```rust
#[test]
fn preferences_open_from_the_edit_menu_with_five_pages() {
    let mut shell = Shell::start();
    shell.click("Edit");
    shell.click("Preferences…");
    for page in ["Appearance", "Language", "Units", "Keyboard", "Navigation"] {
        assert!(shell.has(page), "{page}");
    }
    shell.press("Escape");
    assert!(!shell.app().preferences_open());
}

#[test]
fn choosing_a_theme_applies_it_and_persists() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    open_page(&mut shell, "Appearance");
    shell.click("Dark");
    assert!(shell.is_dark());
    assert_eq!(stored_prefs(&shell).theme, ThemeChoice::Dark);
    let shell = Shell::start_at(&root, |c| c);
    assert_eq!(shell.app().preferences().theme, ThemeChoice::Dark);
    assert!(shell.is_dark());
}

#[test]
fn switching_language_applies_without_restart() {
    let root = scratch_dir();
    let xx = StringTable::parse(r#"{"language":"xx","name":"Test language","strings":{"menu.file":"Xfile"}}"#).unwrap();
    let mut shell = Shell::start_at(&root, |c| c.with_string_table(xx));
    open_page(&mut shell, "Language");
    shell.click("Test language");
    assert!(shell.has("Xfile"));
    assert!(!shell.has("File"));
    assert_eq!(stored_prefs(&shell).language, "xx");
}

#[test]
fn units_change_the_property_panel() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    let ids = shell.select_all();
    open_page(&mut shell, "Units");
    shell.choose("Length", "Centimetres");
    shell.press("Escape");
    shell.enter_value("Width", "2");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(20.0));
    assert_eq!(stored_prefs(&shell).units.length, LengthUnit::Centimetre);
}

#[test]
fn adding_a_shortcut_that_is_taken_asks_before_replacing() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click("Add Shortcut for New");
    shell.press("Mod+S");
    assert!(shell.has(&format!("{} is already used by Save", chord_label("Mod+S"))));
    shell.click("Replace");
    let new = Action::Command(CommandId::parse("seamwright.new").unwrap());
    let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    assert_eq!(shell.app().session().keymap().lookup(&KeyChord::parse("Mod+S").unwrap()), Some(&new));
    assert!(shell.app().session().keymap().chords_for(&save).is_empty());
    assert_eq!(stored_prefs(&shell).keymap.bound, [(KeyChord::parse("Mod+S").unwrap(), new)]);
}

#[test]
fn capturing_a_shortcut_suspends_the_keymap_and_cancel_keeps_it() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click("Add Shortcut for Quit");
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert!(shell.has(&format!("{} is already used by New", chord_label("Mod+N"))));
    shell.click("Cancel");
    assert_eq!(shell.app().session().keymap().lookup(&KeyChord::parse("Mod+N").unwrap()), Some(&Action::Command(CommandId::parse("seamwright.new").unwrap())));
}

#[test]
fn removing_and_resetting_shortcuts() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click(&format!("Remove {} from New", chord_label("Mod+N")));
    assert_eq!(shell.app().session().keymap().lookup(&KeyChord::parse("Mod+N").unwrap()), None);
    assert_eq!(stored_prefs(&shell).keymap.unbound, [KeyChord::parse("Mod+N").unwrap()]);
    shell.click("Reset All Shortcuts");
    assert!(shell.app().session().keymap().lookup(&KeyChord::parse("Mod+N").unwrap()).is_some());
    assert!(stored_prefs(&shell).keymap.is_empty());
}

#[test]
fn registry_conflicts_are_listed() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root, |c| c.with_mod(Box::new(ClashMod)));
    open_page(&mut shell, "Keyboard");
    assert!(shell.has(&format!("{}: New keeps it; Again has no shortcut", chord_label("Mod+N"))));
}

#[test]
fn navigation_gestures_are_editable_and_conflicts_are_shown() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Navigation");
    shell.click("Shift for Orbit");
    assert!(shell.has("Pan and Orbit use the same gesture"));
    assert_eq!(stored_prefs(&shell).navigation.orbit, stored_prefs(&shell).navigation.pan);
    shell.choose("Button for Zoom", "Primary Button");
    assert_eq!(stored_prefs(&shell).navigation.zoom.map(|g| g.button), Some(PointerButton::Primary));
}

#[test]
fn an_unwritable_preferences_file_is_left_alone_after_changes() {
    let root = scratch_dir();
    let path = AppDirs::at(&root).config.join(PREFERENCES_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    let mut shell = Shell::start_at(&root, |c| c);
    open_page(&mut shell, "Appearance");
    shell.click("Dark");
    assert!(shell.is_dark());
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}
```

The modifier label "Shift" is the same on every platform, so the navigation test does not branch on the platform. Add to `shell_mod/tests.rs` a test that `shell.preferences` posts `OpenPreferences`, and update the registration-order test.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Add the preferences window with themes, languages, units, keys and navigation" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 13: Autosave, crash recovery, recent files, session restore, closing and quitting

**Files:**
- Create: `src/seamwright-ui/src/recovery_ui.rs`, `src/seamwright-ui/src/recovery_ui/tests.rs`, `src/seamwright-ui/src/app/tests/lifecycle.rs`
- Modify: `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/palette.rs`, `src/seamwright-ui/src/invoke.rs` (recent files after a run; `UnsavedChanges` opens the close dialog), `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `.claude/skills/seamwright-codebase-cmd/SKILL.md`; `src/seamwright-cmd/src/recovery.rs`; `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/invoke.rs`, `src/seamwright-ui/src/settings_file.rs`, `src/seamwright-ui/src/dock.rs`.

**Interfaces:**
- Consumes: Tasks 2, 3, 5, 8, 10, 11; `seamwright_cmd::recovery::{RecoveryStore, CrashedRun, RecoveredDocument}`, `seamwright_cmd::builtin::{CMD_OPEN, CMD_OPEN_RECOVERED, CMD_SAVE, CMD_CLOSE}`, `seamwright_cmd::CommandError::UnsavedChanges`. `seamwright.close` takes `discard: Bool` (default false), returns `UnsavedChanges` for a modified document unless `discard` is true, and otherwise removes the active document, cancels a running tool and activates the next open document.
- Produces:
  - Crate-private `RecentFiles` with `from_paths(Vec<PathBuf>) -> RecentFiles`, `add(&mut self, path: PathBuf)` (moves an existing entry to the front, else inserts at the front, keeping at most `MAX_RECENT = 10`), `remove(&mut self, path: &Path)` and `paths(&self) -> &[PathBuf]`.
  - Files in the data folder: `recent.json`, tag `seamwright-recent`, body `{"paths": ["<path>", ...]}`; `session.json`, tag `seamwright-session`, body `{"documents": ["<path>", ...], "active": <index> | null}`. Both follow the `SettingsFile` rules. Paths that are not valid UTF-8 are left out.
  - Recovery folder: `<data>/recovery`.
  - `#[cfg(test)] pub(crate) fn ShellConfig::with_autosave_interval(self, Duration) -> Self`. The default interval is 120 seconds.
  - `PaletteAction::Recent(PathBuf)`, with entries `Text::PaletteRecent` (detail: the full path) after the layouts.
  - Test-only accessors on `ShellApp`, each `#[cfg(test)] pub(crate)`: `recovery_offered(&self) -> bool`, `quit_asked(&self) -> bool`, `close_asked(&self) -> bool`, `recent_paths(&self) -> Vec<PathBuf>`.
- **Startup**, replacing step 4 of `ShellApp::new`:
  1. Open the `RecoveryStore`. On error, set a status message (`Text::StatusRecoveryOff` with the error) and run without autosave.
  2. If crashed runs exist, show the recovery dialog and wait for the answer before restoring the session.
  3. Otherwise restore the session at once.
  4. **Restoring.** Run `seamwright.open` for each path in `session.json` in order, skipping a path equal to the `original` of a recovered document the user accepted. A failure sets `Text::StatusReopenFailed` for that path. Then make the document at `active` active when it opened.
  5. If no document is open after restoring, run `seamwright.new`.
- **Recovery dialog.** A modal window titled `Text::RecoveryTitle` with `Text::RecoveryIntro`. It lists the title of every document of every crashed run (the original's file name, else `Text::DocumentUntitled`), and has buttons `Text::RecoveryRecover`, `Text::RecoveryDiscard` and `Text::RecoveryLater`. Escape means Later.
  - **Recover.**
    - Run `seamwright.open_recovered` for each document, with `path = file` and `original` the original path or an empty path.
    - Then `RecoveryStore::write_modified` at once.
    - On success, `resolve` every crashed run. On failure, set `Text::StatusFailed` and keep the runs unresolved, so the next start offers them again.
  - **Discard.** `resolve` every crashed run.
  - **Later.** Drop the crashed runs without resolving them.
  - Every answer then restores the session.
- **Autosave.** Measure time with the egui input clock. Every interval:
  - call `write_modified` (an error sets a status message once and keeps trying at the next interval);
  - write `session.json`;
  - save the layouts file.
  - Ask for a repaint after the remaining time, so an idle window still autosaves.
- **Recent files.**
  - After `seamwright.open`, `seamwright.save_as` or `seamwright.save` succeeds, `add` the active document's path and save `recent.json`.
  - File gets an `Text::MenuOpenRecent` submenu after `Open…`, listing each path as `Text::MenuRecentEntry` (`name` = file name, `folder` = parent folder), or a disabled `Text::MenuNoRecent`.
  - A recent entry, from the menu or the palette, queues `Run` of `seamwright.open` with that path. When that fails with `CommandError::Io`, the path is removed, `recent.json` is saved, and `Text::StatusRecentMissing` is set.
- **Quit.** `ShellRequest::Quit` (from the command or from the window's close button) opens the quit dialog when any document is modified; otherwise it finishes at once.
  - The quit dialog is a modal titled `Text::QuitTitle`, with buttons `Text::QuitSaveAll`, `Text::QuitDiscard` and `Text::PromptCancel`.
  - **Save All** activates each modified document in turn and invokes `seamwright.save`. It waits while a picker or prompt is open, and moves to the next document once the current one is saved. A cancelled picker or prompt, or a failed save, stops the quit and sets `Text::StatusQuitCancelled`.
  - **Quit Without Saving** finishes the quit.
  - **Cancel** closes the dialog.
  - **Finishing** writes `session.json`, saves the layouts file, calls `RecoveryStore::close`, and sets the close flag.
- **Saving before an action.** Save All and the close dialog's Save and Close share one crate-private pending-save state in `recovery_ui.rs`: the `DocumentHandle` being saved and what follows a successful save (close that document, or move to Save All's next document). After `ShellApp::invoke(seamwright.save)` returns (it continues as `seamwright.save_as` when the document has no path), the state waits while a picker or parameter prompt is open. Once none is open, the save succeeded when that document's editor is no longer modified; otherwise the action stops.
- **Closing a document.** `seamwright.close` is placed in File and has the engine's default shortcut `Mod+W`. It runs through `ShellApp::invoke` like any command, with `discard` at its default `false`.
  - `Err(CommandError::UnsavedChanges)` opens the close dialog for the active document instead of setting a status message: a modal titled `Text::CloseTitle` with `title` set to the document's title, and buttons `Text::CloseSave`, `Text::CloseDiscard` and `Text::PromptCancel`. Escape means Cancel.
  - **Save and Close** runs the pending-save state for that document, then runs `seamwright.close` (the document is no longer modified, so it closes). A cancelled picker or prompt, or a failed save, keeps the document open and sets `Text::StatusCloseCancelled`.
  - **Close Without Saving** runs `seamwright.close` with `discard` set to `Value::Bool(true)`.
  - **Cancel** closes the dialog and changes nothing.
  - An unmodified document closes at once, with no dialog. Closing the last document leaves none open; the shell does not open a new one.
  - The shell keeps no close logic of its own: every close goes through `seamwright.close`, which also cancels a running tool and picks the next active document.

New `Text` rows: `StatusRecoveryOff` `status.recovery_off` "Autosave is off: {detail}"; `StatusReopenFailed` `status.reopen_failed` "Could not reopen {path}"; `RecoveryTitle` `recovery.title` "Recover Unsaved Work"; `RecoveryIntro` `recovery.intro` "Seamwright closed before these documents were saved:"; `RecoveryRecover` `recovery.recover` "Recover"; `RecoveryDiscard` `recovery.discard` "Discard"; `RecoveryLater` `recovery.later` "Decide Later"; `MenuOpenRecent` `menu.open_recent` "Open Recent"; `MenuRecentEntry` `menu.recent_entry` "{name} ({folder})"; `MenuNoRecent` `menu.no_recent` "No recent files"; `PaletteRecent` `palette.recent` "Open Recent: {name}"; `StatusRecentMissing` `status.recent_missing` "{path} is no longer available"; `QuitTitle` `quit.title` "Save changes before quitting?"; `QuitSaveAll` `quit.save_all` "Save All"; `QuitDiscard` `quit.discard` "Quit Without Saving"; `StatusQuitCancelled` `status.quit_cancelled` "Quit cancelled"; `CloseTitle` `close.title` "Save changes to {title} before closing?"; `CloseSave` `close.save` "Save and Close"; `CloseDiscard` `close.discard` "Close Without Saving"; `StatusCloseCancelled` `status.close_cancelled` "Close cancelled". The close dialog's button labels differ from the File menu's and the toolbar's, so each label finds one control.

Fixtures added (documented):
- `Shell::advance(&mut self, seconds: f64)` runs frames until the harness clock has moved by `seconds`.
- `Shell::crash(self) -> PathBuf` drops the app without quitting and returns the root.
- `Shell::quit(self) -> PathBuf` runs `shell.quit`, answers `Quit Without Saving` if asked, and returns the root.
- `Shell::close_window(&mut self)` sends the root viewport's close request through the raw input.
- `Shell::start_quick_at(root: &Path) -> Shell` starts with a 1-second autosave interval.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/recovery_ui/tests.rs`:

```rust
#[test]
fn recent_files_are_newest_first_without_duplicates_and_capped() {
    let mut recent = RecentFiles::from_paths(Vec::new());
    for i in 0..12 {
        recent.add(PathBuf::from(format!("f{i}.seamwright")));
    }
    assert_eq!(recent.paths().len(), MAX_RECENT);
    assert_eq!(recent.paths()[0], PathBuf::from("f11.seamwright"));
    recent.add(PathBuf::from("f5.seamwright"));
    assert_eq!(recent.paths()[0], PathBuf::from("f5.seamwright"));
    assert_eq!(recent.paths().iter().filter(|p| **p == PathBuf::from("f5.seamwright")).count(), 1);
    recent.remove(Path::new("f5.seamwright"));
    assert_eq!(recent.paths()[0], PathBuf::from("f11.seamwright"));
}
```

`src/seamwright-ui/src/app/tests/lifecycle.rs` (add `mod lifecycle;`). Documented helper `note_count(shell: &Shell) -> usize` gives the active document's object count; `save_as(shell: &mut Shell, name: &str) -> PathBuf` runs `seamwright.save_as` to `root/name` and returns the path.

```rust
#[test]
fn autosave_writes_modified_documents_on_its_timer() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let recovery = AppDirs::at(&root).data.join("recovery");
    let slot = std::fs::read_dir(&recovery).unwrap().next().unwrap().unwrap().path();
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(slot.join("recovery.json")).unwrap()).unwrap();
    assert_eq!(manifest["documents"].as_array().unwrap().len(), 1);
}

#[test]
fn recovering_after_a_crash_reopens_the_copy_under_its_original_path() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let path = save_as(&mut shell, "front.seamwright");
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    assert!(shell.app().recovery_offered());
    assert!(shell.has("front.seamwright"));
    shell.click("Recover");
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 1);
    let doc = s.active_document().unwrap();
    assert_eq!(doc.path(), Some(path.as_path()));
    assert!(doc.editor().is_modified());
    assert_eq!(doc.editor().document().len(), 1);
    let root = shell.quit();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

#[test]
fn discarding_resolves_the_crashed_run() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.click("Discard");
    assert_eq!(note_count(&shell), 0);
    let root = shell.quit();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

#[test]
fn deciding_later_offers_recovery_again_next_start() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.press("Escape");
    assert!(!shell.app().recovery_offered());
    let root = shell.quit();
    assert!(Shell::start_quick_at(&root).app().recovery_offered());
}

#[test]
fn a_crashed_run_with_no_changes_is_not_offered() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    shell.advance(1.5);
    let root = shell.crash();
    assert!(!Shell::start_quick_at(&root).app().recovery_offered());
}

#[test]
fn session_restore_reopens_saved_documents_and_skips_recovered_ones() {
    let root = scratch_dir();
    let mut shell = Shell::start_quick_at(&root);
    let front = save_as(&mut shell, "front.seamwright");
    shell.run("seamwright.new", ParamValues::new());
    let back = save_as(&mut shell, "back.seamwright");
    let root = shell.quit();
    let shell = Shell::start_quick_at(&root);
    let paths: Vec<_> = shell.app().session().documents().filter_map(|(_, d)| d.path().map(Path::to_path_buf)).collect();
    assert_eq!(paths, [front.clone(), back.clone()]);
    assert_eq!(shell.app().session().active_document().unwrap().path(), Some(back.as_path()));

    let mut shell = shell;
    shell.run("pad.add_note", ParamValues::new());
    shell.advance(1.5);
    let root = shell.crash();
    let mut shell = Shell::start_quick_at(&root);
    shell.click("Recover");
    let paths: Vec<_> = shell.app().session().documents().filter_map(|(_, d)| d.path().map(Path::to_path_buf)).collect();
    assert_eq!(paths.iter().filter(|p| **p == back).count(), 1);
    assert!(paths.contains(&front));
}

#[test]
fn recent_files_appear_in_the_file_menu_and_palette_and_missing_ones_are_dropped() {
    let mut shell = Shell::start();
    let path = save_as(&mut shell, "front.seamwright");
    assert_eq!(shell.app().recent_paths(), [path.clone()]);
    shell.click("File");
    shell.click("Open Recent");
    assert!(shell.has(&format!("front.seamwright ({})", path.parent().unwrap().display())));
    shell.press("Escape");
    shell.press("Mod+Shift+P");
    assert!(shell.app().palette_labels().unwrap().iter().any(|l| l == "Open Recent: front.seamwright"));
    shell.press("Escape");
    std::fs::rename(&path, path.with_extension("moved")).unwrap();
    shell.click("File");
    shell.click("Open Recent");
    shell.click(&format!("front.seamwright ({})", path.parent().unwrap().display()));
    assert!(shell.status().contains("no longer available"));
    assert!(shell.app().recent_paths().is_empty());
}

#[test]
fn quit_with_unsaved_documents_asks_first() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.click("File");
    shell.click("Quit");
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
    shell.click("Cancel");
    assert!(!shell.app().quit_asked());
    shell.click("File");
    shell.click("Quit");
    shell.click("Quit Without Saving");
    assert!(shell.app().should_close());
}

#[test]
fn save_all_saves_each_modified_document_then_quits() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(path.is_file());
    assert!(shell.app().should_close());
}

#[test]
fn cancelling_a_save_during_save_all_stops_the_quit() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Quit");
    shell.click("Save All");
    assert!(!shell.app().should_close());
    assert_eq!(shell.status(), "Quit cancelled");
}

#[test]
fn window_close_with_an_unsaved_document_asks_first() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.close_window();
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
}

#[test]
fn closing_an_unmodified_document_needs_no_answer() {
    let mut shell = Shell::start();
    shell.run("seamwright.new", ParamValues::new());
    let first = shell.app().session().documents().next().map(|(h, _)| h);
    shell.click("File");
    shell.click("Close");
    assert!(!shell.app().close_asked());
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(shell.app().session().active(), first);
    shell.press("Mod+W");
    assert_eq!(shell.app().session().documents().count(), 0);
    assert!(!shell.app().should_close());
}

#[test]
fn closing_an_unsaved_document_asks_and_cancel_keeps_it() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.press("Mod+W");
    assert!(shell.app().close_asked());
    assert_eq!(shell.app().session().documents().count(), 1);
    shell.click("Cancel");
    assert!(!shell.app().close_asked());
    assert_eq!(note_count(&shell), 1);
    shell.press("Mod+W");
    shell.click("Close Without Saving");
    assert_eq!(shell.app().session().documents().count(), 0);
}

#[test]
fn save_and_close_saves_first() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+W");
    shell.click("Save and Close");
    assert!(path.is_file());
    assert_eq!(shell.app().session().documents().count(), 0);
    assert!(!shell.app().close_asked());
}

#[test]
fn cancelling_the_picker_from_the_close_dialog_keeps_the_document() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.run("pad.add_note", ParamValues::new());
    dialogs.answer_save(None);
    shell.press("Mod+W");
    shell.click("Save and Close");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert_eq!(note_count(&shell), 1);
    assert_eq!(shell.status(), "Close cancelled");
}
```

The recent-file test covers `PaletteAction::Recent` in the palette.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. The test `std::fs::rename` moves a test's own scratch file and deletes nothing.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS, twice in a row. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Add autosave, crash recovery, recent files, session restore and safe closing and quitting" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 14: Bundled icons and the toolbar

Font Awesome Free is the only icon source: icons CC BY 4.0, font SIL OFL 1.1. Font Awesome Pro is never used, so anyone can fork and build with every icon present.

**Files:**
- Create: `src/seamwright-ui/assets/font-awesome/fa-solid-900.otf`, `src/seamwright-ui/assets/font-awesome/LICENSE.txt`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/icons/tests.rs`, `src/seamwright-ui/src/app/tests/toolbar.rs`
- Modify: `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/lib.rs`, `README.md` (`## Attribution`), `docs/PROVENANCE.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `README.md`; `docs/PROVENANCE.md`; `src/seamwright-ui/src/ui_registry.rs`.

**Interfaces:**
- Consumes: Tasks 6, 7, 10.
- Produces:
  - `pub struct Icon(pub char)` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`). Constants: `Icon::NEW` (`'\u{f15b}'`, file), `OPEN` (`'\u{f07c}'`, folder-open), `SAVE` (`'\u{f0c7}'`, floppy-disk), `UNDO` (`'\u{f2ea}'`, rotate-left), `REDO` (`'\u{f2f9}'`, rotate-right), `PALETTE` (`'\u{f002}'`, magnifying-glass), `PREFERENCES` (`'\u{f013}'`, gear). Also `pub const ALL: [Icon; 7]`.
  - Crate-private `pub(crate) const ICON_FAMILY: &str = "icons"` and `pub(crate) fn install_fonts(ctx: &egui::Context)`. It adds the bundled font (`include_bytes!`) as the named family `icons`, keeping egui's default fonts.
  - `UiRegistrar::toolbar_item(&mut self, command: &CommandId, icon: Icon) -> Result<(), UiRegistryError>` (an unknown command gives `UnknownCommand`; the same command twice gives `DuplicatePlacement`) and `UiRegistry::toolbar_items(&self) -> &[(CommandId, Icon)]`, in registration order.
  - `ShellUiMod` registers toolbar items `seamwright.new`/`NEW`, `seamwright.open`/`OPEN`, `seamwright.save`/`SAVE`, `seamwright.undo`/`UNDO`, `seamwright.redo`/`REDO`, `shell.command_palette`/`PALETTE`, `shell.preferences`/`PREFERENCES`.
- **Toolbar.**
  - A top panel under the menu bar and above the tool bar.
  - One button per item, showing the icon glyph in the `icons` family. Its accessible name is the command's `command_text`, and its tooltip is that text plus the shortcut label.
  - It is enabled from `is_enabled`; a click invokes the command.
  - Fonts are installed on the first frame.

- [ ] **Step 1: Fetch the font.**
  - Download the newest Font Awesome Free release's desktop package from the project's official GitHub releases page into `temp/font-awesome/`.
  - Copy its solid style OpenType font (in the package's `otfs/` folder) to `src/seamwright-ui/assets/font-awesome/fa-solid-900.otf`, and its licence file to `src/seamwright-ui/assets/font-awesome/LICENSE.txt`.
  - Record the release version and the original file name for Step 5.
  - Use only the Free package; no Pro icon or font enters the repository. If the package holds no OpenType or TrueType solid font, stop and report: egui cannot load web-only font formats.
- [ ] **Step 2: Write the failing tests.** `src/seamwright-ui/src/icons/tests.rs`:

```rust
#[test]
fn every_icon_has_a_glyph_in_the_bundled_font() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let font = egui::FontId::new(16.0, egui::FontFamily::Name(ICON_FAMILY.into()));
    run_one_pass(&ctx);
    for icon in Icon::ALL {
        assert!(has_glyph(&ctx, &font, icon.0), "{:x}", icon.0 as u32);
    }
}

#[test]
fn the_licence_ships_beside_the_font() {
    let licence = include_str!("../../assets/font-awesome/LICENSE.txt");
    assert!(licence.contains("SIL OFL 1.1"));
    assert!(licence.contains("CC BY 4.0"));
}
```

`run_one_pass(ctx)` and `has_glyph(ctx, font, ch)` are documented helpers. They run one headless pass, so the fonts load, and ask the font system whether the glyph exists (confirm the call in the toolkit notes). Unverified: that the fetched release's licence file names both licences in these words. If it does not, stop and report the file's wording; the licence terms decide whether the font may ship.

Add to `ui_registry/tests.rs`: a test that `toolbar_item` with an unknown command gives `UnknownCommand`, the same command twice gives `DuplicatePlacement`, and `toolbar_items` keeps order.

`src/seamwright-ui/src/app/tests/toolbar.rs`:

```rust
#[test]
fn the_toolbar_names_and_runs_its_commands() {
    let mut shell = Shell::start();
    for label in ["New", "Open…", "Save", "Undo", "Redo", "Command Palette…", "Preferences…"] {
        assert!(shell.has(label), "{label}");
    }
    assert!(!shell.is_enabled("Undo"));
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
}
```

The menus are closed in this test, so each label belongs to one toolbar button.
- [ ] **Step 3: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** to the Interfaces block.
- [ ] **Step 5: Record the attribution.**
  - Under `## Attribution` in `README.md`, add one line: `Icons: Font Awesome Free <version> by Fonticons, Inc. (https://fontawesome.com). Icons CC BY 4.0, font SIL OFL 1.1.`
  - In `docs/PROVENANCE.md`, add a table row: `| src/seamwright-ui/assets/font-awesome/fa-solid-900.otf | Font Awesome Free <version>, file <original name> | SIL OFL 1.1 (font), CC BY 4.0 (icons) |` and a row for `LICENSE.txt` with the same origin and licence column `licence text`.
- [ ] **Step 6: Run** `cargo test -p seamwright-ui`, the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS. If the comment scan flags honest text in a tracked file this task adds, handle it as the Banned token shapes rule says (a proposed allowlist entry, listed in the report). If any other gate flags the bundled licence file or font (for example the identity scan), stop and report the finding; do not change a gate or its allowlist.
- [ ] **Step 8: Commit.** `git add src/seamwright-ui README.md docs/PROVENANCE.md` then `git commit -m "Bundle the free icon font and add the toolbar" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Recycle temporary files**, the downloaded package in `temp/font-awesome/` among them. Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 15: Accessibility and keyboard reach

AccessKit is on through eframe's `accesskit` feature from Task 6. This task proves that every control has a name, that every control is reachable by keyboard, and that the focused control is visible.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/accessibility.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/fixtures.rs`, and any interface module whose control the new tests find unnamed or unreachable
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md` (toolkit notes on `labelled_by`, `widget_info` and harness queries); `src/seamwright-ui/src/`.

**Interfaces:**
- Consumes: Tasks 6 to 14.
- Produces fixtures (documented):
  - `Shell::unnamed_controls(&self) -> Vec<String>` describes (role and position) every interactive node in the current AccessKit tree whose label is empty or missing. Interactive is the same role set as `click`.
  - `Shell::focused_label(&self) -> Option<String>`.
  - `Shell::interactive_labels(&self) -> BTreeSet<String>`.

- [ ] **Step 1: Confirm the feature.** Run `cargo tree -p seamwright-ui -e features -i accesskit`. Expected: `accesskit` is reached through `eframe`'s `accesskit` feature. Record the line in the report.
- [ ] **Step 2: Write the failing tests** in `src/seamwright-ui/src/app/tests/accessibility.rs` (add `mod accessibility;`). Documented helper `surfaces() -> Vec<(&'static str, fn(&mut Shell))>` names each surface and the steps that open it:
  - the main window;
  - each of File, Edit, View, Tools and Window opened;
  - View, then Panels, and View, then Layouts;
  - the palette;
  - each of the five preferences pages;
  - the Save Layout prompt;
  - the quit dialog (after `pad.add_note`);
  - the close dialog (after `pad.add_note`, then `Mod+W`);
  - the property panel with one note selected;
  - the Stamp tool active;
  - the tab context menu of Notes;
  - the document area context menu;
  - the recovery dialog (after a crash with a modified document, using `start_quick_at`).

```rust
#[test]
fn every_control_has_a_name_on_every_surface() {
    for (name, open) in surfaces() {
        let mut shell = Shell::start();
        open(&mut shell);
        assert!(shell.unnamed_controls().is_empty(), "{name}: {:?}", shell.unnamed_controls());
    }
}

#[test]
fn tab_reaches_every_control_of_the_main_window() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.select_all();
    let expected = shell.interactive_labels();
    let mut reached = BTreeSet::new();
    for _ in 0..(expected.len() * 3) {
        shell.press("Tab");
        if let Some(label) = shell.focused_label() {
            reached.insert(label);
        }
    }
    let missing: Vec<_> = expected.difference(&reached).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn focus_next_panel_moves_keyboard_focus_into_the_panel() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    shell.select_all();
    let next = KeyChord::new(Key::Function(6), Modifiers::default()).unwrap().to_string();
    for _ in 0..3 {
        shell.press(&next);
        if shell.app().focused_panel() == Some(PanelId::parse("shell.properties").unwrap()) {
            break;
        }
    }
    assert_eq!(shell.app().focused_panel(), Some(PanelId::parse("shell.properties").unwrap()));
    assert_eq!(shell.focused_label().as_deref(), Some("Width"));
}
```
- [ ] **Step 3: Run** `cargo test -p seamwright-ui accessibility`. Expected: any failure lists the unnamed or unreachable controls by role and position. For each one, give the control a name (`labelled_by` a visible label, or `widget_info` with the translated text) or make it reachable, in the module that draws it. Never remove a control to pass.
- [ ] **Step 4: Run** `cargo test -p seamwright-ui`. Expected: PASS. Then the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui` then `git commit -m "Name every control and prove keyboard reach" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 16: The executable: native file pickers, the log file and the release console

The executable gets the system open and save pickers through `rfd`, sends its `tracing` output to a log file through `tracing-subscriber`, and opens no console window in a Windows release build. The owner approved both crates; they go in the `seamwright` executable only. With the console hidden, the log file is where a start-up error can be read.

**Files:**
- Create: `src/seamwright/src/dialogs.rs`, `src/seamwright/src/logging.rs`, `src/seamwright/src/logging/tests.rs`
- Modify: `Cargo.toml` (workspace `rfd` at its current major; workspace `tracing-subscriber` at its current minor, `default-features = false`, features `fmt` and `std`), `src/seamwright/Cargo.toml` (`rfd`, `tracing-subscriber` and `tracing`, each `{ workspace = true }`), `src/seamwright/src/main.rs`, `Cargo.lock`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright/src/main.rs`.

**Interfaces:**
- Consumes: Task 10's `FileDialogs` and `ShellConfig::with_file_dialogs`; `seamwright_ui::{AppDirs, ShellConfig, ShellError, run}`.
- Produces, all private to the executable:
  - `NativeFileDialogs`, implementing `FileDialogs` with `rfd`'s blocking file dialog. Filters: one filter named with the extensions joined by `, `, holding the given extensions. Save sets the suggested file name.
  - `logging::LOG_FILE: &str = "seamwright.log"` and `logging::PREVIOUS_LOG_FILE: &str = "seamwright.previous.log"`.
  - `logging::open_log(data: &Path) -> std::io::Result<std::fs::File>`: creates `data` with `create_dir_all`; when `data.join(LOG_FILE)` exists, renames it over `data.join(PREVIOUS_LOG_FILE)`; then creates a new empty `LOG_FILE` and returns it. The log of the run before a crash therefore survives one restart.
  - `logging::init(data: Option<&Path>)`: installs a `tracing_subscriber::fmt` subscriber with maximum level INFO and no ANSI colours. With `Some(data)` and `open_log` succeeding it writes to that file (through a `std::sync::Mutex<std::fs::File>` writer); otherwise it writes to standard error and, once installed, logs a `tracing::warn!` with the reason. If a global subscriber is already set, it leaves that one in place.
  - `fn main() -> std::process::ExitCode`, in this order: `AppDirs::resolve()`; `logging::init` with the data folder when the folders resolved, else `None`; a folder error is logged with `tracing::error!` and gives `ExitCode::FAILURE`; otherwise `seamwright_ui::run(ShellConfig::new(dirs).with_file_dialogs(Box::new(NativeFileDialogs)))`, whose error is logged with `tracing::error!` and gives `ExitCode::FAILURE`; success gives `ExitCode::SUCCESS`.
  - In `main.rs`, after the SPDX line and the `//!` block: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`, with a comment saying that a release build on Windows opens no console window and its errors reach the log file. The attribute does nothing on macOS and Linux, and debug builds keep the console.

- [ ] **Step 1: Add the crates.** Read the current versions with `cargo info rfd` and `cargo info tracing-subscriber`, and confirm that `tracing-subscriber`'s `fmt` and `std` features exist and give `fmt()`, `with_writer`, `with_ansi` and `with_max_level`. Add both to the workspace and to `seamwright` only, `rfd` with its default features. Record the resolved versions. Run `cargo build -p seamwright` and `pnpm lint:crate-deps`. Expected: PASS. Unverified: whether the Linux CI runner needs extra system packages for `rfd`; report it as a check for the owner's first push.
- [ ] **Step 2: Write the failing test** in `src/seamwright/src/logging/tests.rs`. A documented private helper `scratch_dir() -> PathBuf` in that file follows the Scratch files rule with the prefix `seamwright` (the executable has no `lib.rs` and cannot reach `seamwright-ui`'s test fixture).

```rust
#[test]
fn a_new_run_keeps_the_previous_log_and_starts_an_empty_one() {
    let data = scratch_dir().join("data");
    {
        let mut first = open_log(&data).unwrap();
        std::io::Write::write_all(&mut first, b"first run").unwrap();
    }
    assert!(data.join(LOG_FILE).is_file());
    drop(open_log(&data).unwrap());
    assert_eq!(std::fs::read(data.join(PREVIOUS_LOG_FILE)).unwrap(), b"first run");
    assert_eq!(std::fs::read(data.join(LOG_FILE)).unwrap(), b"");
}
```
- [ ] **Step 3: Run** `cargo test -p seamwright`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** `dialogs.rs`, `logging.rs` and the new `main`. Document every item. Give `NativeFileDialogs`, `open_log` and `init` `no_run` examples: a picker cannot open in a test run, and doctests do not run for a binary crate.
- [ ] **Step 5: Run** `cargo test -p seamwright`. Expected: PASS. Then the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS.
- [ ] **Step 6: Report** that the picker, the hidden console and the log file have no automated test of their own: they need a desktop session. List them for the owner's manual check: run `cargo run -p seamwright`, choose File, then Open…, see the system picker, cancel it, and see nothing change; quit and find `seamwright.log` in the data folder; on Windows, run `target/release/seamwright.exe` and see no console window.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add Cargo.toml Cargo.lock src/seamwright` then `git commit -m "Use the system file pickers, write a log file and hide the release console" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 17: Milestone exit tests

The exit check: an empty document opens, saves and reloads, and every shell action runs from the menu, the palette and a shortcut.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/exit.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/fixtures.rs`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`; `src/seamwright-ui/src/fixtures.rs`; `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/menu.rs`.

**Interfaces:**
- Consumes: Tasks 6 to 15.
- Produces fixtures (documented):
  - `Shell::menu_path(&self, command: &str) -> Vec<String>` gives the labels to click to reach a command's menu entry (menu, submenus, entry), as the menu bar draws them.
  - `Case { command: String, setup: fn(&mut Shell, &FakeDialogs), check: fn(&Shell, &Before) -> bool }`.
  - `Before`, built by `Before::of(shell: &Shell) -> Before`: a snapshot of document count, active handle, active path, active object count, undo length, visible panels, focused panel, layout names, the palette, preferences and close-dialog open flags, and the window close flag. Fields about the active document are `Option`s, `None` with no document open.
  - `cases() -> Vec<Case>`: one case per non-internal command of the app's registry over `PadMod`. That is the nine `seamwright` commands minus the two internal ones (`seamwright.new`, `open`, `save`, `save_as`, `close`, `undo` and `redo`), every `shell` command including both toggles, and `pad.add_note`, `pad.add_pin`, `pad.fail` and `pad.label_file`.
  - Commands that need a value get it in `setup`. Pickers are answered through `FakeDialogs`. Prompts are answered in a `Shell::answer_prompt(&mut self, values: &[(&str, &str)])` fixture that types each labelled value and clicks Run.
  - Undo and redo first run `pad.add_note`, and redo also undoes it. The document cycling cases first open a second document. `pad.fail`'s check is that the status names Fail. The `seamwright.close` case first opens a second, unmodified document, and its check is that the document count dropped by one with no close dialog open.

- [ ] **Step 1: Write the tests** in `src/seamwright-ui/src/app/tests/exit.rs` (add `mod exit;`):

```rust
#[test]
fn an_empty_document_opens_saves_and_reloads() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("empty.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    dialogs.answer_open(Some(path.clone()));
    shell.click("File");
    shell.click("Open…");
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 2);
    let reopened = s.active_document().unwrap();
    assert!(reopened.editor().document().is_empty());
    assert!(reopened.load_warnings().is_empty());
    assert!(!reopened.editor().is_modified());
    assert_eq!(reopened.path(), Some(path.as_path()));
}

#[test]
fn every_listed_command_has_an_exit_case() {
    let (shell, _) = Shell::start_with_dialogs();
    let listed: BTreeSet<String> = shell.app().session().registry().commands().filter(|c| !c.internal).map(|c| c.id.to_string()).collect();
    let covered: BTreeSet<String> = cases().into_iter().map(|c| c.command).collect();
    assert_eq!(listed, covered);
}

#[test]
fn every_command_runs_from_the_menu() {
    for case in cases() {
        let (mut shell, dialogs) = Shell::start_with_dialogs();
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        for label in shell.menu_path(&case.command) {
            shell.click(&label);
        }
        answer_if_prompted(&mut shell, &case);
        assert!((case.check)(&shell, &before), "{} from the menu", case.command);
    }
}

#[test]
fn every_command_runs_from_the_palette() {
    for case in cases() {
        let (mut shell, dialogs) = Shell::start_with_dialogs();
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        let label = palette_label(&shell, &case.command);
        shell.press("Mod+Shift+P");
        shell.type_text(&label);
        let top = shell.app().palette_labels().unwrap()[0].clone();
        assert_eq!(top, label, "{}", case.command);
        shell.press("Enter");
        answer_if_prompted(&mut shell, &case);
        assert!((case.check)(&shell, &before), "{} from the palette", case.command);
    }
}

#[test]
fn every_command_runs_from_a_shortcut() {
    let spare: Vec<KeyChord> = ('A'..='Z').map(|c| KeyChord::parse(&format!("Mod+Alt+Shift+{c}")).unwrap()).collect();
    for (i, case) in cases().into_iter().enumerate() {
        let (mut shell, dialogs) = Shell::start_with_dialogs();
        let id = CommandId::parse(&case.command).unwrap();
        let action = Action::Command(id);
        let chord = match shell.app().session().keymap().chords_for(&action).first() {
            Some(chord) => *chord,
            None => {
                shell.app_mut().session_mut().keymap_mut().bind(spare[i], action.clone());
                spare[i]
            }
        };
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        shell.press(&chord.to_string());
        answer_if_prompted(&mut shell, &case);
        assert!((case.check)(&shell, &before), "{} from {chord}", case.command);
    }
}
```

`palette_label(shell, command) -> String` is the command's `command_text`. `answer_if_prompted(shell, case)` answers the prompt with the case's values when a prompt is open. Both are documented helpers. Each loop uses a fresh shell per case, because quitting or opening a modal changes what the next case sees. Typing a full label puts that entry first, by `rank`'s exact-match rule.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui exit`. Expected: PASS. A failure here is a defect in an earlier task's code: fix it in the module at fault, never in the test's expectations, and say which module in the report.
- [ ] **Step 3: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 4: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 5: Commit.** `git add src/seamwright-ui` then `git commit -m "Add the exit tests for the application shell" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 6: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 18: Finish the interface codebase skill

**Files:**
- Modify: `.claude/skills/seamwright-codebase-ui/SKILL.md` (and `.claude/skills/seamwright-codebase-ui/references/` if the size limit needs it), `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map rows)
- Read: `.claude/skills/seamwright-codebase-core/SKILL.md` (`## Creating a domain skill`); every file under `src/seamwright-ui/` and `src/seamwright/`; `src/seamwright-cmd/src/selection.rs`, `src/seamwright-cmd/src/recovery.rs`, `src/seamwright-cmd/src/retire.rs`, `src/seamwright-cmd/src/builtin/document.rs`.

**Interfaces:**
- Consumes: Tasks 1 to 17.
- Produces: the finished `seamwright-codebase-ui` skill and an updated `seamwright-codebase-cmd` skill.

- [ ] **Step 1: Write the interface skill body** from the code, pointing to types by name, not copying code.
  - **Seams:**
    - `Mod` plus `UiMod` as the one registration path for panels, menus and toolbar items;
    - `PanelView` and `PanelContext` (what a panel may read and the effects it may queue);
    - `ShellApp::invoke` as the single invocation path;
    - `ShellBus` requests;
    - `Strings`, derived keys, and `Strings::message` for engine `Message` values;
    - `param_field` for schema forms;
    - `FileDialogs`;
    - `AppDirs` and `SettingsFile`;
    - the executable's log file (`logging::open_log`, `logging::init`) and its release console setting.
  - **Invariants:**
    - no action exists outside the command registry;
    - panels never mutate the session while drawing;
    - every visible string is keyed, and no mod text is English composed at run time (it is a `Message`);
    - an untouched field writes nothing;
    - a drag is one gesture;
    - unusable settings files are never overwritten;
    - recovery slots are reused, and stale copies go to the recycle bin, never to permanent deletion;
    - every close goes through the engine's `seamwright.close`, and `UnsavedChanges` opens the close dialog;
    - shortcuts never fire while a text field has focus;
    - the shell mod's commands each arrive with their handler.
  - **Gotchas:**
    - the two-build registry and hashed toggle ids;
    - the `Text` macro;
    - a message keyed by a command id is translated through `command.<id>`, other messages through `message.<key>`;
    - error variants other than `Failed` and `Rejected` show their English `Display` text in the status line;
    - function keys recognised from `egui::Key::name()`;
    - on macOS `Ctrl` and `Mod` chords are different keys, on Windows and Linux one;
    - the focus outline lives in `widgets.active`;
    - the harness role set used by the `Shell` fixture;
    - layout trees store `hidden` beside the egui_tiles tree.
  - **Tests:** the `Shell` fixture and its methods, `PadMod`, `FakeDialogs`, scratch folders under `temp/`, and which suites cover what.
  - **Toolkit notes:** keep them as recorded.
- [ ] **Step 2: Update the command skill** with the selection, `DocumentHandle::raw`, `DockSide::Center`, internal commands, `set_param` (component edits and its three messages), `open_recovered`, the recovery store's lock-and-manifest rules and its retiring of stale copies, and the shared `retire::recycle` helper that the document save and the recovery store both use.
- [ ] **Step 3: Update the crate map:** set `seamwright-ui`'s state to `application shell, property panel, preferences, recovery interface` and `seamwright`'s state to `executable`.
- [ ] **Step 4: Measure.** Run `wc -c` on the three `SKILL.md` files. Expected: each under 20000. Move detail into a `references/` file and link it if one is over.
- [ ] **Step 5: Run** `pnpm lint:settings-privacy` and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add .claude/skills` then `git commit -m "Describe the application shell in the codebase skills" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 19: Tracking documents and the full gate

**Files:**
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`; `.claude/skills/*/SKILL.md` only if Step 4 finds a gap.

**Interfaces:**
- Consumes: every earlier task. The dispatcher pastes into this brief each deferral, open question and "Entries awaiting owner approval" list from the Task 1 to 18 reports.

- [ ] **Step 1: Update `docs/PLAN.md`.** Read it. Under `## Milestone 1: Foundations` the only lines left should be exactly these (the earlier plans removed the rest):
  - `- Create a codebase skill for each workspace crate as the crate is created, and add it to the skill map.`
  - `- Build the application shell: window, menu bar, docking panels, named layouts, layout reset, command palette, shortcut dispatch, context menus.`
  - `- Build the schema-driven property panel.`
  - `- Add autosave, crash recovery, recent files and session restore.`
  - `- Add preferences: theme, language, units, keymap editing, navigation mapping.`
  - `- Add the string catalogue and turn on accessibility support.`
  - `- Exit: an empty document opens, saves, reloads, and every shell action runs from menu, palette and shortcut.`
  - `- Inventory areas: preferences, other.`

  If any other line remains, stop and report it. Otherwise remove the `## Milestone 1: Foundations` heading and every line under it. The codebase-skill line goes too: every crate that holds code now has a skill, and the project rules already require a skill before sustained work in a new crate. Keep every other milestone and the purpose statement unchanged.
- [ ] **Step 2: Append to `docs/HISTORY.md`** a section `## <today's date, YYYY-MM-DD> — Milestone 1: Foundations` (the date from `date +%F`, not earlier than the last section's date), with one bullet per line below, in past tense:
  - Gate tooling (the closed gate gaps, the licence-header gate, licence file, SPDX headers, provenance list and README attribution section): when `docs/HISTORY.md` already has a section for that work, leave it out here; otherwise write one bullet for it from `git log`.
  - The eight workspace crates and the crate dependency gate (the interface toolkit and the workspace direction).
  - The document core, registries, mod interface, translatable engine messages and native file format.
  - The application shell: window, menus, docking, named layouts, palette, shortcuts, context menus, closing documents with an unsaved-changes prompt, toolbar with Font Awesome Free icons.
  - The schema-driven property panel.
  - Autosave, crash recovery (stale copies moved to the recycle bin), recent files and session restore.
  - Preferences: theme, language, units, keymap editing, navigation mapping.
  - The string catalogue (English), engine message rendering, and accessibility support.
  - The executable's native file pickers, log file, and hidden console in Windows release builds.
  - The codebase skills for the document, command and interface crates.
  - The exit tests.
- [ ] **Step 3: Update `docs/TODO.md`.**
  - Add under `## Workspace`: `- Translate engine error variants in the status line from their fields; every variant except a mod's failure message shows its English log text.`
  - Add each deferral the dispatcher pasted in, phrased as work still to do, under the section it belongs to.
  - Remove any item the work made stale.
  - Keep bugs out, and keep the purpose statement unchanged.
- [ ] **Step 4: Check the skills.** Read `seamwright-codebase-core`, `seamwright-codebase-cmd` and `seamwright-codebase-ui` against the final code. Update a skill only where it misstates a seam, invariant or gotcha, and report which skill changed or that none did.
- [ ] **Step 5: Run** `pnpm lint:doc-sync` and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add docs .claude/skills` then `git commit -m "Close the foundations milestone in the roadmap and work log" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Run the full tier.** `pnpm gate:push` (it needs the clean tree the commit just left). Expected: every step ok, and `gate:push green — receipt written`. If a step fails, fix it, commit the fix as a new commit with the same `Co-Authored-By` line, and run the tier again. Nothing is pushed.
- [ ] **Step 8: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.
- [ ] **Step 9: Report** every document updated, the HISTORY section title, and that nothing was pushed. Repeat every "Entries awaiting owner approval" list from the earlier task reports that the dispatcher pasted in.

---

## Model/Effort directives

Plan written by a dispatched plan-writer agent; execution method to be recorded at handoff.
