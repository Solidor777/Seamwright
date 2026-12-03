# Menu organisation design (Seamwright, after Milestone 2)

Date: 2026-11-30. Status: owner answered section 6 (2026-11-30); awaiting approval of the whole document.
Inputs: the two audits (temp/m2b-run/menu-audit.md, menu-audit-skills.md), the owner's rulings (temp/m2b-run/user-words.md, message 29), the code as of commit 022f812, docs/PLAN.md, and the five skills named in the brief. Every code fact carries a file locator from this session's reading; "unverified" marks what I did not read or run. Nothing was run, so no statement here describes how the window looks.

## 0. In one page

- The problem: the 47 pattern commands sit in one flat automatic submenu (Tools > Pattern), Edit has no edit commands, View has about 40 unseparated entries, the modes and tools are split across two menus, no entry shows whether it is on, and a disabled entry does not say why.
- The design: bar File, Edit, View, Tools, Piece, Draft, Window, Help. Every menu is a short list of separated sections; at most one submenu level; no menu root over about 14 rows. The tree is in section 2; each of the 109 non-internal commands (107 plus 2 panel show-or-hide commands) and each of the 10 tools has exactly one place.
- The mechanism: menus are built from a fixed skeleton of named sections in the interface crate (one readable table). Built-in features and mods place commands and tools into sections through `UiRegistrar`. Checked state and the reason a command is disabled become two optional facts on the command record. Section 5 compares three ways to build it and recommends the skeleton.
- Who the menus are for (the question the owner passed to me): discovery first. Reason in 1.3.
- The owner is asked six questions (section 6); the first four change what gets built most.

## 1. Intent

### 1.1 Why

The owner pasted from the menus by hand, found no Copy or Paste buttons ("they sit under Tools > Pattern") and called the menus "poorly organized" (user-words.md, messages 26 to 28). The audits confirm it: Copy, Paste, Mirror Paste, Delete, Select All and Invert Selection are three clicks deep in an unordered 47-entry list (menu-audit.md findings 1 and 2; the 47 re-counted from the command constants in src/seamwright-cmd/src/builtin/pattern/). The roadmap adds more than a hundred commands (docs/PLAN.md, Milestones 3 to 16), so the structure has to scale, not only be tidied.

### 1.2 Goals

1. A user who does not know a command's name finds it by task within two clicks (menu, then at most one submenu).
2. The same command reads the same everywhere: one registry entry, one label, one shortcut (DUX-Consistency).
3. State is visible: an entry that is on, or the active mode or tool, shows a mark that is not colour alone (UXF-A11Y).
4. A disabled entry says why (DUX-Feedback, CTS, UXF-POL).
5. Each roadmap area has a named home, so later milestones add rows, not new organising ideas (2.12).
6. A mod places commands through the same registrar the built-ins use, with a deterministic order, and a mod that places nothing is still reachable (section 3).

### 1.3 Who the menus are for: recommendation

Recommended answer: design for discovery first, work-all-day second.

Reason:
- The verbs people repeat all day already have faster routes and keep them: single-key modes and tools (V D C M W P R E F), zoom and nudge keys, Delete, Mod+C and Mod+V, the tool strip (canvas/view.rs:93-123) and the toolbar. A menu's job for those is to teach the key: each entry shows its shortcut, computed from the live keymap (menu.rs, `shortcut()` calling labels::shortcut_text).
- What only the menus can do is list about 100 dialog commands (every label ending in "…") by task. Nobody memorises "Add Point at Intersection…"; they look for "points". That is discovery (UXF principle 6: "Power must be findable without crowding the canvas"; DUX-Discoverability: every action reachable from a menu and the palette with its shortcut shown).
- The audience arrives from other pattern programs and the product is pre-release, so first-use findability is where the current menus fail.
- Cost control replaces speed: the vital few entries stay one level deep (Hick and Pareto, UXF laws-of-ux.md:26 and :186) and nothing is deeper than one submenu.
- If the owner's own use shows menu-all-day work, the upgrade path is named and cheap: keep-open menus (4.4, built), Alt-letter access (not in egui 0.37, 7.3), Repeat Last (not built, 1.4).

### 1.4 Non-goals (this pass)

- A native macOS global menu bar (docs/TODO.md:37; owner ruling, message 29). The in-window bar stays; Preferences and Quit stay in Edit and File on every platform.
- A top-level menu for mod commands (owner ruling). Mods get a submenu in Tools (3.4).
- New commands or behaviours: Cut, Repeat Last, Revert, About, Keyboard Shortcuts, a master snapping switch, enable predicates that depend on the selection. Each is a question (6) or a stated gap. The only new built-in command this design can require is the Window document switch (Q4).
- Renaming commands, except the menu text of the panel show-or-hide entries (4.3). Label work stays with the command owners.
- Reorganising the toolbar, the tool strip, the palette or the keymaps.
- The canvas and document-area context menus beyond sharing the new entry drawer (2.13).

### 1.5 Anti-goals

- No menu-only action. Every entry stays a run of a command or tool (seamwright-codebase-ui, Invariants, first bullet).
- No hidden commands: a command that cannot run is shown disabled, not removed (HIG craft: "always show the same set of items, disabling (not hiding) unavailable ones"; REG: grey when the state is temporary, omit only when it can never apply).
- No entry in two menus, no second registry, no state kept in the menu code.
- No colour-only state and no hover-only information (UXF-A11Y, UXF-POL; the reason limit for keyboard users is stated in 4.3).
- No menu that scrolls or spills into columns at 800 by 600 with the shipped content. The column spill in menu.rs (`entries_per_column`) stays as a safety net.

## 2. The menu tree

### 2.1 Legend

- `---` separator between sections. `>` submenu. `[c]` entry that carries a check mark when on. `(r)` entry that carries the single radio mark when it is the active mode or tool. `…` the command opens a parameter prompt; a tool's name has none (owner ruling: both kept, the typed command labelled with "…").
- Shortcuts are the registered defaults; Mod is Ctrl or Cmd. Labels are the registered labels unchanged, except panel show-or-hide entries (4.3).
- A section id such as `edit.clipboard` is what a mod names to place an entry (section 3).
- Bar order: File, Edit, View, Tools, Piece, Draft, Window, Help. Tools keeps its slot after View. Roadmap menus slot in before Window (2.12). A menu with no entries is not drawn (menu.rs `show()`, kept).

### 2.2 Rules the tree follows

| Rule | Source |
|---|---|
| Standard order and meaning: File = documents, Edit = content changes plus clipboard, View = appearance of the window, app-specific menus between View and Window ordered general to specific, Window = navigation, Help last | HIG, "The menu bar" |
| Edit holds Undo, Redo, clipboard, Delete, Select All; Preferences last in Edit | HIG item 4; SKEL "Application menus follow a fixed grouping" |
| Selection opens with All, None, Invert, then the rest | SKEL "Fixed menu skeletons make a large menu system learnable" |
| View carries one entry per region that can be shown or hidden, with its state visible; panels are in View, not Window | SKEL ("The View menu opens with five checkboxes"); HIG items 6 and 8 ("Don't list panels in the documents list") |
| Groups separated by lines; a menu is a list of groups | HIG craft ("group with separators"); CAD ("a menu is a list of groups that the helper separates with lines") |
| Risky items (Delete) apart | menu-audit-skills.md M7, citing sovereign-action-registries-and-declarative-menus-04 (not re-read by me) |
| Submenus sparingly, one level, by task and not by namespace; the vital few not buried | HIG craft; Hick and Pareto (UXF laws-of-ux.md:26, :186) |
| Every toolbar and strip item is also a menu entry | SKEL "A small editor's menu bar is four menus" ("the menu bar is a complete route") |
| One switching action: menu, shortcut and button agree on the active tool | TOOLSW |
| A drag tool and its typed command are different actions, so both stay, told apart by "…" | owner ruling, message 29; DUX-Consistency is kept because the actions differ |
| Ellipsis when more input is needed | HIG craft |

### 2.3 File

```
file.document    New                          seamwright.new          Mod+N
                 Open…                        seamwright.open         Mod+O
                 Open Recent >                (dynamic: recent files; "No recent files")
---
file.save        Save                         seamwright.save         Mod+S
                 Save As…                     seamwright.save_as      Mod+Shift+S
---
file.exchange    (empty today)                Import >, Export >, Print… arrive in M6 and M14
file.more        (mod entries)
---
file.close       Close                        seamwright.close        Mod+W
---
file.quit        Quit                         shell.quit              Mod+Q
```
Open Recent sits at the end of file.document, so it still follows Open. Empty sections draw nothing and never leave a doubled separator.

### 2.4 Edit

```
edit.history     Undo <step name>             seamwright.undo         Mod+Z
                 Redo <step name>             seamwright.redo         Mod+Shift+Z
---
edit.clipboard   Copy                         pattern.copy            Mod+C
                 Paste                        pattern.paste           Mod+V
                 Mirror Paste                 pattern.mirror_paste    Mod+Shift+V
                 Paste Here (r)               tool pattern.paste_here
---
edit.delete      Delete                       pattern.delete          Delete
---
edit.select      Select All Pieces            pattern.select_all_pieces   Mod+A
                 Clear Selection              canvas.clear_selection      Mod+Shift+A
                 Invert Selection             pattern.invert_selection    Mod+I
                 Select Same…                 pattern.select_same
                 Select Next                  canvas.select_next          Mod+]
                 Select Previous              canvas.select_previous      Mod+[
---
edit.more        (mod entries)
---
edit.preferences Preferences…                 shell.preferences       Mod+Comma
```
Notes: the owner's complaint is answered here: Copy, Paste, Delete and Select All are one level deep, not three. Paste Here is a tool (a click places the copy; prompt "Click where the copy goes."); it sits with the paste family, where a user looks, and takes the radio mark while it runs. There is no Cut command today and none is added (1.4). Edit has 14 rows and 4 separators.

### 2.5 View

```
view.zoom        Zoom In                      canvas.zoom_in          Mod+=
                 Zoom Out                     canvas.zoom_out         Mod+-
                 Zoom to Fit                  canvas.zoom_fit         Mod+0
                 Zoom to Selection            canvas.zoom_selection   Mod+Shift+0
                 Actual Size                  canvas.zoom_actual      Mod+1
                 Zoom To…                     canvas.zoom_to
---
view.navigation  Pan at Edges While Dragging [c]   canvas.toggle_autopan
---
view.display     Show >
                   show.layers    Show Grid [c]                    canvas.toggle_grid
                                  Grid Follows Zoom [c]            canvas.toggle_grid_auto
                                  Show Rulers [c]                  canvas.toggle_rulers
                                  Show Guides [c]                  canvas.toggle_guides
                                  Show Piece Names [c]             canvas.toggle_names
                                  Show Segment Lengths [c]         canvas.toggle_lengths
                                  Show Original Outline While Editing [c]  canvas.toggle_reference_outline
                   ---
                   show.settings  Grid Spacing…                    canvas.set_grid_spacing
                                  Piece Style…                     canvas.set_piece_style
                                  Internal Distances…              canvas.set_distance_display
                 Snapping >
                   snap.targets   Snap to Pattern [c]              canvas.toggle_snap
                                  Snap to Grid [c]                 canvas.toggle_grid_snap
                                  Snap to Guides [c]               canvas.toggle_guide_snap
                                  Smart Guides [c]                 canvas.toggle_smart_guides
                   ---
                   snap.settings  Snap Step…                       canvas.set_snap_step
---
view.panels      Panels >                     (dynamic: one [c] entry per panel that can be hidden)
view.more        (mod entries)
```
Notes: entries keep their registered labels; the submenu title makes the "Show" verb redundant, but renaming is out of scope (1.4). Grid Spacing (the drawn grid) and Snap Step (the snapping increment) stay separate settings, as the owner defined them (user-words.md, message 23). Panel entries read as the panel's name with a check ("Properties", "Transform"), not "Show or Hide Properties" (4.3). View has 10 rows. The Command Palette moves to Help; Save Layout, Reset Layout and Focus Next Panel move to Window (HIG items 6 and 8: View is appearance, Window is navigation).

### 2.6 Tools

```
tools.modes      Select Pieces (r)            canvas.mode_pieces      V
                 Edit Points (r)              canvas.mode_points      D
                 Edit Curvature (r)           canvas.mode_curvature   C
                 Measure (r)                  canvas.mode_measure     M
                 Walk Pieces (r)              canvas.mode_walk        W
---
tools.draw       Polygon Piece (r)            tool pattern.polygon    P
                 Rectangle Piece (r)          tool pattern.rectangle  R
                 Ellipse Piece (r)            tool pattern.ellipse    E
                 Freehand Piece (r)           tool pattern.freehand   F
---
tools.internal   Internal Polygon (r)         tool pattern.internal_polygon    Shift+P
                 Internal Rectangle (r)       tool pattern.internal_rectangle  Shift+R
                 Internal Ellipse (r)         tool pattern.internal_ellipse    Shift+E
                 Perpendicular Line (r)       tool pattern.perpendicular_line
---
tools.modify     Round Corner (r)             tool pattern.round_corner
---
tools.options    Lasso Selection [c]          canvas.toggle_lasso     L
---
tools.walk       Walk >
                   Walk Forward               canvas.walk_forward     .
                   Walk Back                  canvas.walk_back        ,
                   Reverse Walk Direction [c] canvas.walk_reverse
                   Mirror Walking Piece [c]   canvas.walk_mirror
---
tools.more       (mod entries: tools and commands a mod placed here)
---
(automatic)      <Mod name> >                 one submenu per mod namespace that has unplaced commands or tools
```
Notes: one radio mark moves across modes and tools, as the tool strip already does (selected = no tool running and the mode matches, canvas/view.rs:1145). "Walk Pieces" and the Walk submenu are two entries, since an entry cannot be both a mode and a submenu opener (menu-audit-skills.md M5; egui's submenu button opens a popup). Tools has 16 rows. After this pass no built-in command is in an automatic submenu (test, 7.2). Lasso Selection sits with the selection modes (menu-audit-skills.md R5). Pan at Edges is navigation, so it is in View.

### 2.7 Piece

```
piece.create     New Piece >
                   New Rectangle Piece…       pattern.create_rectangle
                   New Ellipse Piece…         pattern.create_ellipse
                   New Circle Piece…          pattern.create_circle
                   New Polygon Piece…         pattern.create_polygon
                   New Spiral Piece…          pattern.create_spiral
                   New Freehand Piece…        pattern.create_freehand
                 Internal >
                   Add Internal Rectangle…    pattern.add_internal_rectangle
                   Add Internal Ellipse…      pattern.add_internal_ellipse
                   Add Internal Circle…       pattern.add_internal_circle
                   Add Internal Polygon…      pattern.add_internal_polygon
                   Add Perpendicular Line…    pattern.add_perpendicular_line
                   Make Hole or Shape…        pattern.set_contour_role
---
piece.transform  Move…                        pattern.move
                 Rotate…                      pattern.rotate
                 Scale…                       pattern.scale
                 Flip…                        pattern.flip
                 Align…                       pattern.align
                 Distribute…                  pattern.distribute
                 Nudge >
                   nudge.small    Nudge Left, Right, Up, Down       canvas.nudge_left, _right, _up, _down   arrow keys
                   ---
                   nudge.large    Nudge Left Far, Right Far, Up Far, Down Far   canvas.nudge_*_large   Shift+arrows
                   ---
                   nudge.settings Nudge Steps…                      canvas.set_nudge_steps
---
piece.lock       Lock Selected                pattern.lock_selection  Mod+L
                 Lock All…                    pattern.lock_all
                 Unlock All                   pattern.unlock_all      Mod+Shift+L
---
piece.more       (mod entries)
```
Notes: the typed twin of each drawing tool is here with its "…": New Rectangle, Ellipse, Polygon and Freehand Piece… (twins of the four piece tools), Add Internal Rectangle, Ellipse and Polygon… (twins of the three internal tools), Add Perpendicular Line… (twin of Perpendicular Line); under Draft, Round Corner… is the twin of the Round Corner tool. Circle and Spiral have only the command; both are tool-strip buttons (canvas/view.rs:121-122). The submenu title repeats "New" in its entries ("New Piece > New Rectangle Piece…"); accepted so menu text equals palette text. Lock and Nudge act on the selected pieces, so they are here, not in Edit (menu-audit-skills.md M1). The Nudge submenu holds the eight keyboard-only commands that sit today in an automatic submenu named Canvas (menu-audit.md finding 9). Piece has 12 rows.

### 2.8 Draft

```
draft.points     Add Point…                   pattern.add_point
                 Split Segment…               pattern.split_segment
                 Add Point at Intersection…   pattern.add_point_at_intersection
                 Add Curve Point…             pattern.add_curve_point
                 Convert Point…               pattern.convert_point
                 Set Handle…                  pattern.set_handle
---
draft.curves     Bend Segment…                pattern.bend_segment
                 Scale Curvature…             pattern.scale_curvature
                 Round Corner…                pattern.smooth_corner
                 Reduce Curve Points…         pattern.reduce_points
                 Straighten Segment           pattern.straighten_segment
                 Bezier to Curve Points…      pattern.curve_to_curve_points
---
draft.guides     Guides >
                   Add Guide…                 pattern.add_guide
                   Guide Along Segment        pattern.add_guide_along_segment
                   Guide Through Points       pattern.add_guide_through_points
                   Move Guide…                pattern.move_guide
                   Flip Guide                 pattern.flip_guide
                   Offset Guide…              pattern.offset_guides
                   Delete All Guides          pattern.delete_all_guides
---
draft.more       (mod entries)
```
Notes: Draft holds what changes lines and points (the Edit Points and Edit Curvature modes act on the same things); Piece holds what changes whole pieces. The split is the one structural decision beyond the audits (Q2). It is made now because M4 and M5 would force the move later (2.12). Points and curves are flat so the verbs show without opening anything; guides are a submenu of seven. Draft has 13 rows.

### 2.9 Window

```
window.documents Next Document                shell.next_document      Mod+PageDown
                 Previous Document            shell.previous_document  Mod+PageUp
                 <open document list>         (dynamic; the active one carries [c]; needs Q4)
---
window.layouts   Layouts >
                   (dynamic: saved layout names, each a run of shell.use_layout; "No saved layouts")
                   ---
                   Save Layout…               shell.save_layout
                   Reset Layout               shell.reset_layout      Mod+Alt+0
                 Focus Next Panel             shell.focus_next_panel  F6
---
window.more      (mod entries)
```
Notes: shell.use_layout ("Use Layout…") has no static entry: the saved-names list does its job, each entry being a run of that command (menu.rs `use_layout_effect`). It stays in the palette and counts as placed (7.2). Panels stay in View (2.5). No saved-layout marker: the dock stores the current layout itself and I found no current-name field (dock.rs, unverified).

### 2.10 Help

```
help.palette     Command Palette…             shell.command_palette   Mod+Shift+P
help.more        (mod entries)
```
Owner ruling: the palette entry lives in Help. The toolbar button and the shortcut stay. A Help menu with one entry is acceptable; Q5 asks whether About and Keyboard Shortcuts belong in this pass (recommended: no).

### 2.11 Ledger: nothing unplaced

Counts re-derived from the code (command constants in seamwright-cmd/src/builtin/pattern/*.rs; canvas/mod.rs SIMPLE_COMMANDS and its setters; shell_mod.rs; builtin/document.rs):
- seamwright: 7 commands placed (new, open, save, save_as, close, undo, redo). set_param and open_recovered are internal.
- shell: 9 commands. Placed: palette, preferences, quit, next and previous document, reset layout, save layout, focus next panel. use_layout is placed through the dynamic layout list. Plus one show-or-hide command per hideable panel (shell.properties and canvas.transform today), placed through the Panels list: 2 more.
- canvas: 44 = 37 simple commands + Clear Selection + Zoom To… + five setters (Piece Style…, Grid Spacing…, Snap Step…, Nudge Steps…, Internal Distances…). In the tree: zoom 6 (with Zoom To…), modes 5, walk 4, selection 3, toggles 13, nudge 8, setters 5.
- pattern: 47 = clipboard 3, create 6, curves 4, delete 1, guides 7, internals 6, points 8, select 6, transform 6. The single-object pattern.lock and pattern.unlock are internal and run from the context menu; Lock Selected, Lock All… and Unlock All are placed in Piece (2.7).
- tools: 10 (Polygon, Rectangle, Ellipse, Freehand, Internal Polygon, Internal Rectangle, Internal Ellipse, Perpendicular Line, Round Corner, Paste Here).
Total: 107 commands, 2 panel commands, 10 tools; each in one place.

### 2.12 Where later roadmap areas go

A menu appears with its first command (already the rule: an empty menu is not drawn). Sections named here are slots that milestone adds to the skeleton.

| Milestone | Home |
|---|---|
| M3 first drape | New top-level Drape (between Draft and Window): simulation run, pause, reset; sewing relations; piece placement and reset. View > 3D View > (preset views, focus on selection) in a new section view.3d. File > Import > Avatar…. Typed 3D position and rotation: Piece > Place in 3D…. Placement gizmo tools join Tools in a new section tools.drape and take the radio mark |
| M4 pattern depth | Draft: Offset >, Extend and Trim…, Trace >, Darts >, Pleats >, Slash and Spread…. Piece: Cut >, Join…, Unfold and Symmetry >, Clone >, Seam Allowance >, Markings > (notches, grainline, text, symbols, baselines), Group and Ungroup, Piece Information…. Notches while walking join Tools > Walk |
| M5 parametric | Draft > Construct > (point, line and curve construction tools), Draft > Variables and Measurements…. The construction tools also take Tools > tools.construct. Dependency and measurement panels are View > Panels entries. File > Import > (the two open drafting formats) |
| M6 exchange and print | File > Import >, Export >, Print…, Export > Snapshot…. New top-level Layout (fabric width, automatic placement, usage report) |
| M7, M8 | Drape grows: Fabric…, Fold…, Elastic…, Mesh…, Solver > (CPU or GPU), Maps >. View > Show > strain and fit maps |
| M9 grading and fit | New top-level Grade: size groups, rules, graded review, points of measure, fitting. Avatar tapes go under Avatar once it exists |
| M10 trims | Piece > Trims > (button, zipper, topstitch, piping, lacing); if it passes 12 rows it becomes a top-level Trims menu |
| M11, M12 | New top-level Render (lights, camera, quality render, turntable, snapshots) with a Material > submenu (colourways, textures, graphics). File > Export > Image and Video |
| M13 avatar | New top-level Avatar (pose, motion, size editor, accessories, Animation >) |
| M14 interoperability | File > Import > and Export > formats. The asset library is a panel (View > Panels) |
| M15 tech pack | File > Export > Tech Pack…. A Tech Pack top-level only if the block library and mixer exceed 12 rows |
| M16 scripting and mods | Scripting console and mod manager are panels (View > Panels). The owner's ruling (no mod menu) is revisited here, when mods load at runtime |

Size rules for every menu: a root holds at most about 14 rows; a section of more than 7 entries becomes a submenu; no submenu inside a submenu; when the bar passes about 11 titles at 800 pixels wide, fold the late roadmap menus (Avatar, Render, Tech Pack) into one before adding another. Each milestone that adds a menu checks the bar at 800 by 600.

### 2.13 Context menus, toolbar, strip

- Context menus today: the document area shows New, Open…, Command Palette… (document_area.rs:11); the canvas adds Lock or Unlock for the right-clicked object only (canvas/view.rs, `context_menu()`). The owner ruled their shape (user-words.md, message 6: Unlock and Lock for the object, no menu on empty canvas). This pass changes only the drawer: both use the same entry function (checks, reasons). Adding Copy, Delete and the like to the object menu follows the context-menu rules (gated by what is selected, Delete last; SKEL "Context menus are columns by selection mode, gated by counts") and is a separate decision.
- Toolbar: New, Open, Save, Undo, Redo, Palette, Preferences (shell_ui_mod.rs, TOOLBAR). All are in the tree (Palette in Help, Preferences in Edit).
- Tool strip: all 14 buttons are in the tree (modes and tools in Tools, Paste Here in Edit, Circle and Spiral in Piece).

## 3. How mods place commands

### 3.1 Today

`registrar.menu_item(Menu, &CommandId)` appends to one of five menus in registration order, once per command (ui_registry.rs `menu_item`, error DuplicatePlacement). Tools are never placed: every tool is listed at the top of Tools (menu.rs `entries()`). Commands placed nowhere get an automatic submenu named after the namespace, under Tools (menu.rs `unplaced()`). The enum Menu has five variants and no way to group, separate or nest.

### 3.2 Proposed interface (as small as the tree needs)

```rust
// seamwright-ui
#[non_exhaustive]
pub enum Menu { File, Edit, View, Tools, Piece, Draft, Window, Help }   // bar order is the MENUS array, not enum order

/// A named, separated group of entries inside a menu or a built-in submenu.
/// The built-in sections are public constants in seamwright_ui::sections
/// (EDIT_CLIPBOARD, VIEW_DISPLAY, TOOLS_MODES, ...): the ids in section 2.
pub struct MenuSection(&'static str);

pub enum MenuPlace { Menu(Menu), Section(MenuSection) }   // From<Menu>, From<MenuSection>

impl UiRegistrar<'_> {
    pub fn menu_item(&mut self, place: impl Into<MenuPlace>, command: &CommandId) -> Result<(), UiRegistryError>;
    pub fn tool_item(&mut self, place: impl Into<MenuPlace>, tool: &ToolId) -> Result<(), UiRegistryError>;
}
// new error: UnknownSection(String). A tool placed twice is a DuplicatePlacement.
```

- `menu_item(Menu::X, id)` keeps compiling and means "the `x.more` section of that menu". Existing mods and the doc-tests keep their meaning (an entry at the end of the menu, now above its closing section).
- There is no API to create a submenu, a group or a menu. A mod that wants separation uses a built-in section; a mod that wants a menu of its own is what the owner ruled out. The public surface stays one type and one function.
- Panels need nothing: every hideable panel gets its show-or-hide entry in View > Panels automatically, as now.
- Placement stays what it is in kind: a UI registration validated against the engine registry (UnknownCommand, DuplicatePlacement). A command may be placed by a mod other than its own.

### 3.3 Order

- Inside a section: the built-in table first, in table order; then the entries of mods in namespace order (ascending), each mod's in its own registration order. The key is namespace, not the order the shell was handed the mods, so the tree does not change with load order (important at M16, when mods load at runtime).
- Section order inside a menu, and entry order inside a built-in section, are fixed by the skeleton. Submenus come after the commands of their section.
- Test: two fake mods placing into one section give the same tree in either registration order.

### 3.4 A mod that places nothing

Its commands and tools stay in the palette and the keymap editor and run from shortcuts. In the menus it gets exactly one thing: Tools > <namespace label> >, listing its unplaced tools first, then its unplaced commands, in registration order (today's behaviour, now below tools.more and a separator). Its hideable panels get a View > Panels entry. Built-in features never use the automatic submenu (7.2).

### 3.5 One drawer for every menu

The menu bar, the palette and the context menus read label, shortcut, enabled state and (new) checked state and reason from the command record through one entry function (menu.rs `entry()`, which panel_context.rs `command_menu_item` already shares). That is "one entry type serves every menu" (CAD).

## 4. Checked state and disabled reasons

### 4.1 What the audits found, re-checked

- The menu code cannot see any state today: `MenuEntry::Item` has action, text, shortcut and enabled only, and `entry()` calls `add_enabled` and nothing else (menu.rs). `PanelEnv` gives the bar the session, strings, units, navigation, the toggle map (command to panel), platform and gpu flag (panel_context.rs:47-60); the bar also gets layout names and recent files from `ShellApp` (app.rs:752).
- The state exists elsewhere. The thirteen canvas toggles are fields of `CanvasSettings` (canvas/settings.rs:72), read through `CanvasShared::settings()` (canvas/shared.rs:226). The pick mode is `CanvasStatus.mode` (shared.rs:46), written each frame by the view. The running tool is `Session::active_tool()` (session.rs:785). Panel visibility is in the dock (`visible_panels()`, today cfg(test), app.rs). The two walk toggles live in the view's private walk state (canvas/walk.rs:29-31) and are published nowhere; `WalkPose` (seamwright-doc/src/pattern/measure.rs:304) carries neither flag.
- Correction to menu-audit-skills.md M4, which expects many pattern entries to be greyed after the move: they are not. The only enable predicates in the code are Save, Save As and Close (an active document exists), Undo and Redo (history), Next and Previous Document (another document is open). `with_enabled` appears in builtin/document.rs:408-450 and shell_mod.rs:346,353 and nowhere in builtin/pattern or canvas (grep of src/). So seven commands can be disabled today, and a reason matters for those seven. Greying commands that need a selection would be new behaviour (Q3).

### 4.2 Design: two optional facts on the command record

```rust
// seamwright-cmd
pub enum CheckKind { Toggle, Choice }       // check box vs radio mark
pub type CheckedFn = Arc<dyn Fn(&Session) -> bool + Send + Sync>;

impl CommandDef {
    /// On or off (Toggle), or the chosen one of a group (Choice).
    pub fn with_checked(self, kind: CheckKind,
                        checked: impl Fn(&Session) -> bool + Send + Sync + 'static) -> CommandDef;
    /// Like with_enabled, plus the message that says why the command is off.
    pub fn with_enabled_because(self,
                        enabled: impl Fn(&Session) -> bool + Send + Sync + 'static,
                        reason: QualifiedName) -> CommandDef;
}
impl Session {
    pub fn check_state(&self, id: &CommandId) -> Option<(CheckKind, bool)>;   // None: not checkable
    pub fn disabled_reason(&self, id: &CommandId) -> Option<Message>;          // Some only when disabled and a reason was declared
}
```

Why on the command and not in the menu code: the same fact serves the menu, the palette, the toolbar, the tool strip and a script or control channel, and the registry produces the reason so any listing shows it (CTS "Availability explains itself on every surface": "The enabled predicate returns success or a human reason"; "the registry itself produces the reason text, so any listing can show it"). The check follows the enabled flag's rule: a function of the session that a mod may close over its own state. The canvas commands already close over `CanvasShared` to post requests (canvas/mod.rs `CanvasMod::command`), so no canvas state moves into the session.

Where each state comes from:

| Entry | Kind | Source |
|---|---|---|
| Show Grid, Grid Follows Zoom, Show Rulers, Show Guides, Show Piece Names, Show Segment Lengths, Show Original Outline, Pan at Edges, Lasso | Toggle | the command closes over CanvasShared and reads show_grid, grid_auto, show_rulers, show_guides, show_names, show_lengths, show_reference_outline, autopan, lasso |
| Snap to Pattern, Snap to Grid, Smart Guides, Snap to Guides | Toggle | snap_geometry, snap_grid, smart_guides, snap_guides |
| Reverse Walk Direction, Mirror Walking Piece | Toggle | not readable today. Publish two booleans in CanvasStatus (small, builder). Until then they show no mark, which is true |
| Select Pieces, Edit Points, Edit Curvature, Measure, Walk Pieces | Choice | session.active_tool() is none and CanvasStatus.mode equals the entry's mode (the rule at canvas/view.rs:1145) |
| The 8 drawing and modify tools, Paste Here | Choice | session.active_tool() equals the tool id. No CommandDef change (tools are not commands) |
| Panels entries | Toggle | dock visibility, passed to the bar like the layout names. Not a CommandDef fact: the shell commands push a ShellRequest and the dock lives in ShellApp |
| Window document list | Toggle | session.active() equals the entry's handle |

Reasons are message keys registered by the owner of each command through `registrar.message`, with English in en.json, so the key tests cover them (seamwright-codebase-ui, Invariants):
- Save, Save As…, Close: "No document is open."
- Undo: "Nothing to undo." Redo: "Nothing to redo."
- Next Document, Previous Document: "No other document is open."

### 4.3 How the menu draws them

- A plain entry is the current button with the shortcut at the right.
- A [c] entry is an egui checkbox and an (r) entry an egui radio button, each built from atoms: the label, `Atom::grow()`, then the weak shortcut text. egui 0.37: `Checkbox::new(&mut bool, impl IntoAtoms)` (widgets/checkbox.rs:33) and `RadioButton::new(bool, impl IntoAtoms)` (widgets/radio_button.rs:32); `Button::shortcut_text` itself pushes `Atom::grow()` and then the weak text (widgets/button.rs:253-266). They draw a box with a tick or a dot, so state is not colour alone (UXF-A11Y: "color is never the sole carrier of meaning"), and they report Role::CheckBox or Role::RadioButton with the selected state to the accessibility tree (their `widget_info` calls). The cheaper `Button::selected` reports a toggle state (button.rs:301) but its look is a class-based fill, so it is not used for the mark.
- In a menu that has any mark, plain entries reserve the same left gutter so labels line up (visual; unverified).
- A disabled entry is `add_enabled(false, ..)` plus `Response::on_disabled_hover_text(reason)` (response.rs:831); the text comes from `Strings::message`.
- Panel entries show the panel's name ("Properties") with the check; the palette keeps "Show or Hide Properties". This is a menu-side text rule beside labels::command_text (labels.rs:23-37), which already has the name through `strings.panel_label`. HIG item 6: show and hide titles reflect the current state.
- Limit, stated plainly: a disabled egui widget is probably not focusable (inferred from egui's disabled rule; not verified), so a keyboard-only user may not land on a disabled entry to learn its reason in the menu. For them the reason is the status-line text when the shortcut or palette row runs a disabled command: `ShellApp::invoke` already reports a disabled command and gets the reason text. The tooltip serves the pointer.

### 4.4 Keep-open for toggles

The view options (Show, Snapping) are changed several at a time, so the menu stays open on a toggle and closes on a command (VIEWOPT: "the popup does not close on a selection except for the two entries that close it to show their result"). egui 0.37 allows it, with limits that shape the build. The close behaviour belongs to the root menu, not to an entry: `MenuConfig::close_behavior` (containers/menu.rs:80-122), and `MenuButton::ui` reads the config with `MenuConfig::find`, which walks to the root menu (menu.rs:158-166 and :425-450). Seamwright builds its menus with `ui.menu_button` and the default (menu.rs `show()` and `draw_column()`). So: View gets `PopupCloseBehavior::CloseOnClickOutside` through `MenuButton::config`; every non-check entry in View calls `ui.close()` (ui.rs:1165) after a click. Whether `ui.close()` inside a submenu closes only that submenu or the whole tree was not verified. Only View needs this; every other menu keeps the default, so a mode or tool choice closes the menu.

A stale-frame risk the builder must test: a canvas toggle posts a request that the canvas view applies during its own draw (canvas/view.rs:410), which comes after the menu bar draws in the same frame (app.rs `draw()`). With a keep-open menu the mark can show the old state for a frame and stay stale until something repaints. Fix at build time: request a repaint when requests are applied, or apply them before the bar draws.

## 5. Approaches

All three share section 4 (checked state and reasons on the command record). They differ in where placement lives.

### A. Skeleton and slots in the interface registry (recommended)

The interface crate holds a fixed table of menus, sections and built-in submenus (the skeleton, one module, a const per menu). Built-in features and mods place into sections with `menu_item` and `tool_item` (section 3). Built-in placement is one UiMod that registers the whole built-in tree in table order.
- For: the smallest public change (one type, one function; `menu_item(Menu, id)` still compiles). seamwright-cmd stays free of interface vocabulary. The whole built-in tree reads top to bottom in one file, so a reviewer can judge the organisation, which is the point of this pass. Order across built-in areas is exact, because one registrant lists entries in menu order: Edit's selection section mixes pattern and canvas commands, which placement by separate per-area UiMods could not interleave. The completeness test (7.2) is easy.
- Against: a central table that every milestone edits; one file per menu keeps parallel lanes off the same lines. A new built-in command is not placed beside its definition, so it can be forgotten; the completeness test fails the build when it is.

### B. Placement metadata on the command and tool records

`CommandDef::with_menu(section, ...)`: the record carries its place.
- For: no drift; a mod author writes one thing in one place; a headless listing or the control channel can show a menu path. The skill describes one record per command with a menu path (CTS "One record per command in the engine").
- Against: seamwright-cmd, the headless crate, would carry menu vocabulary (a string, not the toolkit, so a layering check survives, but the crate stops being interface-free in spirit). A larger public change (CommandDef and ToolDef both). One mod cannot place another mod's command. Interleaving across crates needs a rank on each command, which puts numbers in the public API. Every placement change edits the command crate and its tests. Not recommended at this project's seam; it would be the right shape if commands came from many authors with no interface crate.

### C. Declarative tree in a data file

The built-in tree as an embedded JSON file merged with mod placements by section.
- For: the tree is data; a test can dump it; a user-edited menu becomes possible later.
- Against: a new file format and parser for one consumer; ids are checked at start-up instead of compile time; nothing on the roadmap asks for user-edited menus; submenu titles still need keys in en.json; section 3's interface is the same as in A. Not recommended now; A's table can become C later without touching mods.

### Recommendation

A, with the check and reason facts on the command record. Cost map (files): ui_registry.rs (sections, tool_item, errors, docs and doc-tests); menu.rs (separator, sections, check and radio drawing, reasons, close behaviour, dynamic lists); a new menu_skeleton module (the tree); shell_ui_mod.rs (becomes the built-in tree registrant; the placements leave canvas/mod.rs); canvas/mod.rs (with_checked on 20 commands: 13 toggles, 5 modes, 2 walk toggles); seamwright-cmd command.rs and session.rs (two builders, two queries); builtin/document.rs and shell_mod.rs (reasons); strings/en.json and strings.rs (menu titles, submenu titles, reasons); app.rs (visible panels passed to the bar); app/tests/menus.rs.

## 6. Questions for the owner

Only questions whose answer changes what gets built.

Owner's answers (2026-11-30): 1 yes (consent to the public interface changes listed); 2 two menus, Piece and Draft; 4 yes (Window lists the open documents, with the one new internal shell command). Questions 3, 5 and 6 were put to the owner as "left out unless you want them" and were not taken up: no selection-dependent greying, no About or Keyboard Shortcuts entries, no master snapping switch in this pass.

1. Public interface changes. This design changes what mods see: `Menu` gains Piece, Draft and Help and becomes non-exhaustive; `UiRegistrar` gains section placement and `tool_item`; `CommandDef` gains `with_checked` and `with_enabled_because`; `Session` gains two queries. Public interfaces need the owner's consent. Recommendation: yes. They are the smallest set that lets a mod place, mark and explain a command the way the built-ins do.
2. One menu or two for the pattern commands. Recommendation: two now, Piece (whole pieces) and Draft (points, curves, guides). If one menu called Pattern is preferred, Piece and Draft merge into it (about 25 root rows and 7 submenus); it would be split anyway at M4 or M5, when offset, trace, darts, pleats, seam allowance and the construction tools arrive (2.12).
3. Greying commands that need a selection. Today Copy, Delete, Move…, Lock Selected and the others stay enabled and report a failure afterwards. Greying them with "Nothing is selected." is the skill's pattern (CTS: shared predicates for a document being open and a selection being present). Recommendation: not in this pass. Several take their targets as prompt parameters, so each needs checking against its prompt, and it changes what a shortcut does when nothing is selected. Make it a small pass of its own after the menus land.
4. Open-document list in Window. It needs one new internal shell command (activate the document at a position) so the entry is a run of a command, as the invariant requires. The session already has `set_active` (session.rs:438) and the list from `documents()` (session.rs:385). Recommendation: yes; it is small and Window is thin without it. If no, Window holds Next and Previous only.
5. Help contents. Only Command Palette… exists. About and Keyboard Shortcuts… would be new commands and a dialog, or a jump to the keymap editor. Recommendation: leave both out of this pass and add them as separate small items.
6. A master snapping switch (the skill's snap pattern has one global switch over category switches, SNAP). This is a new setting plus four dependent greyings, not a menu change. Recommendation: no; four independent checks in one submenu match what exists.

The owner's discovery-or-all-day question is answered in 1.3 and needs no further input. No usage data exists to rank commands, so the flat-or-submenu split in section 2 rests on Hick and Pareto and on which verbs have other routes. If the owner can name the ten dialog commands used most, those move to the top of their menus.

## 7. What is left to the builder

### 7.1 Decisions the builder makes inside this design

- Exact skeleton type names, the section-constant names, and the file split of the tree.
- The shape of the dynamic entries (recent, layouts, panels, documents) in the new model. They stay shell-owned and a mod cannot place into them.
- Gutter width, the mark look and spacing; verify with a screenshot at 1280 by 800 and at 800 by 600.
- Whether the tool strip and toolbar reuse `Session::check_state` (recommended; the strip's own mode rule at canvas/view.rs:1145 then has one source). A follow-up, not required here.
- Reading each "…" label against whether its command really opens a prompt (for example Straighten Segment, Guide Along Segment, Flip Guide, Delete All Guides and Unlock All have none) and reporting mismatches. Label edits go to the command owners (1.4).
- Menu titles and the new submenu titles (Piece, Draft, Help, Show, Snapping, Panels, Layouts, New Piece, Internal, Nudge, Walk, Guides) as `Text` variants with en.json lines in every built-in table.

### 7.2 Tests the design requires

1. Completeness: every non-internal command and tool of the built-in registry is placed once in the built-in tree, or is the target of a dynamic list (shell.use_layout, seamwright.open for Recent, the panel show-or-hide commands). No built-in lands in an automatic submenu.
2. Section hygiene: no empty section draws a separator; no leading, trailing or doubled separator; no submenu inside a submenu.
3. Size: no menu or submenu spills into columns at 800 by 600 with the shipped content; the bar fits at 800 pixels wide.
4. Mods: two mods placing into one section give the same tree in either registration order; a mod that places nothing gets one Tools submenu; a mod placing into an unknown section is refused; a tool placed twice is refused.
5. State: each of the 13 canvas toggles' mark follows its setting after a click; the radio mark follows a mode choice and a running tool (no mode marked while a tool runs); the Panels marks follow hide and show; a disabled entry carries its reason (assert it from the session; whether the hover text shows in a headless run through the accessibility tree is unverified).
6. Menu and palette text are equal for every command except the panel show-or-hide entries.
7. Tests in app/tests/menus.rs that open menus by path (for example tools_and_unplaced_commands_appear_under_tools) change with the tree. Entries that become check boxes or radio buttons are still found, since the fixture's INTERACTIVE role set includes both.

### 7.3 Not in scope and unverified

- Alt-letter menu access: a search of egui 0.37's menu code found no mnemonic support (containers/menu.rs has arrow-key navigation). Not designed; it stays a gap against DUX-Accessibility's keyboard-operability row. The palette (Mod+Shift+P) reaches every command from the keyboard.
- Submenu pointer tolerance (a forgiving diagonal path to a submenu) was not verified in egui.
- Whether the checkbox or radio look draws acceptably inside a menu frame: not run.
- Menu rebuild when mods load at runtime (M16): the registry is built once at start-up (ui_registry.rs `UiRegistry::build`); M16 must rebuild it.

## 8. Basis

### 8.1 Rule index

Skill roots, in the user-level personal skills plugin folder: DUX = desktop-ui/skills/desktop-ux-design; CED = desktop-ui/skills/creative-editor-ux-design; UXF = ui-core/skills/ux-foundation; EGR = desktop-ui/skills/egui-rust.
- DUX-Consistency, -Feedback, -Discoverability, -Accessibility: DUX SKILL.md, the Foundation table rows of those names.
- HIG: DUX references/apple-hig.md, "The menu bar (the signature macOS convention)" and "Menu-bar craft" (read at lines 40-90). The macOS bar's order, applied to the in-window bar.
- SKEL: DUX references/chrome-ribbon-menus-and-toolbars-03-menu-skeletons-and-context-menus.md, the paragraphs "Fixed menu skeletons make a large menu system learnable", "Application menus follow a fixed grouping", "A small editor's menu bar is four menus", "Context menus are columns by selection mode".
- CTS: DUX references/sovereign-command-table-and-surfaces-01-registry-placement-and-availability.md, "One record per command in the engine" and "Availability explains itself on every surface" (lines 43-49).
- REG: DUX references/command-line-registry-and-dispatch-02-one-command-many-surfaces.md:15.
- CAD: EGR references/cad-app-architecture-03-menus-managers-palettes-and-properties.md:18.
- VIEWOPT: DUX references/sovereign-action-registries-and-declarative-menus-05-split-buttons-and-menu-helpers.md:9.
- SNAP: CED references/snapping-guides-grids-and-rulers-02-snap-controls.md:16.
- TOOLSW: CED references/tool-systems-and-tool-options-02-toolbox-layout-and-tool-switching.md:7.
- UXF principle 6 (Discoverability) in UXF SKILL.md; UXF references/laws-of-ux.md:26 and :186; UXF-POL = references/polish-and-restraint.md:46; UXF-A11Y = references/accessibility-foundations.md:86.
- Seamwright invariants: .claude/skills/seamwright-codebase-ui/SKILL.md (Invariants; Gotchas on long menus in columns, hashed toggle ids, keyed strings).
- egui 0.37 facts: the egui-0.37.0 crate source in the local cargo registry (paths inline, relative to its src/). The skill's vendored copies are older (0.34.2, 0.36.2), so the real source was read.

### 8.2 Corrections to the two audits

- menu-audit-skills.md M4: pattern entries are not greyed today (4.1).
- menu-audit.md finding 6 and 12, and its UNREACHED line on enablement: resolved. Enablement is read from the session (menu.rs `command()`) and only seven commands have a predicate.
- menu-audit.md section 3 omitted Paste Here (a tool) and Nudge Steps…; both are placed (Edit, Piece > Nudge).
- menu-audit-skills.md R1 adopted (panels stay in View); R5 adopted (Lasso in Tools, Pan at Edges in View).
- New for 4.4: close behaviour is set at the root menu and inherited by submenus (egui containers/menu.rs:158-166); neither audit stated it.
- menu-audit.md finding 13 holds: the tree above lists the shortcuts from the registrations (canvas/mod.rs SIMPLE_COMMANDS, pattern/tools.rs, select.rs, clipboard.rs, delete.rs, document.rs, shell_mod.rs).

### 8.3 Decisions I made that the brief did not settle

- Recommended discovery first (1.3).
- Piece plus Draft rather than one Pattern menu (Q2 asks the owner).
- Panels stay in View; layouts, focus and documents go in Window.
- One built-in table registered by one UiMod, not one UiMod per area (ordering and review reasons, section 5).
- One radio mark across modes and tools, following canvas/view.rs:1145. Paste Here lives in Edit with the paste family and still takes the radio mark while it runs.
- shell.use_layout has no static entry; it counts as placed through the layout list.
- Keep-open only for View.
- No master snapping switch, no selection-dependent greying, no About, no Cut, no Repeat Last, no Revert, no mnemonics (each named in 1.4, 6 or 7.3).
- A disabled reason is one static message per command (enough for the seven current cases); a dynamic reason can replace it later without changing callers.
- No product names of other software; skill sources are cited by file path only.
- The wording of submenu titles and section ids is mine and may be renamed by the builder.

### 8.4 UNREACHED

- Skill reference files not opened (cited second-hand from the audits where marked, or not used): DUX jetbrains-platform.md, spectrum-pro-tools.md, material-design.md, fluent-windows.md (the audit's radio and check claim at :83-89 is not re-read; this design relies on egui's own widgets), command-palette-conventions-*.md, wcag-accessibility.md, localization-pipelines.md, scenario-playbooks.md, chrome-ribbon-menus-and-toolbars-01, -02, -04, -05, sovereign-action-registries-and-declarative-menus-01, -02, -04; CED selection-tools-and-modes-02, tool-systems-and-tool-options-01; UXF norman-principles.md, nielsen-heuristics.md, interaction-patterns.md, design-system-principles.md; EGR cad-app-architecture-04.
- Code not read: seamwright-ui/src/labels.rs beyond command_text, palette.rs beyond its header and entries(), keymap and shortcut files, strings/tests.rs, app/tests/*.rs bodies, canvas/walk.rs beyond its field list, dock.rs beyond grep hits, document_area.rs after line 50, seamwright-cmd registry.rs, Session::run and the shortcut dispatch.
- Not run: the application, the tests and any screenshot. Everything about appearance (gutter alignment, check look, hover tooltip on a disabled menu entry, submenu behaviour, bar width with eight titles) is unverified.
