---
name: seamwright-codebase-cmd
description: Use before reading, planning, implementing or reviewing code under src/seamwright-cmd/, or any work on Seamwright commands, tools, panels, keymaps, file format registration, mods, the registry or the session. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the command crate

`seamwright-cmd` holds the registries and the session: what mods contribute, and how a running application changes documents. It is headless. Load `seamwright-codebase-core` first, and `seamwright-codebase-doc` for the document types it builds on.

## Seams

- **Registration.** `Mod` and `Registrar` are the one registration path: sections, kinds, commands, tools, panels, file formats and messages. `RegistryBuilder` collects mods, and `Registry` is the frozen result. `Registry::from_mods` builds one in a single call.
- **Changing a document.** `Session::run` is the one way code outside the crate changes a document. A command body works through `CommandContext` (`edit_active`, `active_editor_mut`, `add_document`, `close_active`, `set_active_path`).
- **What the interface draws from.** `Session::command_statuses`, `Session::panel_content`, `Registry::message`, `Session::keymap`, and the tool methods `start_tool`, `tool_prompt`, `tool_preview`, `tool_input`, `cancel_tool`.
- **Selection.** `Selection` is the ordered list of distinct `ObjectId`s a user picked in one document; the last is `primary`. Each `OpenDocument` holds its own (`OpenDocument::selection`), so every view of a document shares it and a command's enabled test can read it. `Session::set_selection(handle, selection)` replaces it, keeping only ids that name an object of that document, and returns false for a handle no open document has. It records no undo step.
- **Tool values.** `ToolDef::values` is a `ParamSchema` of the typed values a tool's prompt can ask for that are not parameters of its command. The interface resolves a `PickKind::Value` name from the command's parameters first, then from `values`; every `ToolDef` sets it (`ParamSchema::empty()` when none).
- **What a tool reads.** `Tool::preview` and `Tool::input` get a `ToolView`: shared references to the active document and to that document's `Selection` (`ToolView::document`, `ToolView::selection`), so a tool reads both and changes neither. `Session::tool_preview` and `Session::tool_input` build it from the active `OpenDocument`.
- **Tool input kinds.** `PickKind` and `ToolInput` pair as `Point`/`Point`, `Object`/`Object`, `Value`/`Value`, `Confirm`/`Confirm`, `Pointer { stream, anchor }`/`Pointer(PointerInput)` and `Back`/`Back`; `Prompt::accepts` refuses any other pairing with `ToolError::UnexpectedInput`. A `PointerInput` is one whole gesture in millimetres: `samples` holds every sampled position only when the prompt asked for `stream`, `anchor` is the point an interface constrains angles against under Shift, and `tolerance` is the interface's pick distance at the current zoom. `Back` asks a tool to take back its last step.
- **Command selection.** `CommandContext::set_selection` stores the active document's selection after the run. `Session::run` applies it only when the run succeeds, to the document active after the run, and then prunes every selection, so a creation command can select what it made and a failed run leaves the selection alone. A later call in the same run replaces an earlier one.
- **Gesture cancel.** `Session::cancel_gesture` calls `Editor::cancel_gesture`, which reverts and drops the newest undo step only when the editor's open gesture is the given one, leaving no redo step. Undo, redo and a later edit under another gesture close the open gesture, so a cancel after them returns false. The selection is pruned afterwards.
- **Clipboard.** `Session::clipboard` holds one `Fragment` for every document; `Session::set_clipboard` stores it and adds one to `Session::clipboard_serial`, which an interface that mirrors the clipboard compares with the value it saw last. `CommandContext::set_clipboard` records a fragment during a run and `Session::run` stores it only when the run succeeds, so a failed run leaves the clipboard and serial alone.
- **Document handles.** `DocumentHandle::raw` is the handle's number: it grows with each document a session adds and is never reused within the session. The recovery store names a document's copy from it.
- **Panels.** `PanelDef` carries a `DockSide` (`Left`, `Right`, `Bottom`, `Center`): the side the panel docks to until the user moves it. `Center` stands for the middle of the window, as a tab beside the other centre panels. A panel's content is data (`PanelContent` of `PanelItem`s), built from the session.
- **Internal commands.** `CommandDef::internal` marks a command run by interface code and scripts. Menus, the command palette and the keymap editor leave it out. The built-in internal commands are `seamwright.set_param` (`CMD_SET_PARAM`), `seamwright.open_recovered` (`CMD_OPEN_RECOVERED`), `pattern.unlock` (`CMD_UNLOCK`) and `pattern.lock` (`CMD_LOCK`), and no others.
- **Recovery store.** `recovery::RecoveryStore` keeps copies of modified documents that outlive a crash; the interface opens it on start (`RecoveryStore::open`), calls `write_modified` on a timer and after a save, `CrashedRun::resolve` once the user has answered, and `close` on an orderly quit. The rules are under Gotchas.
- **Retiring files.** The `retire` module holds the two helpers that move files out of the way: `recycle(path)` (public, re-exported at the crate root; to the recycle bin, by a macOS method that needs no automation permission; a failure is logged and returned to no one; the interface crate's test fixtures and the recovery doc examples use it) and the crate-private `write_replacing(path, temporary, bytes)` (write to a temporary file, then rename it over the target). A document save and the recovery store both write through `write_replacing`, and both retire files through `recycle`.
- **Built-ins.** Module `builtin`: `DocumentMod` and `PatternMod` (both in `builtin_mods`; the pattern skill covers the second), the `CMD_*` ids, `FORMAT_NATIVE`, `builtin_mods`, `builtin_registry`.
- **What this crate calls.** `seamwright-doc` (documents, schemas, messages, the native format), `seamwright-geom`, `glam`, `serde_json` (the recovery manifest), `thiserror`, `tracing`, and `trash` for the files the program itself retires.

Files by subject: `ids`, `keys`, `command`, `registry`, `session`, `selection`, `tool`, `keymap`, `panel`, `format`, `recovery`, `retire`, `builtin/document`.

## Invariants

- A built-in feature registers through a `Mod`, as a third-party mod does. `DocumentMod` registers the native format through `Registrar::format`.
- An id or message key given to a `Registrar` lies in the registering mod's namespace (`RegistryError::OutsideNamespace`).
- A command id is also a message key. Its English text is the command's label, and it is the undo label of each run. So a command and a message cannot share a key, in either registration order.
- One run of a command is one undo step: `CommandContext` gives a run a fresh `GestureId` unless the caller passes one. Runs that share a gesture, such as the steps of a drag, merge.
- A tool does not edit the document. It ends by running the command it declares, with the parameters it gathered. `RegistryBuilder::build` refuses a tool whose command no mod registered (`ToolCommandMissing`), so one mod's tool may issue another mod's command.
- A `DocumentHandle` is not reused after its document closes.
- A selection holds only ids of objects its document has. `Session::run` prunes every open document's selection after each run that reaches the command body (an unknown or disabled command, or a `Params` error, returns before it), whether the command succeeded or not, because an edit, an undo or a redo can remove objects.
- Nothing the crate retires is deleted permanently: it goes to the recycle bin.
- Registries iterate in registration order.
- A panel is data (`PanelContent`), not drawing code. This crate has no interface library.
- A command test runs the command, undoes, and compares the document with the original.
- User-visible text is a `Message` whose English text is registered with `Registrar::message`. Test mods do the same.

## Gotchas

- **Keymap conflicts: first wins.** `Keymap::from_registry` binds command defaults in registration order, then tool defaults. A chord already bound keeps its action, and the later one is reported as a `KeymapConflict` and logged by `Session::new`.
- **A keymap is built for one `Platform`.** It normalizes every chord it stores or is given. `Ctrl` and `Mod` chords are one binding on Windows and Linux and two on macOS. Compare chords through the keymap, not by hand.
- **`Save` with no path.** `seamwright.save` returns `CommandError::NoPath`. The interface answers by running `seamwright.save_as`.
- **`Close` with unsaved changes.** `seamwright.close` returns `CommandError::UnsavedChanges` unless its `discard` parameter is true. The interface asks the user, then saves or runs it again with `discard`.
- **Closing ends the running tool** and picks the next active document: the smallest handle above the closed one, else the largest below it.
- **Saving.** The bytes go through `retire::write_replacing`: to `<file name>.tmp` beside the target, then a rename moves it over the target. If that fails, the document stays modified and a leftover temporary file goes to the recycle bin through `retire::recycle`, which calls the private `move_to_bin`; that has a macOS body (the `NsFileManager` delete method, because the default method drives the file manager application and needs a permission a headless run lacks) and a body for the other targets. A failure to recycle is logged and does not replace the save error.
- **Saving and opening add no undo step.** The history is written into the file, so undo works after reopening.
- **`seamwright.set_param`** (internal) sets one parameter on every listed object as one recorded edit. Its parameters are `objects` (a reference list), `param` (the name as text, up to 64 characters), `value` (any type) and `component` (`whole`, `x` or `y`; default `whole`). `whole` replaces the value. `x` or `y` replaces that coordinate of a point parameter, keeps each object's other coordinate, and needs `value` to be a length in millimetres. An empty `objects` list does nothing. Three messages, registered by the document mod, report a refused edit as `CommandError::Failed`: `seamwright.set_param_bad_name` (the `param` text is not a parameter name; carries a `name` argument), `seamwright.set_param_needs_length` (a coordinate edit whose value is not a length in millimetres) and `seamwright.set_param_needs_point` (a coordinate edit of a parameter that holds no point). A missing parameter is `CommandError::Params`.
- **`seamwright.open_recovered`** (internal) takes `path` (the recovered copy) and `original` (the file the copy stands in for; the default is an empty path). It opens the copy like `seamwright.open`, gives the document `original` as its file unless that is empty, keeps the copy's undo history, and marks the document modified (`mark_unsaved`), so the user is asked about it on close.
- **A recovery slot** is one folder `slot-<n>` per run under the store's root. The owning run holds an exclusive lock on the file `lock` for as long as it runs. `open` skips a slot whose lock it cannot take (a live run, which is how a crash differs from a second copy of the program). A slot whose lock it takes and whose manifest `recovery.json` says `running` with documents listed is a crashed run (`CrashedRun`). A `running` slot with no documents, a `closed` slot and a `resolved` slot are reusable: `open` reuses the first one found and moves everything in it except the lock and the manifest to the recycle bin; with none it creates the next-numbered slot.
- **The manifest** has exactly the fields `format` (`seamwright-recovery`), `version` (1), `state` (`running`, `closed` or `resolved`) and `documents` (each `file` and `original`, the saved-in path or null). A slot whose manifest is missing, larger than 1 MiB, of another layout or version, or that names a copy file not called `doc-<number>.seamwright` is left alone and logged, so a manifest cannot point the store at a file outside its slot. A path that is not Unicode is written as null with a warning.
- **`write_modified`** writes one native-format copy (`doc-<handle number>.seamwright`, with the undo history) per modified document, then replaces the manifest, then moves copies no longer listed to the recycle bin. A failure before the manifest write leaves the earlier manifest in force. `CrashedRun::resolve` marks the manifest `resolved`, recycles the copies and releases the lock; a `CrashedRun` dropped without resolving keeps its copies for a later run. `RecoveryStore::close` marks the manifest `closed` and releases the lock; a dropped store writes nothing, which is what a crash leaves.
- **Tool input is checked before the tool sees it.** `Prompt::accepts` compares the input with the prompt. An object pick needs an object that exists in the active document. Refused input gives `ToolError::UnexpectedInput` and the tool keeps its state. An error from `Tool::input` also leaves the tool running.
- **Changing the active document does not end a running tool.** Only closing the active document, cancelling, finishing or starting another tool does.
- **Formats.** An extension is lowercase ASCII letters and digits with no dot. `Registry::format_for_path` lowercases the path's extension and returns the first registered format that lists it and has the codec for the direction asked.
- **Definitions hold closures.** `CommandDef`, `ToolDef`, `PanelDef` and `FormatDef` implement `Debug` by hand and cannot be compared.
- **`Session::run` clones the command's `run` closure handle** before building the context, so the context can borrow the session mutably.

## Tests and fixtures

- These production files have their tests in `<stem>/tests.rs`: `ids`, `keys`, `registry`, `session`, `tool`, `keymap`, `selection`, `recovery`, `builtin/document`. `command`, `format`, `panel` and `retire` have no test file of their own.
- The crate-private `fixtures` module:
  - `GeoMod` (namespace `geo`): notes and segments, commands that succeed, fail and are disabled, the segment tool, a panel and a read-only format;
  - `ClashMod`: a command whose default shortcut clashes with `GeoMod`'s;
  - `geo_session`: a session over `GeoMod` with one active document;
  - `cmd`, `pn`, `qn`, `msg`: short parsers;
  - `scratch_dir`: a fresh folder under the workspace `temp/` for a test that writes files. It returns a guard that recycles the folder when dropped, so the test binds it (`let scratch = scratch_dir();`) for as long as it uses the folder; a chained `scratch_dir().join(..)` recycles it at the end of the statement.
- Tests that fail a save on purpose move a real file to the recycle bin.
