# Blender UI Architecture: Evidence for Seamwright's Editor UI

Research note. It covers Blender's user interface only. Cloth and draping code is covered in a separate analysis.

## Provenance and method

| Item | Value |
|---|---|
| Source | `<clones>/blender`, a read-only shallow clone at commit `85bc19e656ff` (commit date 2026-10-14) |
| Licence | GPL-2.0-or-later (SPDX headers, for example `source/blender/editors/include/UI_abstract_view.hh`). It is compatible with Seamwright's GPL-3.0-or-later. Ported code must keep its notices and record its provenance. |
| Method | Reading files and grepping the source. Every count below comes from a grep or a file read in this session, not from memory. |
| Evaluation lens | The `desktop-ux-design` (sovereign-app playbook), `ux-foundation` (seven principles, POUR) and `egui-rust` skills |
| Scope | `source/blender/windowmanager`, `source/blender/editors` (screen, interface, space_*, transform, uvedit, gizmo_library, undo), `source/blender/makesrna`, `source/blender/makesdna` (UI structs), `intern/ghost` (input), `release/datafiles`, `scripts/startup`, `scripts/presets`, `scripts/templates_toml` |

**Labels.** **READ** means the claim was checked against the cited file in this session. **INFERRED** means the claim is my reasoning from read evidence and was not verified directly. Counts are grep counts. They can be off by a few where a pattern also matches comments or declarations; the grep pattern is noted wherever that matters.

All paths below are relative to `<clones>/blender/`.

---

## 1. Windows, areas, regions and editors

### 1.1 Containment hierarchy

| Level | Struct | What it is | Evidence |
|---|---|---|---|
| Window manager | `wmWindowManager` | Owns the windows, operator history, key configurations and the undo stack | READ `source/blender/makesdna/DNA_windowmanager_types.h` (struct at line 113) |
| OS window | `wmWindow` | One OS window. It links to a workspace through a `WorkSpaceInstanceHook`. | READ `DNA_windowmanager_types.h:167`, `DNA_workspace_types.h` (`WorkSpaceInstanceHook`) |
| Workspace | `WorkSpace` (an ID) | A named tab. It holds a list of layouts, per-mode tools (`bToolRef`), an object mode, an optional pinned scene, add-on filter tags (`owner_ids`) and an asset-library reference. | READ `source/blender/makesdna/DNA_workspace_types.h:151` |
| Layout | `WorkSpaceLayout` → `bScreen` | A named screen layout inside a workspace. The workspace remembers the last-used layout separately for each window (`WorkSpaceDataRelation`). | READ `DNA_workspace_types.h:127`, `:223` |
| Screen | `bScreen` (an ID) | A planar subdivision made of `ScrVert` vertices, `ScrEdge` edges and `ScrArea` rectangles, plus screen-level popup regions | READ `source/blender/makesdna/DNA_screen_types.h:95` |
| Area | `ScrArea` | A rectangle bounded by four `ScrVert`s. It holds a `spacedata` list (the editors previously open here; the first is the active one), regions, handlers and action zones. | READ `DNA_screen_types.h:610` |
| Editor | `SpaceLink` subtype plus `SpaceType` callbacks | The per-area editor state and a static vtable | READ `source/blender/blenkernel/BKE_screen.hh:101` |
| Region | `ARegion` plus `ARegionType` | A sub-rectangle of an area: header, main window, toolbar, sidebar, HUD and so on. It has its own draw, layout, listener and handler callbacks, plus panel and header types. | READ `DNA_screen_types.h:811`, `BKE_screen.hh:344` |
| Panel | `Panel` plus `PanelType` | A collapsible section inside a region. Panels can have subpanels, categories (tabs), pinning, drag-reordering and instanced lists. | READ `DNA_screen_types.h:250`, `BKE_screen.hh:459` |

**Editors and regions are vtables.** `SpaceType` declares `create`, `free`, `init`, `exit`, `listener`, `deactivate`, `refresh`, `draw_pre/post`, `duplicate`, `operatortypes`, `keymap`, `dropboxes`, `gizmos`, `context`, `id_remap`, `foreach_id`, subtype get/set, name and icon getters, `blend_read_data`, `blend_write` and a `regiontypes` list (READ `BKE_screen.hh:101-200`). `ARegionType` adds `poll`, `draw`, `draw_overlay`, `layout`, `snap_size`, `listener`, `message_subscribe`, `cursor`, `on_view2d_changed`, `paneltypes` and `headertypes` (READ `BKE_screen.hh:344-460`).

**Registered editors.** `ED_spacetypes_init` registers 20 space types: outliner, view3d, graph (`ipo`), image, node, properties (`buttons`), info, file, action, NLA, script, text, sequencer, console, preferences, clip, project, status bar, top bar and spreadsheet (READ `source/blender/editors/space_api/spacetypes.cc`). The `eSpace_Type` enum has values 0 to 24, and five of them are marked deprecated (READ `source/blender/makesdna/DNA_space_enums.h:1183`).

**Region types.** There are 17 values, `RGN_TYPE_WINDOW = 0` through `RGN_TYPE_SCRUBBING = 16`. They include HEADER, TOOLS, UI (the N sidebar), TOOL_PROPS, HUD, TOOL_HEADER, FOOTER, ASSET_SHELF and XR (READ `DNA_screen_types.h:681-701`). The 3D viewport declares WINDOW, UI, TOOLS, TOOL_HEADER, HEADER, ASSET_SHELF, ASSET_SHELF_HEADER and XR (READ `source/blender/editors/space_view3d/space_view3d.cc:1701-1804`). The image/UV editor declares the same set without XR (READ `source/blender/editors/space_image/space_image.cc:1395-1475`).

### 1.2 Docking and layout editing

| Capability | Mechanism | Evidence |
|---|---|---|
| Split, join and resize | `SCREEN_OT_area_split`, `SCREEN_OT_area_join`, `SCREEN_OT_area_move` and `SCREEN_OT_edge_merge`. Each works on the vertex/edge graph. | READ `source/blender/editors/screen/screen_ops.cc` (45 `SCREEN_OT_*` registrations) |
| Drag-to-dock | `area_join` also docks. `AreaDockTarget` has the values None, Left, Right, Top, Bottom and Center, chosen by the diagonal quadrant under the cursor, with a highlight drawn even in another window (`draw_dock_win`). | READ `source/blender/editors/screen/screen_intern.hh:57-64`, `screen_ops.cc:4595-5110` |
| Tear off to a new window | `SCREEN_OT_area_dupli` | READ `screen_ops.cc` operator list |
| Swap, close and maximize | `SCREEN_OT_area_swap`, `SCREEN_OT_area_close`, `SCREEN_OT_screen_full_area`, `SCREEN_OT_back_to_previous` | READ `screen_ops.cc` operator list |
| Corner and edge gestures | Action zones (`AZONE_AREA` at corners, `AZONE_REGION` at region edges, `AZONE_FULLSCREEN`) | READ `source/blender/editors/include/ED_screen_types.hh:93-107` |
| Fixed global bars | Top bar and status bar are "global areas" with a fixed height that does not change with the window size | READ `DNA_screen_types.h:554` (`ScrGlobalAreaData`) |
| Remembered editor state | Switching an area's editor type reuses the old `SpaceLink` from `ScrArea::spacedata` | READ `DNA_screen_types.h:610-660` (comment on `spacedata`) |
| Tabs inside an area | None. An area shows one editor; `spacedata` is a history, not a tab strip. | INFERRED from the `ScrArea` struct; there is no tab field |

### 1.3 Workspaces and persistence

- Workspaces and screens are ID data blocks saved inside the `.blend` document. A user preference, `use_load_ui`, decides whether opening a file also restores its UI layout (READ `source/blender/makesrna/intern/rna_userdef.cc:7718`, `source/blender/blenkernel/BKE_global.hh:434` `G_FILE_NO_UI`).
- The default workspaces ship inside a binary `release/datafiles/startup.blend`. Versioning code patches defaults by workspace name: "UV Editing", "Texture Paint", "Shading", "Compositing", "Rendering", "Layout" and "Sculpting" (READ `source/blender/blenloader/intern/versioning_defaults.cc:84-399`).
- There are five built-in app templates: 2D_Animation, Storyboarding, Sculpting, VFX and Video_Editing (READ `versioning_defaults.cc:78-87`). Templates can override the UI through `scripts/modules/bl_app_override` (READ: the directory exists).
- The workspace tab bar is drawn by `template_ID_tabs`. Its menu offers duplicate, delete and reorder (READ `scripts/startup/bl_ui/space_topbar.py:36`, `:718-732`).

### 1.4 Mapping a Seamwright layout onto this model

| Seamwright surface | Nearest Blender precedent | Notes |
|---|---|---|
| 2D pattern editor | Image editor in UV mode (`SPACE_IMAGE`, `SI_MODE_UV`), plus `View2D` navigation | READ `versioning_defaults.cc:136-140`; `source/blender/editors/interface/view2d/view2d_ops.cc` (14 `VIEW2D_OT_*` pan, zoom and scroll operators) |
| 3D garment and avatar viewport | `SPACE_VIEW3D` | READ `space_view3d.cc` |
| Object tree | Outliner (`SPACE_OUTLINER`). Selection is synced to the scene through dirty flags (`WM_OUTLINER_SYNC_SELECT_FROM_*`, five flags). | READ `DNA_windowmanager_types.h:100-104`, `source/blender/editors/space_outliner/outliner_sync.cc` |
| Property editor | Properties editor (`SPACE_PROPERTIES`, context tabs) plus the N sidebar (`RGN_TYPE_UI`, with tabs from `PanelType::category`) | READ `BKE_screen.hh` `PanelType` fields `context`, `category` |
| Library (blocks, materials, avatars) | File browser in asset mode plus the asset shelf region (`RGN_TYPE_ASSET_SHELF`) | READ `DNA_screen_types.h:699` |
| Workspace tabs ("Draft", "Fit", "Grade", "Export") | `WorkSpace` | READ `DNA_workspace_types.h:151` |
| Status bar showing modal key hints | `SPACE_STATUSBAR` plus `WM_window_modal_keymap_status_draw` | READ `source/blender/windowmanager/WM_api.hh:2282` |

**egui and web mapping (INFERRED).**

- Blender's planar vertex/edge screen allows arbitrary T-junction layouts, but it has no tabs. `egui_tiles` and `egui_dock` give a split-tree with tabs. That is a reasonable substitute, and it is better for discoverability.
- Seamwright should keep Blender's split between editor and region. Each Seamwright editor type would declare a fixed set of region slots (header, tool shelf, sidebar, HUD, main canvas) that the docking layer cannot rearrange.
- For the browser client, the same layout tree should serialise to JSON, so desktop and web share workspace definitions.

---

## 2. The operator system: a template for an action registry

### 2.1 Operator type

The fields of `wmOperatorType` (READ `source/blender/windowmanager/WM_types.hh:1108-1235`):

| Field | Purpose |
|---|---|
| `idname`, `name`, `description`, `translation_context`, `undo_group` | Identity, label and translation |
| `poll(C)` | Whether the operator is enabled in the current context. It can set a reason message (`CTX_wm_operator_poll_msg_set` appears in 193 places in `.cc` files). The tooltip shows that reason on a disabled button (READ `source/blender/editors/interface/regions/interface_region_tooltip.cc:1323-1330`). |
| `invoke(C, op, event)` | Start the operator from an event: read the mouse, open a popup, or start modal |
| `modal(C, op, event)` | Event loop while the operator runs interactively |
| `exec(C, op)` | Run non-interactively from the stored properties. This is what redo, macros, scripting and repeat call. |
| `cancel`, `check` | Cleanup on cancel, and a property-validation hook |
| `ui`, `ui_poll`, `poll_property` | Custom drawing of the redo panel, and per-property visibility |
| `get_name`, `get_description` | Dynamic label and tooltip |
| `srna`, `prop` | The RNA property struct (the operator's parameters) and its primary enum |
| `modalkeymap` | The keymap of modal events (confirm, cancel, axis X and so on) |
| `flag` | `OPTYPE_*` flags: REGISTER, UNDO, BLOCKING, MACRO, GRAB_CURSOR_XY/X/Y, PRESET, INTERNAL, LOCK_BYPASS, UNDO_GROUPED, DEPENDS_ON_CURSOR, MODAL_PRIORITY and NODE_TOOL (14 flags; READ `WM_types.hh:188-234`) |

The return status is a bit set: `RUNNING_MODAL`, `CANCELLED`, `FINISHED`, `PASS_THROUGH`, `HANDLED` and `INTERFACE` (READ `source/blender/makesdna/DNA_windowmanager_enums.h:18-31`).

**Scale.** There are 2,111 lines calling `WM_operatortype_append(` in C++ (grep across `source/blender`). The largest prefixes are OBJECT (221), MESH (167), grease PENCIL (122), SEQUENCER (108), NODE (87), WM (71), UV (50) and SCREEN (44). There are also 172 Python `class …(Operator)` definitions in `scripts/startup/bl_operators` (READ, grep counts).

### 2.2 Undo, redo and "Adjust Last Operation"

- When an operator finishes, the window manager pushes an undo step if the operator has `OPTYPE_UNDO` (`ED_undo_push_op`). If it has `OPTYPE_UNDO_GROUPED`, it calls `ED_undo_grouped_push_op` instead, which coalesces repeated operators that share the same `undo_group` (READ `source/blender/windowmanager/intern/wm_event_system.cc:1292-1360`).
- Operators flagged REGISTER or UNDO are recorded, and the HUD region (`RGN_TYPE_HUD`) is shown (`ED_area_type_hud_ensure`). Its panel is drawn automatically from the operator's RNA properties (`template_operator_redo_properties` → `uiDefAutoButsRNA`) (READ `source/blender/editors/interface/regions/interface_region_hud.cc:150-192`, `source/blender/editors/interface/templates/interface_template_operator_property.cc:135`).
- Redo works like this: pop the undo step, then call `exec` again with the edited properties. If that fails, redo the undo (READ `source/blender/editors/undo/ed_undo.cc:879-950`, `ED_undo_operator_repeat`). **Redo is only correct if `exec` is a pure function of (pre-state, properties).** That is the contract a Seamwright command must meet.
- The undo stack holds typed steps. `UndoType` has `poll`, `step_encode`, `step_decode` and `step_free` (READ `source/blender/blenkernel/BKE_undo_system.hh:152-174`). There are 14 types: armature, curve, font, lattice, metaball, mesh, curves, point cloud, grease pencil, image, sculpt, particle, paint curve and text. A "memfile" type serialises the whole document for global undo (READ `source/blender/editors/undo/undo_system_types.cc:32-59`). The defaults are `undosteps = 32` and `undomemory = 0` (READ `source/blender/makesdna/DNA_userdef_types.h:1144-1145`).

### 2.3 Event dispatch

- There are five handler types: GIZMO, UI, OP (modal operator), DROPBOX and KEYMAP (READ `source/blender/windowmanager/wm_event_system.hh:34-40`).
- Dispatch order per event: window modal handlers (popups and running modal operators) → the region under the cursor → its area → window-level handlers (READ `wm_event_system.cc:4360-4470`).
- The region under the cursor becomes the context (`CTX_wm_region_set(C, region_event_inside(C, event->xy))`). **Operators act on whatever editor is under the mouse** (READ `wm_event_system.cc:4362`). This "hover targets the action" model is central to Blender and is a touch problem (see §5.6).
- Editors redraw through notifiers. There are 29 `NC_*` categories, among them `NC_GEOM`, `NC_OBJECT`, `NC_SPACE` and `NC_WM`. Each space and region type has a `listener` that tags redraws (READ `WM_types.hh`, the `#define NC_*` lines). A separate message bus subscribes to RNA property paths (`WM_msg_subscribe_rna`, `WM_msg_publish_rna`; READ `source/blender/windowmanager/message_bus/wm_message_bus.hh:242-250`).

### 2.4 Keymaps

| Aspect | Detail | Evidence |
|---|---|---|
| Item | An operator `idname` plus stored operator properties, an event `type`, `val` (PRESS, RELEASE, CLICK, DBL_CLICK, PRESS_DRAG with an 8-way `direction`), and the modifiers shift, ctrl, alt, oskey and hyper (each can be ANY, NOTHING or HELD) plus a raw-key modifier | READ `DNA_windowmanager_types.h:345-400` |
| Map | A named list scoped by `spaceid` and `regionid`, with a `poll` function, an `owner_id` (for add-on filtering) and `modal_items` | READ `DNA_windowmanager_types.h:419-450` |
| Layers | Three key configurations: default, add-on and user. User edits are stored as **diff items** (`wmKeyMapDiffItem` with remove and add), so built-in defaults can change without losing user edits. | READ `DNA_windowmanager_types.h:409-417`, `:113-166` |
| Default data | `scripts/presets/keyconfig/keymap_data/blender_default.py`: 9,394 lines, 260 `km_*` builders, 34 modal keymaps. A `Params` class exposes about 30 options (`select_mouse`, `spacebar_action`, `use_pie_click_drag`, `use_alt_navigation` and others). | READ, grep counts |
| Presets | `Blender.py`, `Blender_27x.py` and `Industry_Compatible.py` | READ `scripts/presets/keyconfig/` |
| Generic data-path ops | 68 keymap items call `wm.context_toggle` with an RNA path. For example, Shift+Alt+Z toggles `space_data.overlay.show_overlays`. | READ `blender_default.py:1565-1571`, grep count |
| Modal maps | Transform alone has about 40 modal items: `TFM_MODAL_CONFIRM`, `AXIS_X`, `PLANE_Z`, `PRECISION`, `SNAP_TOGGLE` and others | READ `source/blender/editors/transform/transform.hh` |

### 2.5 Command search

- F3 (or Space, depending on the keymap) opens `WM_OT_search_menu`, described as "Pop-up a search over all menus in the current context". It searches the **menu tree**, and each result shows its menu path (READ `source/blender/windowmanager/intern/wm_operators.cc:2190`, `source/blender/editors/interface/templates/interface_template_search_menu.cc`, `blender_default.py:713-798`).
- Raw operator search (`WM_OT_search_operator`) is added to results only when Developer Extras is on (`USER_DEVELOPER_UI`) (READ `interface_template_search_menu.cc:920-931`). `OPTYPE_INTERNAL` removes an operator from search (READ `source/blender/makesrna/intern/rna_wm.cc:585`).
- Results are ranked by word groups, with extra weight on the highlighted menu part. Deprecated items sink to the bottom, and recently chosen items are boosted. The recency cache is written to a file and survives restarts (READ `source/blender/blenlib/BLI_string_search.hh:20-60`, `source/blender/editors/interface/interface_string_search.cc:21-110`).

**Lesson (INFERRED).** Because search goes through menus, anything not placed in a menu cannot be found. That enforces the "every action lives in a menu" rule from the desktop-ux playbook, but it requires every operator to be menu-placed. Seamwright should search its action registry directly and show the menu path as a breadcrumb.

---

## 3. Data-driven UI (RNA)

### 3.1 RNA: a reflection layer generated at build time

- `makesrna` is a build-time code generator. Each `rna_<x>.cc` definition file produces a generated `rna_<x>_gen.cc` (READ `source/blender/makesrna/intern/CMakeLists.txt:149`, `:403-406`). There are 111 `rna_*.cc` files, about 8,449 `RNA_def_property(` calls and about 1,056 `RNA_def_struct(` calls (grep counts).
- Property types are BOOLEAN, INT, FLOAT, STRING, ENUM, POINTER and COLLECTION. There are 15 units (LENGTH, AREA, MASS, ROTATION, TIME, TEMPERATURE and others) and about 40 subtypes (FILEPATH, PERCENTAGE, FACTOR, ANGLE, DISTANCE, COLOR, COLOR_GAMMA, TRANSLATION, DIRECTION, EULER, QUATERNION, XYZ_LENGTH, PIXEL, MASS and others). Flags include EDITABLE, ANIMATABLE, HIDDEN, SKIP_SAVE, PROPORTIONAL, ENUM_FLAG, REGISTER and others, 26 in all (READ `source/blender/makesrna/RNA_types.hh:209-520`).
- Every property has a UI name, a description, a soft/hard range, step, precision, an update callback and an optional `poll`. The same metadata drives widgets, tooltips, Python access, animation (keyframes and drivers), library overrides and undo (INFERRED from the uses shown in §3.2-3.6).

### 3.2 Layouts that choose widgets from metadata

- `Layout::prop(ptr, propname, …)` picks the button type from the property's type and subtype. A boolean becomes a checkbox or toggle. An enum becomes a dropdown, an expanded row (`ButtonType::Row`) or tabs. A number becomes a numeric field or a `NumSlider` for factors. A pointer becomes an ID search field. A colour becomes a swatch (READ `source/blender/editors/interface/interface_layout.cc:780-860`, `:1050-1072`, `:2288-2395`).
- The composition API: `row`, `column`, `column_flow`, `split`, `box`, `panel`, `panel_prop`, `label`, `menu`, `op` (an operator button that returns a property pointer so callers can preset its arguments), `popover`, `prop_enum`, `prop_tabs_enum` and others. `use_property_split` gives the label | value two-column layout. `use_property_decorate` adds the keyframe "decorator" dot (READ `source/blender/editors/include/UI_interface_layout.hh:247-666`).
- **The rendering model is close to egui.** Panel `draw` callbacks rebuild `Block`s and buttons on every redraw. New buttons are then matched against the previous block (`but_update_from_old_block`) to keep state such as text editing and drag (READ `source/blender/editors/interface/interface.cc:1126-1153`). Redraws are tagged by notifiers rather than run every frame (READ §2.3).

### 3.3 Panels and templates

- `PanelType` has `idname`, `label`, `category` (a sidebar tab), `context` (a properties-editor tab), `parent_id` (a subpanel), `owner_id`, `poll`, `draw`, `draw_header`, `draw_header_preset`, `reorder` and instanced-list expand flags (READ `BKE_screen.hh:459-560`). Panels can be dragged to reorder and pinned (`PNL_PIN`) (READ `DNA_screen_types.h`, `ePanel_Flag`).
- There are 40 template source files under `source/blender/editors/interface/templates/`: ID selector, list, modifiers, constraints, colour ramp, curve mapping, keymap, operator properties, search, recent files, running jobs and others (READ the directory listing).
- `uiList` handles flat collections with custom `draw_item`, `filter_items` and filter UI (READ `BKE_screen.hh:726`; `scripts/startup/bl_ui/generic_ui_list.py`).
- **The view framework.** `AbstractView` and `AbstractViewItem` provide state that persists across reconstruction, plus renaming, custom context menus, notifier listening, drag controllers and drop targets. Tree and grid views derive from them (READ `source/blender/editors/include/UI_abstract_view.hh` header comment, `UI_tree_view.hh`, `UI_grid_view.hh`). Users include bone collections, grease pencil layers, light linking, the node-tree interface, shape keys, asset catalogs and the spreadsheet dataset (READ, grep for subclasses).

### 3.4 Tooltips and the universal context menu

- A tooltip contains the description, a "Shortcut:" line found by reverse keymap lookup, "Shortcut Cycle" and "Shortcut Hold" lines, a "Python:" line with the data path or operator call, and the disabled reason from `poll` (READ `interface_region_tooltip.cc:415-1427`).
- Right-clicking **any** RNA-backed button offers keyframe insert/delete/clear, driver add/copy/paste/delete, "Copy Data Path" and "Copy Full Data Path", "Reset to Default Value", "Assign Value as Default", library override, "Add to Quick Favorites", shortcut assign/remove, "Online Manual" and "Online Python Reference" (READ, the label strings in `source/blender/editors/interface/interface_context_menu.cc`).

### 3.5 Drivers: the precedent for parametric drafting

- Driver types are AVERAGE, PYTHON, SUM, MIN and MAX. Variable types are SINGLE_PROP (any RNA path), ROT_DIFF, LOC_DIFF, TRANSFORM_CHAN and CONTEXT_PROP (READ `source/blender/makesdna/DNA_anim_enums.h:213-276`).
- A "simple expression" evaluator handles a Python-like subset without running Python. It supports literals, `pi`, comparisons, `and`, `or`, ternary, `min`, `max`, trigonometric functions, `sqrt`, `pow`, `fmod` and similar (READ `source/blender/blenlib/intern/expr_pylike_eval.cc:6-25`, used from `source/blender/blenkernel/intern/fcurve_driver.cc:1127-1155`). Full Python drivers are gated by script auto-execution (`USER_SCRIPT_AUTOEXEC_DISABLE`; READ `DNA_userdef_types.h:57`).

**Lesson (INFERRED).** Pattern drafting is "geometry as a function of measurements". Drivers (an RNA path plus a safe expression) are a direct conceptual precedent: a measurement table becomes driver variables, and a pattern parameter becomes the driven property. Seamwright should give its expression language the same sandboxed, non-Turing-complete subset.

### 3.6 What a Rust equivalent looks like (INFERRED)

| RNA concept | Rust and Seamwright equivalent | Notes |
|---|---|---|
| `StructRNA` and `PropertyRNA` generated by `makesrna` | A derive macro that emits a static `TypeSchema` (fields, kind, unit, subtype, range, step, precision, label, description, flags) plus get/set accessors | Similar in spirit to `bevy_reflect`, but with UI metadata as first-class attributes. Do not depend on runtime string reflection for hot paths. |
| RNA path (`pieces["Front"].seam_allowance`) | A typed `PropPath` that is serialisable over the wire | The one address used by undo, drivers, keymaps (`context_toggle`), tooltips ("copy path"), server sync and mods |
| Update callbacks and notifiers | Change events published per path to a message bus | The same bus feeds egui redraw and websocket sync to the browser client |
| `Layout::prop` widget selection | `ui.prop(&ptr, "field")` in egui; a schema-driven form renderer in the web client | One schema serves two renderers. That is the main reason to choose schema over hand-written panels. |
| Operator properties (`srna`) | Command argument structs with the same derive | Gives automatic redo panels, presets and scripting for free |
| Dynamic properties added at runtime (`bpy.props`, IDProperties) | Mod-declared schemas registered at load time | Needed for the modding goal |

---

## 4. Viewport interaction

### 4.1 Selection

- There are five selection operations: ADD, SUB, SET, AND and XOR (`eSelectOp`; READ `source/blender/editors/include/ED_select_utils.hh:38-43`).
- Gestures are box, circle, lasso, polyline and straight-line, provided by window-manager gesture operators (READ `source/blender/windowmanager/intern/wm_gesture_ops.cc`; cancel functions at `WM_api.hh:1706-1748`).
- The 3D viewport picks through GPU select or selection buffers (25 references in `source/blender/editors/space_view3d/view3d_select.cc`, grep).
- Click and drag are told apart by `KM_PRESS_DRAG` plus drag thresholds, which are configurable separately for mouse and tablet (`drag_threshold_mouse` and `drag_threshold_tablet`; READ `rna_userdef.cc:6929-6946`).

### 4.2 Transform

- Transform is one generic modal operator family. A **mode** comes from `TFM_*` (translation, rotation, resize, to-sphere, shear, bend, shrink-fatten, tilt, trackball, push-pull, edge and vertex slide, mirror and more). A **data converter** is a `TransConvertType`, with about 31 converters for object, mesh, mesh UV, curve, node, sequencer, tracking and others (READ `source/blender/editors/transform/` file list; grep of `TransConvertType_*` definitions; `transform_convert.cc:729`).
- Inside the modal operator, the user gets axis and plane constraints, typed numeric input, precision (Shift), proportional editing (with a resizable radius), snap toggling and passthrough navigation. All of these come from modal keymap items (READ `TFM_MODAL_*` in `transform.hh`).
- Snapping targets include grid, increment, point, edge, edge midpoint, edge endpoint, edge perpendicular, face, face midpoint, volume and origin, plus filters for edited, non-edited and selectable elements (READ `SCE_SNAP_TO_*` in `source/blender/makesdna/`).

**Lesson (INFERRED).** The modes × converters matrix is the right structure for Seamwright. Pattern points, curve handles, whole pieces, grain lines, 3D arrangement points and avatar pins all become converters, so one "move, rotate, scale with constraints, snap and numeric input" implementation serves both editors.

### 4.3 Gizmos and tools

- The gizmo system consists of `wmGizmoType`, `wmGizmoGroupType` and `wmGizmoMap`. A gizmo binds to **target properties**, which are RNA properties or custom get/set functions, or it launches an operator (READ `source/blender/windowmanager/gizmo/WM_gizmo_types.hh:320-440`). The library has nine gizmo types: arrow3d, blank3d, button2d, cage2d, cage3d, dial3d, move3d, primitive3d and snap3d (READ `source/blender/editors/gizmo_library/gizmo_types/`). There are 62 gizmo-group registrations (grep `WM_gizmogrouptype_append`).
- The tool system is defined in Python. A `ToolDef` has `idname`, `cursor`, `widget` (gizmo group), `keymap`, `data_block`, `operator` and `draw_settings` (READ `scripts/startup/bl_ui/space_toolsystem_common.py:57-114`). There are 182 built-in tool idnames (grep `idname="builtin` in `space_toolsystem_toolbar.py`). The active tool is stored per workspace and per mode (`bToolRef`; READ `DNA_workspace_types.h:69`).

### 4.4 Navigation

- 3D navigation is split into operators: rotate (orbit), move (pan), zoom, dolly, roll, fly, walk, NDOF, smooth view, view all, view axis, camera, center cursor/pick and zoom border (READ the `source/blender/editors/space_view3d/view3d_navigate_*.cc` file list).
- Preferences include `use_rotate_around_active`, `use_zoom_to_mouse`, `use_auto_perspective`, `use_mouse_depth_navigate`, `view_rotate_method`, `invert_mouse_zoom`, `use_mouse_continuous` and 20 `ndof_*` settings (READ `rna_userdef.cc`, grep).
- A clickable navigation gizmo (orbit by dragging the axis ball, pan and zoom buttons) lets users navigate without a middle mouse button (READ `view3d_gizmo_navigate.cc`; the behaviour is INFERRED from the file name and gizmo type, and the drawing code was not read).
- 2D editors share `View2D`, with 14 `VIEW2D_OT_*` operators: pan, edge pan, scroll in four directions, zoom in and out, zoom, zoom border, NDOF, smooth view, scroller activate and reset (READ `view2d_ops.cc`).

### 4.5 Overlays

- Each 3D view has a `View3DOverlay` struct with general and edit-mode flags. Seams are on by default in the edit overlay (`V3D_OVERLAY_EDIT_SEAMS`; READ `source/blender/makesdna/DNA_view3d_types.h:649-655`). There are 45 `V3D_OVERLAY_*` enum values (grep).
- Global switches: all overlays (`V3D_HIDE_OVERLAYS`, Shift+Alt+Z) and gizmos (`V3D_GIZMO_HIDE`, Ctrl+`) (READ `DNA_view3d_types.h:187`, `:403`; `blender_default.py:1568-1571`).

### 4.6 The UV editor: Blender's synchronised 2D↔3D precedent

This is the closest existing analogue to Seamwright's pattern window ↔ 3D window synchronisation.

| Aspect | How Blender does it | Evidence |
|---|---|---|
| Shared model | Both editors show the **same** edit-mesh (BMesh). Editors do not talk to each other directly. An edit tags the dependency graph and sends `NC_GEOM \| ND_SELECT`, and the image-space and region listeners redraw. | READ `source/blender/editors/uvedit/uvedit_select.cc:3197-3198`, `space_image.cc:294-390`, `:914-945` |
| Sync switch | `UV_FLAG_SELECT_SYNC` in the scene-wide `ToolSettings`, on by default. Other flags: island select and show same image. | READ `source/blender/makesdna/DNA_scene_types.h:2094-2101`, `:2271` |
| One-to-many mapping | One 3D vertex has several UV corners, one per face corner, split at seams. A 3D-selected vertex "may only have some of its UV vertices selected", so Blender keeps a **second** per-corner UV selection (`BM_ELEM_SELECT_UV`, `BM_ELEM_SELECT_UV_EDGE`) with a validity flag (`BMesh::uv_select_sync_valid`). Syncing 3D→UV "may be lossy". The code calls this "quite involved", and says the last resort is to clear and rebuild from the mesh selection. | READ `source/blender/bmesh/intern/bmesh_uvselect.hh:20-110`, `source/blender/bmesh/bmesh_class.hh:375-389` |
| Flushing rules | Explicit "flush up" (vertex → edge/face) and "flush down" (face → edge/vertex) rules per select mode. Hidden geometry is treated as unselected. | READ `bmesh_uvselect.hh:55-100` |
| Picking across the split | `uv_find_nearest_loop_from_vert` and `uv_find_nearest_loop_from_edge` choose which UV copy is meant when a 3D element is active | READ `uvedit_select.cc:1600-1640` |
| 3D-side helper API | "UV Select Abstraction API … exists to support selecting UVs from the 3D viewport" (`UVSyncSelectFromMesh`) | READ `uvedit_select.cc:1883-1900` |
| Seams | A boolean edge attribute `uv_seam`. It can be marked from 3D (`MESH_OT_mark_seam`) or from the UV editor (`UV_OT_mark_seam`, "Mark selected UV edges as seams"). Seams can also be **derived** from 2D islands (`UV_OT_seams_from_islands`). | READ `source/blender/blenkernel/intern/mesh_remap.cc:1346`, `source/blender/editors/uvedit/uvedit_ops.cc:2579`, `:2678` |
| Pins | A per-UV-map boolean attribute named `.pn.<uvmap>` (`BKE_uv_map_pin_name_get`). `UV_OT_pin` and `UV_OT_select_pinned` operate on it. | READ `source/blender/blenkernel/intern/attribute.cc:1001-1008`, `uvedit` operator list |
| Live solve during edit | Moving pinned UVs re-solves the unwrap live on a timer during transform (`ED_uvedit_live_unwrap_begin`, `_re_solve`, `_end`), and reverts on cancel | READ `source/blender/editors/transform/transform_convert_mesh_uv.cc:390-467`, `source/blender/editors/transform/transform_generics.cc:821`, `source/blender/editors/transform/transform.cc:1127` |
| 3D edits fix up the 2D layout | `UVCALC_TRANSFORM_CORRECT` and `_SLIDE` / `_KEEP_CONNECTED` adjust UVs when vertices slide in 3D | READ `DNA_scene_types.h:2078-2084` |
| Outliner ↔ viewport | A separate selection copy (tree-element flags) reconciled through five `WM_OUTLINER_SYNC_SELECT_FROM_*` dirty flags | READ `DNA_windowmanager_types.h:100-104`, `outliner_sync.cc:110-145` |

**Lessons for pattern ↔ 3D sync (INFERRED).**

1. Blender's mapping (one 3D vertex to many 2D corners) is the reverse of Seamwright's. In Seamwright the 2D pattern is the source of truth. A seam joins two separate 2D edges into one 3D seam line, and one 2D piece becomes one simulated 3D panel. Whichever direction the mapping runs, it is one-to-many, so "select in A, show in B" is lossy in at least one direction.
2. Blender pays for two parallel selection states (UV and mesh, outliner and objects) with a lot of flush and resync code. Seamwright should define **one selection set over typed element ids in the garment document**, for example `PieceEdge(piece, edge)`, `PatternPoint`, `SeamPair` and `SimVertex`, and treat each view's highlight as a projection of that set. That would remove the validity-flag and dirty-flag machinery.
3. Keep Blender's "editors never talk directly; both observe the document and redraw on change" rule. It also fits the server + browser architecture, where the change stream is the sync channel.
4. Seams that can be authored from either side (mark in 3D, mark in 2D, derive from islands) and live re-solve while dragging pins are direct UX precedents for "stitch in either window" and "drag a pattern point and watch the drape update".

---

## 5. Theming, icons, fonts, HiDPI, accessibility, i18n and input

### 5.1 Theme

- `bTheme` holds a `ThemeUI` with 22 widget colour sets (`wcol_regular`, `wcol_num`, `wcol_menu` and so on) and one `ThemeSpace` per editor (18 entries, from `space_properties` to `space_spreadsheet`) (READ `source/blender/makesdna/DNA_theme_types.h:217-544`).
- `ThemeSpace` has about 101 `uchar` colour fields (grep count over lines 294-520, approximate).
- The default theme is compiled C (`release/datafiles/userdef/userdef_default_theme.c`, 904 lines). The theme presets are two XML files, `Blender_Dark.xml` and `Blender_Light.xml` (READ `scripts/presets/interface_theme/`). Themes are also an extension type (READ `scripts/templates_toml/blender_manifest.toml:69`).

### 5.2 Icons and fonts

- There are 799 SVG icons in `release/datafiles/icons_svg`. They are recoloured at runtime by rewriting fill attributes from theme colours (`svg_replace_color_attributes`; READ `source/blender/editors/interface/interface_icons.cc:1490-1594`). There are 1,043 `DEF_ICON` entries (READ `source/blender/editors/include/UI_icons.hh`) and 153 `.dat` geometry icons for brushes and tools (READ `release/datafiles/icons`).
- The icon SVGs carry no per-file licence header (READ: the grep for "license" or "SPDX" over `icons_svg` found nothing). Two file names contain "blender" (READ).
- Fonts are Inter (UI), DejaVu Sans Mono and Noto families for script coverage, including CJK, Arabic, Devanagari and emoji, all as woff2 (READ `release/datafiles/fonts/`).

### 5.3 HiDPI and density

- `ui_scale` is a user preference. `pixelsize`, `scale_factor`, `inv_scale_factor` and `widget_unit` are derived at runtime (READ `DNA_userdef_types.h:1048-1074`, `:1215`). The base `widget_unit` is 20 (READ `spacetypes.cc`, `U.widget_unit = 20`). `ui_line_width` is a separate preference (READ `rna_userdef.cc:5288`, `:6365`). `use_region_overlap` lets panels float over the viewport (READ `rna_userdef.cc:6459`).

### 5.4 Accessibility

- **There is no screen-reader integration.** A grep for `accesskit`, "screen reader", UIA, `NSAccessibility`, `atk_` and AT-SPI across `source/blender/editors`, `source/blender/windowmanager` and `intern/ghost` returned no matches (READ, negative grep).
- Keyboard reach is broad for *commands* (every operator can be bound and searched). There is no evidence of focus traversal across arbitrary widgets (INFERRED; not checked in the handler code). Axis meaning is coloured red, green and blue, and the theme can change it.

### 5.5 Internationalisation

- There are 49 `.po` files in `locale/po` (READ). Translation can be switched separately for tooltips, interface, reports and new data names (`USER_TR_*`; READ `DNA_userdef_types.h:339-347`). Operators and panels carry a `translation_context` (READ `WM_types.hh:1112`, `rna_ui.cc` `bl_translation_context`).

### 5.6 Input modalities

| Modality | Support | Evidence |
|---|---|---|
| Pen and tablet | Pressure, x/y tilt, stylus and eraser modes. On Windows the APIs are Automatic, WinPointer and Wintab. Preferences: `pressure_threshold_max`, `pressure_softness` and a tablet drag threshold. | READ `intern/ghost/GHOST_Types.hh:203-232`, `rna_userdef.cc:6963-6975` |
| Trackpad | Scroll, rotate, magnify and smart-magnify events become `MOUSEPAN`, `MOUSEZOOM`, `MOUSEROTATE` and `MOUSESMARTZOOM`. Swipe is "Reserved, not used for now". Windows uses Direct Manipulation for precision touchpads. | READ `GHOST_Types.hh:666-673`, `source/blender/windowmanager/wm_event_types.hh:66-69`, `intern/ghost/intern/GHOST_TrackpadWin32.cc` |
| Touchscreen | On Wayland, "only track one active contact point … map it to pointer motion and left-clicks. Multi-touch, pinching & swiping are not yet supported." There is no touch path in the window manager event types. | READ `intern/ghost/intern/GHOST_SystemWayland.cc:1208-1226`; `wm_event_types.hh` has no touch events (grep) |
| 3D mouse (NDOF) | Full support, with 20 preferences | READ `rna_userdef.cc` |
| Missing hardware | Emulate a 3-button mouse and emulate the numpad | READ `rna_userdef.cc:7122`, `:7145` |

**Touch gap (INFERRED from the evidence above).** Blender's interaction model assumes four things:

1. A hovering pointer, because context comes from the region under the cursor.
2. A keyboard for modal transforms: G, then X, then typed numbers.
3. A three-button mouse for navigation.
4. Modifier-click for selection operations.

Touch lacks hover, has no modifiers, and needs gestures to orbit. The navigation gizmo and the HUD redo panel are the only parts that work as they are.

---

## 6. Extensibility (the modding precedent)

| Aspect | Detail | Evidence |
|---|---|---|
| Registrable types | 29 RNA types have register functions: AddonPref, AssetShelf, FileHandler, Gizmo, GizmoGroup, Header, KeyingSetInfo, MacroOperator, Menu, Node (several kinds), NodeSocket, NodeTree, NodeTreeInterfaceSocket, Operator, Panel, PropertyGroup, RenderEngine, UIList, USDHook, wmKeyConfigPref and the node custom-group variants | READ, grep of `"rna_*_register"` in `source/blender/makesrna/intern/*.cc` |
| Class metadata | Panels use `bl_idname`, `bl_label`, `bl_space_type`, `bl_region_type`, `bl_category`, `bl_context`, `bl_parent_id`, `bl_order`, `bl_options`, `bl_owner_id`, `bl_ui_units_x` and `bl_translation_context`. Operators use `bl_idname`, `bl_label`, `bl_description`, `bl_options` (REGISTER, UNDO, UNDO_GROUPED, BLOCKING, GRAB_CURSOR, PRESET, INTERNAL), `bl_undo_group` and `bl_cursor_pending`. | READ `rna_ui.cc`, `rna_wm.cc:552-585` |
| Registration helpers | `bpy.utils.register_class`, `register_classes_factory` and `register_submodule_factory` | READ `scripts/modules/bpy/utils/__init__.py:1001-1022` |
| Hooks | 43 application callback events (`BKE_CB_EVT_*`; 44 enum entries including the `BKE_CB_EVT_TOT` terminator) exposed as `bpy.app.handlers`, plus the RNA message bus | READ `source/blender/blenkernel/BKE_callbacks.hh:118` (grep count); `wm_message_bus.hh` |
| Keymaps | Add-ons write to a dedicated add-on key configuration. User edits are layered on top as diffs. | READ `DNA_windowmanager_types.h` |
| Packaging | `blender_manifest.toml`: `id`, `version`, `type` (add-on, theme or asset-library), `blender_version_min/max`, an SPDX `license`, `platforms`, bundled `wheels`, and `[permissions]` (files, network, clipboard, camera, microphone), each requiring a reason | READ `scripts/templates_toml/blender_manifest.toml` |
| UI filtering | A workspace can show only the UI owned by selected add-ons (`owner_ids`, `WORKSPACE_USE_FILTER_BY_ORIGIN`) | READ `DNA_workspace_types.h:137-145`, `:151` |
| App templates | A whole UI can be re-skinned or overridden through `bl_app_override` | READ: the directory exists in `scripts/modules` |

**Gaps (READ and INFERRED).**

- **Add-ons cannot create new editors or region types.** There is no `SpaceType` or `ARegionType` register function in the list above (READ). Every space type is registered in C++ in `ED_spacetypes_init` (READ). Add-ons can only attach panels, menus, headers and tools to editors that already exist.
- Add-ons run in-process Python. The manifest permissions are declarations with stated reasons. Whether they are enforced was not verified (INFERRED: they are declarative).

---

## 7. Verdicts

The verdicts are ADOPT concept, PORT, REIMPLEMENT and AVOID.

| Subsystem | Verdict | egui (desktop) | Web client | What must differ for touch |
|---|---|---|---|---|
| Window/area/region/editor model | ADOPT concept | `egui_tiles` tree of editor tabs; each editor declares fixed region slots | Same layout JSON rendered by the web client | Phone: one editor full-screen with an editor switcher and sheets for regions. Tablet: at most two panes. |
| Vertex/edge screen geometry and action-zone corners | AVOID | — | — | Corner-drag split is undiscoverable and impossible on touch; use explicit split and dock commands plus tab drag |
| Workspaces (named layouts, per-workspace tool and mode, remembered per window) | ADOPT concept | Persisted with serde | Same | Workspace presets per form factor |
| Layout saved inside the document (`use_load_ui`) | AVOID as default | Store layouts in user config; offer an explicit "save layout with project" | Same | — |
| Operator type (poll, invoke, modal, exec, typed properties, flags) | ADOPT concept, REIMPLEMENT | Action registry with `poll → Result<(), Reason>`, `exec(args)`, optional interactive driver | Commands sent as messages to the server, which runs `exec` | Interactive drivers must accept gesture input, not only key events |
| `exec` as a pure function of properties, redo = undo then re-exec | ADOPT concept | Command args derive the schema; the redo HUD is auto-generated | Same panel rendered from the schema | The redo panel is touch-friendly; keep it |
| Poll reason shown as the disabled tooltip | ADOPT concept | `on_disabled_hover_text(reason)` | `title` or ARIA description | Long-press shows the reason |
| Typed undo steps per editing context plus global snapshot | ADOPT concept, REIMPLEMENT | Command-based undo with coalescing groups (`undo_group`) | Server-authoritative history | — |
| Handler order (modal → region → area → window) | ADOPT concept | Explicit focus-scoped dispatch | DOM event layers | Replace hover-targeting with explicit focus or active editor |
| Keymaps (scoped by editor/region, poll, user diffs over defaults, modal keymaps, presets) | ADOPT concept, REIMPLEMENT | Registry-driven dispatch with a clash test | Avoid browser-reserved chords | Every keymap action also needs an on-screen affordance |
| Keymap data file | AVOID porting | — | — | Blender-specific bindings |
| Menu-tree command search with recency | ADOPT concept | Search the registry directly and show the menu path as a breadcrumb | Same | Search is the best touch entry point to the full command set |
| RNA (build-time reflection with units, subtypes, ranges, update hooks, paths) | ADOPT concept, REIMPLEMENT | A derive macro emitting schemas; `ui.prop(path)` | A schema-driven form renderer | Schema hints choose touch widgets (stepper rather than drag-scrub) |
| Layout API (row, column, split, box, property split, decorators) | ADOPT concept | Maps onto egui layouts directly | CSS grid | Wider rows on touch |
| Rebuild per redraw, match old buttons for state | ADOPT concept | egui already works this way | — | — |
| Notifiers and message bus | ADOPT concept | Per-path change events | The websocket change stream | — |
| View framework (tree and grid views with persistent state, rename, drag-drop) | ADOPT concept | egui tree crate or custom code | Virtualised list | Drag handles and long-press menus |
| Universal property context menu (reset, copy path, driver, keyframe, shortcut) | ADOPT concept | Context menu from schema metadata | Same | Long-press |
| Drivers and the simple-expression subset | ADOPT concept, REIMPLEMENT | Measurement-driven parameters with a sandboxed expression language | Same evaluator (Rust → WASM) | — |
| Transform (modes × data converters, constraints, numeric input, snap targets) | ADOPT concept, REIMPLEMENT | Shared transform core for 2D pattern and 3D | Same core in WASM | Direct-manipulation handles; typed values in a sheet, not by typing mid-drag |
| Gizmos bound to properties or operators | ADOPT concept | Custom painter plus property binding | Canvas or WebGPU overlay | Larger hit radius |
| Python ToolDef tool system | ADOPT concept | Tools as registry entries (cursor, gizmo, keymap, settings panel) | Same | Toolbar always visible on touch |
| Navigation operators and preferences, navigation gizmo, View2D | ADOPT concept | Orbit, pan and zoom controllers plus a nav gizmo | Pointer Events | Native pinch, two-finger pan and rotate (Blender has none) |
| Overlays plus a global hide toggle | ADOPT concept | Per-view overlay flags | Same | Toggle button, not a chord |
| UV editor sync (shared model, notifier redraw, seams from either side, pins, live re-solve) | ADOPT concept | Garment document with one selection set | Same | — |
| Dual parallel selection states (UV and mesh, outliner) | AVOID | — | — | — |
| Theme struct (widget colour sets plus per-editor colours) | ADOPT concept | `egui::Visuals` plus per-editor tokens | CSS custom properties | — |
| Theme XML values | AVOID porting | Use an existing palette (see `ui-style-reference`) | — | — |
| SVG icons recoloured from theme | ADOPT concept | Monochrome SVGs tinted at runtime | CSS `currentColor` | — |
| Blender icon set | AVOID | — | — | Blender branding and visual identity; no per-file licence header; not garment-domain icons |
| Fonts (Inter + Noto fallback chain) | ADOPT concept | egui font fallback chain | Same font stack | — |
| HiDPI (`ui_scale`, widget unit) | ADOPT concept | `pixels_per_point` plus a user scale | CSS px plus a user scale | Density setting per form factor |
| Accessibility | AVOID (Blender has none) | AccessKit from day one | Semantic HTML and ARIA | — |
| i18n (per-category toggles, translation contexts) | ADOPT concept | Fluent or gettext keys with context | Same catalogue | — |
| Tablet pressure and tilt support | ADOPT concept | winit pen events | Pointer Events `pressure` and `tilt` | — |
| Add-on registrable types, manifest, permissions, owner filtering | ADOPT concept | A mod API that **also** registers editors and region types | Same manifest | Mods must declare touch-capable UI |
| In-process Python add-ons | AVOID | A sandboxed plugin boundary (for example WASM components); not decided here | Required for the web | — |

---

## 8. Main lessons

**What makes Blender's UI powerful (INFERRED from the evidence in §1-6).**

1. One reflection layer (RNA) feeds widgets, tooltips, Python, keymaps, drivers, animation, undo and context menus, so a new property gains all of these features at once.
2. One operator abstraction feeds menus, buttons, keymaps, search, the redo panel, macros and scripting. `exec` from properties makes redo and automation correct by construction.
3. A fully configurable, fully re-dockable layout with workspaces lets experts build task-specific screens.
4. Uniform affordances everywhere: right-click any value for reset, copy path, driver or shortcut; hover any button for its shortcut and Python path.
5. The modal transform with constraints, numeric entry and snapping makes precision work fast without leaving the viewport.

**What makes it hard to learn (INFERRED).**

1. Hover-targeted context: the same key does different things depending on which editor the pointer is over (READ: the dispatch in §2.3). Novices cannot see the target.
2. The interface is keyboard- and modal-first, so much of its power is invisible. Raw operator search is hidden behind Developer Extras (READ §2.5).
3. Layout editing by corner and edge gestures has no visible affordance (READ: action zones).
4. Dense, uniform panels with little hierarchy, and very large command counts (more than 2,000 operator registrations; READ §2.1).
5. There is no accessibility support (READ §5.4), and touch is limited to pointer emulation (READ §5.6).

**For Seamwright specifically (INFERRED).** Take the registry, reflection, redo and transform architecture. Replace hover-targeting with an explicit active editor, make every modal or keyboard power-path also available as a visible on-screen control, and design the pattern ↔ 3D sync around one selection set in a shared document.

---

## 9. Open questions for the project owner

1. **Mod-defined editors.** Should mods be able to register whole editor types and region slots, not only panels and tools? Blender does not allow this (READ §6). Allowing it shapes the docking and layout API from the start.
2. **Keymap family.** Should the default keymap be Blender-style (G, R, S, hover-targeted, modal) or industry-style (W, E, R, click-targeted)? Blender ships both (READ §2.4). The choice affects learnability and touch parity.
3. **Layout persistence.** Should layouts belong to the user, to the project document, or both? Blender stores them in the document by default (READ §1.3).
4. **Pattern ↔ 3D selection.** Is a single selection set over the garment document acceptable, or are independent per-view selections needed, as in Blender's non-sync UV mode?
5. **Reflection technology.** Should the reflection layer be a home-grown derive macro (recommended in §3.6) or an existing crate? This is a dependency decision and needs consent.
6. **Plugin boundary.** Should mods be WASM-sandboxed, which the browser client needs, or run as native in-process code on desktop? The answer constrains the action-registry ABI.
