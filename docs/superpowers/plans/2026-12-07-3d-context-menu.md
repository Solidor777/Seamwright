# Right-Click Menu in the 3D View Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the 3D view a right-click menu that does what the 2D canvas menu does (Copy, Paste, Delete, Lock or Unlock, plus Focus and the shared New, Open and Command Palette), add Copy, Paste and Delete to the 2D canvas menu, give the four primitive kinds a saved Locked setting that works like the 2D lock, and let the existing copy, paste and lock commands carry primitives.

**Architecture:** `seamwright-doc` gives the cone, cube, capsule and sphere kinds a `locked` flag in a new `scene.lock` property group, with `scene::is_locked` as the one reader; a file without the flag opens unlocked because the native reader already fills an absent member with its default. `seamwright-cmd` widens the existing pattern-mod commands in place: `pattern.copy` and `pattern.paste` carry primitives (a pasted primitive keeps its values, so it lands on its original), and `pattern.lock`, `pattern.unlock`, `pattern.lock_selection`, `pattern.lock_all` and `pattern.unlock_all` cover primitives. `seamwright-ui` makes a right-click on an unselected, unlocked object select it, so every object entry is the Edit or Piece menu's own command run through `PanelContext::command_menu_item` (the shell's invoke path); the 3D view opens its menu itself on a secondary release within the 4-point click distance, ignores locked primitives for left clicks and the gizmo, and a secondary press gives a pane the panel focus so the menu's Focus entry frames the 3D view.

**Tech Stack:** Rust, egui 0.37 (`egui::Popup`, `SetOpenCommand`) and egui_kittest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-07-3d-context-menu-design.md` (approved). The owner's own words: `temp/m3-3cm-run/user-words.md`.

Execution method: parallel

## Rulings on the open questions

The design left these open. The controller ruled each from the owner's walkthrough answers ("locked means the same in 3D as in 2D"; both menus match); the owner may overturn a ruling, which stops everything.

1. **What a right-click on an object that is not selected does to the selection.** The design says the menu acts on the clicked object, or on the whole selection when the clicked object is selected, and that every entry runs through the shell's invoke path. The invoke path runs a command on the selection; it cannot pass "this one object".
   - (a) **Recommended, and planned:** a right-click on an unlocked object that is not selected selects it alone, in 2D and 3D, then the menu opens. Every entry is the same command the Edit and Piece menus run, with the same prompts and status-line messages. A right-click on a selected object keeps the selection. Today a 2D right-click never changes the selection; under (a) it does.
   - (b) The selection never changes on a right-click. This needs a new public way for a panel to invoke a command with preset parameters (a `PanelContext` method and a shell effect), an `objects` parameter on `pattern.copy`, and a change to how `seamwright.delete` decides its prompt. Tasks 3, 4 and 5 change, and a new interface task is added.
2. **Does a right-click on empty 2D canvas open a menu?** The design says both menus match and that empty 3D space shows Paste and the shared entries; today empty 2D canvas opens no menu. **Ruled (a), as planned.** Then question 2: **ruled yes, as planned:** empty 2D canvas shows Paste in Place and the shared entries. If no, Task 4 keeps its early return and its empty-canvas test.
3. **Does Delete refuse a locked primitive?** In 2D, Delete refuses a locked piece. The design's lock rule for primitives lists only "a click does not select it and the gizmo does not move it", and a locked primitive can still be selected from the object list and deleted with the Delete key. **Ruled yes,** because the owner said a locked 3D object works as a locked piece does in 2D, and 2D Delete refuses a locked piece. So Task 2 also writes `src/seamwright-cmd/src/builtin/scene/mod.rs` and `src/seamwright-cmd/src/builtin/scene/tests.rs`: the scene delete rule refuses the whole run before removing anything when any target's `locked` is true, with a new message `scene.locked` ("This object is locked."), its `en.json` line, and one test.

## Spec gaps noted for the owner (the plan does not change the design for them)

- Goal 6 says a pasted primitive lands "at the same place as its original, as pasted pieces do in 2D". In 2D, Paste in Place (`pattern.paste`) moves the copy 10 mm right and 10 mm down, and Paste (`pattern.paste_here`, Mod+V) puts it where the user clicks. The owner's walkthrough answer was "lands on top of the original". The plan puts a pasted primitive exactly on its original and leaves pieces as they are.
- The Constraints say "Lock and copy for primitives are document edits: each is one undo step". Copy records no undo step today and Goal 6 reuses it, so the plan keeps Copy with no undo step; Paste and Lock are one undo step each.
- Goal 7 says every entry runs through the invoke path. The Unlock entries (2D Unlock, Unlock Piece, Unlock Contour, and the new 3D Unlock) run the internal `pattern.unlock` with the object that holds the lock, as the 2D menu does today, because no prompt can fill an object list.

## Model/Effort directives

Plan written by the sdd plan writer. Execution method: parallel (parallel-subagent-development). Builders: seamwright-coder (escalation seamwright-coder-opus). Reviews: seamwright-spec-reviewer and seamwright-code-reviewer as a pair, per review group (escalations seamwright-spec-reviewer-opus and seamwright-code-reviewer-opus). Final whole-branch review: sdd-final-reviewer. Never pass model or effort on a dispatch: each agent's frontmatter fixes them.
Loop owner: the main session runs the dispatch loop.

## Buddy-check directives

- No task changes concurrency, security-sensitive input handling, or the shape of the file format. Task 1 adds one member with a default to four kinds; the native reader already fills an absent member with its default (`checked_values` in `src/seamwright-doc/src/native/sections.rs`), and Task 1's test opens a file without it. No two-reviewer check is suggested.

## What is reused and what is new

Searched before choosing: the session clipboard (`Session::clipboard`, `set_clipboard`, `clipboard_serial`), `Fragment::extract` and `Transaction::insert_fragment`, the system clipboard mirror, `pattern.copy`, `paste`, `mirror_paste` and `paste_here` (`builtin/pattern/clipboard.rs`, `tools.rs`), the lock family and `ensure_unlocked` (`builtin/pattern/select.rs`, `lock.rs`, `ops.rs`), `PatternGeometry::is_locked`, the canvas `unlock_target` and `objects_params` (`canvas/select.rs`), the shared Delete with per-kind `DeleteRule`s (`builtin/delete.rs` and the scene rule in `builtin/scene/mod.rs`), the selection commands, and the shared context menu (`show_context_menu_with` in `document_area.rs`).

- **Reused unchanged:** the session and system clipboard, fragments, `seamwright.delete` and the scene delete rule (it already removes primitives), `ensure_unlocked` (it already reads an object's own `locked` flag for any kind), `set_locked`, `unlock_target`, `plain_entry`, `PanelContext::command_menu_item`, `after_click` and `pick` in the 3D view, `view.focus`, and the native reader's default fill for an absent member.
- **Widened in place:** `run_copy` and `run_paste` in `clipboard.rs`; the object lists of `pattern.lock` and `pattern.unlock` and the categories of `pattern.lock_all` and `pattern.unlock_all` in `select.rs` and `lock.rs`; the 2D `CanvasView::context_menu`; `show_context_menu_with`, which gains a sibling that takes the open decision from its caller.
- **Why the commands stay in the pattern mod.** The design chose one Copy, one Paste and one Lock family for every kind. Moving them to the document mod would rename their ids (`pattern.copy` to a `seamwright.*` id), which changes every keyboard shortcut a user stored by id and every exit row; a per-kind registry like `DeleteRule` would add public API for a case that needs no per-kind logic (a pasted primitive is not moved, and a primitive has no owner). The pattern mod reads `seamwright_doc::scene::SceneKinds` from `seamwright-doc`, a crate `seamwright-cmd` already depends on, so `pnpm lint:crate-deps` is unaffected.
- **New:** the `locked` flag, the `scene.lock` group and `scene::is_locked` in `seamwright-doc`; the `primitives` lock category; the 3D view's own menu opening rule, its lock-aware picking and gizmo targets; the menu-entry helpers in `document_area.rs`; one test fixture (`Shell::menu_labels`). No new command, so no new exit-test row (see Task 6).

## Choices this plan makes

The design leaves these to the builder or is silent; each is a one-line decision.

- **Menu entries and order.** Unlocked object: Copy, Paste in Place, Delete, Lock Selected, then in 3D only Focus, then New, Open…, Command Palette…. Locked object: Paste in Place, then Unlock (2D: Unlock, Unlock Piece or Unlock Contour, as today), then the shared entries. Empty space (2D and 3D): Paste in Place, then the shared entries. The labels are the commands' own labels (`pattern.paste` is "Paste in Place", `pattern.lock_selection` is "Lock Selected").
- **A locked object's menu has no Copy, Delete or Focus.** The right-click cannot select a locked object, so those entries would act on some other selection.
- **The Paste entry is `pattern.paste` (Paste in Place)**, run through invoke, so it reads the system clipboard first like the Edit menu's entry. Its default placement keeps the 10 mm offset for pieces.
- **Lock is `pattern.lock_selection`** (Mod+L), which locks the selection and clears it, as from the Piece menu.
- **Lock All and Unlock All gain a category `primitives` ("Primitives")** at the end of their lists; Unlock All's `all` covers primitives because it walks every object.
- **Pasting several copies of a primitive** (`count` above 1, from the palette's prompt) puts every copy on the original; the spacing applies to pieces only.
- **Mirror Paste refuses a clipboard that holds a primitive** with the existing wrong-kind error (expected "piece"), so a copied cube is never pasted unmirrored under the Mirror Paste name. The design keeps Mirror Paste off primitives.
- **Copy takes every selected piece and primitive** in selection order; only when there is neither does it fall back to the internal contours, as today.
- **The gizmo ignores a locked primitive in the selection** (one selected through the object list); `scene.transform` itself gains no lock check, since the design names the gizmo.
- **Focus from the 3D menu.** The shell already ignores the pointer when it lies over a popup, so `view.focus` frames the pane with the panel focus; a secondary press now gives a pane the panel focus, as a primary press does.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The owner asked for the 3D right-click menu, Copy, Paste and Delete on the 2D menu, a Locked setting for primitives that works like the 2D lock, and a paste that lands on the original. No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Before starting, load the skill `seamwright-codebase-core`, then the skill of every folder the task writes: `seamwright-codebase-doc` (`src/seamwright-doc/`), `seamwright-codebase-scene` (primitives, `src/seamwright-doc/src/scene/`, `src/seamwright-ui/src/view3d/`), `seamwright-codebase-cmd` (`src/seamwright-cmd/`), `seamwright-codebase-pattern` (`src/seamwright-cmd/src/builtin/pattern/`, `src/seamwright-ui/src/canvas/`), `seamwright-codebase-ui` (`src/seamwright-ui/`). Before using an egui API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` before each commit (the git hook runs it too; run it yourself first). `pnpm gate:push` in the last task. Never `--no-verify`.
- No lint suppression (`#[allow]`, `#[expect]`); dead code is never approved. If a gate can only pass with a suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs`, stop and report: that stops everything.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block (`pnpm docs:check-rust-examples`).
- Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside `mod.rs`), never inline. No public item named like a test helper outside `#[cfg(test)]`.
- Code files stay under 5,000 lines. A file that would pass it stops the lane.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, spec, part, milestone or date references; no history narration; no names of proprietary software. State the unit of every physical value (millimetres, radians, points).
- Only `seamwright-ui` and `seamwright` may depend on egui (`pnpm lint:crate-deps`).
- User-visible text is keyed: engine text has its English in its definition and a line in `src/seamwright-ui/strings/en.json` under its derived key (`param.kind.<kind>.<param>`, `property.<group id>`, `choice.command.<command>.<param>.<option>`, `message.<key>`). `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key and names it.
- A project file written before this change opens with every primitive unlocked and its history intact. A change that breaks that stops everything.
- Public interface changes are limited to the ones this plan names in Interfaces blocks. A task that needs another public item stops its lane and reports.
- No permanent deletion anywhere: `trash`, never `rm`.
- Cross-platform: Windows, macOS and Linux; no path separators or OS-specific folders in code.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- Each task runs in its own git worktree with its own cargo build folder and merges with `--no-ff`.
- Commit each task's work as one commit with the message the task gives, ending with the line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

Five inputs the design implies but its own list does not exercise, most likely first. Each has a test in the task that owns the code.

1. A right press that moves 3 points before its release opens the 3D menu; one that moves 5 points orbits and opens no menu (the click distance is 4 points). Test: Task 5, `a_right_drag_of_three_points_opens_the_menu_and_five_points_orbits_without_it`.
2. One object is selected and the user right-clicks another: Delete removes only the right-clicked one. Test: Task 5, `delete_from_the_menu_removes_only_the_right_clicked_primitive`; Task 4, `a_right_click_on_an_unselected_piece_selects_it_alone`.
3. Focus chosen from the 3D menu after another pane last had the panel focus frames the 3D view. Test: Task 5, `focus_from_the_menu_frames_the_3d_view_after_another_pane_had_the_focus`.
4. A piece and a cube copied together and pasted: the piece moves 10 mm right and 10 mm down, the cube lands on its original, in one undo step. Test: Task 3, `a_piece_and_a_cube_paste_together_in_one_undo_step`; through the window in Task 6.
5. A project saved before primitives had a Locked setting opens with each primitive unlocked, and a locked primitive stays locked through save and reopen. Test: Task 1, `a_primitive_saved_without_its_locked_flag_opens_unlocked` and `a_locked_primitive_keeps_its_flag_through_the_native_format`; through the window in Task 6.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-doc/src/scene/mod.rs` | the `locked` flag and `scene.lock` group on the four primitive kinds, `GROUP_LOCK`, `is_locked` | 1 |
| `src/seamwright-doc/src/scene/tests.rs`, `src/seamwright-doc/src/native/tests/versions.rs` | the flag's schema, default, file round trip, older files, fragment text form | 1 |
| `src/seamwright-ui/strings/en.json` | English for the new parameter, group and choice option | 1, 2 |
| `src/seamwright-cmd/src/builtin/pattern/select.rs`, `lock.rs` and their `tests.rs` | the lock family covers primitives; the `primitives` category | 2 |
| `src/seamwright-cmd/src/builtin/pattern/clipboard.rs` and `clipboard/tests.rs` | copy and paste carry primitives | 3 |
| `src/seamwright-ui/src/document_area.rs` | the shared menu entries and the menu opened by its caller | 4, 5 |
| `src/seamwright-ui/src/canvas/select.rs`, `canvas/view.rs`, `canvas/tests/selection.rs` | the 2D right-click selection and menu | 4 |
| `src/seamwright-ui/src/fixtures.rs` | `Shell::menu_labels` | 4 |
| `src/seamwright-ui/src/view3d/view.rs`, `view3d/tests/menu.rs` (new), `view3d/tests/mod.rs`, `view3d/tests/picking.rs`, `view3d/tests/gizmo.rs` | the 3D menu, lock-aware picking and gizmo | 5 |
| `src/seamwright-ui/src/dock.rs` | a secondary press gives the panel focus | 5 |
| `src/seamwright-ui/src/app/tests/context_menus.rs` (new), `app/tests/mod.rs` | the interface test of both menus through the window | 6 |
| `.claude/skills/seamwright-codebase-*/`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/POST_WORK_FINDINGS.md`, `docs/PLAN.md` | skills and tracking documents | 7 |

## Lanes

Each lane runs in its own git worktree, builds with its own cargo target folder, and merges with `--no-ff`. The project instruction file has no Shared resources section and no task needs an editor, device or test database, so no task holds a one-at-a-time resource.

Phases: Phase 1 is Tasks 1 and 4 (they share no file). Phase 2 is Tasks 2 and 3 (they share no file). Phase 3 is Task 5, Phase 4 is Task 6, Phase 5 is Task 7. A group marked "phase end" is reviewed at the end of the phase in which its last task lands: G1 (T1, T2, T3) at the end of Phase 2, G2 (T4, T5) at the end of Phase 3.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Locked setting on primitives | `src/seamwright-doc/src/scene/mod.rs`, `src/seamwright-doc/src/scene/tests.rs`, `src/seamwright-doc/src/native/tests/versions.rs`, `src/seamwright-ui/strings/en.json`, and only if `cargo test --all` shows they list a primitive's property groups: `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/unit_overrides/tests.rs`, `src/seamwright-ui/src/dock/tests.rs` | none | none | G1 | phase end | no |
| T4 The 2D canvas menu | `src/seamwright-ui/src/document_area.rs`, `src/seamwright-ui/src/canvas/select.rs`, `src/seamwright-ui/src/canvas/view.rs`, `src/seamwright-ui/src/canvas/tests/selection.rs`, `src/seamwright-ui/src/fixtures.rs` | none | none | G2 | phase end | no |
| T2 Lock commands cover primitives | `src/seamwright-cmd/src/builtin/pattern/select.rs`, `src/seamwright-cmd/src/builtin/pattern/select/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/lock.rs`, `src/seamwright-cmd/src/builtin/pattern/lock/tests.rs`, `src/seamwright-ui/strings/en.json` | none | T1 | G1 | phase end | no |
| T3 Copy and paste carry primitives | `src/seamwright-cmd/src/builtin/pattern/clipboard.rs`, `src/seamwright-cmd/src/builtin/pattern/clipboard/tests.rs` | none | T1 | G1 | phase end | no |
| T5 The 3D view menu | `src/seamwright-ui/src/view3d/view.rs`, `src/seamwright-ui/src/view3d/tests/menu.rs`, `src/seamwright-ui/src/view3d/tests/mod.rs`, `src/seamwright-ui/src/view3d/tests/picking.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs`, `src/seamwright-ui/src/document_area.rs`, `src/seamwright-ui/src/dock.rs` | none | T1, T2, T3, T4 | G2 | phase end | no |
| T6 Interface test through the window | `src/seamwright-ui/src/app/tests/context_menus.rs`, `src/seamwright-ui/src/app/tests/mod.rs` | none | T5 | G3 | on landing | no |
| T7 Skills and tracking | `.claude/skills/seamwright-codebase-scene/`, `.claude/skills/seamwright-codebase-pattern/`, `.claude/skills/seamwright-codebase-cmd/`, `.claude/skills/seamwright-codebase-doc/`, `.claude/skills/seamwright-codebase-ui/`, `docs/HISTORY.md`, `docs/TODO.md`, `docs/POST_WORK_FINDINGS.md`, `docs/PLAN.md`, `docs/OPEN_BUGS.md` | none | T6 | G4 | on landing | no |

**Why the waits.** T2 and T3 lock and paste primitives, which needs T1's flag, and T2 edits the `en.json` T1 edits. T5's menu runs T2's lock and T3's paste on primitives, reads T1's `is_locked`, and uses the `document_area.rs` helpers and the `menu_labels` fixture T4 adds. T6 drives everything through the window. T7 records the result.

**Review groups.** G1 (T1, T2, T3): the engine side, the Locked setting and the commands that carry primitives. G2 (T4, T5): both menus, which share the entry helpers. G3 (T6): the interface test. G4 (T7): skills and tracking documents; its spec reviewer confirms each skill diff captures the change.

| Stop | Where | Kind |
|---|---|---|
| The owner answers an open question other than the recommended answer, or adds the Delete refusal of question 3 | before launch (Tasks 2 to 5 change) | stops everything |
| A gate passes only with a lint suppression, an allowlist entry, a new dependency or an edit to `scripts/check-identity.mjs` | any task | stops everything |
| A project file written before this change stops opening, loses its history, or opens with a primitive locked | T1 | stops everything |
| A code file would pass 5,000 lines | any task | stops this lane |
| A task needs a public item no Interfaces block names | any task | stops this lane |
| A `SKILL.md` would pass 20,000 characters after the edit and its new text cannot move into a reference file | T7 | stops this lane |

## Tasks

### Task 1: The Locked setting on the four primitive kinds

The owner asked for 3D objects to gain a Locked setting saved in the project file, with older files opening with every object unlocked. This task delivers that setting on the cone, cube, capsule and sphere kinds in the document crate, the one function that reads it, and its English text. Nothing acts on it yet.

**Files:**
- Modify: `src/seamwright-doc/src/scene/mod.rs` (the flag in the private `schema` function, the constant, `is_locked`, the `default_values` doctest count)
- Test: `src/seamwright-doc/src/scene/tests.rs`, `src/seamwright-doc/src/native/tests/versions.rs`
- Modify: `src/seamwright-ui/strings/en.json` (five lines beside the other `scene` lines)
- Modify only if `cargo test --all` fails there because the test lists a primitive's property groups: `src/seamwright-ui/src/properties/tests.rs`, `src/seamwright-ui/src/unit_overrides/tests.rs`, `src/seamwright-ui/src/dock/tests.rs`. Name each one you change in the report.

**Interfaces:**
- Consumes: `SceneKinds` (`all() -> [&KindId; 4]`, `contains(&KindId) -> bool`), `Object::kind`, `Object::value`, all existing.
- Produces (public, `seamwright_doc::scene::…`):

```rust
/// The id of the property group that holds a primitive's locked flag.
pub const GROUP_LOCK: &str = "scene.lock";
/// Whether `object` is a cone, cube, capsule or sphere whose `locked` value is Value::Bool(true).
/// False for every other kind, named views included, and for a primitive without the value.
pub fn is_locked(object: &Object) -> bool;
```

Rules the code must keep:
- Each of the four primitive kinds gains the parameter `locked`: label "Locked", `ParamType::Bool`, default `Value::Bool(false)` (the same definition as `locked_def` in `src/seamwright-doc/src/pattern/kinds.rs`). It is the only parameter of a third group, `GROUP_LOCK` labelled "Lock", after `GROUP_TRANSFORM` and `GROUP_SHAPE`. The named-view kind does not change.
- No section version step and no migration: the native reader gives an absent member its default.
- `default_values` and `solid_of` need no code change; `default_values` now returns the flag as well, so its doctest count for the cone becomes 6.
- `en.json` gains `"param.kind.scene.cone.locked": "Locked"` and the same for `cube`, `capsule` and `sphere`, and `"property.scene.lock": "Lock"`.

- [ ] **Step 1: Write the failing tests.** In `src/seamwright-doc/src/scene/tests.rs` (update `every_kind_has_a_transform_and_a_shape_group` so its primitive loop expects `[GROUP_TRANSFORM, GROUP_SHAPE, GROUP_LOCK]`; the view kind keeps its own groups):

```rust
#[test]
fn every_primitive_has_an_unlocked_flag_in_the_lock_group() {
    // for each kind in SceneKinds::new().all(): the schema's last group has id GROUP_LOCK,
    // label "Lock", params ["locked"]; the def of "locked" has label "Locked", ty ParamType::Bool,
    // default Some(Value::Bool(false)).
}
#[test]
fn is_locked_reads_the_flag_of_a_primitive_only() {
    // a cube inserted with default_values -> false; the same with locked Bool(true) -> true;
    // a scene.view object -> false; a geo note object (crate fixtures) -> false.
}
#[test]
fn a_locked_primitive_keeps_its_flag_through_the_native_format() {
    // a sphere with locked true and a cone with the default, written with native::write and read
    // with native::read over scene_catalog(): is_locked is true for the sphere, false for the cone.
}
#[test]
fn a_fragment_of_a_locked_cube_keeps_its_values_through_its_text_form() {
    // Fragment::extract of a cube with position (120, 100, -40) mm, rotation (0, 0.5, 0) rad and
    // locked true; Fragment::from_json of its to_json text over the scene catalog gives one object
    // of kind scene.cube whose values equal the original's.
}
```

In `src/seamwright-doc/src/native/tests/versions.rs` (build a catalog with the section `scene` at version 1 and every schema of `scene::kind_schemas()`, as `scene_catalog` in `scene/tests.rs` does):

```rust
#[test]
fn a_primitive_saved_without_its_locked_flag_opens_unlocked() {
    // write a document holding one cube (default_values), then with section_patched on the entry
    // "sections/scene.json" remove the "locked" member from every stored object's values; assert
    // the patched entry no longer contains "locked"; native::read succeeds with no warning, the
    // cube's value of "locked" is Value::Bool(false), is_locked is false, and the history still
    // undoes to an empty document.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc scene::` and `cargo test -p seamwright-doc native::tests::versions` and confirm the new tests fail (no `GROUP_LOCK`, no `is_locked`).
- [ ] **Step 3: Implement** the flag, `GROUP_LOCK` and `is_locked` in `src/seamwright-doc/src/scene/mod.rs` as the Interfaces block and rules say, with a `# Examples` block on `is_locked`; add the five `en.json` lines.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc` (all pass, doctests included), then `cargo test --all`. If an interface test fails because it lists a primitive's property groups, add the Lock group to its expectation in that file only. Then `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items` (no warnings) and `cargo fmt --all -- --check` (no output).
- [ ] **Step 5: Commit.** Run `pnpm gate:commit` (exit 0), then commit with the message:

```
Give the four primitive kinds a saved Locked setting

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: every primitive kind has the flag in its own Lock group, `is_locked` exists, a file without the flag opens unlocked, and `cargo test --all` passes.

### Task 2: The lock commands cover primitives

The owner asked for Lock, Unlock, Lock All and Unlock All to cover 3D objects, keeping one command per action. This task widens the existing pattern-mod lock commands in `src/seamwright-cmd/src/builtin/pattern/select.rs` and `lock.rs` to the four primitive kinds, keeping their ids, so a stored shortcut still works. The commands stay in the pattern mod because renaming them would break every shortcut a user stored by id.

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/pattern/select.rs` (the object list of `pattern.lock`, the `primitives` category, the module and function docs that say "pattern objects")
- Modify: `src/seamwright-cmd/src/builtin/pattern/lock.rs` (the object list of `pattern.unlock`, its docs)
- Test: `src/seamwright-cmd/src/builtin/pattern/select/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/lock/tests.rs`
- Modify: `src/seamwright-ui/strings/en.json` (three lines)
- Modify: `src/seamwright-cmd/src/builtin/scene/mod.rs` (the delete rule refuses a locked primitive; the `scene.locked` message)
- Test: `src/seamwright-cmd/src/builtin/scene/tests.rs`

**Interfaces:**
- Consumes: Task 1's `locked` parameter on the four primitive kinds and `seamwright_doc::scene::{SceneKinds, is_locked}`; the existing `ensure_unlocked`, `set_locked`, `category_objects`.
- Produces: no new public item. Behaviour later tasks rely on:
  - `pattern.lock` and `pattern.unlock` accept `objects` holding any of the five pattern kinds and the four primitive kinds (the `RefList` kinds list gains `SceneKinds::new().all()`).
  - `pattern.lock_selection` locks selected primitives (it already sets the flag through `set_locked`; `ensure_unlocked` refuses an already locked primitive with `PatternError::Locked`).
  - `pattern.lock_all` category choices: `pieces`, `internals`, `guides`, `primitives`. `pattern.unlock_all`: `all` (default), `pieces`, `internals`, `guides`, `points`, `primitives`. `primitives` is every object of the four primitive kinds in id order (private constant `PRIMITIVES: &str = "primitives"`).
- `en.json` gains `"choice.command.pattern.lock_all.category.primitives": "Primitives"`, `"choice.command.pattern.unlock_all.category.primitives": "Primitives"` and the `scene.locked` message text "This object is locked." under the key the scene mod's other messages use.
- `seamwright.delete` with a locked primitive among its targets refuses the whole run before removing anything, with the message `scene.locked`.

- [ ] **Step 1: Write the failing tests.** Use the fixtures in `src/seamwright-cmd/src/builtin/pattern/fixtures.rs` (`pattern_session` runs the whole built-in registry, so `run(&mut session, "scene.add_cube", &[])` adds a selected cube; `undo_len`, `selected`, `set_selected_unchecked`, `document`, `undo`, `piece_200x100`). In `select/tests.rs`:

```rust
#[test]
fn lock_selected_locks_a_selected_cube_and_clears_the_selection() {
    // add a cube; run pattern.lock_selection: is_locked(cube) is true, selected() is empty,
    // undo_len grows by 1; undo: is_locked(cube) is false.
}
#[test]
fn lock_selected_refuses_a_locked_cube() {
    // cube locked through pattern.lock; set_selected_unchecked [cube]; pattern.lock_selection is
    // Err with the message of PatternError::Locked(cube); undo_len unchanged.
}
#[test]
fn lock_all_primitives_locks_every_primitive_and_no_piece() {
    // piece_200x100, a cube and a capsule; pattern.lock_all with category Choice("primitives"):
    // cube and capsule locked, the piece not (PatternGeometry::is_locked false), one undo step.
}
#[test]
fn lock_all_pieces_leaves_primitives_unlocked() {
    // same scene; category "pieces": the piece locked, cube and capsule not.
}
#[test]
fn unlock_all_primitives_and_all_unlock_primitives() {
    // lock the piece, the cube and the capsule; unlock_all "primitives": cube and capsule unlocked,
    // piece still locked; lock both primitives again; unlock_all "all": all three unlocked.
}
```

In `scene/tests.rs`:

```rust
#[test]
fn delete_refuses_a_locked_primitive_and_removes_nothing() {
    // add a cube and a sphere; lock the cube; select both; seamwright.delete is Err with the
    // scene.locked message; both objects still exist; undo_len unchanged.
}
```

In `lock/tests.rs`:

```rust
#[test]
fn lock_and_unlock_take_a_primitive() {
    // add a sphere; pattern.lock with objects RefList([sphere]): is_locked true, one undo step;
    // pattern.unlock with the same list: is_locked false, one more undo step.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd builtin::pattern::select` and `cargo test -p seamwright-cmd builtin::pattern::lock`; the new tests fail (the object list refuses a primitive kind; the category `primitives` is unknown).
- [ ] **Step 3: Implement** the widened kinds lists and the `primitives` category in `select.rs` and `lock.rs`, and the two `en.json` lines. Update every doc comment there that says the commands act on pattern objects only.
- [ ] **Step 4: Run** `cargo test --all` (all pass; the exit rows of `pattern.lock_all` and `pattern.unlock_all` in `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs` keep passing unchanged), both clippy commands of Task 1 Step 4 (no warnings), `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Let the lock commands lock and unlock primitives

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: Lock Selected, the internal Lock and Unlock, Lock All and Unlock All act on primitives, with a Primitives category; Delete refuses a locked primitive; and every test passes.

### Task 3: Copy and paste carry primitives

The owner asked for Copy and Paste to carry 3D objects through the existing commands, with a pasted 3D object landing on top of its original. This task widens `pattern.copy` and `pattern.paste` in `src/seamwright-cmd/src/builtin/pattern/clipboard.rs`; `pattern.paste_here` (Mod+V) finishes `pattern.paste`, so it follows. Pieces keep today's placement rules.

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/pattern/clipboard.rs` (`run_copy`, `run_paste`, the module doc)
- Test: `src/seamwright-cmd/src/builtin/pattern/clipboard/tests.rs`

**Interfaces:**
- Consumes: Task 1's flag (a pasted primitive keeps it, as a pasted piece keeps its own); `seamwright_doc::scene::SceneKinds`; the existing `Fragment::extract`, `Transaction::insert_fragment`, `objects_bounds`, `replica_offsets`, `transform_points`, `check_pieces`.
- Produces: no new public item. Rules:
  - **Copy:** the roots are every selected object that is a piece or a primitive, in selection order. Only when there is none does copy take the internal contours as today. No undo step; `NothingSelected` when nothing qualifies.
  - **Paste:** roots that are all contours paste into the target piece as today. Otherwise every root must be a piece or a primitive, else `PatternError::WrongKind { object, expected: "piece" }` for the first other root. The bounds, extent, base offset and replica offsets come from the piece roots of the first insertion only; each piece copy moves as today; every primitive copy keeps its inserted values, so it lands on its original, whatever `placement`, `count`, `interval` and `angle` say. A clipboard of primitives only moves nothing. Everything inserted is selected; one undo step.
  - **Mirror Paste:** a clipboard whose roots hold a primitive is refused with `WrongKind { object: <first primitive root>, expected: "piece" }` before anything is inserted.

- [ ] **Step 1: Write the failing tests** in `clipboard/tests.rs` (fixtures: `pattern_session`, `run`, `piece_200x100`, `set_selected`, `set_selected_unchecked`, `selected`, `undo_len`, `document`, `snapshot`, `undo`, `bounds`; add a cube with `scene.add_cube`, then place it with `scene.transform` at position (300, 100, -50) mm and rotation (0, 0.4, 0) rad):

```rust
#[test]
fn a_pasted_cube_lands_on_its_original_and_is_selected() {
    // cube selected; pattern.copy; pattern.paste with defaults: two cubes; the new one's values
    // (position, rotation, scale, width, height, depth, locked) equal the original's;
    // selected() == [new cube]; undo_len grew by 1 for the paste.
}
#[test]
fn a_piece_and_a_cube_paste_together_in_one_undo_step() {
    // piece_200x100 and the cube selected together; copy; paste with defaults: one new piece whose
    // bounds are the original's moved by (10, -10) mm, one new cube with the original's values;
    // undo_len grew by 1; selected() holds both new objects; undo restores snapshot().
}
#[test]
fn every_copy_of_a_primitive_lands_on_its_original() {
    // cube selected; copy; paste with count 3, interval 50, angle 0: three new cubes, each at the
    // original's position (300, 100, -50) mm.
}
#[test]
fn copy_takes_primitives_before_internal_contours() {
    // a piece with an internal rectangle; select the internal contour and the cube; copy: the
    // clipboard fragment's roots are [cube].
}
#[test]
fn a_locked_cube_pastes_locked() {
    // cube locked through pattern.lock, selected with set_selected_unchecked; copy; paste:
    // the new cube's "locked" value is Bool(true).
}
#[test]
fn mirror_paste_of_a_cube_is_refused() {
    // cube selected; copy; pattern.mirror_paste: Err carrying PatternError::WrongKind's message;
    // the document equals snapshot() from before the run and undo_len is unchanged.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd builtin::pattern::clipboard`; the new tests fail (copy of a lone cube gives `NothingSelected`, paste refuses a cube root).
- [ ] **Step 3: Implement** the rules in `run_copy` and `run_paste`. Update the module doc so it names primitives and states that a pasted primitive keeps its place.
- [ ] **Step 4: Run** `cargo test --all` (all pass, the existing clipboard tests and the exit rows of `pattern.copy`, `pattern.paste` and `pattern.mirror_paste` included), both clippy commands, `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Let copy and paste carry primitives, pasting each on its original

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a copied cube pastes onto itself, a mixed copy pastes pieces offset and primitives in place in one undo step, Mirror Paste refuses primitives, and every test passes.

### Task 4: The 2D canvas menu gains Copy, Paste and Delete

The owner asked for Copy, Paste and Delete on the 2D canvas's right-click menu, so it matches the new 3D menu, keeping the 2D-only unlock entries. This task changes the menu of `CanvasView` (`src/seamwright-ui/src/canvas/view.rs`), makes a right-click on an unlocked object that is not selected select it alone (so every entry runs on the selection through the shell's invoke path, with the same prompts as the Edit menu), opens Paste and the shared entries on empty canvas, and adds the shared entry helpers the 3D view reuses.

**Files:**
- Modify: `src/seamwright-ui/src/document_area.rs` (two helpers and a constant)
- Modify: `src/seamwright-ui/src/canvas/select.rs` (the secondary press; the doc of `SelectState::update`)
- Modify: `src/seamwright-ui/src/canvas/view.rs` (`CanvasView::context_menu`)
- Modify: `src/seamwright-ui/src/fixtures.rs` (one fixture)
- Test: `src/seamwright-ui/src/canvas/tests/selection.rs`

**Interfaces:**
- Consumes: `PanelContext::command_menu_item`, `PanelContext::run_command`, `plain_entry`, `unlock_target`, `objects_params`, `show_context_menu_with`, `pick_any`, `PatternGeometry::is_locked`, the command id constants `seamwright_cmd::builtin::pattern::{CMD_COPY, CMD_PASTE, CMD_LOCK_SELECTION, CMD_UNLOCK}` and `seamwright_cmd::builtin::CMD_DELETE`; all existing.
- Produces (crate-private, `seamwright-ui`):

```rust
// src/seamwright-ui/src/document_area.rs
/// The commands of a right-clicked unlocked object's menu, top to bottom.
pub(crate) const SELECTION_COMMANDS: [&str; 4] = [CMD_COPY, CMD_PASTE, CMD_DELETE, CMD_LOCK_SELECTION];
/// Draws one entry per command of SELECTION_COMMANDS through PanelContext::command_menu_item.
pub(crate) fn selection_entries(ui: &mut egui::Ui, cx: &mut PanelContext<'_>);
/// Draws the entry of pattern.paste through PanelContext::command_menu_item.
pub(crate) fn paste_entry(ui: &mut egui::Ui, cx: &mut PanelContext<'_>);

// src/seamwright-ui/src/fixtures.rs (cfg(test))
impl Shell {
    /// The labels of the interactive nodes inside open menus, top to bottom by the top edge of
    /// each node's bounds.
    pub(crate) fn menu_labels(&self) -> Vec<String>;
}
```

Rules:
- **Selection on a right-click** (`SelectState::update`, the `PointerButton::Secondary` arm): the press records `context` as today; when it found an object, that object is not locked (`PatternGeometry::is_locked(target_id(target))` is false) and the selection does not hold it, the press also asks for the selection `vec![target_id(target)]` through the function's returned selection. A locked object, a selected object or empty canvas leaves the selection as it is.
- **Menu content** (`CanvasView::context_menu`, through `show_context_menu_with`, which appends New, Open…, Command Palette…):
  - unlocked object: `selection_entries` (Copy, Paste in Place, Delete, Lock Selected);
  - locked object (`unlock_target` gives a holder): `paste_entry`, then today's one Unlock, Unlock Piece or Unlock Contour entry, which runs `pattern.unlock` with the holder through `run_command` as today;
  - empty canvas: `paste_entry` only. The early return on empty canvas goes.
- The entry that ran the internal `pattern.lock` on the target goes; Lock is `pattern.lock_selection` through `selection_entries`.

- [ ] **Step 1: Write the failing tests** in `canvas/tests/selection.rs` (existing helpers: `two_pieces` gives pieces `a` and `b` with the point (50, 50) mm inside `a` and (150, 50) mm on empty canvas, as the existing right-click tests use them; `selection`, `undo_len`, `lock`; `Shell::canvas_right_click`, `has_in_menu`, `click`). Replace `right_click_on_empty_canvas_opens_no_menu` with the empty-canvas test below, and extend `right_click_on_a_locked_piece_offers_unlock` with the label assertion shown:

```rust
#[test]
fn a_right_click_on_an_unlocked_piece_offers_copy_paste_delete_and_lock() {
    // two_pieces; canvas_right_click inside a: menu_labels() == ["Copy", "Paste in Place",
    // "Delete", "Lock Selected", "New", "Open…", "Command Palette…"].
}
#[test]
fn a_right_click_on_an_unselected_piece_selects_it_alone() {
    // b selected; right-click inside a: selection == [a]; click "Delete": a is gone, b remains,
    // undo_len grew by 1.
}
#[test]
fn a_right_click_on_a_selected_piece_keeps_the_selection() {
    // select a and b (Shift-click); right-click inside a: selection still [a, b] in the same order;
    // click "Lock Selected": both locked, selection empty, one undo step.
}
#[test]
fn copy_then_paste_from_the_canvas_menu_adds_an_offset_piece() {
    // right-click inside a; "Copy"; right-click empty canvas at (150, 50) mm; "Paste in Place":
    // three pieces; the new piece's bounds are a's moved by (10, -10) mm; selection == [new piece].
}
#[test]
fn right_click_on_empty_canvas_offers_paste_and_the_shared_entries() {
    // two_pieces; right-click at (150, 50) mm: menu_labels() == ["Paste in Place", "New", "Open…",
    // "Command Palette…"]; selection unchanged.
}
// in right_click_on_a_locked_piece_offers_unlock, after the right-click:
//     assert_eq!(shell.menu_labels(), ["Paste in Place", "Unlock", "New", "Open…", "Command Palette…"]);
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui canvas::tests::selection`; the new tests fail (no `menu_labels`, no Copy entry, no empty-canvas menu).
- [ ] **Step 3: Implement** the fixture, the helpers, the selection rule and the menu content as the rules say. Update the doc comments of `context_menu` and `SelectState::update` to the new behaviour.
- [ ] **Step 4: Run** `cargo test --all` (all pass, the other right-click tests in `selection.rs` and `the_document_area_context_menu_offers_new_open_and_the_palette` in `src/seamwright-ui/src/palette/tests.rs` included), both clippy commands, `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Add Copy, Paste and Delete to the canvas right-click menu

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the 2D menu shows the entries in the order above for unlocked, locked and empty targets, a right-click selects an unselected unlocked object, and every test passes.

### Task 5: The 3D view's right-click menu

The owner asked for a right click in the 3D view to open a menu that copies, pastes, deletes, locks and unlocks like the 2D one, with Focus, and for a locked 3D object to work like a locked 2D piece: a click does not select it and the gizmo does not move it, while a right-click still finds it so the menu can offer Unlock. A right drag still orbits. This task delivers that in `View3dView` (`src/seamwright-ui/src/view3d/view.rs`) and makes a secondary press give a pane the panel focus (`src/seamwright-ui/src/dock.rs`), so the menu's Focus frames the 3D view.

**Files:**
- Modify: `src/seamwright-ui/src/view3d/view.rs`
- Modify: `src/seamwright-ui/src/document_area.rs` (the menu opened by its caller)
- Modify: `src/seamwright-ui/src/dock.rs` (`DockBehavior::pane_ui`: the panel focus on a press)
- Create: `src/seamwright-ui/src/view3d/tests/menu.rs` (declare it in `src/seamwright-ui/src/view3d/tests/mod.rs`)
- Test: `src/seamwright-ui/src/view3d/tests/picking.rs`, `src/seamwright-ui/src/view3d/tests/gizmo.rs`

**Interfaces:**
- Consumes: Task 1's `seamwright_doc::scene::is_locked(&Object) -> bool`; Task 2's lock commands on primitives; Task 3's paste of primitives; Task 4's `selection_entries`, `paste_entry` and `Shell::menu_labels`; the existing `CLICK_SLOP_POINTS` (4.0 points, `crate::canvas`), `pick`, `after_click`, `plain_entry`, `view_mod::CMD_FOCUS`, `seamwright_cmd::builtin::pattern::CMD_UNLOCK`.
- Produces (crate-private):

```rust
// src/seamwright-ui/src/document_area.rs
/// Shows the context menu of `area` at the pointer, with the entries of `extra` above the
/// commands of CONTEXT_COMMANDS: `open` is Some(true) to open it, Some(false) to close it, None
/// to leave it as it is.
pub(crate) fn show_context_menu_opened(
    area: &egui::Response,
    open: Option<bool>,
    cx: &mut PanelContext<'_>,
    extra: impl FnOnce(&mut egui::Ui, &mut PanelContext<'_>),
);
// show_context_menu_with keeps its signature and delegates with
// open = Some(true) on area.secondary_clicked(), Some(false) on area.clicked(), else None.
```

  Build the popup as `egui::Popup::menu(area).open_memory(open.map(SetOpenCommand::Bool)).at_pointer_fixed().show(..)`. In egui 0.37, `Popup::context_menu` is `Popup::menu` with egui's own open rule and `at_pointer_fixed`; read `src/containers/popup.rs` of the egui 0.37.0 source in the cargo registry for the path of `SetOpenCommand`.

Rules:
- **When the menu opens.** The view remembers a secondary press that lands on the view itself (inside its rect, with the view's layer the one under the pointer, so not on an open popup). On the secondary release, if the release is less than `CLICK_SLOP_POINTS` (4 points) from that press, the menu opens at the pointer; otherwise it does not, and the existing navigation orbits or pans as today. egui's own secondary click (6 points) is not used. A primary click on the view closes an open menu.
- **What the menu is on.** On opening, the view picks with the active camera's ray through the release point over every primitive, locked ones included, and keeps the result until the next opening: a primitive with whether `is_locked` holds for it, or empty space.
- **Selection.** On opening over an unlocked primitive that the selection does not hold, the view queues `cx.set_selection(Selection::from_ids([id]))`. A locked primitive, a selected primitive or empty space leaves the selection.
- **Entries** (above the shared New, Open…, Command Palette…):
  - unlocked primitive: `selection_entries`, then `view.focus` through `command_menu_item` (labels: Copy, Paste in Place, Delete, Lock Selected, Focus);
  - locked primitive: `paste_entry`, then an entry labelled with `pattern.unlock`'s name ("Unlock") drawn with `plain_entry` that runs `pattern.unlock` with `objects = [id]` through `run_command`;
  - empty space: `paste_entry`.
- **Locked primitives and left clicks.** A primary click picks over the unlocked primitives only, so a click on a locked primitive with nothing unlocked behind it selects nothing (without Shift the selection clears, as on empty space), and an unlocked primitive behind it is picked through it.
- **Locked primitives and the gizmo.** `Built` keeps the selected primitives for drawing and Focus as today, and adds the selected unlocked ones, in the selection's order, as the gizmo's targets: the gizmo centre, the relative axes' rotation and a drag's start values come from those only. With no unlocked primitive selected the gizmo does not show and a press picks.
- **Panel focus.** `DockBehavior::pane_ui` gives the pane the panel focus on a primary or a secondary press inside it (today primary only). The shell already ignores the pointer over a popup when Focus picks its pane (`ShellApp` keeps `pointer` only when the shell's layer is under it), so Focus from the menu frames the pane with the panel focus: the 3D view.

- [ ] **Step 1: Write the failing tests.** In `src/seamwright-ui/src/view3d/tests/menu.rs` (use `shell_with_view`, `add` and `selected` from `view3d/tests/picking.rs`, `Shell::view3d_point`, `right_click_view3d`, `right_drag_view3d`, `click_view3d`, `menu_labels`, `close_menus`, `click`; a cube at (0, 100, 0) mm and a sphere at (400, 150, 0) mm; "empty space" is the view point 30 points inside its top-left corner, which no primitive covers):

```rust
#[test]
fn a_right_click_on_a_primitive_offers_its_entries_in_order() {
    // right_click_view3d at the cube: menu_labels() == ["Copy", "Paste in Place", "Delete",
    // "Lock Selected", "Focus", "New", "Open…", "Command Palette…"].
}
#[test]
fn a_right_click_on_empty_space_offers_paste_and_the_shared_entries() {
    // menu_labels() == ["Paste in Place", "New", "Open…", "Command Palette…"]; selection unchanged.
}
#[test]
fn a_right_drag_of_three_points_opens_the_menu_and_five_points_orbits_without_it() {
    // right_drag_view3d from the cube to +3 points in x (1 step): has_in_menu("Copy") and the
    // active pose unchanged; close_menus; right_drag_view3d from the cube by +5 points:
    // !has_in_menu("Copy") and the active pose changed.
}
#[test]
fn a_right_click_selects_an_unselected_primitive() {
    // sphere selected; right-click the cube: selected() == [cube].
}
#[test]
fn delete_from_the_menu_removes_only_the_right_clicked_primitive() {
    // sphere selected; right-click the cube; click "Delete": the cube is gone, the sphere remains,
    // one undo step.
}
#[test]
fn copy_then_paste_from_the_menu_puts_a_cube_on_its_original() {
    // right-click the cube; "Copy"; right-click empty space; "Paste in Place": two cubes with equal
    // position, rotation, scale and sizes; selected() == [new cube]; one undo step for the paste.
}
#[test]
fn lock_from_the_menu_locks_the_primitive_and_offers_unlock() {
    // right-click the cube; "Lock Selected": is_locked(cube), selected() empty, one undo step;
    // click_view3d on the cube: selected() empty; right-click the cube: menu_labels() ==
    // ["Paste in Place", "Unlock", "New", "Open…", "Command Palette…"] and selected() still empty;
    // "Unlock": !is_locked(cube), one more undo step.
}
#[test]
fn focus_from_the_menu_frames_the_3d_view_after_another_pane_had_the_focus() {
    // set the pivot mode to Selection through its command; click the cube's row in the object list
    // (its label as object_list/tests.rs reads it), so the list has the panel focus; record the
    // active pose; right-click the cube; click "Focus": the active pose differs from the recorded
    // one and its target is the cube's bounding-sphere centre (0, 100, 0) mm within 1e-6.
}
```

In `view3d/tests/picking.rs`:

```rust
#[test]
fn a_click_on_a_locked_primitive_selects_nothing() {
    // sphere selected; cube locked (pattern.lock through Shell::run_pattern); click_view3d on the
    // cube: selected() empty.
}
#[test]
fn a_click_picks_an_unlocked_primitive_behind_a_locked_one() {
    // a locked cube at (0, 100, 400) mm in front of a sphere at (0, 100, -400) mm, both on the
    // default free camera's line of sight through view3d_point((0, 100, 400)) (assert the sphere's
    // screen point is within 2 points of the cube's); click there: selected() == [sphere].
}
```

In `view3d/tests/gizmo.rs`:

```rust
#[test]
fn the_gizmo_does_not_move_a_locked_primitive() {
    // the cone of cone_shell locked through pattern.lock, then made the selection through
    // Session::set_selection; drag_view3d from the screen point of the X arrow's tip (as the move
    // tests compute it) by 60 points: the cone's position is unchanged and undo_len is unchanged.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui view3d::tests`; the new tests fail (no menu opens; locked primitives are picked and moved).
- [ ] **Step 3: Implement** `show_context_menu_opened`, the open rule, the target, the selection, the entries, the lock-aware pick and gizmo targets in `view.rs`, and the press focus in `dock.rs`, as the rules say. Update the doc comments of `View3dView` and the one in `dock.rs` that says a primary press gives the focus.
- [ ] **Step 4: Run** `cargo test --all` (all pass: the navigation tests `a_right_click_without_movement_leaves_the_camera` and `a_right_drag_of_three_points_is_a_click_and_five_points_orbits` keep passing, as do the 2D right-click tests), both clippy commands, `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit.** `pnpm gate:commit` (exit 0), then:

```
Open a right-click menu in the 3D view and honour locked primitives

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: a still right click in the 3D view opens the menu with the entries above, a right drag past 4 points orbits without it, locked primitives are skipped by left clicks and the gizmo, Focus frames the 3D view, and every test passes.

### Task 6: The interface test of both menus through the window

The owner asked for the right-click menus to work for a person using the program. This task adds one interface test file that drives the 3D and 2D menus through the window with pointer events, key presses and menu clicks only (no accessibility actions, no direct command runs), and saves and reopens a project with a locked primitive. No command is new, so the exit-case tables in `src/seamwright-ui/src/app/tests/exit_cases/` gain no row; the existing rows of `pattern.copy`, `pattern.paste`, `pattern.lock_selection`, `pattern.lock_all` and `pattern.unlock_all` keep covering those commands.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/context_menus.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (declare it)

**Interfaces:**
- Consumes: Tasks 1 to 5 as built; the `Shell` fixtures in `src/seamwright-ui/src/fixtures.rs` (`start_with_dialogs`, `click`, `press`, `choose`, `answer_prompt`, `menu_labels`, `close_menus`, `view3d_point`, `right_click_view3d`, `click_view3d`, `canvas_right_click`, `click_with`). Save, close and reopen the project the way `src/seamwright-ui/src/app/tests/views_exit.rs` does, and draw the rectangle piece the way the `pattern.create_rectangle` exit row in `exit_cases/pattern.rs` does (menu and prompt).
- Produces: nothing other tasks use.

- [ ] **Step 1: Write the tests** in `context_menus.rs`:

```rust
#[test]
fn the_3d_menu_copies_pastes_locks_and_unlocks_through_the_window() {
    // Piece > Add Primitive > Add Cube; bring the 3D view's tab to the front by clicking it.
    // Right-click the cube: menu_labels() == ["Copy", "Paste in Place", "Delete", "Lock Selected",
    // "Focus", "New", "Open…", "Command Palette…"]; click "Copy".
    // Right-click empty space: menu_labels() == ["Paste in Place", "New", "Open…",
    // "Command Palette…"]; click "Paste in Place": two cubes with equal values, the new one selected.
    // Right-click the cubes: the earlier cube wins the tie and becomes the selection;
    // "Lock Selected": exactly one cube locked, selection empty.
    // click_view3d on the cubes: the unlocked cube is selected (the click passes the locked one).
    // Right-click the cubes: menu_labels() == ["Paste in Place", "Unlock", "New", "Open…",
    // "Command Palette…"]; close_menus.
    // Save As through File, close, open the file through File > Open…: one cube locked, one not,
    // positions as before.
    // Piece > Unlock All: both unlocked. Piece > Lock All…, choose "Primitives" in "Category",
    // confirm: both locked.
}
#[test]
fn the_2d_menu_copies_pastes_deletes_and_locks_through_the_window() {
    // Draw a 200 mm by 100 mm rectangle piece through the Piece menu's prompt; with the canvas tab
    // in front, canvas_right_click inside it: menu_labels() == ["Copy", "Paste in Place", "Delete",
    // "Lock Selected", "New", "Open…", "Command Palette…"]; "Copy".
    // canvas_right_click on empty canvas: menu_labels() == ["Paste in Place", "New", "Open…",
    // "Command Palette…"]; "Paste in Place": two pieces, the new one's bounds are the first's moved
    // by (10, -10) mm.
    // Right-click the part of the new piece that the first does not cover; "Delete": one piece left.
    // Right-click the piece; "Lock Selected": locked; right-click it: "Unlock" is in the menu and
    // "Copy" is not; "Unlock": unlocked.
}
#[test]
fn a_piece_and_a_cube_copied_together_paste_the_piece_offset_and_the_cube_in_place() {
    // a rectangle piece and a cube; select both in the object list (click the first row, then
    // click_with Ctrl on the second); press Mod+C; Edit > Paste in Place: a new piece moved by
    // (10, -10) mm and a new cube with the first cube's values; Mod+Z removes both new objects.
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui app::tests::context_menus`: all three pass. If one fails, the cause is in the code of Tasks 1 to 5: report the failing assertion rather than changing the expected values.
- [ ] **Step 3: Run** `cargo test --all`, both clippy commands, `cargo fmt --all -- --check`.
- [ ] **Step 4: Commit.** `pnpm gate:commit` (exit 0), then:

```
Test the 2D and 3D right-click menus through the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Done looks like: the three tests pass through pointer events, keys and menu clicks, and the full suite passes.

### Task 7: Skills and tracking documents

The owner's project rules require the codebase skills and the tracking documents to describe the finished work before it is complete. This task updates them for the right-click menus, the Locked setting on primitives, and the commands that now carry primitives, then runs the push gate. Follow `.claude/doc-truthfulness-rules.md`: every sentence states only what the code does.

**Files:**
- Modify: `.claude/skills/seamwright-codebase-scene/SKILL.md` (the four kinds' groups now include `GROUP_LOCK` with `locked`; `is_locked`; the 3D menu; left clicks and the gizmo skip locked primitives; a right-click finds them)
- Modify: `.claude/skills/seamwright-codebase-pattern/SKILL.md` and `references/commands.md` beside it (copy and paste carry primitives and where a pasted primitive lands; Mirror Paste refuses primitives; the lock family takes primitives and the `primitives` category), `references/canvas.md` (the 2D menu entries; a right-click selects an unselected unlocked object; empty canvas opens Paste and the shared entries)
- Modify: `.claude/skills/seamwright-codebase-doc/SKILL.md` (the scene module paragraph: the flag and `is_locked`)
- Modify: `.claude/skills/seamwright-codebase-cmd/SKILL.md` only where a sentence becomes false (its internal-commands sentence names `pattern.lock` and `pattern.unlock`; they stay internal)
- Modify: `.claude/skills/seamwright-codebase-ui/references/view3d.md` (the 3D menu's open rule, entries and Focus), `references/palette-and-document-area.md` (`show_context_menu_opened`, `selection_entries`, `paste_entry`), `references/dock.md` (a primary or secondary press gives the panel focus), and the fixture list where `menu_labels` belongs
- Modify: `docs/HISTORY.md`, `docs/TODO.md`, `docs/POST_WORK_FINDINGS.md`, and `docs/PLAN.md` and `docs/OPEN_BUGS.md` only as Step 3 says

**Interfaces:**
- Consumes: the merged code of Tasks 1 to 6.
- Produces: nothing.

- [ ] **Step 1: Measure the skills before editing.** `SKILL.md` sizes when this plan was written: cmd 19,533, ui 19,566, pattern 18,670, scene 18,002, doc 11,999 characters; the limit is 20,000. Put new detail in the reference files; add to a `SKILL.md` only a routing line or a short fact, and move existing text into a reference file when needed to stay under the limit. After editing, measure each changed `SKILL.md` with `wc -m` and report the numbers; each is below 20,000.
- [ ] **Step 2: Update the skills** as the Files list says.
- [ ] **Step 3: Update the tracking documents.**
  - `docs/TODO.md`: remove the line "Open a context menu on a right click in the 3D view, as the 2D canvas does; a right press that moves less than the click distance changes no camera today and opens nothing."
  - `docs/POST_WORK_FINDINGS.md`: in the entry titled "The 3D view has no right-click menu.", change `Status: Needs Review` to `Status: Confirmed` and end its Summary with one sentence stating that the 3D view opens its menu on a right press released within the 4-point click distance. The purpose statement under the title stays as it is.
  - `docs/HISTORY.md`: append a section `## <today's date as YYYY-MM-DD> — Right-click menus and locked primitives` with one line each for: the Locked setting on the four primitive kinds (older files open unlocked); the lock commands and the Primitives category; copy and paste of primitives (a pasted primitive lands on its original; Mirror Paste refuses primitives); the 2D menu's Copy, Paste in Place, Delete and Lock Selected and its empty-canvas menu; the 3D menu and its click rule; left clicks and the gizmo skipping locked primitives; a secondary press giving the panel focus; the interface test `app/tests/context_menus.rs`; the skills updated. Earlier sections stay as they are.
  - `docs/PLAN.md`: remove any item this work completes (search it for "right-click", "context menu" and "lock"); if none, leave it and say so in the report.
  - `docs/OPEN_BUGS.md`: no change unless the run found a bug; then add it as `- [Kind] summary`.
- [ ] **Step 4: Run** `pnpm lint:doc-sync` (exit 0) and `pnpm gate:commit` (exit 0), then commit:

```
Record the right-click menus and locked primitives in the skills and tracking documents

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

- [ ] **Step 5: Run** `pnpm gate:push` on the merged branch (exit 0, every push gate green). Pushing is the controller's step after the final review.

Done looks like: each skill names the new behaviour where a session would look for it, every changed `SKILL.md` measures under 20,000 characters, the TODO line is gone, the finding is updated, the history has its section, and both gate tiers pass.
