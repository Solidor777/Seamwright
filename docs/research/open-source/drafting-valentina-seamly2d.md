# Valentina and Seamly2D as References for Parametric 2D Pattern Drafting

Research input for Seamwright milestone planning. Subject: the architecture, drafting model, tool
inventory, piece construction, measurement/sizing model, layout/export pipeline and file formats
of the two open-source parametric pattern-drafting applications in the Valentina lineage, and a
per-module verdict on whether Seamwright (Rust + WGPU, GPL-3.0-or-later, mod-first) should port,
reimplement or skip each part.

## 0. Conventions, Scope and Licence

* **Reference trees.** Read-only clones:
  * Valentina `main` at commit `fe37c3a445f8` (commit date 2026-10-09). Paths are written
    `valentina:<path>`, meaning `<clones>/valentina/<path>`.
  * Seamly2D `main` at commit `44037bd18669` (commit date 2026-10-13). Paths are written
    `seamly2d:<path>`, meaning `<clones>/seamly2d/<path>`.
* **Evidence labels.** Every claim carries one of:
  * **READ** — taken from the cited source file (function, constant or line range named). Counts
    marked READ were produced by `grep`/`wc`/`find` over the clone, not recalled.
  * **INFERRED** — my reasoning from what was read; alternatives not excluded. Treat as a
    hypothesis to verify before building on it.
* **Scope.** 2D parametric drafting, pieces, seam allowance, notches, measurements and sizing,
  layout/nesting, export/import, file formats, undo, extensibility, and any 2D-to-3D hooks. Cloth
  draping is studied elsewhere (`docs/research/open-source/draping-and-integration-blender.md`).
  No proprietary garment software was consulted for this document.
* **Licence.** Both projects are GPL-3.0-or-later (READ: `valentina:LICENSE_GPL.txt`,
  `valentina:README.md` "License" section; `seamly2d:LICENSE`, `seamly2d:LICENSE.md`; per-file
  headers "either version 3 of the License, or (at your option) any later version"). Seamwright is
  GPL-3.0-or-later, so **porting or adapting code from either project into Seamwright is legally
  permitted**. Conditions: keep the original copyright notice block of every source file that
  contributes ported code, add Seamwright's notice beside it, and name the source file (clone-relative
  path and commit) in the ported file's header. Bundled third-party code with other licences is
  listed in §13.3; none of it needs to be ported.
* **Attribution quirk (READ, INFERRED consequence).** Seamly2D files carry a two-part header: a
  "Copyright (C) 2017 Seamly, LLC" block, then the original Valentina block in which the copyright
  line has been rewritten to "Copyright (C) 2013-2015 Seamly2D project" while the original
  `@author` line is kept (READ: `seamly2d:src/libs/vgeometry/vspline.cpp` lines 1-40 versus
  `valentina:src/libs/vgeometry/vspline.cpp` lines 1-25, whose line reads "Copyright (C)
  2013-2015 Valentina project"). INFERRED: when Seamwright ports a file that exists in both trees,
  port from Valentina where possible; when a Seamly2D-only change is taken, preserve both the
  Seamly, LLC notice and the Valentina project notice.

---

## 1. Headline Findings

1. **Valentina is the stronger port source; Seamly2D is a 2017 fork that has fallen behind on
   geometry and pieces.** The two pattern schemas are identical up to `v0.6.0.xsd` apart from the
   version regex (READ: `diff` of both `src/libs/ifc/schema/pattern/v0.6.0.xsd`), and diverge from
   `v0.6.1` on. Valentina has since added place labels, elliptical-arc-with-length, parallel and
   graduated (variable-offset) curves, fold/mirror lines, multi-dimension sizing (up to three
   dimensions plus corrections), a dependency graph, a manual layout app (Puzzle) and HPGL/ASTM
   export; none of these exist in Seamly2D (READ: `grep` for `placeLabel`, `parallelCurve`,
   `graduatedCurve`, `ellipticalArcWithLength`, `PieceArea` over `seamly2d:src` returned nothing;
   §9 for exporters).
2. **The core is not separable from the UI.** Every drafting tool is simultaneously the model
   operation, the scene item and the controller: `VToolSinglePoint : VAbstractPoint, VScenePoint`,
   `VToolAbstractCurve : VDrawTool, QGraphicsPathItem`, `VToolSeamAllowance : VInteractiveTool,
   QGraphicsPathItem` (READ: class declarations under `valentina:src/libs/vtools/tools/`). Each
   tool's `Create()` evaluates formulas, writes the result into the data container, adds
   dependency-graph edges and adds itself to the `QGraphicsScene` (READ: `VToolNormal::Create`,
   `VToolBisector::Create`). The document parser takes a `VMainGraphicsScene*` in every
   `Parse*` function (READ: `valentina:src/app/valentina/xml/vpattern.cpp`). A Rust port must split
   these apart; translating classes one-for-one is not viable (INFERRED).
3. **The geometry math is portable and mostly isolated in static `FindPoint` functions.** Point
   tools expose pure static functions over `QPointF`/`QLineF` (READ: 14 static `FindPoint`
   declarations under `valentina:src/libs/vtools/tools/drawTools/toolpoint`), and curve geometry
   lives in `vgeometry` (≈12.5k lines). Qt leakage there is value types (READ `grep -o` counts:
   `QPointF` 687, `QLineF` 215, `QPainterPath` 21) plus an application singleton for tolerances
   and "pedantic" mode. These are PORT candidates once `QLineF` angle semantics are reproduced
   (§7.1).
4. **Recomputation is "re-parse the whole XML document in file order".** An edit replaces the
   tool's DOM element and emits `NeedLiteParsing(Document::LiteParse)`; `VPattern::Parse` then
   walks every root child and re-runs every tool's `Create` (READ: `SaveToolOptions::redo`,
   `VPattern::Parse`, `VPattern::LiteParseTree`). File order is the evaluation order. A newer
   `VPatternGraph` (thread-safe directed graph over `graaflib`) records tool, object and formula
   dependencies but is used for dependency queries and garbage collection, not for incremental
   recompute (READ: `valentina:src/libs/ifc/xml/vpatterngraph.h`, `VPattern::GarbageCollector`).
   Seamwright should design an incremental DAG evaluator from the start (INFERRED).
5. **Tool parity target: 49 user-invokable tools in Valentina** (21 point, 5 cut, 1 line, 10
   curve, 5 operation/group, 7 piece-level), of which 4 are UI presets of another tool (Midpoint,
   Arc-intersect-axis, Arc-start, Arc-end) (READ: `enum class Tool` in
   `valentina:src/libs/vmisc/def.h`; `MainWindow::Tool*` handlers in
   `valentina:src/app/valentina/mainwindow.cpp`). Catalogue in §5. Seamly2D offers 42 of them.
6. **Seam allowance is a polyline offset with per-corner rules, followed by loop removal.**
   Curves are flattened first; `VAbstractPiece::Equidistant` offsets each vertex with one of six
   corner constructions (`PieceNodeAngle`), rolls back for closing, then `CheckLoops` repeatedly
   removes the smallest self-intersection loop (O(n²) per pass, up to 10 000 passes) (READ:
   `valentina:src/libs/vlayout/vabstractpiece.cpp` `Equidistant`;
   `valentina:src/libs/vgeometry/vgeometrydef.h` `CheckLoops`/`CheckLoop`). Valentina ships 257
   JSON input/output fixtures for this algorithm (READ: `find valentina:src/test/ValentinaTest
   -name '*.json' | wc -l`), directly reusable as golden tests for a Rust port (INFERRED).
7. **Curve lengths depend on a display setting.** Bezier lengths are polyline lengths of an
   adaptive subdivision whose tolerance is the "curve approximation scale" (default 0.5, range
   0.2-10, out-of-range values fall back to the global application setting) (READ:
   `VAbstractCubicBezier::GetCubicBezierPoints` and `LengthBezier` in
   `valentina:src/libs/vgeometry/vabstractcubicbezier.cpp`; `valentina:src/libs/vmisc/def.h`
   lines 74-76). INFERRED: any formula using `Spl_*` lengths can therefore change value when that
   setting changes. Seamwright should use analytic arc length and treat flattening as a rendering
   concern (INFERRED).
8. **The file formats are open, XSD-versioned and migrated step by step, but the two dialects
   collide on version numbers.** Valentina `.val` runs schema 0.1.4 → 1.2.1 (82 XSD files);
   Seamly2D `.sm2d` runs 0.1.0 → 0.7.5 (54 XSD files) and from 0.6.1 on renames core tags
   (`draw`→`draftBlock`, `details/detail`→`pieces/piece`, `increments/increment`→
   `variables/variable`, passmark→notch, pin→anchor, `pointOfIntersection`→`intersectXY`) (READ:
   `seamly2d:src/libs/ifc/xml/vpatternconverter.cpp` `toVersion0_6_1`, `0_6_4`, `0_6_5`,
   `0_6_6`, `0_6_9`). Valentina has no code that recognises Seamly2D files (READ: `grep -i
   "seamly\|sm2d"` over `valentina:src` is empty). A Seamwright reader must dispatch on dialect
   (extension and element names), not on version number alone.
9. **There is no plugin, scripting or extension mechanism in either project.** No
   `QPluginLoader`, `QJSEngine`, `QScriptEngine`, `QLibrary` or embedded interpreter anywhere in
   either tree (READ: `grep -rln` over both `src/`). The only "extensibility" is user data: formula
   variables, label templates, known-measurement files and SVG single-line fonts. Seamwright's modding
   model must be designed from scratch (INFERRED).
10. **There are no 2D-to-3D hooks.** No avatar, mannequin geometry, seam pairing or stitching
    data exists in either tree; "mannequin" appears only as a toolbar icon file name, and OBJ
    export is a flat (z = 0) Delaunay triangulation of the 2D layout painted through a
    `QPaintEngine` (READ: `grep -i "avatar|mannequin|stitch|sewing"` over both trees;
    `valentina:src/libs/vobj/vobjengine.cpp`). Seamly2D's "body scan" import is a commented-out
    stub plus a message box asking the user to send the file away for conversion (READ:
    `seamly2d:src/app/seamlyme/tmainwindow.cpp` `handleBodyScanner1`/`handleBodyScanner2`). Seam
    correspondence for draping must be a new Seamwright concept (INFERRED; §12 lists what can be
    derived).

---

## 2. Lineage and Divergence

| Aspect | Valentina | Seamly2D | Evidence |
|---|---|---|---|
| Last commit studied | 2026-10-09 | 2026-10-13 | READ: `git log -1` in each clone |
| Build system | Qbs (`valentina.qbs`, `qbs/imports/*.qbs`); Conan for xerces-c, ICU/iconv, immer, sentry-crashpad | qmake (`Seamly2D.pro`, `common.pri`, per-library `.pro`) | READ: `valentina:conanfile.py` lines 25-44 |
| Qt | 5.15 minimum, Qt 6 branches in qbs | Qt 6.11.1 in CI | READ: `valentina:valentina.qbs` line 16, `valentina:qbs/imports/VLib.qbs` line 59; `seamly2d:.github/workflows/ci.yml` `QT_VERSION` |
| Applications | `valentina` (drafting), `tape` (measurements and known-measurements editor), `puzzle` (manual layout) | `seamly2d` (drafting), `seamlyme` (measurements) | READ: `src/app/*` |
| Pattern extension | `.val` | `.sm2d` | READ: `seamly2d:src/app/seamly2d/mainwindow.cpp` (`sm2dExt`), `seamly2d:src/libs/vmisc/def.cpp` lines 190-192 (`valExt`, `vitExt`, `vstExt` still defined) |
| Measurement extensions | `.vit` individual, `.vst` multisize, `.vkm` known measurements | `.smis`, `.smms`; renames `.vit`/`.vst` on save | READ: `valentina:src/app/tape/tmainwindow.cpp` filters; `seamly2d:src/app/seamlyme/tmainwindow.cpp` lines 317-325 |
| Pattern schema range | 0.1.4 … 1.2.1 | 0.1.0 … 0.7.5 | READ: `VPatternConverter::PatternMinVer/PatternMaxVer` in both |
| Fork point | — | `v0.6.0.xsd` differs only in the version-string regex | READ: `diff -w` of both files |
| Size, all `.cpp`+`.h` under `src/` | 436 716 lines | 258 708 lines | READ |
| Size excluding bundled codecs, libdxfrw, qmuparser, vpropertyexplorer, graaflib | 354 283 | 226 588 | READ |

**Seamly2D-only changes worth knowing:**

* Terminology and tag renames listed in finding 8 (READ).
* Notch model reduced to `NotchType` {Slit, TNotch, VInternal, VExternal, UNotch, Castle,
  Diamond} and `NotchSubType` {Straightforward, Bisector, Intersection} (READ:
  `seamly2d:src/libs/vmisc/def.h` lines 237-256), versus Valentina's 9 `PassmarkLineType` × 8
  `PassmarkAngleType` (§6.4).
* "Intersect XY" (Valentina `pointOfIntersection`) gains line type/weight/colour attributes on
  migration (READ: `toVersion0_6_4`).
* Piece colour, piece lock, include-in-layout toggles, and group-item add/move/remove undo
  commands (READ: `seamly2d:src/libs/vtools/undocommands/` file list: `set_piece_color.h`,
  `toggle_piecelock.h`, `togglepieceinlayout.h`, `add_groupitem.h`, `move_groupitem.h`,
  `remove_groupitem.h`).
* Background image tool in a separate `tools` library (READ: `seamly2d:src/libs/tools/images/`).
* UI conveniences: welcome dialog, calculator, decimal/fraction chart, history dialog (READ:
  `seamly2d:src/app/seamly2d/dialogs/` file list).
* A hard-coded built-in measurement catalogue of 247 entries plus 105 SVG measurement diagrams
  (READ: `grep -c "InitMeasurement("` in `seamly2d:src/libs/vpatterndb/vtranslatemeasurements.cpp`;
  file count of `seamly2d:src/libs/vmisc/share/resources/diagrams`). Valentina removed its
  hard-coded list in favour of user-supplied `.vkm` files (§8.3).
* Bundled prebuilt xerces-c headers and static libraries per platform, Apache-2.0 (READ:
  `seamly2d:src/libs/xerces-c/README.md`, `LICENSE`; 1 873 files).
* Older, simpler seam-allowance and loop-removal code: `vabstractpiece.cpp` 1 122 lines versus
  Valentina 2 554; Seamly2D's `CheckLoops` scans for the last intersection of each segment and
  cuts it, while Valentina's cuts only the smallest-area loop per pass and repeats (READ: both
  `vabstractpiece.cpp`; comment above `CheckLoop` in `valentina:src/libs/vgeometry/vgeometrydef.h`
  explaining why first-found cutting discarded most of an outline).

---

## 3. Architecture

### 3.1 Module map (Valentina)

Line counts are `.cpp` + `.h` lines per directory (READ: `find -name '*.cpp' -o -name '*.h' |
xargs cat | wc -l`). "Qt modules" are the `Depends { name: "Qt"; submodules: [...] }` entries and
"Lib deps" the other Valentina libraries depended on (READ: each `*.qbs`).

| Module | Lines | Role | Qt modules | Lib deps | Layer |
|---|---|---|---|---|---|
| `src/libs/qmuparser` | 11 153 | Formula parser (muParser derivative: bytecode, token reader, localisation-aware tokens) | none declared; uses `QString`/`QLocale` | — | Core |
| `src/libs/vgeometry` | 12 518 | `VPointF`, `VArc`, `VEllipticalArc`, `VSpline`, `VSplinePath`, `VCubicBezier(Path)`, `VPlaceLabelItem`; flattening, lengths, cuts, offsets | gui, concurrent | IFC, QMUParser, VMisc | Core (app singleton) |
| `src/libs/vpatterndb` | 15 786 | `VContainer`, `VPiece`, `VPiecePath`, `VPieceNode`, `VPassmark`, variables, `Calculator`, `VTranslateVars`, `VFormula`, label data | concurrent | IFC, QMUParser, VFormat, VGeometry, VMisc | Core (app singleton) |
| `src/libs/ifc` | 16 439 | XML base (`VDomDocument`, `VAbstractPattern`), converters for every format, XSD schemas, `VPatternGraph` | core, gui, xml, svg, concurrent; xerces-c | GraafLib, VMisc | Core |
| `src/libs/graaflib` | 1 226 | Header-only graph library (BFS/DFS, cycle detection, colouring, MST, cliques) | none | — | Core |
| `src/libs/vformat` | 6 911 | Measurement documents (`VMeasurements`, `VDimensions`), known measurements, label templates, watermark, pattern recipe | gui, xml | IFC | Core |
| `src/libs/vlayout` | 21 751 | Seam allowance (`VAbstractPiece`), layout pieces, nesting (`VLayoutGenerator`, `VBank`, `VPosition`, `VContour`), poster tiling, exporters, fold lines, label text | concurrent, svg | IFC, QMUParser, VDXF, VFormat, VGeometry, VHPGL, VMisc, VObj, VPatternDB, **VWidgets** | Mixed |
| `src/libs/vdxf` | 17 522 | DXF writer over bundled libdxfrw (13 706 of the lines) | core, gui, xml | VMisc | Export |
| `src/libs/vhpgl` | 1 708 | HPGL/HPGL2 writer | core | VFormat, VMisc | Export |
| `src/libs/vobj` | 3 111 | Wavefront OBJ writer as a `QPaintEngine`; Delaunay triangulation; robust predicates | gui | VMisc | Export |
| `src/libs/vtools` | 110 602 | Tools 45 436, tool dialogs 43 447, visualisations 11 538, undo commands 10 061 | widgets, xml, svg, concurrent | IFC, VFormat, VLayout, VWidgets | Model + UI fused |
| `src/libs/vwidgets` | 13 465 | Scene, view, scene items, widgets | core, widgets, xml | VMisc, VPatternDB, VPropertyExplorer | UI |
| `src/libs/vpropertyexplorer` | 12 085 | Property-grid widget | gui, widgets | IFC, VMisc | UI |
| `src/libs/vmisc` | 73 088 | Enums (`def.h`), settings, app base classes, themes (3 140), SVG fonts (5 320), bundled Qt text codecs (43 971), crash handler | core, printsupport, gui, widgets, concurrent | — | Mixed |
| `src/libs/fervor` | 1 187 | Auto-updater | widgets, network | IFC | UI |
| `src/libs/vganalytics` | 1 324 | Usage statistics with a consent prompt (`IsAskCollectStatistic`) | core, network, gui | VMisc | Telemetry |
| `src/libs/vtest` | 1 678 | Test helpers | testlib | apps and libs | Test |
| `src/app/valentina` | 41 268 | Main app; `xml/vpattern.cpp` (5 139 lines) is parser + model glue; `mainwindow.cpp` 8 810 lines | — | all | UI |
| `src/app/tape` | 17 906 | Measurement and known-measurement editor | — | — | UI |
| `src/app/puzzle` | 27 553 | Manual layout editor (`.vlt`, watermarks `.vwm`) | — | — | UI |
| `src/test` | 28 435 | Qt Test suites (54 `tst_*.cpp`) | testlib | — | Test |

Seamly2D has the same library set minus `graaflib`, `vganalytics` and `vhpgl`, plus a `tools`
library (2 405 lines, background images) and bundled xerces-c. Sizes: `vtools` 82 783,
`vpatterndb` 18 443 (includes the 2 727-line measurement catalogue), `ifc` 13 460, `vdxf`
13 383, `vgeometry` 9 559, `vmisc` 9 590 (no bundled codecs), `vlayout` 8 781, apps `seamly2d`
37 711 and `seamlyme` 8 525, tests 14 778 (READ: same counting method).

### 3.2 How well the core separates from Qt

* **Value types everywhere (READ `grep -o` counts, `vgeometry` / `vlayout` / `vpatterndb`):**
  `QPointF` 687 / 358 / 209, `QLineF` 215 / 357 / 238, `QVector` 256 / 570 / 421, `QString` 531 /
  401 / 587, `QPainterPath` 21 / 87 / 46, `QTransform` 20 / 54 / 2, `QJsonObject` 26 / 12 / 18.
  `QSharedData` implicit sharing (`*_p.h` private-data files) is the copy pattern throughout. These
  map to plain Rust structs, `Vec`, and `Arc` or persistent maps (INFERRED).
* **Application singleton inside geometry (READ):** `VAbstractApplication::VApp()` is called from
  `vgeometry` (pedantic throw-or-warn in `varc.cpp`, `vellipticalarc.cpp`,
  `vabstractcubicbezier.cpp`; global approximation scale at `vabstractcubicbezier.cpp:615`; line
  width for hit tolerance at `vabstractcurve.cpp:677`), from `vpatterndb` (`calculator.cpp`,
  `vcontainer.cpp`, `vformula.cpp`, `vpassmark.cpp`, `vpiece.cpp`, `vpiecenode.cpp`,
  `vpiecepath.cpp`, `vtranslatevars.cpp`, `variables/vmeasurement.cpp`) and from `vlayout`
  (`vabstractpiece.cpp`). Unit conversion goes through `VAbstractValApplication::VApp()->toPixel`
  in every tool `Create`. INFERRED: a port needs an explicit evaluation-context value passed in.
* **Global mutable state (READ: `valentina:src/libs/vpatterndb/vcontainer.h`):** static `_id`,
  `uniqueNames`, `copyCounter` maps keyed by namespace, and a static atomic `frozen` tripwire.
  INFERRED: one document per process is the practical assumption.
* **Model = DOM (READ: `VPattern::Parse`; undo commands edit `QDomElement`s):** the authoritative
  pattern state is the `QDomDocument`; `VContainer` is a derived cache rebuilt by parsing.
  INFERRED: Seamwright should invert this — a typed in-memory model is authoritative and XML is one
  serialisation.
* **Layout depends on widgets (READ):** `vlayout.qbs` depends on `VWidgetsLib`; exporters render
  a `QGraphicsScene` into `QSvgGenerator`/`QPrinter`, and PS/EPS shell out to Poppler's `pdftops`
  (`valentina:src/libs/vlayout/vlayoutexporter.cpp` lines 40-72, 175-230, 574-582).

### 3.3 Port difficulty (INFERRED)

| Layer | Difficulty | Reason |
|---|---|---|
| Geometry primitives, point and curve math | Low-moderate | Pure functions over value types; must reproduce `QLineF::angle`/`setAngle` and Qt intersection classification |
| Formula language | Moderate | Small grammar; localisation of names and decimal separators must round-trip with files |
| Data container and variables | Moderate | Plain maps; auto-generated variable names (`Line_A_B`, `Spl_…`) are a file-compatibility contract |
| Tool layer | High as translation, moderate as redesign | Fused model/view/controller per class; 45k lines of tools plus 43k of dialogs |
| Seam allowance and notches | Moderate-high | Many corner cases, but fixtures exist |
| File I/O and migration | Moderate | 82 + 54 schema versions; migrations are DOM rewrites |
| Layout and export | Moderate | Algorithms simple; output paths are Qt paint-device based |

---

## 4. The Parametric Drafting Model

### 4.1 Objects, ids and blocks

* **Geometric object kinds (READ: `enum class GOType` in
  `valentina:src/libs/vgeometry/vgeometrydef.h`):** Point, Arc, EllipticalArc, Spline, SplinePath,
  CubicBezier, CubicBezierPath, PlaceLabel. All derive from `VGObject`.
* **Object store (READ: `VContainerData` in `vcontainer.h`):** `modelingObjects`
  `QHash<quint32, QSharedPointer<VGObject>>`, `pieces` `QHash<quint32, VPiece>`, `piecePaths`
  `QHash<quint32, VPiecePath>`, plus typed variable maps. Ids are unsigned integers from a
  per-namespace counter (`getNextId`, `UpdateId`).
* **Pattern blocks (READ: `VPattern::ParseDrawElement`):** a pattern is a sequence of
  `<draw name="…">` blocks (Seamly2D `<draftBlock>`), each holding `<calculation>` (drafting
  tools), `<modeling>` (copies of calculation objects that pieces reference), `<details>` (pieces)
  and `<groups>`.
* **Modeling copies (READ: `valentina:src/app/share/collection/TestDart.val`):** a piece never
  references a drafting object directly; each piece node references a `<modeling>` object
  (`type="modeling" idObject="8"`), which is itself a node tool (`VNodePoint`, `VNodeArc`,
  `VNodeEllipticalArc`, `VNodeSpline`, `VNodeSplinePath`). INFERRED purpose: per-use attributes and
  derived copies (Union, Duplicate) without touching the draft.
* **Auto-registered lines (READ: `VToolBisector::Create`, `VToolNormal::Create`):** a tool that
  draws a line calls `data->AddLine(firstId, secondId)`, which creates the `Line_A_B` length and
  `AngleLine_A_B` angle variables.

### 4.2 Variables

READ: `BuilInVariables()` in `valentina:src/libs/ifc/ifcdef.cpp` lines 298-370.

| Prefix / name | Meaning |
|---|---|
| `M_`, known measurement names, `@custom` | Body measurements from the attached measurement file |
| `Increment_`, `#name` | User increments (pattern-level formula variables); Seamly2D calls them "variables" (READ: `toVersion0_6_9`) |
| `Offset_` | Graduated-curve offsets; evaluated into a local container per tool (READ: `VToolGraduatedCurve::Create`) |
| `Line_`, `AngleLine_` | Length and angle of every drawn line |
| `Spl_`, `Arc_`, `ElArc_`, `SplPath` | Curve lengths |
| `Angle1…`/`Angle2…`, `Radius…`, `Radius1ElArc_`/`Radius2ElArc_`, `C1Length…`/`C2Length…`, `RotationElArc_` | Curve end angles, radii, control-handle lengths, ellipse rotation |
| `Seg_` | Segment lengths of curve paths |
| `CurrentLength`, `CurrentSeamAllowance` | Context variables while evaluating piece-node formulas |
| `PieceArea_`, `PieceSeamLineArea_` | Piece areas (Valentina only) |

Increments live under `<increments>` and, since 0.6.2, `<previewCalculations>` (READ: `ToV0_6_2`
→ `AddTagPreviewCalculationsV0_6_2`). INFERRED, unverified: preview calculations are increments
meant for checks rather than drafting; read `dialogincrements.cpp` before relying on this.

### 4.3 Formula language

* **Engine (READ):** `qmuparser` is a Qt adaptation of muParser (file header "Copyright (C) 2013
  Ingo Berg" with MIT-style permission text; directory has `LICENSE_BSD.txt`; README lists
  "QMuParser - BSD license"). Bytecode compiler `qmuparserbytecode.cpp`, token reader, callbacks.
* **Operators (READ: `ECmdCode` in `qmuparserdef.h`):** comparisons, arithmetic, power, logical
  and/or, ternary `?:` (`cmIF`/`cmELSE`). The unary minus is the locale's negative sign
  (`DefineInfixOprt(LocaleNegativeSign(m_locale), UnaryMinus)` in `qmuparser.cpp`).
* **Functions (READ: `QmuParser::InitFun`, 38 `DefineFun` lines):** `degTorad radTodeg sin cos tan
  sinD cosD tanD asin acos atan atan2 asinD acosD atanD sinh cosh tanh asinh acosh atanh log2
  log10 log ln exp sqrt sign rint r2cm csrCm csrInch abs fmod sum avg min max`; constants `_pi`,
  `_e`; `Calculator` adds `warning(msg, value)`. Seamly2D lacks `r2cm`, `csrCm`, `csrInch` (READ:
  its `qmuparser.cpp`). `r2cm` rounds to one decimal; `csrCm`/`csrInch` are "cut, split and rotate
  modeling operation" with three arguments (READ: `valentina:src/libs/vpatterndb/
  vtranslatevars.cpp` lines 239-256; `qmuparser.cpp` line 257).
* **Evaluation (READ: `Calculator::EvalFormula`, `Calculator::VarFactory`):** a plain number
  short-circuits through `QLocale::C().toDouble`; otherwise variables resolve from an `immer::map`
  of `VInternalVariable`s; unknown names starting with `#` evaluate to NaN, other unknown names
  throw. A per-thread compiled-bytecode cache sits in `VAbstractTool::CheckFormula` (READ: comment
  in `valentina:src/test/ValentinaTest/tst_formulacache.h`).
* **Localisation (READ: `VTranslateVars` declarations):** `FormulaToUser` /
  `FormulaFromUser(formula, osSeparator)` translate variable names, function names and decimal
  separators between the stored form and the user's locale; function names themselves are
  translatable strings. INFERRED: the stored form is canonical English names with `.` decimals;
  a Seamwright importer needs only the canonical grammar, an editor that shows localised formulas
  needs the tables too.
* **Units (READ):** formula results are in pattern units and converted with `toPixel`; internal
  geometry is in pixels at 96 DPI (`PrintDPI = 96.0` in `valentina:src/libs/vmisc/defglobal.h`;
  `enum class Unit {Mm, Cm, Inch, Px}` in `def.h`). Seamly2D identical (`seamly2d:src/libs/vmisc/
  def.cpp` line 220).

### 4.4 Recomputation and dependencies

* **Full re-parse on every edit (READ):** `SaveToolOptions::redo` swaps the DOM element and emits
  `NeedLiteParsing(Document::LiteParse)` (or `NeedFullParsing`); the signal is connected to
  `VAbstractPattern::LiteParseTree` (e.g. `vabstractoperation.cpp:768`,
  `vtoolabstractcurve.cpp:553`). `LiteParseTree` calls `Parse`, which iterates every root child
  (`ParseRootElement`) and every tool element. Modes: `FullParse` (recreate scene items),
  `LiteParse` (recompute after a tool edit), `FullLiteParse` and `LitePPParse` (values-only
  reparse of all blocks or the active block, with graph rebuilding disabled) (READ: comments in
  `VPattern::Parse` and on `VPatternGraph::m_graphRebuildEnabled`).
* **Ordering contract (INFERRED from the above):** evaluation order is document order; a tool must
  appear after everything it references. The history list (`VToolRecord`) mirrors this order.
* **Dependency graph (READ: `vpatterngraph.h`):** `VPatternGraph` wraps
  `graaf::directed_graph<VNode, VEdge>` behind a `QReadWriteLock`; vertices are tools or objects;
  edges come from tool inputs (`patternGraph->AddEdge(firstPointId, id)`) and formula tokens
  (`doc->FindFormulaDependencies(formula, id, varData)`). It serves garbage collection of stale
  modeling objects and union tools (`VPattern::GCStaleModelingObjects`, `GCStaleUnionTools`) and
  the dependencies widget (`valentina:src/app/valentina/dialogs/vwidgetdependencies.cpp`).
  Seamly2D has no graph.
* **Piece refresh (READ: `VPattern::Parse`):** piece geometry is refreshed after a debounce timer
  in GUI mode, immediately in test mode.
* **Failure behaviour (READ: `LiteParseTree` catch blocks):** a failing tool aborts the parse,
  disables the GUI, and in console mode exits with `V_EX_NOINPUT`. INFERRED: there is no partial
  evaluation that keeps unaffected objects valid when one tool fails.

### 4.5 Groups and operations

* Groups (`<groups><group><item …/>`) control visibility and carry tags (READ:
  `VAbstractPattern::TagGroups/TagGroup/TagGroupItem`).
* Operations (rotation, flipping by line or axis, move) take a list of source objects and create
  new named copies with a suffix, stored as `<operation>` elements with `<source>` and
  `<destination>` children (READ: element names in `valentina:src/libs/ifc/schema/pattern/
  v1.2.1.xsd`; `valentina:src/libs/vtools/tools/drawTools/operation/vabstractoperation.cpp`).

---

## 5. Drafting Tool Catalogue (2D Tool Parity Inventory)

Sources (READ): `enum class Tool` (`valentina:src/libs/vmisc/def.h` lines 214-281;
`seamly2d:src/libs/vmisc/def.h` lines 275-332); XML `type` strings (`ToolType` constants in each
tool's `.cpp`); geometry from each tool's static `FindPoint` or `Create`. Presets (marked †) are
dialog modes of another tool and are never stored as their own type (READ: `vhistorymanager.cpp`
comment "Same as Tool::CutArc, but tool will never has such type"; `DialogAlongLine::Build`,
`DialogCutArc::Build`). Column "S2D" = present in Seamly2D (READ: its `Tool` enum and tool
headers); "renamed" gives the Seamly2D class/tag where it differs.

### 5.1 Point tools (21)

| # | Tool (XML `type`) | Inputs | Result | S2D |
|---|---|---|---|---|
| 1 | Base point (`single`) | x, y | Free point; the only movable root of a block (READ: `vtoolbasepoint.h` brief) | yes (`BasePointTool`) |
| 2 | Point at distance and angle (`endLine`) | base point, length formula, angle formula | Point on ray from base point (READ: `VToolEndLine`) | yes |
| 3 | Point along line (`alongLine`) | two points, length formula | Point at distance from the first point toward the second (READ: `vtoolalongline.h`) | yes |
| 4 | Midpoint † | two points | Along-line preset with half-length formula (READ: `Tool::Midpoint`, `DialogAlongLine::Build` sets mid-point mode) | yes |
| 5 | Shoulder point (`shoulder`) | line p1-p2, shoulder point, length | Point on the extension of p1→p2 at given distance from the shoulder point: line-circle intersection, picks the solution beyond p2 with matching rounded angle (READ: `VToolShoulderPoint::FindPoint`) | yes |
| 6 | Normal (`normal`) | two points, length, extra angle | Point on the perpendicular at the first point (READ: `vtoolnormal.h`, `FindPoint(first, second, length, angle)`) | yes |
| 7 | Bisector (`bisector`) | three points, length | Point on the bisector of angle p1-p2-p3 at given length from p2 (READ: `VToolBisector::FindPoint`) | yes |
| 8 | Line intersection (`lineIntersect`) | two lines (4 points) | Intersection of the two infinite lines (READ: `vtoollineintersect.h`) | yes |
| 9 | Point of contact (`pointOfContact`) | line (2 points), centre point, radius formula | Intersection of line and circle (READ: `VToolPointOfContact::FindPoint(radius, center, p1, p2)`) | renamed `IntersectArcLineTool`, tag unchanged |
| 10 | Height / perpendicular foot (`height`) | line, point | Projection of the point onto the line (READ: `VToolHeight::FindPoint`) | yes |
| 11 | Triangle (`triangle`) | axis (2 points), hypotenuse (2 points) | Point on the axis forming a right angle with the hypotenuse ends; solved by 1-pixel stepping search (READ: `VToolTriangle::FindPoint`) | yes |
| 12 | Point from X and Y (`pointOfIntersection`) | two points | Point with x of the first and y of the second (READ: `vtoolpointofintersection.cpp` line 141) | renamed `PointIntersectXYTool`, tag `intersectXY` |
| 13 | Line ∩ axis (`lineIntersectAxis`) | line, base point, angle | Intersection of the line with a ray through the base point (READ: `VToolLineIntersectAxis::FindPoint(axis, line)`) | yes |
| 14 | Curve ∩ axis (`curveIntersectAxis`) | curve, base point, angle | Intersection of a ray with the flattened curve; also cuts the curve into two segments (READ: `VToolCurveIntersectAxis::FindPoint(point, angle, curvePoints)`; segment attributes in schema) | yes |
| 15 | Arc ∩ axis † | arc, base point, angle | Curve-∩-axis preset restricted to arcs (READ: `MainWindow::ToolArcIntersectAxis` uses `DialogCurveIntersectAxis`) | yes |
| 16 | Intersection of arcs (`pointOfIntersectionArcs`) | two arcs, which-solution flag | One of the two arc-arc intersections (READ: `FindPoint(arc1, arc2, CrossCirclesPoint)`) | yes |
| 17 | Intersection of circles (`pointOfIntersectionCircles`) | two centres, two radius formulas, which-solution | Circle-circle intersection (READ: `FindPoint(c1, c2, r1, r2, crossPoint)`) | renamed `IntersectCirclesTool` |
| 18 | Intersection of curves (`pointOfIntersectionCurves`) | two curves, vertical and horizontal selector | Chooses among multiple flattened-curve intersections by top/bottom and left/right (READ: `FindPoint(curve1Points, curve2Points, VCrossCurvesPoint, HCrossCurvesPoint)`); also cuts both curves | yes |
| 19 | Point from circle and tangent (`pointFromCircleAndTangent`) | centre, radius formula, external point, which-solution | Tangent point on the circle from the external point (READ: `FindPoint(p, center, radius, crossPoint)`) | renamed `IntersectCircleTangentTool` |
| 20 | Point from arc and tangent (`pointFromArcAndTangent`) | arc, external point, which-solution | Tangent point on an arc (READ: `FindPoint(p, arc, pType)`) | yes |
| 21 | True darts (`trueDarts`) | base line (2 points), dart (3 points) | Two points that true the dart legs by rotating the base line about the dart apex (READ: `VToolTrueDarts::FindPoint`) | yes |

### 5.2 Cut tools (5)

| # | Tool | Inputs | Result | S2D |
|---|---|---|---|---|
| 22 | Cut spline (`cutSpline`) | spline, length formula | Point on the curve at length; splits into two sub-curves (READ: `vtoolcutspline.h` brief) | yes |
| 23 | Cut spline path (`cutSplinePath`) | spline path, length | Same on a path (READ) | yes |
| 24 | Cut arc (`cutArc`) | arc, length | Point on arc at length; two sub-arcs (READ) | yes |
| 25 | Arc start † | arc | Cut-arc preset at the start (READ: `DialogCutArc::Build`, `Tool::ArcStart`) | no |
| 26 | Arc end † | arc | Cut-arc preset at the end (READ: `Tool::ArcEnd`) | no |

Since schema 1.2.0, cut and intersection results store explicit segment ids (READ: `ToV1_2_0` →
`ExplicitSegmentIdsV1_2_0`; attributes `segment1Id…segment4Id` in `ifcdef.cpp` lines 163-174),
and sub-curves can carry names and aliases (`curve1Name1`, `curve1Alias1`, …, lines 148-161).

### 5.3 Line and curve tools (11)

| # | Tool (XML) | Definition | S2D |
|---|---|---|---|
| 27 | Line (`<line>`) | Segment between two points; registers `Line_`/`AngleLine_` (READ: `vtoolline.h`) | yes |
| 28 | Arc (`<arc type="simple">`) | Centre, radius, start and end angle formulas (READ: `VArc` constructor) | yes |
| 29 | Arc with length (`arcWithLength`) | Centre, radius, start angle, arc length (READ: `VArc(length, …)` constructor) | yes |
| 30 | Elliptical arc (`<elArc type="simple">`) | Centre, two radii, start/end angles, rotation (READ: `VEllipticalArc` constructor) | yes |
| 31 | Elliptical arc with length (`ellipticalArcWithLength`) | As above with length instead of end angle (READ) | no |
| 32 | Spline (`simpleInteractive`; legacy `simple`) | Two end points, end angles, handle lengths or `kAsm1/kAsm2/kCurve` coefficients; handles draggable (READ: `VSpline` constructors; `TestDart.val` attributes) | yes |
| 33 | Cubic Bezier (`cubicBezier`) | Four existing points (READ: `VToolCubicBezier`) | yes |
| 34 | Spline path (`pathInteractive`; legacy `path`) | Sequence of points with per-point angle and handle-length formulas (`<pathPoint>`) (READ: `VToolSplinePath`, `VSplinePoint`) | yes |
| 35 | Cubic Bezier path (`cubicBezierPath`) | Sequence of points, every 3 forming a cubic segment (READ: `VToolCubicBezierPath`, `SubSplOffset`) | yes |
| 36 | Parallel curve (`parallelCurve`) | Source curve, width formula → offset curve via `curve->Offset(width)` (READ: `VToolParallelCurve::Create` line 107) | no |
| 37 | Graduated curve (`graduatedCurve`) | Source curve, list of named offset formulas → variable-width outline via `Outline(distances)` (READ: `VToolGraduatedCurve::Create`; `Outline` in `vabstractcurve.h` line 126) | no |

### 5.4 Operations and groups (5)

| # | Tool (XML) | Definition | S2D |
|---|---|---|---|
| 38 | Rotation (`<operation type="rotation">`) | Copies of selected objects rotated about an origin point by an angle formula, names get a suffix (READ: `VToolRotation`) | yes |
| 39 | Flipping by line (`flippingByLine`) | Mirror copies across a line through two points (READ) | renamed `VToolMirrorByLine`, tag unchanged |
| 40 | Flipping by axis (`flippingByAxis`) | Mirror across a vertical or horizontal axis through a point (READ) | renamed `VToolMirrorByAxis` |
| 41 | Move (`moving`) | Translate by angle and length, with optional rotation about an origin (READ: `VToolMove`; Valentina has `rotationAngle` attribute) | yes |
| 42 | Group | Named visibility set of objects with tags (READ: `Tool::Group`, `TagGroups`) | yes, with add/move/remove-item commands |

### 5.5 Piece-level tools (7)

| # | Tool | Definition | S2D |
|---|---|---|---|
| 43 | Piece (`<detail>`; tool `VToolSeamAllowance`) | Closed path of node references plus seam allowance, labels, grainline, internal paths, pins, place labels (§6) | renamed `PatternPieceTool`, tag `piece` |
| 44 | Piece path (`<path>`; `VToolPiecePath`) | Internal path or custom seam-allowance path (`PiecePathType` {PiecePath, CustomSeamAllowance, InternalPath}) (READ: `def.h` lines 205-211) | renamed `InternalPathTool` |
| 45 | Pin (`pin`) | Point attached to a piece (used to anchor labels/grainline) (READ: `VToolPin`) | renamed anchor (`AnchorPointTool`, tag `anchor`, READ `toVersion0_6_5`) |
| 46 | Place label (`placeLabel`) | Marking symbol with width/height/angle formulas; 10 shapes {Segment, Rectangle, Cross, Tshaped, Doubletree, Corner, Triangle, Hshaped, Button, Circle} (READ: `PlaceLabelType` in `vgeometrydef.h` lines 62-74) | no |
| 47 | Insert node | Adds existing drafting objects into an existing piece path (READ: `Tool::InsertNode`, `DialogInsertNode`; INFERRED behaviour from the name and dialog) | yes (`InsertNodes`) |
| 48 | Union (`<tools type="unionDetails">`) | Joins two pieces along an edge (`indexD1`, `indexD2`), optionally retaining originals (READ: `VToolUnionDetailsInitData` in `vtooluniondetails.h` lines 53-55) | renamed `UnionTool`, tag `union` |
| 49 | Duplicate piece | Copies a piece (READ: `Tool::DuplicateDetail`, `DialogDuplicateDetail`); INFERRED: via new modeling copies | no |

Not counted as drafting tools: background images (pixmap/SVG, Valentina `Tool::BackgroundImage*`;
Seamly2D `Tool::BackgroundImage` via its `tools` library) and node tools (`NodePoint`,
`NodeArc`, `NodeElArc`, `NodeSpline`, `NodeSplinePath`), which are internal copies (READ).

**Totals (READ by enumeration above):** Valentina 49 tools (45 distinct behaviours + 4 presets).
Seamly2D 42: it lacks ellipse-with-length, parallel curve, graduated curve, place label,
duplicate piece, and the arc start/end presets (49 − 7 = 42; Midpoint and Arc-∩-axis presets
exist in its enum, READ `seamly2d:src/app/seamly2d/dialogs/history_dialog.cpp` line 377).

**Implementation notes for parity (READ unless marked):**

* Curve-based point tools (14, 18) intersect *flattened* polylines, so results depend on the
  approximation scale (§7.2).
* Triangle (11) is solved by integer stepping: `step = 1` pixel, `qFloor` on lengths, loop until
  `c² <= a² + b²` (READ: `VToolTriangle::FindPoint`). Resolution ≈ 1 px = 0.26 mm at 96 DPI
  (INFERRED arithmetic). REIMPLEMENT analytically (Thales circle on the hypotenuse ∩ axis).
* Shoulder point (5) compares `qRound(line.angle())` to pick the branch (READ), which fails near
  angle rounding boundaries (INFERRED).
* True darts (21) returns (0,0) for both points when its construction line misses (READ), a
  silent degenerate result rather than an error.

---

## 6. Pieces

### 6.1 Piece data model

READ: `VPattern::ParseDetailElement` / `ParseDetailInternals` (attribute and tag names), and
`VAbstractPiece` getters in `valentina:src/libs/vlayout/vabstractpiece.cpp` lines 1395-2010.

* **Main path:** ordered `<nodes><node idObject= type= reverse= …/>` referencing modeling
  objects; curve nodes have `reverse`. Closed flag, `version`, `uuid`.
* **Piece flags:** `seamAllowance`, `seamAllowanceBuiltIn`, `width` (SA formula), `hideMainPath`,
  `sewLineOnDrawing`, `forbidFlipping`, `forceFlipping`, `followGrainline`, `symmetricalCopy`,
  `showFullPiece`, `trueZeroWidth`, `piecePriority`, `inLayout`, `united`, `shortName`,
  `gradationLabel`, buffer (`bufferInLayout`, `bufferName`, `bufferWidth`, `bufferVisible`).
* **Children:** `<data>` (piece label: letter, annotation, orientation, rotation way, tilt, fold
  position, quantity, on-fold, materials), `<patternInfo>` (pattern label), `<grainline>`,
  `<csa>` (custom seam-allowance paths with start/end nodes and include type
  `PiecePathIncludeType` {AsMainPath, AsCustomSA}), `<iPaths>` (internal paths), `<pins>`,
  `<placeLabels>`, `<mirrorLine>` (fold line, 0.9.7+), `<offsetLines>` (1.2.1+, attributes
  `start end startName endName width visible typeLine notMirrored`, READ from `v1.2.1.xsd`).
* **Per-node attributes (READ: `node` element in `v1.2.1.xsd`):** `before`/`after` (per-node SA
  width formulas), `angle` (`PieceNodeAngle`), `excluded`, `passmark`, `passmarkLine`,
  `passmarkAngle`, `passmarkAngleFormula`, `passmarkLength`, `passmarkWidth`,
  `passmarkVisibilityFormula`, `manualPassmark*`, `showSecondPassmark`, `passmarkClockwiseOpening`,
  `passmarkNotMirrored`, cutting-mode attributes for built-in/left/right/single passmarks,
  `checkUniqueness`, `allowCollapse`, `bufferSoftExcluded`, and check width/height references.
  This list is longer than 40 attributes; a Seamwright importer should round-trip unknown ones
  (INFERRED).

### 6.2 Seam allowance construction

READ: `VAbstractPiece::Equidistant` (`vabstractpiece.cpp` lines 1549-1668), helpers above it
(lines 86-1366), `CheckLoops`/`CheckLoop` (`vgeometrydef.h` lines 155-260).

1. Input is the flattened main path as `VSAPoint`s (point + per-node SA before/after + angle
   type); curves are already polylines.
2. Width is clamped to `VSAPoint::minSAWidth` (`1.5 × accuracyPointOnLine`, i.e. 1.5 × 0.1555 mm)
   unless `trueZeroWidth` (READ: `vsapoint.h` line 101, `vgeometrydef.h` line 97).
3. `CorrectPathDistortion` and `CorrectEquidistantPoints` remove near-duplicate and collinear
   points; fewer than 3 points is an error ("Not enough points to build seam allowance"), thrown
   in pedantic mode, warned otherwise.
4. The path is closed and, for each vertex, `EkvPoint(prev, cur, next, width)` builds the offset
   corner. Dispatch (`DispatchAngleType`) handles: equal "big lines", near-straight, full circle,
   acute angle or dart (`HandleAcuteOrDart`), unbounded, large angle, parallel; then applies the
   node's `PieceNodeAngle` rule: `ByLength`, `ByPointsIntersection`, `ByFirstEdgeSymmetry`,
   `BySecondEdgeSymmetry`, `ByFirstEdgeRightAngle`, `BySecondEdgeRightAngle` (`ByLengthCurve`
   is runtime-only) (READ: `def.h` lines 134-144; functions `AngleByLength` … `AngleBySecondRightAngle`).
   "Prong" detection (`FoundProng`) handles dart tips.
5. If the closing vertex needs it, a rollback step (`RollbackByLength`, `…Symmetry`,
   `…PointsIntersection`, `…SecondEdgeRightAngle`) rebuilds the start (READ: switch in
   `Equidistant`; `Q_STATIC_ASSERT` that `PieceNodeAngle` has 7 members).
6. `RemoveDublicates`, then `CheckLoops`: repeat up to 10 000 times — find all crossings between
   non-adjacent segments, compute each candidate loop's area with shoelace prefix sums, cut off
   the smallest loop; stop when none remain. Then re-correct and de-distort.
7. Custom SA paths (`<csa>`) replace parts of the result; built-in SA treats the main path as the
   cut line (READ: flags above; INFERRED for the exact splice, see `VPiece::SeamAllowancePoints`).

`IsAllowanceValid` checks that both base and allowance have negative signed area (consistent
winding) and that the base lies inside the allowance (READ: `vabstractpiece.cpp` lines 1816-1836).

**Failure modes (READ evidence, INFERRED interpretation):**

* Loop removal is topological guesswork: the comment above `CheckLoop` records that cutting the
  first-found loop "throws away" most of an outline depending on the start node; the
  smallest-area rule is a heuristic and can still remove a legitimate region when SA exceeds a
  feature's size.
* Complexity: O(n²) crossings per pass × up to 10 000 passes on dense flattened curves.
* The output is a polyline; there is no curve-preserving offset for SA, so DXF/plotter output of
  SA is segmented (INFERRED from `QVector<VLayoutPoint>` return type).
* Regression history is large: 122 fixture directories in `valentina:src/test/ValentinaTest/
  share`, many named after issues (`Issue_923`, `Issue_937_case*`, `DP_6_hem_by_*` per angle
  type) (READ: directory listing).

INFERRED recommendation: reimplement SA in Seamwright on a robust polygon-offset / boolean core
(winding-number-based self-union rather than loop cutting), keep Valentina's per-corner rules as
the corner-shape layer, and use the 257 fixture JSON files as acceptance tests.

### 6.3 Curve offsets (parallel and graduated curves)

`VSpline::OffsetCurve_r`: linear segments are shifted along the normal; non-linear curves are
`Reduce()`d into simple sub-curves which are `Scale()`d by the distance (or a distance function for
graduated curves) (READ: `valentina:src/libs/vgeometry/vspline.cpp` lines 1186-1260). INFERRED:
this is the "reduce then scale" approach described in Pomax's *A Primer on Bézier Curves*;
there is no attribution comment (READ: `grep -i pomax|bezier.js` empty).

### 6.4 Notches (passmarks)

READ: `valentina:src/libs/vpatterndb/vpassmark.cpp` (1 337 lines), enums in `def.h` lines 146-177.

* Line types (9): OneLine, TwoLines, ThreeLines, TMark, ExternalVMark, InternalVMark, UMark,
  BoxMark, CheckMark (builders `CreateUMarkPassmark`, `CreateBoxMarkPassmark`,
  `CreateCheckMarkPassmark`, …).
* Angle types (8): Straightforward, Bisector, Intersection, IntersectionOnlyLeft,
  IntersectionOnlyRight, Intersection2, Intersection2OnlyLeft, Intersection2OnlyRight.
* Per-node length/width/angle formulas, visibility formula, clockwise opening, mirror control.
* Output for layout: `VLayoutPassmark { QVector<QLineF> lines; … }` (READ: `vgeometrydef.h` line 76).
* Seamly2D: 7 notch types and 3 sub-types (§2).

### 6.5 Grainline, labels, internal paths, pins, place labels

* **Grainline (READ: `VGrainlineData`, `GrainlineArrowDirection` with 12 values in
  `floatitemdef.h`):** position, length and rotation (formulas), or anchored between two pins;
  `followGrainline` constrains layout rotation.
* **Labels (READ: `VPieceLabelData`, `VPatternLabelData`, `VTextManager`, label template schema
  `label_template/v1.0.0.xsd`):** template lines with placeholders. 53 distinct `pl_*` placeholder constants exist (approximate `grep` count),
  e.g. `pl_size`, `pl_height`, `pl_pName`, `pl_pLetter`, `pl_pQuantity`, `pl_mFabric`,
  `pl_wOnFold`, `pl_currentArea`, `pl_finalMeasurement`, `pl_dimensionX…Z` (READ: `grep -o
  "pl_[a-zA-Z]*"` over `ifc`, `vmisc`, `vformat`, `vlayout`). Labels can render through bundled
  single-line SVG fonts for plotters (READ: `valentina:src/libs/vmisc/svgfont/`,
  `valentina:src/app/share/svgfonts/{EMS,Hershey,ISF,Relief}`).
* **Internal paths (READ: `PiecePathType::InternalPath`):** lines and curves inside the piece
  (darts, pocket placement), with cut/visible options.
* **Pins and place labels:** §5.5 rows 45-46.
* **Fold / mirror line (READ: `VFoldLine`, 1 061 lines; `FoldLineType` {TwoArrowsTextAbove,
  TwoArrowsTextUnder, TwoArrows, Text, ThreeDots, ThreeX, None}; `<mirrorLine p1 p2 type
  fontSize>`):** a piece can be drafted as a half and shown or laid out in full
  (`showFullPiece`, `symmetricalCopy`).

### 6.6 Piece-to-piece relationships

* **Union** joins two pieces along a shared edge and can keep or hide originals (READ: §5.5 row
  48). This is the only explicit two-piece relation.
* **Shared drafting objects:** two pieces whose nodes reference modeling copies of the same
  calculation object share that geometry (READ: modeling `idObject` mechanism). INFERRED: this is
  how drafters express "these edges are the same seam", but it is not recorded as a seam.
* No seam pairing, match-points between pieces, or sewing order exist (READ: absence, finding 10).

### 6.7 Units

Pattern unit (`<unit>` = mm, cm or inch) applies to all formulas and stored coordinates; internal
computation in 96-DPI pixels; measurement files have their own unit and are converted on load
(READ: `VMeasurements::Units`; `Unit` enum; INFERRED for the conversion site). Accuracy constants
are defined in mm then converted: `accuracyPointOnLine = MmToPixel(0.1555)`, layout `accuracy =
MmToPixel(0.5)` (READ: `vgeometrydef.h` line 97, `vabstractpiece.h` line 418).

---

## 7. Geometry and Numerics

### 7.1 Angle and coordinate conventions

* All angle math uses `QLineF::angle()` / `setAngle()` / `angleTo()` (READ: `VToolTrueDarts::
  FindPoint`, `VToolBisector::FindPoint`, `VToolShoulderPoint::FindPoint`). INFERRED (Qt
  documented behaviour, not verified in this study): Qt measures degrees counter-clockwise from
  the positive x axis *as seen on screen* while scene y points down, so stored angles such as
  `angle="270"` mean "straight down on screen". Seamwright must reproduce this convention exactly
  for imported files.
* Line intersection uses `QLineF::intersects` with its {No, Bounded, Unbounded} classification
  (READ: `VToolTriangle::FindPoint`).
* Fuzzy comparisons: `VFuzzyComparePoints` (distance ≤ accuracy), `VFuzzyOnAxis`,
  `IsPointOnLineviaPDP` (READ: `vgeometrydef.h` lines 99-118).

### 7.2 Curve flattening and lengths

* `PointBezier_r` adaptive recursive subdivision with `curve_collinearity_epsilon = 1e-30`,
  `curve_angle_tolerance_epsilon = 0.01`, `m_angle_tolerance = 0`, `m_cusp_limit = 0`,
  `curve_recursion_limit = 32`, `m_distance_tolerance_square = (0.5 / scale)²` (READ:
  `vabstractcubicbezier.cpp` lines 78-330).
* INFERRED: these identifiers match the Anti-Grain Geometry `curve4_div::recursive_bezier`
  routine; no attribution comment exists in the file (READ: `grep -i "anti-grain|agg"` empty).
  Treat as a licensing question (§13.3, §16) and do not port this function verbatim; use a
  clean-room flattener instead.
* `LengthBezier` = `PathLength(GetCubicBezierPoints(…, scale))` (READ), so lengths depend on the
  approximation scale (finding 7).
* `VSpline::IsLinear` uses a tolerance of `MmToPixel(0.000000001)` (READ: `vspline.cpp`).

### 7.3 Known numerically weak spots (READ evidence, INFERRED judgement)

| Spot | Evidence | Risk |
|---|---|---|
| Triangle tool stepping search | `VToolTriangle::FindPoint`, `step = 1`, `qFloor` | ≈1 px resolution; may not terminate gracefully on near-parallel input (the code checks parallel axes first) |
| Shoulder point branch choice | `qRound(line.angle())` comparison | Wrong branch near rounding boundaries |
| Curve intersections on polylines | `FindPoint(curvePoints…)` signatures | Approximation-scale dependent; tangential intersections missed |
| Seam allowance loops | `CheckLoops` comment, 122 fixture dirs | Heuristic topology repair |
| Length-dependent formulas | `LengthBezier` | Results change with a display setting |
| Degenerate true dart | returns (0,0) | Silent wrong geometry |

---

## 8. Measurements and Sizing

### 8.1 Individual measurements (`.vit`)

Customer metadata (name, birth date, gender, email), unit, a list of `<m name value full_name
description specialUnits …>` where `value` may be a formula over other measurements, optional
images, and a link to a known-measurements database by UUID (READ: `VMeasurements` API in
`valentina:src/libs/vformat/vmeasurements.h` lines 75-156; `SetKnownMeasurements(QUuid)`).
Schema 0.2.0 → 0.6.2 (12 XSDs) in Valentina, 0.2.0 → 0.3.4 (6 XSDs) in Seamly2D (READ).

### 8.2 Multisize measurements (`.vst`)

* **Valentina (READ: `VMeasurement::CalcValue`, `vmeasurement.cpp` lines 150-176;
  `MeasurementDimension` in `vdimensions.h` lines 37-43):** up to three dimensions chosen from X
  (height), Y (size: chest half-circumference), W (waist half-circumference), Z (hip
  half-circumference); each with base, min, max, step, labels and optional custom name.
  Value = `base + kA·shiftA + kB·shiftB + kC·shiftC + correction`, where `kX = (current − base) /
  step`, and `correction` is looked up from a per-(A,B,C) correction table. Restrictions limit
  valid dimension combinations; `fullCircumference` switches Y/W/Z semantics. Schema elements:
  `dimensions/dimension`, `restrictions/restriction`, `corrections/correction`, `labels/label`,
  `m` with `base shiftA shiftB shiftC` (READ: `multisize_measurements/v0.6.2.xsd`). Schema 0.3.0 →
  0.6.2 (14 XSDs).
* **Seamly2D (READ: `multi_size_measurements/v0.4.5.xsd`):** two fixed dimensions (size and
  height) with `base`, `size_increase`, `height_increase` per measurement. Schema 0.3.0 → 0.4.5.
* **How sizes drive a pattern (READ: `VMeasurements::ReadMeasurements(baseA, baseB, baseC)`;
  `VPattern` modes `FullLiteParse`/`LitePPParse` used "such as a size switch" per the
  `VPatternGraph` comment):** the user selects current dimension values; measurement variables
  are recomputed and the whole pattern is re-parsed. Grading is therefore formula-driven, not
  rule-table grading of points (INFERRED).
* Valentina 0.8.8 removed the old in-pattern `<gradation>` element (READ: `ToV0_8_8` →
  `RemoveGradationV0_8_8`); Seamly2D still has `gradation/heights/sizes` (READ: element list of
  its `v0.7.5.xsd`).

### 8.3 Body-measurement sets

* **Valentina:** known measurements are external `.vkm` files (schema `known_measurements/
  v1.0.0.xsd`) loaded from a directory scan (`QDirIterator(path, {"*.vkm"}, …)` in
  `vknownmeasurementsdatabase.cpp` line 157); none ship in the clone (READ: `find -name "*.vkm"`
  empty). One sample multisize table ships: `valentina:src/app/share/tables/multisize/
  GOST_man_ru.vst` (READ).
* **Seamly2D:** 247 built-in measurements in groups with 105 diagrams and translations (READ,
  §2); pattern-making-system metadata in `seamly2d:src/libs/vpatterndb/pmsystems.cpp` (READ: file
  present; book names in `vtranslatevars.cpp`).
* CSV import/export of measurements (and of increments in Valentina) via a bundled LibQxt CSV
  model (READ: `valentina:src/libs/vmisc/qxtcsvmodel.cpp`; `TMainWindow` CSV functions).

---

## 9. Layout and Output

### 9.1 Automatic nesting

READ: `valentina:src/libs/vlayout/vposition.cpp`, `vbank.cpp`, `vlayoutgenerator.cpp`,
`vcontour.cpp`.

* `VBank` orders pieces (groups by priority and area: three-group, two-group, descending modes;
  optional manual priority and quantity nesting).
* For each piece, `VPosition::ArrangeDetail` launches one job per edge of the current sheet
  contour (`GlobalEdgesCount()`), run on a dedicated thread pool; each job tries
  `CombineEdges` (glue a piece edge to the contour edge, optionally mirrored) and, if enabled,
  rotations in fixed steps; `Crossing` and `SheetContains` reject overlaps; `VBestSquare` keeps
  the best candidate by resulting bounding size; `FollowGrainline` constrains orientation.
* `LayoutErrors` include `Timeout`, so runs are time-boxed (READ: `vlayoutdef.h` lines 84-92).
* INFERRED: a greedy bottom-left-style contour-gluing heuristic; no no-fit-polygon, no
  metaheuristic. Seamwright can treat nesting as a REIMPLEMENT with a modern NFP-based nester.

### 9.2 Manual layout (Puzzle, Valentina only)

Separate app with sheets, tiles, piece transforms, watermarks; layout files `.vlt` (schema
`layout/v0.1.0` → `v0.2.2`, 13 XSDs) read/written with `QXmlStreamReader/Writer`
(`vplayoutfilereader.cpp`, `vplayoutfilewriter.cpp`); imports "raw layout data" (RLD) produced by
Valentina (READ: `valentina:src/app/puzzle/`, `vpapplication.cpp` line 825, `vrawlayout.cpp`).

### 9.3 Tiled printing

`VPoster` splits a sheet into printer pages with overlap and assembly marks; `PDFTiled` export
format; watermarks (`.vwm`, schema `watermark/v1.0.0`, `v1.1.0`) (READ: `vposter.cpp` 508 lines;
`LayoutExportFormats::PDFTiled`).

### 9.4 Export formats

| Format | Valentina | Seamly2D | Mechanism (READ) |
|---|---|---|---|
| SVG | yes | yes | `QSvgGenerator` over the layout scene |
| PDF, tiled PDF | yes | yes | `QPrinter` |
| PNG, TIF | yes | yes (+ JPG, BMP, PPM) | Qt image writers |
| PS, EPS | yes | yes | PDF then external `pdftops` |
| OBJ | yes | yes | `VObjEngine` paint engine, Delaunay, z = 0 |
| DXF flat, AutoCAD R10 … 2013 (9 versions) | yes | yes | libdxfrw |
| DXF AAMA | yes (R11/12) | yes (9 versions listed) | `VDxfEngine::ExportToAAMA`; AAMA layer numbers 1-15, 19, 80, 81 (`vdxfengine.cpp` lines 96-115) |
| DXF ASTM | yes (R11/12) | listed in enum but removed from the export dialog | `ExportToASTM` (Valentina only); `seamly2d:src/app/seamly2d/dialogs/export_layout_dialog.cpp` lines 140-148 remove all ASTM entries |
| HPGL, HPGL2 (`.hpgl`/`.plt`) | yes | no | `vhpgl` |
| Raw layout data (RLD) | yes | no | For Puzzle |
| G-code (NC) | enum value "Reserved for future" | no | `vlayoutdef.h` line 74 |
| Pattern recipe | yes | no | `VPatternRecipe` writes a step-by-step description of the draft (READ: `vformat/vpatternrecipe.cpp` present; INFERRED content) |

Command-line export without GUI exists in both (`vcmdexport.cpp`, `mainwindowsnogui.cpp`) (READ).

### 9.5 Import formats

Pattern: `.val` (and Seamly2D reads `.val` and `.sm2d`). Measurements: `.vit`, `.vst`, `.vkm`
(Valentina), `.smis`, `.smms`, `.vit`, `.vst` (Seamly2D), CSV. Layout: RLD into Puzzle.
Background images: raster and SVG. No DXF, AAMA/ASTM, SVG-as-geometry or other CAD import in
either project (READ: export-only `vdxf` API; INFERRED from absence of any reader entry point —
`grep` for import functions found only CSV and RLD).

---

## 10. File Formats

### 10.1 Common mechanics

* XML, UTF-8, root element `<pattern>` for patterns, `<vit>`/`<vst>` for measurements (READ:
  `seamly2d:src/libs/vformat/measurements.cpp` lines 83-84; Valentina sample files).
* Each file has a `<version>` element. Loading runs a converter chain: detect version, validate
  against that version's XSD, apply each `ToVx_y_z` migration step (DOM rewrite) in order,
  validate against the next schema, until the current version (READ:
  `VPatternConverter` in both; `VAbstractConverter` with `MinVer/MaxVer/MinVerStr/MaxVerStr`).
* Validation: xerces-c under Qt 6 (READ: `ifc.qbs` lines 14, 110-112; Seamly2D README of its
  bundled xerces-c).
* Saving writes the current max version; a `readOnly` root attribute and a downgrade path
  (`DowngradeToCurrentMaxVersion`) exist (READ: Valentina `vpatternconverter.h` line 71;
  Seamly2D `isReadOnly`).
* Numbers are written in the C locale; formulas in canonical form (§4.3).

### 10.2 Valentina pattern `.val`

Version 0.1.4 → 1.2.1, 82 XSD files under `valentina:src/libs/ifc/schema/pattern/` (READ:
listing). Converter `valentina:src/libs/ifc/xml/vpatternconverter.cpp` (2 962 lines) has explicit
steps `ToV0_2_0 … ToV1_2_1` (READ: function list). Notable steps (READ: function bodies):

| Version | Change |
|---|---|
| 0.2.0 / 0.2.1 | Unit tag; increment and measurement names rewritten inside every formula (`FixIncrementInFormulaToV0_2_0`, `FixMeasurementInFormulaToV0_2_0`, rename map e.g. `size` → `bust_arc_f`, line 1781) |
| 0.2.4 | Union tool children saved explicitly |
| 0.4.0 | `detail` restructured; `unionDetails` restructured |
| 0.4.4 | Label tags |
| 0.6.0 | Pattern label added; piece labels ported; unused tags removed |
| 0.6.2 | `<previewCalculations>` |
| 0.8.8 | In-pattern gradation removed; piece UUIDs added |
| 0.9.0 | Background image conversion |
| 0.9.1 | `<measurements>` text content → `path` attribute |
| 0.9.2 | Path attributes converted |
| 0.9.6 | Grainline conversion |
| 0.9.7 | Mirror line conversion |
| 1.1.0 | `inUse` attribute removed; height-tool line names converted |
| 1.2.0 | Explicit segment ids for cuts/intersections |
| 1.2.1 | Piece offset lines (no conversion needed) |

Root children (READ: `v1.2.1.xsd` element list; `VPattern::ParseRootElement`): `version`,
`unit`, `description`, `notes`, `patternName`, `patternNumber`, `company`, `customer`,
`birthDate`, `email`, `patternLabel`, `patternMaterials`, `finalMeasurements`/`finalMeasurment`,
`watermark`, `backgroudImages`/`backgroudImage`, `measurements`, `increments`,
`previewCalculations`, then one or more `draw`. Inside `draw`: `calculation` (`point`, `line`,
`spline`, `arc`, `elArc`, `tools`, `operation`, `path`), `modeling`, `details`, `groups`.
Root attribute `labelPrefix` selects the point-naming alphabet (READ: sample `fold_line.val`).

**Spelling quirks a reader must match exactly (READ):** `backgroudImages` / `backgroudImage`
(`VAbstractPattern::TagBackgroundImages = "backgroudImages"`, `vabstractpattern.cpp` line 111)
and the schema element `finalMeasurment` (READ: `v1.2.1.xsd` element list). Seamly2D's schema
uses `finalMeasurement` (READ: its `v0.7.5.xsd` element list).

Point names may be non-ASCII (READ: `fold_line.val` uses Cyrillic `А`, `А1`).

### 10.3 Seamly2D pattern `.sm2d`

Version 0.1.0 → 0.7.5, 54 XSD files (READ). Shares Valentina's history to 0.6.0, then
(READ: `seamly2d:src/libs/ifc/xml/vpatternconverter.cpp` lines 980-1470):

| Version | Change |
|---|---|
| 0.6.1 | `passmark*` → `notch*` attributes with value remapping (one/two/three lines → slit with count; T → T-notch; V → V-external); `typeLine`→`lineType`; `hair` → solid line |
| 0.6.4 | `pointOfIntersection` → `intersectXY` with line attributes |
| 0.6.5 | `pin` → `anchor`; `pins` restructured; data, pattern info and grainline reworked |
| 0.6.6 | `draw` → `draftBlock`, `details` → `pieces`, `detail` → `piece`, `unionDetails` → `union`, `det` → `unionPiece` |
| 0.6.9 | `increments`/`increment` → `variables`/`variable` |
| 0.7.0 … 0.7.5 | version bumps only (READ: bodies set version and save) |

`<measurements>` keeps the path as text content (READ: `seamly2d … VAbstractPattern::MPath` →
`UniqueTagText`), unlike Valentina ≥ 0.9.1.

### 10.4 Dialect detection for a Seamwright importer (INFERRED)

1. Extension `.sm2d` or presence of `draftBlock`/`pieces`/`variables` → Seamly2D dialect; `.val`
   with `draw`/`details`/`increments` → Valentina dialect.
2. Versions ≤ 0.6.0 are common to both and can share one migration path.
3. Never compare a Valentina 0.6.x/0.7.x version with a Seamly2D one; they mean different schemas.
4. Port the converters as data-driven DOM transforms; keep every XSD as a test oracle.

### 10.5 Other formats

| Format | Extension | Schema versions (READ) | Notes |
|---|---|---|---|
| Individual measurements | `.vit` / `.smis` | V: 0.2.0-0.6.2; S: 0.2.0-0.3.4 | §8.1 |
| Multisize measurements | `.vst` / `.smms` | V: 0.3.0-0.6.2; S: 0.3.0-0.4.5 | §8.2 |
| Known measurements | `.vkm` | V: 1.0.0 | Valentina only |
| Label template | — | 1.0.0 (both) | Placeholder lines |
| Layout | `.vlt` | V: 0.1.0-0.2.2 | Puzzle |
| Watermark | `.vwm` | V: 1.0.0, 1.1.0 | Puzzle and tiled output |
| Raw layout data | RLD | binary | `vrawlayout.cpp`; INFERRED `QDataStream`, Qt-specific; SKIP |

Test corpora to reuse as import fixtures (READ): `valentina:src/app/share/collection/` (108
files, 78 `.val`; plus `bugs/` 61 files, many named after issue numbers),
`valentina:src/test/ValentinaTest/tst_valentina/*.val`, `tst_tape/*.vit|*.vst`,
`seamly2d:src/app/share/samples/` (8 `.sm2d`, 4 `.smis`, 1 `.smms`). INFERRED: confirm each
sample's licence or provenance before committing copies into Seamwright (§16).

---

## 11. Undo/Redo, Scripting, Extensibility

* **Undo (READ):** `VUndoCommand : QObject, QUndoCommand`; commands store old and new
  `QDomElement`s and, on undo/redo, edit the DOM then request a lite or full re-parse
  (`SaveToolOptions`, `vundocommand.h` lines 74-104). Valentina has 22 command headers
  (add/delete piece and pattern block, move point/spline/spline-path/piece, rename object, piece,
  block and token, save tool/piece/path/place-label options, toggle piece state, undo group);
  Seamly2D 25 (adds group item add/move/remove, image add, piece colour, piece lock, layout
  toggle) (READ: `ls src/libs/vtools/undocommands`).
* **Scripting and plugins:** none in either project (finding 9, READ).
* **Extensibility via data (READ):** custom measurements (`@name`), increments, label templates,
  known-measurement files (Valentina), single-line SVG fonts, shortcut maps
  (`vabstractshortcutmanager.cpp`), themes.
* INFERRED for Seamwright: the closest thing to a mod surface is the tool set itself. Defining tools
  as data-described operations (inputs, parameters with formulas, outputs, pure evaluate
  function) instead of classes gives a natural extension point; the static `FindPoint` functions
  are exactly such evaluate functions.

---

## 12. 2D-to-3D Hooks

Honest answer: **none** (READ, finding 10). Specifically absent: avatar or body mesh, 3D
coordinates on pieces, seam pairs, stitch lines, sewing order, fabric properties, and any 3D
viewport. The OBJ exporter writes a z = 0 triangulation of laid-out pieces (READ:
`VObjEngine::drawPath` path → Delaunay; vertex lines end with `0.000000`, `vobjengine.cpp`
line 261).

What a draping system *could* derive from these files (INFERRED, unverified):

| Needed for draping | Derivable from Valentina data? |
|---|---|
| Piece outlines (sew line and cut line) | Yes: main path and SA (§6.2) |
| Seam correspondences | Partly: nodes that reference modeling copies of the same calculation curve or the same pair of points, Union edges, and notch positions with matching names; needs a user-confirmed seam-pairing step |
| Grain direction | Yes: grainline (§6.5) |
| Fold lines and symmetric halves | Yes: mirror line, `showFullPiece` |
| Internal lines (darts, pleats) | Yes: internal paths; dart closure needs new semantics |
| Body size parameters | Yes: dimensions and measurements; no body shape |
| Fabric, thickness, layer order | No |

---

## 13. Quality and Risk

### 13.1 Tests

| Item | Valentina | Seamly2D | Evidence |
|---|---|---|---|
| Test suites | CollectionTest, ParserTest, TranslationsTest, ValentinaTest | CollectionTest, ParserTest, Seamly2DTest, TranslationsTest | READ: `src/test/` |
| `tst_*.cpp` files | 54 | 30 | READ |
| Declared test slots (approx., excludes `_data`/init/cleanup) | 294 | 79 | READ: `grep -h "void [A-Za-z_]*();"` over `tst_*.h` |
| Seam-allowance JSON fixtures | 257 files in 122 directories | — | READ |
| Geometry unit tests | `tst_varc`, `tst_vellipticalarc`, `tst_vabstractcurve`, `tst_vcubicbezierpath`, `tst_vpointf`, `tst_vgobject`, `tst_findpoint`, `tst_vboundary`, `tst_vfoldline`, `tst_vpatterngraph`, `tst_formulacache` | `tst_varc`, `tst_vspline`, `tst_vsplinepath`, `tst_vellipticalarc`, `tst_findpoint`, `tst_vtoolmove`, `tst_vposter` | READ |
| Collection test | Opens every sample pattern headless | Same | READ: `CollectionTest` dirs; INFERRED behaviour |

INFERRED: drafting tools, dialogs and the parser glue (`vpattern.cpp`) have little direct unit
coverage; correctness is mainly guarded by the collection test and issue fixtures.

### 13.2 Known weak points (INFERRED unless cited)

* Full re-parse cost grows with pattern size; debounce timers and `LitePPParse` exist to hide it
  (READ: `VPattern::Parse` comment).
* Fused tool classes make headless use depend on application singletons (READ: §3.2).
* `vpattern.cpp` (5 139 lines) and `mainwindow.cpp` (8 810) are monoliths (READ: `wc -l`). For
  Seamwright these exceed the 5 000-line soft limit and must not be mirrored in structure.
* Seam allowance heuristics (§6.2), polyline-based curve intersections (§7.3).
* Diverging dialects with colliding versions (§10).

### 13.3 Licensing details (READ unless marked)

| Component | Location | Licence | Port? |
|---|---|---|---|
| Valentina, Seamly2D own code | everywhere | GPL-3.0-or-later | Allowed, keep headers |
| qmuparser (muParser derivative) | `valentina:src/libs/qmuparser` | MIT-style header text; directory `LICENSE_BSD.txt`; README "BSD" | Allowed; REIMPLEMENT preferred |
| VPropertyExplorer | `src/libs/vpropertyexplorer` | LGPL-2.1 (README; Digia header in `checkablemessagebox.cpp`) | SKIP (UI) |
| Qt text codecs | `valentina:src/libs/vmisc/codecs` (43 971 lines) | `LicenseRef-Qt-Commercial OR LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only` (SPDX) | SKIP |
| libdxfrw | `src/libs/vdxf/libdxfrw` | GPL-2.0-or-later | SKIP; write DXF in Rust |
| LibQxt CSV model | `valentina:src/libs/vmisc/qxtcsvmodel.cpp` | BSD-style (LibQxt) | SKIP |
| Fervor updater | `src/libs/fervor` | MIT-style permission text | SKIP |
| Delaunay | `src/libs/vobj/delaunay.cpp` | GPL-3.0-or-later (header, 2005 author) | SKIP |
| Robust predicates | `src/libs/vobj/predicates.cpp` | Public domain (Shewchuk) | Use a Rust crate instead |
| graaflib | `valentina:src/libs/graaflib` | No licence file in the directory; `types.h` reproduces the Boost Software License for a hash-combine helper; INFERRED to be a vendored copy of the MIT-licensed "Graaf" library, unattributed | SKIP |
| AGG-like Bezier flattener | `vabstractcubicbezier.cpp` `PointBezier_r` | Under the file's GPL header; INFERRED derivation from Anti-Grain Geometry without attribution | Do not port verbatim |
| xerces-c | `seamly2d:src/libs/xerces-c`; Conan in Valentina | Apache-2.0 | SKIP |
| immer | Conan dependency | Boost Software License (INFERRED; not vendored) | SKIP |
| SVG fonts | `valentina:src/app/share/svgfonts/{EMS,ISF,Relief}` each with `OFL.txt`; `Hershey` has no licence file | OFL-1.1; Hershey INFERRED public-domain-like with a usage notice | Fonts may be bundled as data under OFL; confirm Hershey provenance |
| Translations | `valentina:share/translations` (20 `valentina_*` files); `seamly2d:share/translations` (22 `seamly2d_*`, 22 `measurements_*`, 23 `qtbase_*`) | Project GPL; `qtbase_*` are Qt's own catalogues | Strings reusable for terminology; Qt catalogues SKIP |
| Sample patterns and measurement files | `share/collection`, `share/samples`, `share/tables` | Not stated per file (READ: `grep -il license` over them empty) | Ask before vendoring (§16) |

---

## 14. Portability Verdict per Module

PORT = translate nearly directly (keep headers, cite source file). REIMPLEMENT = take the
algorithm or data contract, new design. SKIP = not needed or replaced by a Rust crate.
All verdicts are INFERRED judgements built on the READ facts cited above.

| Module / area | Verdict | Reason |
|---|---|---|
| Point-tool math (`FindPoint` statics in `vtools/tools/drawTools/toolpoint/**`) | PORT | Pure functions over points and lines; small; define behaviour of imported files. Triangle and shoulder: port behaviour for compatibility tests, then replace with analytic versions |
| `vgeometry` primitives (arc, elliptical arc, spline, spline path, cubic Bezier/path, cuts, `Offset`/`Outline`) | PORT the math, REIMPLEMENT the types | Value-type geometry; strip app singleton; replace polyline lengths with analytic arc length; replace AGG-like flattener with a clean-room one |
| `qmuparser` | REIMPLEMENT | Grammar and function set are the contract (§4.3); a small Rust parser with bytecode or AST caching is simpler than porting 11k lines |
| `VTranslateVars` | REIMPLEMENT | Needed only if Seamwright shows localised formulas; data tables can be ported |
| `VContainer`, variables (`vpatterndb/variables`) | REIMPLEMENT | Keep the variable naming contract; remove static globals; per-document typed store |
| `VPatternGraph` + recompute (`vpattern.cpp` parse loop) | REIMPLEMENT | Seamwright needs an incremental DAG evaluator; Valentina's graph is diagnostic only |
| Tool classes (`vtools/tools`) | REIMPLEMENT | Fused model/view/controller; take parameters and semantics per tool from §5 |
| Tool dialogs, visualisations (`vtools/dialogs`, `vtools/visualization`) | SKIP | Qt widgets; Seamwright UI is its own |
| Undo commands | REIMPLEMENT | DOM-edit-then-reparse design does not fit a typed model; command list is a useful feature checklist |
| `VPiece`, `VPiecePath`, `VPieceNode` data | PORT (as data model) | Attribute set is the import contract (§6.1) |
| Seam allowance (`VAbstractPiece::Equidistant` and helpers) | REIMPLEMENT, PORT corner rules | Keep six `PieceNodeAngle` corner constructions and dart/prong handling; replace loop cutting with robust offset + boolean union; reuse 257 fixtures |
| Notches (`VPassmark`) | PORT | Self-contained geometry builders over lines |
| Grainline, labels, label templates, placeholders | REIMPLEMENT | Data contract portable; rendering is Qt text layout |
| Fold/mirror lines (`VFoldLine`) | PORT | Geometry only |
| Measurements formats (`vformat`), dimension maths | PORT | `CalcValue` formula and schema semantics are small and exact |
| Known-measurements database | REIMPLEMENT | Directory-scanned data files; natural mod surface |
| Seamly2D measurement catalogue and diagrams | SKIP code, consider data | Catalogue strings and SVG diagrams may be useful data if licence confirmed |
| XML converters (`ifc/xml/*converter*`) and XSDs | PORT | Needed to import old files; mechanical DOM transforms; XSDs as test oracles |
| `VDomDocument`/`VAbstractPattern` | REIMPLEMENT | Replace with a Rust XML reader/writer over a typed model |
| Automatic nesting (`VBank`, `VPosition`, `VLayoutGenerator`) | REIMPLEMENT | Simple heuristic; a modern nester is a better target |
| Poster tiling (`VPoster`) | PORT | Small, deterministic geometry |
| Exporters SVG/PDF/PNG/PS (`vlayoutexporter`) | REIMPLEMENT | Qt paint devices and external `pdftops` |
| DXF flat/AAMA/ASTM (`vdxf` engine, not libdxfrw) | REIMPLEMENT, PORT layer mapping | Keep AAMA/ASTM layer and entity conventions from `vdxfengine.cpp`; write with a Rust DXF writer |
| HPGL (`vhpgl`) | PORT | 1.7k lines, simple text format |
| OBJ (`vobj`) | SKIP | Flat triangulation; Seamwright's 3D side will emit real meshes |
| Puzzle manual layout | REIMPLEMENT (later) | Feature reference for sheets, tiles, watermarks |
| `vwidgets`, `vpropertyexplorer`, `fervor`, `vganalytics`, `vmisc` codecs/themes/crash handler | SKIP | UI, updater, telemetry or replaced by Rust ecosystem |
| Test fixtures (`src/test/**/share`, sample collections) | PORT as data | Golden tests for SA, curves and import; confirm licence of sample patterns |

---

## 15. Suggested Porting Order (INFERRED)

This is input for planners, not a plan.

1. Geometry kernel: points, lines, arcs, elliptical arcs, cubic Beziers and paths with analytic
   lengths, cuts, intersections, offsets; reproduce `QLineF` angle semantics; port `FindPoint`
   functions with unit tests derived from `tst_findpoint`, `tst_varc`, `tst_vellipticalarc`,
   `tst_vcubicbezierpath`.
2. Formula language and variable store with Valentina's naming contract.
3. Document model plus incremental evaluator; tool definitions for the 21 point tools, cuts,
   lines and curves (§5.1-5.3); operations and groups (§5.4).
4. Valentina `.val` importer for versions ≤ 0.6.0 shared with Seamly2D, then the Valentina
   branch to 1.2.1, then the Seamly2D branch to 0.7.5; collection files as fixtures.
5. Measurements (`.vit`, `.vst`, `.smis`, `.smms`, `.vkm`) and dimension switching.
6. Pieces: node model, seam allowance (fixtures), notches, grainline, labels, internal paths,
   pins, place labels, fold lines, union, duplicate.
7. Output: SVG/PDF, tiled PDF, DXF flat/AAMA/ASTM, HPGL; then nesting; then manual layout.
8. Seamwright-only: seam pairing and 3D handoff (§12).

---

## 16. Open Questions for the User

1. **Dialect support:** should Seamwright import both Valentina `.val` (to 1.2.1) and Seamly2D
   `.sm2d` (to 0.7.5), and should it ever *write* either format, or only its own format?
2. **Compatibility fidelity:** must imported patterns reproduce the source application's numbers
   exactly (which means replicating approximation-scale-dependent curve lengths, the triangle
   tool's 1-pixel search and the shoulder tool's rounding), or may Seamwright use analytic geometry
   and accept small differences on import?
3. **Unattributed third-party-derived code:** the Bezier flattener appears AGG-derived and
   `graaflib` appears to be a vendored copy of the Graaf library, both without attribution
   (INFERRED). Confirm that Seamwright should avoid porting these verbatim and use clean-room or
   crate-based replacements.
4. **Sample data:** may sample patterns, measurement tables, Seamly2D's measurement catalogue and
   diagrams be copied into Seamwright's repository as fixtures or data, given they carry no per-file
   licence statement?
5. **Single-line fonts:** are the OFL fonts (EMS, ISF, Relief) acceptable to bundle, and should
   the Hershey set be included pending provenance confirmation?
