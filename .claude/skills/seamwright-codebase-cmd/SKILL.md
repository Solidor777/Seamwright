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
- **Built-ins.** Module `builtin`: `DocumentMod`, the `CMD_*` ids, `FORMAT_NATIVE`, `builtin_mods`, `builtin_registry`.
- **What this crate calls.** `seamwright-doc` (documents, schemas, messages, the native format), `seamwright-geom`, `glam`, `thiserror`, `tracing`, and `trash` for the one file the program itself retires.

Files by subject: `ids`, `keys`, `command`, `registry`, `session`, `tool`, `keymap`, `panel`, `format`, `builtin/document`.

## Invariants

- A built-in feature registers through a `Mod`, as a third-party mod does. `DocumentMod` registers the native format through `Registrar::format`.
- An id or message key given to a `Registrar` lies in the registering mod's namespace (`RegistryError::OutsideNamespace`).
- A command id is also a message key. Its English text is the command's label, and it is the undo label of each run. So a command and a message cannot share a key, in either registration order.
- One run of a command is one undo step: `CommandContext` gives a run a fresh `GestureId` unless the caller passes one. Runs that share a gesture, such as the steps of a drag, merge.
- A tool does not edit the document. It ends by running the command it declares, with the parameters it gathered. `RegistryBuilder::build` refuses a tool whose command no mod registered (`ToolCommandMissing`), so one mod's tool may issue another mod's command.
- A `DocumentHandle` is not reused after its document closes.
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
- **Saving.** The bytes go to `<file name>.tmp` beside the target, then a rename moves it over the target. If that fails, the document stays modified and a leftover temporary file goes to the recycle bin through `recycle`, which has a macOS body (the `NsFileManager` delete method) and a body for the other targets. A failure to recycle is logged and does not replace the save error.
- **Saving and opening add no undo step.** The history is written into the file, so undo works after reopening.
- **Tool input is checked before the tool sees it.** `Prompt::accepts` compares the input with the prompt. An object pick needs an object that exists in the active document. Refused input gives `ToolError::UnexpectedInput` and the tool keeps its state. An error from `Tool::input` also leaves the tool running.
- **Changing the active document does not end a running tool.** Only closing the active document, cancelling, finishing or starting another tool does.
- **Formats.** An extension is lowercase ASCII letters and digits with no dot. `Registry::format_for_path` lowercases the path's extension and returns the first registered format that lists it and has the codec for the direction asked.
- **Definitions hold closures.** `CommandDef`, `ToolDef`, `PanelDef` and `FormatDef` implement `Debug` by hand and cannot be compared.
- **`Session::run` clones the command's `run` closure handle** before building the context, so the context can borrow the session mutably.

## Tests and fixtures

- Each production file has its tests in `<stem>/tests.rs`: `ids`, `keys`, `registry`, `session`, `tool`, `keymap`, `builtin/document`.
- The crate-private `fixtures` module:
  - `GeoMod` (namespace `geo`): notes and segments, commands that succeed, fail and are disabled, the segment tool, a panel and a read-only format;
  - `ClashMod`: a command whose default shortcut clashes with `GeoMod`'s;
  - `geo_session`: a session over `GeoMod` with one active document;
  - `cmd`, `pn`, `qn`, `msg`: short parsers;
  - `scratch_dir`: a fresh folder under the workspace `temp/` for a test that writes files.
- Tests that fail a save on purpose move a real file to the recycle bin.
