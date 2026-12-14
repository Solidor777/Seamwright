---
name: seamwright-codebase-ui
description: Use before reading, planning, implementing or reviewing code under src/seamwright-ui/ or src/seamwright/, or any code that adds panels, menus, toolbar buttons, strings or preferences to the Seamwright interface. Holds the interface crate's and the executable's seams, the invariants every change must keep, the gotchas that are not obvious from the code, the test fixtures, and the notes on the interface toolkit.
---

# Seamwright codebase: the interface crate and the executable

`seamwright-ui` is the front end: the application shell, docking, panels, preferences and the recovery interface. `seamwright` is the executable that supplies the platform pieces (native file pickers, the log file) and opens the shell. Load `seamwright-codebase-core` first, and `seamwright-codebase-cmd` for the registries and the session the interface draws from.

## Routing

| Subject | Where |
|---|---|
| The executable: file pickers, log file, panic hook, release console, its dependencies | `references/executable.md` |
| The dock, top bars, named layouts, `layouts.json` | `references/dock.md` |
| Command invocation, the parameter prompt, shortcuts, the tool bar, icons, the toolbar, accessibility fixtures | `references/invoke-shortcuts-tool-bar.md` |
| The command palette and the document area context menu | `references/palette-and-document-area.md` |
| The preferences window, themes, the keymap editor | `references/preferences-and-themes.md` |
| Autosave, crash recovery, recent files, session restore, closing, quitting | `references/lifecycle.md` |
| Schema editors and the property panel | `references/schema-editors.md` |
| The 3D view panel, its drawing and picking, the Transform tool and gizmo, the object list | `references/view3d.md` |
| The end-to-end exit tests | `references/exit-tests.md` |
| The control driver: simulated mouse and keys, named controls | `references/control-driver.md` |
| Literal shapes the comment scan refuses | `references/strings-and-comment-scan.md` |
| The menus: skeleton, sections, placement, built-in tree, entry drawing, checks, reasons, held-open View, the Window document list | `references/menus.md` |
| egui, eframe, egui_kittest, egui_tiles signatures | `references/toolkit-notes.md`, then `references/toolkit-changes-since-0.34.md` before using an egui API from memory |

Files by subject in `src/seamwright-ui/src/`: `app` (`ShellApp`, `ShellConfig`, `run`, the frame), `ui_registry` (`UiMod`, `UiRegistrar`, `UiRegistry`), `sections` (the section constants), `menu_skeleton` (the eight menus and their sections), `builtin_tree` (where each built-in command and tool sits), `panel_context`, `shell_mod` (the shell's commands and panels, `ShellBus`), `shell_ui_mod` (their menu and toolbar placement), `strings` (`Strings`, `StringTable`, `SchemaOwner`, `StringsError`, `builtin_tables`, and `strings/en.json` in the crate folder), `labels`, `menu`, `status`, `dirs`, `settings_file`, `units`, `unit_overrides`, `arithmetic`, `property_heading`, `button_row` (the shared row and the panel grids), `view3d`, `object_list` with `scene_ui_mod`, `navigation` (`NavigationMap`: default middle-button pan, secondary-button orbit, wheel zoom), `top_bar`, `view_mod`, `generic_panel`, plus the files named in the references.

## Seams

- **Registration.** A feature is an engine `Mod` (commands, tools, panels as data, kinds, formats, messages; see the command skill) plus, when it needs the toolkit, a `UiMod`. `UiRegistrar` places a command (`menu_item`) or a tool (`tool_item`) at a `MenuPlace` (a `Menu` or a `MenuSection`); the sections, their order and the placement rules are in `references/menus.md`. `UiRegistrar` gives a command a button in the shared row (`toolbar_item`, which takes an `Icon`), puts a command or tool button in a panel's grid (`panel_toolbar_item`, `panel_tool_item`, `panel_toolbar_edge`, `toolbar_dropdown`, `toolbar_hold_choices`: a button that opens its choices in a pop-up on a press held `HOLD_SECONDS`, shows the icon of the checked choice and keeps a plain click running the command; `is_in_a_grid` counts such choices; `references/invoke-shortcuts-tool-bar.md`), puts items in a panel's top bar (`bar_button`, `bar_toggle`, `bar_dropdown`, `bar_number`; `references/dock.md`) and gives a panel its view (`panel_view`). It refuses an unknown panel or command, a panel outside the mod's namespace, a second view, a command or tool placed twice in menus, and a command placed twice on the toolbar. `ShellConfig::with_mod`, `with_ui_mod` and `with_file_dialogs` add a feature to the shell; the shell's own `shell` mods are built the same way (`ShellMod`, `ShellUiMod`), after the built-in mods. The canvas is built in too: `CanvasMod` (the `canvas.*` commands and the centre panel `canvas.pattern`) is registered by `assemble_registry` after the shell mod, and `CanvasUiMod` (the canvas panel views; every canvas menu placement is in `builtin_tree.rs`) by `ShellApp::new` after `ShellUiMod`. With it present the document host `shell.document` steps aside.
- **The canvas host.** `CanvasView` (`canvas/view.rs`) is the view of the panel `canvas.pattern`. It builds the geometry, document scene, grid and overlay from `seamwright-render`, draws them on the GPU through a paint callback or on the CPU through `paint_cpu`, and turns raw pointer events into selection (`canvas/select.rs`) and tool input (`canvas/tool_input.rs`). The pattern skill holds its rules; the exit test `canvas::tests::exit` draws pieces with the tools, saves and reopens the document.
- **Panel views.** `PanelView::ui(ui, cx)` draws a pane. `PanelContext` lends a read-only `Session`, `Strings`, `DisplayUnits`, `NavigationMap`, the platform and the panel focus state, and queues effects the shell applies in order after the frame: `run_command` (exact parameters, an optional `GestureId`), `invoke`, `set_selection`, `set_view_state` (`PanelEffect::SetViewState`), `tool_input`, `cancel_tool`, `start_tool`, `command_menu_item`. `PanelContext::gpu_available` reads the shared `GpuHealth` flag (`gpu.rs`): off in headless runs and after a device error, so a canvas view falls back to CPU drawing. A view cannot change a document while it draws. A panel with no registered view is drawn from its `PanelContent` by `generic_panel`.
- **Changing a document.** The interface changes a document only by running an engine command through `Session::run`. It holds no document logic of its own.
- **Focus.** `view.focus` (key F) frames the pane under the pointer, else the focused pane; `references/dock.md`.
- **One invocation path.** Menus, shortcuts, the palette, the toolbar and `PanelContext::invoke` reach `ShellApp::invoke`. It reports an unknown or disabled command; for a command with a `CommandDef::prompt` function it asks the function: `None` runs the command at once with its defaults, `Some(PromptLayout)` opens a prompt (`ParamPrompt::laid_out`) with only the listed fields and, for a field that lists choices, only those options (`seamwright.delete` uses this). For any other command it runs one with nothing missing and no `suggest` function, opens a file picker when the only missing parameter is a path, and otherwise opens the parameter prompt, where `CommandDef::start` can preset fields from `InterfaceSettings` (invocation reference). `run_command` skips this path and runs the command as given.
- **The simulation control.** `ShellApp` holds a `SimControl` (`seamwright-sim`; sim skill) and calls `sync` at the top of each frame. The preferences `resume_simulation` and `simulation_mode` and how the shell keeps them are in `references/preferences-and-themes.md`; the 3D view resends its grab every frame.
- **Strings.** Text the user sees comes from `Strings`. A fixed interface string is a `Text` variant. The name of a registry item (a command, tool, panel, kind, format, namespace, parameter or choice option) is looked up by a key derived from its id. `Strings::message` renders an engine `Message`.
- **Schema forms.** `param_field` draws one editor for a `ParamDef` and returns a `ParamChange` only when the user changed the value; the property panel and the parameter prompt draw through the same editors (`show_field`, the crate-private form that also returns the response). Number, int, length, angle and point fields evaluate typed arithmetic (`arithmetic`); text that does not parse stays in the field in the error colour and writes nothing. A `List` is one text field (`list_editor`). The 3D point and rotation editors, the property headings and the list text rules are in `references/schema-editors.md`.
- **Unit overrides.** A property that holds a length has a unit list in its heading. The pick is a `UnitOverrides` entry (`unit_overrides.rs`) keyed by scope and property id, set by `PanelEffect::SetUnitOverride` (a panel calls `PanelContext::set_unit_override`), read by `PanelContext::property_units`, and kept in each layout object of `layouts.json` (layouts file version 2; every other settings file stays at `SETTINGS_VERSION` 1, each file carrying its own version). Details: `references/schema-editors.md` and `references/dock.md`.
- **Keep proportions.** The parameter prompt's keep-ratio checkbox is described in `references/invoke-shortcuts-tool-bar.md`.
- **File pickers.** `FileDialogs` is implemented by the executable; the shell polls a `PendingPick` each frame (`references/executable.md`).
- **System clipboard.** `SystemClipboard` mirrors the session clipboard and answers paste; the rules are in `references/invoke-shortcuts-tool-bar.md`.
- **The transform panel.** `canvas.transform` (`TransformPanelView`, right dock) is a `PanelView` that reads the selection's bounds and queues `pattern.move`, `scale` or `rotate` through `PanelContext::run_command` with the drag's `GestureId`, and shows its lengths in the unit list of its one property `canvas.transform`; the pattern skill holds its rules.
- **Exit case tables.** Every new non-internal command needs a row in `app/tests/exit_cases/` and a new non-centre panel a toggle command row; the files, the row builder and the front-tab rule for `scene.objects` are in `references/exit-tests.md`.
- **Control driver.** `ShellApp::serve_control` runs mouse and key calls as one-frame steps: `references/control-driver.md`.
- **Folders, settings and the shell bus.** `AppDirs` resolves the per-user `config` and `data` folders; `SettingsFile` reads and writes the small JSON files in them. A shell command pushes a `ShellRequest` onto `ShellBus`, which `ShellApp::frame` drains after the panel effects (`references/lifecycle.md`).
- **The executable's log.** `logging::open_log` and `logging::init`, and the Windows release console setting, are in `references/executable.md`.
- **What this crate calls.** Every other library crate of the workspace, the toolkit (`eframe`, `egui`, `egui_tiles`), `glam`, `serde`, `serde_json`, `thiserror` and `tracing`. `rfd` and `tracing-subscriber` belong to the executable, not to this crate.

## Invariants

- No action exists outside the command registry. A menu entry, toolbar button, palette entry, keymap shortcut and layout, recent-file or open-document entry is a command or tool, or a run of one. The exceptions are Escape, Enter and Backspace while a tool runs (`ShellApp::dispatch_shortcuts` handles them before the keymap, as tool cancel, as confirm when the tool prompt accepts `PickKind::Confirm`, and as `ToolInput::Back` when it accepts `PickKind::Back`), and the Escape and Enter presses that the palette, the parameter prompt and the dialogs read themselves, and the Escape press that the preferences window reads (Enter is ignored while a chord is captured).
- Panels never mutate the session while drawing; they queue effects (`PanelEffect`).
- Every visible string is keyed. No user-visible literal lives outside `strings/en.json`; code names a `Text` variant or a registry item. Text a mod produces at run time is a `Message` with registered English, never English composed in code.
- Every `Text` key and every derived key of the built-in registry is in every built-in table. `strings/tests.rs` fails when a key is missing and when the English table holds a key nothing uses.
- A lookup goes to the active table, then the English table, then a fallback: the key itself for a `Text`, the mod's own label for a registry item, the namespace text for a namespace.
- An untouched field writes nothing: a frame with no edit queues no `seamwright.set_param` run, so it adds no undo step (`untouched_fields_record_no_undo_step`).
- A drag is one gesture: the steps of one drag share a `GestureId` and are one undo step.
- A settings file the program cannot use is never overwritten in that run (`SettingsFile::load` makes it not writable).
- Recovery slots are reused, and stale copies go to the recycle bin through the engine's `retire` helpers, never to permanent deletion (see the command skill).
- Every close goes through the engine's `seamwright.close`; `CommandError::UnsavedChanges` from it opens the close dialog. The shell has no close logic of its own.
- While a tool runs and its prompt accepts `PickKind::Back`, the status-bar prompt shows a `Text::PromptBack` button and Backspace (outside text fields) sends `ToolInput::Back`, handled in `ShellApp::dispatch_shortcuts` beside Escape and Enter. A `PickKind::Pointer` pick shows only the prompt message.
- Shortcuts never fire while `text_edit_focused()` is true, nor while the prompt, palette, a lifecycle dialog or a chord capture is open.
- Every shell command arrives with its handler: `ShellMod` builds each one from a body that pushes a `ShellRequest`, and `ShellApp::handle` matches every variant without a wildcard, so a new request cannot compile unhandled.

## Gotchas

- **Two-build registry, hashed toggle ids.** `assemble_registry` builds the registry twice: the first pass finds the panels outside the centre, the second adds a show-or-hide command for each, named `shell.toggle_panel_` plus the 64-bit FNV-1a hash of the panel id as sixteen hex digits (`toggle_panel_command`). The id is stable across runs, so a user's shortcut for it survives. Every registry the shell runs on comes from `assemble_registry`.
- **Property labels.** `Strings::property_label(group)` reads `property.<group id>`, else the group's label. `en.json` holds one line per group id (`property.seamwright.options` for every command and tool, `property.pattern.*` for the pattern kinds); `strings/tests.rs` collects the keys from every registered schema. Test kinds build their group with `fixtures::kind_grouped`.
- **The `Text` macro.** `define_texts!` generates `Text`, `Text::ALL` and the keys from one list of rows, so a new variant is one row (a doc comment, the variant and its key) plus a line in each built-in table.
- **Derived keys.** `command.<id>`, `tool.<id>`, `panel.<id>`, `kind.<id>`, `format.<id>`, `namespace.<namespace>`, `param.<owner>.<owner id>.<param>` and `choice.<owner>.<owner id>.<param>.<option id>`, where `<owner>` is `kind`, `command` or `tool`. A registered message has the key `message.<key>`, and a top bar dropdown `bar.<name>`.
- **A message keyed by a command id is translated through `command.<id>`**; any other message through `message.<key>`, else the English the mod registered, else the key. Placeholders are `{name}`.
- **A new built-in command, parameter, choice option or message needs its English line** in `strings/en.json`, or the key tests fail. A removed one leaves an unused key, which also fails.
- **`Strings::format` scans the template once.** A value that itself holds `{name}` is not expanded again, and a placeholder with no argument stays as written.
- **Translation gaps.** Errors and unknown languages: `references/strings-and-comment-scan.md`.
- **Long menus are laid out in columns.** See `references/menus.md`.
- **Function keys** are read from `egui::Key::name()` (`F` and a number, keys 1 to 24), so one parse covers them (`shortcuts::chord_from_key`).
- **Ctrl and Mod.** On macOS `Ctrl` and `Mod` chords are different keys; on Windows and Linux they are one. Compare chords through the keymap.
- **The focus outline is `widgets.active.bg_stroke`**, set for both looks by `theme::apply_theme` (2 logical pixels; `theme/tests.rs` asserts a contrast of at least 3 against the panel and window fills). The dock outlines the focused pane with the same stroke.
- **Layout trees store `hidden` beside the egui_tiles tree**, and visibility on load comes from that list alone (`references/dock.md`).
- **Banned literal shapes.** The comment scan reads every string literal; what to do with a flagged one is in `references/strings-and-comment-scan.md`.

## Tests and fixtures

The shell's whole-window tests are in `app/tests/` (`accessibility`, `drape`, `drape_exit`, `exit`, `layouts`, `lifecycle`, `menu_size`, `menus`, `startup`, `toolbar`); these modules have unit tests in `<stem>/tests.rs`: `dirs`, `dock`, `editors`, `icons`, `invoke`, `labels`, `menu_skeleton`, `navigation`, `palette`, `panel_context`, `prefs`, `prefs_window`, `properties`, `recovery_ui`, `settings_file`, `shell_mod`, `shortcuts`, `strings`, `theme`, `tool_bar`, `ui_registry` and `units` (`menu`, `status`, `generic_panel`, `document_area` and `shell_ui_mod` have no test file of their own); `strings/tests.rs` holds the key tests, with `LoneMod`, a mod that has no line in any table, for the fallback to a mod's own label; `dock/tests.rs` has its own fixtures (`references/dock.md`).

`fixtures.rs` (`cfg(test)`):

- `Shell` drives a `ShellApp` in a headless 1280 by 800 window through its accessibility tree. `Shell::start`, `start_at` (a root folder and a config closure), `start_quick_at` (1-second autosave) and `start_with_dialogs`. The rest of its methods (clicks by label, `press`, `type_into`, `choose`, `drag_by`, `run`, `status`, the accessibility queries) are listed with their subjects in the references.
- `PadMod` (namespace `pad`): note and pin kinds, commands that succeed and fail, one with a required `FilePath` (`pad.label_file`) and one with a choice (`pad.style_note`), a stamp tool and a left panel. It has no line in the built-in tables, so its text shows the English it registers. `ClashMod` gives a second command the chord `Mod+N` so the registry-conflict list is not empty.
- `FakeDialogs` (queued answers, `calls()`) is the `FileDialogs` stand-in. It answers at once; `hold()` keeps the next requests open until `release()`, for a picker the user has not answered.
- `scratch_dir()` makes a fresh folder under the workspace `temp/` named from the process id, the time of the process's first call and a counter, with `create_dir`, so a reused name fails the test. It returns a `ScratchDir` guard that recycles the folder with `seamwright_cmd::recycle` when dropped, so a test binds it for as long as it uses the folder and never chains `scratch_dir().join(..)`. `Shell::start` and `Shell::start_with_dialogs` own their folder through `start_owned`; a test that restarts a shell on the root of a crashed one makes its own scratch folder and uses `start_at`, and `Shell::keeping` hands a folder to a shell that keeps files open in it (a folder with an open file cannot be recycled).
- `INTERACTIVE` is the role set a control must have to be found, clicked and checked for a name: button, check box, radio button, text and multiline input, spin button, slider, colour well, combo box, menu item, tab, link, switch and splitter.

Fixture rules:

- `Shell::interactive` prefers the node inside a menu when several interactive nodes share a label (a toolbar twin of a menu entry); with the menus closed the toolbar button is the only match.
- End-to-end tests send positional pointer and key input through the control layer. `Shell::focus` is an accessibility action, for unit tests only; it must not stand in for Tab in a reach test.
- `Shell::press` sends `Mod` as Cmd on macOS and as Control elsewhere, with egui's `command` flag set on both.
