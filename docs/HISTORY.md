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
