# Menu Organisation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development to implement this plan: tasks that share no files run at the same time, each in its own git worktree, and related tasks are reviewed as a group. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild Seamwright's menu bar as the approved design describes: eight menus of short separated sections (File, Edit, View, Tools, Piece, Draft, Window, Help), placement by named section for built-ins and mods, check and radio marks that follow live state, disabled entries that say why, View held open for toggles, and an open-document list in Window.

**Architecture:** The engine command record (`seamwright-cmd`) gains two optional facts, a check (`CheckKind` plus a function of the session) and a disabled reason (a message key), read through `Session::check_state` and `Session::disabled_reason`. The interface crate (`seamwright-ui`) gains named menu sections (`MenuSection`, public constants in `seamwright_ui::sections`), section and tool placement on `UiRegistrar`, a crate-private skeleton table that fixes menus, sections, submenus and the shell-owned lists, and one built-in tree table registered by the shell's interface mod. `menu.rs` builds each menu from the skeleton and the placements, and draws every entry through one drawer that shows the check or radio mark and the disabled reason.

**Tech Stack:** Rust, egui 0.37 (menus, `Checkbox`, `RadioButton`, `PopupCloseBehavior`), egui_kittest for whole-window tests.

**Spec:** `docs/superpowers/specs/2026-11-30-menu-organisation-design.md` (approved, commit 23b3cc0). The user's own words: `temp/m2b-run/user-words.md`, messages 26 to 33.

**Execution method:** parallel (parallel-subagent-development)

## Model/Effort directives

Plan written by sdd-plan-writer-opus. Execution method: parallel (parallel-subagent-development). Builders: seamwright-coder (escalation seamwright-coder-opus). Reviews: seamwright-spec-reviewer and seamwright-code-reviewer as a pair, per review group. Final whole-branch review: sdd-final-reviewer.
Loop owner: the main session runs the dispatch loop, as in the earlier parallel runs of this project.

## Global Constraints

Every task carries these. Paths are from the repository root, `C:/Dev/Seamwright`.

- The user asked for the menu design to be built as approved, no more and no less. No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- Before starting, load the skills `seamwright-codebase-core`, `seamwright-codebase-ui` and `seamwright-codebase-cmd` (and `seamwright-codebase-pattern` for any task under `src/seamwright-ui/src/canvas/`). Before using an egui API from memory, read `.claude/skills/seamwright-codebase-ui/references/toolkit-notes.md` and `toolkit-changes-since-0.34.md` beside it.
- Gates: `pnpm gate:commit` at each commit (the git hook runs it; run it yourself first). `pnpm gate:push` at the end of the plan. Never `--no-verify`.
- No lint suppression (`#[allow]`, `#[expect]`) without the user's per-instance approval; dead code is never approved. If a gate can only pass with a suppression, an allowlist entry or a new dependency, stop and report.
- Every item, public or private, has a doc comment. Every documented public function has a `# Examples` block (`pnpm docs:check-rust-examples`).
- Test bodies live in sibling files (`<stem>/tests.rs`, or `tests.rs` beside `mod.rs`), never inline. No public item named like a test helper outside `#[cfg(test)]`.
- Code files stay under 5,000 lines.
- Comments, string literals and identifiers (test names included): present tense, what or why; no task, plan, spec, milestone or date references; no history narration; no names of proprietary software. A module's doc is an inner `//!` comment, never an outer doc on the `mod` item.
- Line 1 of every new source file: `// SPDX-License-Identifier: GPL-3.0-only`.
- Only `seamwright-ui` and `seamwright` may depend on egui; `seamwright-cmd` stays free of it.
- User-visible text is keyed. A fixed interface string is a `Text` variant: one row in `define_texts!` in `src/seamwright-ui/src/strings.rs` (doc comment, variant, key) plus one line in `src/seamwright-ui/strings/en.json`. Engine text is a message registered with `Registrar::message` whose English also has a line `"message.<key>"` in `en.json`. `src/seamwright-ui/src/strings/tests.rs` fails on a missing or unused key.
- No permanent deletion anywhere: `trash`, never `rm`.
- Cross-platform: Windows, macOS and Linux. No path separators or OS-specific folders in code.
- Documentation claims, doc comments included, follow `.claude/doc-truthfulness-rules.md`.
- Public interface changes are limited to the ones this plan names in Interfaces blocks. The user consented to the design's list (design section 6, question 1); the extra details named in Task 2 were confirmed by the user on 2026-12-03.
- Each task runs in its own git worktree with its own cargo build folder; it merges with `--no-ff`.

## Review Focus

The five inputs the design implies but its test list does not exercise, most likely first. Each has a test in the task that owns the code.

1. A mod places a command into a section inside a built-in submenu (`snap.targets`): the entry shows in that submenu after the built-ins and is gone from the mod's automatic Tools submenu. Test: Task 3, `a_mod_entry_placed_in_a_submenu_section_follows_the_built_ins`.
2. A mod's tool started from its automatic Tools submenu: the tool carries the radio mark there and no mode is marked. Test: Task 6, `a_running_mod_tool_takes_the_radio_mark_in_its_submenu`.
3. No document open: Save, Save As… and Close carry "No document is open.", and Window lists no documents. Tests: Task 6, `save_save_as_and_close_carry_their_reason_with_no_document_open`; Task 7, `with_no_document_open_the_window_menu_lists_none`.
4. View is held open after a toggle and the user clicks another menu title: that menu opens and View closes. Test: Task 6, `another_menu_title_opens_its_menu_while_view_is_held_open`.
5. A document closes while others stay open: the Window list renumbers and each entry activates the document it names. Test: Task 7, `the_document_list_follows_a_closed_document`.

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/seamwright-cmd/src/command.rs` | `CheckKind`, `CheckedFn`, the two new `CommandDef` fields and builders | 1 |
| `src/seamwright-cmd/src/session.rs` | `check_state`, `disabled_reason` | 1 |
| `src/seamwright-cmd/src/builtin/document.rs` | reasons on Save, Save As, Close, Undo, Redo | 4 |
| `src/seamwright-ui/src/ui_registry.rs` | `Menu` (eight menus), `MenuSection`, `MenuPlace`, section and tool placement, placement order | 2 |
| `src/seamwright-ui/src/sections.rs` (new) | public section constants, the crate-private list of placeable sections, each menu's closing section | 2 |
| `src/seamwright-ui/src/menu_skeleton.rs` (new) | the fixed skeleton: menus in bar order, their sections, submenus and shell-owned lists | 3, 6, 7 |
| `src/seamwright-ui/src/builtin_tree.rs` (new) | the whole built-in tree as one table, read top to bottom | 3 |
| `src/seamwright-ui/src/menu.rs` | builds menus from skeleton and placements; the one entry drawer | 2, 3, 6, 7 |
| `src/seamwright-ui/src/shell_ui_mod.rs` | registers the built-in tree, the toolbar and the shell's views | 3 |
| `src/seamwright-ui/src/canvas/mod.rs` | canvas commands; loses its menu placements; gains checks | 3, 5 |
| `src/seamwright-ui/src/shell_mod.rs` | reasons on Next and Previous Document; the internal document switch | 4, 7 |
| `src/seamwright-ui/src/app.rs` | passes visible panels to the bar, repaints after a menu action, reports a disabled reason, handles the document switch | 3, 6, 7 |

## Lanes

Each lane runs in its own git worktree, builds with its own cargo target folder, and merges with `--no-ff`. The project instruction file (`.claude/CLAUDE.md`) has no Shared resources section, and no task needs an editor, device or test database, so no task holds a one-at-a-time resource.

Phases: Phase 1 is Tasks 1 to 3, Phase 2 is Tasks 4 to 6, Phase 3 is Tasks 7 and 8, Phase 4 is Task 9. A group marked "phase end" is reviewed at the end of the phase in which its last task lands: G1 (T1, T4) and G3 (T5, T6) at the end of Phase 2, G4 (T7, T8) at the end of Phase 3. T4 waits on T3 only because both write `en.json`.

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 Check and reason on the command record | `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/lib.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs` | none | none | G1 | phase end | no |
| T2 Sections and tool placement in the interface registry | `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/ui_registry/tests.rs`, `src/seamwright-ui/src/sections.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/menu.rs` | none | none | G2 | on landing | yes |
| T3 The skeleton and the built-in tree | `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/menu_skeleton/tests.rs`, `src/seamwright-ui/src/builtin_tree.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/menus.rs`, `src/seamwright-ui/src/app/tests/layouts.rs`, `src/seamwright-ui/src/app/tests/accessibility.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/shortcuts/tests.rs`, `src/seamwright-ui/src/tool_bar/tests.rs` | none | T2 | G2 | on landing | no |
| T4 Reasons for the seven guarded commands | `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`, `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/strings/en.json` | none | T1, T3 | G1 | phase end | no |
| T5 Checks on the canvas commands | `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/canvas/shared.rs`, `src/seamwright-ui/src/canvas/walk.rs`, `src/seamwright-ui/src/canvas/view.rs`, `src/seamwright-ui/src/canvas/tests/mod.rs`, `src/seamwright-ui/src/canvas/tests/checks.rs` | none | T1, T3 | G3 | phase end | yes |
| T6 Marks, reasons and the held-open View menu | `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/canvas/view.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/app/tests/menus.rs`, `src/seamwright-ui/src/app/tests/layouts.rs`, `src/seamwright-ui/src/app/tests/accessibility.rs`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/palette/tests.rs` | none | T3, T4, T5 | G3 | phase end | yes |
| T7 The open-document list in Window | `src/seamwright-ui/src/shell_mod.rs`, `src/seamwright-ui/src/shell_mod/tests.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/menus.rs` | none | T6 | G4 | phase end | no |
| T8 Menu size in a small window | `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/app/tests/menu_size.rs`, `src/seamwright-ui/src/app/tests/mod.rs` | none | T6 | G4 | phase end | no |
| T9 Visual check, skills and tracking documents | `.claude/skills/seamwright-codebase-ui/`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-pattern/references/canvas.md`, `docs/OPEN_BUGS.md`, `docs/CLOSED_BUGS.md`, `docs/HISTORY.md`, `docs/POST_WORK_FINDINGS.md`, `debug/dumps/menus/` (not committed) | none | T7, T8 | G5 | on landing | no |

Why the waits: T2, T3, T6 and T7 all rewrite `menu.rs`; T3, T4, T6 and T7 all add lines to `en.json`; T3 and T5 both edit `canvas/mod.rs`; T5 and T6 both edit `canvas/view.rs`; T4 and T7 both edit `shell_mod.rs`; T6 and T8 both edit `fixtures.rs`; T1 and T4 both build on the new `CommandDef` fields. T1 and T2 run together; so do T1 and T3, T4 and T5, and T7 and T8.

| Stop | Where | Kind |
|---|---|---|
| Confirm with the user the public interface details the design does not list: the new error `UiRegistryError::UnknownTool(ToolId)`; `UiRegistryError::DuplicatePlacement` carrying the id text (`String`) instead of a `CommandId`, so a tool placed twice can be reported as the design asks; `UiRegistry::menu_items` taking a place and returning `&[Action]`; the new `UiRegistry::is_tool_placed`; `MenuSection::new` and `MenuSection::id` | T2, before Step 1 | stops this lane |
| A gate passes only with a lint suppression, a new dependency, an allowlist entry (comment scan, file size) or an edit to `scripts/check-identity.mjs` | any task | stops this lane |
| A design assumption the tests rest on proves false in egui 0.37 (for example a click in a held-open submenu cannot close the whole menu by `ui.close()` or `egui::Popup::close_all`) | T6 | stops this lane |
| A menu or submenu spills into columns at 800 by 600 pixels (shortening a menu changes the approved tree) | T8, Step 3 | stops this lane |
| No way to capture the application window for the visual check | T9, Step 1 | stops this lane |
| The visual check shows a defect (a spilled or clipped menu, labels not lined up, a mark that cannot be read) | T9, Step 1 | stops this lane |

---

### Task 1: Check and reason on the command record

The user asked for menus whose entries show whether they are on and say why they are off. This task delivers the engine half: a command can declare a check (a box or a radio mark) and a reason for being disabled, and the session answers both. Nothing draws them yet.

**Files:**
- Modify: `src/seamwright-cmd/src/command.rs` (`CheckKind`, `CheckedFn`, two `CommandDef` fields, two builders)
- Modify: `src/seamwright-cmd/src/lib.rs` (re-export `CheckKind`, `CheckedFn` in the `pub use command::{…}` list)
- Modify: `src/seamwright-cmd/src/session.rs` (two queries)
- Test: `src/seamwright-cmd/src/session/tests.rs`

**Interfaces:**
- Consumes: `seamwright_doc::{Message, QualifiedName}` (`Message::new(key: QualifiedName)`, `Message::key(&self) -> &QualifiedName`); the existing `Session::is_enabled`.
- Produces (all public, re-exported at the crate root):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckKind { Toggle, Choice }   // Toggle: a check box; Choice: the radio mark of a group
pub type CheckedFn = Arc<dyn Fn(&Session) -> bool + Send + Sync>;
// new fields of CommandDef; CommandDef::new sets both to None
pub checked: Option<(CheckKind, CheckedFn)>,
pub disabled_reason: Option<QualifiedName>,
impl CommandDef {
    pub fn with_checked(self, kind: CheckKind,
        checked: impl Fn(&Session) -> bool + Send + Sync + 'static) -> CommandDef;
    pub fn with_enabled_because(self,
        enabled: impl Fn(&Session) -> bool + Send + Sync + 'static,
        reason: QualifiedName) -> CommandDef;   // sets enabled and disabled_reason
}
impl Session {
    pub fn check_state(&self, id: &CommandId) -> Option<(CheckKind, bool)>;  // None: unknown or no check
    pub fn disabled_reason(&self, id: &CommandId) -> Option<Message>;        // Some only while disabled and a reason is declared
}
```

`with_enabled` leaves `disabled_reason` as it is. The checked function is called on each query; nothing is cached.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/session/tests.rs`. Add a test mod `MarkMod` (namespace `mark`) holding an `Arc<AtomicBool>`; it registers `mark.toggle` (`with_checked(CheckKind::Toggle, …)` reading the flag), `mark.choice` (`with_checked(CheckKind::Choice, |_| true)`), `mark.plain`, `mark.guarded` (`with_enabled_because(|s| s.active().is_some(), QualifiedName::parse("mark.needs_document").unwrap())`) and `mark.off` (`with_enabled(|_| false)`). A helper `mark_session(flag: &Arc<AtomicBool>, with_document: bool) -> Session` builds the session and, when `with_document`, adds one new document as `doc_session` does.

```rust
#[test]
fn check_state_follows_the_check_function() {
    let flag = Arc::new(AtomicBool::new(false));
    let s = mark_session(&flag, false);
    assert_eq!(s.check_state(&cmd("mark.toggle")), Some((CheckKind::Toggle, false)));
    flag.store(true, Ordering::SeqCst);
    assert_eq!(s.check_state(&cmd("mark.toggle")), Some((CheckKind::Toggle, true)));
    assert_eq!(s.check_state(&cmd("mark.choice")), Some((CheckKind::Choice, true)));
}

#[test]
fn check_state_is_none_without_a_check_or_a_command() {
    let s = mark_session(&Arc::new(AtomicBool::new(false)), false);
    assert_eq!(s.check_state(&cmd("mark.plain")), None);
    assert_eq!(s.check_state(&cmd("mark.missing")), None);
}

#[test]
fn disabled_reason_is_given_only_while_the_command_is_disabled() {
    let flag = Arc::new(AtomicBool::new(false));
    let s = mark_session(&flag, false);
    assert!(!s.is_enabled(&cmd("mark.guarded")));
    let key = s.disabled_reason(&cmd("mark.guarded")).map(|m| m.key().to_string());
    assert_eq!(key.as_deref(), Some("mark.needs_document"));
    let s = mark_session(&flag, true);
    assert!(s.is_enabled(&cmd("mark.guarded")));
    assert_eq!(s.disabled_reason(&cmd("mark.guarded")), None);
}

#[test]
fn a_disabled_command_without_a_reason_gives_none() {
    let s = mark_session(&Arc::new(AtomicBool::new(false)), false);
    assert!(!s.is_enabled(&cmd("mark.off")));
    assert_eq!(s.disabled_reason(&cmd("mark.off")), None);
    assert_eq!(s.disabled_reason(&cmd("mark.missing")), None);
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-cmd session::tests`. Expected: compile errors naming `CheckKind`, `with_checked`, `check_state`.
- [ ] **Step 3: Implement** the Interfaces block in `command.rs`, `session.rs` and `lib.rs`. Each new public item gets a doc comment and a `# Examples` block (`CheckKind` included).
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-cmd` then `cargo test -p seamwright-cmd --doc`. Expected: all pass.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-cmd --all-targets -- -D warnings` and `cargo clippy -p seamwright-cmd --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit` (expected: every gate passes), then commit the four files with the message "Let a command declare a check mark and a reason for being disabled".

---

### Task 2: Sections and tool placement in the interface registry

The user asked for menus organised into short separated groups that mods can also place into, with Piece, Draft and Help menus. This task delivers the registry half: the eight menus, named sections, placing a command or a tool into a section, and a placement order that does not depend on the order mods load. The menus look the same as before when it lands; Task 3 draws the new tree.

**Before Step 1:** the interface details in the first row of the stops table were confirmed by the user on 2026-12-03; the stop is passed.

**Files:**
- Modify: `src/seamwright-ui/src/ui_registry.rs`
- Test: `src/seamwright-ui/src/ui_registry/tests.rs`
- Create: `src/seamwright-ui/src/sections.rs`
- Modify: `src/seamwright-ui/src/lib.rs` (`pub mod sections;`; export `MenuSection`, `MenuPlace` beside `Menu`)
- Modify: `src/seamwright-ui/src/menu.rs` (only what the new `menu_items` type needs)

**Interfaces:**
- Consumes: `seamwright_cmd::{Action, CommandId, ToolId, Registry}`; `Registry::tool(&ToolId)`.
- Produces:

```rust
// src/seamwright-ui/src/ui_registry.rs
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Menu { File, Edit, View, Tools, Piece, Draft, Window, Help }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MenuSection(&'static str);
impl MenuSection {
    pub const fn new(id: &'static str) -> MenuSection;
    pub fn id(self) -> &'static str;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPlace { Menu(Menu), Section(MenuSection) }
impl From<Menu> for MenuPlace;          // MenuPlace::Menu
impl From<MenuSection> for MenuPlace;   // MenuPlace::Section

impl UiRegistrar<'_> {
    pub fn menu_item(&mut self, place: impl Into<MenuPlace>, command: &CommandId) -> Result<(), UiRegistryError>;
    pub fn tool_item(&mut self, place: impl Into<MenuPlace>, tool: &ToolId) -> Result<(), UiRegistryError>;
}
impl UiRegistry {
    pub fn menu_items(&self, place: impl Into<MenuPlace>) -> &[Action];   // in placement order (below)
    pub fn is_placed(&self, command: &CommandId) -> bool;                 // unchanged
    pub fn is_tool_placed(&self, tool: &ToolId) -> bool;
}
// UiRegistryError: new variants, changed payload
UnknownSection(String),        // message: the menu section `{0}` does not exist
UnknownTool(ToolId),           // message: the tool `{0}` is not registered
DuplicatePlacement(String),    // id text of the command or tool; message: `{0}` is placed twice

// src/seamwright-ui/src/sections.rs (public module seamwright_ui::sections)
pub const FILE_DOCUMENT: MenuSection = MenuSection::new("file.document");  // and every id below
pub(crate) const PLACEABLE: [MenuSection; 49];          // every constant below, in this order
pub(crate) fn closing_section(menu: Menu) -> MenuSection; // File -> FILE_MORE, ..., Help -> HELP_MORE
```

The 49 section constants (name, id): FILE_DOCUMENT `file.document`, FILE_SAVE `file.save`, FILE_EXCHANGE `file.exchange`, FILE_MORE `file.more`, FILE_CLOSE `file.close`, FILE_QUIT `file.quit`; EDIT_HISTORY `edit.history`, EDIT_CLIPBOARD `edit.clipboard`, EDIT_DELETE `edit.delete`, EDIT_SELECT `edit.select`, EDIT_MORE `edit.more`, EDIT_PREFERENCES `edit.preferences`; VIEW_ZOOM `view.zoom`, VIEW_NAVIGATION `view.navigation`, VIEW_DISPLAY `view.display`, SHOW_LAYERS `show.layers`, SHOW_SETTINGS `show.settings`, SNAP_TARGETS `snap.targets`, SNAP_SETTINGS `snap.settings`, VIEW_PANELS `view.panels`, VIEW_MORE `view.more`; TOOLS_MODES `tools.modes`, TOOLS_DRAW `tools.draw`, TOOLS_INTERNAL `tools.internal`, TOOLS_MODIFY `tools.modify`, TOOLS_OPTIONS `tools.options`, TOOLS_WALK `tools.walk`, WALK_COMMANDS `walk.commands`, TOOLS_MORE `tools.more`; PIECE_CREATE `piece.create`, NEW_PIECE_COMMANDS `new_piece.commands`, INTERNAL_COMMANDS `internal.commands`, PIECE_TRANSFORM `piece.transform`, NUDGE_SMALL `nudge.small`, NUDGE_LARGE `nudge.large`, NUDGE_SETTINGS `nudge.settings`, PIECE_LOCK `piece.lock`, PIECE_MORE `piece.more`; DRAFT_POINTS `draft.points`, DRAFT_CURVES `draft.curves`, DRAFT_GUIDES `draft.guides`, GUIDES_COMMANDS `guides.commands`, DRAFT_MORE `draft.more`; WINDOW_DOCUMENTS `window.documents`, WINDOW_LAYOUTS `window.layouts`, LAYOUTS_COMMANDS `layouts.commands`, WINDOW_MORE `window.more`; HELP_PALETTE `help.palette`, HELP_MORE `help.more`. Each constant's doc comment says which menu or submenu it is a group of and what belongs there.

Rules the code keeps:
- `menu_item(Menu::X, id)` and `tool_item(Menu::X, id)` place into `closing_section(X)`, so existing callers keep compiling and their entries land at the end of the menu.
- A section not in `PLACEABLE` is refused with `UnknownSection(id text)`. A command not in the engine registry is `UnknownCommand`; a tool not in it is `UnknownTool`. A command placed twice in any sections is `DuplicatePlacement(id text)`; so is a tool placed twice, and a command given two toolbar buttons.
- Order inside a section, fixed by `UiRegistry::build` after every mod has registered: first the entries placed by the interface mod of the namespace `shell` (the built-in tree's registrant), in its registration order; then the entries of every other mod, by namespace ascending, each mod's in its own registration order. Document this on `build` and on `menu_items`. The order mods are handed to `build` does not change the result.
- `menu.rs`: `MenuBar::entries` maps each `Action` of `menu_items(menu)` to its entry (a command through the existing `command()`, a tool as the existing tool entry). The bar still shows the same five menus with the same entries.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-ui/src/ui_registry/tests.rs`, with a test interface mod `Placer { namespace: &'static str, place: MenuPlace, commands: &'static [&'static str] }` that places each command at `place`, built by `Placer::new`, and `actions(ids: &[&str]) -> Vec<Action>`. Use `seamwright_cmd::builtin::{builtin_registry, CMD_NEW, CMD_OPEN, CMD_SAVE, CMD_CLOSE}`.

```rust
#[test]
fn a_section_lists_the_shell_entries_first_then_each_mod_by_namespace() {
    let registry = builtin_registry().unwrap();
    let shell = Placer::new("shell", sections::EDIT_MORE.into(), &[CMD_SAVE]);
    let alpha = Placer::new("alpha", sections::EDIT_MORE.into(), &[CMD_NEW, CMD_OPEN]);
    let beta = Placer::new("beta", sections::EDIT_MORE.into(), &[CMD_CLOSE]);
    let expected = actions(&[CMD_SAVE, CMD_NEW, CMD_OPEN, CMD_CLOSE]);
    for order in [[&beta, &alpha, &shell], [&shell, &alpha, &beta], [&alpha, &shell, &beta]] {
        let mods: Vec<&dyn UiMod> = order.iter().map(|m| *m as &dyn UiMod).collect();
        let ui = UiRegistry::build(&registry, &mods).unwrap();
        assert_eq!(ui.menu_items(sections::EDIT_MORE), expected.as_slice());
    }
}

#[test]
fn placing_in_a_menu_places_in_its_closing_section() {
    // for each (Menu::X, closing constant) of the eight menus, a registry where one mod
    // places CMD_NEW with Menu::X:
    assert_eq!(ui.menu_items(menu), ui.menu_items(closing));
    assert_eq!(ui.menu_items(closing), actions(&[CMD_NEW]).as_slice());
}

#[test]
fn a_section_the_skeleton_lacks_is_refused() {
    // registrar.menu_item(MenuSection::new("nowhere.at_all"), &new)
    assert_eq!(error, Some(UiRegistryError::UnknownSection("nowhere.at_all".into())));
}

#[test]
fn a_tool_placed_twice_is_refused() {
    // over builtin_registry: tool_item(sections::TOOLS_DRAW, polygon) then tool_item(sections::TOOLS_MORE, polygon)
    assert_eq!(error, Some(UiRegistryError::DuplicatePlacement("pattern.polygon".into())));
}

#[test]
fn an_unknown_tool_is_refused() {
    // tool_item(sections::TOOLS_DRAW, ToolId::parse("nowhere.tool"))
    assert!(matches!(error, Some(UiRegistryError::UnknownTool(_))));
}

#[test]
fn a_placed_tool_is_listed_and_known_as_placed() {
    assert_eq!(ui.menu_items(sections::TOOLS_DRAW), [Action::Tool(polygon.clone())].as_slice());
    assert!(ui.is_tool_placed(&polygon));
}
```

Existing tests that match `DuplicatePlacement(_)` keep compiling; update any that build the payload.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui ui_registry::tests`. Expected: compile errors naming `sections`, `tool_item`, `MenuPlace`.
- [ ] **Step 3: Implement** the Interfaces block and the rules above. Update the doc examples of `menu_item`, `UiMod` and `UiRegistry` to the new `menu_items` type, and give `MenuSection::new`, `MenuSection::id`, `tool_item`, `menu_items` and `is_tool_placed` an example each.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui` and `cargo test -p seamwright-ui --doc`. Expected: all pass, the existing menu tests unchanged.
- [ ] **Step 5: Lint.** Run: `cargo clippy -p seamwright-ui --all-targets -- -D warnings` and the missing-docs form of it. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit`, then commit with the message "Place menu entries by named section and place tools in menus".

---

### Task 3: The skeleton and the built-in tree

The user asked for the menus to be reorganised as the approved design lays out. This task delivers the tree: a fixed skeleton of menus, sections, submenus and shell-owned lists; one table placing every built-in command and tool; separators between non-empty sections; tools only where placed; one automatic Tools submenu per mod namespace that left things unplaced.

**Files:**
- Create: `src/seamwright-ui/src/menu_skeleton.rs`, test `src/seamwright-ui/src/menu_skeleton/tests.rs`
- Create: `src/seamwright-ui/src/builtin_tree.rs`
- Modify: `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/shell_ui_mod.rs`, `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/lib.rs` (two private modules), `src/seamwright-ui/src/app.rs` (two test accessors), `src/seamwright-ui/src/strings.rs` and `src/seamwright-ui/strings/en.json` (menu and submenu titles)
- Test: `src/seamwright-ui/src/app/tests/menus.rs`; update the menu paths in `src/seamwright-ui/src/app/tests/layouts.rs`, `src/seamwright-ui/src/app/tests/accessibility.rs`, `src/seamwright-ui/src/invoke/tests.rs`, `src/seamwright-ui/src/shortcuts/tests.rs`, `src/seamwright-ui/src/tool_bar/tests.rs`

**Interfaces:**
- Consumes (Task 2): `Menu` (eight variants), `MenuSection`, `MenuPlace`, `seamwright_ui::sections::*`, `sections::PLACEABLE`, `UiRegistrar::{menu_item, tool_item}`, `UiRegistry::{menu_items, is_placed, is_tool_placed}`, .
- Produces:

```rust
// src/seamwright-ui/src/menu_skeleton.rs (crate-private)
pub(crate) struct MenuSpec { pub(crate) menu: Menu, pub(crate) title: Text, pub(crate) sections: &'static [SectionSpec] }
pub(crate) struct SectionSpec { pub(crate) id: Option<MenuSection>, pub(crate) slots: &'static [Slot] }
pub(crate) enum Slot { Placed, Submenu(SubmenuSpec), Dynamic(DynamicList) }
pub(crate) struct SubmenuSpec { pub(crate) title: Text, pub(crate) sections: &'static [SectionSpec] }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DynamicList { Recent, Panels, Layouts }
pub(crate) const MENUS: [MenuSpec; 8];   // bar order
// src/seamwright-ui/src/builtin_tree.rs
pub(crate) fn register_builtin_tree(registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError>;
// src/seamwright-ui/src/menu.rs: MenuEntry gains one variant
MenuEntry::Separator
// src/seamwright-ui/src/app.rs, #[cfg(test)]
pub(crate) fn menu_entries(&self, menu: Menu) -> Vec<MenuEntry>;
pub(crate) fn ui_registry(&self) -> &UiRegistry;
```

The skeleton and the built-in tree. `[ … ]` is a `Slot::Placed` and what the built-in table places there, in order; "then" orders the slots of a section; `|` separates the sections of a submenu; an id written without its namespace has the namespace of the first entry of the same list. A section with no id cannot be placed into.

```text
File (MenuFile)
  file.document   [seamwright.new, seamwright.open] then submenu Open Recent (MenuOpenRecent) { no id: Recent }
  file.save       [seamwright.save, seamwright.save_as]
  file.exchange   [ ]
  file.more       [ ]
  file.close      [seamwright.close]
  file.quit       [shell.quit]
Edit (MenuEdit)
  edit.history    [seamwright.undo, seamwright.redo]
  edit.clipboard  [pattern.copy, pattern.paste, pattern.mirror_paste, tool pattern.paste_here]
  edit.delete     [pattern.delete]
  edit.select     [pattern.select_all_pieces, canvas.clear_selection, pattern.invert_selection,
                   pattern.select_same, canvas.select_next, canvas.select_previous]
  edit.more       [ ]
  edit.preferences [shell.preferences]
View (MenuView)
  view.zoom       [canvas.zoom_in, zoom_out, zoom_fit, zoom_selection, zoom_actual, zoom_to]
  view.navigation [canvas.toggle_autopan]
  view.display    [ ] then submenu Show (MenuShow)
                    { show.layers [canvas.toggle_grid, toggle_grid_auto, toggle_rulers, toggle_guides, toggle_names,
                                   toggle_lengths, toggle_reference_outline]
                    | show.settings [canvas.set_grid_spacing, set_piece_style, set_distance_display] }
                  then submenu Snapping (MenuSnapping)
                    { snap.targets [canvas.toggle_snap, toggle_grid_snap, toggle_guide_snap, toggle_smart_guides]
                    | snap.settings [canvas.set_snap_step] }
  view.panels     [ ] then submenu Panels (MenuPanels) { no id: Panels }
  view.more       [ ]
Tools (MenuTools)
  tools.modes     [canvas.mode_pieces, mode_points, mode_curvature, mode_measure, mode_walk]
  tools.draw      [tool pattern.polygon, tool rectangle, tool ellipse, tool freehand]
  tools.internal  [tool pattern.internal_polygon, tool internal_rectangle, tool internal_ellipse, tool perpendicular_line]
  tools.modify    [tool pattern.round_corner]
  tools.options   [canvas.toggle_lasso]
  tools.walk      [ ] then submenu Walk (MenuWalk)
                    { walk.commands [canvas.walk_forward, walk_back, walk_reverse, walk_mirror] }
  tools.more      [ ]
  (built by menu.rs after the skeleton, as one more section) one submenu per namespace with unplaced commands or tools
Piece (MenuPiece)
  piece.create    [ ] then submenu New Piece (MenuNewPiece)
                    { new_piece.commands [pattern.create_rectangle, create_ellipse, create_circle, create_polygon,
                                          create_spiral, create_freehand] }
                  then submenu Internal (MenuInternal)
                    { internal.commands [pattern.add_internal_rectangle, add_internal_ellipse, add_internal_circle,
                                         add_internal_polygon, add_perpendicular_line, set_contour_role] }
  piece.transform [pattern.move, rotate, scale, flip, align, distribute] then submenu Nudge (MenuNudge)
                    { nudge.small [canvas.nudge_left, nudge_right, nudge_up, nudge_down]
                    | nudge.large [canvas.nudge_left_large, nudge_right_large, nudge_up_large, nudge_down_large]
                    | nudge.settings [canvas.set_nudge_steps] }
  piece.lock      [pattern.lock_selection, lock_all, unlock_all]
  piece.more      [ ]
Draft (MenuDraft)
  draft.points    [pattern.add_point, split_segment, add_point_at_intersection, add_curve_point, convert_point, set_handle]
  draft.curves    [pattern.bend_segment, scale_curvature, smooth_corner, reduce_points, straighten_segment,
                   curve_to_curve_points]
  draft.guides    [ ] then submenu Guides (MenuGuides)
                    { guides.commands [pattern.add_guide, add_guide_along_segment, add_guide_through_points,
                                       move_guide, flip_guide, offset_guides, delete_all_guides] }
  draft.more      [ ]
Window (MenuWindow)
  window.documents [shell.next_document, shell.previous_document]
  window.layouts  submenu Layouts (MenuLayouts) { no id: Layouts | layouts.commands [shell.save_layout, shell.reset_layout] }
                  then [shell.focus_next_panel]
  window.more     [ ]
Help (MenuHelp)
  help.palette    [shell.command_palette]
  help.more       [ ]
```

The `window.layouts` slots are `[Submenu(Layouts), Placed]`, so Focus Next Panel follows the Layouts submenu as the design draws it; every other section lists `Placed` first.

Rules `menu.rs` keeps:
- `MenuBar::show` draws the menus of `MENUS` in order, each titled by its `Text`; a menu with no entries is not drawn.
- `MenuBar::entries(menu)` builds each section of the menu's spec from its slots (`Placed`: the entries of `menu_items(section)`; `Submenu`: a `Group` built the same way from its sections; `Dynamic`: the existing recent, panels or layouts entries), drops empty sections and empty submenus, and puts one `Separator` between consecutive non-empty sections. So no separator leads, trails or doubles. Inside a submenu the same rule holds between its sections; the existing "No recent files" and "No saved layouts" notes count as entries.
- Tools: after the skeleton's sections, one more section with one `Group` per namespace (in `Registry::namespaces` order) that has tools or commands no mod placed: its unplaced tools first, then its unplaced commands, each in registration order, labelled `Strings::namespace_label` (the test mod's reads "pad"). Unplaced commands exclude internal ones, panel show-or-hide commands and `shell.use_layout` (its route is the Layouts list). The list of every tool at the top of Tools goes.
- Separators draw with `ui.separator()`; the column split of `draw` stays.
- `path_to` (test only) returns, for `Action::Command(shell.use_layout)`, the path to the first saved layout's entry (for example `["Window", "Layouts", "mine"]`), so the exit test's menu route reaches the command through the list.

Other changes:
- `shell_ui_mod.rs`: `ShellUiMod::register_ui` calls `register_builtin_tree` in place of its `PLACEMENTS` table, then registers the toolbar and views as now.
- `builtin_tree.rs`: one const table per menu, in menu order, of `(MenuSection, &[Placement])` where `enum Placement { Command(&'static str), Tool(&'static str) }`, using the id constants where they are defined (`seamwright_cmd::builtin`, `seamwright_cmd::builtin::pattern`, `crate::canvas`, `crate::shell_mod`).
- Titles added as `Text` rows (doc comment, variant, key) with their `en.json` lines, here because this task first draws them (a `Text` variant nothing reads fails clippy as dead code): `MenuPiece` `menu.piece` "Piece", `MenuDraft` `menu.draft` "Draft", `MenuHelp` `menu.help` "Help", `MenuShow` `menu.show` "Show", `MenuSnapping` `menu.snapping` "Snapping", `MenuNewPiece` `menu.new_piece` "New Piece", `MenuInternal` `menu.internal` "Internal", `MenuNudge` `menu.nudge` "Nudge", `MenuWalk` `menu.walk` "Walk", `MenuGuides` `menu.guides` "Guides".
- `canvas/mod.rs`: `CanvasUiMod::register_ui` registers its two views only; `EDIT_ORDER`, `MENU_ORDER` and the `Menu` import go; the `SIMPLE_COMMANDS` doc comment stops saying it is the View menu's order.

- [ ] **Step 1: Write the failing tests.** In `src/seamwright-ui/src/menu_skeleton/tests.rs`:

```rust
#[test]
fn the_bar_order_is_file_edit_view_tools_piece_draft_window_help() {
    let order: Vec<Menu> = MENUS.iter().map(|spec| spec.menu).collect();
    assert_eq!(order, [Menu::File, Menu::Edit, Menu::View, Menu::Tools, Menu::Piece, Menu::Draft, Menu::Window, Menu::Help]);
}

#[test]
fn every_named_section_is_placeable_once_and_every_placeable_section_is_named() {
    let named: Vec<&str> = /* every SectionSpec id in MENUS, submenus included */;
    let unique: BTreeSet<&str> = named.iter().copied().collect();
    assert_eq!(named.len(), unique.len());
    let placeable: BTreeSet<&str> = PLACEABLE.iter().map(|s| s.id()).collect();
    assert_eq!(unique, placeable);
}

#[test]
fn no_submenu_holds_a_submenu() {
    // for every Slot::Submenu in MENUS: no section of it holds a Slot::Submenu
    assert!(nested.is_empty(), "{nested:?}");
}
```

In `src/seamwright-ui/src/app/tests/menus.rs`, a helper `texts(entries: &[MenuEntry]) -> Vec<String>` gives each entry's text, a submenu's label, and `"---"` for a separator:

```rust
#[test]
fn the_bar_holds_eight_menus_in_order() {
    let shell = Shell::start();
    let titles = ["File", "Edit", "View", "Tools", "Piece", "Draft", "Window", "Help"];
    let edges: Vec<f32> = titles.iter().map(|title| shell.right_edge_of(title)).collect();
    assert!(edges.windows(2).all(|pair| pair[0] < pair[1]), "{edges:?}");
}

#[test]
fn copy_paste_delete_and_select_all_are_one_level_deep_in_edit() {
    let shell = Shell::start();
    for (id, label) in [("pattern.copy", "Copy"), ("pattern.paste", "Paste"),
                        ("pattern.mirror_paste", "Mirror Paste"), ("pattern.delete", "Delete"),
                        ("pattern.select_all_pieces", "Select All Pieces")] {
        assert_eq!(shell.menu_path(id), ["Edit", label]);
    }
}

#[test]
fn every_built_in_command_and_tool_has_a_place() {
    // over shell.app().session().registry(), namespaces seamwright, shell, canvas, pattern:
    // each command that is not internal: ui_registry().is_placed(id), or id is shell.use_layout,
    // or id is a panel show-or-hide command (shell_mod::toggle_panel_command); each tool:
    // ui_registry().is_tool_placed(id)
    assert!(placed_or_listed, "{id}");
}

#[test]
fn only_the_test_mod_has_an_automatic_submenu() {
    let entries = Shell::start().app().menu_entries(Menu::Tools);
    // the labels of the Groups after the last Separator
    assert_eq!(automatic, ["pad"]);
}

#[test]
fn menus_have_no_stray_separators_and_no_nested_submenus() {
    // for each of the eight menus: first and last entries are not Separator, no two
    // Separators are adjacent, and no Group holds a Group; the same inside each Group
}

#[test]
fn the_file_menu_draws_no_separator_for_its_empty_sections() {
    let entries = Shell::start().app().menu_entries(Menu::File);
    assert_eq!(texts(&entries), ["New", "Open…", "Open Recent", "---", "Save", "Save As…", "---", "Close", "---", "Quit"]);
}

#[test]
fn menu_text_equals_palette_text_for_every_command_but_the_panel_entries() {
    // each placed command that is not internal, not shell.use_layout, not a panel show-or-hide command:
    assert_eq!(shell.menu_path(&id).last().unwrap(), &shell.palette_label(&id), "{id}");
}

#[test]
fn a_mod_entry_placed_in_a_submenu_section_follows_the_built_ins() {
    // a UiMod Placer (namespace "placer") placing pad.add_note in sections::SNAP_TARGETS
    let shell = Shell::start_owned(|config| config.with_ui_mod(Box::new(Placer)));
    assert_eq!(shell.menu_path("pad.add_note"), ["View", "Snapping", "Add Note"]);
    // the Item texts before the first Separator inside the Snapping Group of View:
    assert_eq!(first_section, ["Snap to Pattern", "Snap to Grid", "Snap to Guides", "Smart Guides", "Add Note"]);
    // and the pad Group of Tools no longer lists Add Note
}

#[test]
fn the_saved_layouts_are_the_menu_route_of_use_layout() {
    // run shell.save_layout with the name "mine"
    assert_eq!(shell.menu_path("shell.use_layout"), ["Window", "Layouts", "mine"]);
}
```

Update these existing tests in `menus.rs`: `the_file_menu_lists_the_document_commands` checks all eight titles; `tools_and_unplaced_commands_appear_under_tools`, `starting_a_tool_from_the_tools_menu_makes_it_active` and `a_tool_that_cannot_start_reports_in_the_status_bar` reach Stamp through `Tools` then `pad`.

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui menu_skeleton::tests` and `cargo test -p seamwright-ui app::tests::menus`. Expected: compile errors for `menu_skeleton` and `menu_entries`.
- [ ] **Step 3: Implement** the skeleton, the built-in table, the `menu.rs` rules, the `shell_ui_mod.rs` and `canvas/mod.rs` changes and the two test accessors.
- [ ] **Step 4: Update the tests that open moved entries by hand:**
  - `layouts.rs`: the View-menu test becomes "Window lists Layouts and Focus Next Panel; Window > Layouts lists Save Layout… and Reset Layout and not Use Layout…; View > Panels lists Show or Hide Notes and Show or Hide Properties"; the two layout-list tests open `Window` then `Layouts`.
  - `accessibility.rs` `surfaces()`: View menu sign `has_in_menu("Zoom In")`; Tools menu sign `has_in_menu("Select Pieces")`; "View, Layouts" becomes "Window, Layouts"; the Save Layout prompt opens through `Window`, `Layouts`, `Save Layout…`; the Stamp tool and `start_stamp` go through `Tools`, `pad`, `Stamp`; add surfaces "Piece menu" (sign "Move…"), "Draft menu" ("Add Point…"), "Help menu" (`has_in_menu("Command Palette…")`), "View, Show" ("Show Grid"), "View, Snapping" ("Snap to Grid"), "Tools, Walk" ("Walk Forward"), "Tools, pad" ("Stamp"), "Piece, New Piece" ("New Rectangle Piece…"), "Piece, Internal" ("Add Internal Rectangle…"), "Piece, Nudge" ("Nudge Left"), "Draft, Guides" ("Add Guide…").
  - `invoke/tests.rs` and `shortcuts/tests.rs`: every `View` then `Save Layout…` becomes `Window`, `Layouts`, `Save Layout…`.
  - `tool_bar/tests.rs`: `Tools` then `Stamp` becomes `Tools`, `pad`, `Stamp`.
- [ ] **Step 5: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass, the exit tests (`app::tests::exit`) included.
- [ ] **Step 6: Lint.** Run both clippy forms for `seamwright-ui`. Expected: no warnings.
- [ ] **Step 7: Report the "…" labels.** Read each placed command whose label ends in "…" against whether `ShellApp::invoke` would open a prompt for it (a parameter without a default, a `suggest` function, or a `prompt` function that returns a layout), and each label without "…" against the same test. List every mismatch (id, label, what invoke does) in the task report. Change no label: label edits belong to the command owners and the design keeps the registered labels.
- [ ] **Step 8: Commit.** Run `pnpm gate:commit`, then commit with the message "Build the menus from a fixed skeleton and one built-in tree".

---

### Task 4: Reasons for the seven guarded commands

The user asked for disabled menu entries that say why. This task delivers the reasons: the seven commands that can be disabled today declare the message that explains it.

**Files:**
- Modify: `src/seamwright-cmd/src/builtin/document.rs`; test `src/seamwright-cmd/src/builtin/document/tests.rs`
- Modify: `src/seamwright-ui/src/shell_mod.rs`; test `src/seamwright-ui/src/shell_mod/tests.rs`
- Modify: `src/seamwright-ui/strings/en.json`

**Interfaces:**
- Consumes (Task 1): `CommandDef::with_enabled_because(self, enabled, reason: QualifiedName) -> CommandDef`, `Session::disabled_reason(&self, &CommandId) -> Option<Message>`.
- Produces: registered messages (`Registrar::message(MessageDef { key, english })`), each with its `en.json` line `"message.<key>"`:

| Key | English | Used by |
|---|---|---|
| `seamwright.no_document` | `No document is open.` | `seamwright.save`, `seamwright.save_as`, `seamwright.close` (predicate `has_active`) |
| `seamwright.nothing_to_undo` | `Nothing to undo.` | `seamwright.undo` |
| `seamwright.nothing_to_redo` | `Nothing to redo.` | `seamwright.redo` |
| `shell.no_other_document` | `No other document is open.` | `shell.next_document`, `shell.previous_document` (predicate `has_other_document`) |

The predicates stay as they are; only `with_enabled` becomes `with_enabled_because` on these seven. `seamwright.set_param` keeps `with_enabled`.

- [ ] **Step 1: Write the failing tests.** `reason_key(session, id) -> Option<String>` is `session.disabled_reason(&CommandId::parse(id).unwrap()).map(|m| m.key().to_string())`.

```rust
// src/seamwright-cmd/src/builtin/document/tests.rs
#[test]
fn save_save_as_and_close_say_no_document_is_open() {
    let registry = Arc::new(builtin_registry().unwrap());
    let session = Session::new(registry.clone());
    for id in [CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE] {
        assert_eq!(reason_key(&session, id).as_deref(), Some("seamwright.no_document"), "{id}");
    }
    let key = QualifiedName::parse("seamwright.no_document").unwrap();
    assert_eq!(registry.message(&key).unwrap().english, "No document is open.");
}

#[test]
fn undo_and_redo_say_there_is_nothing_to_undo_or_redo() {
    // a session with one new document and no edits
    assert_eq!(reason_key(&session, CMD_UNDO).as_deref(), Some("seamwright.nothing_to_undo"));
    assert_eq!(reason_key(&session, CMD_REDO).as_deref(), Some("seamwright.nothing_to_redo"));
    // after one run that adds an object: reason_key(undo) is None; after undo: reason_key(redo) is None
}

// src/seamwright-ui/src/shell_mod/tests.rs
#[test]
fn next_and_previous_document_say_no_other_document_is_open() {
    let (session, _) = shell_session();   // one document open
    for id in [CMD_NEXT_DOCUMENT, CMD_PREVIOUS_DOCUMENT] {
        let key = session.disabled_reason(&CommandId::parse(id).unwrap()).map(|m| m.key().to_string());
        assert_eq!(key.as_deref(), Some("shell.no_other_document"), "{id}");
    }
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-cmd builtin::document::tests` and `cargo test -p seamwright-ui shell_mod::tests`. Expected: the new tests fail (no reason declared).
- [ ] **Step 3: Implement** the reasons and messages, and add the four `en.json` lines.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-cmd` and `cargo test -p seamwright-ui`. Expected: all pass, `strings::tests` included.
- [ ] **Step 5: Lint** both crates with both clippy forms. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit`, then commit with the message "Say why Save, Close, Undo, Redo and the document switches are off".

---

### Task 5: Checks on the canvas commands

The user asked for menu entries that show whether they are on. This task delivers the state for the twenty canvas commands that have one: thirteen setting toggles, five modes and two walk toggles. It also makes the canvas ask for one more frame after it applies a request, so a mark drawn before the canvas in the same frame is redrawn.

**Files:**
- Modify: `src/seamwright-ui/src/canvas/mod.rs`, `src/seamwright-ui/src/canvas/shared.rs`, `src/seamwright-ui/src/canvas/walk.rs`, `src/seamwright-ui/src/canvas/view.rs`
- Test: create `src/seamwright-ui/src/canvas/tests/checks.rs`; add `mod checks;` to `src/seamwright-ui/src/canvas/tests/mod.rs`

**Interfaces:**
- Consumes (Task 1): `CheckKind`, `CommandDef::with_checked`, `Session::check_state`.
- Produces:

```rust
// src/seamwright-ui/src/canvas/shared.rs: two new CanvasStatus fields
pub(crate) walk_reverse: bool,   // the walk runs against the moving outline's path direction
pub(crate) walk_mirror: bool,    // the walking piece is reflected
// src/seamwright-ui/src/canvas/walk.rs
pub(super) fn reverse(&self) -> bool;
pub(super) fn mirror(&self) -> bool;
```

The checks (each closure clones the `CanvasShared` the command already holds and reads it on each call):

| Commands | Kind | On when |
|---|---|---|
| `canvas.toggle_grid`, `toggle_grid_auto`, `toggle_rulers`, `toggle_guides`, `toggle_names`, `toggle_lengths`, `toggle_reference_outline`, `toggle_autopan`, `toggle_lasso`, `toggle_snap`, `toggle_grid_snap`, `toggle_smart_guides`, `toggle_guide_snap` | `Toggle` | the `CanvasSettings` field `show_grid`, `grid_auto`, `show_rulers`, `show_guides`, `show_names`, `show_lengths`, `show_reference_outline`, `autopan`, `lasso`, `snap_geometry`, `snap_grid`, `smart_guides`, `snap_guides`, in that order, from `CanvasShared::settings()` |
| `canvas.mode_pieces`, `mode_points`, `mode_curvature`, `mode_measure`, `mode_walk` | `Choice` | `session.active_tool().is_none()` and `CanvasShared::status()` reports the command's mode (the tool strip's rule in `CanvasView`: selected when no tool runs and the mode matches) |
| `canvas.walk_reverse`, `canvas.walk_mirror` | `Toggle` | `CanvasShared::status()` reports `walk_reverse`, `walk_mirror`; false before the first frame |

`CanvasView` fills the two status fields from its `WalkState` when it sets the status, and calls `ui.ctx().request_repaint()` in any frame in which it took at least one request from `CanvasShared::take_requests`.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-ui/src/canvas/tests/checks.rs`. A table `TOGGLES: [(&str, fn(&CanvasSettings) -> bool); 13]` pairs each toggle id with its field; `MODES` lists the five mode ids; `check(shell, id)` is `shell.app().session().check_state(&CommandId::parse(id).unwrap())`.

```rust
#[test]
fn each_canvas_toggle_reports_its_setting() {
    for (id, field) in TOGGLES {
        let mut shell = Shell::start();
        let before = field(&shell.app().canvas_settings());
        assert_eq!(check(&shell, id), Some((CheckKind::Toggle, before)), "{id}");
        shell.run_command(id);
        assert_eq!(check(&shell, id), Some((CheckKind::Toggle, !before)), "{id}");
    }
}

#[test]
fn the_mode_commands_mark_the_current_mode_only() {
    let mut shell = Shell::start();
    shell.run_command("canvas.mode_points");
    for id in MODES {
        assert_eq!(check(&shell, id), Some((CheckKind::Choice, id == "canvas.mode_points")), "{id}");
    }
}

#[test]
fn no_mode_is_marked_while_a_tool_runs() {
    let mut shell = Shell::start();
    shell.start_tool("pattern.polygon");
    for id in MODES { assert_eq!(check(&shell, id), Some((CheckKind::Choice, false)), "{id}"); }
}

#[test]
fn the_walk_toggles_report_the_walk_choices() {
    let mut shell = Shell::start();
    assert_eq!(check(&shell, "canvas.walk_reverse"), Some((CheckKind::Toggle, false)));
    shell.run_command("canvas.walk_reverse");
    shell.run_command("canvas.walk_mirror");
    assert_eq!(check(&shell, "canvas.walk_reverse"), Some((CheckKind::Toggle, true)));
    assert_eq!(check(&shell, "canvas.walk_mirror"), Some((CheckKind::Toggle, true)));
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui canvas::tests::checks`. Expected: every check is `None`.
- [ ] **Step 3: Implement** the checks, the two status fields, the two `WalkState` readers and the repaint request.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass.
- [ ] **Step 5: Lint** with both clippy forms. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit`, then commit with the message "Give the canvas toggles, modes and walk choices a check state".

---

### Task 6: Marks, reasons and the held-open View menu

The user asked for menus whose entries show their state and say why they are off. This task delivers the drawing: check boxes and radio marks in the menus, the reason on a disabled entry, the panel entries named after their panels, View held open while toggles are changed, and the reason in the status line when a disabled command is run from a shortcut or the palette.

**Files:**
- Modify: `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/panel_context.rs`, `src/seamwright-ui/src/canvas/view.rs` (context menu drawer only), `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/fixtures.rs`
- Test: `src/seamwright-ui/src/app/tests/menus.rs`; update `src/seamwright-ui/src/app/tests/layouts.rs`, `src/seamwright-ui/src/app/tests/accessibility.rs`, `src/seamwright-ui/src/app/tests/exit_cases/mod.rs`, `src/seamwright-ui/src/palette/tests.rs`

**Interfaces:**
- Consumes: Task 1 (`CheckKind`, `Session::check_state`, `Session::disabled_reason`), Task 3 (`MenuSpec`, `MenuEntry`, `ShellApp::menu_entries`), Task 4 (registered reasons), Task 5 (the canvas checks).
- Produces:

```rust
// src/seamwright-ui/src/menu.rs
pub(crate) struct EntryLook<'a> {
    pub(crate) text: &'a str,
    pub(crate) shortcut: Option<&'a str>,
    pub(crate) enabled: bool,
    pub(crate) check: Option<(CheckKind, bool)>,
    pub(crate) reason: Option<&'a str>,   // shown as the hover text while disabled
    pub(crate) gutter: bool,              // a plain entry in a list that has marks keeps the mark's width free
}
pub(crate) fn entry(ui: &mut egui::Ui, look: &EntryLook<'_>) -> bool;   // replaces entry(ui, text, shortcut, enabled)
// MenuEntry::Item gains two fields
check: Option<(CheckKind, bool)>,
reason: Option<String>,
// MenuBar gains one field
pub(crate) visible: &'a [PanelId],   // the panels not hidden, from Dock::visible_panels
// src/seamwright-ui/src/menu_skeleton.rs: MenuSpec gains
pub(crate) keep_open: bool,          // true for View only
// src/seamwright-ui/src/fixtures.rs, on Shell (cfg(test))
pub(crate) fn close_menus(&mut self);  // presses Escape while an interactive node lies in an open menu
```

New `Text`: `StatusUnavailableBecause`, key `status.unavailable_because`, English `{command} is not available now: {reason}`.

Rules:
- `entry` draws a `Toggle` check as `egui::Checkbox` and a `Choice` check as `egui::RadioButton`, each built from atoms: the text, `Atom::grow()`, then the shortcut as weak text, as `Button::shortcut_text` does; a plain entry is the current button, with a leading space of the mark's width when `gutter` is set. Every kind keeps `accessible_name(text)` and the keyboard shortcut on its accessibility node. A disabled entry is `add_enabled(false, …)` with `on_disabled_hover_text(reason)` when it has a reason.
- `MenuBar` fills `check` from `Session::check_state` for command entries and, for tool entries, `(Choice, session.active_tool() == Some(tool))`. It fills `reason` from `Session::disabled_reason` rendered by `Strings::message`. `gutter` is set for every plain entry of a list (one menu level, or one submenu) in which any entry has a check.
- View > Panels: each entry's text is the panel's name (`Strings::panel_label`), its check `(Toggle, visible.contains(panel))`. The palette and the tab menus keep "Show or Hide {panel}" (`labels::command_text`).
- A menu whose spec has `keep_open` opens with `egui::containers::menu::MenuButton` configured by `MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside)`; the others keep `ui.menu_button`. In every menu, a click on an entry without a check calls `ui.close()` (read: egui 0.37 `containers/menu.rs`, a submenu closes its parent when its popup's close was called); a click on a check entry does not.
- `PanelContext::command_menu_item` draws through the new `entry` with the command's check and reason. `CanvasView::context_menu` draws its Lock and Unlock entries through `entry` (plain, enabled, no check) in place of `ui.button`.
- `ShellApp`: `MenuBar` gets `visible` from `self.dock.visible_panels()` in `draw`, `menu_path` and `menu_entries`; `frame` calls `ctx.request_repaint()` when the bar or toolbar returned at least one action; `invoke`, for a disabled command with a reason, sets the status to `StatusUnavailableBecause` with `command` and `reason`, and otherwise keeps `StatusUnavailable`.
- `exit_cases/mod.rs` `click_menu` and `Shell::click_menu_entry` call `close_menus` first, so a menu held open by an earlier toggle does not swallow the next title click.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-ui/src/app/tests/menus.rs`. `TOGGLE_ENTRIES` is a table of (label, path to open, settings field): "Pan at Edges While Dragging" `["View"]` `autopan`; "Show Grid" `show_grid`, "Grid Follows Zoom" `grid_auto`, "Show Rulers" `show_rulers`, "Show Guides" `show_guides`, "Show Piece Names" `show_names`, "Show Segment Lengths" `show_lengths`, "Show Original Outline While Editing" `show_reference_outline`, all under `["View", "Show"]`; "Snap to Pattern" `snap_geometry`, "Snap to Grid" `snap_grid`, "Snap to Guides" `snap_guides`, "Smart Guides" `smart_guides`, under `["View", "Snapping"]`; "Lasso Selection" `["Tools"]` `lasso`. `open(shell, path)` calls `close_menus` and then clicks each label; `reason_of(entries, text)` finds the `Item` with that text, submenus included, and returns its `reason`.

```rust
#[test]
fn every_canvas_toggle_mark_follows_its_setting_after_a_click() {
    for (label, path, field) in TOGGLE_ENTRIES {
        let mut shell = Shell::start();
        open(&mut shell, path);
        let before = field(&shell.app().canvas_settings());
        assert_eq!(shell.is_checked(label), Some(before), "{label}");
        shell.click(label);
        if !shell.has_in_menu(label) { open(&mut shell, path); }
        assert_eq!(field(&shell.app().canvas_settings()), !before, "{label}");
        assert_eq!(shell.is_checked(label), Some(!before), "{label}");
    }
}

#[test]
fn the_view_menu_stays_open_after_a_toggle_and_closes_after_a_command() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Show"]);
    shell.click("Show Grid");
    assert!(shell.has_in_menu("Show Rulers"));
    shell.click("Grid Spacing…");
    assert!(!shell.has_in_menu("Show Rulers"));
    assert!(shell.prompt_open());
}

#[test]
fn escape_closes_a_held_open_menu() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Show"]);
    shell.click("Show Grid");
    shell.press("Escape");
    assert!(!shell.has_in_menu("Show Rulers"));
}

#[test]
fn another_menu_title_opens_its_menu_while_view_is_held_open() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Show"]);
    shell.click("Show Grid");
    shell.click("Edit");
    assert!(shell.has_in_menu("Copy"));
    assert!(!shell.has_in_menu("Zoom In"));
}

#[test]
fn the_radio_mark_follows_the_mode_and_the_running_tool() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools"]);
    shell.click("Edit Points");
    open(&mut shell, &["Tools"]);
    assert_eq!(shell.is_checked("Edit Points"), Some(true));
    assert_eq!(shell.is_checked("Select Pieces"), Some(false));
    shell.click("Polygon Piece");
    open(&mut shell, &["Tools"]);
    assert_eq!(shell.is_checked("Polygon Piece"), Some(true));
    assert_eq!(shell.is_checked("Edit Points"), Some(false));
}

#[test]
fn paste_here_takes_the_radio_mark_while_it_runs() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, dvec2(100.0, 50.0));
    shell.select(&[piece]);
    shell.run_command("pattern.copy");
    open(&mut shell, &["Edit"]);
    shell.click("Paste Here");
    open(&mut shell, &["Edit"]);
    assert_eq!(shell.is_checked("Paste Here"), Some(true));
}

#[test]
fn a_running_mod_tool_takes_the_radio_mark_in_its_submenu() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools", "pad"]);
    shell.click("Stamp");
    open(&mut shell, &["Tools", "pad"]);
    assert_eq!(shell.is_checked("Stamp"), Some(true));
    assert_eq!(shell.is_checked("Select Pieces"), Some(false));
}

#[test]
fn the_walk_toggle_marks_follow_the_walk_choices() {
    let mut shell = Shell::start();
    open(&mut shell, &["Tools", "Walk"]);
    assert_eq!(shell.is_checked("Reverse Walk Direction"), Some(false));
    shell.click("Reverse Walk Direction");
    open(&mut shell, &["Tools", "Walk"]);
    assert_eq!(shell.is_checked("Reverse Walk Direction"), Some(true));
}

#[test]
fn panel_entries_are_named_after_their_panels_and_follow_hide_and_show() {
    let mut shell = Shell::start();
    open(&mut shell, &["View", "Panels"]);
    assert_eq!(shell.is_checked("Notes"), Some(true));
    shell.click("Notes");
    assert_eq!(shell.is_checked("Notes"), Some(false));
    assert!(!shell.app().visible_panels().contains(&PanelId::parse("pad.notes").unwrap()));
}

#[test]
fn a_disabled_entry_carries_its_reason() {
    let shell = Shell::start();
    assert_eq!(reason_of(&shell.app().menu_entries(Menu::Edit), "Undo").as_deref(), Some("Nothing to undo."));
}

#[test]
fn save_save_as_and_close_carry_their_reason_with_no_document_open() {
    let mut shell = Shell::start();
    shell.run("seamwright.close", ParamValues::new());
    let file = shell.app().menu_entries(Menu::File);
    for label in ["Save", "Save As…", "Close"] {
        assert_eq!(reason_of(&file, label).as_deref(), Some("No document is open."), "{label}");
    }
}

#[test]
fn a_disabled_command_run_by_its_shortcut_reports_its_reason() {
    let mut shell = Shell::start();
    shell.press("Mod+Z");
    assert_eq!(shell.status(), "Undo is not available now: Nothing to undo.");
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui app::tests::menus`. Expected: `is_checked` returns `None` for the menu entries, and the reason tests fail.
- [ ] **Step 3: Implement** the Interfaces block and the rules above, and add the `Text` row and its `en.json` line.
- [ ] **Step 4: Update the tests that read the old text:** `palette/tests.rs` expects `"Undo is not available now: Nothing to undo."`; `layouts.rs` reads the Panels entries as `Notes` and `Properties`; `accessibility.rs` "View, Panels" sign is `has_in_menu("Properties")`; `exit_cases/mod.rs` `click_menu` calls `shell.close_menus()` before its first click.
- [ ] **Step 5: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass, the exit tests included.
- [ ] **Step 6: Lint** with both clippy forms. Expected: no warnings.
- [ ] **Step 7: Commit.** Run `pnpm gate:commit`, then commit with the message "Show check and radio marks and disabled reasons in the menus, and keep View open for toggles".

---

### Task 7: The open-document list in Window

The user asked for Window to list the open documents, with one new internal command so each entry is a run of a command (design section 6, answer 4). This task delivers the command, the list, and the check on the active document.

**Files:**
- Modify: `src/seamwright-ui/src/shell_mod.rs`; test `src/seamwright-ui/src/shell_mod/tests.rs`
- Modify: `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/menu.rs`, `src/seamwright-ui/src/menu_skeleton.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Test: `src/seamwright-ui/src/app/tests/menus.rs`

**Interfaces:**
- Consumes: Task 3 (`DynamicList`, `SectionSpec` for `window.documents`), Task 6 (`EntryLook`, `entry`, the check drawing).
- Produces:

```rust
// src/seamwright-ui/src/shell_mod.rs
pub(crate) const CMD_ACTIVATE_DOCUMENT: &str = "shell.activate_document";  // internal, label "Activate Document"
pub(crate) const PARAM_DOCUMENT_POSITION: &str = "position";             // ParamType::Int { min: 0, max: i64::from(u32::MAX) }, no default, label "Position"
ShellRequest::ActivateDocument(usize)   // the position, from 0, in Session::documents order
// src/seamwright-ui/src/menu_skeleton.rs
DynamicList::Documents                  // window.documents slots become [Placed, Dynamic(Documents)]
// src/seamwright-ui/src/menu.rs
MenuEntry::Document { position: usize, text: String, active: bool }
pub(crate) fn activate_document_effect(position: usize) -> PanelEffect;   // PanelEffect::Run of CMD_ACTIVATE_DOCUMENT with Value::Int(position)
```

New `Text`: `MenuDocumentEntry`, key `menu.document_entry`, English `{index}. {title}`, where `index` counts from 1 and `title` is `status::file_title` of the document's path ("Untitled" for a new one). New `en.json` lines: `"command.shell.activate_document": "Activate Document"` and `"param.command.shell.activate_document.position": "Position"` (follow the key form the other parameter lines in `en.json` use).

Rules: one `Document` entry per open document in `Session::documents` order, drawn as a check entry (`Toggle`, on for `Session::active`); a click pushes `activate_document_effect(position)` and the menu closes (Window does not hold open). `ShellApp::handle` answers `ActivateDocument(position)` by making `session.documents().nth(position)` active when there is one. The command is internal, so it is in no menu, palette or keymap editor and needs no exit-case row; update `shell_commands_and_panels_register_through_the_shell_mod` if it lists the shell's commands.

- [ ] **Step 1: Write the failing tests.**

```rust
// src/seamwright-ui/src/shell_mod/tests.rs
#[test]
fn activate_document_is_internal_and_posts_its_position() {
    let (mut session, bus) = shell_session();
    let id = CommandId::parse(CMD_ACTIVATE_DOCUMENT).unwrap();
    assert!(session.registry().command(&id).unwrap().internal);
    let params = ParamValues::from([(ParamName::new("position").unwrap(), Value::Int(1))]);
    session.run(&id, &params, None).unwrap();
    assert_eq!(bus.drain(), [ShellRequest::ActivateDocument(1)]);
}

// src/seamwright-ui/src/app/tests/menus.rs
#[test]
fn the_window_menu_lists_the_open_documents_and_marks_the_active_one() {
    let mut shell = Shell::start();
    shell.run("seamwright.new", ParamValues::new());
    shell.click("Window");
    assert_eq!(shell.is_checked("1. Untitled"), Some(false));
    assert_eq!(shell.is_checked("2. Untitled"), Some(true));
}

#[test]
fn choosing_a_document_in_the_window_menu_makes_it_active() {
    let mut shell = Shell::start();
    let first = shell.app().session().active().unwrap();
    shell.run("seamwright.new", ParamValues::new());
    shell.click("Window");
    shell.click("1. Untitled");
    assert_eq!(shell.app().session().active(), Some(first));
}

#[test]
fn with_no_document_open_the_window_menu_lists_none() {
    let mut shell = Shell::start();
    shell.run("seamwright.close", ParamValues::new());
    shell.click("Window");
    assert!(shell.has_in_menu("Next Document"));
    assert!(!shell.has("1. Untitled"));
}

#[test]
fn the_document_list_follows_a_closed_document() {
    // three documents open (two seamwright.new runs); note the third's handle; make the second
    // active through the menu ("2. Untitled") and close it with discard true
    shell.click("Window");
    assert!(shell.has("1. Untitled") && shell.has("2. Untitled") && !shell.has("3. Untitled"));
    shell.click("2. Untitled");
    assert_eq!(shell.app().session().active(), Some(third));
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p seamwright-ui shell_mod::tests` then `cargo test -p seamwright-ui app::tests::menus`. Expected: compile error for `CMD_ACTIVATE_DOCUMENT`, then the menu tests fail.
- [ ] **Step 3: Implement** the Interfaces block and the rules above.
- [ ] **Step 4: Run the tests.** Run: `cargo test -p seamwright-ui`. Expected: all pass, `strings::tests` and the menu hygiene test included.
- [ ] **Step 5: Lint** with both clippy forms. Expected: no warnings.
- [ ] **Step 6: Commit.** Run `pnpm gate:commit`, then commit with the message "List the open documents in the Window menu".

---

### Task 8: Menu size in a small window

The user asked for menus that are short and easy to scan. This task delivers the design's size test: no menu or submenu spills into columns at 800 by 600, and the bar of eight titles fits 800 pixels.

**Files:**
- Modify: `src/seamwright-ui/src/fixtures.rs` (one fixture)
- Create: `src/seamwright-ui/src/app/tests/menu_size.rs`; add `mod menu_size;` to `src/seamwright-ui/src/app/tests/mod.rs`

**Interfaces:**
- Consumes: Task 3 (`ShellApp::menu_entries`, `MenuEntry::Group`, `MENUS`), Task 6 (`Shell::close_menus`).
- Produces:

```rust
// src/seamwright-ui/src/fixtures.rs, on Shell
/// For each accessibility node of role Menu, the number of distinct left edges (whole points)
/// among the interactive nodes whose nearest Menu ancestor is that node, in tree order.
pub(crate) fn open_menu_columns(&self) -> Vec<usize>;
```

The fixture shell always carries the test mod `PadMod`, which adds one Tools submenu and one Panels entry, so the test runs on the shipped menus plus those rows.

- [ ] **Step 1: Write the tests** in `menu_size.rs`. `every_menu_and_submenu_path(shell)` gives `[title]` for each of the eight menus and `[title, label]` for each `Group` at the top level of `menu_entries(menu)`.

```rust
#[test]
fn no_menu_or_submenu_spills_into_columns_in_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(800.0, 600.0);
    for path in every_menu_and_submenu_path(&shell) {
        shell.close_menus();
        for label in &path { shell.click(label); }
        let columns = shell.open_menu_columns();
        assert!(!columns.is_empty() && columns.iter().all(|count| *count == 1), "{path:?}: {columns:?}");
    }
}

#[test]
fn the_menu_bar_fits_a_small_window() {
    let mut shell = Shell::start();
    shell.resize(800.0, 600.0);
    assert!(shell.right_edge_of("Help") <= 800.0);
}
```

- [ ] **Step 2: Check the size test can fail.** Temporarily lower the window height to 200 in the first test and run `cargo test -p seamwright-ui app::tests::menu_size`. Expected: FAIL naming a menu with a column count above 1. Restore 600.
- [ ] **Step 3: Run the tests.** Run: `cargo test -p seamwright-ui app::tests::menu_size`. Expected: PASS. A failure here is a menu that is too long: report it and stop, since shortening a menu changes the approved tree.
- [ ] **Step 4: Lint** with both clippy forms. Expected: no warnings.
- [ ] **Step 5: Commit.** Run `pnpm gate:commit`, then commit with the message "Test that every menu fits a small window in one column".

---

### Task 9: Visual check, skills and tracking documents

The user asked for the menus to be rebuilt as designed; the project's rules finish every plan by recording the change in the codebase skills and the tracking documents. This task delivers the visual check the design asks for, the skill updates, the tracking documents, and the final gate.

**Files:**
- Modify: `.claude/skills/seamwright-codebase-ui/SKILL.md`; create `.claude/skills/seamwright-codebase-ui/references/menus.md`; other files in `.claude/skills/seamwright-codebase-ui/references/` only to receive moved text
- Modify: `.claude/skills/seamwright-codebase-cmd/SKILL.md`
- Modify: `.claude/skills/seamwright-codebase-pattern/references/canvas.md`
- Modify: `docs/OPEN_BUGS.md`, `docs/CLOSED_BUGS.md`, `docs/HISTORY.md`, `docs/POST_WORK_FINDINGS.md`
- Scratch (never committed): `debug/dumps/menus/`

**Interfaces:**
- Consumes: the merged result of Tasks 1 to 8; the "…" label report from Task 3 (the controller passes it in this task's brief).
- Produces: documentation only.

- [ ] **Step 1: Visual check (controller).** Build with `cargo build --release`, run the program, and capture the window with every menu and submenu open, at 1280 by 800 and at 800 by 600, into `debug/dumps/menus/`. Read each picture and check: check and radio marks are visible and not colour alone; labels of plain and marked entries line up; shortcuts sit at the right edge; separators show; nothing is clipped or split into columns; all eight titles fit the bar. If the window cannot be captured, stop and ask the user to look. If a picture shows a defect, stop and report it with the picture's path. Recycle `debug/dumps/menus/` with `trash` when the check passes.
- [ ] **Step 2: Update `seamwright-codebase-ui`.** Measure `SKILL.md` first (`(Get-Content -Raw .claude/skills/seamwright-codebase-ui/SKILL.md).Length`; it was 19,894 characters). Write `references/menus.md`: the skeleton and section ids (`sections`, `menu_skeleton`), placement order (`shell` first, then by namespace), `menu_item` and `tool_item`, the built-in tree table (`builtin_tree.rs`), the automatic Tools submenus, the shell-owned lists (recent, panels by name with checks, layouts as the route of `shell.use_layout`, open documents through the internal `shell.activate_document`), the entry drawer (`EntryLook`, check, radio, gutter, reason), View held open (`keep_open`; non-check clicks close), the repaint after a menu action, the status text with a reason, and the fixtures `close_menus` and `open_menu_columns`. In `SKILL.md`: add a Routing row for menus; rewrite the Registration seam's menu sentences to point to it; extend the first Invariant's list with the open-document entry; add `sections`, `menu_skeleton` and `builtin_tree` to "Files by subject"; add `menu_skeleton` to the test-file list and `menu_size` to the whole-window test modules. Keep `SKILL.md` under 20,000 characters by moving whole bullets, unchanged, to the reference file of their subject, with a pointer left behind; cut nothing. Measure again and put both numbers in the report.
- [ ] **Step 3: Update `seamwright-codebase-cmd`.** Add the check and the reason to the seams (`CheckKind`, `CheckedFn`, `with_checked`, `with_enabled_because`, `Session::check_state`, `Session::disabled_reason`; `with_enabled` leaves the reason alone; the reasons of Save, Save As, Close, Undo and Redo). Measure `SKILL.md` after the edit; it must stay under 20,000 characters.
- [ ] **Step 4: Update `seamwright-codebase-pattern` `references/canvas.md`:** the canvas commands' checks (thirteen toggles from `CanvasSettings`, the mode `Choice` rule, `CanvasStatus::walk_reverse` and `walk_mirror`), the repaint after applied requests, the context menu drawn through `menu::entry`, and the new test file `canvas/tests/checks.rs` in its fixture list.
- [ ] **Step 5: Tracking documents.** Move the `[Interface]` line about menu organisation from `docs/OPEN_BUGS.md` to `docs/CLOSED_BUGS.md` as `- [Interface] summary`. Append to `docs/HISTORY.md` a section `## <date the step runs> — Menu organisation` listing what was built (eight menus and their sections, section and tool placement, check and radio marks, disabled reasons, View held open, the Window document list) and the tests that pin it; earlier content is never edited. If Task 3 reported "…" label mismatches, add one entry to `docs/POST_WORK_FINDINGS.md` as `- Title: … Summary: … Status: …` listing them for the command owners. `docs/PLAN.md` and `docs/TODO.md` hold no menu-organisation item; leave them. Do not edit any tracking document's purpose statement.
- [ ] **Step 6: Final gates.** Run `pnpm gate:commit` and commit with the message "Record the menu organisation in the skills and tracking documents". Then run `pnpm gate:push`. Expected: every gate passes. Do not push; the controller reports to the user.

## Buddy-check directives

- Plan buddy check: declined (the design passed a builder check).
- Flagged tasks: 1, 2 — buddy check replaces the group review for each, reviewed alone on landing.
- Unflagged tasks showing risk signals: ask.
