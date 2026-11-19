# Valentina and Seamly2D as UI References for Seamwright

Research input for Seamwright UI design. Subject: the **user interface** of the two working open-source
desktop pattern-drafting applications, Valentina and its fork Seamly2D: how their windows, canvas,
tools, dialogs, data entry and cross-cutting concerns are built, what works, what does not, and what
Seamwright should adopt, re-implement or avoid in an immediate-mode Rust UI (egui) and a touch-capable
web client. Drafting *architecture* (the geometry/formula engine and file formats) is out of scope
here; it is covered by a separate study.

## 0. Conventions, Scope and Licence

* **Reference trees.** Read-only clones, not modified:
  * `<clones>/valentina` at commit `fe37c3a` (commit date 2026-10-09).
  * `<clones>/seamly2d` at commit `44037bd` (commit date 2026-10-13).
  Paths below are written `V:<path>` for `<clones>/valentina/<path>` and `S:<path>` for
  `<clones>/seamly2d/<path>`.
* **Evidence labels.** Every claim carries one of:
  * **READ** — taken from the cited file, or measured with `ls`/`grep`/`wc`/a small XML walk over
    the cited path (the measurement is named where it matters).
  * **INFERRED** — reasoning from what was read; alternatives not excluded. Verify before building
    on it.
* **No runtime observation.** Neither application was built or run. Every behaviour claim comes from
  source and `.ui` files; anything about how it *feels* in use is INFERRED.
* **Evaluation frame.** Findings are judged against the desktop-UX playbooks (panels, dialogs,
  toolbars, inspectors, outliners, viewport overlays, shortcuts, sovereign-app architecture), the
  platform-neutral principles (hierarchy, density, affordances and feedback, consistency,
  recoverability, discoverability, accessibility / POUR) and the egui implementation idioms
  (central action registry, `egui_tiles` docking, `Modal` vs `Window`, AccessKit).
* **Licence.**
  * Valentina is GPL-3.0-or-later (READ: `V:README.md` "License" section, `V:LICENSE_GPL.txt`).
    The same README lists QMuParser (BSD) and VPropertyExplorer (LGPL-2.1) as differently licensed
    components (READ).
  * Seamly2D ships the GPL v3 text as `S:LICENSE.md` (READ); its sources carry Valentina-project
    headers alongside Seamly2D ones (READ: `S:src/app/seamly2d/mainwindow.cpp` header references
    both the Seamly2D and Valentina repositories). The task brief states GPL-3.0-or-later.
  * Third-party UI pieces with their own licences are catalogued in §5.3.
  * **Consequence (INFERRED):** Seamwright (GPL-3.0-or-later) may port UI logic and GPL/MIT/LGPL assets
    from either tree, preserving notices and recording provenance per file. Assets with unclear
    provenance are flagged in §5.3 and §7.

## 1. Application Structure

### 1.1 The applications

| Suite | Application | Role | Main window | Evidence |
|---|---|---|---|---|
| Valentina | **Valentina** | Pattern drafting: draw, details (pieces), layout modes | `MainWindow` | READ `V:src/app/valentina/mainwindow.ui` |
| Valentina | **Tape** | Individual / multisize measurement file editor | `TMainWindow` | READ `V:src/app/tape/tmainwindow.ui` |
| Valentina | **Tape (known measurements)** | Editor for user-installable "known measurements" databases with diagrams | `TKMMainWindow` | READ `V:src/app/tape/tkmmainwindow.ui` |
| Valentina | **Puzzle** | Manual layout: drag pieces from a carousel onto sheets, tile, print/export | `VPMainWindow` | READ `V:src/app/puzzle/vpmainwindow.ui` |
| Seamly2D | **Seamly2D** | Pattern drafting: draft, piece, layout modes | `MainWindow` | READ `S:src/app/seamly2d/mainwindow.ui` |
| Seamly2D | **SeamlyMe** | Measurement file editor | `TMainWindow` | READ `S:src/app/seamlyme/tmainwindow.ui` |

Measured size of the UI surface (READ: `find -name '*.ui'`): Valentina 111 `.ui` files, Seamly2D 81.

The drafting window and measurement editor are **separate processes/windows** linked by commands
("Open Tape"/"Open SeamlyMe", "Edit Current", "Unload Current", "Sync") (READ: menu walk of both
`mainwindow.ui` files). INFERRED: this suits a desktop multi-window workflow but splits one mental
task (edit a measurement, see the pattern update) across two apps and a manual "Sync" step.

### 1.2 Drafting main window composition

Extracted by walking `<widget>`/`<action>`/`<addaction>` in the two `mainwindow.ui` files (READ).

| Area | Valentina | Seamly2D |
|---|---|---|
| Central | `VMainGraphicsView` (QGraphicsView) | `VMainGraphicsView` |
| Menus | File, Pattern piece, Measurements, History, Mode, Layout, Manual Layout, Watermark, Window, Help | File (+Print, Preview), Edit, View (+Point Names), Measurements, History, Tools (+Point, Line, Curve, Arc, Operations, Piece, Images, Details, Layout), Utilities, Help |
| Toolbars | files, modes, pattern (draw-block), options, tools (zoom), Point/Line/Curve/Operation/Detail tools, Selecting, Layout actions, Pen options | File, Mode, Pattern, Edit, Zoom, Toolbox (category switcher), Points, Lines, Curves, Arcs, Operations, Piece, Details, Layout, Point Name, View |
| Docks | Tool options (property browser), Layout pages, Groups, Messages, Background images, Dependencies | Tool properties, Layout pages, Groups, **Toolbox** (`QToolBox` pages: Point, Line, Curve, Arc, Operations, Piece, Images; Details; Layout), Pieces |
| Status bar | One stretch label for tool prompts + a progress bar | Message label, mouse-coordinate widget (X, Y, units), document-info button, multisize gradation combos |
| Action count | 117 `QAction`s, 104 `addaction` placements | 123 `QAction`s, 220 `addaction` placements |

Evidence for the status bars: READ `V:src/app/valentina/mainwindow.cpp` (`statusBar()->addPermanentWidget(m_statusLabel…)`, `m_progressBar`) and `S:src/app/seamly2d/mainwindow.cpp` (`addPermanentWidget(mouseCoordinates)`, `infoToolButton`, `SetGradationList`). Valentina puts mouse coordinates, an editable zoom-scale spinbox, dimension (size) controls and an "unread pattern messages" indicator in the **Options toolbar** instead (READ: `MainWindow::ToolBarOption`, `InitDimensionControls`).

**Modes.** Both windows have three modes switched from a toolbar and menu: Valentina Draw / Details / Layout (`Ctrl+W/E/L`), Seamly2D Draft / Piece / Layout (`Shift+D/P/L`) (READ: action shortcuts in both `mainwindow.ui`). Each drafting "block" is its own scene, chosen from a combobox (Valentina `m_comboBoxDraws`, Seamly2D `draftBlockComboBox`) (READ: both `mainwindow.cpp`).

**Terminology.** Valentina calls a drafting block a "Pattern piece" (menu `menuPatternPiece`, "New pattern piece") and a cut piece a "Detail"/"Workpiece" (`DialogSeamAllowance` title "Workpiece tool"). Seamly2D renames these to "Draft Block" and "Pattern Piece" (READ: action texts "New Draft Block", "New Pattern Piece"; `S:…/pattern_piece_dialog.ui` title "Pattern Piece Tool"). INFERRED: Valentina's naming makes "pattern piece" mean two different things to a sewist; Seamly2D's rename is a real clarity fix.

**Layout persistence.** Valentina saves/restores toolbar and dock state (`saveState`/`restoreState` with a version key) (READ: `V:…/mainwindow.cpp`); Seamly2D restores window state and tabifies Groups with Tool properties, with dock tabs on the outer edge (READ: `S:…/mainwindow.cpp` `tabifyDockWidget`, `setTabPosition`). Neither offers named workspaces or a "reset layout" command (READ: no such action in either menu walk).

### 1.3 Measurement editor composition

Tape and SeamlyMe share a master-detail layout: a searchable measurement table on the left, a "Details" group on the right with name, full name, formula (with value preview and function wizard), base value, per-dimension shifts, description; an "Information" tab with file type, path, measurement system and customer fields (READ: `V:src/app/tape/tmainwindow.ui`, `S:src/app/seamlyme/tmainwindow.ui`). Valentina's search bar has case, whole-word, regex and Unicode-property toggles plus search history (READ). Valentina Tape supports up to three dimensions (A/B/C shifts) and per-measurement dimension and alias; SeamlyMe has two (sizes, heights) (READ: field names in both `.ui`). Adding a known measurement opens a database dialog with a search, a tree and a **diagram preview** (READ: `S:src/app/seamlyme/dialogs/database_dialog.ui`; `V:src/app/tape/dialogs/dialogmdatabase.ui`).

### 1.4 Puzzle (manual layout) composition

Menus File / Sheet / Layout / Watermark / Window / Help; a piece **carousel** dock (drag source); a Properties dock with four icon tabs (current piece, sheet, tiles, layout) and a piece-transformation tab pair (Translate, Rotate); toolbars for zoom, scale, undo commands and Z-order (READ: `V:src/app/puzzle/vpmainwindow.ui`). Scene keyboard: Delete/Backspace remove, arrow keys nudge, `[`/`]` rotate, Home/End/PageUp/PageDown for Z-order (READ: `V:src/app/puzzle/scene/vpmaingraphicsview.cpp` `keyPressEvent`). Pieces support "sticky edges" (snap to neighbours) with a drawn sticky path (READ: `V:src/app/puzzle/scene/vpgraphicspiece.cpp`). Seamly2D has no Puzzle equivalent; its layout is automatic only (READ: no manual-layout app or menu in `S:src/app`).

## 2. The Drafting Canvas

### 2.1 Scene/view model

* Retained-mode `QGraphicsScene` per drafting block, shown in one `VMainGraphicsView`; geometry items are `QGraphicsItem` subclasses (`VSimplePoint`, `VSimpleCurve`, `VControlPointSpline`, `VGraphicsSimpleTextItem` labels, piece items) (READ: `V:src/libs/vwidgets/` file list; same set in `S:src/libs/vwidgets/`).
* Points and handles are drawn at **constant screen size**: `ScaledRadius(scale)` divides the default pixel radius by the zoom scale (READ: `V:src/libs/vwidgets/global.cpp`; `VScaledLine`, `VScaledEllipse` in `scalesceneitems.h`). The same radius (×1.5) is the click tolerance when finishing an interactive tool (READ: `DialogEndLine::ShowDialog`).
* Label visibility depends on label font size and zoom, recomputed on scale change (READ: comment in `MainWindow::ToolBarTools`, `V:…/mainwindow.cpp`).
* Scene colours come from a JSON **role-token** sheet per light/dark theme: `ToolStyle` (PatternColor, PointColor, LabelHoverColor, VisMainColor, VisSupportColor1–4, ControlPointColor…), `PatternPieceStyle`, `ManualLayoutStyle` (sheet border, margin, grid, piece ok/error/hover/handle colours), including `ColorAdjustments` that remap a user-chosen "black" line to a light colour on dark backgrounds (READ: `V:src/libs/vmisc/share/resources/scenestyle/dark/style.json`). Seamly2D instead exposes scene colours as individual preferences (background, zoom rubber band positive/negative, point names default/hover, axis origin, selection primary/secondary/tertiary) (READ: `S:…/configpages/preferencesgraphicsviewpage.ui`).

### 2.2 The modal tool workflow (Valentina, representative: "Point at distance and angle")

Traced through `V:src/app/valentina/mainwindow.cpp` (`ToolEndLine`, `SetToolButton`, `SetToolButtonWithApply`), `V:src/libs/vtools/dialogs/tools/dialogendline.cpp` and `V:src/libs/vtools/visualization/line/vistoolendline.cpp` (all READ):

1. **Arm.** Clicking the tool action cancels any current tool, records it as the "last used tool" (re-armable with `L`), sets a per-tool **cursor icon** (if Pointer mode = Tool icon), writes a **prompt** to the status label ("Select point"), and constructs the tool's dialog **hidden**. Defaults for line type and colour come from the global Pen options toolbar.
2. **Pick.** The scene emits `ChoosedObject(id, type)`; the dialog's `ChosenObject` is a small state machine that accepts only the expected object type, fills its combobox, and advances. Every tool has a typed prompt sequence (READ: 48 prompts in `SetToolButton*` calls, e.g. Bisector "Select first point of angle", Arc "Select point of center of arc", Point of intersection "Select point for X value (vertical)", Piece "Select main path objects clockwise", operations "Select one or more objects, Enter – confirm selection").
3. **Preview.** After the last required pick, a `Visualization` subclass draws a live rubber-band preview following the mouse, in the theme's "Vis" colours, and streams a rich status-bar tooltip with live values and modifier hints: "angle = …°, length = …; **Shift** – sticking angle, **Enter** – finish creation" (READ: `VisToolEndLine::RefreshGeometry`).
4. **Commit gesture.** A click (ignored if inside the base point's hit radius, and ignoring the first release so a label click does not commit) or Enter ends the interactive phase; the preview's measured length and angle are written into the dialog's formula fields.
5. **Dialog.** The dialog is then shown **modal** (`setModal(true)` in `FinishCreating`) with formula fields, live evaluated values, name, line type, colour and a Notes tab; OK / Apply / Cancel (READ: `dialogendline.ui`, `DialogTool::InitOkCancelApply`). Esc anywhere returns to the Arrow tool (`MainWindow::keyPressEvent`).
6. **"Interactive tools" off** (`Ctrl+D` toggle): after the picks the dialog opens immediately, skipping the mouse-defined value (READ: `ChosenObject` calls `FinishCreating()` when `!IsInteractiveTools()`).

While a tool is being created, the Dependencies dock blocks deletions so a reparse cannot destroy the open dialog's preview (READ: `SetToolCreationActive(true)` in `SetToolButton`).

**Editing an existing object** uses the same dialog: right-click → context menu "Options / Add to group / Remove from group / Show label / Restore label position / Delete" → modal dialog, with **undo/redo blocked while it is open** (READ: `V:src/libs/vtools/tools/drawTools/vdrawtool.h` `ContextMenu`, `ShowOptionsDialog`, `BlockUndoRedoWhileDialogOpen`). Alternatively the selected object's parameters can be edited **in place in the Tool options dock** (§3.5).

**Seamly2D differences** (READ): the tool dialogs are **not** set modal (no `setModal` in `S:src/libs/vtools/dialogs/tools/dialogtool.cpp`, `dialogendline.cpp`, or `tools/drawTools/vdrawtool.h` by grep; `vdrawtool.h` calls `m_dialog->show()`), and every tool dialog calls `setDialogPosition()` which places it at a user-chosen screen corner, centre or offset, optionally on a second monitor (READ: `DialogTool::setDialogPosition`, preference page "Dialogs: Open on second monitor if available, Position…"). INFERRED: this keeps the canvas pannable and unobscured while a dialog is open — a direct fix for a Valentina pain point.

### 2.3 Snapping, constraints and selection

* **Object snapping** is implicit: picks hit existing points/curves only; there is no free-coordinate placement except the single base point and interactive control handles (READ: `ChosenObject` accepts only `SceneObject` ids; INFERRED from the absence of any coordinate-entry pick in `SetToolButton`).
* **Angle constraint:** holding Shift snaps the preview angle down to a multiple of 5° (READ: `Visualization::CorrectAngle` returns `floor(|angle|/5)*5`; used in `vistoolendline`, `visline`, `vistoolrotation`, `vistoolmove`, arc tools). Seamly2D has a preference "Constraints: Use CTRL modifier, Angle Step" and a setting `getConstrainValue()`, but **no visualization code reads it**: Seamly2D's `vistoolendline.cpp` still hard-codes Shift and `CorrectAngle` (READ: grep for `getConstrainValue` finds only the settings class and the preference page). A dead preference.
* **No grid, no rulers, no guides** in either drafting view (READ: grep for `grid`/`drawBackground`/`ruler` in both `vmaingraphicsview.cpp` and `vmaingraphicsscene.cpp` returns nothing). Puzzle draws a sheet grid and tile grid (READ: `ManualLayoutStyle.SheetGridColor`, `vpgraphicstilegrid.cpp`). Seamly2D has an "Axis Origin" toggle (`V, A`) (READ: action list).
* **Selection:** left-drag rubber band (`QGraphicsView::RubberBandDrag`) or a custom rubber band that emits scene rectangles for the Group/operation tools (READ: `VMainGraphicsView::mousePressEvent`, `AllowCustomRubberBand`). Hit priority favours spline control points over other items (READ: `PrioritizeItems`).

### 2.4 Zoom, pan and navigation

| Feature | Valentina | Seamly2D | Evidence |
|---|---|---|---|
| Wheel | Ctrl+wheel zooms about cursor; wheel scrolls; Shift+wheel scrolls horizontally; animated scrolling with configurable duration/interval/acceleration | Same; zoom modifier configurable (wheel-only zoom allowed); configurable speed | READ `V:src/libs/vwidgets/vmaingraphicsview.cpp` `GraphicsViewZoom::eventFilter`; `S:…/vmaingraphicsview.cpp` `getZoomModKey` |
| Pan | Middle-drag on empty canvas | Middle-drag; **Pan tool** (`Z, P`); **Space-hold pan** (preference) | READ both `mousePressEvent`; `S:…/mainwindow.cpp` `keyPressEvent` |
| Zoom commands | In, Out, Original, Fit best, Fit best current block; double-click fit (preference); editable scale spinbox | In, Out, 100 %, Fit all, **Previous**, **Selected**, **Area** (rubber-band with distinct positive/negative colours), **Point** | READ action lists; `zoomToAreaEnabled`, rubber-band colour settings |
| Gestures | Pinch grabbed; touch events **disabled** on Qt 6 (`WA_AcceptTouchEvents=false`, QTBUG-103935) | Pinch and pan gestures grabbed; touch events disabled | READ both `GraphicsViewZoom` constructors |
| Coordinates | X, Y in pattern units, **truncated to integers** (`static_cast<qint32>`) in the Options toolbar | X, Y, units in a status-bar widget | READ `MainWindow::MouseMove`; `S:src/libs/vwidgets/mouse_coordinates.ui` |

### 2.5 Overlays and on-canvas handles

* Curve control points (`VControlPointSpline`) are draggable on canvas; "Show Curve Details" (`F2`) toggles them in Valentina, "Curve Control Points" (`V, C`) in Seamly2D (READ: action lists).
* "Free curve mode" changes drag semantics: with it on, the curve updates live and a single undo command is pushed on release; with it off an undo command is pushed per move event (READ: `V:src/libs/vtools/tools/drawTools/toolcurve/vtoolspline.cpp` `ControlPointChangePosition`). Whether those per-move commands merge was not verified.
* Point labels are separate draggable text items with their own context menu ("Show label", "Restore label position") (READ: `vdrawtool.h`, `vgraphicssimpletextitem.cpp`).
* View toggles: Valentina — segment labels, main path, boundary with notches, accuracy radius, hide labels, label font ±; Seamly2D — wireframe, control points, axis origin, seam allowance, grainlines, labels, point-name text size ±, "use tool colour" for names (READ: action lists).
* Background images: Valentina has a dock with per-image controls and an add dialog; Seamly2D has an "Import Image" tool with an image dialog (READ: `V:…/vwidgetbackgroundimages.ui`, `V:…/dialogaddbackgroundimage.ui`; `S:src/libs/tools/images/image_dialog.ui`).
* Puzzle pieces have on-canvas rotate handles drawn as HiDPI-aware pixmaps; Shift changes the transformation origin, Ctrl modifies rotation (READ: `V:src/app/puzzle/scene/vpgraphicspiececontrols.cpp` lines using `ShiftModifier`/`ControlModifier`/`devicePixelRatio`).

## 3. Tool Palette, Tool Dialogs and Data Views

### 3.1 The tool palette

* **Valentina:** five category toolbars (Point, Line, Curve, Operation, Detail) populated in code. With the preference **"Use tool groups"** each category collapses into `VToolButtonPopup` split buttons (default action + drop-down menu, group tooltip such as "Point at a given distance tools", "Curves and arcs tools", "Flipping objects tools"); without it every tool is a flat button (READ: `MainWindow::ToolBarDrawTools`). Toolbar text-under-icon ("recommended for beginners") and icon size are preferences (READ: `preferencesconfigurationpage.ui`). Draw tools are **not** in any menu (READ: menu walk lists no tool actions).
* **Seamly2D:** a **Toolbox dock** (`QToolBox` accordion pages Point 11, Line 2, Curve 8, Arc 9, Operations 7, Piece 4, Images 1; plus Details and Layout boxes) **and** per-category toolbars **and** a full Tools menu with sub-menus — every tool reachable three ways, each with a default shortcut (READ: `mainwindow.ui` toolbox walk and menu walk).

### 3.2 Tool dialogs — full catalogue

Extracted by walking every `V:src/libs/vtools/dialogs/tools/**/*.ui` for window title and label texts (READ). Parameter pattern key: **F** = formula field(s) with live value; **P** = object pickers (filterable comboboxes, `MakeFilterableComboBox` in `dialogtoolbox.cpp`); **A** = attributes (line type/pen style, colour, approximation scale, alias); **L** = ordered list editor. Seamly2D equivalents are listed where the file exists (READ: `S:src/libs/vtools/dialogs/tools/`).

| Valentina dialog (title) | Parameters | Pattern | Seamly2D equivalent |
|---|---|---|---|
| Point at distance and angle | length, angle, base point, label, line type, colour | F P A | `dialogendline` "Point - Length and Angle" |
| Point at distance along line | length, first/second point, label | F P A | `dialogalongline` |
| Midpoint (built from AlongLine) | first/second point | P A | built via `Midpoint` tool |
| Point along perpendicular | length, two points, additional angle | F P A | `dialognormal` |
| Point along bisector | length, three points | F P A | `dialogbisector` |
| Special point on shoulder | length, three points | F P A | `dialogshoulderpoint` |
| Perpendicular point along line (height) | base point, line points | P A | `dialogheight` |
| Line between points | first/second point, line type, colour | P A | `dialogline` |
| Point at line intersection | two lines' points | P | `dialoglineintersect` |
| Point intersect line and axis | angle, axis point, line points | F P A | `dialoglineintersectaxis` |
| Point intersect curve and axis | angle, axis point, curve, sub-curve names/aliases | F P A | `dialogcurveintersectaxis` |
| Point at intersection of arc and line | radius, centre, line points | F P | `intersect_arc_line_dialog` |
| Point from X and Y of two other points | X point, Y point | P | `point_intersectxy_dialog` |
| Triangle tool | axis points, two points | P | `dialogtriangle` |
| Point from circle and tangent | radius, centre, tangent point, which solution ("Take") | F P | `intersect_circletangent_dialog` |
| Point from arc and tangent | arc, tangent point, Take | P | `dialogpointfromarcandtangent` |
| Point of intersection of arcs | two arcs, Take, sub-curve names | P | `dialogpointofintersectionarcs` |
| Point of intersection of circles | two radii, two centres, Take | F P | `intersect_circles_dialog` |
| Point of intersection of curves | two curves, vertical/horizontal correction | P | `dialogpointofintersectioncurves` |
| Segment an arc / simple curve / curved path | length, curve, label, sub-curve names/aliases | F P | `dialogcutarc`, `dialogcutspline`, `dialogcutsplinepath` |
| Arc start / Arc end point | arc | P | — (Valentina only) |
| Arc | radius, first/second angle, centre | F P A | `dialogarc` |
| Arc with length | radius, first angle, length, centre | F P A | `dialogarcwithlength` |
| Elliptical arc | two radii, two angles, rotation, centre | F P A | `dialogellipticalarc` |
| Elliptical arc with length | radii, angle, length, rotation | F P A | — (Valentina only) |
| Simple curve (spline) | two points, per-end length and angle | F P A | `dialogspline` |
| Tool cubic bezier | four points | P A | `dialogcubicbezier` |
| Curved path / cubic bezier path | ordered point list, per-node length/angle | F P A L | `dialogsplinepath`, `dialogcubicbezierpath` |
| Parallel curve tool | width, curve | F P A | — (Valentina only) |
| Graduated curve tool | table of named offsets (name, formula, value, description), curve | F P A L | — (Valentina only) |
| True darts | two base points, three dart points, two new names | P | `dialogtruedarts` |
| Group | name, tags | — | `dialoggroup`, `addtogroup_dialog`, `editgroup_dialog` |
| Rotation | angle, origin, new-object names list, tags | F P A L | `dialogrotation` |
| Move | angle, length, rotation angle, rotation origin, names list, tags | F P A L | `dialogmove` |
| Flipping by axis / by line | origin + axis type / line points, names list, tags | P A L | `dialogmirrorbyaxis`, `dialogmirrorbyline` |
| Single point (base point) | label, X and Y coordinates | — | `basepoint_dialog` |
| Workpiece tool (piece) | tabbed: paths, labels, grainline, passmarks, pins, place labels, fold line | F P L | `pattern_piece_dialog` (Properties, Paths, Seam Allowance, Labels, Anchors, Grainline, Notches) |
| Piece path tool (internal path) | name, type, pen, piece, width, nodes with before/after SA, passmark angle/length | F P L | `internal_path_dialog` |
| Pin / Place label | point, piece; place label adds width, height, angle, shape type | F P | `anchorpoint_dialog` (anchor points) |
| Insert nodes | piece, number of copies | P L | `insert_nodes_dialog` |
| Union tool / Duplicate detail | — (pick pieces) | — | `union_dialog` |
| Pattern materials | table | L | — |

Totals (READ, `find`): Valentina 39 tool dialogs + 7 piece dialogs + 7 piece-tab `.ui` files; Seamly2D 40 tool dialogs + 2 piece dialogs. Valentina's `Tool` enum has 64 entries before its sentinel; Seamly2D's has 54 (READ: `enum class Tool` in both `src/libs/vmisc/def.h`).

**Dialog structure differences** (READ: `dialogendline.ui` in both trees): Valentina uses a two-tab dialog (Tool, Notes) with label-then-field rows and a "grow" button that shows the full formula in a message box. Seamly2D titles the dialog by category and tool ("Point - Length and Angle"), groups fields into **Selection / Geometry / Attributes** group boxes, adds **lineweight**, and uses an auto-expanding formula editor (`ExpandingTextEdit`) instead of the grow button. For the piece dialog, Valentina uses a vertical icon tab bar (`FancyTabBar`) whose tab labels gain a `*` when any formula on that tab is invalid (READ: `dialogseamallowance.cpp` `SetTabText(… '*')`); Seamly2D uses a left list + stacked pages (READ: `pattern_piece_dialog.ui` `menuTab_ListWidget`, `pages_StackedWidget`).

### 3.3 The formula editor ("Formula wizard")

| | Valentina `DialogEditWrongFormula` | Seamly2D `EditFormulaDialog` |
|---|---|---|
| Layout | Formula field + value label; splitter with a **radio-button category list** (Measurements, Increments, Preview calculations, Length of lines, Length of curves, Angle of lines, Radius of arcs, Angles of curves, Lengths to control points, Pieces areas, Functions), a filter box, a "hide empty measurements" toggle, a two-column table (Name, Full name) and a description label | Left **list-widget category menu**; top frame with formula, value, **Clear** and **Reset to original** buttons; bottom frame with Insert, **quick angle buttons ±45/±90/±180**, filter, hide-empty toggle, and a five-column table (Number, Name, Description, **Value**, Full name) |
| Evidence | READ `V:src/libs/vtools/dialogs/support/dialogeditwrongformula.ui` | READ `S:src/libs/vtools/dialogs/support/edit_formula_dialog.ui` |

In-field assistance: the formula text edit highlights matching parentheses (READ: `V:src/libs/vwidgets/vplaintextedit.cpp` `MatchParentheses`). There is **no inline autocompletion** of variable names in formula fields — `QCompleter` is used only for filterable comboboxes and tag fields (READ: grep for `QCompleter` across `vtools`/`vwidgets`). Variable insertion is through the wizard only.

### 3.4 Variable and measurement tables

* Valentina **Increments** dialog: tabs Increments, Preview calculations, Lines, Lines angles, Lengths curves, Curves control point lengths, Angles curves, Radiuses arcs; Seamly2D **Variables** dialog: Custom variables, Line lengths, Line angles, Curve lengths, Curve angles, Control point lengths, Arc radiuses (READ: tab walk of `V:…/dialogincrements.ui`, `S:…/variables_dialog.ui`). Both open with `Ctrl+T`. Seamly2D adds a "Description" column to custom variables and CSV export (`Ctrl+E`) (READ: columns; action list).
* "Final measurements" (`Ctrl+I` in Valentina) is a separate dialog and CSV export (READ: action list; `dialogfinalmeasurements.ui`, `final_measurements_dialog.ui`).

### 3.5 Property browser (Tool options dock)

Both apps show the clicked object's parameters in a dock built on **VPropertyExplorer** (LGPL-2.1, author credited as "hedgeware") — a tree/form property view with typed editors: bool, colour, enum, file, line colour, line type, number, object (picker), point, shortcut, string, text, widget (READ: `V:src/libs/vpropertyexplorer/plugins/` file list and `vproperty.h` header). Formula properties are a read-only value label plus an `fx` button that opens the formula wizard (READ: `V:src/app/valentina/core/vformulapropertyeditor.cpp`). The mapping from each tool to its properties is **hand-written per tool**: `ShowOptionsTool<Name>` and `ChangeDataTool<Name>` pairs, 5,142 lines in Valentina and 4,332 in Seamly2D (READ: `wc -l` of both `core/vtooloptionspropertybrowser.cpp`). INFERRED: each tool's parameters are therefore described three times (dialog `.ui`, dialog code, property browser), a standing drift risk.

### 3.6 History and undo UI

* Undo/Redo are `QUndoStack` actions created with `createUndoAction`, so menu text names the operation ("Undo …") (READ: `V:…/mainwindow.cpp` around `createUndoAction`). Undo depth is a preference (0 = unlimited) in both (READ: preference pages).
* **Valentina Dependencies dock**: a lazily loaded tree of objects and their dependents, filter by name or id, "go to object automatically on selection", and **move earlier/later in history** buttons constrained by dependencies (top/up/down/bottom); context menu Expand/Collapse all, Copy ID, Go to Object, Delete (enabled only if deletable) (READ: `V:…/vwidgetdependencies.ui`, `vwidgetdependencies.cpp`, `core/vdependencytreemodel.h`, `core/vhistorymanager.h` `CanMoveUp/CanMoveDown/CalculateMaxUpSteps`). The History menu otherwise offers only "Export recipe".
* **Seamly2D History dialog** (`Ctrl+H`): searchable table (regex/case/word toggles, clipboard copy) of the draft block's tool records with columns Id, Name, Description, Radius/Length, Angle, and move-to-top/cursor/bottom navigation (READ: `S:…/history_dialog.ui`).
* **Broken-formula recovery:** when a recompute fails, a "Broken formula" dialog offers Undo / Fix formula / Cancel (READ: `V:src/libs/vtools/dialogs/support/dialogundo.ui`; same file in Seamly2D).
* **Crash recovery:** autosave interval preference, and on next launch "… didn't shut down correctly. Do you want reopen files (…) you had open?" (READ: `V:…/mainwindow.cpp` line ~7583; `S:…/mainwindow.cpp` line ~7675).

### 3.7 Piece list, groups and layout views

* Valentina **Details dock**: a table with "Hide not in layout" (READ: `vwidgetdetails.ui`). Seamly2D **Pieces dock**: include all / invert / exclude all, lock all / invert / unlock all, colour, edit-properties buttons above a five-column table (READ: `S:…/pieces_widget.ui`).
* Valentina **Groups dock**: table filtered by comma-separated tags with a completer (READ: `vwidgetgroups.ui`). Seamly2D **Groups dock**: show/hide all, lock/unlock all, add/delete/edit, a groups table and an objects list where "Double clicking zooms to object" (READ: `S:…/groups_widget.ui`).
* Valentina **Messages dock** collects pattern warnings, with an unread indicator in the Options toolbar (READ: `dockWidgetMessages`; `m_unreadPatternMessage` in `ToolBarOption`).
* Layout mode: automatic layout settings dialog and progress dialog in both; Valentina adds Puzzle for manual layout (§1.4) and watermarks (READ: `.ui` lists).

## 4. Property and Data-Entry Patterns

| Pattern | How it works | Evidence |
|---|---|---|
| Formula as the universal numeric input | Every length/angle/radius is a text formula (`VPlainTextEdit`/`ExpandingTextEdit`) with an adjacent **live value label** and an `fx` wizard button. Evaluation runs on a single-shot timer after each edit (debounced). | READ `dialogendline.ui`; `dialogendline.cpp` `timerFormulaLength->start(formulaTimerTimeout)` |
| Units | Value label shows the result plus a unit postfix; the canvas prompt shows pattern units; coordinates show units. Formulas are unit-less numbers in pattern units (INFERRED from postfix being appended to the value, not parsed). | READ `EvalToolFormula` (`dialogtoolbox.cpp`) |
| Validation | `EvalToolFormula` rejects empty, NaN/inf, zero (`checkZero`) and negative (`checkLessThanZero`) results; parser errors show "Parser error: …". | READ `V:src/libs/vtools/dialogs/dialogtoolbox.cpp` lines ~293–375 |
| Error feedback | Field **label turns red**; value label reads "Error" with the reason in its tooltip; OK is disabled through `CheckState` / `IsValid`; piece-dialog tab labels get `*`. Point labels are checked for uniqueness the same way. | READ `ChangeColor(…, errorColor)`, `CheckPointLabel`, `DialogTool::CheckState`; `dialogseamallowance.cpp` |
| Localised formulas | Variable prefixes (`M_`, `Line_`, `Arc_`, `Spl_`, `CurrentLength`…) and function names (`sin`, `degTorad`…) are **translated** to the user language, and the decimal separator can follow the OS locale; function arguments use `;`. Both are preferences ("Translate formula", "Decimal separator parts" / "Separator Locale"). | READ `V:src/libs/vpatterndb/vtranslatevars.cpp` `InitVariables`, `InitFunctions`; preference pages |
| Defaults | New-object line type and colour come from a global Pen toolbar; Seamly2D adds "Always use current pen" and a default lineweight. Point labels are auto-generated per block (letter base + number) with a "Label language" preference. Operation suffixes (mirror/move/rotate) are preferences in Seamly2D. | READ `SetToolButton` (`GetGlobalPenStyle`); `VPattern::GenerateLabel`; `S:…/preferencesconfigurationpage.ui` "Operations Default Suffix" |
| Recent values | **None** for formulas: no history of recently typed expressions (READ: no completer or history on formula fields, §3.3). Only "last used tool" (`L`) and Tape's search history exist. | READ `VShortcutAction::LastTool`, `SearchHistory` |
| Object pickers | Comboboxes made editable with contains-match popup completion. | READ `MakeFilterableComboBox` |
| Spinboxes | Measurement base values and shifts are `QDoubleSpinBox`; Valentina installs a guard so the mouse wheel does not change an unfocused spinbox while scrolling a panel. | READ `V:src/libs/vwidgets/vmousewheelwidgetadjustmentguard.cpp` |
| Quick constants | Seamly2D formula wizard: ±45/±90/±180 buttons; Clear; Reset to original; "Auto clear formula" preference. | READ `edit_formula_dialog.ui`; graphics-view preference page |

## 5. Cross-Cutting Concerns

### 5.1 Keyboard shortcuts and configurability

* **Valentina — rebindable.** A `VShortcutAction` enum (90 actions including every draw tool) with per-action default and user key sequences, a Shortcuts table in Preferences ("Action / Shortcuts / Restore defaults"), a `QKeySequenceEdit` capture dialog, and **conflict detection** that names the action already bound (READ: `V:src/libs/vmisc/vabstractshortcutmanager.h`, `V:src/libs/vmisc/dialogs/vshortcutdialog.cpp` `ShortcutAlreadyBound`, `preferencesconfigurationpage.ui`). Defaults use platform `QKeySequence::StandardKey`s for New/Open/Save/Undo/Redo/Zoom/Quit; **draw tools ship unbound** (READ: `V:src/app/valentina/core/vvalentinashortcutmanager.cpp` `AddShortcut({ToolX, {}, {}})`). Tape and Puzzle have their own managers (READ: `vtapeshortcutmanager.cpp`, `vpuzzleshortcutmanager.cpp`).
* **Seamly2D — rich defaults, not rebindable.** Every tool has a default, mostly **two-key chords** (`L, A` length-and-angle; `O, L` on line; `I, C` intersect curves; `A, T` arc and tangent; `V, W` wireframe; `Z, P` pan; `M, L` mirror by line) plus `Alt+` chords for curves/arcs (READ: action shortcuts in `S:…/mainwindow.ui`). The "Shortcuts" help (`K`) is a **hand-written HTML table** of `tr()` strings that duplicates the bindings (READ: `S:src/app/seamly2d/dialogs/shortcuts_dialog.cpp`). INFERRED: it will drift from the real bindings; already, `Use Tool Color` is listed as `T` in the table but bound to `V, T` in the `.ui`.
* Neither has a command palette or menu search (READ: no such action in either menu walk).

### 5.2 Themes and styling

* **Valentina:** theme mode System / Dark / Light; on Windows and Linux a bundled **BreezeStyleSheets** QSS (MIT, Colin Duquesnoy / Alex Huszagh) for dark and light; scene colours from the JSON role sheets (§2.1); icon theme chosen per OS — "La-Sierra" on macOS, "Eleven" elsewhere, each in Light/Dark (READ: `V:src/libs/vmisc/vcommonsettings.h` `VThemeMode`; `theme/vtheme.cpp` `DefaultThemeName`; `share/resources/breezethemes/dark/stylesheet.qss` header; `win_dark_theme.qrc`/`mac_dark_theme.qrc`). Dialogs reload icons on `PaletteChange` (READ: `DialogEndLine::changeEvent`).
* **Seamly2D:** Fusion Light, Fusion Dark, Fusion Twilight, System, Classic, Windows11 (READ: `S:…/preferencesconfigurationpage.cpp` `theme_ComboBox->addItem`), plus GUI/label/point-name font pickers with live preview text and the scene colour preferences (READ: `preferencesgraphicsviewpage.ui`).

### 5.3 Icon sets and assets, with licences

| Asset | Tree | Format | Licence / provenance | Evidence |
|---|---|---|---|---|
| Draw-tool icons (along line, arc, bisector…) | Valentina | 96 SVG (svg-light, svg-dark) + 192 PNG (1x, @2x, light/dark) | No per-asset licence file; Inkscape-authored; contributor credited for icons in `AUTHORS.txt`. INFERRED: covered by the project GPL-3.0-or-later. | READ `V:src/app/valentina/share/resources/toolicon/`; `V:AUTHORS.txt` |
| Draw-tool icons | Seamly2D | 45 SVG + 103 PNG | Same situation (INFERRED GPL, shared lineage with Valentina) | READ `S:src/app/seamly2d/share/resources/toolicon/` |
| Tool cursors | both | PNG | INFERRED project GPL | READ `toolcursor/` dirs |
| La-Sierra icon theme | Valentina | SVG | GPL-3.0-or-later ("La Capitaine … artwork falls under the GPL version 3 (or at your option) any later version") | READ `V:src/libs/vmisc/share/resources/icons/La-Sierra-Dark/LICENSE` |
| Eleven icon theme | Valentina | SVG | GPL-3.0 text, but its README lists **"Segoe Fluent"** among its sources — a proprietary icon font. Provenance risk. | READ `icons/Eleven-Dark/LICENSE`, `README.md` |
| BreezeStyleSheets | Valentina | QSS + SVG | MIT | READ `breezethemes/dark/stylesheet.qss` header |
| Scene style tokens | Valentina | JSON | Project GPL (INFERRED) | READ `scenestyle/{dark,light}/style.json` |
| Measurement diagrams | Seamly2D | 105 SVG (`Ap1.svg`…) | No licence file found (INFERRED project GPL) | READ `S:src/libs/vmisc/share/resources/diagrams/` |
| Known-measurements DB with images | Valentina | user-installable data files | Data-driven, not bundled art | READ `V:src/libs/vformat/knownmeasurements/`, `tkmmainwindow.ui` image tab |
| Selection sounds (19 `.wav`) | Seamly2D | WAV | **No licence or source noted** anywhere in the tree | READ `S:src/libs/vmisc/share/resources/sounds/`; grep of `AUTHORS.txt`/README finds nothing |
| FancyTabBar widget | Valentina | C++ | From Qt Creator, LGPL-2.1 with Digia Qt LGPL exception (or commercial) | READ `V:src/libs/vwidgets/fancytabbar/fancytabbar.cpp` header |
| VPropertyExplorer | both | C++ | LGPL-2.1 | READ `V:README.md`, `vproperty.h` |

### 5.4 Internationalisation

* Qt Linguist `.ts` catalogues with `tr()` everywhere; dialogs handle `LanguageChange` and retranslate live (READ: `changeEvent` in tool dialogs).
* Valentina ships 20 locales (cs_CZ, da_DK, de_DE, el_GR, es_ES, fi_FI, fr_FR, he_IL, hr_HR, hu_HU, id_ID, it_IT, ja_JP, nl_NL, pl_PL, pt_BR, pt_PT, ro_RO, uk_UA, zh_CN). Measured as `<translation>` elements not flagged unfinished/vanished/obsolete: 17 locales ≈98 %, he_IL 15 %, ja_JP 7 %, zh_CN 6 % (READ: `grep -c` over `V:share/translations/valentina_*.ts`).
* Seamly2D ships 22 `seamly2d_*.ts` (adds en_CA/en_GB/en_IN/en_US, ru_RU, tr_TR; lacks da_DK, hr_HR, ja_JP, pt_PT), plus 22 measurement-name catalogues and 23 qtbase catalogues. Same measurement: 17 locales ≥99 %, en_CA/en_IN/en_US ≈30 %, en_GB and he_IL 0 % (READ: same grep over `S:share/translations/`). This counts flags, not translation quality.
* Domain-level i18n: formula identifiers and point-label alphabets are localised (§4); flag images for language pickers (READ: `flags.qrc` in both). RTL handling was not checked.

### 5.5 Accessibility

* Accessible names: 0 `accessibleName` properties across 111 Valentina `.ui` files and 2 across 81 Seamly2D files; no `setAccessibleName` or `QAccessible` use in either C++ tree; no `buddy` label associations (READ: grep counts). Keyboard reachability relies on Qt defaults.
* Error state is signalled mainly by **red label colour** plus the word "Error" in the value label; the reason is only in a hover tooltip (READ: `EvalToolFormula`). INFERRED: colour-and-hover-only feedback fails WCAG "use of colour" and is invisible to keyboard and touch users.
* Canvas prompts appear only in the status bar (READ: `ShowToolTip` sets `m_statusLabel`); there is no live-region equivalent.

### 5.6 HiDPI

`@2x` PNG variants for tool icons and cursors; icon choice switches on `devicePixelRatio() >= 2`; Puzzle handles are sized by `devicePixelRatio` (READ: `toolicon/dark/*@2x.png`; `V:…/mainwindow.cpp` line ~408; `S:…/mainwindow.cpp` line ~819; `vpgraphicspiececontrols.cpp`). Scene geometry is vector so scales naturally; constant-screen-size points (§2.1) help (INFERRED).

### 5.7 Touch and mobile suitability

None in practice. Touch events are explicitly disabled on the drafting view under Qt 6 (QTBUG-103935); only pinch (both) and pan (Seamly2D) gestures are grabbed, which in Qt are trackpad gestures on desktop (READ: both `GraphicsViewZoom` constructors). Core interactions assume a mouse: hover highlight and hover tooltips carry prompts and error reasons, middle-button pan, Ctrl/Shift-wheel, right-click context menus, Shift for angle snapping, Enter to finish, modal desktop dialogs sized for a wide screen (READ: §2, §4). There is no responsive layout (INFERRED from fixed `QMainWindow` dock layouts).

### 5.8 Preferences

| Valentina pages | Seamly2D pages |
|---|---|
| **Configuration**: autosave + interval; GUI / piece-label language; decimal separator; default unit; label language; pattern editing (reset warnings, update only after curve release, free curve mode, double-click fit, interactive tools, translate formula, garbage collector); toolbar (text under icon, icon size); UI (theme, pointer mode, tool groups, native file dialog); updates; **Shortcuts**; scrolling (animation, mouse scale, acceleration); privacy (usage statistics, crash reports + email) | **Configuration**: designer/company info; undo count; selection sound; confirm delete / format rewrite; operation suffixes; backups; autosave; export filename options; welcome screen; theme; language; separator locale; default unit; point-name text |
| **Pattern**: antialiasing, OpenGL, curve approximation, line width, undo count, workpiece defaults, seam-allowance default, fonts (outline/single-line), label date/time formats, known materials, background-image opacity | **Graphics view**: toolbars/toolbox visibility; dialog position / second monitor; antialiasing; fonts; scene colours; scrollbars; scrolling and zoom speed/modifier; constraints; double-click zoom; space-pan; export quality; pen; formula editor auto-clear |
| **Paths** | **Pattern**: piece/notch/grainline/path/label defaults, label templates; **Paths** |

READ: string walks of `V:src/app/valentina/dialogs/configpages/*.ui` and `S:src/app/seamly2d/dialogs/configpages/*.ui`.

### 5.9 Onboarding, help and privacy

* **Seamly2D Welcome dialog** on first run: units, separator locale, GUI language, theme, selection sound, "Do not show again" (READ: `S:…/welcome_dialog.ui`). SeamlyMe has its own (`me_welcome_dialog.ui`). Help menu: Shortcuts, Wiki, Forum, Report bug (READ: menu walk; `openUrl` calls in `S:…/mainwindow.cpp`).
* **Valentina** has no welcome flow; Help menu: Report Bug, Settings Directory, **Shop**, About Qt, About (READ: menu walk). Empty-state hints exist in Tape ("Select New to create a measurement file.") (READ: `tmainwindow.ui` `labelToolTip`).
* Neither ships offline help, contextual help links on dialogs, or coach marks; 17 and 5 `whatsThis` strings exist respectively (READ: grep counts). The status-bar tool prompts (§2.2) are the real in-context guidance.
* **Valentina privacy prompt** asks for usage statistics and crash reports with **both checkboxes pre-checked** (READ: `V:src/libs/vmisc/dialogs/dialogaskcollectstatistic.ui` `checked=true`), although the stored default is off until answered (READ: `IsCollectStatistic` default `0`).

## 6. UX Assessment

### 6.1 Strengths

1. **Prompted, typed pick sequences with live preview** — every tool tells the user exactly what to click next and shows the result under the cursor with live numbers and modifier hints (§2.2). This is the best part of both UIs.
2. **Formula-first inputs with immediate evaluation** — debounced live value, typed validation rules, OK gated on validity (§4).
3. **Two editing surfaces for one object** — full dialog for creation, compact property dock for tweaks (§3.5).
4. **Dependency-aware history** (Valentina Dependencies dock): shows what depends on what and only allows legal reordering (§3.6).
5. **Rebindable shortcuts with conflict detection** (Valentina) and **complete default chords** (Seamly2D) (§5.1).
6. **Role-based scene colour tokens** with dark-theme colour adjustment (§2.1).
7. **Constant-screen-size points and handles** keep picking reliable at any zoom (§2.1).
8. **Localised formulas** — identifiers and decimal separator follow the user's language (§4).
9. **Recoverability nets**: Broken-formula Undo/Fix dialog, undo labels, crash-reopen prompt, Apply button (§3.6).

### 6.2 Weaknesses

1. **Modal-dialog heaviness** (Valentina): the create and edit dialogs are modal, so the user cannot pan, zoom or inspect other objects while typing a formula, and undo is blocked while open (§2.2).
2. **Three hand-maintained descriptions per tool** (`.ui`, dialog class, property-browser mapping of 4–5 k lines) — inconsistency and drift risk; no tool schema (§3.5). INFERRED: also the main obstacle to letting mods add tools with a full UI.
3. **Discoverability gaps**: Valentina draw tools are absent from menus and ship without shortcuts; neither app has a command palette or menu search; Seamly2D's shortcut help is a stale hand-written table (§3.1, §5.1).
4. **No inline formula autocompletion or recent expressions**; variables are inserted through a separate modal wizard (§3.3, §4).
5. **Colour- and hover-only error feedback**; near-zero accessibility metadata (§5.5).
6. **No grid, rulers, guides or snapping options** beyond object picks and a fixed 5° Shift step; Seamly2D's angle-step preference is unconnected (§2.3).
7. **Mouse-only interaction model**; touch disabled (§5.7).
8. **Split applications** for drafting and measurements with a manual Sync (§1.1).
9. **Terminology** (Valentina "pattern piece" vs "detail") (§1.2).
10. **Coordinates truncated to whole units** in Valentina's readout (§2.4).
11. **Pre-checked telemetry consent** (Valentina) (§5.9).

### 6.3 Where Seamly2D improved on Valentina (and where Valentina has since moved ahead)

| Area | Seamly2D improvement over Valentina | Valentina advance not in Seamly2D |
|---|---|---|
| Dialog flow | Modeless tool dialogs with configurable position / second monitor | Apply button kept; undo blocked while open (safer, but modal) |
| Dialog layout | Selection / Geometry / Attributes grouping; titles "Category - Tool"; expanding formula edit; lineweight | Notes tab per tool; `*` on invalid piece-dialog tabs |
| Formula wizard | Value column, quick angle buttons, clear/reset, list navigation | Larger variable categories (piece areas, preview calculations) |
| Palette | Toolbox dock + full Tools menu + default chord shortcuts | Tool-group split buttons; text-under-icon option |
| Shortcuts | Complete defaults | Rebindable, conflict detection, standard-key defaults |
| Navigation | Zoom area/previous/selected/point, pan tool, space-pan, configurable zoom modifier | Editable zoom-scale field, double-click fit |
| Panels | Pieces dock (include/lock bulk ops), Groups dock (lock, show/hide all, zoom-to-object), History dialog with search | Dependencies dock with legal reorder, Messages dock, Background-images dock |
| Onboarding | Welcome dialog; Wiki/Forum links | — |
| Terminology | Draft Block vs Pattern Piece | — |
| Theming | Font pickers, many scene colours as prefs | Token-file scene styles, dark QSS, light/dark icon themes, `@2x` assets |
| Measurements | Built-in diagram set | Three dimensions, aliases, installable known-measurement databases with images, regex search |
| Layout | — | Puzzle manual layout with carousel, sticky edges, keyboard nudge/rotate |

All rows READ from the sections cited above.

## 7. Catalogue of Reusable UI Ideas and Assets

Verdicts: **ADOPT** (take the idea, and the asset where licensing allows, largely as is), **REIMPLEMENT** (keep the intent, rebuild differently), **AVOID**. "egui" is the desktop/WGPU client; "web" is the browser client. All mappings and touch notes are INFERRED design proposals unless marked.

### 7.1 Interaction patterns

| # | Idea | Verdict | egui mapping | Web mapping | What must differ for touch |
|---|---|---|---|---|---|
| 1 | Prompted, typed pick sequence per tool (status prompt names the next object; only valid types are pickable) | **ADOPT** | Tool trait exposes `prompt()` per step; prompt rendered in a status strip *and* an on-canvas pill near the cursor | Same model; prompt also in an ARIA live region | Prompt in a fixed bottom bar (no cursor); larger pick radius; highlight valid targets up front since there is no hover |
| 2 | Live preview with numeric readout while picking | **ADOPT** | Draw preview in the WGPU overlay pass; readout as an `egui::Area` near cursor | Overlay canvas + positioned label | Preview follows the finger with an offset reticle so the finger does not hide the point |
| 3 | Mouse-defined value written into formula fields on commit | **ADOPT** | Commit fills the tool's parameter schema | Same | Commit by explicit "Done" button rather than second tap; drag-to-define then release |
| 4 | "Interactive tools" toggle (pick-only vs pick-then-drag) | **ADOPT** | Setting on the tool controller | Same | Touch default to pick-only + numeric entry (dragging precise values with a finger is poor) |
| 5 | Modal tool dialogs that block the canvas | **AVOID** | Use a docked inspector / non-blocking `egui::Window`, never `egui::Modal` for parameters | Side sheet / bottom sheet, non-blocking | Bottom sheet that can be collapsed to see the canvas |
| 6 | Modeless dialogs with placement preference (Seamly2D) | **REIMPLEMENT** | As a dockable parameter panel in `egui_tiles` rather than floating windows | Resizable side panel | Bottom sheet with snap heights |
| 7 | Shift = 5° angle snap | **REIMPLEMENT** | Configurable step, wired to an actual consumer; visible snap indicator | Same | On-screen modifier toggle ("Snap angle") since there is no Shift |
| 8 | Esc returns to Select; Enter finishes; `L` re-arms last tool | **ADOPT** | Actions in the central registry | Same keyboard handling | Visible Cancel / Finish / Repeat buttons on the tool bar |
| 9 | Right-click context menu per object (Options, groups, label, delete) | **ADOPT** (content) | `Response::context_menu` rendered from the action registry | Custom context menu | Long-press opens the same menu; plus a selection action bar |
| 10 | Middle-drag / Space-hold pan, Ctrl-wheel zoom about cursor, zoom area / previous / selected / point / fit | **ADOPT** | View controller in the canvas widget | Pointer events + wheel | Two-finger pan and pinch zoom about the centroid; double-tap to fit; one-finger drag reserved for tool/selection |
| 11 | Constant-screen-size points and handles; pick radius scaled to zoom | **ADOPT** | Size handles in screen pixels in the overlay shader | Same | Minimum ~44 px touch radius; disambiguation popover when several items are within radius |
| 12 | Hit priority (control points above curves above points…) | **ADOPT** | Explicit priority order in the picker | Same | Same, plus the disambiguation popover |
| 13 | Free-curve drag committing one undo on release | **ADOPT** (as default, not a preference) | Coalesced command on drag end | Same | Same |
| 14 | No grid, rulers or guides | **AVOID** | Provide an optional grid, rulers and measured guides from the start | Same | Same, with larger ruler hit areas |
| 15 | Dependency-blocked deletion while a tool is mid-creation | **ADOPT** | Lock in the tool controller | Same | Same |

### 7.2 Panels, dialogs and data entry

| # | Idea | Verdict | egui mapping | Web mapping | Touch |
|---|---|---|---|---|---|
| 16 | Formula field + live value + unit postfix + debounced evaluation | **ADOPT** | Custom `FormulaEdit` widget: `TextEdit` + value label; evaluate on change with debounce | Input + output element | Larger field; value under, not beside |
| 17 | Error shown by red label + "Error" + tooltip reason | **REIMPLEMENT** | Inline error text under the field, icon + colour, reason visible without hover; OK/commit disabled with stated reason | `aria-invalid` + `aria-describedby` message | Reason always visible |
| 18 | Typed validation flags (non-empty, finite, non-zero, non-negative) | **ADOPT** | Declared per parameter in the tool schema | Same | — |
| 19 | Formula wizard with variable categories, filter, value column, quick angle buttons, reset to original (Seamly2D variant) | **REIMPLEMENT** | Inline autocompletion popup in the formula field (variables, functions with signatures, values) plus a searchable variables panel; keep quick-constant chips | Combobox/listbox pattern (`aria-autocomplete`) | Chip row above the on-screen keyboard; variable browser as a sheet |
| 20 | Localised formula identifiers and locale decimal separator | **REIMPLEMENT** (needs a decision) | Store canonical identifiers; display/edit in locale; never persist localised text | Same | — |
| 21 | Parenthesis matching in formula fields | **ADOPT** | Layouter highlighting in `TextEdit` | Simple overlay highlight | — |
| 22 | Filterable comboboxes for object pickers | **ADOPT** | Searchable combo (`egui::ComboBox` + filter) | Combobox with filter | Plus "pick on canvas" button next to every picker |
| 23 | Wheel guard on unfocused spinboxes | **ADOPT** | Only react to scroll when focused | Same | n/a |
| 24 | Hand-written per-tool dialogs + separate per-tool property-browser mapping | **AVOID** | One declarative parameter schema per tool generates both the creation panel and the inspector (immediate mode makes this natural) | Same schema renders the web form | Same schema renders a touch layout — also the route for mod-defined tools |
| 25 | Selection / Geometry / Attributes grouping and "Category - Tool" titles (Seamly2D) | **ADOPT** | Collapsing sections in the generated inspector | `<fieldset>`/headings | Same |
| 26 | `*` on tabs containing invalid fields | **ADOPT** | Badge on section headers | Same | Same |
| 27 | Notes field per object | **ADOPT** | Schema-level field | Same | Same |
| 28 | Apply button in object dialogs | **AVOID** | Inspector edits commit on Enter/blur as undoable steps | Same | Same |
| 29 | Global "current pen" defaults for new objects | **ADOPT** | Pen strip in the tool options bar | Same | Same |
| 30 | Master-detail measurement editor with regex search and per-dimension values | **ADOPT** | `egui_extras::TableBuilder` + detail panel | Table + detail | Stack list → detail on phones |
| 31 | Measurement diagrams in the picker | **ADOPT** (idea) / assets see §7.4 | Image beside the selected measurement | Same | Full-width image |
| 32 | Separate measurement application with manual Sync | **AVOID** | Measurements as a panel/workspace in the same app with live propagation | Same | Same |

### 7.3 Application shell, history, discoverability

| # | Idea | Verdict | egui mapping | Web mapping | Touch |
|---|---|---|---|---|---|
| 33 | Rebindable shortcut registry with defaults, conflict detection, restore defaults (Valentina) | **ADOPT** | Central action registry; menus, context menus, palette, toolbars render from it; clash test in CI | Same registry, browser-safe defaults | Registry also drives touch toolbars |
| 34 | Full default shortcut coverage with two-key chords (Seamly2D) | **ADOPT** (chord scheme) | Chord state machine in the dispatcher | Same | n/a |
| 35 | Hand-written shortcut help table | **AVOID** | Generate the cheat sheet from the registry | Same | — |
| 36 | Command palette | **ADOPT** (absent in both) | Fuzzy palette over the registry | Same | Search button opening the palette as a sheet |
| 37 | Tool-group split buttons (Valentina) and categorised toolbox (Seamly2D) | **REIMPLEMENT** | One categorised tool palette panel (icons + labels, collapsible categories) generated from tool registrations, plus every tool in a menu | Same | Bottom tool rail with category sheets; ≥44 px targets |
| 38 | Dependencies tree with legal reorder (Valentina) | **ADOPT** | Tree panel with drag-reorder constrained by dependency checks | Tree view | Reorder via buttons, not drag |
| 39 | Searchable history table (Seamly2D) | **ADOPT** (merge with 38) | Filter box on the dependency/history panel | Same | Same |
| 40 | Broken-formula Undo / Fix / Cancel | **ADOPT** | Non-modal error banner with the same three actions | Same | Same |
| 41 | Messages dock with unread indicator | **ADOPT** | Problems panel + badge | Same | Badge on a sheet button |
| 42 | Pieces panel with bulk include/lock and Groups panel with show/lock/zoom-to | **ADOPT** | Outliner rows with eye/lock toggles | Same | Larger toggles, swipe actions |
| 43 | Three modes (draft / piece / layout) | **ADOPT** (concept), REIMPLEMENT as workspaces | Named `egui_tiles` layouts per mode with Reset Layout | Same | One mode per screen |
| 44 | "Draft Block" / "Pattern Piece" terminology (Seamly2D) | **ADOPT** | — | — | — |
| 45 | Welcome dialog for units, locale, language, theme (Seamly2D) | **ADOPT** (minus sound) | First-run panel, editable later | Same | Same |
| 46 | Crash-reopen prompt and autosave | **ADOPT** | — | Server-side autosave for the web client | Same |
| 47 | Manual layout: carousel drag source, sticky edges, arrow-key nudge, `[`/`]` rotate, Z-order keys (Puzzle) | **ADOPT** | Layout workspace | Same | Drag from a bottom carousel; rotate via handle and buttons |
| 48 | Status-bar-only guidance and hover-only tooltips | **AVOID** as sole channel | Also show in-canvas and in the inspector | Live region | Mandatory |
| 49 | Pre-checked telemetry consent | **AVOID** | Opt-in, unchecked | Same | Same |
| 50 | Selection sounds | **AVOID** (assets); optional feedback idea only | — | — | Haptics instead, opt-in |

### 7.4 Visual assets and styling

| # | Asset / idea | Verdict | Notes |
|---|---|---|---|
| 51 | Valentina draw-tool SVG icons (96, light + dark) | **ADOPT** with provenance record | GPL lineage (INFERRED); a coherent set covering every tool; render as SVG in egui via `egui_extras` image loaders and in the web client directly; record source path and commit per file. Confirm licence with the user (Q3). |
| 52 | Seamly2D tool SVG icons (45) | **ADOPT** for any gaps only | Same GPL caveat |
| 53 | Tool cursors | **AVOID** | Cursor-icon mode is mouse-only; use an on-canvas tool indicator instead |
| 54 | Scene role-token JSON (light/dark) incl. colour adjustment for user line colours | **ADOPT** (structure) | Becomes Seamwright scene theme tokens consumed by the WGPU renderer; mod-overridable theme files |
| 55 | BreezeStyleSheets QSS | **AVOID** | Qt-specific; egui `Visuals` and web CSS tokens replace it |
| 56 | La-Sierra icon theme | **AVOID** (not needed) | GPL-3.0-or-later and usable, but generic action icons are better drawn from one consistent set |
| 57 | Eleven icon theme | **AVOID** | Sources list a proprietary icon font |
| 58 | Seamly2D measurement diagrams (105 SVG) | **ADOPT** pending licence confirmation (Q3) | Valuable for the measurement picker; no explicit licence file |
| 59 | Valentina known-measurements database model (installable data with images) | **ADOPT** (format idea) | Data-driven and mod-friendly; content packs |
| 60 | Seamly2D selection sounds | **AVOID** | No licence or source recorded |
| 61 | FancyTabBar, VPropertyExplorer widgets | **AVOID** (code) | Qt widgets; LGPL-2.1; superseded by the schema-generated inspector |

## 8. Open Questions for the User

1. **Formula localisation.** Valentina translates formula identifiers and the decimal separator to the user's locale (§4). Should Seamwright support localised identifiers (higher i18n reach, harder sharing and support) or keep canonical English identifiers with localised *descriptions* only?
2. **Modal vs modeless parameters.** The catalogue proposes no modal tool dialogs at all (§7.1 #5, #6): creation and editing both happen in a docked, schema-generated inspector. Is that acceptable, or do you want a focused "dialog" presentation for complex tools such as the piece tool?
3. **Asset licensing.** May the Valentina/Seamly2D tool icons and the Seamly2D measurement diagrams, which carry no per-asset licence file, be treated as GPL-3.0-or-later under the projects' umbrella licence and imported with provenance records? (§5.3)
4. **Shortcut family.** Adopt Seamly2D-style two-key mnemonic chords as defaults (`L, A`, `O, L`…), or single-key bindings for the most frequent tools only?
5. **Measurements in-app.** Merge measurement editing into the main application as a workspace (§7.2 #32), or keep a separate application for parity with existing workflows?
6. **Manual layout scope.** Is a Puzzle-style manual layout workspace in scope for the first layout milestone?
