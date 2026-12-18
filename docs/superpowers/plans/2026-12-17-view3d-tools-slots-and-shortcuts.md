# 3D Tools, Tool Slots and Shortcuts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development (the plan's execution method is parallel) to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A person who selects a piece or a solid in the 3D view sees handles on it at once and reaches Move, Rotate and Scale with one click or one key; related tools share one button in the tool grid; Q, W, E and R choose the 3D tools over the 3D view and Space switches Simulate; pieces in the 2D view look solid.

**Architecture:** A command can limit its shortcuts to one panel. The keymap keys each binding by chord and limit, and the shell looks a shortcut up for the key panel: the pane under the pointer, else the focused pane. A tool slot is one grid button registered with several commands; the shell remembers each slot's active member, and every route that runs a member makes it active. The 3D view's on/off Transform tool becomes one active tool out of five (Select, Move, Rotate, Scale, Pin), with Move active at start.

**Tech Stack:** Rust, egui 0.37, egui_tiles 0.18, egui_kittest, wgpu. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-17-view3d-tools-slots-and-shortcuts-design.md`

## Design conflicts found

1. **The keymap holds one action per chord.** `Keymap` in `src/seamwright-cmd/src/keymap.rs` stores `BTreeMap<KeyChord, Action>`, so W cannot be both Move Tool (3D view only) and Walk Pieces (everywhere). The design also says the saved keymap file "records chords and actions as it does today". This plan keys bindings by chord and limit and keeps the file format. The meaning of the file's lists changes slightly: when a chord's set of actions differs from the defaults, the chord goes in `unbound` and every action it now has goes in `bound`. Older files load unchanged; a `bound` pair in an older file replaces only the action with the same limit on that chord (Task 1).
2. **The control layer will always report a 3D tool.** `ReadProject.tool` is the first tool-mode command that is on (`src/seamwright-ui/src/control/read.rs`). One of the five 3D tools is always on, so a program with no 2D tool running reports Move Tool where it reported nothing. The design is silent. This plan builds nothing for it and rewrites the control tests to the new truth (Task 4).
3. **The control layer cannot turn the active choice tool off.** `set_tool` with `on: false` on the active Move, Rotate, Scale or Select Tool runs its command, which chooses the same tool again, so nothing changes. The design is silent. This plan builds nothing for it; Task 8 records it in the ui skill's control-driver reference.

## Choices this plan makes where the design leaves it open

- The limit lives on `CommandDef` as `shortcut_panel: Option<PanelId>`; a limit naming a panel no mod registered is not checked.
- Tools (`Action::Tool`) never carry a limit; only commands do, as the design says.
- Simulate stays a hold-choice button, not a slot: its click runs Simulate, and its menu rows set the solver mode, drawn as today (no icon column). It gains the corner triangle and the secondary-click opening.
- Slot menu rows show the member's icon, name and shortcut, with a radio mark on the active member.
- Corner triangle: a filled right triangle, legs 5 points, set 2 points in from the button's right and bottom edges, in the button's current text colour.
- Icons: Select Tool uses `Icon::ARROW_POINTER` (shared with the 2D Select Pieces mode), Move Tool uses the glyph today named `Icon::TRANSFORM`, renamed `Icon::UP_DOWN_LEFT_RIGHT` (its Font Awesome name), Rotate Tool `Icon::ROTATE` and Scale Tool `Icon::UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER` (both shared with the snap switches of the top bar).
- 2D colours: the design's starting fills, and the computed replacements for the colours that fall below 3:1 against them (Task 3). `rubber_band` and `preview` stay equal to `selection`, as they are today.
- The design's three known limits go to the tracking files as: limit 1 and limit 3 to `docs/TODO.md` (work deferred to the owner's decision), limit 2 to `docs/OPEN_BUGS.md` (a key press that does two things).

## Model/Effort directives
- Plan writer: sdd-plan-writer-opus, dispatched.
- Loop owner: the dispatching session (mainline).
- Execution method: parallel
- Builders: seamwright-coder (escalation seamwright-coder-opus). Group reviews: seamwright-spec-reviewer with seamwright-code-reviewer as a pair. Final review: sdd-final-reviewer.

## Buddy-check directives
- The offer could not be made: the owner was away and had delegated plan approval. The dispatching session decided as follows, and the owner can overrule it.
- Plan buddy check: not run.
- Flagged tasks: none.
- Unflagged tasks showing risk signals: single-review.

## Lanes

Each lane runs in its own git worktree with its own Cargo build folder. The one-at-a-time resource is **the screen**: a real program window that a task launches to take a picture. Only one task may have the program open at a time.

| Task | Writes (files and folders) | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Shortcuts limited to a panel; Space for Simulate | `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/keymap.rs`, `src/seamwright-cmd/src/keymap/tests.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-sim/src/control.rs`, `src/seamwright-ui/src/dock.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/prefs_window.rs`, `src/seamwright-ui/src/prefs_window/tests.rs`, `src/seamwright-ui/src/shortcuts/tests.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/app/tests/exit.rs`, `src/seamwright-ui/src/app/tests/startup.rs`, `src/seamwright-ui/src/app/tests/key_panel.rs` (new), `src/seamwright-ui/src/app/tests/mod.rs` | none | none | G1 | on landing | yes (the order of shortcut dispatch against the widget with keyboard focus) |
| T2 Tool slots | `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/button_row.rs`, `src/seamwright-ui/src/button_row/tests.rs`, `src/seamwright-ui/src/slots.rs` (new), `src/seamwright-ui/src/slots/tests.rs` (new), `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/panel_context/tests.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/top_bar.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/tests/sim_modes.rs`, `src/seamwright-ui/src/view3d/tests/row.rs`, `src/seamwright-ui/src/view3d/tests/bar.rs`, `src/seamwright-ui/src/view3d/tests/slots.rs` (new), `src/seamwright-ui/src/view3d/tests/mod.rs` | none | T1 (both edit `app.rs` and `fixtures.rs`) | G1 | on landing | yes (a pressed button's release must not run its command after the menu opens) |
| T3 Solid piece fill in the 2D view | `src/seamwright-render/src/canvas/style.rs`, `src/seamwright-render/src/canvas/style/tests.rs`; pictures under `<run folder>/pictures/` and scratch under `<run folder>/picture-config/` (outside the repository) | the screen | none | G2 | on landing | no |
| T4 The five 3D tools, their grid and keys | `src/seamwright-ui/src/view3d/mod.rs`, `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/view3d/tests/` (`tools.rs` new, `mod.rs`, `row.rs`, `bar.rs`, `gizmo.rs`, `pins.rs`, `pieces.rs`, `grab.rs`, `camera.rs`), `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`, `src/seamwright-ui/src/app/tests/primitives.rs`, `src/seamwright-ui/src/app/tests/toolbar.rs`, `src/seamwright-ui/src/control/tests/cancel.rs`, `src/seamwright-ui/src/control/tests/commands.rs`, `src/seamwright-ui/src/control/tests/read.rs`, `src/seamwright-ui/src/fixtures.rs` | none | T1, T2 | G3 | phase end | yes (Escape and Pin both change the active tool; their order decides which tool results) |
| T5 Remove the dropdown button | `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/button_row.rs`, `src/seamwright-ui/src/button_row/tests.rs`, `src/seamwright-ui/src/icons.rs` | none | T4 | G3 | phase end | no |
| T6 A 12-point handle hit band | `src/seamwright-render/src/view3d/gizmo.rs`, `src/seamwright-render/src/view3d/gizmo/tests.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs` | none | T4 | G3 | phase end | no |
| T7 Pictures for the owner | pictures under `<run folder>/pictures/`, scratch under `<run folder>/picture-config/` (outside the repository; nothing in the repository) | the screen | T2, T4, T5, T6 | G4 | phase end | no |
| T8 Skills, tracking documents and work log | `.claude/skills/seamwright-codebase-cmd/`, `.claude/skills/seamwright-codebase-ui/`, `.claude/skills/seamwright-codebase-scene/`, `.claude/skills/seamwright-codebase-render/`, `.claude/skills/seamwright-codebase-sim/`, `.claude/skills/seamwright-codebase-mcp/`, `docs/HISTORY.md`, `docs/OPEN_BUGS.md`, `docs/TODO.md`, `docs/PLAN.md`, `docs/design/ARCHITECTURE.md` | none | T1, T2, T3, T4, T5, T6, T7 | G4 | phase end | no |
| T9 The grid under the pieces in the 2D view | `src/seamwright-ui/src/canvas/view.rs`, its test file, `src/seamwright-render/src/canvas/` only if needed; pictures under `<run folder>/pictures/` | the screen | T3 | G2 | on landing | no |

T9 was added after the pictures of T3 showed the grid drawn over the fill. T3 can run beside T1 and T2 from the start; it shares no file with them. T5 and T6 can run side by side after T4. T3 and T7 never hold the screen at once.

| Stop | Where | Kind |
|---|---|---|
| The default keymap already has a clash this work did not add (the clash test fails on a chord none of the new shortcuts uses): report the chord and the actions; do not change existing keys | T1 Step 6 | stops this lane |
| A mouse click on a grid button gives that button the keyboard focus, so Space presses it again | T1 Step 9 | stops this lane |
| The picture taken before the change does not show the new rectangle piece filled, with a fill close to the background as the design describes (for example, no fill at all) | T3 Step 1 | stops this lane |
| A window test of the design cannot be made to fail without the change it tests | any task, its "run to see it fail" step | stops this lane |

## Global Constraints

Every task's brief includes this whole section. Builders and reviewers start without the project's instruction file, so the rules they need are here.

- **The request.** The owner asked: in the 3D view, rotate pieces with the mouse and have a Select tool; related tools share one grid button that opens a menu on a held press (cube and sphere in one, move, rotate and scale in one); W Move, E Scale, R Rotate, and those keys change the shared button; Space switches simulating on and off; pieces in the 2D view look solid. Build what the task says and nothing more. Work the owner left for later (selecting by dragging a box, dragging an object without a handle, an angle or distance readout during a drag, a status line saying why no handles show, one handle set that moves and turns) is not built by any task.
- **Skills.** Load `seamwright-codebase-core` first, then the skill that owns each folder you touch: `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-ui` (`src/seamwright-ui/`), `seamwright-codebase-scene` (`src/seamwright-ui/src/view3d/` and `src/seamwright-render/src/view3d/`), `seamwright-codebase-render` (`src/seamwright-render/`), `seamwright-codebase-sim` (`src/seamwright-sim/`). Subagents do not get skills by themselves; invoke them.
- **Commands.** Run every cargo command as `node scripts/limited-cargo.mjs cargo <args>` (it limits jobs and test threads to the idle processors). The commit gate is `pnpm gate:commit`. No step pushes, and no step uses `--no-verify`.
- **No new dependency.** No crate is added to any `Cargo.toml`.
- **Public API.** New public items are only these two, each named in the Interfaces block of its task: the way a command limits its shortcuts to a panel (Task 1: the field `CommandDef::shortcut_panel`, the builder `CommandDef::with_shortcut_panel`, and the keymap methods that read limits, `Keymap::limit_of` and `Keymap::clash`, with the changed signatures of `Keymap::lookup` and `Keymap::unbind`), and the way to register a slot (Task 2: `UiRegistrar::panel_toolbar_slot` and its error `UiRegistryError::EmptySlot`). Everything else new is `pub(crate)` or private.
- **Tests.** Test bodies live in sibling files: `#[cfg(test)] mod tests;` in the production file, the body in `<stem>/tests.rs`. A window test does the steps it tests with simulated clicks, drags and keys through the control layer, using the `Shell` fixture in `src/seamwright-ui/src/fixtures.rs`; only its set-up may run commands or set values directly. Each window test listed in a task fails without that task's change: run it once before the change and see it fail. A test that a limit of 10 seconds or less in real time can fail has a name starting with `timed_`. A test item named like a test helper (`test_*`, `*_for_test`) is never public outside a test build.
- **Documentation.** Every item, public or private, has a doc comment (`cargo clippy -- -D missing-docs -D clippy::missing-docs-in-private-items`). Every documented public function has a usage example in its doc comment. A Rust `mod` item carries no outer doc comment. The first line of every new source file is `// SPDX-License-Identifier: GPL-3.0-only`.
- **Comments, strings and names.** A comment says what the code does or why, in the present tense. No dates, no task, step, phase or milestone names, no references to any repository document (plan, spec, design doc), no history ("previously", "was", "replaced"), no names of proprietary programs. This covers comments, string literals (assert messages too) and identifiers, test names included; `pnpm lint:comments` checks it. Cite type and member names, never file names or line numbers.
- **Strings.** Every text a person sees is keyed in `src/seamwright-ui/strings/en.json` through `Text` in `src/seamwright-ui/src/strings.rs`. A key no code uses, or a `Text` with no key, fails `src/seamwright-ui/src/strings/tests.rs`.
- **Exit cases.** Every command that is not internal has a row in `src/seamwright-ui/src/app/tests/exit_cases/`, in registry order; the exit tests run each command from its menu or grid button, its shortcut and the command palette.
- **No suppressions.** No `#[allow]` or `#[expect]` of any lint. Code made unused by a change is deleted.
- **File size.** A code file over 5,000 lines fails the gate; split rather than grow past it.
- **Shell.** In Bash, do not run `grep`, `egrep`, `fgrep` or `sed` and do not use a heredoc (`<<`): a hook blocks them. Search with the Grep tool or `rg`, read line ranges with Read, edit with Edit. Nothing is deleted permanently: move files to the recycle bin with `trash`.
- **Repository identity.** No absolute local path, host name or user name in a tracked file or a commit message, and no session link in a commit message. Commit with the repository's own git identity.
- **Reference picture.** `reference-samples/ui/tool-slot-hold-menu.png` is ignored by git. Never commit it, and copy nothing from it (no icons, no layout).
- **Documentation truthfulness.** A task that writes or checks documentation follows `.claude/doc-truthfulness-rules.md`; pass that path to its builder and reviewers.

### Picture procedure

`<run folder>` is a folder outside the repository that the dispatching session names in each brief.

Tasks 3 and 7 take pictures from the built program in a real window, driven through its control layer over HTTP. The program is the screen resource: close it before the task ends.

1. Build in the lane's worktree: `node scripts/limited-cargo.mjs cargo build -p seamwright`. The program is `seamwright` (`seamwright.exe` on Windows) in the `debug` folder of the Cargo target directory that `cargo metadata --format-version 1 --no-deps` reports as `target_directory`.
2. Make a scratch folder `<run folder>/picture-config/<task>-<palette>/` holding `appdata/Seamwright/` and `localappdata/`. The program reads its per-user folders from the environment variables `APPDATA` and `LOCALAPPDATA` on Windows (`AppDirs::from_env` in `src/seamwright-ui/src/dirs.rs`).
3. Write `appdata/Seamwright/preferences.json`: the default preferences body, laid out as the test `the_default_body_has_the_documented_shape` in `src/seamwright-ui/src/prefs/tests.rs` spells it out, with `"format": "seamwright-preferences"`, `"version": 1`, `"theme"` set to `"dark"` or `"light"`, and `"remote"` set to `{"on": true, "keep_on": true, "key": <a key of the form remote_from in src/seamwright-ui/src/prefs/json.rs accepts>}`.
4. Start the program with those two variables set, through the shell tool with a short timeout (for example `.timeout(5000)`) so it moves to the background; keep its task id. Wait until it answers.
5. Talk to it with `curl -s -X POST http://127.0.0.1:<port>/mcp -H "Authorization: Bearer <key>" -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" --data-binary @<body file>`, where `<port>` is the first of 47630 to 47639 that answers and each body file is a JSON-RPC 2.0 `tools/call` written with the Write tool into the scratch folder. Do not send an `Origin` header (the server refuses requests that carry one). The functions are `list_commands`, `run_command {command, params}`, `read_project`, `select`, `list_controls`, `mouse {action, at, button}`, `keys {press}`, `find_point`, `picture {panel}` and `wait {until | seconds}`.
6. `picture` answers with a base64 PNG image block. Decode it to a file under `<run folder>/pictures/` (PowerShell: `[IO.File]::WriteAllBytes(<path>, [Convert]::FromBase64String(<data>))`) and look at it with Read before going on.
7. Quit with the program's quit command through `run_command` (its id is `shell.quit`); if the window is still open after 10 seconds, stop the process you started, by its id. Move the scratch folder to the recycle bin with `trash` when the task ends; keep the pictures.

## Review Focus

The five inputs most likely to bite a person that the design implies and its own test list does not exercise. Each has its test in the owning task.

1. **Typing a space in a text field.** A person naming an object or typing a value presses Space with a text field focused; Simulate must not switch. Test `space_in_a_text_field_does_not_switch_simulate`, Task 1.
2. **A button reached with Tab, then a click elsewhere.** After Tab puts the focus on a grid button, a mouse click on the 3D view takes the focus away, so the next Space switches Simulate and does not press the old button. Test `space_after_tab_and_a_click_elsewhere_switches_simulate`, Task 1.
3. **A changed key keeps its panel.** A person who changes Rotate Tool from R to Y in Preferences gets Y over the 3D view only; Y over the 2D view does not choose Rotate. Test `a_rebound_tool_key_keeps_its_panel`, Task 4.
4. **A secondary click on Simulate.** It opens the mode menu and does not switch Simulate on. Test `a_secondary_click_opens_the_modes_without_toggling`, Task 2.
5. **A tool chosen by key shows on its slot.** E over the 3D view makes Scale Tool the face of the Move, Rotate, Scale slot, drawn pressed. Test `a_key_chosen_tool_becomes_the_slot_face`, Task 4.

---

### Task 1: Shortcuts limited to a panel, and Space for Simulate

The owner asked for W, E and R to choose the 3D tools and for Space to switch Simulate on and off. W, E and R already start 2D tools (Walk Pieces, Ellipse Piece, Rectangle Piece), so this task lets a command limit its shortcuts to one panel and adds Space to Simulate. The 3D tool commands that use the limit come in Task 4; this task proves the limit with a test mod.

Rules this task builds, from the design:
- A command can limit its shortcuts to one panel. The limit belongs to the command, not to a chord: rebinding keeps it, and a person cannot choose one.
- The key panel is the panel whose pane holds the pointer, or the panel with the panel focus when the pointer is over no pane. The pane is the whole area the dock gives the panel, grid and top bar included.
- In its panel a limited shortcut wins over an unlimited one on the same chord.
- Two actions clash when they share a chord and the same limit (two unlimited actions have the same limit: none).
- Preferences accepts Space; Enter and Tab stay refused. While any widget has the keyboard focus, a plain Space (no modifiers) goes to the widget, not to a shortcut, so a button reached with Tab is still pressed with Space.

**Files:**
- Modify: `src/seamwright-cmd/src/command.rs` (`CommandDef`)
- Modify: `src/seamwright-cmd/src/keymap.rs`; Test: `src/seamwright-cmd/src/keymap/tests.rs`
- Modify: `src/seamwright-cmd/src/session.rs` (`Session::command_statuses`); Test: `src/seamwright-cmd/src/session/tests.rs` (its `lookup` calls)
- Modify: `src/seamwright-sim/src/control.rs` (`simulate_def`)
- Modify: `src/seamwright-ui/src/dock.rs` (`Dock::key_panel` beside `Dock::request_frame`)
- Modify: `src/seamwright-ui/src/app.rs` (`dispatch_shortcuts`, the `PrefsChange::Bind` and `PrefsChange::Unbind` arms, a test-only pane reader)
- Modify: `src/seamwright-ui/src/prefs.rs` (`KeymapOverrides::diff`, `KeymapOverrides::apply`); Test: `src/seamwright-ui/src/prefs/tests.rs`
- Modify: `src/seamwright-ui/src/prefs_window.rs` (`read_capture`, `shortcut_row`, `PrefsChange::Unbind`); Test: `src/seamwright-ui/src/prefs_window/tests.rs`
- Modify: `src/seamwright-ui/src/shortcuts/tests.rs` (its `lookup` calls)
- Modify: `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Modify: `src/seamwright-ui/src/fixtures.rs` (`Shell::hover`, `Shell::hover_panel`, `Shell::press_over`, `LimitedMod`)
- Modify: `src/seamwright-ui/src/app/tests/exit.rs`, `src/seamwright-ui/src/app/tests/startup.rs`, `src/seamwright-ui/src/app/tests/mod.rs`
- Create: `src/seamwright-ui/src/app/tests/key_panel.rs`

Every caller of the changed keymap methods must be updated. Found by search: `src/seamwright-cmd/src/session.rs` (`command_statuses`), `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-ui/src/shortcuts/tests.rs`, `src/seamwright-ui/src/prefs_window.rs` (`read_capture`, `shortcut_row`), `src/seamwright-ui/src/prefs.rs`, `src/seamwright-ui/src/app.rs` (`dispatch_shortcuts` and the keymap arms of the preferences changes), `src/seamwright-ui/src/prefs/tests.rs`, `src/seamwright-ui/src/prefs_window/tests.rs`, `src/seamwright-ui/src/app/tests/exit.rs` (`spare_chords`, `the_spare_chord_pool_covers_every_unbound_command`), `src/seamwright-ui/src/app/tests/startup.rs` (`preferences_on_disk_set_the_keymap_at_start`). `src/seamwright-ui/src/labels.rs` uses only `chords_for`, which keeps its signature. Run `rg -n "\.lookup\(|\.unbind\(" src` after the change to confirm none is left.

**Interfaces:**
- Consumes: nothing from earlier tasks.
- Produces (public, in `seamwright-cmd`):
  - `pub shortcut_panel: Option<PanelId>` on `CommandDef`, `None` by default.
  - `pub fn with_shortcut_panel(self, panel: PanelId) -> CommandDef`.
  - `Keymap::lookup(&self, chord: &KeyChord, key_panel: Option<&PanelId>) -> Option<&Action>`: the action bound to the chord with the key panel as its limit, else the unlimited one.
  - `Keymap::limit_of(&self, action: &Action) -> Option<&PanelId>`.
  - `Keymap::clash(&self, chord: &KeyChord, action: &Action) -> Option<&Action>`: the other action bound to the chord with the same limit as `action`.
  - `Keymap::bind(&mut self, chord: KeyChord, action: Action) -> Option<Action>`: same signature; replaces only the action with the same limit on that chord and returns it.
  - `Keymap::unbind(&mut self, chord: &KeyChord, action: &Action) -> bool`: removes that one binding; true when it existed.
  - `Keymap::chords_for` and `Keymap::bindings` keep their signatures; `bindings` yields a chord once for every action bound on it.
- Produces (crate-internal, in `seamwright-ui`):
  - `Dock::key_panel(&self, pointer: Option<egui::Pos2>) -> Option<PanelId>`.
  - `PrefsChange::Unbind { chord: KeyChord, action: Action }` in place of `PrefsChange::Unbind(KeyChord)`.
  - `Text::PrefsShortcutInPanel`, key `prefs.shortcut_in_panel`, English `"{chord} in {panel}"`.
  - Fixtures: `Shell::hover(&mut self, at: egui::Pos2)` (moves the pointer through the control layer, then runs frames until idle); `Shell::hover_panel(&mut self, panel: &str)` (hovers the centre of the panel's pane as the dock recorded it in the last frame; fails the test when the panel has no pane on screen); `Shell::press_over(&mut self, panel: &str, chord: &str)` (`hover_panel`, then `press`); `ShellApp::pane_rect(&self, panel: &PanelId) -> Option<egui::Rect>` under `#[cfg(test)]`, reading `Dock::panel_rect`.
  - Fixture `pub(crate) struct LimitedMod { pub(crate) runs: Arc<AtomicUsize> }`: namespace `limited`; a panel `limited.view` labelled "Limited View", built the way `PadMod` builds its notes panel; command `limited.act` "Limited Act", shortcut `W`, limited to `limited.view`, whose run adds 1 to `runs`; command `limited.other` "Limited Other", no shortcut, limited to `limited.view`.

- [ ] **Step 1: Write the failing keymap tests in `src/seamwright-cmd/src/keymap/tests.rs`**

Add a test mod `LimitMod` there (namespace `lim`): `lim.near` with shortcut W limited to `lim.view`, `lim.far` with shortcut W and no limit, `lim.near2` with no shortcut limited to `lim.view`, `lim.far2` with no shortcut and no limit, `lim.elsewhere` with no shortcut limited to `lim.other`. The limit is not checked against registered panels, so the mod registers no panel. Helper `fn act(id: &str) -> Action` gives `Action::Command(cmd(id))`.

```rust
#[test]
fn a_limited_binding_wins_in_its_panel_only() {
    let (keymap, conflicts) = Keymap::from_registry(&lim_registry(), Platform::Linux);
    assert!(conflicts.is_empty());
    let w = KeyChord::parse("W").unwrap();
    let view = PanelId::parse("lim.view").unwrap();
    let other = PanelId::parse("lim.other").unwrap();
    assert_eq!(keymap.lookup(&w, Some(&view)), Some(&act("lim.near")));
    assert_eq!(keymap.lookup(&w, Some(&other)), Some(&act("lim.far")));
    assert_eq!(keymap.lookup(&w, None), Some(&act("lim.far")));
    assert_eq!(keymap.limit_of(&act("lim.near")), Some(&view));
    assert_eq!(keymap.limit_of(&act("lim.far")), None);
}

#[test]
fn a_limited_binding_alone_acts_only_in_its_panel() {
    // lim_registry without lim.far
    let w = KeyChord::parse("W").unwrap();
    assert_eq!(keymap.lookup(&w, Some(&view)), Some(&act("lim.near")));
    assert_eq!(keymap.lookup(&w, Some(&other)), None);
    assert_eq!(keymap.lookup(&w, None), None);
}

#[test]
fn clash_needs_the_same_chord_and_the_same_limit() {
    assert_eq!(keymap.clash(&w, &act("lim.near2")), Some(&act("lim.near")));
    assert_eq!(keymap.clash(&w, &act("lim.far2")), Some(&act("lim.far")));
    assert_eq!(keymap.clash(&w, &act("lim.elsewhere")), None);
    assert_eq!(keymap.clash(&w, &act("lim.near")), None);
}

#[test]
fn two_defaults_on_one_chord_and_one_limit_are_a_conflict() {
    // a mod with two commands, both W, both limited to lim.view
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].kept, act("lim.first"));
    assert_eq!(conflicts[0].dropped, act("lim.second"));
}

#[test]
fn bind_and_unbind_touch_one_limit_only() {
    let mut keymap = /* from lim_registry() */;
    assert_eq!(keymap.bind(w, act("lim.near2")), Some(act("lim.near")));
    assert_eq!(keymap.lookup(&w, None), Some(&act("lim.far")));
    assert!(keymap.unbind(&w, &act("lim.far")));
    assert!(!keymap.unbind(&w, &act("lim.far")));
    assert_eq!(keymap.lookup(&w, Some(&view)), Some(&act("lim.near2")));
    assert_eq!(keymap.lookup(&w, None), None);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-cmd keymap`
Expected: compile errors naming `with_shortcut_panel`, `limit_of`, `clash` and the extra argument of `lookup`.

- [ ] **Step 3: Build the limit in `seamwright-cmd`**

In `src/seamwright-cmd/src/command.rs`: the field and builder in the Interfaces block, each with a doc comment and a usage example. In `src/seamwright-cmd/src/keymap.rs`: `Keymap` stores `bindings: BTreeMap<(KeyChord, Option<PanelId>), Action>` and `limits: BTreeMap<CommandId, PanelId>`; `from_registry` fills `limits` from each command's `shortcut_panel` and reports a `KeymapConflict` for a second default on the same chord and limit (first registered keeps it, as today); the methods as in the Interfaces block, with their doc examples updated. In `Session::command_statuses` the default shortcut is shown while `self.keymap.lookup(chord, self.keymap.limit_of(&action)) == Some(&action)`. Update `src/seamwright-cmd/src/session/tests.rs` to the new `lookup`.

- [ ] **Step 4: Run the crate's tests and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-cmd`
Expected: all pass.

- [ ] **Step 5: Write the failing interface tests**

In `src/seamwright-ui/src/app/tests/startup.rs`:

```rust
/// The built-in commands, tools and test mods give no two actions one chord and one limit, on
/// any of the three systems.
#[test]
fn the_default_keymap_has_no_clash_on_any_system() {
    let shell = Shell::start();
    let registry = shell.app().session().registry();
    for platform in [Platform::Windows, Platform::MacOs, Platform::Linux] {
        let (_, conflicts) = Keymap::from_registry(registry, platform);
        assert!(conflicts.is_empty(), "{platform:?}: {conflicts:?}");
    }
}
```

In `src/seamwright-ui/src/prefs/tests.rs`, with two helpers: `registry() -> Arc<Registry>` (the registry of a shell started with `LimitedMod`, so W carries Limited Act in `limited.view` and Walk Pieces everywhere) and `defaults() -> Keymap` (`Keymap::from_registry(&registry(), Platform::current()).0`); `chord` and `command` are the file's existing helpers:

```rust
#[test]
fn a_keymap_written_before_panel_limits_loads_the_same() {
    // literal: a whole preferences body of today's shape (as the_default_body_has_the_documented_shape
    // spells it out) whose keymap binds Mod+J to shell.quit and unbinds Mod+N, each written
    // exactly as to_json in prefs/json.rs writes them today
    let prefs = from_json(&literal).unwrap();
    let mut keymap = defaults();
    prefs.keymap.apply(&mut keymap, &registry);
    assert_eq!(keymap.lookup(&chord("Mod+J"), None), Some(&command("shell.quit")));
    assert_eq!(keymap.lookup(&chord("Mod+N"), None), None);
}

#[test]
fn overrides_keep_a_limited_and_an_unlimited_action_on_one_chord() {
    let defaults = defaults();
    let mut current = defaults.clone();
    current.unbind(&chord("W"), &command("canvas.mode_walk"));
    current.bind(chord("W"), command("shell.quit"));
    let overrides = KeymapOverrides::diff(&defaults, &current);
    let mut again = defaults.clone();
    overrides.apply(&mut again, &registry);
    let view = PanelId::parse("limited.view").unwrap();
    assert_eq!(again.lookup(&chord("W"), Some(&view)), Some(&command("limited.act")));
    assert_eq!(again.lookup(&chord("W"), None), Some(&command("shell.quit")));
}
```

The existing test `overrides_for_unregistered_actions_are_skipped` already covers a saved binding that names a command no mod registers: `KeymapOverrides::apply` skips it with a warning and binds the rest. This is what happens to a saved binding of the removed `view3d.transform_tool` (Task 4); no new test is needed for it.

In `src/seamwright-ui/src/prefs_window/tests.rs`, rewrite `a_capture_ignores_the_keys_that_activate_a_button` to loop over `["Enter", "Tab"]` only, with `KEY_RESERVED` set to `"Enter and Tab cannot be shortcuts"`, and add:

```rust
/// Space is a chord like any other: capturing it for Quit asks about Simulate, which has it.
#[test]
fn a_capture_accepts_space() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    shell.press("Space");
    assert!(!shell.has(KEY_RESERVED));
    assert!(shell.has(&format!("{} is already used by Simulate", chord_label("Space"))));
}

/// A limited shortcut shows its panel, and a chord is taken only by an action with the same limit.
#[test]
fn a_limited_shortcut_shows_its_panel_and_is_checked_by_its_limit() {
    let mut shell = Shell::start_owned(|c| c.with_mod(Box::new(LimitedMod::default())));
    open_page(&mut shell, "Keyboard");
    shell.enter_value("Filter", "Limited");
    assert!(shell.has(&format!("{} in Limited View", chord_label("W"))));
    shell.click("Add Shortcut for Limited Other");
    shell.press("W");
    assert!(shell.has(&format!("{} is already used by Limited Act", chord_label("W"))));
    shell.click("Cancel");
    shell.enter_value("Filter", "Quit");
    start_quit_capture(&mut shell);
    shell.press("W");
    assert!(shell.has(&format!("{} is already used by Walk Pieces", chord_label("W"))));
}
```

`LimitedMod::default()` gives a fresh counter (derive or write `Default`).

- [ ] **Step 6: Run them and see them fail; check the default keymap**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- startup prefs`
Expected: compile errors for the new `lookup` and `unbind` signatures until Step 7. After Step 7, `the_default_keymap_has_no_clash_on_any_system` must pass. **Stop (stops this lane):** if it fails on a chord that none of this work's new shortcuts (Space here; Q, W, E, R limited to the 3D view in Task 4) uses, report the chord, the platform and the two actions, and change no existing key: changing them is outside the design.

- [ ] **Step 7: Move the interface to the new keymap**

- `KeymapOverrides::diff(defaults, current)`: for every chord whose set of bound actions differs between the two, list the chord in `unbound` when `defaults` binds it, and list every action `current` binds on it in `bound`. The file format in `src/seamwright-ui/src/prefs/json.rs` does not change.
- `KeymapOverrides::apply(keymap, registry)`: for each chord in `unbound`, unbind every action the keymap has on it; then bind each `bound` pair whose action is registered, as today.
- `read_capture` in `src/seamwright-ui/src/prefs_window.rs`: the refused keys are `[Key::Enter, Key::Tab]`, and the comment says why (they move between and press the focused controls). The taken check is `keymap.clash(&chord, &action)` in place of `lookup`. `prefs.key_reserved` reads `"Enter and Tab cannot be shortcuts"`.
- `shortcut_row`: a chord of an action whose `limit_of` is a panel shows `Text::PrefsShortcutInPanel` with `chord` and `panel` (the panel's name from `Strings::panel_label` of `registry.panel(id)`); its remove button pushes `PrefsChange::Unbind { chord, action }`, which `app.rs` applies with `keymap.unbind(&chord, &action)`.
- Update the remaining callers listed above to `lookup(&chord, None)` where they mean the unlimited binding.

- [ ] **Step 8: Write the failing window tests in `src/seamwright-ui/src/app/tests/key_panel.rs`**

Register the file in `src/seamwright-ui/src/app/tests/mod.rs`. Set-up helpers in the file: `square_over_a_cube() -> Shell` (a 500 mm square from `pattern.create_rectangle` and a cube from `scene.add_cube`, both by command, with `view3d.main` shown); `simulate_on(&Shell) -> bool` (the check state of `sim.simulate` is `(CheckKind::Toggle, true)`); `object_count(&Shell) -> usize`; `focus_by_tab(&mut Shell, label: &str)` (presses Tab until `focused_label()` is `label`, at most 300 presses, else fails).

```rust
#[test]
fn space_switches_simulate_over_either_view_and_after_a_grid_click() {
    let mut shell = square_over_a_cube();
    shell.press_over("view3d.main", "Space");
    assert!(simulate_on(&shell));
    shell.press_over("canvas.pattern", "Space");
    assert!(!simulate_on(&shell));
    shell.click("Reset Cloth");
    assert_eq!(shell.focused_label(), None, "the click gave the button the keyboard focus");
    shell.press("Space");
    assert!(simulate_on(&shell));
    shell.press("Space");
    assert!(!simulate_on(&shell));
}

#[test]
fn space_presses_a_button_focused_by_tab() {
    let mut shell = square_over_a_cube();
    let before = object_count(&shell);
    focus_by_tab(&mut shell, "Add Cube");
    shell.press("Space");
    assert_eq!(object_count(&shell), before + 1);
    assert!(!simulate_on(&shell));
}

#[test]
fn space_after_tab_and_a_click_elsewhere_switches_simulate() {
    let mut shell = square_over_a_cube();
    focus_by_tab(&mut shell, "Add Cube");
    let empty = shell.app().view3d_rect().unwrap().left_top() + egui::vec2(20.0, 20.0);
    shell.click_view3d(empty, false);
    assert_eq!(shell.focused_label(), None);
    shell.press("Space");
    assert!(simulate_on(&shell));
}

#[test]
fn space_in_a_text_field_does_not_switch_simulate() {
    let mut shell = square_over_a_cube();
    // set-up: select the cube by command so its fields show
    shell.click("Width");
    shell.press("Space");
    assert!(!simulate_on(&shell));
}

#[test]
fn a_limited_shortcut_acts_only_over_its_panel() {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut shell = Shell::start_owned(|c| c.with_mod(Box::new(LimitedMod { runs: runs.clone() })));
    shell.show_panel("limited.view");
    shell.press_over("limited.view", "W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_ne!(canvas_mode(&shell), Some(CanvasMode::Walk));
    shell.press_over("canvas.pattern", "W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(canvas_mode(&shell), Some(CanvasMode::Walk));
}

#[test]
fn a_limited_shortcut_follows_the_focused_panel_when_the_pointer_is_over_no_pane() {
    // LimitedMod shell as above; a click inside limited.view gives it the panel focus
    let menu_bar = shell.rect_of("Edit").center();
    shell.hover(menu_bar);
    shell.press("W");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
```

`canvas_mode(&Shell) -> Option<CanvasMode>` reads `shell.app().canvas_status().map(|status| status.mode)`, as the exit case of `canvas.mode_walk` does.

- [ ] **Step 9: Run them and see them fail; check the clicked button**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- key_panel`
Expected: the Space tests fail (Space is bound to nothing), the limited tests fail (no key panel yet). **Stop (stops this lane):** after Step 10, if `space_switches_simulate_over_either_view_and_after_a_grid_click` fails at the `focused_label` assertion, a mouse click gives a grid button the keyboard focus, and Space would press it again. Report it with the test output; do not work around it. (Reading of egui 0.37: only text edits and drag values ask for focus on a click, so this is not expected.)

- [ ] **Step 10: Build the key panel, the focus rule and Space for Simulate**

- `Dock::key_panel(pointer)`: the panel whose recorded pane rectangle holds the pointer, else the focused panel; `Dock::request_frame` uses the same choice (share one private function).
- `dispatch_shortcuts` in `src/seamwright-ui/src/app.rs`: before the keymap lookup, a plain Space (no modifiers) while `ctx.memory(|memory| memory.focused())` is `Some` is left in the input for the widget. Then `self.session.keymap().lookup(&chord, self.dock.key_panel(self.pointer).as_ref())`.
- `simulate_def` in `src/seamwright-sim/src/control.rs`: `.with_shortcut(KeyChord::parse("Space").unwrap())`, no limit.
- `src/seamwright-ui/src/app/tests/exit.rs`: `spare_chords` treats a chord as spare only when no binding of any limit uses it (read `keymap.bindings()`); in `commands_run_from_a_shortcut`, after the case's set-up, when `keymap.limit_of(&action)` is a panel, call `shell.show_panel(panel)` and `shell.press_over(panel, chord)` in place of `shell.press(chord)`.

- [ ] **Step 11: Run the tests this task touches and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-cmd`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- key_panel startup prefs shortcuts exit sim_modes`, then `node scripts/limited-cargo.mjs cargo test -p seamwright-sim`
Expected: all pass.

- [ ] **Step 12: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit the files above with the message "Let a command limit its shortcuts to one panel; Space switches Simulate".

**Done when:** a limited shortcut acts only for its key panel and wins there over an unlimited one; Space switches Simulate over either view and after a click on a grid button, and goes to a widget that has the keyboard focus; Preferences accepts Space, refuses Enter and Tab, shows the panel beside a limited chord and checks clashes by limit; the default keymap has no clash on the three systems; older keymap files load the same.

### Task 2: Tool slots

The owner asked for the cube and the sphere to share one button in the tool grid, where a click-and-hold opens a menu to switch the slot's active tool (as in the owner's reference picture), and the same for move, rotate and scale. This task builds the slot for any panel's grid, uses it for the four Add Primitive commands, and gives Simulate's existing hold menu the same corner triangle and a secondary-click opening. The Move, Rotate, Scale slot is registered in Task 4.

Rules this task builds, from the design:
- Face: the active member's icon, and a small triangle in the lower right corner. Simulate's button gets the triangle too.
- A click runs the active member.
- A held press of half a second (`HOLD_SECONDS` in `src/seamwright-ui/src/button_row.rs`), or a click with the secondary button, opens a menu beside the button. Each row shows the member's icon, name and shortcut; the active member is marked. Choosing a row runs that member and makes it active. Simulate's menu also opens on a secondary click.
- A member run any other way (shortcut, menu, command palette, control layer) also becomes the slot's active member.
- The slot looks pressed when its active member's check is on (the active tool).
- The first member is active at start; the choice is not saved.
- Mods add a slot through the same registrar as the built-in ones.

**Files:**
- Modify: `src/seamwright-ui/src/ui_registry.rs`; Test: `src/seamwright-ui/src/ui_registry/tests.rs`
- Create: `src/seamwright-ui/src/slots.rs` and `src/seamwright-ui/src/slots/tests.rs`; Modify: `src/seamwright-ui/src/lib.rs` (`mod slots;`)
- Modify: `src/seamwright-ui/src/button_row.rs` (`draw_button`, `hold_popup`, `show_grid`); Test: `src/seamwright-ui/src/button_row/tests.rs`
- Modify: `src/seamwright-ui/src/menu.rs` (`EntryLook` and its three construction sites), `src/seamwright-ui/src/top_bar.rs` (one `EntryLook` construction site)
- Modify: `src/seamwright-ui/src/panel_context.rs` (`PanelEnv`, `command_entry`'s `EntryLook`, new `slot_entry`, the `PanelEnv` built in this file's test code); Test: `src/seamwright-ui/src/panel_context/tests.rs` (its two `PanelEnv` constructions)
- Modify: `src/seamwright-ui/src/app.rs` (a `slots: SlotState` field, the `PanelEnv` construction, `run_noting_recent`)
- Modify: `src/seamwright-ui/src/fixtures.rs` (`Shell::is_marked_in_menu`)
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (`View3dUiMod::register_ui`: the four Add Primitive buttons become one slot)
- Modify: `src/seamwright-ui/src/view3d/tests/sim_modes.rs`, `src/seamwright-ui/src/view3d/tests/row.rs`, `src/seamwright-ui/src/view3d/tests/bar.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs`
- Create: `src/seamwright-ui/src/view3d/tests/slots.rs`

**Interfaces:**
- Consumes: Task 1's fixtures `Shell::hover` and `Shell::press_over` are available; nothing else.
- Produces (public): `UiRegistrar::panel_toolbar_slot(&mut self, panel: &PanelId, members: &[(CommandId, Icon)]) -> Result<(), UiRegistryError>`, with a doc comment and usage example like `panel_toolbar_item`'s; the error variant `UiRegistryError::EmptySlot(PanelId)`. It refuses an unknown panel (`UnknownPanel`), an unknown member (`UnknownCommand`), an empty list (`EmptySlot`), and a member that already has a grid button, already sits in a slot, or is listed twice (`DuplicatePlacement`). The slot takes one grid cell, in registration order, as an item of its first member.
- Produces (crate-internal):
  - `UiRegistry::toolbar_slot(&self, first: &CommandId) -> &[(CommandId, Icon)]` (empty for a command that starts no slot) and `UiRegistry::slot_of(&self, member: &CommandId) -> Option<&CommandId>` (the slot's first member). `has_button` and `is_in_a_grid` count every member.
  - `pub(crate) struct SlotState` (`Default`): `fn active<'a>(&self, first: &CommandId, members: &'a [(CommandId, Icon)]) -> &'a (CommandId, Icon)` and `fn ran(&mut self, command: &CommandId, registry: &UiRegistry)`.
  - `PanelEnv::slots: &'a SlotState`.
  - `menu::EntryLook::icon: Option<Icon>`, drawn before the text in the icon font; `None` at every existing construction site.
  - `panel_context::slot_entry(ui: &mut egui::Ui, env: PanelEnv<'_>, member: &CommandId, icon: Icon, active: bool) -> bool`: a row with `icon: Some(icon)`, the member's text and shortcut as `command_entry` gives them, and `check: Some((CheckKind::Choice, active))`.
  - `button_row::draw_button` gains `corner: bool`; `button_row::hold_popup` gains `active: Option<&CommandId>` (`Some` for a slot: rows by `slot_entry`; `None` for hold choices: rows by `command_entry` as today).
  - Constants in `button_row.rs`: `CORNER_LEG_POINTS: f32 = 5.0`, `CORNER_INSET_POINTS: f32 = 2.0`.
  - Fixture `Shell::is_marked_in_menu(&self, label: &str) -> bool`: the node labelled `label` inside the open menu is a checked radio button. A slot's face and its menu row share a label, so `is_selected` cannot tell them apart.

- [ ] **Step 1: Write the failing registry and state tests**

In `src/seamwright-ui/src/ui_registry/tests.rs`:

```rust
#[test]
fn a_slot_is_one_grid_item_that_lists_its_members() {
    // register panel p and commands a, b; then panel_toolbar_slot(&p, &[(a, Icon::CUBE), (b, Icon::SPHERE)])
    assert_eq!(ui.panel_toolbar_items(&p), [(Action::Command(a.clone()), Icon::CUBE)]);
    assert_eq!(ui.toolbar_slot(&a), [(a.clone(), Icon::CUBE), (b.clone(), Icon::SPHERE)]);
    assert_eq!(ui.slot_of(&b), Some(&a));
    assert!(ui.is_in_a_grid(&Action::Command(b.clone())));
}

#[test]
fn a_slot_refuses_an_empty_list_and_a_placed_member() {
    assert_eq!(registrar.panel_toolbar_slot(&p, &[]), Err(UiRegistryError::EmptySlot(p.clone())));
    // a member that has a button, a member listed twice, a member of another slot
    assert!(matches!(result, Err(UiRegistryError::DuplicatePlacement(_))));
    // a member no mod registered; a panel no mod registered
    assert!(matches!(result, Err(UiRegistryError::UnknownCommand(_))));
    assert!(matches!(result, Err(UiRegistryError::UnknownPanel(_))));
}
```

In `src/seamwright-ui/src/slots/tests.rs`:

```rust
#[test]
fn the_first_member_is_active_until_another_member_runs() {
    let mut state = SlotState::default();
    assert_eq!(state.active(&a, members).0, a);
    state.ran(&b, &registry);
    assert_eq!(state.active(&a, members).0, b);
    state.ran(&unrelated, &registry);
    assert_eq!(state.active(&a, members).0, b);
}
```

- [ ] **Step 2: Write the failing window tests**

In `src/seamwright-ui/src/view3d/tests/slots.rs` (register it in `src/seamwright-ui/src/view3d/tests/mod.rs`). Helpers: `count_of(&Shell, kind: &str) -> usize` (objects of the kind in the active document); `hold(&mut Shell, label: &str)` (press at `rect_of(label).center()` with `press_view3d`, `advance(HOLD_SECONDS + 0.1)`, `release_view3d`, the idiom of `hold_simulate` in `sim_modes.rs`). Use `shell_with_view()` from `view3d/tests/picking.rs`.

```rust
#[test]
fn the_primitive_slot_adds_its_active_member() {
    let mut shell = shell_with_view();
    shell.click("Add Cube");
    assert_eq!(count_of(&shell, "scene.cube"), 1);
    hold(&mut shell, "Add Cube");
    for label in ["Add Cube", "Add Sphere", "Add Capsule", "Add Cone"] {
        assert!(shell.has_in_menu(label), "{label}");
    }
    assert!(shell.is_marked_in_menu("Add Cube"));
    assert_eq!(count_of(&shell, "scene.cube"), 1, "the release of the hold added nothing");
    shell.click("Add Sphere");
    assert_eq!(count_of(&shell, "scene.sphere"), 1);
    assert!(shell.has("Add Sphere") && !shell.has("Add Cube"));
    shell.click("Add Sphere");
    assert_eq!(count_of(&shell, "scene.sphere"), 2);
}

#[test]
fn a_secondary_click_opens_the_slot_menu() {
    let mut shell = shell_with_view();
    shell.secondary_click("Add Cube");
    assert!(shell.has_in_menu("Add Cone"));
    assert_eq!(count_of(&shell, "scene.cube"), 0);
}

#[test]
fn a_member_run_from_the_command_palette_becomes_the_face() {
    let mut shell = shell_with_view();
    shell.press("Mod+Shift+P");
    shell.type_text("Add Capsule");
    shell.press("Enter");
    assert_eq!(count_of(&shell, "scene.capsule"), 1);
    assert!(shell.has("Add Capsule") && !shell.has("Add Cube"));
}
```

In `src/seamwright-ui/src/view3d/tests/sim_modes.rs`, replace `a_held_secondary_press_opens_no_pop_up` (the design now opens the menu on a secondary click) with:

```rust
/// A secondary click on Simulate opens its modes and does not switch it on.
#[test]
fn a_secondary_click_opens_the_modes_without_toggling() {
    let mut shell = shell_with_square();
    shell.secondary_click("Simulate");
    assert!(shell.has_in_menu("Normal") && shell.has_in_menu("Fitting") && shell.has_in_menu("Animation"));
    assert!(!simulate_on(&shell));
}
```

- [ ] **Step 3: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- ui_registry slots sim_modes`
Expected: compile errors for `panel_toolbar_slot` and `SlotState`; after they compile, the window tests fail because four Add buttons show and a secondary click opens nothing.

- [ ] **Step 4: Build the slot**

- Registry: `slots: BTreeMap<CommandId, Vec<(CommandId, Icon)>>` keyed by the first member, beside `hold_choices`.
- `SlotState`: a map from first member to active member; `ran` records a command that `registry.slot_of` places in a slot.
- `ShellApp::run_noting_recent`: after `self.session.run(...)` succeeds, `self.slots.ran(command, &self.ui_registry)`. Every route funnels through it (menu, shortcut, palette, panel effects, and the control layer's `Started::begin` in `src/seamwright-ui/src/control/commands.rs`), which is what makes every route count. The fixture's `Shell::run` and `Shell::run_command` call the session directly for set-up, so they do not change a face; a test that checks a face uses a person's route.
- `show_grid`: for an item whose command starts a slot, draw the active member (its action and icon) with `corner: true`, push the active member on a click, and call `hold_popup` with the members and `Some(active)`. Hold-choice buttons (Simulate) are drawn with `corner: true` as well.
- `hold_popup`: also opens the popup when `response.secondary_clicked()`.
- Slots are drawn only by `show_grid` (panel grids); the shared row under the menu bar (`show`) holds no slots.
- `draw_button` with `corner`: paint a filled right triangle with legs `CORNER_LEG_POINTS`, its right angle `CORNER_INSET_POINTS` in from the button's lower right corner, in the button's current text colour.
- `View3dUiMod::register_ui`: replace the four `panel_toolbar_item` calls for the Add Primitive commands with one `panel_toolbar_slot` in the order Add Cube (`Icon::CUBE`), Add Sphere (`Icon::SPHERE`), Add Capsule (`Icon::CAPSULE`), Add Cone (`Icon::CONE`), at the place the four buttons had.
- Update the tests that list the grid: `the_view_shows_its_own_row_of_buttons` in `view3d/tests/row.rs` lists `["Add Cube", "Transform Tool", "Transform Tool choices"]`; `the_left_grid_keeps_only_its_tools` in `view3d/tests/bar.rs` expects `["scene.add_cube", "view3d.transform_tool", "sim.simulate", "sim.reset", "view3d.pin_tool"]` and its doc comment says the four Add Primitive commands share one slot.

- [ ] **Step 5: Run the tests this task touches and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- ui_registry slots sim_modes button_row panel_context menu row bar exit`
Expected: all pass. The exit tests still reach each Add Primitive command through its menu entry.

- [ ] **Step 6: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Add tool slots and put the four primitives in one".

**Done when:** a panel's grid can hold a slot registered by any mod; the primitive slot runs its active member on a click, opens its menu on a half-second press or a secondary click, and shows whichever member ran last by any route; Simulate's button carries the triangle and opens its modes on a secondary click without switching.

### Task 3: Solid piece fill in the 2D view

The owner saw pieces in the 2D view as wireframe. They are filled, but the fill is close to the background (lightness, CIE L*, 24 against 11 in the dark palette and 90 against 98 in the light one). This task makes the fill stand apart and keeps every colour drawn on a piece readable against it. It first takes a picture to confirm what the owner saw.

**Files:**
- Modify: `src/seamwright-render/src/canvas/style.rs` (`CanvasPalette::light`, `CanvasPalette::dark`)
- Test: `src/seamwright-render/src/canvas/style/tests.rs`
- Pictures (not in the repository): `<run folder>/pictures/2d-fill-before-dark.png`, `2d-fill-before-light.png`, `2d-fill-after-dark.png`, `2d-fill-after-light.png`

**Interfaces:**
- Consumes: nothing from other tasks.
- Produces: new values in `CanvasPalette::light()` and `CanvasPalette::dark()`; no signature changes.

- [ ] **Step 1: Take the pictures before the change**

Follow the Picture procedure in Global Constraints, once with `"theme": "dark"` and once with `"light"`. In each: read the parameter schema of `pattern.create_rectangle` from `list_commands`, run it for a 300 mm by 200 mm piece, run `canvas.zoom_fit`, then `picture {"panel": "canvas.pattern"}`. Save as `2d-fill-before-dark.png` and `2d-fill-before-light.png` and look at each. **Stop (stops this lane):** if a picture does not show the piece filled, with a fill close to the background (for example, no fill at all, or only an outline), report what it shows with the picture paths and do not change colours.

- [ ] **Step 2: Write the failing palette tests in `src/seamwright-render/src/canvas/style/tests.rs`**

Add a helper `fn lightness(colour: Rgba) -> f64`: CIE 1976 L* from the relative luminance Y that the file's `luminance` helper gives, `L* = 116 * Y^(1/3) - 16` when `Y > 216/24389`, else `Y * 24389/27` (CIE 15:2004, CIE 1976 L*a*b*).

```rust
/// Both palettes fill a piece at least 20 lightness units away from the background.
#[test]
fn the_piece_fill_stands_apart_from_the_background() {
    for (name, palette) in [("light", CanvasPalette::light()), ("dark", CanvasPalette::dark())] {
        let gap = (lightness(palette.piece_fill) - lightness(palette.background)).abs();
        assert!(gap >= 20.0, "{name}: {gap}");
    }
}

/// Every colour drawn on a piece keeps a contrast of at least 3 to 1 against the piece fill.
#[test]
fn colours_drawn_on_a_piece_contrast_with_its_fill() {
    for (name, palette) in [("light", CanvasPalette::light()), ("dark", CanvasPalette::dark())] {
        for (role, colour) in [
            ("outline", palette.outline), ("internal", palette.internal), ("hole", palette.hole),
            ("selection", palette.selection), ("hover", palette.hover), ("handle", palette.handle),
            ("text", palette.text), ("locked", palette.locked), ("warning", palette.warning),
        ] {
            let ratio = contrast(colour, palette.piece_fill);
            assert!(ratio >= 3.0, "{name} {role}: {ratio}");
        }
    }
}
```

- [ ] **Step 3: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render style`
Expected: both fail (gap 13 in the dark palette and 8 in the light one; several colours under 3:1).

- [ ] **Step 4: Set the new colours**

Values (sRGB, alpha 255). The fills are the design's starting values; the other colours were computed to keep the fill contrast at 3:1 or more by moving each failing colour toward white (dark palette) or black (light palette) and keeping its hue. Colours not listed keep their values.

| Palette | Field | From | To |
|---|---|---|---|
| dark | `piece_fill` | 58, 56, 52 | 92, 88, 82 |
| dark | `internal` | 130, 160, 230 | 148, 173, 234 |
| dark | `hole` | 230, 130, 130 | 234, 151, 151 |
| dark | `locked` | 150, 150, 160 | 173, 173, 181 |
| dark | `selection`, `rubber_band`, `preview` | 90, 160, 255 | 118, 176, 255 |
| light | `piece_fill` | 232, 226, 214 | 198, 190, 174 |
| light | `warning` | 200, 110, 0 | 152, 84, 0 |
| light | `locked` | 120, 120, 130 | 100, 100, 108 |
| light | `selection`, `rubber_band`, `preview` | 0, 100, 220 | 0, 95, 209 |
| light | `hover` | 80, 160, 250 | 51, 102, 160 |
| light | `handle` | 0, 130, 95 | 0, 114, 84 |

These values are computed, not yet run. If a test still fails on one of them, move that colour a little further the same way until it passes, and report the value you used.

- [ ] **Step 5: Run the crate's tests and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render`
Expected: all pass, including `outlines_contrast_with_the_background`.

- [ ] **Step 6: Take the pictures after the change**

The same as Step 1, saved as `2d-fill-after-dark.png` and `2d-fill-after-light.png`. Look at each: the piece reads as a solid shape and its outline is clear.

- [ ] **Step 7: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Fill 2D pieces well apart from the background". Report the four picture paths.

**Done when:** both palette tests pass, the existing style tests pass, and the before and after pictures are saved.

### Task 4: The five 3D tools, their grid and keys

The owner could not rotate a piece in the 3D view without typing values, and found no Select tool. The cause: the Transform tool starts switched off, starts in Move, and Rotate sits behind a small arrow button or the key T. This task makes one of five tools always active (Select, Move, Rotate, Scale, Pin; Move at start), lays out the 3D view's grid with the Move, Rotate, Scale slot, gives Q, W, E and R to the tools over the 3D view, and removes the on/off Transform tool and its keys G, T and S.

Rules this task builds, from the design:
- One of five tools is active, shared by all open documents, as the tool state is today. Move is active at start.
- **Select** draws no handles and grabs no cloth; a click selects as today (an object alone, Shift to add or remove, empty space to clear).
- **Move, Rotate, Scale** draw their handles on the selection whenever it holds an unlocked solid or piece and no simulation runs; a click that misses the handles still selects. During a simulation a press on cloth grabs it.
- **Pin** works as today. Escape with no pin started, a click on the lit Pin button, and the Pin Tool command while Pin is active each return to the tool that was active before Pin.
- During a simulation Select selects and Pin pins; neither grabs.
- All five are tool-mode commands, so the control layer lists them. Select, Move, Rotate and Scale are a choice of one (`CheckKind::Choice`); Pin stays a switch (`CheckKind::Toggle`).
- Escape otherwise cancels a drag, lets go of grabbed cloth or drops a started pin, and never changes the tool.
- The command `view3d.transform_tool` is removed. `view3d.gizmo_move`, `view3d.gizmo_rotate` and `view3d.gizmo_scale` keep their ids and are named Move Tool, Rotate Tool and Scale Tool; `view3d.select_tool` (Select Tool) is new. The Transform submenu of the Tools menu lists Select Tool, Move Tool, Rotate Tool, Scale Tool, then the two axes entries.
- Keys, each limited to the panel `view3d.main`: Q Select Tool, W Move Tool, E Scale Tool, R Rotate Tool. G, T and S are removed.
- The grid, two columns, filled row by row: Select | slot (Move, Rotate, Scale); Pin | slot (Add Cube, Add Sphere, Add Capsule, Add Cone); Simulate | Reset Cloth.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/mod.rs` (constants, `State`, `View3dShared`, `View3dMod::mode_command`, `View3dMod::register`, `View3dUiMod::register_ui`)
- Modify: `src/seamwright-ui/src/view3d/view.rs` (the import of `CMD_TRANSFORM_TOOL`, `idle_gizmo`, `step_grab`, the Escape handling, the press on cloth)
- Modify: `src/seamwright-ui/src/icons.rs` (rename `Icon::TRANSFORM` to `Icon::UP_DOWN_LEFT_RIGHT`; doc comments of `ARROW_POINTER`, `ROTATE`, `UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER` name their new uses)
- Modify: `src/seamwright-ui/src/builtin_tree.rs` (imports; the `TRANSFORM_COMMANDS` row of `TOOLS`)
- Modify: `src/seamwright-ui/strings/en.json` (remove `command.view3d.transform_tool`; `command.view3d.gizmo_move` "Move Tool", `command.view3d.gizmo_rotate` "Rotate Tool", `command.view3d.gizmo_scale` "Scale Tool"; add `command.view3d.select_tool` "Select Tool")
- Modify: `src/seamwright-ui/src/fixtures.rs` (`Shell::menu_shortcut`)
- Create: `src/seamwright-ui/src/view3d/tests/tools.rs`; Modify: `src/seamwright-ui/src/view3d/tests/mod.rs`
- Modify (rewrite every use of the removed command, dropdown, keys and Escape rule; list below): `src/seamwright-ui/src/view3d/tests/row.rs`, `bar.rs`, `gizmo.rs`, `pins.rs`, `pieces.rs`, `grab.rs`, `camera.rs` (all under `src/seamwright-ui/src/view3d/tests/`); `src/seamwright-ui/src/app/tests/exit_cases/view3d.rs`, `src/seamwright-ui/src/app/tests/menu_tree.rs`, `src/seamwright-ui/src/app/tests/primitives.rs`, `src/seamwright-ui/src/app/tests/toolbar.rs`; `src/seamwright-ui/src/control/tests/cancel.rs`, `src/seamwright-ui/src/control/tests/commands.rs`, `src/seamwright-ui/src/control/tests/read.rs`

**Interfaces:**
- Consumes: from Task 1, `CommandDef::with_shortcut_panel(PanelId)`, `Shell::hover(egui::Pos2)`, `Shell::press_over(&str, &str)`, and the exit tests placing the pointer over a limited command's panel. From Task 2, `UiRegistrar::panel_toolbar_slot(&PanelId, &[(CommandId, Icon)])` and the primitive slot already registered.
- Produces (crate-internal):
  - `pub(crate) const CMD_SELECT_TOOL: &str = "view3d.select_tool"`; `CMD_TRANSFORM_TOOL` is removed.
  - `pub(crate) enum View3dTool { Select, Move, Rotate, Scale, Pin }`.
  - `State` holds `tool: View3dTool` (`Move` at start) and `before_pin: View3dTool` in place of `mode`, `tool_on` and `pin_on`.
  - `View3dShared::tool(&self) -> View3dTool`; `View3dShared::gizmo_mode(&self) -> Option<GizmoMode>` (`Some` for Move, Rotate, Scale); `View3dShared::choose(&self, tool: View3dTool)` (choosing a tool while Pin is active ends Pin); `View3dShared::toggle_pin(&self)` (on: remembers the active tool in `before_pin`; off: returns to it); `View3dShared::pin_on(&self) -> bool`. `select_mode`, `toggle_tool`, `tool_on` and `mode` are removed.
  - `Icon::UP_DOWN_LEFT_RIGHT` (glyph U+F0B2) in place of `Icon::TRANSFORM`.
  - Fixture `Shell::menu_shortcut(&self, label: &str) -> Option<String>`: the keyboard shortcut that the node labelled `label` inside the open menu reports (`menu::entry` sets it with `set_keyboard_shortcut`).

- [ ] **Step 1: Write the failing window tests in `src/seamwright-ui/src/view3d/tests/tools.rs`**

Register the file in `view3d/tests/mod.rs`. Helpers in the file: `piece_shell() -> (Shell, ObjectId)` (a 400 mm by 300 mm piece from `pattern.create_rectangle`, the 3D view shown, the piece selected by command: the set-up `view3d/tests/pieces.rs` uses); `handles_drawn(&Shell) -> bool` (the last drawn `View3dScene` from `shell.app().view3d_drawn()` has gizmo lines); `chosen(&Shell, id: &str) -> bool` (check state `(CheckKind::Choice, true)`); `pin_on(&Shell) -> bool` (check state of `view3d.pin_tool` is `(CheckKind::Toggle, true)`); `hold(&mut Shell, label: &str)` as in `view3d/tests/slots.rs`. The ring drag aims at the world Y ring of the piece's gizmo from 45 to 75 degrees, radius `80 * unit` about the centre from `centre_and_unit`, as `drag_y_ring` in `app/tests/primitives.rs` does. Name these two `drag_y_ring(&mut Shell, ObjectId)` and `rotation_of(&Shell, ObjectId) -> DVec3` (the piece's 3D rotation, read the way `view3d/tests/pieces.rs` reads it). `selected` comes from `view3d/tests/picking.rs`.

```rust
#[test]
fn a_new_document_with_a_selected_piece_shows_move_handles() {
    let (shell, _) = piece_shell();
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    assert!(handles_drawn(&shell));
}

#[test]
fn r_over_the_3d_view_chooses_rotate_and_a_ring_drag_turns_the_piece() {
    let (mut shell, piece) = piece_shell();
    shell.press_over("view3d.main", "R");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
    assert!(handles_drawn(&shell));
    assert!(shell.has("Rotate Tool") && shell.is_selected("Rotate Tool"));
    let (steps, turned_from) = (undo_len(&shell), rotation_of(&shell, piece));
    drag_y_ring(&mut shell, piece);
    assert_eq!(undo_len(&shell), steps + 1);
    assert_ne!(rotation_of(&shell, piece), turned_from);
}

#[test]
fn r_over_the_2d_view_starts_rectangle_piece_and_keeps_the_3d_tool() {
    let (mut shell, _) = piece_shell();
    shell.press_over("canvas.pattern", "R");
    let rectangle = ToolId::parse("pattern.rectangle").unwrap();
    assert_eq!(shell.app().session().active_tool(), Some(&rectangle));
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
}

#[test]
fn the_transform_slot_menu_lists_three_tools_with_their_keys() {
    let (mut shell, _) = piece_shell();
    hold(&mut shell, "Move Tool");
    for (label, key) in [("Move Tool", "W"), ("Rotate Tool", "R"), ("Scale Tool", "E")] {
        assert!(shell.has_in_menu(label), "{label}");
        assert_eq!(shell.menu_shortcut(label).as_deref(), Some(key), "{label}");
    }
    shell.click("Scale Tool");
    assert!(chosen(&shell, CMD_GIZMO_SCALE));
    assert!(shell.has("Scale Tool") && shell.is_selected("Scale Tool"));
}

#[test]
fn a_secondary_click_opens_the_transform_slot_menu() {
    let (mut shell, _) = piece_shell();
    shell.secondary_click("Move Tool");
    assert!(shell.has_in_menu("Rotate Tool") && shell.has_in_menu("Scale Tool"));
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
}

#[test]
fn q_hides_the_handles_and_a_click_still_selects() {
    let (mut shell, piece) = piece_shell();
    shell.press_over("view3d.main", "Q");
    assert!(chosen(&shell, CMD_SELECT_TOOL));
    assert!(!handles_drawn(&shell));
    // set-up: clear the selection by command
    shell.click_view3d(point_on(&shell, piece), false);
    assert_eq!(selected(&shell), vec![piece]);
}

#[test]
fn w_over_the_grid_or_the_top_bar_chooses_move() {
    let (mut shell, _) = piece_shell();
    for label in ["Pin Tool", "Projection"] {
        shell.run_command(CMD_SELECT_TOOL); // set-up
        shell.hover(shell.rect_of(label).center());
        shell.press("W");
        assert!(chosen(&shell, CMD_GIZMO_MOVE), "{label}");
    }
}

#[test]
fn a_click_on_the_lit_pin_button_returns_to_the_tool_before() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "R");
    shell.click("Pin Tool");
    assert!(pin_on(&shell) && !chosen(&shell, CMD_GIZMO_ROTATE));
    shell.click("Pin Tool");
    assert!(!pin_on(&shell) && chosen(&shell, CMD_GIZMO_ROTATE));
}

#[test]
fn escape_with_no_pin_started_returns_from_pin_to_the_tool_before() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "E");
    shell.click("Pin Tool");
    shell.press_over("view3d.main", "Escape");
    assert!(!pin_on(&shell) && chosen(&shell, CMD_GIZMO_SCALE));
}

#[test]
fn escape_with_a_transform_tool_active_leaves_it_active() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "R");
    shell.press_over("view3d.main", "Escape");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
}

#[test]
fn a_key_chosen_tool_becomes_the_slot_face() {
    let (mut shell, _) = piece_shell();
    shell.press_over("view3d.main", "E");
    assert!(shell.has("Scale Tool") && shell.is_selected("Scale Tool"));
    assert!(!shell.has("Move Tool"));
}

#[test]
fn a_rebound_tool_key_keeps_its_panel() {
    let (mut shell, _) = piece_shell();
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Keyboard");
    shell.enter_value("Filter", "Rotate Tool");
    shell.click("Add Shortcut for Rotate Tool");
    shell.press("Y");
    shell.press("Escape");
    shell.press_over("canvas.pattern", "Y");
    assert!(chosen(&shell, CMD_GIZMO_MOVE));
    shell.press_over("view3d.main", "Y");
    assert!(chosen(&shell, CMD_GIZMO_ROTATE));
}
```

`point_on(&Shell, ObjectId) -> egui::Pos2` is the screen point of the piece's centre (`view3d_point` of the centre from `centre_and_unit`). If Y is already taken by an action limited to the 3D view, use another free letter and say which.

In `src/seamwright-ui/src/view3d/tests/grab.rs` add (the existing grab tests, once they no longer run `CMD_TRANSFORM_TOOL`, are the proof that Move grabs):

```rust
/// With Select active, a press on running cloth grabs nothing and the click selects the piece.
#[test]
fn with_select_active_a_press_on_running_cloth_selects_and_grabs_nothing() {
    let mut shell = hanging_shell();
    shell.run_command(CMD_SELECT_TOOL); // set-up
    snapshot_with_steps(&mut shell);
    // set-up: clear the selection by command
    let at = shell.view3d_point(GRAB_TARGET);
    shell.press_view3d(at, false);
    assert!(!shell.app().view3d_grab_held());
    shell.release_view3d(at);
    assert_eq!(selected(&shell), vec![the_piece(&shell)]);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d::tests::tools view3d::tests::grab`
Expected: compile errors for `CMD_SELECT_TOOL` and `menu_shortcut`; then failures (no handles at start, R starts Rectangle Piece over the 3D view, no Select tool).

- [ ] **Step 3: Build the tool model and the commands in `src/seamwright-ui/src/view3d/mod.rs`**

- `View3dTool`, `State` and the `View3dShared` methods in the Interfaces block.
- `View3dMod::register` registers, in this order: Select Tool (Q), Move Tool (W), Rotate Tool (R), Scale Tool (E), each through `mode_command` with `as_tool_mode`, `CheckKind::Choice` (on when `tool()` is that tool) and `with_shortcut_panel(PanelId::parse(PANEL_VIEW3D).unwrap())`; then the Pin Tool as today (`as_tool_mode`, `CheckKind::Toggle` on `pin_on()`, its run calls `toggle_pin`); the Transform toggle command is gone.
- `View3dUiMod::register_ui` registers the grid in this order: `panel_toolbar_item` Select Tool (`Icon::ARROW_POINTER`); `panel_toolbar_slot` Move Tool (`Icon::UP_DOWN_LEFT_RIGHT`), Rotate Tool (`Icon::ROTATE`), Scale Tool (`Icon::UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER`); `panel_toolbar_item` Pin Tool (`Icon::THUMBTACK`); the primitive slot from Task 2; Simulate (`Icon::PLAY`) with its hold choices; Reset Cloth (`Icon::ARROW_ROTATE_LEFT`). The `toolbar_dropdown` call is removed.

- [ ] **Step 4: Change the view in `src/seamwright-ui/src/view3d/view.rs`**

- `idle_gizmo` returns `None` when `gizmo_mode()` is `None` or a simulation runs; otherwise it uses that mode.
- `step_grab` and the press on cloth grab only when a simulation runs and `gizmo_mode()` is `Some`; with Select active the press goes to the click branch, which selects.
- The Escape match keeps, in order: a running drag is cancelled; while keys are blocked nothing happens; grabbed cloth is let go; a started pin is dropped; with Pin active and no pin started, the Pin Tool command runs (returning to the tool before Pin). The branch that ran the Transform toggle is removed, so Escape with Select, Move, Rotate or Scale changes nothing.

- [ ] **Step 5: Rename, relabel and re-list**

- `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/builtin_tree.rs` and `src/seamwright-ui/strings/en.json` as in the Files block.
- `Shell::menu_shortcut` in `src/seamwright-ui/src/fixtures.rs`.

- [ ] **Step 6: Rewrite the existing tests that name what was removed**

Each item below names a test or line that uses the removed command (`CMD_TRANSFORM_TOOL`, "Transform Tool"), the removed dropdown ("Transform Tool choices"), the removed keys G, T, S, or the Escape rule that switched the tool off. Rewrite each to the new behaviour; do not delete a test unless the item says so.

- `view3d/tests/row.rs`: keep `the_grid_is_on_the_left_edge_of_the_view` and `a_click_on_an_add_button_adds_the_primitive`; `the_view_shows_its_own_row_of_buttons` lists `["Select Tool", "Move Tool", "Pin Tool", "Add Cube", "Simulate", "Reset Cloth"]`; delete `the_transform_button_toggles_the_tool`, `the_transform_button_shows_whether_the_tool_is_on` and `the_dropdown_chooses_a_mode_and_turns_the_tool_on` (the slot tests in `tools.rs` replace them); add `the_grid_places_the_tools_in_two_columns`: Select Tool's button is left of Move Tool's on the same row, Pin Tool is below Select Tool, Add Cube below Move Tool, Simulate below Pin Tool, Reset Cloth below Add Cube (compare `rect_of` centres; same row means centres within 1 point vertically).
- `view3d/tests/bar.rs` `the_left_grid_keeps_only_its_tools`: expected `["view3d.select_tool", "view3d.gizmo_move", "view3d.pin_tool", "scene.add_cube", "sim.simulate", "sim.reset"]`; doc comment names the two slots.
- `app/tests/toolbar.rs` `the_toolbar_names_and_runs_its_commands`: the list of labels absent from the shared row replaces "Transform Tool" with "Select Tool" and "Move Tool".
- `view3d/tests/gizmo.rs`: `marked` covers the four choice tools; `tool_is_on` is removed (use `marked`); `cone_shell` no longer runs a command (Move is active); `the_mode_commands_carry_one_radio_mark` uses `press_over("view3d.main", "W")` where it pressed G; `the_tool_toggles_and_the_mode_commands_turn_it_on` becomes `the_tool_keys_choose_one_tool` (Q, W, E, R over the 3D view each leave exactly their tool marked); `with_the_tool_off_no_gizmo_shows` becomes `with_select_active_no_gizmo_shows` (set-up runs `CMD_SELECT_TOOL`); delete `escape_without_a_drag_turns_the_tool_off` (`escape_with_a_transform_tool_active_leaves_it_active` replaces it); `escape_during_a_drag_keeps_the_tool_on`, `escape_in_a_text_field_leaves_the_tool_on` and `escape_closing_the_palette_leaves_the_tool_on` assert `marked(&shell) == [CMD_GIZMO_MOVE]`; every other use of `CMD_TRANSFORM_TOOL` or `tool_is_on` in the file goes the same way.
- `view3d/tests/pins.rs`: `the_pin_tool_and_the_transform_tool_are_exclusive` becomes `the_pin_tool_and_the_transform_tools_are_exclusive` (click Pin Tool: Pin on, Move not marked; click Move Tool: Move marked, Pin off); `delete_removes_a_selected_pin` and the file's other `CMD_TRANSFORM_TOOL` runs drop that line (Move is active); doc comments say "Move tool".
- `view3d/tests/pieces.rs`, `view3d/tests/camera.rs`, `view3d/tests/grab.rs` (`hanging_shell_with` and the others), `control/tests/cancel.rs` (`cone_shell`): drop the `CMD_TRANSFORM_TOOL` runs and imports; where a test needs Rotate or Scale, run `CMD_GIZMO_ROTATE` or `CMD_GIZMO_SCALE` as set-up; doc comments say "Move tool" where they said "Transform tool".
- `app/tests/primitives.rs`: remove the `TRANSFORM_TOOL` constant and its `click_menu` calls; `press("G")`, `press("T")`, `press("S")` become `press_over("view3d.main", "W")`, `"R"`, `"E"`.
- `app/tests/menu_tree.rs`: the four entries become `"Select Tool [command view3d.select_tool]"`, `"Move Tool [command view3d.gizmo_move]"`, `"Rotate Tool [command view3d.gizmo_rotate]"`, `"Scale Tool [command view3d.gizmo_scale]"`, in the format the file already uses.
- `app/tests/exit_cases/view3d.rs`: rows in registry order: `CMD_SELECT_TOOL` (check: only Select marked), `CMD_GIZMO_MOVE` (set-up runs `CMD_GIZMO_ROTATE`; check: only Move marked), `CMD_GIZMO_ROTATE`, `CMD_GIZMO_SCALE`, `CMD_PIN_TOOL` (grid only; check: Pin on and no choice tool marked); `only_marked` covers the four choice tools and drops the Transform clause.
- `control/tests/commands.rs` `tools_and_view_modes_are_listed_started_and_stopped`: at start `on(&mut shell)` is `["view3d.gizmo_move"]`; for `pattern.polygon` and `mode.sketch`, after start the set of tools on is that id and `view3d.gizmo_move`, after stop `["view3d.gizmo_move"]`; for `view3d.pin_tool`, after start `["view3d.pin_tool"]`, after stop `["view3d.gizmo_move"]`.
- `control/tests/read.rs` `a_view_mode_that_is_on_is_reported_as_the_tool`: keep its pin assertion (Move is off while Pin is on) and add that before the pin tool runs the reported tool is `view3d.gizmo_move`.
- 2D tests that press R, W, E or Q: R, W, E and Q now act on the 3D view when the pointer is over it, or when it has the panel focus and the pointer is over no pane. Run the `canvas` tests; a test that fails because its key reached the 3D view presses with `press_over("canvas.pattern", key)` instead.

- [ ] **Step 7: Run the interface crate's tests and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- --skip timed_`
Expected: all pass. Then `rg -n "transform_tool|TRANSFORM_TOOL|Transform Tool|Icon::TRANSFORM|Move Gizmo|Rotate Gizmo|Scale Gizmo" src` finds nothing.

- [ ] **Step 8: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Give the 3D view five tools, a tool slot and Q, W, E, R".

**Done when:** a new document with a selected piece shows Move handles; Q, W, E and R over the 3D view choose the tools and leave the 2D keys alone over the 2D view; the slot shows the active transform tool; Pin returns to the tool before it; Escape never changes the tool; no code or test names the removed command, dropdown or keys.

### Task 5: Remove the dropdown button

The design removes the small arrow button with a dropdown that the Transform tool used; after Task 4 nothing registers one. This task deletes the API and the drawing code it leaves unused, as the project's rule for unused code requires.

**Files:**
- Modify: `src/seamwright-ui/src/ui_registry.rs` (`UiRegistrar::toolbar_dropdown`, `UiRegistry::toolbar_choices`, the `dropdowns` field, error variants left with no user); Test: `src/seamwright-ui/src/ui_registry/tests.rs`
- Modify: `src/seamwright-ui/src/button_row.rs` (`dropdown`, `choices_of`, the two-cell placement in `show_grid`, the dropdown in `show`, their doc comments); Test: `src/seamwright-ui/src/button_row/tests.rs`
- Modify: `src/seamwright-ui/src/icons.rs` (`Icon::CARET_DOWN` and its entry in `Icon::ALL`, whose length drops by one)

**Interfaces:**
- Consumes: Task 4's grid, which registers no dropdown.
- Produces: nothing new. Removed: `UiRegistrar::toolbar_dropdown`, `UiRegistry::toolbar_choices`, `Icon::CARET_DOWN`. `Text::ToolbarChoices` stays: the hold and slot menus use it as their accessible name.

- [ ] **Step 1: Find every user**

Run: `rg -n "toolbar_dropdown|toolbar_choices|dropdowns|choices_of|fn dropdown|CARET_DOWN|NotAChoice|NoToolbarButton" src`
Expected: hits only in the three files above and `ui_registry/tests.rs`. For each `UiRegistryError` variant, note whether any caller other than `toolbar_dropdown` returns it; `toolbar_hold_choices` still returns `NoToolbarButton` and keeps it.

- [ ] **Step 2: Delete the dropdown and what only it used**

Delete the items named in the Files block, every `UiRegistryError` variant that Step 1 showed only `toolbar_dropdown` returned, and the `ui_registry/tests.rs` tests that exercise the dropdown (those calling `toolbar_dropdown` or `toolbar_choices`). `show_grid` places every item in one cell. Update the doc comments of `show` and `show_grid` so they no longer mention a dropdown.

- [ ] **Step 3: Run the tests and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- ui_registry button_row row bar slots sim_modes`
Expected: all pass, including `both_columns_of_the_tool_grid_are_inside_the_pane`. Then the search of Step 1, without `NoToolbarButton`, finds nothing.

- [ ] **Step 4: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Remove the toolbar dropdown, which nothing uses".

**Done when:** no code, test or doc comment names the dropdown API or `CARET_DOWN`, and the grid tests pass.

### Task 6: A 12-point handle hit band

The design widens the distance within which a press takes a transform handle from 8 to 12 points, which makes the band 24 points wide: the smallest target size WCAG 2.2 names (success criterion 2.5.8, Target Size (Minimum)). It helps the owner grab the rotate rings with the mouse.

**Files:**
- Modify: `src/seamwright-render/src/view3d/gizmo.rs` (`HIT_TOLERANCE`); Test: `src/seamwright-render/src/view3d/gizmo/tests.rs`
- Test: `src/seamwright-ui/src/view3d/tests/gizmo.rs`

**Interfaces:**
- Consumes: Task 4's tool model (Rotate chosen with `CMD_GIZMO_ROTATE` or R over the 3D view).
- Produces: `const HIT_TOLERANCE: f64 = 12.0` (points), its doc comment citing WCAG 2.2 success criterion 2.5.8.

- [ ] **Step 1: Write the failing tests**

In `src/seamwright-render/src/view3d/gizmo/tests.rs`, using the file's `world_gizmo`, `Camera::fixed()` and `VIEWPORT`:

```rust
/// A press within 12 points of the X arrow takes it; 13 points away it does not.
#[test]
fn a_press_within_twelve_points_of_a_handle_takes_it() {
    // the screen point of the middle of the X arrow, moved 11 points and then 13 points straight
    // away from the arrow's screen line, on the side with no other handle
    assert_eq!(gizmo.hit(&camera, VIEWPORT, eleven_away), Some(Handle::Arrow(Axis::X)));
    assert_eq!(gizmo.hit(&camera, VIEWPORT, thirteen_away), None);
}
```

In `src/seamwright-ui/src/view3d/tests/gizmo.rs` (a window test through the control layer):

```rust
/// A press 11 points from the Y ring starts a turn; a press 13 points away does nothing.
#[test]
fn a_press_eleven_points_from_a_ring_drags_and_thirteen_does_not() {
    let (mut shell, cone) = cone_shell();
    shell.run_command(CMD_GIZMO_ROTATE); // set-up
    for (offset, turns) in [(11.0, true), (13.0, false)] {
        // from: the screen point of the Y ring at the angle the file's ring-drag test uses,
        // moved by offset points along the screen direction from the gizmo centre to that point;
        // to: 40 points further along the ring's screen tangent
        let (steps, before) = (undo_len(&shell), triple(&shell, cone, "rotation"));
        shell.drag_view3d(from, to, false, 5);
        assert_eq!(undo_len(&shell) == steps + 1, turns, "{offset}");
        assert_eq!(triple(&shell, cone, "rotation") != before, turns, "{offset}");
    }
}
```

If the 13-point press takes another handle (the rotation changes about another axis), pick another ring angle where no other handle lies within 20 points on screen, and say which angle you used.

- [ ] **Step 2: Run them and see them fail**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render gizmo` and `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d::tests::gizmo`
Expected: the 11-point cases fail (the band is 8 points).

- [ ] **Step 3: Set `HIT_TOLERANCE` to 12.0 in `src/seamwright-render/src/view3d/gizmo.rs`**

Its doc comment: the distance in points within which a press takes a handle; 12 points makes a band 24 points wide, the minimum target size of WCAG 2.2 success criterion 2.5.8.

- [ ] **Step 4: Run the tests and see them pass**

Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-render` and `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- view3d primitives cancel`
Expected: all pass. A test that aimed a press between 8 and 12 points from a handle and expected a miss is a test of the old band: change its distance, and list it in the report.

- [ ] **Step 5: Commit**

Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Take a transform handle within 12 points".

**Done when:** both tests pass and no other test depends on the 8-point band.

### Task 7: Pictures for the owner

The owner is away and approves by looking. This task takes three pictures of the finished 3D tools from a real window. It changes no file in the repository.

**Files:**
- Pictures (not in the repository): `<run folder>/pictures/view3d-move-handles.png`, `view3d-rotate-rings.png`, `view3d-slot-menu.png`

**Interfaces:**
- Consumes: the branch with Tasks 1 to 6 landed.
- Produces: the three pictures.

- [ ] **Step 1: Start the program**

Follow the Picture procedure in Global Constraints with `"theme": "dark"`, on the branch with Tasks 1 to 6 landed.

- [ ] **Step 2: Move handles on a new document**

Run `pattern.create_rectangle` for a 400 mm by 300 mm piece (parameters as `list_commands` describes them). Make sure the 3D view is on screen: `list_controls` lists its controls; if it does not, open it with mouse clicks on its menu entry. Select the piece with `select` (its id from `read_project`). Take `picture {"panel": "view3d.main"}` and save `view3d-move-handles.png`. Look at it: the piece shows arrows, the grid shows Move Tool pressed.

- [ ] **Step 3: Rings after R**

Move the pointer over the 3D view (`mouse {"action": "move"}` at a point inside it), press `keys {"press": "R"}`, take the same picture and save `view3d-rotate-rings.png`. Look at it: rings on the piece, the slot face is Rotate Tool.

- [ ] **Step 4: The slot menu**

Secondary-click the slot (`mouse {"action": "click", "button": "secondary"}` on the control named "Rotate Tool"), take the picture and save `view3d-slot-menu.png`. If the menu is not in the panel picture, take a picture of the whole window (`picture` with no panel) and say so. Look at it: three rows with icons, names and the keys W, R, E, Rotate marked.

- [ ] **Step 5: Close the program and report**

Quit as the procedure says. Report the three paths with one plain line on what each shows. No commit.

**Done when:** the three pictures exist and show what Steps 2 to 4 describe.

### Task 8: Skills, tracking documents and work log

The project's rules make updated skills and tracking documents part of finishing a plan. This task records the new behaviour where later sessions look for it. Pass `.claude/doc-truthfulness-rules.md` to the builder and both reviewers: every sentence written must be true of the code as built, checked against the code, not against this plan.

**Files:**
- Modify: `.claude/skills/seamwright-codebase-cmd/`, `.claude/skills/seamwright-codebase-ui/`, `.claude/skills/seamwright-codebase-scene/`, `.claude/skills/seamwright-codebase-render/`, `.claude/skills/seamwright-codebase-sim/`, and `.claude/skills/seamwright-codebase-mcp/` only if Step 1 finds a stale line there (each `SKILL.md` and its `references/` files)
- Modify: `docs/HISTORY.md`, `docs/TODO.md`, `docs/OPEN_BUGS.md`, `docs/PLAN.md` (only if it lists work this plan built), `docs/design/ARCHITECTURE.md`

**Interfaces:**
- Consumes: the code of Tasks 1 to 6 as landed.
- Produces: documentation only.

- [ ] **Step 1: Find the stale lines**

Run: `rg -n "transform_tool|Transform tool|Transform Tool|toolbar_dropdown|toolbar_choices|dropdown|CARET_DOWN|Move Gizmo|Rotate Gizmo|Scale Gizmo|HIT_TOLERANCE|piece_fill|Escape|Space|lookup\(|unbind\(" .claude/skills docs/design`
Expected: a list to fix. Known: `.claude/skills/seamwright-codebase-ui/references/view3d.md` describes the Transform tool, its dropdown, Escape switching the tool off and the old grid order.

- [ ] **Step 2: Measure the skill files**

Run: `wc -c .claude/skills/*/SKILL.md`. Measured before this plan: ui 19,965, sim 19,887, scene 19,714, cmd 19,114, render 16,815 characters. Every `SKILL.md` must stay under 20,000 characters, so new detail goes into the skill's `references/` files and `SKILL.md` gets at most a routing line. If a `SKILL.md` would pass the limit, move an existing section into a reference file rather than cutting it.

- [ ] **Step 3: Update the skills**

- cmd: `CommandDef::shortcut_panel` and `with_shortcut_panel`; the keymap keyed by chord and limit; `lookup` with the key panel, `limit_of`, `clash` and the clash rule; `unbind` of one chord and one action.
- ui: the key panel (`Dock::key_panel`) and its fallback to the focused panel; a plain Space going to a focused widget; Preferences accepting Space and refusing Enter and Tab, showing the panel beside a limited chord, and the meaning of the `KeymapOverrides` lists; tool slots (`panel_toolbar_slot`, `SlotState`, the update in `run_noting_recent`, and that the fixture's `Shell::run` does not update a face); hold and slot menus opening on a secondary click; the corner triangle; the dropdown gone; the exit tests placing the pointer for a limited chord; the fixtures `hover`, `hover_panel`, `press_over`, `menu_shortcut`, `is_marked_in_menu`, `LimitedMod`; in the control-driver reference, that `ReadProject.tool` reports Move Tool when nothing else runs and that `set_tool` cannot switch the active choice tool off.
- scene: the five tools and `View3dTool`; Escape, and Pin returning to the tool before it; Select during a run; the grid layout; the 12-point hit band. Rewrite `references/view3d.md` of the ui skill where it holds these.
- render: the new palette values and the two palette tests; `HIT_TOLERANCE` of 12 points.
- sim: Simulate's Space shortcut, if the skill lists Simulate's command.
- Measure again with `wc -c` and put the numbers in the report.

- [ ] **Step 4: Update the design and tracking documents**

- `docs/design/ARCHITECTURE.md`, the Command registry bullet: add that a command can limit its shortcuts to one panel, and that such a shortcut acts for the key panel (the pane under the pointer, else the focused pane) and wins there over an unlimited shortcut on the same chord. Re-check the bullet's other claims, and the claim "every action is reachable by keyboard" in the same document, against the code.
- `docs/OPEN_BUGS.md`: `- [Interface] With Space set as the held key of a pan gesture in Preferences, the press that starts the pan also switches Simulate on or off.`
- `docs/TODO.md`, under its existing section closest to the interface (read its headings first; add a section only if none fits): `- Show why E shows no handles when only a piece is selected: Scale has no handles for a piece, whose size is set in 2D.` and `- Show why no handles appear during a simulation or on a locked object; they stay hidden with no message.`
- `docs/PLAN.md`: if an item there is built by this plan, remove it; add nothing.
- `docs/HISTORY.md`: append at the end a section headed `## <date> — 3D tools, tool slots and shortcuts`, the date from `date +%Y-%m-%d` run in the same command that writes it. One line each: the five tools and Move at start; Q, W, E, R limited to the 3D view, and the panel limit; Space and the focused-widget rule; tool slots and the two in the 3D grid; the dropdown removed; the 12-point band; the new 2D fill and adjusted colours; the three known limits and where they are logged; the design path `docs/superpowers/specs/2026-12-17-view3d-tools-slots-and-shortcuts-design.md`; the skills and documents updated. Never edit earlier text.

- [ ] **Step 5: Check and commit**

Run: `pnpm lint:doc-sync`, then `pnpm gate:commit`
Expected: both pass. Commit with the message "Record the 3D tools, slots and shortcuts in the skills and docs". Report every document changed and the measured `SKILL.md` sizes.

**Done when:** no skill or design document describes the removed command, dropdown, keys or Escape rule; every `SKILL.md` is under 20,000 characters, measured; the tracking documents hold the three known limits and the work log entry.

### Task 9: The grid under the pieces in the 2D view

The owner saw pieces in the 2D view as wireframe. The pictures of Task 3 show why: the grid lines are drawn over the piece fill, so a filled piece looks like a mesh. Today the grid lines are part of the overlay scene (`grid_lines` in `src/seamwright-render/src/canvas/scene.rs`, joined to the overlay in `CanvasView::layers` in `src/seamwright-ui/src/canvas/view.rs`), and the overlay is drawn after the document scene that holds the piece fills. This task draws the grid before the pieces.

Results:
- In the piece styles Opaque, Monochrome and RandomColour, no grid line is visible inside the filled area of a piece. The grid shows around the pieces as it does today, and through a hole in a piece.
- In the Transparent style the grid shows through the fill, dimmed by it.
- Everything else the overlay draws stays on top of the pieces as it is today: guides, snap and selection marks, hover, handles, the rubber band, previews and labels.
- Grid snapping, the grid step, the grid colours and the grid's cache key behaviour do not change. No new setting, command or public item beyond what the draw order needs.

**Files:**
- Modify: `src/seamwright-ui/src/canvas/view.rs` (`CanvasView::layers` and what draws the layers) and, only if the draw order cannot be changed there, the canvas renderer under `src/seamwright-render/src/canvas/`.
- Test: the sibling test file of whichever file holds the draw order.
- Pictures (not in the repository): `<run folder>/pictures/2d-grid-under-dark.png`, `2d-grid-under-light.png`

**Interfaces:**
- Consumes: Task 3's palette values (already on this branch).
- Produces: nothing other tasks use.

- [ ] **Step 1: Read how the two scenes are drawn** and find the smallest change that draws the grid lines before the document scene while the rest of the overlay stays after it. Reuse the existing layer and cache structure; say in the report what you found and which change you chose.
- [ ] **Step 2: Write a failing test** that proves a grid line crossing a piece is drawn before that piece's fill and that a guide or selection mark is still drawn after it. Use the strongest form the existing test fixtures allow: a rendered picture's pixel on a grid line inside the piece equals the fill colour if the crate's tests can already render off screen; otherwise the order of the drawn layers as data. Run it and see it fail.
- [ ] **Step 3: Change the draw order.** Run the test and see it pass.
- [ ] **Step 4: Run** `node scripts/limited-cargo.mjs cargo test -p seamwright-render` and `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -- canvas`. Expected: all pass.
- [ ] **Step 5: Take pictures** by the Picture procedure, as Task 3 Step 1 does (a 300 mm by 200 mm piece from `pattern.create_rectangle`, `canvas.zoom_fit`, `picture {"panel": "canvas.pattern"}`), in the dark and the light palette, saved as `2d-grid-under-dark.png` and `2d-grid-under-light.png`. Look at each: the piece is one flat colour with no grid lines inside, the grid shows around it, the outline, handles and name are on top.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit with the message "Draw the 2D grid under the pieces". Report the two picture paths.

**Done when:** the test passes, the canvas tests pass, and both pictures show a solid piece with the grid only around it.

---

## Self-review

- **Spec coverage:** every design section maps to a task in the table below. Nothing listed under "Not built, for the owner to decide" is built; the three known limits are logged, not built.
- **Step scan:** each code step names its file, signature and pinned values; each test step gives its name and assertions; each run step gives its command and the result that means it passed. The palette values in Task 3 are computed and the step says what to do if one misses.
- **Type consistency:** `Keymap::lookup(&KeyChord, Option<&PanelId>)`, `Keymap::unbind(&KeyChord, &Action) -> bool`, `PrefsChange::Unbind { chord, action }`, `panel_toolbar_slot(&PanelId, &[(CommandId, Icon)])`, `SlotState::active` and `SlotState::ran`, `View3dTool`, `CMD_SELECT_TOOL`, `Icon::UP_DOWN_LEFT_RIGHT`, `Shell::hover`, `Shell::hover_panel`, `Shell::press_over` and `Shell::menu_shortcut` are spelled the same in every task that uses them.
- **Review Focus:** five lines, each with its test in Task 1, 2 or 4.
- **Proportion:** most of the length is the by-file list of existing tests to rewrite and the Lanes tables; code blocks hold test assertions only.
- **Size:** Task 4 is the largest (about 25 files, about 250,000 characters to read). It is kept whole because the removed command and the new tool model must land together for the existing tests to pass.

## Coverage

| Design section or item | Task |
|---|---|
| Five tools, Move at start, shared by documents | T4 |
| Select: no handles, no grab, click selects | T4 (tests: Q hides handles; Select during a run) |
| Move, Rotate, Scale handles on an unlocked solid or piece, not during a run | T4 (`idle_gizmo`; test: new document shows Move handles) |
| Pin returns to the tool before it (Escape, lit button, command) | T4 (two tests) |
| During a run: Move, Rotate, Scale grab; Select selects; Pin pins | T4 (grab test; existing grab tests) |
| Tool-mode commands; choice of four, Pin a switch | T4 |
| Escape never changes the tool otherwise | T4 (test) |
| Transform toggle removed; commands renamed; Select Tool new; Tools menu order | T4 |
| 12-point hit band | T6 (render test and window test) |
| Slot face, triangle, click, hold or secondary click, rows, any route, pressed look, start state, mods register slots | T2 (primitive slot, Simulate), T4 (transform slot tests) |
| Dropdown removed | T5 (its registration removed in T4) |
| The 3D grid layout | T4 (`the_grid_places_the_tools_in_two_columns`, `the_left_grid_keeps_only_its_tools`) |
| Choosing Add Sphere adds a sphere and stays on the face | T2 (test) |
| Q, W, E, R in the 3D view; G, T, S removed | T4 |
| Space switches Simulate everywhere | T1 |
| Shortcut limited to a panel; limit belongs to the command | T1 (unit and window tests), T4 (rebind test) |
| Key panel; the pane includes grid and top bar | T1 (window tests), T4 (W over grid and top bar) |
| Limited wins in its panel; clash rule | T1 |
| Default keymap clash-free on three systems | T1 (startup test) |
| Preferences shows the panel and checks by the same rule; older keymap files load | T1 |
| Space accepted; Enter and Tab refused; focused widget gets Space; a clicked button does not take Space | T1 (tests and stop) |
| 2D fill 20 L* from the background; 3:1 colours; pictures before and after | T3 |
| The grid lies under the pieces | T9 |
| Known limits logged | T8 |
| Not built list | none (out of scope) |
| Design tests 1 to 12 | 1, 2, 3, 4, 6, 8, 9, 10, 11 in T4; 5 in T2; 7 in T1; 12 in T6 |
| Unit tests named by the design | T1 (lookup, clash, defaults, Space, older file), T3 (palettes) |
| Pictures for the owner | T7 |
| Skills, history, tracking files, design docs | T8 |
