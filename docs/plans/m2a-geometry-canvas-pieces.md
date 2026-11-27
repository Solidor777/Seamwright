# 2D Pattern Core, Part A: Geometry, Canvas and Pieces Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the first half of Milestone 2: the exact-maths geometry crate, the pattern document model, piece creation commands and tools (polygon, rectangle, ellipse and circle with replication, spiral, freehand), the wgpu 2D canvas renderer, and the canvas panel with navigation and basic selection, ending in a program where a pattern maker draws, selects, saves and reloads pieces.

**Architecture:**
- **Two plan files.** This plan is Part A. `docs/plans/m2b-pattern-editing.md` (Part B) runs after it and adds internal shapes and holes, the remaining selection features, transforms, point and curve editing, snapping, guides, grid snap and rulers, measurement, the clipboard, delete, the pattern-domain skill, the bodice exit test and the tracking documents. The split keeps each file under 250,000 characters and leaves a runnable program after Part A.
- **Geometry is exact where the user reads a number.** `seamwright-geom` holds lines, circle arcs, rational quadratic curves (conics), cubic Bezier curves and centripetal Catmull-Rom splines. Lengths and point-at-length use adaptive Gauss-Legendre quadrature on the true curve, never a polyline. Flattening exists only for drawing, picking and triangulation. A circle or ellipse is stored as exact conics, because a cubic circle is off by about 0.03 % of the radius and conics stay exact under every affine transform (rejected: cubic-only geometry).
- **Curve set.** The `Curve` enum holds `Line`, `Conic` and `Cubic`. `CircleArc` is a construction type with exact length that converts to conics. An `Arc` curve variant was rejected because a non-uniform scale turns an arc into a non-arc, so `transformed` could not return the same variant.
- **One document object per point, segment, contour and piece.** Kinds `pattern.point`, `pattern.segment`, `pattern.contour`, `pattern.piece` and `pattern.guide` (section `pattern`, version 1). Every point, segment and piece therefore has a stable `ObjectId` that the selection, later sewing relations (edge spans by id), notches and seam allowances (on segments), grading (per point) and the parametric construction graph (points as graph nodes) can refer to. One piece object holding a point list was rejected because its points would have no ids and `Selection` could not hold them.
- **Segments carry their shape.** A segment has a start and end point, a shape (`line`, `bezier`, `conic`, `spline`), two handle offsets in millimetres relative to its own end points, a conic weight, and an ordered list of interior curve points (`via`) for splines. Handles are offsets, so moving a point moves its handles with it and a translation needs no handle update (rejected: absolute handle positions).
- **Contours own segments, pieces own contours.** A contour is an ordered chain of segments with a role (`outline`, `internal`, `hole`) and a closed flag. A piece has one outline and a list of internal contours. Each point, segment and contour belongs to exactly one owner; points are never shared between contours, so a later grading rule or notch on a point never affects two pieces by accident (rejected: shared corner points between internal lines and outlines).
- **Typed evaluation in the document crate.** `seamwright_doc::pattern` holds the kind schemas, typed views of the objects, and `PatternGeometry::build`, which turns a document into exact paths. It lives in `seamwright-doc` because the renderer may depend only on geometry and document (rejected: a new pattern crate, which needs the owner's consent).
- **Lenient build, strict commands.** `PatternGeometry::build` never fails: a piece whose outline is broken (missing reference, broken chain, open outline, degenerate segment) is skipped and reported as an issue with severity `Error`; a broken internal contour is skipped and reported; an internal contour or hole outside the outline is kept and reported with severity `Warning`. Every pattern command builds the geometry of the pieces it touched before returning and fails, rolling the edit back, when any of them has an `Error` issue. So a hand-edited file still opens and draws its good pieces, and no command ever produces a broken piece.
- **Pattern commands in the engine.** `PatternMod` (namespace `pattern`) in `seamwright_cmd::builtin::pattern` registers the kinds, the creation commands and the drawing tools, and joins `builtin_mods()`. A reusable library of transaction helpers (`seamwright_cmd::builtin::pattern::ops`) builds pieces from plain descriptions (`PieceDesc`, `ContourDesc`), so later milestones and third-party mods build geometry through the same calls.
- **Errors as messages.** `PatternError` is a typed enum in `seamwright_doc::pattern`. Commands convert it to the existing `CommandError::Failed(Message)` with a stable key `pattern.error_<name>` and English text registered as a `MessageDef`, so no new engine error variant is needed (rejected: a `CommandError::Pattern` variant).
- **Lists as values.** Polygon vertices and freehand samples are command parameters, so a command runs without its tool. The engine gains `Value::List` and `ParamType::List` (Engine addition, Task 6), with a typed text field in the parameter prompt so the commands stay keyboard-reachable (rejected: one object per vertex passed by id, which needs the objects to exist first).
- **Tools speak in pointer gestures.** The engine gains `ToolInput::Pointer(PointerInput)` (press, release, the sampled path for streaming tools, whether it was a drag, the modifiers, and the canvas pick tolerance in millimetres) and `ToolInput::Back` (Engine addition, Task 7). A tool therefore sees a drag, a click with Shift, or a freehand stroke as one input, and the canvas stays free of tool logic (rejected: one `ToolInput::Point` per click, which cannot express a drag or a modifier).
- **Canvas split between render and interface crates.** `seamwright-render::canvas` holds everything that needs no window: the `Viewport`, scene building from `PatternGeometry`, grid lines, picking, the overlay, and byte packing; `seamwright-render::canvas::gpu` holds the wgpu renderer. `seamwright-ui::canvas` holds the egui panel, input handling and settings. Picking and scene building are tested headless; only the wgpu renderer tests need a GPU.
- **Renderer.** Three batches per layer: fill triangles (ear clipping with hole bridges), line instances drawn as screen-space capsule quads, and point instances. Two layers: the document layer is rebuilt only when the document revision, the zoom band, the display options or the origin cell change; the overlay layer (selection, hover, rubber band, tool preview) is rebuilt every frame. Positions are `f32` relative to an origin snapped to a 1,000 mm grid, so a piece far from the origin still draws to sub-pixel accuracy. Bytes are written with `to_ne_bytes` (rejected: `bytemuck`, which needs consent). Fills use ear clipping (rejected: stencil-then-cover, because the eframe render pass has no stencil attachment by default).
- **Text and rulers are egui shapes.** Piece names, segment lengths and ruler labels are drawn with the egui painter over the paint callback, which keeps glyph rendering in one place.
- **No GPU still draws.** When eframe runs without wgpu render state, or after a device error or device loss, the canvas draws the same scene with egui meshes and shapes. Interface tests run on this path, so they need no GPU.
- **Canvas commands post to a bus.** View actions (zoom, fit, modes, display toggles) are engine commands in namespace `canvas`, registered by a built-in `CanvasMod` in the interface crate (like `ShellMod`). Their run functions post a `CanvasRequest` onto a shared `CanvasShared` that the canvas view drains each frame, so every view action is in the palette, the menus and the keymap.
- **Selection belongs to the engine session.** The canvas writes it through `PanelContext::set_selection`, and commands write it through the new `CommandContext::set_selection` (Engine addition, Task 7), so a creation command selects what it created.
- **Coordinates.** Pattern space is x to the right and y up, in millimetres. The canvas maps y up to screen y down. Contour winding is not normalised: area and containment use the signed value, and offsets take a sign relative to the direction of travel.
- **Replication.** Copy `k` (from 0) of a replicated shape is translated by `k × (e + interval)` along the unit direction at `angle` from the x axis, where `e` is the shape's exact extent along that direction. So `interval` is the gap between neighbouring copies.
- **Smooth vertices.** A point's `smooth` flag records that the curves meeting there share a tangent direction. Creation sets it wherever two curves join with tangents within 1e-6 rad; handle edits keep the opposite handle collinear at a smooth point.
- **Settings file for the canvas.** Grid, display and nudge settings persist in `<config>/canvas.json` through the shell's `SettingsFile` rules (tag `seamwright-canvas`), read tolerantly so later fields default when absent.
- **Exit harness grows with the registry.** The m1c exit tests require one case per listed command and assigned spare shortcuts from 26 fixed chords. Task 10 (Shell addition) turns `Case` into a builder, splits the case list into per-namespace tables that each command-adding task extends, and draws spare chords from a pool sized to the registry.

**Tech Stack:** Rust 2024 edition; `glam` 0.34 (`DVec2`, `DAffine2`); `wgpu` 30 (render crate only); egui 0.37, eframe 0.37 (wgpu backend), egui_tiles 0.18, egui_kittest 0.37 (tests); `serde_json` 1, `thiserror` 2, `tracing` 0.1, `zip` 9. Font Awesome Free (already bundled).

**Spec:** `docs/PLAN.md` Milestone 2 (lines 39-52) items 1 (geometry), 2 (canvas), 3 (piece creation), the replication part of item 4, the click and box parts of item 5, the codebase skills of item 11 for geometry and rendering; `docs/design/ARCHITECTURE.md` sections 4, 5, 6, 10, 13 and 15; `docs/research/commercial-capabilities/manual-inventory.md` areas drafting, pattern-edit and display (entries placed in the tasks below); `docs/research/open-source/drafting-valentina-seamly2d.md` (ideas only). Project rules: `.claude/CLAUDE.md`.

**Execution method:** parallel

**Runs after:** `docs/plans/m1a-gates-and-licence.md`, `docs/plans/m1b-workspace-document-registries.md` and `docs/plans/m1c-application-shell.md`. This plan uses the `seamwright_doc`, `seamwright_cmd` and `seamwright_ui` interfaces exactly as their Public interface summaries state.

**Work log:** Part B's last task writes the dated Milestone 2 section of `docs/HISTORY.md`. No task here writes to it.

## Public interface summary

All lengths are millimetres (`f64`), all angles radians (`f64`, counter-clockwise from the +x axis), pattern space is y up. Every type listed derives `Debug`; value types also derive `Clone` and `PartialEq`.

### `seamwright-geom` (crate `seamwright_geom`; every item re-exported at the crate root)

Foundations (Task 1):
- `GeomError` (`Clone`, `PartialEq`, `thiserror`): `NonFinite`, `Degenerate { what: &'static str }` (`zero_length`, `coincident_points`, `collinear_points`, `zero_size`, `too_few_points`), `InvalidParameter { what: &'static str }` (`weight`, `tolerance`, `ratio`, `distance`, `pitch`, `turns`, `width`), `OutOfRange { what: &'static str }` (`length`, `parameter`), `Discontinuous { index: usize }`, `NoConvergence`, `Triangulation { reason: &'static str }` (`self_intersecting`, `too_few_points`, `hole_outside`).
- `LENGTH_TOLERANCE: f64 = 1e-6` (mm), `ANGLE_TOLERANCE: f64 = 1e-6` (rad).
- `Aabb { pub min: DVec2, pub max: DVec2 }` (`Copy`): `from_points(impl IntoIterator<Item = DVec2>) -> Option<Aabb>`, `union(self, Aabb) -> Aabb`, `include(self, DVec2) -> Aabb`, `size(self) -> DVec2`, `centre(self) -> DVec2`, `contains(self, DVec2) -> bool` (closed box), `contains_box(self, Aabb) -> bool`, `intersects(self, Aabb) -> bool`, `expanded(self, f64) -> Aabb`, `transformed(self, &DAffine2) -> Aabb` (box of the four transformed corners).
- `trait ParamCurve`: `eval(&self, t: f64) -> DVec2`, `deriv(&self, t: f64) -> DVec2`, `tangent(&self, t: f64) -> Option<DVec2>` (unit), `start(&self) -> DVec2`, `end(&self) -> DVec2`, `split(&self, t: f64) -> (Self, Self) where Self: Sized`, `reversed(&self) -> Self where Self: Sized`, `bounds(&self) -> Aabb` (exact). `t` is clamped to `[0, 1]`.
- `LineSeg { pub p0: DVec2, pub p1: DVec2 }` (`Copy`): `new(p0, p1) -> Result<LineSeg, GeomError>`, `length(&self) -> f64`; implements `ParamCurve`.
- `CircleArc { pub centre: DVec2, pub radius: f64, pub start_angle: f64, pub sweep: f64 }` (`Copy`; positive sweep is counter-clockwise): `new(centre, radius, start_angle, sweep) -> Result<CircleArc, GeomError>`, `from_three_points(a, b, c) -> Result<CircleArc, GeomError>`, `length(&self) -> f64` (`radius × |sweep|`); implements `ParamCurve`. `to_conics` arrives in Task 2.
- `rotation_about(pivot: DVec2, angle: f64) -> DAffine2`, `scale_about(pivot: DVec2, sx: f64, sy: f64) -> DAffine2`, `reflection_across(origin: DVec2, direction: DVec2) -> Result<DAffine2, GeomError>`.

Curves (Task 2):
- `Conic { pub p0: DVec2, pub p1: DVec2, pub p2: DVec2, pub w: f64 }` (`Copy`; rational quadratic Bezier): `new(p0, p1, p2, w) -> Result<Conic, GeomError>`; implements `ParamCurve`.
- `CubicBez { pub p0: DVec2, pub p1: DVec2, pub p2: DVec2, pub p3: DVec2 }` (`Copy`): `new(p0, p1, p2, p3) -> Result<CubicBez, GeomError>`; implements `ParamCurve`.
- `CircleArc::to_conics(&self) -> Vec<Conic>` (one conic per quarter turn or less).
- `ellipse(centre: DVec2, rx: f64, ry: f64, rotation: f64) -> Result<[Conic; 4], GeomError>`: starts at `centre + R(rotation)·(rx, 0)`, counter-clockwise, weight `√2/2`.
- `Curve` (`Copy`): `Line(LineSeg)`, `Conic(Conic)`, `Cubic(CubicBez)`; implements `ParamCurve`.
  - `length(&self) -> f64`, `length_between(&self, t0: f64, t1: f64) -> f64`, `t_at_length(&self, s: f64) -> Result<f64, GeomError>`, `closest(&self, p: DVec2) -> Nearest`, `transformed(&self, &DAffine2) -> Curve`.
- `Nearest { pub t: f64, pub point: DVec2, pub distance: f64 }` (`Copy`).

Paths, flattening, intersection (Task 3):
- `Curve::flatten_into(&self, tolerance: f64, out: &mut Vec<DVec2>)` (appends points after the start, ending at the end point), `Curve::intersect(&self, other: &Curve) -> Vec<(f64, f64)>` (parameter pairs).
- `Path`: `new(curves: Vec<Curve>, closed: bool) -> Result<Path, GeomError>`; `curves(&self) -> &[Curve]`, `is_closed(&self) -> bool`, `length(&self) -> f64`, `length_at(&self, index: usize, t: f64) -> f64`, `point_at_length(&self, s: f64) -> Result<PathPoint, GeomError>`, `closest(&self, p: DVec2) -> PathNearest`, `bounds(&self) -> Aabb`, `signed_area(&self) -> Option<f64>` (closed only; counter-clockwise positive), `contains(&self, p: DVec2) -> bool` (closed only, non-zero winding), `flatten(&self, tolerance: f64) -> Vec<DVec2>` (closed paths do not repeat the first point), `transformed(&self, &DAffine2) -> Path`, `reversed(&self) -> Path`, `intersections(&self, other: &Path) -> Vec<Crossing>`, `self_intersections(&self) -> Vec<Crossing>`.
- `PathPoint { pub index: usize, pub t: f64, pub point: DVec2, pub tangent: DVec2 }`, `PathNearest { pub index: usize, pub t: f64, pub point: DVec2, pub distance: f64 }`, `Crossing { pub a: (usize, f64), pub b: (usize, f64), pub point: DVec2 }` (all `Copy`).

Splines, spirals, offsets (Task 4):
- `catmull_rom(points: &[DVec2], start_handle: Option<DVec2>, end_handle: Option<DVec2>) -> Result<Vec<CubicBez>, GeomError>`.
- `archimedean_length(inner_radius: f64, pitch: f64, turns: f64) -> f64`, `archimedean_turns_for_length(inner_radius: f64, pitch: f64, length: f64) -> Result<f64, GeomError>`, `archimedean_spiral(centre: DVec2, inner_radius: f64, pitch: f64, turns: f64, clockwise: bool) -> Result<Vec<CubicBez>, GeomError>`.
- `Join` (`Copy`): `Miter { limit: f64 }`, `Round`, `Bevel`.
- `offset_curve(curve: &Curve, distance: f64, tolerance: f64) -> Result<Vec<Curve>, GeomError>` (positive distance is to the left of travel), `offset_path(path: &Path, distance: f64, join: Join, tolerance: f64) -> Result<Path, GeomError>`.

Fitting, reduction, triangulation (Task 5):
- `fit_cubics(points: &[DVec2], tolerance: f64, closed: bool) -> Result<Vec<CubicBez>, GeomError>`, `simplify_polyline(points: &[DVec2], tolerance: f64, closed: bool) -> Vec<DVec2>`.
- `ReduceTarget` (`Copy`): `Ratio(f64)`, `Tolerance(f64)`. `reduce_spline_vias(points: &[DVec2], start_handle: Option<DVec2>, end_handle: Option<DVec2>, target: ReduceTarget) -> Result<Vec<usize>, GeomError>`, `reduce_cubic_chain(cubics: &[CubicBez], pinned: &[bool], target: ReduceTarget) -> Result<ReducedChain, GeomError>`, `ReducedChain { pub kept_joints: Vec<usize>, pub cubics: Vec<CubicBez> }`.
- `triangulate(rings: &[Vec<DVec2>]) -> Result<Triangulation, GeomError>`, `Triangulation { pub vertices: Vec<DVec2>, pub triangles: Vec<[u32; 3]> }`.

### Engine additions (`seamwright_doc`, `seamwright_cmd`, `seamwright_ui`)

- Task 6: `Value::List(Vec<Value>)` (`type_name` `"list"`); `ParamType::List { item: Box<ParamType>, min_len: usize, max_len: usize }` (items may be `Bool`, `Int`, `Number`, `Choice` or `Point`); `SchemaError::ListLength { name: ParamName, min: usize, max: usize, found: usize }`; `InvalidDefinition` reason `invalid_list_item`; native JSON `{"list": [...]}`; `Document::revision(&self) -> u64`; the parameter field editor edits lists as text.
- Task 7: `Editor::cancel_gesture(&mut self, gesture: GestureId) -> Result<bool, EditError>`; `Session::cancel_gesture(&mut self, gesture: GestureId) -> bool`; `CommandContext::set_selection(&mut self, selection: Selection)`; `PickKind::Pointer { stream: bool, anchor: Option<DVec2> }`, `PickKind::Back`; `ToolInput::Pointer(PointerInput)`, `ToolInput::Back`; `PointerInput { pub press: DVec2, pub release: DVec2, pub samples: Vec<DVec2>, pub dragged: bool, pub modifiers: Modifiers, pub tolerance: f64 }`.
- Task 19: `ToolDef::values: ParamSchema`, the typed values a tool's prompt can ask for that are not parameters of its command; every `ToolDef` sets it.

### Pattern model (`seamwright_doc::pattern`, not re-exported at the crate root)

- Constants: `NAMESPACE = "pattern"`, `SECTION_VERSION: u32 = 1`, `KIND_POINT = "pattern.point"`, `KIND_SEGMENT = "pattern.segment"`, `KIND_CONTOUR = "pattern.contour"`, `KIND_PIECE = "pattern.piece"`, `KIND_GUIDE = "pattern.guide"`.
- `PatternKinds { pub point: KindId, pub segment: KindId, pub contour: KindId, pub piece: KindId, pub guide: KindId }`: `new() -> PatternKinds` (`Default`).
- `kind_schemas() -> Vec<KindSchema>` (the table in Task 8).
- `SegmentShape` (`Copy`, `Eq`): `Line`, `Bezier`, `Conic`, `Spline`; `ContourRole` (`Copy`, `Eq`): `Outline`, `Internal`, `Hole`. Each has `as_str(self) -> &'static str` and `parse(&str) -> Option<Self>`.
- Typed views, each with `read(&Object) -> Result<Self, PatternError>`: `PointView { pub id, pub at: DVec2, pub smooth: bool, pub locked: bool }`, `SegmentView { pub id, pub start: ObjectId, pub end: ObjectId, pub shape: SegmentShape, pub handle_start: DVec2, pub handle_end: DVec2, pub weight: f64, pub via: Vec<ObjectId>, pub locked: bool }`, `ContourView { pub id, pub segments: Vec<ObjectId>, pub closed: bool, pub role: ContourRole, pub locked: bool }`, `PieceView { pub id, pub name: String, pub outline: ObjectId, pub internals: Vec<ObjectId>, pub locked: bool }`, `GuideView { pub id, pub origin: DVec2, pub angle: f64, pub locked: bool }`.
- `segment_curves(segment: &SegmentView, start: DVec2, end: DVec2, vias: &[DVec2]) -> Result<Vec<Curve>, GeomError>`.
- `PatternError` (`Clone`, `PartialEq`, `thiserror`) with `message(&self) -> Message` and `key(&self) -> &'static str`; variants in Task 8.
- `Severity`: `Error`, `Warning`. `PatternIssue { pub object: ObjectId, pub error: PatternError, pub severity: Severity }`.
- `PatternGeometry` (Task 9): `build(doc: &Document) -> PatternGeometry`, `pieces(&self) -> &[PieceGeom]`, `piece(&self, ObjectId) -> Option<&PieceGeom>`, `contour(&self, ObjectId) -> Option<&ContourGeom>`, `edge(&self, segment: ObjectId) -> Option<&EdgeGeom>`, `point(&self, ObjectId) -> Option<DVec2>`, `owner(&self, ObjectId) -> Option<Owner>`, `guides(&self) -> &[GuideView]`, `issues(&self) -> &[PatternIssue]`, `issues_for(&self, piece: ObjectId) -> impl Iterator<Item = &PatternIssue>`, `bounds(&self) -> Option<Aabb>`.
- `PatternGeometry::is_locked(&self, id: ObjectId) -> bool`: true when the object, or a piece or contour that owns it, has `locked` set; false for an id the geometry does not hold. Added to the build data so picking can honour the lock of a single point or segment.
- `PieceGeom { pub id, pub name: String, pub locked: bool, pub outline: ContourGeom, pub internals: Vec<ContourGeom>, pub bounds: Aabb }`; `ContourGeom { pub id, pub role: ContourRole, pub closed: bool, pub locked: bool, pub edges: Vec<EdgeGeom>, pub path: Path }` with `vertices(&self) -> Vec<ObjectId>`; `EdgeGeom { pub segment: ObjectId, pub start: ObjectId, pub end: ObjectId, pub via: Vec<ObjectId>, pub shape: SegmentShape, pub curves: std::ops::Range<usize>, pub length: f64 }`; `Owner { pub piece: ObjectId, pub contour: Option<ObjectId>, pub segment: Option<ObjectId> }` (`Copy`).

### Pattern commands (`seamwright_cmd::builtin::pattern`)

- `PatternMod` (`Default`): a `Mod`, namespace `pattern`, in `builtin_mods()`.
- Command ids (`CMD_*` constants, Tasks 11-12): `pattern.create_rectangle`, `pattern.create_ellipse`, `pattern.create_circle`, `pattern.create_polygon`, `pattern.create_spiral`, `pattern.create_freehand`. Tool ids (`TOOL_*`, Task 19): `pattern.polygon`, `pattern.rectangle`, `pattern.ellipse`, `pattern.freehand`. `CMD_UNLOCK` = `pattern.unlock` (Task 18), an internal command.
- Module `ops`: `NodeDesc { pub at: DVec2, pub smooth: bool, pub edge: EdgeDesc }`; `EdgeDesc`: `Line`, `Bezier { handle_start: DVec2, handle_end: DVec2 }`, `Conic { control: DVec2, weight: f64 }` (control offset from the start), `Spline { via: Vec<DVec2>, start_handle: DVec2, end_handle: DVec2 }` (zero handle is automatic); `ContourDesc { pub role: ContourRole, pub closed: bool, pub nodes: Vec<NodeDesc> }` with `from_curves(role, closed, &[Curve]) -> Result<ContourDesc, GeomError>`, `to_path(&self) -> Result<Path, GeomError>`, `transformed(&self, &DAffine2) -> ContourDesc`; `PieceDesc { pub name: String, pub outline: ContourDesc, pub internals: Vec<ContourDesc> }`.
  - `insert_contour(tx: &mut Transaction<'_>, desc: &ContourDesc) -> Result<ObjectId, CommandError>`, `insert_piece(tx: &mut Transaction<'_>, desc: &PieceDesc) -> Result<ObjectId, CommandError>`, `read_contour(doc: &Document, contour: ObjectId) -> Result<ContourDesc, PatternError>`, `read_piece(doc: &Document, piece: ObjectId) -> Result<PieceDesc, PatternError>`, `check_pieces(doc: &Document, pieces: &BTreeSet<ObjectId>) -> Result<PatternGeometry, CommandError>`, `replica_offsets(extent: f64, count: usize, interval: f64, angle: f64) -> Vec<DVec2>`, `extent_along(path: &Path, angle: f64) -> f64`.
  - `impl From<PatternError> for CommandError` gives `CommandError::Failed(error.message())`.

### Canvas (`seamwright_render::canvas`, Tasks 13-15)

- `Viewport { pub centre: DVec2, pub zoom: f64, pub size: DVec2 }` (`Copy`; zoom in pixels per mm, size in points): `MIN_ZOOM = 0.01`, `MAX_ZOOM = 1000.0`; `new(size: DVec2) -> Viewport`, `to_screen(&self, DVec2) -> DVec2`, `to_world(&self, DVec2) -> DVec2`, `zoom_about(&mut self, screen: DVec2, factor: f64)`, `pan_pixels(&mut self, delta: DVec2)`, `fit(&mut self, bounds: Option<Aabb>, margin: f64)`, `visible(&self) -> Aabb`, `mm_per_pixel(&self) -> f64`, `zoom_band(&self) -> i32`.
- `Rgba(pub [u8; 4])` (premultiplied, `Copy`); `CanvasPalette` (`light()`, `dark()`); `PieceStyle`: `Opaque`, `Transparent`, `Monochrome`, `RandomColour`; `DisplayOptions { pub style: PieceStyle, pub show_vertices: bool, pub show_names: bool, pub show_lengths: bool }`.
- `FillVertex { pub pos: [f32; 2], pub colour: Rgba }`, `LineInstance { pub a: [f32; 2], pub b: [f32; 2], pub width: f32, pub colour: Rgba }`, `PointInstance { pub at: [f32; 2], pub radius: f32, pub colour: Rgba, pub shape: PointShape }`, `PointShape`: `Disc`, `Square`, `Ring`.
- `CanvasScene { pub origin: DVec2, pub fills: Vec<FillVertex>, pub lines: Vec<LineInstance>, pub points: Vec<PointInstance>, pub labels: Vec<SceneLabel> }`; `SceneLabel { pub at: DVec2, pub kind: LabelKind }`; `LabelKind`: `PieceName { piece: ObjectId, name: String }`, `SegmentLength { segment: ObjectId, length: f64 }`.
- `SceneKey { pub revision: u64, pub zoom_band: i32, pub origin_cell: (i64, i64), pub options: DisplayOptions }`, `build_scene(geom: &PatternGeometry, view: &Viewport, options: &DisplayOptions, palette: &CanvasPalette) -> CanvasScene`, `scene_key(revision: u64, view: &Viewport, options: &DisplayOptions) -> SceneKey`, `grid_lines(view: &Viewport, spacing: f64, auto_adjust: bool, origin: DVec2, palette: &CanvasPalette) -> Vec<LineInstance>`.
- Picking (Task 14): `PickTarget` (`Copy`): `Piece(ObjectId)`, `Contour(ObjectId)`, `Point(ObjectId)`, `Segment { segment: ObjectId, t: f64, at: DVec2 }`, `Handle { segment: ObjectId, end: HandleEnd }`, `Guide(ObjectId)`; `HandleEnd`: `Start`, `End`; `PickFilter { pub pieces: bool, pub contours: bool, pub points: bool, pub segments: bool, pub handles: bool, pub guides: bool }`; `pick_all(geom: &PatternGeometry, at: DVec2, tolerance: f64, filter: &PickFilter, handles_of: &[ObjectId]) -> Vec<PickTarget>`, `pick(...) -> Option<PickTarget>` (same parameters), `box_select(geom, rect: Aabb, filter) -> Vec<ObjectId>`, `lasso_select(geom, polygon: &[DVec2], filter) -> Vec<ObjectId>`, `target_id(PickTarget) -> ObjectId`.
- Overlay (Task 14): `RubberBand`: `Box { from: DVec2, to: DVec2 }`, `Lasso(Vec<DVec2>)`; `OverlayInput { pub selection: Vec<ObjectId>, pub hover: Option<PickTarget>, pub show_handles: bool, pub rubber_band: Option<RubberBand>, pub preview_lines: Vec<(Vec<DVec2>, bool)>, pub preview_points: Vec<DVec2>, pub markers: Vec<Marker> }` (`Default`), `Marker { pub at: DVec2, pub shape: PointShape }`, `build_overlay(geom, view, input: &OverlayInput, palette) -> CanvasScene`.
- GPU (`seamwright_render::canvas::gpu`, Task 15): `Layer`: `Document`, `Overlay`; `ViewUniform` with `new(view: &Viewport, origin: DVec2, pixels_per_point: f32) -> ViewUniform` and `to_bytes(&self) -> [u8; 32]`; `CanvasRenderer`: `new(device: &wgpu::Device, format: wgpu::TextureFormat) -> CanvasRenderer`, `upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layer: Layer, scene: &CanvasScene)`, `set_view(&mut self, queue: &wgpu::Queue, layer: Layer, view: &ViewUniform)`, `paint(&self, pass: &mut wgpu::RenderPass<'_>)`; `fill_bytes(&[FillVertex]) -> Vec<u8>`, `line_bytes(&[LineInstance]) -> Vec<u8>`, `point_bytes(&[PointInstance]) -> Vec<u8>`.

### Interface (`seamwright_ui`)

- Shell additions (Task 16): `PanelContext::gpu_available(&self) -> bool` (the canvas view uses `egui_wgpu` paint callbacks when it is true) and `PanelContext::start_tool(&mut self, tool: ToolId)` (applied after the frame, like `run_command`).
- The canvas panel `canvas.pattern` (`DockSide::Center`, label "Pattern") and the `canvas.*` view commands are built in and crate-private (Task 17). New `Icon` constants are named after their Font Awesome icon (Task 19).

## Global Constraints

Every task brief carries this section and the Public interface summary blocks for the crates it touches. An implementer starts without the project instruction file.

- **Dependencies.** Use only these crates, each declared once under `[workspace.dependencies]` in the root `Cargo.toml` and added at the task that first needs it: `glam` 0.34 (64-bit types), `wgpu` 30, `egui`/`eframe`/`egui_kittest` 0.37, `egui_tiles` 0.18, `serde` 1, `serde_json` 1, `thiserror` 2, `tracing` 0.1, `zip` 9. Any other crate needs the project owner's consent: stop and report.
- **Dependency direction.** `seamwright-geom`: no workspace crate. `seamwright-doc`: geom. `seamwright-cmd`: geom, doc. `seamwright-render`: geom, doc. `seamwright-ui`: all of these. `seamwright`: ui. Only `seamwright-ui` and `seamwright` depend on egui, eframe, egui_tiles, egui_kittest or a windowing crate (`pnpm lint:ui-deps` enforces it). `seamwright-render` uses `wgpu` and holds no window or egui code.
- **Headless tests.** Geometry, document and command code is tested without a window or GPU. Only tests in `seamwright_render::canvas::gpu` need a GPU adapter (see Task 15 for how each CI runner provides one). Interface tests drive the real `ShellApp` through the `Shell` fixture in `src/seamwright-ui/src/fixtures.rs` with no GPU; the canvas draws on its CPU path there.
- **Licence header.** Line 1 of every authored `.rs`, `.wgsl` and `.mjs` file is `// SPDX-License-Identifier: GPL-3.0-only`.
- **Test layout.** Test bodies live in sibling files: a production file declares `#[cfg(test)] mod tests;` and the body goes in `<stem>/tests.rs` (or `tests.rs` beside a `mod.rs`); a large suite splits into `<stem>/tests/<subject>.rs` with shared fixtures in `<stem>/tests/mod.rs`. No inline test module bodies.
- **Test fixtures.** A crate's shared test fixtures live in a private `#[cfg(test)] mod fixtures;` declared in `lib.rs`. Never name a public item `test_*`, `*_for_test`, `*_for_tests` or `*_for_testing`. A method only tests need is `#[cfg(test)] pub(crate)`.
- **Scratch files.** Tests that write files use a fresh folder `Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").join(format!("<crate>-{}-{}", std::process::id(), n))` with `n` from a static `AtomicU64`. Nothing removes these folders; agents move `temp/` contents to the recycle bin with `trash` when a task ends.
- **Docs.** Every item, public or private, has a doc comment, test functions and test helpers included. A module's documentation is its inner `//!` block; a `mod` declaration carries no outer doc comment. Every public function, method, struct, enum and trait has an `# Examples` block that compiles and runs as a doctest; examples that need a GPU device are marked `no_run`.
- **No suppressions and no dead code.** No `#[allow]` or `#[expect]` in any form, no lowered lint levels, no throwaway bindings, no fake call sites. A type with a no-argument `new` also implements `Default`.
- **Comments, string literals, identifiers and file names** carry none of: dates; milestone, task, phase, ticket or review names or numbers; references to repository documents; history narration; proprietary software names; the word "spec" in prose. Literature citations with their years are kept.
- **Banned token shapes.** The comment scan reads every string literal. A capital A, C, F, H, R or V followed by a single digit, and a capital D, I, T or W followed by digits, fail anywhere in code. Function keys are built from `Key::Function(n)`, never written as text.
- **Comment content.** Present tense, what or why. Cite type and function names, never file names or line numbers. Every physical value states its unit. Every algorithm the signature and tests do not determine names its published source in a comment, as the task gives it.
- **Units.** Stored lengths are millimetres in `f64`, stored angles radians in `f64`. Analytic and golden tests state their tolerance in millimetres. Display units convert only inside the field editors, the status line and canvas labels.
- **Errors.** Library code returns typed errors and never panics on data from a file, a caller or a mod: no `unwrap`, `expect`, unchecked indexing or `panic!` on such data. This covers degenerate curves, zero-length segments, coincident points, non-finite numbers and self-intersecting outlines. Diagnostics go through `tracing`. No print macros, no `dbg!`.
- **Portability.** Build paths with `std::path` (`dir.join(name)`). Platform differences go through `Platform`. Per-user folders come only from `AppDirs`. Code runs on Windows, macOS and Linux.
- **Deletion.** Never delete permanently: no `std::fs::remove_*` in product code or tests. Agents remove files with `trash <path>`.
- **Commands.** Every command has a test that runs it, undoes it and compares `document().content()` with the original. A command that changes no document (view, selection) has a test that it records no undo step and leaves the content equal. A continuous drag runs its command with one `GestureId`, so it is one undo step.
- **Tools.** Every tool ends by finishing with the parameters of exactly one registered command, and that command also runs from the palette without the tool.
- **Interface reach.** Every user-visible string goes through the string catalogue (`Text` variants, derived registry keys, or a registered `MessageDef` for run-time messages). Every action is a command, so it is in the palette and can take a shortcut. Icons are Font Awesome Free glyphs from the bundled font only.
- **Registry labels and strings.** A parameter's English label is its name with the first letter capitalised and underscores shown as spaces (`horizontal_distance` gives "Horizontal distance"), unless the task's table gives one. A choice option's English label follows the same rule from its id. Every task that registers commands, tools, kinds, parameters or choice options adds their derived keys to `src/seamwright-ui/strings/en.json` with the registered English labels (the strings tests list any that are missing) and adds one exit case per new non-internal command to the case table named in the task.
- **Shortcuts.** New default shortcuts never reuse a chord the registry already binds. Bound before this plan: Mod+N, Mod+O, Mod+S, Mod+Shift+S, Mod+Z, Mod+Shift+Z, Mod+Q, Mod+PageDown, Mod+PageUp, Mod+Alt+0, Mod+Alt+1, the sixth function key, Mod+Shift+P.
- **egui and wgpu versions.** Calls are named by purpose. Confirm each against the egui, eframe, egui-wgpu, egui_kittest and wgpu sources under the cargo registry (`cargo metadata` gives their paths) and the toolkit notes in `.claude/skills/seamwright-codebase-ui/SKILL.md`. Do not copy signatures from older documentation.
- **Gates.** Each task ends with `pnpm gate:commit` passing and exactly one commit. A Rust task also runs these push-tier commands before committing, each passing: `cargo clippy --all-targets -- -D warnings`; `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`; `cargo test --all`; `pnpm docs:api:rust`; `pnpm docs:check-rust-examples`.
- **Commits.** One imperative sentence, no trailers, no session links. Nothing is pushed.
- **File size.** No code file passes 5,000 lines. Split test files by subject before they near it.
- **Codebase skills.** Before changing code, load the skill that owns its directory (`.claude/skills/seamwright-codebase-core/skill-map.json`, longest prefix wins). A task that changes a subsystem's seam, invariant or gotcha updates that skill in the same commit. Every `SKILL.md` stays under 20,000 characters (measure after each edit).
- **Shell commands.** Do not use `grep`, `sed` or heredocs in Bash (a hook blocks them). Use the Grep and Read tools.

## Review Focus

These five inputs are the most likely to bite a pattern maker in Part A. The spec implies them, but no spec item tests them. Each has a test in the named task.

1. **A typed size that is zero, negative, not finite, or a vertex list with coincident points.** A width of 0, a NaN from a formula, two vertices on the same spot, or a Bezier handle dragged back onto its point must give a typed error or a well-defined result, record no undo step, and never panic. Tests: `invalid_curves_are_refused` and `collapsed_handles_still_give_a_tangent` (Task 2), `zero_or_non_finite_sizes_are_refused_without_an_undo_step` (Task 11), `coincident_polygon_vertices_are_merged_or_refused` (Task 12).
2. **A self-intersecting outline.** A freehand loop or a figure-eight polygon must still become a piece that draws its outline, with the fill left out and no panic. Tests: `triangulate_refuses_a_self_intersecting_ring` (Task 5), `self_intersecting_freehand_creates_a_piece` (Task 12), `self_intersecting_piece_gets_outline_but_no_fill` (Task 13).
3. **A piece far from the origin, or extreme zoom.** A piece at x = 10 km, or zoom at its limits, must draw within half a pixel of its true place, and zooming must keep the point under the cursor still. Tests: `scene_positions_stay_precise_far_from_the_origin` and `zoom_is_clamped_and_keeps_the_cursor_point` (Task 13).
4. **A hand-edited or damaged file.** A broken chain, a dangling reference or an object of the wrong kind must load, draw the good pieces, report the bad one, and make commands that touch it refuse. Tests: `broken_pieces_are_skipped_and_reported` (Task 9), `the_canvas_draws_good_pieces_beside_a_broken_one` (Task 17).
5. **No GPU, or a lost GPU device.** A remote desktop, an old driver or a device reset must switch the canvas to CPU drawing without a crash. Tests: `a_gpu_fault_turns_gpu_drawing_off` (Task 16), `the_canvas_draws_on_the_cpu_without_a_gpu` (Task 17).

## Plan notes

- Tasks run in order. Each builds alone and leaves every gate green. The program runs after Task 12 (commands from the palette), Task 17 (canvas), and Task 19 (drawing tools).
- **Engine additions:** Task 6 (list values, document revision) and Task 7 (pointer and back tool input, command selection, gesture cancel). **Shell additions:** Task 7 (the prompt's back action), Task 10 (exit harness), Task 16 (GPU access and fault hooks).
- **Owner consent:** no task here needs a new crate. `bytemuck` (byte casting), `pollster` (blocking on GPU futures in tests) and `naga` (offline shader validation) were considered and rejected; Task 15 uses `to_ne_bytes`, a small in-house blocking helper in test code, and shader module creation on the test device.
- **GPU in CI:** Task 15 adds a Linux setup step installing the Mesa software Vulkan driver. Windows runners provide the WARP software adapter. Unverified: whether macOS runners expose a Metal adapter to wgpu; the GPU tests fail loudly with no adapter, so the first macOS CI run at the owner's push answers it.
- **Task size:** the largest are Task 17 (canvas panel) and Task 19 (tools). Each reads the interface crate's canvas files, the render crate summary and its brief, under 250,000 characters.

---

## File Structure

```
Cargo.toml                                   workspace dependency entries for wgpu (glam, thiserror already present)
.github/workflows/ci.yml                     Linux software Vulkan setup step (Task 15)
scripts/gates.toml                           setup entry for that step (Task 15)
src/seamwright-geom/
  Cargo.toml                                 glam, thiserror
  src/lib.rs                                 modules and re-exports, #[cfg(test)] mod fixtures
  src/fixtures.rs                            assert_close, assert_point_close, sample helpers
  src/error.rs, tolerance.rs                 GeomError, LENGTH_TOLERANCE, ANGLE_TOLERANCE
  src/aabb.rs, aabb/tests.rs                 Aabb
  src/curve_trait.rs                         ParamCurve
  src/line.rs, line/tests.rs                 LineSeg
  src/arc.rs, arc/tests.rs                   CircleArc
  src/transform.rs, transform/tests.rs       rotation_about, scale_about, reflection_across
  src/conic.rs, conic/tests.rs               Conic, ellipse, CircleArc::to_conics
  src/cubic.rs, cubic/tests.rs               CubicBez
  src/quadrature.rs, quadrature/tests.rs     adaptive Gauss-Legendre (crate-private)
  src/curve.rs, curve/tests.rs               Curve, Nearest, length, t_at_length, closest
  src/flatten.rs, flatten/tests.rs           flatten_into
  src/intersect.rs, intersect/tests.rs       Curve::intersect
  src/path.rs, path/tests.rs                 Path, PathPoint, PathNearest, Crossing
  src/spline.rs, spline/tests.rs             catmull_rom
  src/spiral.rs, spiral/tests.rs             archimedean_*
  src/offset.rs, offset/tests.rs             Join, offset_curve, offset_path
  src/fit.rs, fit/tests.rs                   fit_cubics
  src/simplify.rs, simplify/tests.rs         simplify_polyline
  src/reduce.rs, reduce/tests.rs             ReduceTarget, reduce_spline_vias, reduce_cubic_chain, ReducedChain
  src/triangulate.rs, triangulate/tests.rs   triangulate, Triangulation
src/seamwright-doc/src/
  value.rs, schema.rs (modified)             Value::List, ParamType::List, SchemaError::ListLength
  native value codec (modified)              {"list": [...]}
  document.rs, editor.rs (modified)          Document::revision, Editor::cancel_gesture
  pattern/mod.rs                             module docs, re-exports inside the module
  pattern/kinds.rs, kinds/tests.rs           constants, PatternKinds, kind_schemas
  pattern/views.rs, views/tests.rs           SegmentShape, ContourRole, typed views, segment_curves
  pattern/error.rs, error/tests.rs           PatternError, Severity, PatternIssue
  pattern/geometry.rs, geometry/tests.rs     PatternGeometry, PieceGeom, ContourGeom, EdgeGeom, Owner
  fixtures.rs (modified)                     pattern_catalog, piece builders for doc tests
src/seamwright-cmd/src/
  tool.rs, session.rs, command.rs (modified) PickKind, ToolInput, PointerInput, cancel_gesture, set_selection
  builtin/mod.rs (modified)                  PatternMod in builtin_mods
  builtin/pattern/mod.rs                     PatternMod, CMD_* and TOOL_* constants, messages
  builtin/pattern/ops.rs, ops/tests.rs       NodeDesc, EdgeDesc, ContourDesc, PieceDesc, insert/read/check helpers
  builtin/pattern/create.rs                  creation commands
  builtin/pattern/create/tests/{mod,shapes,polygon,spiral,freehand}.rs
  builtin/pattern/tools.rs, tools/tests.rs   polygon, rectangle, ellipse, freehand tools
src/seamwright-render/
  Cargo.toml                                 geom, doc, wgpu, thiserror, tracing
  src/lib.rs, fixtures.rs
  src/canvas/mod.rs                          module docs and re-exports
  src/canvas/viewport.rs, viewport/tests.rs  Viewport
  src/canvas/style.rs, style/tests.rs        Rgba, CanvasPalette, PieceStyle, DisplayOptions
  src/canvas/scene.rs, scene/tests.rs        FillVertex, LineInstance, PointInstance, CanvasScene, build_scene, SceneKey, grid_lines
  src/canvas/pick.rs, pick/tests.rs          PickTarget, PickFilter, pick_all, pick, box_select, lasso_select
  src/canvas/overlay.rs, overlay/tests.rs    RubberBand, OverlayInput, Marker, build_overlay
  src/canvas/gpu/mod.rs, gpu/tests.rs        Layer, ViewUniform, CanvasRenderer, byte packing
  src/canvas/gpu/canvas.wgsl                 fill, line and point shaders
src/seamwright-ui/src/
  editors.rs (modified)                      list fields
  tool_bar.rs (modified)                     back action, pointer prompts
  app.rs, panel_context.rs (modified)        GPU state, fault hooks, gpu_available, canvas registration
  icons.rs (modified)                        tool and mode icons
  canvas/mod.rs                              CanvasMod, CanvasUiMod, command constants, PANEL_CANVAS
  canvas/shared.rs                           CanvasShared, CanvasRequest, CanvasStatus
  canvas/settings.rs, settings/tests.rs      CanvasSettings, canvas.json
  canvas/view.rs                             CanvasView (PanelView)
  canvas/paint.rs                            GPU callback and CPU fallback
  canvas/navigation.rs, navigation/tests.rs  wheel, pan, fit, autopan
  canvas/select.rs                           click and box selection
  canvas/tool_input.rs                       pointer gestures to ToolInput, tool strip
  canvas/tests/{mod,view,navigation,selection,tools,exit}.rs
  app/tests/exit.rs (modified), app/tests/exit_cases/{mod,shell,pattern,canvas}.rs
  strings/en.json (modified)
.claude/skills/seamwright-codebase-geom/SKILL.md     geometry skill
.claude/skills/seamwright-codebase-render/SKILL.md   render skill
.claude/skills/seamwright-codebase-pattern/SKILL.md  pattern-domain skill (started here, finished in Part B)
```

Modified elsewhere: `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map), `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `Cargo.lock`.

---

### Task 1: Geometry foundations: errors, boxes, lines, arcs and transforms

The geometry crate is the base every later crate measures with. This task starts it and its codebase skill.

**Files:**
- Create: `src/seamwright-geom/src/{error.rs, tolerance.rs, aabb.rs, curve_trait.rs, line.rs, arc.rs, transform.rs, fixtures.rs}`, `src/seamwright-geom/src/{aabb,line,arc,transform}/tests.rs`, `.claude/skills/seamwright-codebase-geom/SKILL.md`
- Modify: `src/seamwright-geom/Cargo.toml` (add `glam` and `thiserror` from the workspace), `src/seamwright-geom/src/lib.rs`, `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map row)
- Read first: `.claude/skills/seamwright-codebase-core/SKILL.md` (section `## Creating a domain skill`), `src/seamwright-geom/src/lib.rs`, `src/seamwright-geom/Cargo.toml`.

**Interfaces:**
- Consumes: nothing from other workspace crates.
- Produces: the Foundations items of the `seamwright-geom` Public interface summary.
  - `LineSeg::new` gives `NonFinite` for a non-finite coordinate and `Degenerate { what: "zero_length" }` when the ends are closer than `LENGTH_TOLERANCE`.
  - `CircleArc::new` gives `NonFinite`, `Degenerate { what: "zero_size" }` for a radius below `LENGTH_TOLERANCE`, and `Degenerate { what: "zero_length" }` for `|sweep| < ANGLE_TOLERANCE`. `from_three_points` gives `Degenerate { what: "collinear_points" }` when the three points are collinear within `LENGTH_TOLERANCE` of the line, and the arc runs from `a` through `b` to `c`.
  - `ParamCurve::tangent` returns `None` only when the derivative and the fallback in Task 2 are both shorter than 1e-12.
  - `reflection_across` gives `Degenerate { what: "zero_length" }` for a direction shorter than 1e-12.
  - `crate::fixtures` (test-only): `assert_close(a: f64, b: f64, tol: f64)`, `assert_point_close(a: DVec2, b: DVec2, tol: f64)`.

- [ ] **Step 1: Write the skill.** Create `.claude/skills/seamwright-codebase-geom/SKILL.md` by the core skill's procedure.
  - Frontmatter `name: seamwright-codebase-geom`; `description`: load before reading, planning, implementing or reviewing code under `src/seamwright-geom/`, or code that measures, intersects, offsets, flattens or triangulates curves.
  - **Seams:** the crate depends on no workspace crate; callers get `Result<_, GeomError>` for every constructor.
  - **Invariants:** millimetres and radians, y up; lengths and point-at-length use quadrature on the exact curve, never a polyline; flattening is only for drawing, picking and triangulation; no function panics on caller data.
  - **Gotchas:** `t` is clamped to `[0, 1]`; positive sweep and positive offset distance are counter-clockwise and left of travel.
  - Add `"src/seamwright-geom/": "seamwright-codebase-geom"` to `skill-map.json`, and in the core skill's crate map set the `seamwright-geom` row's state to `foundations` and owner to `seamwright-codebase-geom`.
- [ ] **Step 2: Write the failing tests.** In the matching `tests.rs` files (helpers from `crate::fixtures`; `dvec2` from glam):

```rust
#[test]
fn line_segment_refuses_zero_length_and_non_finite_ends() {
    assert_eq!(LineSeg::new(dvec2(1.0, 1.0), dvec2(1.0, 1.0 + 1e-7)), Err(GeomError::Degenerate { what: "zero_length" }));
    assert_eq!(LineSeg::new(dvec2(f64::NAN, 0.0), dvec2(1.0, 0.0)), Err(GeomError::NonFinite));
}

#[test]
fn line_length_and_evaluation_are_exact() {
    let l = LineSeg::new(dvec2(0.0, 0.0), dvec2(30.0, 40.0)).unwrap();
    assert_eq!(l.length(), 50.0);
    assert_point_close(l.eval(0.2), dvec2(6.0, 8.0), 1e-12);
    assert_point_close(l.tangent(0.7).unwrap(), dvec2(0.6, 0.8), 1e-12);
    let (a, b) = l.split(0.25);
    assert_point_close(a.end(), b.start(), 0.0);
    assert_point_close(l.reversed().start(), dvec2(30.0, 40.0), 0.0);
}

#[test]
fn arc_length_is_radius_times_sweep() {
    let a = CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
    assert_close(a.length(), 157.07963267948966, 1e-9);
    assert_point_close(a.end(), dvec2(0.0, 100.0), 1e-9);
    let b = a.bounds();
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(100.0, 100.0), 1e-9);
    assert_eq!(CircleArc::new(DVec2::ZERO, 0.0, 0.0, 1.0), Err(GeomError::Degenerate { what: "zero_size" }));
}

#[test]
fn arc_through_three_points_finds_centre_and_direction() {
    let a = CircleArc::from_three_points(dvec2(100.0, 0.0), dvec2(0.0, 100.0), dvec2(-100.0, 0.0)).unwrap();
    assert_point_close(a.centre, DVec2::ZERO, 1e-9);
    assert_close(a.radius, 100.0, 1e-9);
    assert_close(a.sweep, std::f64::consts::PI, 1e-9);
    let cw = CircleArc::from_three_points(dvec2(-100.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 0.0)).unwrap();
    assert_close(cw.sweep, -std::f64::consts::PI, 1e-9);
    assert_eq!(
        CircleArc::from_three_points(dvec2(0.0, 0.0), dvec2(1.0, 1.0), dvec2(2.0, 2.0)),
        Err(GeomError::Degenerate { what: "collinear_points" })
    );
}

#[test]
fn transforms_about_a_pivot_keep_the_pivot_fixed() {
    let pivot = dvec2(10.0, 20.0);
    let r = rotation_about(pivot, std::f64::consts::FRAC_PI_2);
    assert_point_close(r.transform_point2(pivot), pivot, 1e-12);
    assert_point_close(r.transform_point2(dvec2(11.0, 20.0)), dvec2(10.0, 21.0), 1e-12);
    let s = scale_about(pivot, 2.0, 3.0);
    assert_point_close(s.transform_point2(dvec2(11.0, 21.0)), dvec2(12.0, 23.0), 1e-12);
    let m = reflection_across(dvec2(0.0, 0.0), dvec2(0.0, 1.0)).unwrap();
    assert_point_close(m.transform_point2(dvec2(5.0, 7.0)), dvec2(-5.0, 7.0), 1e-12);
    assert_eq!(reflection_across(DVec2::ZERO, DVec2::ZERO), Err(GeomError::Degenerate { what: "zero_length" }));
}

#[test]
fn boxes_union_contain_and_transform() {
    let a = Aabb::from_points([dvec2(0.0, 0.0), dvec2(10.0, 5.0)]).unwrap();
    let b = Aabb::from_points([dvec2(8.0, -2.0)]).unwrap();
    let u = a.union(b);
    assert_point_close(u.min, dvec2(0.0, -2.0), 0.0);
    assert!(u.contains(dvec2(10.0, 5.0)));
    assert!(u.contains_box(a) && !a.contains_box(u));
    assert!(Aabb::from_points(std::iter::empty()).is_none());
    let t = a.transformed(&rotation_about(DVec2::ZERO, std::f64::consts::FRAC_PI_2));
    assert_point_close(t.min, dvec2(-5.0, 0.0), 1e-12);
    assert_point_close(t.max, dvec2(0.0, 10.0), 1e-12);
}
```

- [ ] **Step 3: Run** `cargo test -p seamwright-geom`. Expected: FAIL to compile (types missing).
- [ ] **Step 4: Implement** to the Interfaces block. `CircleArc::bounds` takes the end points plus every axis extreme (angles k·π/2) inside the sweep. `from_three_points` uses the perpendicular-bisector intersection and takes the sweep sign from the orientation of `(b − a) × (c − b)`.
- [ ] **Step 5: Run** `cargo test -p seamwright-geom` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-geom .claude/skills Cargo.lock` then `git commit -m "Start the geometry crate with lines, arcs, boxes and transforms"`.

---

### Task 2: Cubic and conic curves with exact length and closest point

**Files:**
- Create: `src/seamwright-geom/src/{conic.rs, cubic.rs, quadrature.rs, curve.rs}` and their `tests.rs` files
- Modify: `src/seamwright-geom/src/lib.rs`, `src/seamwright-geom/src/arc.rs` (`to_conics`)
- Read first: `.claude/skills/seamwright-codebase-geom/SKILL.md`, `src/seamwright-geom/src/curve_trait.rs`, `src/seamwright-geom/src/line.rs`.

**Interfaces:**
- Consumes: Task 1 (`GeomError`, `ParamCurve`, `LineSeg`, `CircleArc`, `Aabb`, tolerances).
- Produces: the Curves items of the `seamwright-geom` Public interface summary, with these rules:
  - `Conic::new` gives `NonFinite`, or `InvalidParameter { what: "weight" }` for `w <= 0` or `w` not finite. `CubicBez::new` gives `NonFinite`, or `Degenerate { what: "coincident_points" }` when all four points lie within `LENGTH_TOLERANCE` of each other.
  - `CubicBez::tangent` at a collapsed end (control point on its end point) uses the direction to the next distinct control point.
  - `bounds` is exact: end points plus the curve at every root in `(0, 1)` of each derivative component (quadratic roots for a cubic; for a conic, roots of the numerator of the derivative of the rational function).
  - `Curve::t_at_length` gives `OutOfRange { what: "length" }` for `s < 0` or `s > length + LENGTH_TOLERANCE`.
  - Crate-private `quadrature::integrate(f: impl Fn(f64) -> f64, a: f64, b: f64, tolerance: f64) -> f64`.

- [ ] **Step 1: Write the failing tests** (reference values computed to 30 digits with the elliptic integral and high-precision quadrature):

```rust
fn symmetric() -> CubicBez { CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0)).unwrap() }
fn asymmetric() -> CubicBez { CubicBez::new(dvec2(0.0, 0.0), dvec2(30.0, 80.0), dvec2(120.0, -40.0), dvec2(150.0, 50.0)).unwrap() }

#[test]
fn cubic_length_matches_the_analytic_value() {
    let c = Curve::Cubic(symmetric());
    assert_close(c.length(), 200.0, 1e-9);
    assert_close(c.length_between(0.0, 0.25), 59.375, 1e-9);
    assert_point_close(c.eval(c.t_at_length(100.0).unwrap()), dvec2(50.0, 75.0), 1e-9);
}

#[test]
fn asymmetric_cubic_length_matches_a_high_precision_reference() {
    let c = Curve::Cubic(asymmetric());
    assert_close(c.length(), 183.05037020450067, 1e-6);
    let t = c.t_at_length(100.0).unwrap();
    assert_close(t, 0.5552320390537285, 1e-6);
    assert_point_close(c.eval(t), dvec2(84.92154827156838, 18.465157378600812), 1e-5);
}

#[test]
fn a_quarter_circle_conic_is_exact() {
    let arc = CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
    let conics = arc.to_conics();
    assert_eq!(conics.len(), 1);
    let c = Curve::Conic(conics[0]);
    for i in 0..=10 {
        assert_close(c.eval(i as f64 / 10.0).length(), 100.0, 1e-9);
    }
    assert_close(c.length(), 157.07963267948966, 1e-6);
    assert_point_close(c.eval(c.t_at_length(50.0).unwrap()), dvec2(87.75825618903727, 47.94255386042030), 1e-6);
    assert_eq!(CircleArc::new(DVec2::ZERO, 10.0, 0.0, 3.0 * std::f64::consts::PI).unwrap().to_conics().len(), 6);
}

#[test]
fn ellipse_perimeter_matches_the_elliptic_integral() {
    let quarters = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap();
    let total: f64 = quarters.iter().map(|q| Curve::Conic(*q).length()).sum();
    assert_close(total, 484.4224110273838, 1e-6);
    assert_point_close(quarters[0].p0, dvec2(100.0, 0.0), 1e-12);
    assert_point_close(quarters[0].p2, dvec2(0.0, 50.0), 1e-12);
}

#[test]
fn exact_bounds_include_curve_extrema() {
    let b = symmetric().bounds();
    assert_point_close(b.min, dvec2(0.0, 0.0), 1e-9);
    assert_point_close(b.max, dvec2(100.0, 75.0), 1e-9);
}

#[test]
fn collapsed_handles_still_give_a_tangent() {
    let c = CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 0.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0)).unwrap();
    assert_point_close(c.tangent(0.0).unwrap(), dvec2(1.0, 1.0).normalize(), 1e-9);
    assert!(Curve::Cubic(c).length() > 0.0);
}

#[test]
fn split_halves_rejoin_and_keep_length() {
    let (a, b) = asymmetric().split(0.3);
    assert_point_close(a.end(), b.start(), 1e-12);
    assert_close(Curve::Cubic(a).length() + Curve::Cubic(b).length(), 183.05037020450067, 1e-6);
    let (ca, cb) = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap()[0].split(0.5);
    assert_point_close(ca.end(), cb.start(), 1e-12);
}

#[test]
fn affine_transform_of_a_conic_stays_exact() {
    let q = Curve::Conic(ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap()[1]);
    let s = q.transformed(&DAffine2::from_scale(dvec2(2.0, 1.0)));
    for i in 0..=10 {
        let p = s.eval(i as f64 / 10.0);
        assert_close((p.x / 200.0).powi(2) + (p.y / 50.0).powi(2), 1.0, 1e-9);
    }
}

#[test]
fn closest_point_on_a_cubic() {
    let n = Curve::Cubic(symmetric()).closest(dvec2(50.0, 100.0));
    assert_close(n.t, 0.5, 1e-9);
    assert_point_close(n.point, dvec2(50.0, 75.0), 1e-9);
    assert_close(n.distance, 25.0, 1e-9);
}

#[test]
fn invalid_curves_are_refused() {
    assert_eq!(Conic::new(DVec2::ZERO, DVec2::X, DVec2::Y, 0.0), Err(GeomError::InvalidParameter { what: "weight" }));
    assert_eq!(CubicBez::new(DVec2::ZERO, DVec2::X, dvec2(f64::INFINITY, 0.0), DVec2::Y), Err(GeomError::NonFinite));
    assert_eq!(CubicBez::new(DVec2::ONE, DVec2::ONE, DVec2::ONE, DVec2::ONE), Err(GeomError::Degenerate { what: "coincident_points" }));
    assert_eq!(Curve::Cubic(symmetric()).t_at_length(-1.0), Err(GeomError::OutOfRange { what: "length" }));
    assert_eq!(Curve::Cubic(symmetric()).t_at_length(200.1), Err(GeomError::OutOfRange { what: "length" }));
    assert!(matches!(ellipse(DVec2::ZERO, 0.0, 5.0, 0.0), Err(GeomError::Degenerate { what: "zero_size" })));
}
```

In `quadrature/tests.rs`: `integrate(|x| x.sin(), 0.0, PI, 1e-12)` is 2 within 1e-11, and `integrate(|x| (1.0 - x * x).sqrt(), -1.0, 1.0, 1e-10)` is π/2 within 1e-8 (endpoint singularity in the derivative).

- [ ] **Step 2: Run** `cargo test -p seamwright-geom`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Algorithms the tests do not fix:
  - `quadrature::integrate`: adaptive Gauss-Legendre. Compare the 8-point rule on `[a, b]` with the sum of the 8-point rule on both halves; accept when they differ by at most `tolerance`, otherwise recurse on each half with `tolerance / 2`, to depth 30. Nodes and weights from Abramowitz and Stegun (1964), Handbook of Mathematical Functions, table 25.4. Cite it in a comment.
  - `Curve::length_between`: `integrate(|t| |B'(t)|, t0, t1, 1e-9)`; a line is exact.
  - `Curve::t_at_length`: safeguarded Newton (`rtsafe`, Press et al. 1992, Numerical Recipes, §9.4) on `f(t) = length_between(0, t) − s`, `f'(t) = |B'(t)|`, bracket `[0, 1]`, stopping when `|f| < 1e-9` mm; `NoConvergence` after 100 iterations.
  - `Curve::closest`: seeds at `t = k/16` for `k = 0..=16`, Newton on `(B(t) − p)·B'(t) = 0` from each seed (clamped to `[0, 1]`, 20 iterations), keep the nearest. A line uses the exact projection.
  - `CircleArc::to_conics`: `n = ceil(|sweep| / (π/2))` equal pieces, each with weight `cos(sweep_piece / 2)` and control point on the tangent intersection (Piegl and Tiller 1997, The NURBS Book, §7.3). `ellipse` is four such quarters mapped by the scale `(rx, ry)` then the rotation.
  - Conic split: rational de Casteljau in homogeneous coordinates; the halves are renormalised so their end weights are 1 (Farin 2002, Curves and Surfaces for CAGD, §13.4).
- [ ] **Step 4: Run** `cargo test -p seamwright-geom` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-geom` then `git commit -m "Add cubic and conic curves with exact length and closest point"`.

---

### Task 3: Paths, flattening and intersections

**Files:**
- Create: `src/seamwright-geom/src/{flatten.rs, intersect.rs, path.rs}` and their `tests.rs` files
- Modify: `src/seamwright-geom/src/lib.rs`, `src/seamwright-geom/src/curve.rs`
- Read first: `.claude/skills/seamwright-codebase-geom/SKILL.md`, `src/seamwright-geom/src/curve.rs`, `src/seamwright-geom/src/conic.rs`, `src/seamwright-geom/src/cubic.rs`.

**Interfaces:**
- Consumes: Task 2 (`Curve`, `Conic`, `CubicBez`, `ellipse`, `Nearest`).
- Produces: the Paths items of the Public interface summary, with these rules:
  - `Path::new` gives `Degenerate { what: "too_few_points" }` for no curves and `Discontinuous { index }` when curve `index` ends more than `LENGTH_TOLERANCE` from the start of curve `index + 1` (for a closed path, the last curve's end must meet the first curve's start, reported with the last index).
  - `point_at_length` gives `OutOfRange { what: "length" }` outside `[0, length]`; at a curve boundary it returns the later curve (`t = 0`), except at the very end.
  - `intersections` and `self_intersections` merge crossings closer than 1e-3 mm. `self_intersections` skips the shared end point of adjacent curves (and of the last and first curve of a closed path).
  - `contains` is false for an open path. `flatten` and `contains` take a tolerance in millimetres; `contains` flattens at 1e-4 mm and counts the non-zero winding number.
  - `Curve::flatten_into` with a non-finite or non-positive tolerance uses 0.01 mm.

- [ ] **Step 1: Write the failing tests:**

```rust
fn square(size: f64) -> Path {
    let p = [dvec2(0.0, 0.0), dvec2(size, 0.0), dvec2(size, size), dvec2(0.0, size)];
    Path::new((0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(), true).unwrap()
}
fn ellipse_path() -> Path { Path::new(ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap().iter().map(|c| Curve::Conic(*c)).collect(), true).unwrap() }

#[test]
fn path_requires_contiguous_curves() {
    let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    let b = Curve::Line(LineSeg::new(dvec2(10.0, 0.1), dvec2(10.0, 10.0)).unwrap());
    assert_eq!(Path::new(vec![a, b], false).unwrap_err(), GeomError::Discontinuous { index: 0 });
    assert_eq!(Path::new(vec![], false).unwrap_err(), GeomError::Degenerate { what: "too_few_points" });
}

#[test]
fn point_at_length_crosses_curve_boundaries() {
    let s = square(100.0);
    assert_close(s.length(), 400.0, 1e-12);
    let p = s.point_at_length(250.0).unwrap();
    assert_eq!(p.index, 2);
    assert_point_close(p.point, dvec2(50.0, 100.0), 1e-9);
    assert_point_close(p.tangent, dvec2(-1.0, 0.0), 1e-12);
    assert_close(s.length_at(2, 0.5), 250.0, 1e-9);
    assert!(s.point_at_length(400.5).is_err());
}

#[test]
fn signed_area_of_an_ellipse_and_a_square() {
    assert_close(ellipse_path().signed_area().unwrap(), 15707.963267948966, 1e-6);
    assert_close(square(100.0).signed_area().unwrap(), 10000.0, 1e-9);
    assert_close(square(100.0).reversed().signed_area().unwrap(), -10000.0, 1e-9);
}

#[test]
fn contains_follows_the_exact_outline() {
    assert!(square(100.0).contains(dvec2(99.99, 50.0)));
    assert!(!square(100.0).contains(dvec2(100.01, 50.0)));
    assert!(ellipse_path().contains(dvec2(99.9, 0.0)));
    assert!(!ellipse_path().contains(dvec2(0.0, 50.01)));
}

#[test]
fn cubic_flattening_stays_within_tolerance() {
    let c = Curve::Cubic(CubicBez::new(dvec2(0.0, 0.0), dvec2(30.0, 80.0), dvec2(120.0, -40.0), dvec2(150.0, 50.0)).unwrap());
    let mut pts = vec![c.start()];
    c.flatten_into(0.01, &mut pts);
    assert!(pts.len() < 200);
    for i in 0..=1000 {
        assert!(distance_to_polyline(c.eval(i as f64 / 1000.0), &pts) <= 0.01 + 1e-9);
    }
}

#[test]
fn conic_flattening_stays_within_tolerance() {
    let e = ellipse_path();
    let pts = e.flatten(0.05);
    for w in pts.windows(2) {
        assert!(e.closest((w[0] + w[1]) / 2.0).distance <= 0.05 + 1e-9);
    }
    for p in &pts {
        assert!(e.closest(*p).distance <= 1e-9);
    }
}

#[test]
fn line_cubic_intersections_match_the_analytic_roots() {
    let l = Curve::Line(LineSeg::new(dvec2(0.0, 50.0), dvec2(100.0, 50.0)).unwrap());
    let c = Curve::Cubic(CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0)).unwrap());
    let mut hits = l.intersect(&c);
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(hits.len(), 2);
    assert_close(hits[0].1, 0.21132486540518713, 1e-9);
    assert_close(c.eval(hits[0].1).x, 11.509982054024949, 1e-6);
    assert_close(c.eval(hits[1].1).x, 88.49001794597505, 1e-6);
}

#[test]
fn a_figure_eight_reports_its_self_intersection() {
    let p = [dvec2(0.0, 0.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)];
    let path = Path::new((0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(), true).unwrap();
    let x = path.self_intersections();
    assert_eq!(x.len(), 1);
    assert_point_close(x[0].point, dvec2(50.0, 50.0), 1e-6);
    assert!(square(100.0).self_intersections().is_empty());
}

#[test]
fn a_tangent_touch_counts_once() {
    let circle = Path::new(CircleArc::new(DVec2::ZERO, 50.0, 0.0, std::f64::consts::TAU).unwrap().to_conics().into_iter().map(Curve::Conic).collect(), true).unwrap();
    let line = Path::new(vec![Curve::Line(LineSeg::new(dvec2(-100.0, 50.0), dvec2(100.0, 50.0)).unwrap())], false).unwrap();
    let x = circle.intersections(&line);
    assert_eq!(x.len(), 1);
    assert_point_close(x[0].point, dvec2(0.0, 50.0), 1e-3);
}
```

`distance_to_polyline(p, pts) -> f64` is a documented helper in `crate::fixtures`.

- [ ] **Step 2: Run** `cargo test -p seamwright-geom`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Algorithms:
  - Cubic flattening: `n = ceil(sqrt(0.75 · M / tolerance))` uniform steps, `M = max(|P0 − 2P1 + P2|, |P1 − 2P2 + P3|)` (Wang's formula; Wang 1984, as given in Goldman 2003, Pyramid Algorithms, §5.6).
  - Conic flattening: recursive halving at `t = 0.5` until `w / (1 + w) · dist(P1, chord line) ≤ tolerance`, the shoulder-point bound on a rational quadratic's deviation from its chord (Farin 2002, §13.6).
  - Curve-curve intersection: recursive bounding-box subdivision (Lane and Riesenfeld 1980, IEEE PAMI 2(1)) until both boxes are under 1e-3 mm, then Newton on `A(s) − B(t) = 0` to 1e-9 mm. Line-line uses the closed form.
  - Signed area: the sum over curves of `∫ (x·y' − y·x') / 2 dt` by `quadrature::integrate` (Green's theorem).
- [ ] **Step 4: Run** `cargo test -p seamwright-geom` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-geom` then `git commit -m "Add paths, flattening and curve intersection"`.

---

### Task 4: Splines, spirals and offsets

**Files:**
- Create: `src/seamwright-geom/src/{spline.rs, spiral.rs, offset.rs}` and their `tests.rs` files
- Modify: `src/seamwright-geom/src/lib.rs`
- Read first: `.claude/skills/seamwright-codebase-geom/SKILL.md`, `src/seamwright-geom/src/path.rs`, `src/seamwright-geom/src/curve.rs`.

**Interfaces:**
- Consumes: Tasks 1-3.
- Produces: the Splines items of the Public interface summary, with these rules:
  - `catmull_rom` gives `Degenerate { what: "too_few_points" }` for fewer than 2 points and `Degenerate { what: "coincident_points" }` when two consecutive points are within `LENGTH_TOLERANCE`. It returns `points.len() − 1` cubics through every point. `start_handle` and `end_handle`, when given, are the first cubic's `p1 − p0` and the last cubic's `p2 − p3` (the same meaning as a Bezier handle); when absent the end tangent comes from a phantom point `2·P0 − P1` (and likewise at the end).
  - `archimedean_spiral` starts at `centre + (inner_radius, 0)` and turns counter-clockwise unless `clockwise`, with radius `inner_radius + pitch · θ / 2π`. `pitch <= 0` gives `InvalidParameter { what: "pitch" }`, `turns <= 0` gives `InvalidParameter { what: "turns" }`, `inner_radius < 0` gives `InvalidParameter { what: "distance" }`. It returns 8 cubics per full turn (the last one shorter).
  - `offset_curve` returns `[Line]` for a line and cubics otherwise. `tolerance <= 0` gives `InvalidParameter { what: "tolerance" }`. Where `|distance|` exceeds the local radius of curvature the result may cusp; loops are not removed.
  - `offset_path` joins consecutive offset pieces: when they meet within `LENGTH_TOLERANCE` nothing is added; on the outer side of a corner it adds the `Join`; on the inner side it trims both pieces at their first mutual intersection, or adds a straight connector when they do not intersect. `Miter { limit }` falls back to a bevel when the miter length exceeds `limit × |distance|`. A closed path stays closed.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn a_spline_passes_through_every_point_with_matching_tangents() {
    let pts = [dvec2(0.0, 0.0), dvec2(40.0, 30.0), dvec2(80.0, 10.0), dvec2(120.0, 60.0)];
    let s = catmull_rom(&pts, None, None).unwrap();
    assert_eq!(s.len(), 3);
    for (i, c) in s.iter().enumerate() {
        assert_point_close(c.p0, pts[i], 0.0);
        assert_point_close(c.p3, pts[i + 1], 0.0);
    }
    for w in s.windows(2) {
        let a = w[0].tangent(1.0).unwrap();
        let b = w[1].tangent(0.0).unwrap();
        assert!(a.angle_to(b).abs() < 1e-9);
    }
}

#[test]
fn spline_end_handles_override_the_automatic_tangent() {
    let s = catmull_rom(&[dvec2(0.0, 0.0), dvec2(50.0, 0.0), dvec2(100.0, 0.0)], Some(dvec2(0.0, 20.0)), Some(dvec2(0.0, -20.0))).unwrap();
    assert_point_close(s[0].p1, dvec2(0.0, 20.0), 0.0);
    assert_point_close(s[1].p2, dvec2(100.0, -20.0), 0.0);
    assert_eq!(catmull_rom(&[dvec2(0.0, 0.0)], None, None), Err(GeomError::Degenerate { what: "too_few_points" }));
    assert_eq!(catmull_rom(&[DVec2::ZERO, DVec2::ZERO, DVec2::X], None, None), Err(GeomError::Degenerate { what: "coincident_points" }));
}

#[test]
fn spiral_length_matches_the_closed_form() {
    assert_close(archimedean_length(20.0, 10.0, 3.0), 660.4630900926562, 1e-9);
    let s = archimedean_spiral(DVec2::ZERO, 20.0, 10.0, 3.0, false).unwrap();
    assert_eq!(s.len(), 24);
    let total: f64 = s.iter().map(|c| Curve::Cubic(*c).length()).sum();
    assert_close(total, 660.4630900926562, 0.05);
    assert_point_close(s[0].p0, dvec2(20.0, 0.0), 1e-12);
    assert_point_close(s[23].p3, dvec2(50.0, 0.0), 1e-9);
    for (k, c) in s.iter().enumerate() {
        let theta = (k as f64 + 0.5) * std::f64::consts::FRAC_PI_4;
        let r = 20.0 + 10.0 * theta / std::f64::consts::TAU;
        let exact = dvec2(r * theta.cos(), r * theta.sin());
        assert!(Curve::Cubic(*c).closest(exact).distance < 0.05);
    }
    let cw = archimedean_spiral(DVec2::ZERO, 20.0, 10.0, 1.0, true).unwrap();
    assert!(cw[0].eval(0.5).y < 0.0);
}

#[test]
fn turns_for_length_inverts_the_length() {
    assert_close(archimedean_turns_for_length(20.0, 10.0, 660.4630900926562).unwrap(), 3.0, 1e-9);
    assert_eq!(archimedean_spiral(DVec2::ZERO, 20.0, 0.0, 1.0, false), Err(GeomError::InvalidParameter { what: "pitch" }));
}

#[test]
fn the_offset_of_a_circle_is_a_circle() {
    let circle = Path::new(CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::TAU).unwrap().to_conics().into_iter().map(Curve::Conic).collect(), true).unwrap();
    let outer = offset_path(&circle, -10.0, Join::Round, 0.01).unwrap();
    assert!(outer.is_closed());
    for p in outer.flatten(0.01) {
        assert_close(p.length(), 110.0, 0.02);
    }
    assert_close(outer.length(), std::f64::consts::TAU * 110.0, 0.05);
    let inner = offset_path(&circle, 10.0, Join::Round, 0.01).unwrap();
    assert_close(inner.length(), std::f64::consts::TAU * 90.0, 0.05);
}

#[test]
fn square_offsets_use_each_join() {
    let sq = square(100.0);
    assert_close(offset_path(&sq, -10.0, Join::Miter { limit: 4.0 }, 0.01).unwrap().signed_area().unwrap(), 14400.0, 1e-6);
    assert_close(offset_path(&sq, -10.0, Join::Bevel, 0.01).unwrap().signed_area().unwrap(), 14200.0, 1e-6);
    assert_close(offset_path(&sq, -10.0, Join::Round, 0.01).unwrap().signed_area().unwrap(), 14314.159265358979, 1e-3);
    assert_close(offset_path(&sq, -10.0, Join::Miter { limit: 1.0 }, 0.01).unwrap().signed_area().unwrap(), 14200.0, 1e-6);
}

#[test]
fn an_inner_offset_trims_at_corners() {
    let inner = offset_path(&square(100.0), 10.0, Join::Miter { limit: 4.0 }, 0.01).unwrap();
    assert_eq!(inner.curves().len(), 4);
    assert_close(inner.signed_area().unwrap(), 6400.0, 1e-6);
    assert_eq!(offset_curve(&Curve::Line(LineSeg::new(DVec2::ZERO, DVec2::X).unwrap()), 1.0, 0.0), Err(GeomError::InvalidParameter { what: "tolerance" }));
}
```

`square(size)` moves into `crate::fixtures` as a documented helper shared by Tasks 3-5.

- [ ] **Step 2: Run** `cargo test -p seamwright-geom`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Algorithms:
  - `catmull_rom`: centripetal parameterisation (knot spacing `|Pi+1 − Pi|^0.5`), converted per span to a cubic Bezier from the non-uniform Catmull-Rom tangents (Yuksel, Schaefer and Keyser 2011, "Parameterization and applications of Catmull-Rom curves", Computer-Aided Design 43(7)). Centripetal spacing was chosen because it never forms cusps or self-loops within a span.
  - `archimedean_length`: closed form `F(φ1) − F(φ0)` with `b = pitch / 2π`, `φ = θ + inner_radius / b`, `F(φ) = (b / 2)(φ√(1 + φ²) + asinh φ)`. `archimedean_turns_for_length`: Newton on that closed form.
  - `archimedean_spiral`: cubic Hermite interpolation per eighth turn, with end points and end derivatives `dP/dθ` of the exact spiral, giving controls `P0 + k·P'(θ0)` and `P3 − k·P'(θ1)` with `k = (4/3)·tan(Δθ/4)`, the control length that puts the cubic's midpoint on a circular arc of angle `Δθ` (Goldapp 1991, Approximation of circular arcs by cubic polynomials; error analysis in Dokken et al. 1990); `k = Δθ/3` leaves the 24-cubic chain about 0.34 mm short of the exact length and fails `spiral_length_matches_the_closed_form`.
  - `offset_curve`: cubic Hermite approximation of the exact offset `B(t) + d·n(t)`: end points and end tangents from the exact offset, end tangent lengths from the arc length of the offset, checked at 8 interior samples; a span whose sample error exceeds `tolerance` is halved, to depth 16 (Elber, Lee and Kim 1997, "Comparing offset curve approximation methods", IEEE CG&A 17(3)).
  - `Join::Round` adds a `CircleArc` about the original vertex, converted to conics.
- [ ] **Step 4: Run** `cargo test -p seamwright-geom` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-geom` then `git commit -m "Add centripetal splines, Archimedean spirals and curve offsets"`.

---

### Task 5: Curve fitting, simplification, point reduction and triangulation

**Files:**
- Create: `src/seamwright-geom/src/{fit.rs, simplify.rs, reduce.rs, triangulate.rs}` and their `tests.rs` files
- Modify: `src/seamwright-geom/src/lib.rs`, `.claude/skills/seamwright-codebase-geom/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map state `curves, paths, fitting, triangulation`)
- Read first: `.claude/skills/seamwright-codebase-geom/SKILL.md`, `src/seamwright-geom/src/{spline.rs, path.rs, curve.rs}`.

**Interfaces:**
- Consumes: Tasks 1-4.
- Produces: the Fitting items of the Public interface summary, with these rules:
  - `fit_cubics` gives `Degenerate { what: "too_few_points" }` for fewer than 2 distinct points (3 when `closed`) and `InvalidParameter { what: "tolerance" }` for `tolerance <= 0`. Consecutive points closer than `LENGTH_TOLERANCE` are merged first. Every input point lies within `tolerance` of the result. A turn sharper than 60° at an input point (after `simplify_polyline` at `tolerance / 4`) starts a new fit there with a corner. For `closed`, the last cubic ends at the first point.
  - `simplify_polyline` keeps the first and last points (for `closed`, the two points farthest apart) and returns the input unchanged when it has 2 or fewer points.
  - `reduce_spline_vias`: `points` holds the start, the vias and the end; the result lists the indices (into `points`, each in `1..points.len() − 1`, ascending) of the vias kept. `reduce_cubic_chain`: an empty `cubics` gives `Degenerate { what: "too_few_points" }`, and `pinned.len() != cubics.len() − 1` gives `OutOfRange { what: "parameter" }`. Joint `i` sits between cubic `i` and cubic `i + 1`. `Ratio(r)` keeps `ceil(r × removable)` removable joints (`r` outside `[0, 1]` gives `InvalidParameter { what: "ratio" }`); `Tolerance(d)` removes joints while the next removal keeps every sample of the original curve within `d` of the result.
  - `triangulate` gives `Triangulation { reason: "too_few_points" }` for a ring of fewer than 3 distinct points, `Triangulation { reason: "self_intersecting" }` when any ring crosses itself or another ring, and `Triangulation { reason: "hole_outside" }` for a hole not inside the first ring. Ring orientation is normalised internally. `vertices` holds the rings' points in order (outer ring, then each hole), and triangles index into it.

- [ ] **Step 1: Write the failing tests:**

```rust
fn circle_samples(r: f64, n: usize) -> Vec<DVec2> {
    (0..n).map(|i| { let a = i as f64 * std::f64::consts::TAU / n as f64; dvec2(r * a.cos(), r * a.sin()) }).collect()
}

#[test]
fn fitting_a_sampled_circle_stays_within_tolerance() {
    let s = circle_samples(50.0, 200);
    let fit = fit_cubics(&s, 0.1, true).unwrap();
    assert!(fit.len() <= 8);
    assert_point_close(fit.last().unwrap().p3, fit[0].p0, 1e-12);
    let path = Path::new(fit.into_iter().map(Curve::Cubic).collect(), true).unwrap();
    for p in &s {
        assert!(path.closest(*p).distance <= 0.1 + 1e-9);
    }
}

#[test]
fn fitting_keeps_sharp_corners() {
    let mut s = Vec::new();
    for i in 0..100 { s.push(dvec2(i as f64, 0.0)); }
    for i in 0..100 { s.push(dvec2(100.0, i as f64)); }
    for i in 0..100 { s.push(dvec2(100.0 - i as f64, 100.0)); }
    for i in 0..100 { s.push(dvec2(0.0, 100.0 - i as f64)); }
    let fit = fit_cubics(&s, 0.1, true).unwrap();
    for corner in [dvec2(100.0, 0.0), dvec2(100.0, 100.0), dvec2(0.0, 100.0)] {
        assert!(fit.iter().any(|c| c.p0.distance(corner) <= 0.1));
    }
    assert_eq!(fit_cubics(&[DVec2::ONE, DVec2::ONE], 0.1, false), Err(GeomError::Degenerate { what: "too_few_points" }));
}

#[test]
fn simplification_drops_points_within_tolerance() {
    let zig: Vec<DVec2> = (0..=10).map(|i| dvec2(i as f64 * 10.0, if i % 2 == 0 { 0.0 } else { 0.05 })).collect();
    assert_eq!(simplify_polyline(&zig, 0.1, false), vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0)]);
    assert_eq!(simplify_polyline(&zig, 0.01, false).len(), 11);
}

#[test]
fn collinear_vias_reduce_to_none_within_tolerance() {
    let pts: Vec<DVec2> = (0..=6).map(|i| dvec2(i as f64 * 20.0, 0.0)).collect();
    assert!(reduce_spline_vias(&pts, None, None, ReduceTarget::Tolerance(0.01)).unwrap().is_empty());
}

#[test]
fn ratio_keeps_the_requested_share_of_vias() {
    let arc: Vec<DVec2> = (0..=11).map(|i| { let a = i as f64 * 0.25; dvec2(100.0 * a.cos(), 100.0 * a.sin()) }).collect();
    assert_eq!(reduce_spline_vias(&arc, None, None, ReduceTarget::Ratio(0.5)).unwrap().len(), 5);
    assert_eq!(reduce_spline_vias(&arc, None, None, ReduceTarget::Ratio(1.5)), Err(GeomError::InvalidParameter { what: "ratio" }));
}

#[test]
fn reducing_a_fitted_chain_keeps_shape_and_pinned_joints() {
    let fit = fit_cubics(&circle_samples(50.0, 400), 0.005, false).unwrap();
    let mut pinned = vec![false; fit.len() - 1];
    pinned[0] = true;
    let r = reduce_cubic_chain(&fit, &pinned, ReduceTarget::Tolerance(0.2)).unwrap();
    assert!(r.kept_joints.contains(&0));
    assert!(r.cubics.len() < fit.len());
    let reduced = Path::new(r.cubics.iter().copied().map(Curve::Cubic).collect(), false).unwrap();
    for c in &fit {
        for i in 0..=8 {
            assert!(reduced.closest(c.eval(i as f64 / 8.0)).distance <= 0.2 + 1e-6);
        }
    }
}

#[test]
fn a_square_with_a_square_hole_keeps_its_area() {
    let outer = vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0), dvec2(0.0, 100.0)];
    let hole = vec![dvec2(40.0, 40.0), dvec2(60.0, 40.0), dvec2(60.0, 60.0), dvec2(40.0, 60.0)];
    let t = triangulate(&[outer, hole]).unwrap();
    assert_eq!(t.triangles.len(), 8);
    assert_close(triangle_area_sum(&t), 9600.0, 1e-6);
}

#[test]
fn a_concave_outline_triangulates() {
    let l = vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 50.0), dvec2(50.0, 50.0), dvec2(50.0, 100.0), dvec2(0.0, 100.0)];
    assert_close(triangle_area_sum(&triangulate(&[l]).unwrap()), 7500.0, 1e-6);
}

#[test]
fn triangulate_refuses_a_self_intersecting_ring() {
    let eight = vec![dvec2(0.0, 0.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)];
    assert_eq!(triangulate(&[eight]).unwrap_err(), GeomError::Triangulation { reason: "self_intersecting" });
    let outer = vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0)];
    let far = vec![dvec2(50.0, 50.0), dvec2(60.0, 50.0), dvec2(60.0, 60.0)];
    assert_eq!(triangulate(&[outer, far]).unwrap_err(), GeomError::Triangulation { reason: "hole_outside" });
}

#[test]
fn collinear_and_repeated_vertices_are_tolerated() {
    let sq = vec![dvec2(0.0, 0.0), dvec2(50.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0), dvec2(0.0, 100.0)];
    assert_close(triangle_area_sum(&triangulate(&[sq]).unwrap()), 10000.0, 1e-6);
}
```

`triangle_area_sum(&Triangulation) -> f64` (absolute areas) is a documented helper in `crate::fixtures`.

```rust
#[test]
fn a_chain_with_the_wrong_pin_count_is_refused() {
    let fit = fit_cubics(&circle_samples(50.0, 100), 0.1, false).unwrap();
    assert_eq!(reduce_cubic_chain(&fit, &[], ReduceTarget::Ratio(0.5)).unwrap_err(), GeomError::OutOfRange { what: "parameter" });
    assert_eq!(reduce_cubic_chain(&[], &[], ReduceTarget::Ratio(0.5)).unwrap_err(), GeomError::Degenerate { what: "too_few_points" });
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-geom`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Algorithms:
  - `fit_cubics`: Schneider 1990, "An algorithm for automatically fitting digitized curves", Graphics Gems I: chord-length parameters, least-squares control lengths with fixed end tangents, up to 4 Newton reparameterisation passes, split at the point of largest error with a shared tangent.
  - `simplify_polyline`: Douglas and Peucker 1973, Canadian Cartographer 10(2).
  - Both reducers: greedy elimination in the order of least added deviation (Visvalingam and Whyatt 1993, Cartographic Journal 30(1)). The cost of removing a joint is the largest distance from 16 samples per original span of the affected range (taken from the original input, so error never accumulates) to the candidate result. A via removal re-evaluates `catmull_rom` over the remaining points; a cubic joint removal refits the merged span with one Schneider cubic keeping its outer end tangents.
  - `triangulate`: ear clipping with hole bridges (Eberly 2008, "Triangulation by Ear Clipping", Geometric Tools). Holes are bridged in order of their largest x. The crossing check runs before clipping, so a bad ring fails with a reason instead of producing overlapping triangles.
- [ ] **Step 4: Finish the geometry skill.** Add to `.claude/skills/seamwright-codebase-geom/SKILL.md`: the module list with each module's public items; the algorithm and source behind each non-obvious function (names only, from Steps 3 of Tasks 2-5); gotchas: conics for circles and ellipses, offsets do not remove loops, `reduce_*` measure against the original input, `triangulate` refuses crossing rings. Measure the file (under 20,000 characters).
- [ ] **Step 5: Run** `cargo test -p seamwright-geom` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-geom .claude/skills` then `git commit -m "Add curve fitting, point reduction and triangulation"`.

---

### Task 6: Engine addition: list values, list fields and the document revision

Polygon vertices and freehand samples must be command parameters so their commands run without a tool, and the canvas must know cheaply when to rebuild its scene.

**Files:**
- Modify: the `seamwright-doc` files holding `Value`, `ParamType`, `SchemaError` and the native value codec (find them through `.claude/skills/seamwright-codebase-doc/SKILL.md`), `src/seamwright-doc/src/document.rs` and its tests, `src/seamwright-ui/src/editors.rs`, `src/seamwright-ui/src/editors/tests.rs`, every exhaustive `match` on `Value` or `ParamType` in `seamwright-cmd` and `seamwright-ui`, `src/seamwright-ui/src/strings.rs` (one `Text` variant), `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, then the files above.

**Interfaces:**
- Consumes: the m1b `Value`, `ParamType`, `ParamDef::check`, `SchemaError`, native codec, `Document`, `Editor`; the m1c `param_field`, `FieldValue`, `EditorEnv`, `ParamEdit`, `DisplayUnits`.
- Produces:
  - `Value::List(Vec<Value>)`; `Value::type_name` gives `"list"`.
  - `ParamType::List { item: Box<ParamType>, min_len: usize, max_len: usize }`. `ParamSchema::new` refuses an item type other than `Bool`, `Int`, `Number`, `Choice` or `Point` with `InvalidDefinition { reason: "invalid_list_item" }`, and `min_len > max_len` with `inverted_range`. `ParamDef::check` checks each item against `item` under the parameter's own name and gives `SchemaError::ListLength { name, min, max, found }` for a length outside `[min_len, max_len]`. A `Number` item's unit is the item type's unit, so `ParamDef::unit` of a list of lengths is `Millimetre`.
  - Native JSON for a list is `{"list": [<item>, ...]}` with each item in the existing value encoding.
  - `Document::revision(&self) -> u64`: starts at 0 for `Document::new` and for a loaded document; increases by 1 for every applied insert, set or remove, including those applied by undo, redo and `cancel_gesture`; a failed `Editor::edit` leaves it as it was before the edit; it is not part of `content()`; `Clone` keeps it.
  - `param_field` for a `List` parameter: a single-line text field. Items are separated by `;`. A point item is two numbers separated by spaces; numbers use the display unit of the item's unit; a choice item is its option id; a bool is `true` or `false`. An empty text is an empty list. The field shows `Text::FieldListHint` as hover text. Text that does not parse, or a list that fails `ParamDef::check`, shows the field in the error colour and returns `None`.
  - `Text::FieldListHint => "field.list_hint"`, English "Separate items with semicolons. A point is two numbers: x y."

- [ ] **Step 1: Write the failing tests.** In the doc schema tests:

```rust
#[test]
fn list_params_check_each_item_and_the_length() {
    let def = ParamDef { name: pn("vertices"), label: "Vertices".into(), ty: ParamType::List { item: Box::new(ParamType::Point), min_len: 3, max_len: 10 }, default: None };
    let tri = Value::List(vec![Value::Point(DVec2::ZERO), Value::Point(DVec2::X), Value::Point(DVec2::Y)]);
    assert_eq!(def.check(&tri), Ok(()));
    assert_eq!(def.check(&Value::List(vec![Value::Point(DVec2::ZERO)])), Err(SchemaError::ListLength { name: pn("vertices"), min: 3, max: 10, found: 1 }));
    assert!(matches!(def.check(&Value::List(vec![Value::Point(DVec2::ZERO), Value::Bool(true), Value::Point(DVec2::Y)])), Err(SchemaError::TypeMismatch { .. })));
    assert!(matches!(def.check(&Value::List(vec![Value::Point(dvec2(f64::NAN, 0.0)); 3])), Err(SchemaError::NotFinite { .. })));
    assert_eq!(Value::List(vec![]).type_name(), "list");
}

#[test]
fn list_definitions_refuse_nested_or_reference_items() {
    for item in [ParamType::List { item: Box::new(ParamType::Bool), min_len: 0, max_len: 1 }, ParamType::Ref { kinds: vec![], optional: true }, ParamType::Text { multiline: false, max_chars: 4 }] {
        let def = ParamDef { name: pn("l"), label: "L".into(), ty: ParamType::List { item: Box::new(item), min_len: 0, max_len: 4 }, default: None };
        assert_eq!(ParamSchema::new(vec![def]).unwrap_err(), SchemaError::InvalidDefinition { name: pn("l"), reason: "invalid_list_item" });
    }
}
```

In the native round-trip tests, `list_values_round_trip_through_the_native_format`: a kind with a `List<Point>` parameter saved and read back gives equal `content()`, and the stored JSON for that value is `{"list": [...]}`. In the document tests:

```rust
#[test]
fn the_revision_counts_applied_operations_and_ignores_failed_edits() {
    let mut ed = pad_editor();
    let r0 = ed.document().revision();
    let id = ed.edit(&label(), None, |tx| tx.insert(&pad_kind(), ParamValues::new())).unwrap();
    assert_eq!(ed.document().revision(), r0 + 1);
    let failed: Result<(), EditError> = ed.edit(&label(), None, |tx| { tx.set(id, &pn("width"), Value::mm(2.0))?; Err(EditError::UnknownObject(id)) });
    assert!(failed.is_err());
    assert_eq!(ed.document().revision(), r0 + 1);
    ed.undo().unwrap();
    assert_eq!(ed.document().revision(), r0 + 2);
    let before = ed.document().clone();
    assert_eq!(before.revision(), ed.document().revision());
}
```

`pad_editor`, `pad_kind`, `label` and `pn` are the existing doc test fixtures (use the names they have; add documented ones if missing). In `src/seamwright-ui/src/editors/tests.rs`:

```rust
#[test]
fn a_list_field_parses_points_in_display_units() {
    let def = list_def(ParamType::Point);
    let units = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
    let change = type_into_field(&def, &FieldValue::Single(Value::List(vec![])), &units, "1 2; 3 4");
    assert_eq!(change.map(|c| c.edit), Some(ParamEdit::Set(Value::List(vec![Value::Point(dvec2(10.0, 20.0)), Value::Point(dvec2(30.0, 40.0))]))));
}

#[test]
fn a_malformed_list_writes_nothing() {
    let def = list_def(ParamType::Point);
    for text in ["1 2; 3", "1 2;; 3 4", "a b"] {
        assert_eq!(type_into_field(&def, &FieldValue::Single(Value::List(vec![])), &DisplayUnits::default(), text), None, "{text}");
    }
}
```

`list_def(item) -> ParamDef` and `type_into_field(def, value, units, text) -> Option<ParamChange>` are documented helpers (the second draws `param_field` in a kittest harness, types the text, presses Enter and returns the last change).

- [ ] **Step 2: Run** `cargo test -p seamwright-doc -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Update every exhaustive match the compiler reports in all crates: a list shows read-only as its formatted text wherever a field cannot edit it (for example a mixed multi-selection, which shows `FieldValue::Mixed(..)`).
- [ ] **Step 4: Update the skills.** In `seamwright-codebase-doc`: list values and their item restriction (no references, so a fragment's reference closure never looks inside lists), and the revision rule. In `seamwright-codebase-ui`: list fields.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add list values, list fields and a document revision counter"`.

---

### Task 7: Engine and Shell addition: pointer and back tool input, command selection, gesture cancel

Drawing tools need whole pointer gestures with modifiers, a way to take back the last point, and a creation command must select what it made. A cancelled drag must restore the document exactly, with no redo entry left behind.

**Files:**
- Modify: the `seamwright-cmd` files holding `PickKind`, `ToolInput`, `CommandContext`, `Session` and their tests; the `seamwright-doc` file holding `Editor` and its tests; `src/seamwright-cmd/src/fixtures.rs` (a test tool); `src/seamwright-ui/src/tool_bar.rs`, `src/seamwright-ui/src/tool_bar/tests.rs`, `src/seamwright-ui/src/shortcuts.rs`, `src/seamwright-ui/src/fixtures.rs` (a `PadMod` tool), `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, then the files above.

**Interfaces:**
- Consumes: m1b `Tool`, `ToolDef`, `Session::tool_input`, `Editor`, `GestureId`, `Modifiers`; m1c `Selection`, `Session::set_selection`, the status-bar prompt in `tool_bar.rs`, the shortcut dispatcher.
- Produces:
  - `PickKind::Pointer { stream: bool, anchor: Option<DVec2> }`: the tool takes one complete pointer gesture. `stream` asks for every sampled position of a drag; `anchor` (mm) is the point an interface constrains angles against when Shift is held. `PickKind::Back`: the tool accepts "take back the last step".
  - `ToolInput::Pointer(PointerInput)` and `ToolInput::Back`. `PointerInput { pub press: DVec2, pub release: DVec2, pub samples: Vec<DVec2>, pub dragged: bool, pub modifiers: Modifiers, pub tolerance: f64 }`: positions in mm; `samples` is empty unless the prompt asked for `stream`, and then holds every sampled position from press to release inclusive; `dragged` is false for a click; `tolerance` is the interface's pick distance in mm at the current zoom. `PointerInput::click(at: DVec2, tolerance: f64) -> PointerInput` builds a click with no modifiers.
  - A tool whose prompt does not accept the input's kind gets `ToolError::UnexpectedInput` from `Session::tool_input`, as for the existing kinds.
  - `CommandContext::set_selection(&mut self, selection: Selection)`: the active document's selection after the run (applied before the run's pruning of removed ids, ignored when the run fails).
  - `Editor::cancel_gesture(&mut self, gesture: GestureId) -> Result<bool, EditError>`: when the newest undo entry was recorded under `gesture`, revert it and drop it without a redo entry, returning true; otherwise change nothing and return false. `Session::cancel_gesture(&mut self, gesture: GestureId) -> bool` does this for the active document and drops removed ids from its selection.
  - Shell: when the active tool's prompt accepts `PickKind::Back`, the status-bar prompt shows a button `Text::PromptBack` and the Backspace key (outside text fields) sends `ToolInput::Back`. A `PickKind::Pointer` pick shows only the prompt message.
  - `Text::PromptBack => "prompt.back"`, English "Undo last point".

- [ ] **Step 1: Write the failing tests.** In `seamwright-cmd` session tests, with a documented fixture tool `geo.trace` in `fixtures.rs` (prompt accepts `Pointer { stream: true, anchor: None }`, `Back` and `Confirm`; keeps a list of received release points, `Back` drops the last one, `Confirm` finishes `geo.add_marker` at the last point):

```rust
#[test]
fn pointer_and_back_inputs_reach_the_tool() {
    let mut s = geo_session();
    s.start_tool(&tool("geo.trace"), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Pointer(PointerInput::click(dvec2(1.0, 2.0), 0.5))).unwrap();
    s.tool_input(ToolInput::Pointer(PointerInput::click(dvec2(3.0, 4.0), 0.5))).unwrap();
    s.tool_input(ToolInput::Back).unwrap();
    assert_eq!(s.tool_input(ToolInput::Confirm).unwrap(), ToolProgress::Finished);
    assert_eq!(marker_positions(&s), vec![dvec2(1.0, 2.0)]);
}

#[test]
fn a_command_can_set_the_selection() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_marker_and_select"), &ParamValues::new(), None).unwrap();
    let doc = s.active_document().unwrap();
    assert_eq!(doc.selection().ids(), &[first_object(&s)]);
}

#[test]
fn cancel_gesture_restores_and_leaves_no_redo() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_marker"), &ParamValues::new(), None).unwrap();
    let before = s.active_document().unwrap().editor().document().clone();
    let g = GestureId::fresh();
    for x in 1..=50 {
        s.run(&cmd("geo.move_marker"), &[(pn("x"), Value::mm(x as f64))].into(), Some(g)).unwrap();
    }
    assert!(s.cancel_gesture(g));
    let ed = s.active_document().unwrap().editor();
    assert_eq!(ed.document().content(), before.content());
    assert_eq!(ed.history().redo_len(), 0);
    assert!(!s.cancel_gesture(g));
}
```

Add documented fixture commands `geo.add_marker_and_select` (adds a marker and selects it through `set_selection`) and `geo.move_marker` (sets the first marker's `x`, mm) if the fixtures lack them. In the doc editor tests, `cancel_gesture_ignores_other_gestures`: after an edit under gesture A followed by an edit with no gesture, `cancel_gesture(A)` returns `Ok(false)` and changes nothing. In `src/seamwright-ui/src/tool_bar/tests.rs`, with a documented `PadMod` tool `pad.trace` (label "Trace", accepting `Pointer`, `Back` and `Confirm`):

```rust
#[test]
fn backspace_sends_back_when_the_prompt_accepts_it() {
    let mut shell = Shell::start();
    shell.start_tool("pad.trace");
    shell.send_tool_input(ToolInput::Pointer(PointerInput::click(dvec2(1.0, 1.0), 0.5)));
    shell.send_tool_input(ToolInput::Pointer(PointerInput::click(dvec2(2.0, 2.0), 0.5)));
    assert!(shell.has("Undo last point"));
    shell.press("Backspace");
    assert_eq!(pad_trace_points(&shell), vec![dvec2(1.0, 1.0)]);
}
```

`Shell::start_tool(&mut self, tool: &str)`, `Shell::send_tool_input(&mut self, input: ToolInput)` and `pad_trace_points(&Shell) -> Vec<DVec2>` are documented fixtures (add them when the m1c `Shell` lacks them).

- [ ] **Step 2: Run** `cargo test -p seamwright-doc -p seamwright-cmd -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Update every exhaustive match on `PickKind` and `ToolInput` the compiler reports.
- [ ] **Step 4: Update the skills.** `seamwright-codebase-cmd`: pointer gestures, back, command selection, gesture cancel. `seamwright-codebase-ui`: the back action and Backspace.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add pointer and back tool input, command selection and gesture cancel"`.

---

### Task 8: Pattern kinds, typed views and segment shapes

**Files:**
- Create: `src/seamwright-doc/src/pattern/{mod.rs, kinds.rs, views.rs, error.rs}`, `src/seamwright-doc/src/pattern/{kinds,views,error}/tests.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Modify: `src/seamwright-doc/Cargo.toml` (add `seamwright-geom`), `src/seamwright-doc/src/lib.rs` (`pub mod pattern;`), `src/seamwright-doc/src/fixtures.rs`, `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-core/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-core/SKILL.md` (`## Creating a domain skill`), `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-geom/SKILL.md`, `src/seamwright-doc/src/lib.rs`.

**Interfaces:**
- Consumes: `seamwright_geom::{Curve, LineSeg, Conic, CubicBez, catmull_rom, GeomError}`; `seamwright_doc::{KindSchema, KindId, ParamDef, ParamType, ParamSchema, Value, Unit, ChoiceOption, Object, ObjectId, Message, ParamName}`.
- Produces: the pattern model items of the Public interface summary except `PatternGeometry` and its parts.
  - `kind_schemas()` returns these kinds (label in quotes; every `locked` is `Bool`, default false, label "Locked"):

| Kind | Parameter | Type | Default |
|---|---|---|---|
| `pattern.point` "Point" | `at` "Position" | `Point` | origin |
| | `smooth` | `Bool` | false |
| `pattern.segment` "Segment" | `start`, `end` | `Ref { kinds: [pattern.point], optional: false }` | none (required) |
| | `shape` | `Choice` `line`, `bezier`, `conic`, `spline` | `line` |
| | `handle_start`, `handle_end` | `Point` (offset from its end point, mm) | origin |
| | `weight` | `Number { unit: Dimensionless, min: 1e-6, max: 1e3 }` | 1 |
| | `via` "Curve points" | `RefList { kinds: [pattern.point] }` | empty |
| `pattern.contour` "Contour" | `segments` | `RefList { kinds: [pattern.segment] }` | empty |
| | `closed` | `Bool` | true |
| | `role` | `Choice` `outline`, `internal`, `hole` | `outline` |
| `pattern.piece` "Piece" | `name` | `Text { multiline: false, max_chars: 64 }` | `""` |
| | `outline` | `Ref { kinds: [pattern.contour], optional: false }` | none (required) |
| | `internals` "Internal shapes" | `RefList { kinds: [pattern.contour] }` | empty |
| `pattern.guide` "Guide" | `origin` | `Point` | origin |
| | `angle` | `Number { unit: Radian, min: 0, max: π }` | 0 |

  - Segment meaning: `line` ignores handles; `bezier` is `Cubic(start, start + handle_start, end + handle_end, end)`; `conic` is `Conic(start, start + handle_start, end, weight)`; `spline` is `catmull_rom([start, vias…, end], handle_start, handle_end)` where a zero handle means automatic.
  - `segment_curves` returns `GeomError` from the geometry constructors unchanged (for example `Degenerate { what: "zero_length" }` for a line whose ends coincide).
  - `PatternError` variants (key in brackets is `pattern.error_<key>`):
    - `WrongKind { object: ObjectId, expected: &'static str }` [wrong_kind] (`point`, `segment`, `contour`, `piece`, `guide`); `MissingObject(ObjectId)` [missing_object]; `BadValue { object: ObjectId, param: &'static str }` [bad_value];
    - `BrokenChain { contour: ObjectId, index: usize }` [broken_chain]; `EmptyContour(ObjectId)` [empty_contour]; `OpenOutline(ObjectId)` [open_outline]; `NotAnOutline(ObjectId)` [not_an_outline]; `OwnedTwice(ObjectId)` [owned_twice]; `OpenHole(ObjectId)` [open_hole]; `OutsideOutline(ObjectId)` [outside_outline];
    - `Geometry { object: ObjectId, error: GeomError }` [geometry]; `TooFewPoints { needed: usize, found: usize }` [too_few_points]; `ListLengthMismatch { param: &'static str }` [list_length_mismatch];
    - `Locked(ObjectId)` [locked]; `NothingSelected` [nothing_selected]; `NoPiece` [no_piece]; `NoIntersection` [no_intersection]; `OutOfRange { what: &'static str }` [out_of_range]; `ConvertFirst(ObjectId)` [convert_first]; `NotCurved(ObjectId)` [not_curved]; `SpiralOverlap` [spiral_overlap]; `NotOnContour(ObjectId)` [not_on_contour]; `WouldDegenerate(ObjectId)` [would_degenerate]; `ClipboardEmpty` [clipboard_empty].
  - `PatternError::message` builds `Message::new(pattern.error_<key>)` with arguments named after the variant's fields: an `ObjectId` as `Value::Ref(Some(id))`, a `usize` as `Value::Int`, a `&'static str` as `Value::Text`, and a `GeomError` as its `Display` text in `Value::Text` under the name `detail`.
  - `ERROR_KEYS: &[&str]`: every key above (without the `pattern.` prefix), in variant order.
  - `PatternError::english(key: &str) -> Option<&'static str>`: the English text for each key, for `MessageDef` registration (for example `error_locked` → "This object is locked.", `error_nothing_selected` → "Select something first.", `error_spiral_overlap` → "The strip width must be smaller than the spacing between turns."). Write one plain sentence per key.
  - `crate::fixtures` (test-only): `pattern_catalog() -> Arc<Catalog>` (section `pattern` version 1 plus `kind_schemas()`), `insert_point(tx, at: DVec2) -> ObjectId`, `insert_line(tx, a: ObjectId, b: ObjectId) -> ObjectId`, `insert_rect_piece(tx, min: DVec2, size: DVec2, name: &str) -> ObjectId` (four line segments, counter-clockwise from `min`).

- [ ] **Step 1: Write the skill.** Create `.claude/skills/seamwright-codebase-pattern/SKILL.md` by the core skill's procedure.
  - Frontmatter `name: seamwright-codebase-pattern`; `description`: load before reading, planning, implementing or reviewing code under `src/seamwright-doc/src/pattern/`, `src/seamwright-cmd/src/builtin/pattern/` or `src/seamwright-ui/src/canvas/`, or any code that creates, edits, selects or draws pattern pieces.
  - **Seams:** the five kinds; typed views; `segment_curves`.
  - **Invariants:** one object per point, segment, contour and piece; each owned once; handles are offsets from their own end points; y up, mm.
  - **Gotchas:** spline handles of zero mean automatic; `PatternError` keys are message keys prefixed `error_`, which never collide with command ids.
  - Add `"src/seamwright-doc/src/pattern/"`, `"src/seamwright-cmd/src/builtin/pattern/"` and `"src/seamwright-ui/src/canvas/"`, each mapped to `seamwright-codebase-pattern`, to `skill-map.json`; add a row for the pattern domain to the core skill's crate map naming those three directories.
- [ ] **Step 2: Write the failing tests:**

```rust
#[test]
fn the_kind_schemas_register_in_a_catalog() {
    let cat = pattern_catalog();
    let k = PatternKinds::new();
    for id in [&k.point, &k.segment, &k.contour, &k.piece, &k.guide] {
        assert!(cat.kind(id).is_some(), "{id}");
    }
    assert_eq!(cat.kind(&k.segment).unwrap().params.get(&pn("weight")).unwrap().default, Some(Value::number(1.0)));
}

#[test]
fn views_read_objects_and_refuse_wrong_kinds() {
    let mut ed = Editor::new(pattern_catalog());
    let (p, piece) = ed.edit(&label(), None, |tx| {
        let p = insert_point(tx, dvec2(3.0, 4.0));
        Ok::<_, EditError>((p, insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 5.0), "Back")))
    }).unwrap();
    let doc = ed.document();
    let pv = PointView::read(doc.object(p).unwrap()).unwrap();
    assert_eq!((pv.at, pv.smooth, pv.locked), (dvec2(3.0, 4.0), false, false));
    assert_eq!(PieceView::read(doc.object(piece).unwrap()).unwrap().name, "Back");
    assert_eq!(SegmentView::read(doc.object(p).unwrap()).unwrap_err(), PatternError::WrongKind { object: p, expected: "segment" });
}

#[test]
fn segment_shapes_evaluate_to_exact_curves() {
    let mut seg = segment_view(SegmentShape::Bezier);
    seg.handle_start = dvec2(0.0, 100.0);
    seg.handle_end = dvec2(0.0, 100.0);
    let c = segment_curves(&seg, dvec2(0.0, 0.0), dvec2(100.0, 0.0), &[]).unwrap();
    assert_close(c[0].length(), 200.0, 1e-9);
    seg.shape = SegmentShape::Conic;
    seg.handle_start = dvec2(0.0, 100.0);
    seg.weight = std::f64::consts::FRAC_1_SQRT_2;
    let q = segment_curves(&seg, dvec2(100.0, 0.0), dvec2(0.0, 100.0), &[]).unwrap();
    assert_close(q[0].length(), 157.07963267948966, 1e-6);
    seg.shape = SegmentShape::Spline;
    seg.handle_start = DVec2::ZERO;
    seg.handle_end = DVec2::ZERO;
    let s = segment_curves(&seg, dvec2(0.0, 0.0), dvec2(100.0, 0.0), &[dvec2(50.0, 30.0)]).unwrap();
    assert_eq!(s.len(), 2);
    assert_point_close(s[0].end(), dvec2(50.0, 30.0), 0.0);
}

#[test]
fn a_degenerate_segment_is_a_typed_error() {
    let seg = segment_view(SegmentShape::Line);
    assert_eq!(segment_curves(&seg, DVec2::ONE, DVec2::ONE, &[]).unwrap_err(), GeomError::Degenerate { what: "zero_length" });
}

#[test]
fn pattern_error_messages_use_stable_keys() {
    let id = ObjectId::from_raw(7).unwrap();
    let m = PatternError::Locked(id).message();
    assert_eq!(m.key().to_string(), "pattern.error_locked");
    assert_eq!(m.args().get(&pn("object")), Some(&Value::Ref(Some(id))));
    assert_eq!(PatternError::TooFewPoints { needed: 3, found: 2 }.message().args().get(&pn("needed")), Some(&Value::Int(3)));
    assert!(PatternError::english("error_locked").is_some());
}
```

A tuple variant's single `ObjectId` field is named `object` in the message arguments. `segment_view(shape) -> SegmentView` (ids 1 and 2 for start and end, other fields at their defaults) and `assert_close`/`assert_point_close` are documented helpers in the module's tests or `crate::fixtures`. Also test `every_error_key_has_english_text`: every entry of `ERROR_KEYS` has `PatternError::english` text, the entries are distinct, and `key()` of one value of each variant is in `ERROR_KEYS`.

- [ ] **Step 3: Run** `cargo test -p seamwright-doc pattern`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** to the Interfaces block.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-doc .claude/skills Cargo.lock` then `git commit -m "Add the pattern kinds, typed views and segment shapes"`.

---

### Task 9: Assembled pattern geometry, ownership and validation

**Files:**
- Create: `src/seamwright-doc/src/pattern/geometry.rs`, `src/seamwright-doc/src/pattern/geometry/tests.rs`
- Modify: `src/seamwright-doc/src/pattern/mod.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-doc/src/pattern/{kinds.rs, views.rs, error.rs}`, `src/seamwright-doc/src/fixtures.rs`.

**Interfaces:**
- Consumes: Task 8; `seamwright_geom::{Path, Aabb, Curve}`.
- Produces: `PatternGeometry`, `PieceGeom`, `ContourGeom`, `EdgeGeom`, `Owner`, `Severity`, `PatternIssue` as in the Public interface summary, with these rules:
  - `build` reads every `pattern.piece` in ascending id order. For each piece it reads the outline contour, then each internal contour, then their segments and points.
  - A contour's segments must chain: segment `i`'s `end` is segment `i + 1`'s `start` (same point id); for a closed contour the last segment's `end` is the first segment's `start`. A violation gives `BrokenChain { contour, index: i }`.
  - Piece-level `Error` issues (the piece is left out of `pieces()`): `MissingObject` or `WrongKind` for the outline or any of its segments or points; `BrokenChain`, `EmptyContour`, `OpenOutline`, `NotAnOutline` (the outline's role is not `outline`), `Geometry` (a segment that fails `segment_curves`, or curves that fail `Path::new`) on the outline; `OwnedTwice` for any object of the outline already claimed by an earlier piece or contour.
  - Contour-level `Error` issues (that contour is left out of `internals`): the same reference, chain, emptiness and geometry checks on an internal contour, plus `OpenHole` for an open contour with role `hole`, `BadValue { object: contour, param: "role" }` for an internal contour whose role is `outline`, and `OwnedTwice` for any object of an internal contour already claimed by an earlier piece or contour (the piece is kept and `issues_for(piece)` returns the issue).
  - `Warning` issue (the contour is kept): `OutsideOutline` for an internal or hole contour that has a point outside the closed outline (flattened at 0.01 mm, a point within 0.01 mm of the outline counts as on it).
  - Owners: each point, segment and contour of a kept piece maps to `Owner { piece, contour, segment }` (`segment` set for vias and for segments themselves; `contour: None` only for the piece itself). A vertex point's `segment` is `None`. The piece id maps to `Owner { piece, contour: None, segment: None }`.
  - `EdgeGeom::curves` indexes the contour `path`'s curves produced by that segment; `length` is their exact total.
  - `bounds()` is the union of kept pieces' bounds, `None` when there are none. Guides are read from every `pattern.guide` object.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn a_rectangle_piece_assembles_with_owners_and_bounds() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, dvec2(10.0, 20.0), dvec2(100.0, 50.0), "Front"));
    let g = PatternGeometry::build(&doc);
    assert!(g.issues().is_empty());
    let p = g.piece(piece).unwrap();
    assert_eq!(p.outline.edges.len(), 4);
    assert_close(p.outline.path.length(), 300.0, 1e-9);
    assert_point_close(p.bounds.min, dvec2(10.0, 20.0), 0.0);
    let v = p.outline.vertices();
    assert_eq!(v.len(), 4);
    assert_eq!(g.owner(v[0]), Some(Owner { piece, contour: Some(p.outline.id), segment: None }));
    let e = &p.outline.edges[1];
    assert_eq!(g.edge(e.segment).unwrap().start, v[1]);
    assert_close(e.length, 50.0, 1e-12);
    assert_eq!(g.point(v[2]), Some(dvec2(110.0, 70.0)));
}

#[test]
fn broken_pieces_are_skipped_and_reported() {
    let (doc, good, bad) = doc_with2(|tx| {
        let good = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "Good");
        let bad = insert_rect_piece(tx, dvec2(50.0, 0.0), dvec2(10.0, 10.0), "Bad");
        let outline = outline_of(tx, bad);
        let segs = segments_of(tx, outline);
        tx.set(outline, &pn("segments"), Value::RefList(vec![segs[0], segs[2], segs[1], segs[3]])).unwrap();
        (good, bad)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(good).is_some());
    assert!(g.piece(bad).is_none());
    let issues: Vec<_> = g.issues_for(bad).collect();
    assert!(matches!(issues[0].error, PatternError::BrokenChain { index: 0, .. }));
    assert_eq!(issues[0].severity, Severity::Error);
}

#[test]
fn dangling_references_and_open_outlines_are_errors() {
    let (doc, a, b) = doc_with2(|tx| {
        let a = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "A");
        let b = insert_rect_piece(tx, dvec2(20.0, 0.0), dvec2(10.0, 10.0), "B");
        let pa = outline_of(tx, a);
        let first_point = first_vertex(tx, pa);
        tx.remove(first_point).unwrap();
        let pb = outline_of(tx, b);
        tx.set(pb, &pn("closed"), Value::Bool(false)).unwrap();
        (a, b)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.pieces().is_empty());
    assert!(g.issues_for(a).any(|i| matches!(i.error, PatternError::MissingObject(_))));
    assert!(g.issues_for(b).any(|i| matches!(i.error, PatternError::OpenOutline(_))));
}

#[test]
fn objects_owned_twice_are_reported() {
    let (doc, first, second) = doc_with2(|tx| {
        let first = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0), "A");
        let outline = outline_of(tx, first);
        let second = tx.insert(&PatternKinds::new().piece, [(pn("outline"), Value::Ref(Some(outline)))].into()).unwrap();
        (first, second)
    });
    let g = PatternGeometry::build(&doc);
    assert!(g.piece(first).is_some());
    assert!(g.issues_for(second).any(|i| matches!(i.error, PatternError::OwnedTwice(_))));
}

#[test]
fn holes_must_be_closed_and_shapes_outside_warn() {
    let (doc, piece, open_hole, outside) = doc_with3(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "P");
        let open_hole = insert_internal_rect(tx, piece, dvec2(10.0, 10.0), dvec2(10.0, 10.0), "hole");
        tx.set(open_hole, &pn("closed"), Value::Bool(false)).unwrap();
        let outside = insert_internal_rect(tx, piece, dvec2(90.0, 90.0), dvec2(30.0, 30.0), "internal");
        (piece, open_hole, outside)
    });
    let g = PatternGeometry::build(&doc);
    let p = g.piece(piece).unwrap();
    assert_eq!(p.internals.iter().map(|c| c.id).collect::<Vec<_>>(), vec![outside]);
    assert!(g.issues().iter().any(|i| i.object == open_hole && i.error == PatternError::OpenHole(open_hole) && i.severity == Severity::Error));
    assert!(g.issues().iter().any(|i| i.object == outside && i.severity == Severity::Warning));
}
```

The documented helpers `doc_with`, `doc_with2`, `doc_with3` (run one edit on a fresh `Editor::new(pattern_catalog())` and return its document with the closure's ids), `outline_of(tx, piece) -> ObjectId`, `segments_of(tx, contour) -> Vec<ObjectId>`, `first_vertex(tx, contour) -> ObjectId` and `insert_internal_rect(tx, piece, min, size, role: &str) -> ObjectId` (appends to the piece's `internals`) live in `geometry/tests.rs` or `crate::fixtures`. An issue's `object` is the piece for piece-level issues and the contour for contour-level issues; `issues_for(piece)` yields both kinds for that piece.

- [ ] **Step 2: Run** `cargo test -p seamwright-doc pattern`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Update the pattern skill.** Add the lenient-build rule, issue severities, the ownership index, and the gotcha that internals outside the outline are warnings, not errors.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-doc .claude/skills` then `git commit -m "Assemble pattern geometry with ownership and validation"`.

---

### Task 10: Shell addition: an exit harness that grows with the registry

The m1c exit tests need one case per listed command and bind spare shortcuts from 26 fixed chords indexed by case number. This milestone adds about a hundred commands. This task makes the harness scale before any pattern command exists.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/exit_cases/{mod.rs, shell.rs, pattern.rs, canvas.rs}`
- Modify: `src/seamwright-ui/src/app/tests/exit.rs`, `src/seamwright-ui/src/app/tests/mod.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings/tests.rs`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md`, `src/seamwright-ui/src/app/tests/exit.rs`, `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/strings/tests.rs`, `src/seamwright-ui/src/dock.rs` (`assemble_registry`).

**Interfaces:**
- Consumes: the m1c exit harness (`Case`, `Before`, `cases()`, `answer_if_prompted`, `palette_label`, `Shell::menu_path`, `Shell::answer_prompt`), `Keymap`, `KeyChord`, `Key`, `Modifiers`, `assemble_registry(extra: &[&dyn Mod], bus: &ShellBus)`.
- Produces (all test-only, documented):
  - `Case::new(command: &str) -> Case` with builders `setup(self, f: fn(&mut Shell, &FakeDialogs)) -> Case`, `values(self, v: &'static [(&'static str, &'static str)]) -> Case` (label, typed text, for the parameter prompt), `check(self, f: fn(&Shell, &Before) -> bool) -> Case`. Default setup does nothing; default values are empty; default check is `|_, _| true`, which no row may keep. `answer_if_prompted` answers with the case's values.
  - `exit_cases::cases() -> Vec<Case>`: `shell::cases()` (every m1c row, rewritten as builders), then `pattern::cases()` and `canvas::cases()` (both empty here; later tasks add rows).
  - `spare_chords(keymap: &Keymap, needed: usize) -> Vec<KeyChord>`: chords built from `Key` values, never text, in this order: modifier sets Mod+Alt+Shift, Mod+Alt, Alt+Shift, Alt; keys `A` to `Z`, `Num0` to `Num9`, `Function(13)` to `Function(24)`; skipping every chord `keymap.lookup` already binds; at most `needed` chords.
  - `every_command_runs_from_a_shortcut` binds spare chord `k` to the `k`-th case whose command has no chord, counting only those cases.
  - The strings tests `every_builtin_registry_name_has_a_key_in_every_table` and `the_english_table_has_no_unused_keys` read their registry from `assemble_registry(&[], &ShellBus::default())`, the registry the application runs.

- [ ] **Step 1: Write the failing test** in `exit.rs`:

```rust
#[test]
fn the_spare_chord_pool_covers_every_unbound_command() {
    let (shell, _) = Shell::start_with_dialogs();
    let keymap = shell.app().session().keymap();
    let unbound = cases().iter().filter(|c| keymap.chords_for(&Action::Command(CommandId::parse(&c.command).unwrap())).is_empty()).count();
    let pool = spare_chords(keymap, unbound);
    assert_eq!(pool.len(), unbound);
    assert!(pool.iter().all(|c| keymap.lookup(c).is_none()));
    assert!(spare_chords(keymap, 10_000).len() >= 150);
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-ui exit`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Move the m1c rows into `exit_cases/shell.rs` without changing what each checks.
- [ ] **Step 4: Update** `seamwright-codebase-ui`: the case tables, the rule that every new listed command adds a row, and the spare chord pool.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-ui .claude/skills` then `git commit -m "Scale the exit harness and string checks to the full registry"`.

---
### Task 11: Pattern mod, contour helpers, and rectangle, ellipse and circle pieces with replication

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs, create.rs}`, `src/seamwright-cmd/src/builtin/pattern/ops/tests.rs`, `src/seamwright-cmd/src/builtin/pattern/create/tests/{mod.rs, shapes.rs}`
- Modify: `src/seamwright-cmd/src/builtin/mod.rs` (module, `PatternMod` in `builtin_mods()`), `src/seamwright-cmd/Cargo.toml` (only if `seamwright-geom` is missing), `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`, `src/seamwright-cmd/src/builtin/mod.rs`, `src/seamwright-cmd/src/builtin/document.rs` (an existing built-in mod), `src/seamwright-doc/src/pattern/mod.rs`.

**Interfaces:**
- Consumes: Tasks 2-9 (`ellipse`, `CircleArc`, `Path`, `Curve`, `PatternGeometry`, `kind_schemas`, `PatternError`, `ERROR_KEYS`, `PatternError::english`); m1b `Mod`, `Registrar`, `CommandDef`, `CommandContext::edit_active`, `ParamSchema`; Task 7 `CommandContext::set_selection`.
- Produces:
  - `PatternMod` registers section `pattern` version 1, every kind from `kind_schemas()`, one `MessageDef` per entry of `ERROR_KEYS` (key `pattern.<entry>`, English from `PatternError::english`), and the commands below.
  - The `ops` items of the Public interface summary:
    - `ContourDesc::from_curves` maps `Line` to `EdgeDesc::Line`, `Conic` to `EdgeDesc::Conic { control: p1 − p0, weight: w }`, `Cubic` to `EdgeDesc::Bezier { handle_start: p1 − p0, handle_end: p2 − p3 }`. A node is `smooth` when the tangents of the curves meeting there differ by at most `ANGLE_TOLERANCE`. For a closed contour the last curve's end is the first node.
    - `insert_contour` inserts one point per node and per spline via, one segment per edge (an open contour of `n` nodes has `n − 1` edges; the last node's edge is ignored), then the contour. `insert_piece` inserts the outline (role forced to `outline`, closed), each internal, then the piece. Neither validates; callers call `check_pieces` last.
    - `read_contour` and `read_piece` are their inverses: inserting `read_piece(doc, id)` gives a piece whose `PatternGeometry` equals the original's up to object ids.
    - `check_pieces` builds `PatternGeometry` and returns `CommandError::Failed(PatternError::... .message())` for the first `Error` issue of any listed piece; a listed piece missing from the geometry with no issue gives `MissingObject`.
    - `extent_along(path, angle)` is the exact width of `path` measured along the unit direction at `angle` (the `x` extent of `path` rotated by `−angle`, from exact curve bounds). `replica_offsets(extent, count, interval, angle)` returns `count` offsets, offset `k` being `k × (extent + interval) × (cos angle, sin angle)`.
  - Commands (every parameter in mm unless stated; `count` is `Int { min: 1, max: 1000 }` default 1; `interval` is mm `0..=1e6` default 10; `angle` is radians `−2π..=2π` default 0; `name` is `Text { multiline: false, max_chars: 64 }` default `""`; a size is mm `0.01..=1e6` with no default, so the prompt asks for it):

| Id (constant) | Label | Parameters |
|---|---|---|
| `pattern.create_rectangle` (`CMD_CREATE_RECTANGLE`) | "New Rectangle Piece…" | `width`, `height` (sizes); `corner` (`Point`, lower-left corner, default origin); `count`, `interval`, `angle`, `name` |
| `pattern.create_ellipse` (`CMD_CREATE_ELLIPSE`) | "New Ellipse Piece…" | `width`, `height` (sizes); `centre` (`Point`, default origin); `count`, `interval`, `angle`, `name` |
| `pattern.create_circle` (`CMD_CREATE_CIRCLE`) | "New Circle Piece…" | `size_by` (`Choice` `diameter`, `radius`, `circumference`; default `diameter`); `size` (size); `centre`; `count`, `interval`, `angle`, `name` |

  - Shapes: a rectangle is four line segments counter-clockwise from `corner`; an ellipse is `ellipse(centre, width / 2, height / 2, 0)` as four conic segments with smooth nodes; a circle is the same with diameter `size`, `2 × size` or `size / π`. Copies follow `replica_offsets(extent_along(outline, angle), count, interval, angle)`. Copy 0 keeps the `name` parameter; copy `k ≥ 1` is named `"<name> <k + 1>"` (an empty name stays empty); when that would pass the piece name limit of 64 characters, the base name is cut at a character boundary just enough for the suffix to fit. Every created piece is selected, the last one primary. One run is one undo step labelled by the command.

- [ ] **Step 1: Write the failing tests.** `ops/tests.rs` and `create/tests/shapes.rs`, with documented helpers in `create/tests/mod.rs`: `pattern_session() -> Session` (built-in registry, one new document), `run(s: &mut Session, id: &str, params: &[(&str, Value)]) -> Result<(), CommandError>`, `geometry(s: &Session) -> PatternGeometry`, `snapshot(s: &Session) -> Document` (a clone of the active document, compared through `content()`), `undo(s: &mut Session)`.

```rust
#[test]
fn every_creation_command_runs_undoes_and_compares() {
    for (id, params) in [
        ("pattern.create_rectangle", vec![("width", Value::mm(100.0)), ("height", Value::mm(50.0))]),
        ("pattern.create_ellipse", vec![("width", Value::mm(100.0)), ("height", Value::mm(50.0))]),
        ("pattern.create_circle", vec![("size", Value::mm(80.0))]),
    ] {
        let mut s = pattern_session();
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        assert_eq!(geometry(&s).pieces().len(), 1, "{id}");
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn replication_spaces_copies_by_extent_plus_interval() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_rectangle", &[("width", Value::mm(100.0)), ("height", Value::mm(50.0)), ("count", Value::Int(3)), ("interval", Value::mm(10.0))]).unwrap();
    let xs: Vec<f64> = geometry(&s).pieces().iter().map(|p| p.bounds.min.x).collect();
    assert_eq!(xs.len(), 3);
    for (x, want) in xs.iter().zip([0.0, 110.0, 220.0]) { assert_close(*x, want, 1e-9); }
    let mut s = pattern_session();
    run(&mut s, "pattern.create_rectangle", &[("width", Value::mm(100.0)), ("height", Value::mm(50.0)), ("count", Value::Int(3)), ("interval", Value::mm(10.0)), ("angle", Value::rad(std::f64::consts::FRAC_PI_2))]).unwrap();
    let ys: Vec<f64> = geometry(&s).pieces().iter().map(|p| p.bounds.min.y).collect();
    for (y, want) in ys.iter().zip([0.0, 60.0, 120.0]) { assert_close(*y, want, 1e-9); }
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 1);
}

#[test]
fn ellipses_and_circles_are_exact_conics() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_ellipse", &[("width", Value::mm(200.0)), ("height", Value::mm(100.0))]).unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    assert!(o.edges.iter().all(|e| e.shape == SegmentShape::Conic));
    assert_close(o.path.length(), 484.4224110273838, 1e-6);
    let mut s = pattern_session();
    run(&mut s, "pattern.create_circle", &[("size_by", Value::Choice("circumference".into())), ("size", Value::mm(300.0))]).unwrap();
    assert_close(geometry(&s).pieces()[0].outline.path.length(), 300.0, 1e-6);
}

#[test]
fn created_pieces_become_the_selection() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_circle", &[("size", Value::mm(50.0)), ("count", Value::Int(2))]).unwrap();
    let ids: Vec<ObjectId> = geometry(&s).pieces().iter().map(|p| p.id).collect();
    assert_eq!(s.active_document().unwrap().selection().ids(), ids.as_slice());
}

#[test]
fn zero_or_non_finite_sizes_are_refused_without_an_undo_step() {
    let mut s = pattern_session();
    assert!(matches!(run(&mut s, "pattern.create_rectangle", &[("width", Value::mm(0.0)), ("height", Value::mm(5.0))]), Err(CommandError::Params(SchemaError::OutOfRange { .. }))));
    assert!(matches!(run(&mut s, "pattern.create_ellipse", &[("width", Value::mm(f64::NAN)), ("height", Value::mm(5.0))]), Err(CommandError::Params(SchemaError::NotFinite { .. }))));
    assert!(matches!(run(&mut s, "pattern.create_circle", &[("size", Value::mm(-3.0))]), Err(CommandError::Params(SchemaError::OutOfRange { .. }))));
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 0);
}
```

In `ops/tests.rs`: `contour_descriptions_round_trip_through_the_document` (insert a piece whose outline has one edge of each `EdgeDesc` variant and an internal open contour, then `read_piece` gives an equal `PieceDesc`); `from_curves_marks_smooth_joins` (the four nodes of an ellipse are smooth, a rectangle's are not); `check_pieces_refuses_a_broken_piece` (a piece whose outline was made open gives `Err(CommandError::Failed(m))` with key `pattern.error_open_outline`); `replica_offsets_follow_the_direction` (`replica_offsets(100.0, 3, 10.0, 0.0)` is `[0, 110, 220]` on x; `extent_along` of a 200 × 100 ellipse at `π/2` is 100 within 1e-9).

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd pattern`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. `From<PatternError> for CommandError` lives in `ops.rs`.
- [ ] **Step 4: Add strings and exit cases.** Add the derived keys of the `pattern` namespace, its kinds, commands, parameters and choice options to `en.json` (the strings tests list them). In `exit_cases/pattern.rs` add one row per command: values `[("Width", "100"), ("Height", "50")]` for rectangle and ellipse, `[("Size", "100")]` for circle; check: one more piece in `PatternGeometry::build` of the active document than before, and one more undo step.
- [ ] **Step 5: Update the pattern skill:** `PatternMod`, `ops` as the shared way to build geometry, `check_pieces` last in every command, errors as `pattern.error_*` messages, replication rule.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src .claude/skills` then `git commit -m "Add the pattern mod with rectangle, ellipse and circle pieces"`.

---

### Task 12: Polygon, spiral and freehand pieces

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/create/tests/{polygon.rs, spiral.rs, freehand.rs}`
- Modify: `src/seamwright-cmd/src/builtin/pattern/{mod.rs, create.rs}`, `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/pattern.rs`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-cmd/src/builtin/pattern/{mod.rs, ops.rs, create.rs}`, `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`.

**Interfaces:**
- Consumes: Task 11; `seamwright_geom::{archimedean_spiral, archimedean_turns_for_length, offset_curve, fit_cubics, reflection_across}`; Task 6 list values.
- Produces three commands (constants `CMD_CREATE_POLYGON`, `CMD_CREATE_SPIRAL`, `CMD_CREATE_FREEHAND`):

| Id | Label | Parameters |
|---|---|---|
| `pattern.create_polygon` | "New Polygon Piece…" | `vertices` (`List { item: Point, min_len: 3, max_len: 10000 }`, required); `kinds` (`List { item: Choice corner, curve, bezier, min_len: 0, max_len: 10000 }`, default empty); `handles` (`List { item: Point, min_len: 0, max_len: 10000 }`, default empty); `mirror` (`Choice` `none`, `local`, `x_axis`, `y_axis`, default `none`); `name` |
| `pattern.create_spiral` | "New Spiral Piece…" | `inner_radius` (mm `0..=1e5`, default 20); `width`, `pitch` "Spacing between turns", `length` (sizes, required); `length_of` (`Choice` `inner`, `outer`, default `inner`); `side` (`Choice` `outside`, `inside`, default `outside`); `clockwise` (`Bool`, default false); `centre`; `name` |
| `pattern.create_freehand` | "New Freehand Piece…" | `samples` (`List { item: Point, min_len: 3, max_len: 100000 }`, required); `tolerance` (mm `0.01..=50`, default 0.5); `name` |

  - **Polygon.** Empty `kinds` means every vertex is a corner and empty `handles` means zero handles; otherwise each list's length must equal `vertices`' (`PatternError::ListLengthMismatch { param }`). Consecutive vertices closer than `LENGTH_TOLERANCE` (also the last and the first) merge into the first of them; fewer than 3 remaining gives `TooFewPoints { needed: 3, found }`. A `curve` vertex becomes a spline via of the edge it lies on; the list is rotated so a non-curve vertex comes first; all-curve gives `OutOfRange { what: "kinds" }`. A `bezier` vertex is a smooth node with out-handle `handles[i]` and in-handle `−handles[i]`. The edge from node A to node B is a spline when it has vias (handles: A's out-handle if A is `bezier`, B's in-handle if B is `bezier`, else zero), else a Bezier when A or B is `bezier` (a corner end gets a zero handle), else a line. **Mirror:** the axis is the line through the first and last vertex (`local`), the horizontal line through the first vertex (`x_axis`) or the vertical line through the first vertex (`y_axis`); the outline is the vertices in order followed by their reflections in reverse order, dropping any reflection within `LENGTH_TOLERANCE` of its original; kinds and handles are mirrored with them (handles reflected by the axis's linear part and negated, because the mirrored half is travelled in the opposite direction).
  - **Spiral.** `width >= pitch` gives `SpiralOverlap`. With `side = outside` the Archimedean curve (radius `inner_radius` at the start) is the inner edge and the outer edge is its offset by `width` away from the centre; with `side = inside` the Archimedean curve starts at radius `inner_radius + width` and is the outer edge, and the inner edge is its offset toward the centre. The turns come from `length` measured along the `length_of` edge: for the Archimedean edge by `archimedean_turns_for_length`; for the offset edge by Newton on `L(θ) ± width · (θ + atan φ(θ) − atan φ(0))`, `φ = θ + r0 / b`, `b = pitch / 2π`, plus for the edge away from the centre and minus toward it (the length of an offset curve grows by the offset distance times its total turning angle; do Carmo 1976, Differential Geometry of Curves and Surfaces, §1-7). The outline is the inner edge forward, a straight end cap, the outer edge backward, and a straight start cap.
  - **Freehand.** Samples closer than `tolerance / 10` to their predecessor are dropped; fewer than 3 distinct samples gives `TooFewPoints { needed: 3, found }`. The outline is `fit_cubics(samples, tolerance, closed: true)` as Bezier segments with smooth nodes where the fit is G1. A self-intersecting stroke still makes a piece.
  - Each command selects the created piece. One run is one undo step.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn polygon_corners_curves_and_bezier_vertices() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_polygon", &[
        ("vertices", points(&[(0.0, 0.0), (100.0, 0.0), (120.0, 50.0), (100.0, 100.0), (0.0, 100.0)])),
        ("kinds", choices(&["corner", "corner", "curve", "bezier", "corner"])),
        ("handles", points(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (-30.0, 0.0), (0.0, 0.0)])),
    ]).unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    let shapes: Vec<SegmentShape> = o.edges.iter().map(|e| e.shape).collect();
    assert_eq!(shapes, [SegmentShape::Line, SegmentShape::Spline, SegmentShape::Bezier, SegmentShape::Line]);
    assert_eq!(o.edges[1].via.len(), 1);
    assert_point_close(g.point(o.edges[1].via[0]).unwrap(), dvec2(120.0, 50.0), 0.0);
}

#[test]
fn coincident_polygon_vertices_are_merged_or_refused() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_polygon", &[("vertices", points(&[(0.0, 0.0), (0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]))]).unwrap();
    assert_eq!(geometry(&s).pieces()[0].outline.edges.len(), 3);
    let err = run(&mut s, "pattern.create_polygon", &[("vertices", points(&[(0.0, 0.0), (0.0, 0.0), (10.0, 0.0)]))]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::TooFewPoints { needed: 3, found: 2 }.message()));
    let err = run(&mut s, "pattern.create_polygon", &[("vertices", points(&[(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)])), ("kinds", choices(&["corner"]))]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::ListLengthMismatch { param: "kinds" }.message()));
}

#[test]
fn mirror_creation_reflects_the_drawn_half() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_polygon", &[("vertices", points(&[(0.0, 0.0), (50.0, 20.0), (40.0, 80.0), (0.0, 100.0)])), ("mirror", Value::Choice("local".into()))]).unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    assert_eq!(o.edges.len(), 6);
    assert_close(o.path.signed_area().unwrap().abs(), 7200.0, 1e-9);
}

#[test]
fn spiral_inner_edge_has_the_requested_length() {
    for (length_of, length) in [("inner", 660.4630900926562), ("outer", 754.9488191279937)] {
        let mut s = pattern_session();
        run(&mut s, "pattern.create_spiral", &[
            ("width", Value::mm(5.0)), ("pitch", Value::mm(10.0)), ("length", Value::mm(length)),
            ("length_of", Value::Choice(length_of.into())),
        ]).unwrap();
        let g = geometry(&s);
        let o = &g.pieces()[0].outline;
        assert!(o.path.self_intersections().is_empty(), "{length_of}");
        assert!(o.vertices().iter().any(|v| g.point(*v).unwrap().distance(dvec2(50.0, 0.0)) < 0.05), "{length_of}");
    }
}

#[test]
fn spiral_strips_may_not_overlap_the_next_turn() {
    let mut s = pattern_session();
    let err = run(&mut s, "pattern.create_spiral", &[("width", Value::mm(10.0)), ("pitch", Value::mm(10.0)), ("length", Value::mm(300.0))]).unwrap_err();
    assert_eq!(err, CommandError::Failed(PatternError::SpiralOverlap.message()));
}

#[test]
fn freehand_strokes_fit_within_tolerance() {
    let mut s = pattern_session();
    let samples: Vec<(f64, f64)> = (0..360).map(|i| { let a = (i as f64).to_radians(); (50.0 * a.cos(), 50.0 * a.sin()) }).collect();
    run(&mut s, "pattern.create_freehand", &[("samples", points(&samples))]).unwrap();
    let g = geometry(&s);
    let path = &g.pieces()[0].outline.path;
    for (x, y) in &samples { assert!(path.closest(dvec2(*x, *y)).distance <= 0.5 + 1e-6); }
}

#[test]
fn self_intersecting_freehand_creates_a_piece() {
    let mut s = pattern_session();
    let eight: Vec<(f64, f64)> = (0..400).map(|i| { let t = i as f64 * std::f64::consts::TAU / 400.0; (100.0 * t.sin(), 50.0 * (2.0 * t).sin()) }).collect();
    run(&mut s, "pattern.create_freehand", &[("samples", points(&eight))]).unwrap();
    let g = geometry(&s);
    assert_eq!(g.pieces().len(), 1);
    assert!(g.issues().iter().all(|i| i.severity != Severity::Error));
    assert!(!g.pieces()[0].outline.path.self_intersections().is_empty());
}
```

`points(&[(f64, f64)]) -> Value` and `choices(&[&str]) -> Value` are documented helpers in `create/tests/mod.rs`. Also add `every_new_command_runs_undoes_and_compares` covering the three commands. In the mirror test the axis is x = 0, the first and last vertices lie on it, so the outline is the four drawn vertices plus the reflections of (50, 20) and (40, 80); the drawn half has shoelace area 3600 mm².

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd pattern`. Expected: FAIL to compile or FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Add strings and exit cases.** `en.json` lines for the new commands, parameters and choices. Exit rows: polygon values `[("Vertices", "0 0; 100 0; 50 80")]`; spiral `[("Width", "5"), ("Spacing between turns", "10"), ("Length", "300")]`; freehand `[("Samples", "0 0; 100 0; 100 100; 0 100")]`; each checks one more piece and one more undo step.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS. The program now creates every piece kind from the palette.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src` then `git commit -m "Add polygon, spiral and freehand pieces"`.

---

### Task 13: Canvas viewport, display styles, document scene and grid

**Files:**
- Create: `src/seamwright-render/src/canvas/{mod.rs, viewport.rs, style.rs, scene.rs}`, `src/seamwright-render/src/canvas/{viewport,style,scene}/tests.rs`, `src/seamwright-render/src/fixtures.rs`, `.claude/skills/seamwright-codebase-render/SKILL.md`
- Modify: `src/seamwright-render/Cargo.toml` (add `seamwright-geom`, `seamwright-doc`, `thiserror`, `tracing`), `src/seamwright-render/src/lib.rs`, `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-core/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-core/SKILL.md` (`## Creating a domain skill`), `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-doc/src/pattern/geometry.rs`, `src/seamwright-render/src/lib.rs`.

**Interfaces:**
- Consumes: `PatternGeometry`, `PieceGeom`, `ContourGeom`, `ContourRole`, `Severity`; `seamwright_geom::{Aabb, triangulate, Path}`.
- Produces: the `Viewport`, style, scene and grid items of the canvas Public interface summary, with these rules:
  - **Viewport.** `to_screen` maps mm to points relative to the canvas top-left, y down: `x = (p.x − centre.x)·zoom + size.x/2`, `y = size.y/2 − (p.y − centre.y)·zoom`. `zoom_about` keeps the world point under `screen` fixed and clamps zoom to `[MIN_ZOOM, MAX_ZOOM]`; a non-finite or non-positive factor changes nothing. `fit` with `Some(bounds)` centres on the bounds and sets `zoom = min(size.x / (w·(1 + 2·margin)), size.y / (h·(1 + 2·margin)))`, clamped (a zero-size axis is ignored; both zero keeps the zoom); `None` centres the origin at zoom 1. `zoom_band = floor(2·log2(zoom))`.
  - **Origin.** `origin_cell(view) = (round(centre.x / 1000), round(centre.y / 1000))` and `origin = 1000 mm × cell`. Every scene position is `(p − origin)` as `f32`.
  - **Flattening.** The document scene flattens at `0.25 / 2^((zoom_band + 1) / 2)` mm, a quarter of a point at the band's largest zoom.
  - **Scene.** Pieces in ascending id order. Fill: `triangulate` of the flattened outline plus each `hole` contour; when it fails (for example a self-intersecting outline), no fill for that piece and a `tracing::debug!`. Fill colour by `PieceStyle`: `Opaque` is `palette.piece_fill`; `Transparent` the same at 35 % alpha; `Monochrome` is `palette.mono_fill`; `RandomColour` hashes the piece id (FNV-1a over `raw().to_le_bytes()`) to a hue with saturation 0.45 and value 0.95. Lines (widths in points): outline 1.5 in `palette.outline`, internal 1.0 in `palette.internal`, hole 1.0 in `palette.hole`, a contour with a `Warning` issue in `palette.warning`, any locked object in `palette.locked` (read from `PatternGeometry::is_locked`, so a single locked segment, a locked vertex or via marker and a locked guide take it too). With `show_vertices`: a `Square` of radius 3 at each vertex and a `Disc` of radius 2.5 at each via. Labels: `PieceName` at the piece bounds centre when `show_names`; `SegmentLength` at each edge's half-length point when `show_lengths`.
  - `DisplayOptions::default()`: `Opaque`, `show_vertices` false, `show_names` true, `show_lengths` false.
  - **Grid.** One line at every multiple of the spacing inside the closed box `view.visible()`, per axis. With `auto_adjust`, the spacing is `spacing × 10^k` for the smallest `k ≥ 0` giving at least 8 points between lines, and every tenth line (counted from 0 mm) uses `palette.grid_major`, the others `palette.grid_minor`. Without `auto_adjust`, the spacing is fixed and no lines are returned when they would be under 4 points apart. Width 1 point.
  - `CanvasPalette` fields: `background`, `piece_fill`, `mono_fill`, `outline`, `internal`, `hole`, `warning`, `locked`, `selection`, `hover`, `handle`, `rubber_band`, `guide`, `grid_minor`, `grid_major`, `text`, `preview`, `snap` (all `Rgba`). `light()` and `dark()` pick contrasting values (outline against background at least 4.5:1 contrast).
  - `crate::fixtures` (test-only): `geometry_of(build: impl FnOnce(&mut Transaction<'_>)) -> PatternGeometry` over `seamwright_doc::pattern::kind_schemas()`, and `rect_piece(tx, min, size) -> ObjectId`, `rect_hole(tx, piece, min, size) -> ObjectId`, `polygon_piece(tx, &[DVec2]) -> ObjectId` (line segments).

- [ ] **Step 1: Write the skill.** Create `.claude/skills/seamwright-codebase-render/SKILL.md` by the core skill's procedure: frontmatter `name: seamwright-codebase-render`, `description`: load before reading, planning, implementing or reviewing code under `src/seamwright-render/`, or code that draws, picks or snaps on the 2D canvas. Seams: `build_scene` from `PatternGeometry`; the viewport maths. Invariants: no window or egui code; positions relative to the origin cell; the document layer is keyed by `SceneKey`. Gotchas: y up in mm, y down on screen. Map `"src/seamwright-render/": "seamwright-codebase-render"`; set the core crate map row for `seamwright-render` (state `canvas scene`, owner `seamwright-codebase-render`).
- [ ] **Step 2: Write the failing tests:**

```rust
#[test]
fn screen_and_world_round_trip() {
    let v = Viewport { centre: dvec2(10.0, 20.0), zoom: 2.0, size: dvec2(800.0, 600.0) };
    assert_point_close(v.to_screen(dvec2(10.0, 20.0)), dvec2(400.0, 300.0), 1e-12);
    assert_point_close(v.to_screen(dvec2(11.0, 21.0)), dvec2(402.0, 298.0), 1e-12);
    assert_point_close(v.to_world(v.to_screen(dvec2(-3.0, 7.0))), dvec2(-3.0, 7.0), 1e-12);
}

#[test]
fn zoom_is_clamped_and_keeps_the_cursor_point() {
    let mut v = Viewport::new(dvec2(800.0, 600.0));
    let cursor = dvec2(100.0, 100.0);
    let under = v.to_world(cursor);
    v.zoom_about(cursor, 2.0);
    assert_point_close(v.to_world(cursor), under, 1e-9);
    v.zoom_about(cursor, 1e12);
    assert_eq!(v.zoom, MAX_ZOOM);
    assert_point_close(v.to_world(cursor), under, 1e-6);
    v.zoom_about(cursor, 1e-12);
    assert_eq!(v.zoom, MIN_ZOOM);
    let z = v.zoom;
    v.zoom_about(cursor, f64::NAN);
    assert_eq!(v.zoom, z);
}

#[test]
fn fit_frames_bounds_with_a_margin() {
    let mut v = Viewport::new(dvec2(1000.0, 500.0));
    v.fit(Aabb::from_points([dvec2(0.0, 0.0), dvec2(200.0, 100.0)]), 0.05);
    assert_point_close(v.centre, dvec2(100.0, 50.0), 1e-12);
    assert_close(v.zoom, 4.545454545454545, 1e-12);
    v.fit(None, 0.05);
    assert_eq!((v.centre, v.zoom), (DVec2::ZERO, 1.0));
}

#[test]
fn scene_builds_fills_outlines_and_holes() {
    let g = geometry_of(|tx| { let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0)); rect_hole(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0)); });
    let v = Viewport { centre: dvec2(50.0, 50.0), zoom: 2.0, size: dvec2(400.0, 400.0) };
    let scene = build_scene(&g, &v, &DisplayOptions::default(), &CanvasPalette::light());
    assert_close(fill_area(&scene), 9600.0, 1e-2);
    assert_eq!(scene.lines.len(), 8);
}

#[test]
fn self_intersecting_piece_gets_outline_but_no_fill() {
    let g = geometry_of(|tx| { polygon_piece(tx, &[dvec2(0.0, 0.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0), dvec2(0.0, 100.0)]); });
    let scene = build_scene(&g, &Viewport::new(dvec2(400.0, 400.0)), &DisplayOptions::default(), &CanvasPalette::light());
    assert!(scene.fills.is_empty());
    assert_eq!(scene.lines.len(), 4);
}

#[test]
fn scene_positions_stay_precise_far_from_the_origin() {
    let far = dvec2(1.0e7 + 123.456, 1.0e7 - 77.7);
    let g = geometry_of(|tx| { rect_piece(tx, far, dvec2(100.0, 100.0)); });
    let v = Viewport { centre: far + dvec2(50.0, 50.0), zoom: 100.0, size: dvec2(800.0, 800.0) };
    let scene = build_scene(&g, &v, &DisplayOptions::default(), &CanvasPalette::light());
    let a = scene.lines[0].a;
    let back = dvec2(a[0] as f64, a[1] as f64) + scene.origin;
    assert!(back.distance(far) < 0.005);
}

#[test]
fn grid_spacing_thins_out_when_zoomed_out() {
    let v = Viewport { centre: DVec2::ZERO, zoom: 0.1, size: dvec2(1000.0, 1000.0) };
    let lines = grid_lines(&v, 10.0, true, DVec2::ZERO, &CanvasPalette::light());
    assert_eq!(lines.len(), 202);
    assert!(grid_lines(&v, 10.0, false, DVec2::ZERO, &CanvasPalette::light()).is_empty());
}
```

`fill_area(&CanvasScene) -> f64` sums the absolute triangle areas of `fills` in mm² and is a documented helper in `crate::fixtures`. In `grid_spacing_thins_out_when_zoomed_out` the visible area is 10,000 mm square, spacing 10 mm becomes 100 mm (10 points apart), giving 101 vertical and 101 horizontal lines from −5,000 mm to 5,000 mm inclusive. Add `display_options_change_the_scene_key` (changing style, zoom band or origin cell changes `scene_key`; panning by 1 mm does not).

- [ ] **Step 3: Run** `cargo test -p seamwright-render`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** to the Interfaces block.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-render .claude/skills Cargo.lock` then `git commit -m "Build the canvas document scene, viewport and grid"`.

---

### Task 14: Canvas picking, box and lasso selection, and the overlay

**Files:**
- Create: `src/seamwright-render/src/canvas/{pick.rs, overlay.rs}`, `src/seamwright-render/src/canvas/{pick,overlay}/tests.rs`
- Modify: `src/seamwright-render/src/canvas/mod.rs`, `src/seamwright-render/src/fixtures.rs`, `.claude/skills/seamwright-codebase-render/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-render/SKILL.md`, `src/seamwright-render/src/canvas/{scene.rs, viewport.rs}`, `src/seamwright-doc/src/pattern/geometry.rs`.

**Interfaces:**
- Consumes: Task 13; `PatternGeometry`, `Path::closest`, `Path::contains`.
- Produces: the picking and overlay items of the canvas Public interface summary, with these rules:
  - `pick_all` returns every hit within `tolerance` mm, ordered by class (handles, points, segments, guides, contours, pieces), then by distance, then by higher id first.
  - A point hit is a vertex or via within `tolerance`. A segment hit is an edge whose curves come within `tolerance`; `t` is the hit's length fraction along the edge and `at` its closest point. A handle hit is a Bezier or conic control point (`start + handle_start`, and `end + handle_end` for Bezier) of a segment in `handles_of`. A guide hit is the guide's infinite line within `tolerance`. A contour hit is an internal contour's path within `tolerance`, or the inside of a closed `internal` contour. A piece hit is inside the outline and outside every hole, or within `tolerance` of the outline.
  - Locked objects are never hit or selected, and neither is anything owned by a locked piece or a locked contour. A point or segment reads its own lock from `PatternGeometry::is_locked`.
  - `pick_any(geom, at, tolerance, filter, handles_of) -> Option<PickTarget>` follows the same order but also hits locked objects; the canvas uses it only to find the target of a right-click.
  - `box_select` returns objects whose exact bounds lie fully inside `rect` (a point: its position); `lasso_select` returns objects whose points flattened at 0.1 mm all lie inside `polygon` (even-odd rule; a point: its position). Both list ids in ascending order and honour the filter and the lock rule.
  - `build_overlay`: for each selected object, a highlight in `palette.selection` (piece or contour outline at 2.5 points, segment at 3 points, point as a `Disc` of radius 4); the hover target in `palette.hover` at 2 points; with `show_handles`, a line from each selected Bezier or conic segment's end point to its handle and a `Disc` of radius 3.5 at each handle; the rubber band as its outline in `palette.rubber_band` (a box also gets a fill at 15 % alpha); preview lines in `palette.preview`; markers in `palette.snap`.

- [ ] **Step 1: Write the failing tests:**

```rust
fn all() -> PickFilter { PickFilter { pieces: true, contours: true, points: true, segments: true, handles: true, guides: true } }

#[test]
fn points_win_over_segments_and_segments_over_pieces() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0)));
    let corner = g.piece(piece).unwrap().outline.vertices()[0];
    assert_eq!(pick(&g, dvec2(0.5, 0.5), 1.0, &all(), &[]), Some(PickTarget::Point(corner)));
    assert!(matches!(pick(&g, dvec2(50.0, 0.5), 1.0, &all(), &[]), Some(PickTarget::Segment { t, .. }) if (t - 0.5).abs() < 1e-9));
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]), Some(PickTarget::Piece(piece)));
    assert_eq!(pick(&g, dvec2(150.0, 50.0), 1.0, &all(), &[]), None);
}

#[test]
fn clicking_inside_a_hole_misses_the_piece() {
    let (g, _) = geometry_and(|tx| { let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0)); rect_hole(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0)); p });
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]), None);
}

#[test]
fn locked_objects_cannot_be_picked() {
    let (g, _) = geometry_and(|tx| { let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0)); tx.set(p, &pn("locked"), Value::Bool(true)).unwrap(); p });
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]), None);
    assert_eq!(pick(&g, dvec2(0.0, 0.0), 1.0, &all(), &[]), None);
}

#[test]
fn box_and_lasso_selection_need_full_enclosure() {
    let (g, (a, b)) = geometry_and(|tx| (rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)), rect_piece(tx, dvec2(20.0, 0.0), dvec2(10.0, 10.0))));
    let pieces = PickFilter { pieces: true, ..PickFilter::default() };
    assert_eq!(box_select(&g, Aabb::from_points([dvec2(-1.0, -1.0), dvec2(25.0, 11.0)]).unwrap(), &pieces), vec![a]);
    assert_eq!(box_select(&g, Aabb::from_points([dvec2(-1.0, -1.0), dvec2(31.0, 11.0)]).unwrap(), &pieces), vec![a, b]);
    let lasso = [dvec2(-1.0, -1.0), dvec2(15.0, -1.0), dvec2(15.0, 15.0), dvec2(-1.0, 15.0)];
    assert_eq!(lasso_select(&g, &lasso, &pieces), vec![a]);
}

#[test]
fn handles_are_picked_only_for_listed_segments() {
    let (g, seg) = geometry_and(|tx| bezier_piece(tx));
    let handle = handle_position(&g, seg);
    assert!(!matches!(pick(&g, handle, 0.5, &all(), &[]), Some(PickTarget::Handle { .. })));
    assert_eq!(pick(&g, handle, 0.5, &all(), &[seg]), Some(PickTarget::Handle { segment: seg, end: HandleEnd::Start }));
}

#[test]
fn the_overlay_highlights_selection_hover_and_rubber_band() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)));
    let v = Viewport::new(dvec2(200.0, 200.0));
    let empty = build_overlay(&g, &v, &OverlayInput::default(), &CanvasPalette::light());
    assert!(empty.lines.is_empty() && empty.fills.is_empty());
    let input = OverlayInput { selection: vec![piece], rubber_band: Some(RubberBand::Box { from: DVec2::ZERO, to: dvec2(5.0, 5.0) }), ..OverlayInput::default() };
    let o = build_overlay(&g, &v, &input, &CanvasPalette::light());
    assert_eq!(o.lines.len(), 8);
    assert_eq!(o.fills.len(), 6);
}
```

`PickFilter` derives `Default` (all false). Documented fixtures: `geometry_and<R>(build: impl FnOnce(&mut Transaction<'_>) -> R) -> (PatternGeometry, R)`, `bezier_piece(tx) -> ObjectId` (a triangle whose first segment is a Bezier with `handle_start = (10, 20)`; returns that segment), `handle_position(&PatternGeometry, segment) -> DVec2`.

- [ ] **Step 2: Run** `cargo test -p seamwright-render`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Update the render skill:** pick priority, lock rule, full-enclosure rule.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src/seamwright-render .claude/skills` then `git commit -m "Add canvas picking, box and lasso selection, and the overlay"`.

---

### Task 15: The wgpu canvas renderer, GPU tests and a software adapter in CI

**Files:**
- Create: `src/seamwright-render/src/canvas/gpu/{mod.rs, canvas.wgsl, tests.rs}`
- Modify: `Cargo.toml` (`wgpu = "30"` under `[workspace.dependencies]`), `src/seamwright-render/Cargo.toml`, `src/seamwright-render/src/canvas/mod.rs`, `.github/workflows/ci.yml`, `scripts/gates.toml`, `.claude/skills/seamwright-codebase-render/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-render/SKILL.md`, `src/seamwright-render/src/canvas/scene.rs`, the wgpu 30 sources in the cargo registry (`Device::create_render_pipeline`, `RenderPass`, `Queue::write_buffer`, `Buffer::map_async`, `Device::poll`, `Instance::request_adapter`), `.github/workflows/ci.yml`, `scripts/gates.toml`, `scripts/check-gate-manifest.mjs`.

**Interfaces:**
- Consumes: Tasks 13-14 (`CanvasScene`, `FillVertex`, `LineInstance`, `PointInstance`, `Viewport`).
- Produces: the GPU items of the canvas Public interface summary, with these rules:
  - Byte layouts (native endianness, no padding between fields): `FillVertex` 12 bytes (`pos` 2×f32, `colour` 4×u8); `LineInstance` 24 bytes (`a`, `b`, `width` f32, `colour`); `PointInstance` 20 bytes (`at`, `radius` f32, `colour`, `shape` as u32: `Disc` 0, `Square` 1, `Ring` 2); `ViewUniform` 32 bytes: `scale` [f32; 2], `offset` [f32; 2], `viewport` [f32; 2] (physical pixels), `pixels_per_point` f32, one f32 of padding.
  - `ViewUniform::new` maps a scene position `q` (mm relative to `origin`) to clip space: `clip = q·scale + offset`, with `scale = (2·zoom / size.x, 2·zoom / size.y)` and `offset = ((origin − centre)·zoom·2 / size)` per axis (y up in both).
  - Shaders (one WGSL file, three entry-point pairs): fills as an indexed-free triangle list; lines as instanced quads expanded in screen space by `width / 2 + 0.5` pixels with a capsule distance field and one pixel of anti-aliasing; points as instanced quads with disc, square and ring masks. Premultiplied alpha blending (`BlendState::PREMULTIPLIED_ALPHA_BLENDING`). One sample, the target format given to `new`, no depth or stencil.
  - `upload` replaces the layer's buffers, growing them when needed (never shrinking); `paint` draws the document layer, then the overlay layer, each fills, lines, points.
  - Test-only helpers (documented, in `gpu/tests.rs`): `test_device() -> (wgpu::Device, wgpu::Queue)` that requests an adapter from `wgpu::Instance::default()`, first normally and then with `force_fallback_adapter: true`, and panics with the message "no GPU adapter; on Linux install the Mesa software Vulkan driver" when both fail; `block_on<F: Future>(f: F) -> F::Output`, a minimal executor polling with `std::task::Waker::noop()` and calling `device.poll` between polls; `render_offscreen(scene: &CanvasScene, view: &Viewport, size: u32) -> Vec<u8>` that draws into an `Rgba8UnormSrgb` texture cleared to opaque white and reads it back as rows of RGBA bytes.

- [ ] **Step 1: Write the failing tests.** CPU tests (no device):

```rust
#[test]
fn byte_packing_matches_the_shader_layout() {
    let c = Rgba([1, 2, 3, 4]);
    assert_eq!(fill_bytes(&[FillVertex { pos: [1.0, 2.0], colour: c }]).len(), 12);
    assert_eq!(line_bytes(&[LineInstance { a: [0.0; 2], b: [1.0; 2], width: 2.0, colour: c }]).len(), 24);
    let p = point_bytes(&[PointInstance { at: [0.0; 2], radius: 3.0, colour: c, shape: PointShape::Ring }]);
    assert_eq!(p.len(), 20);
    assert_eq!(&p[16..20], &2u32.to_ne_bytes());
    let u = ViewUniform::new(&Viewport { centre: dvec2(10.0, 0.0), zoom: 2.0, size: dvec2(100.0, 50.0) }, DVec2::ZERO, 1.0);
    assert_eq!(u.to_bytes().len(), 32);
    assert_eq!(u.scale, [0.04, 0.08]);
    assert_eq!(u.offset, [-0.4, 0.0]);
}
```

GPU tests (each starts with `let (device, queue) = test_device();`):

```rust
#[test]
fn the_shaders_compile_on_the_device() {
    let (device, _queue) = test_device();
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _renderer = CanvasRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
    assert!(block_on(device.pop_error_scope()).is_none());
}

#[test]
fn a_filled_square_draws_where_it_should() {
    let scene = square_scene(dvec2(-10.0, -10.0), 20.0, Rgba([0, 0, 255, 255]));
    let view = Viewport { centre: DVec2::ZERO, zoom: 1.0, size: dvec2(64.0, 64.0) };
    let px = render_offscreen(&scene, &view, 64);
    assert!(pixel_near(&px, 64, 32, 32, [0, 0, 255, 255], 2));
    assert!(pixel_near(&px, 64, 2, 2, [255, 255, 255, 255], 2));
}

#[test]
fn lines_keep_their_pixel_width_at_any_zoom() {
    for zoom in [1.0, 100.0] {
        let scene = line_scene(dvec2(-1000.0, 0.0), dvec2(1000.0, 0.0), 3.0, Rgba([0, 0, 0, 255]));
        let view = Viewport { centre: DVec2::ZERO, zoom, size: dvec2(64.0, 64.0) };
        let px = render_offscreen(&scene, &view, 64);
        let dark = (0..64).filter(|y| pixel_near(&px, 64, 32, *y, [0, 0, 0, 255], 96)).count();
        assert!((2..=4).contains(&dark), "zoom {zoom}: {dark}");
    }
}
```

`square_scene`, `line_scene` and `pixel_near(px, width, x, y, rgba, tolerance) -> bool` are documented helpers. The adapter's `pixels_per_point` in these tests is 1.

- [ ] **Step 2: Run** `cargo test -p seamwright-render`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Create shader modules from `include_str!("canvas.wgsl")`; the error-scope test is the shader validation (offline validation with `naga` would need consent).
- [ ] **Step 4: Check the toolkit's wgpu.** Run `cargo tree -i wgpu`. Expected: one `wgpu` version, used by both `seamwright-render` and eframe. If two versions appear, stop and report: the paint callback cannot share types across versions.
- [ ] **Step 5: Add the Linux software adapter to CI.** In `.github/workflows/ci.yml`, job `rust`, after the toolchain steps and before `cargo fmt`, add a step with `if: runner.os == 'Linux'` and `run: sudo apt-get update && sudo apt-get install -y mesa-vulkan-drivers`. In `scripts/gates.toml` add `[[gate]] workflow = "ci.yml" job = "rust" command = "sudo apt-get update && sudo apt-get install -y mesa-vulkan-drivers" tier = "setup" reason = "Installs the Mesa software Vulkan driver so the renderer tests find a GPU adapter on Linux runners."`. Run `pnpm lint:gate-manifest`. Expected: PASS. If the manifest checker refuses a step with `if:`, stop and report its message; do not change the checker.
- [ ] **Step 6: Update the render skill:** byte layouts, the two layers, which tests need a GPU, how each CI runner provides one (Linux Mesa software Vulkan, Windows WARP, macOS Metal unverified), and that a GPU test panics with a clear message when no adapter exists.
- [ ] **Step 7: Run** `cargo test --all` (locally the GPU tests use the machine's adapter or its software fallback), the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS.
- [ ] **Step 8: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 9: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-render .github scripts/gates.toml .claude/skills` then `git commit -m "Add the wgpu canvas renderer and a software GPU for Linux CI"`.

---

### Task 16: Shell addition: GPU access for panels, fault hooks and starting tools

**Files:**
- Create: `src/seamwright-ui/src/gpu.rs`, `src/seamwright-ui/src/gpu/tests.rs`
- Modify: `src/seamwright-ui/Cargo.toml` (only if `egui-wgpu` types need eframe's re-export feature), `src/seamwright-ui/src/{app.rs, panel_context.rs, lib.rs}`, `src/seamwright-ui/src/panel_context/tests.rs`, `src/seamwright-ui/src/fixtures.rs`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-ui/SKILL.md` (toolkit notes), `src/seamwright-ui/src/app.rs` (`run` and the eframe creation callback), `src/seamwright-ui/src/panel_context.rs`, the eframe and egui-wgpu 0.37 sources (`CreationContext::wgpu_render_state`, `RenderState { device, queue, target_format, renderer }`, `Renderer::callback_resources`, `CallbackTrait`).

**Interfaces:**
- Consumes: m1c `ShellApp`, `run`, `PanelContext`, `PanelEffect`.
- Produces:
  - Crate-private `GpuHealth` (`Clone`; shared `Arc<AtomicBool>`): `unavailable() -> GpuHealth`, `available() -> GpuHealth`, `is_available(&self) -> bool`, `fault(&self, reason: &str)` (sets unavailable and logs `tracing::error!` with the reason once).
  - At creation, with render state: install `Device::on_uncaptured_error` and the device-lost callback, each calling `GpuHealth::fault` with the error's text. Without render state (the kittest harness, or a GPU that failed to start), `GpuHealth::unavailable()`.
  - `PanelContext::gpu_available(&self) -> bool` and `PanelContext::start_tool(&mut self, tool: ToolId)` (a new `PanelEffect::StartTool`, applied after the frame through the same path the Tools menu uses).

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/gpu/tests.rs`:

```rust
#[test]
fn a_gpu_fault_turns_gpu_drawing_off() {
    let health = GpuHealth::available();
    let shared = health.clone();
    assert!(shared.is_available());
    health.fault("device lost");
    assert!(!shared.is_available());
    health.fault("device lost again");
    assert!(!GpuHealth::unavailable().is_available());
}
```

In `panel_context/tests.rs`, `panels_see_no_gpu_in_headless_runs`: a `PadMod` panel view records `cx.gpu_available()`; after one frame of `Shell::start()` it recorded false. `start_tool_starts_the_tool_after_the_frame`: a context harness calls `cx.start_tool(ToolId::parse("pad.trace").unwrap())`; after the frame `session().active_tool()` is `pad.trace`.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block. Record in the toolkit notes of `seamwright-codebase-ui` the exact eframe and egui-wgpu calls used (creation context field, callback resources access, error hook signatures).
- [ ] **Step 4: Run** `cargo test --all`, the five push-tier Rust commands, `cargo build --release`. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-ui .claude/skills` then `git commit -m "Give panels GPU access with fault hooks and a start-tool effect"`.

---

### Task 17: The pattern canvas panel: drawing, navigation, view commands and settings

**Files:**
- Create: `src/seamwright-ui/src/canvas/{mod.rs, shared.rs, settings.rs, view.rs, paint.rs, navigation.rs}`, `src/seamwright-ui/src/canvas/{settings,navigation}/tests.rs`, `src/seamwright-ui/src/canvas/tests/{mod.rs, view.rs, navigation.rs}`
- Modify: `src/seamwright-ui/Cargo.toml` (add `seamwright-render`), `src/seamwright-ui/src/{lib.rs, app.rs, dock.rs, status.rs, strings.rs, fixtures.rs}`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit.rs` (`Before` gains the canvas status), `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `src/seamwright-ui/src/{shell_mod.rs, shell_ui_mod.rs, document_area.rs, dock.rs, status.rs, settings_file.rs, panel_context.rs, gpu.rs}`, `src/seamwright-render/src/canvas/mod.rs`.

**Interfaces:**
- Consumes: Tasks 13-16; m1c `Mod`, `UiMod`, `PanelView`, `PanelContext`, `SettingsFile`, `NavigationMap`, `DisplayUnits`, `Strings`, `assemble_registry`.
- Produces (crate-private unless stated):
  - `GpuTarget { pub format: eframe::wgpu::TextureFormat }` in `seamwright_ui::gpu`, inserted into the egui-wgpu renderer's `callback_resources` when the window is created with wgpu render state; the canvas view reads `format` to build its `CanvasRenderer`.
  - `CanvasMod` (engine `Mod`, namespace `canvas`) and `CanvasUiMod` (`UiMod`), both holding one `CanvasShared`. `assemble_registry` includes `CanvasMod` after `ShellMod`; `ShellApp::new` registers `CanvasUiMod` after `ShellUiMod` and creates the `CanvasShared`.
  - Panel `canvas.pattern` (`PANEL_CANVAS`), label "Pattern", `DockSide::Center`; its view is `CanvasView`, whose interactive area has the accessible name `Text::CanvasArea`.
  - `CanvasShared` (`Clone`; `Arc<Mutex<..>>`, a poisoned lock is recovered with `PoisonError::into_inner`) holding pending `CanvasRequest`s, the `CanvasSettings` with a dirty flag, and the last `CanvasStatus`.
  - `CanvasStatus { pub mode: CanvasMode, pub view: Viewport, pub cursor: Option<DVec2>, pub backend: Backend, pub drawn_pieces: usize }` (`Clone`, `PartialEq`); `Backend`: `Gpu`, `Cpu`; `CanvasMode`: `Pieces`, `Points`. `#[cfg(test)] pub(crate) fn ShellApp::canvas_status(&self) -> Option<CanvasStatus>`.
  - `CanvasSettings { grid_spacing: f64 (mm, 10), grid_auto: bool (true), show_grid: bool (true), show_rulers: bool (true), show_names: bool (true), show_lengths: bool (false), piece_style: PieceStyle (Opaque), autopan: bool (true) }`, read from and written to `<config>/canvas.json` (tag `seamwright-canvas`) by the `SettingsFile` rules; a missing field takes its default, so files from older builds stay readable. The shell saves it after a frame when it changed.
  - Commands (each posts one `CanvasRequest`; none changes a document):

| Id | Label | Shortcut | Parameters |
|---|---|---|---|
| `canvas.zoom_in` | "Zoom In" | Mod+Equals | |
| `canvas.zoom_out` | "Zoom Out" | Mod+Minus | |
| `canvas.zoom_fit` | "Zoom to Fit" | Mod+0 | |
| `canvas.zoom_selection` | "Zoom to Selection" | Mod+Shift+0 | |
| `canvas.zoom_actual` | "Actual Size" | Mod+1 | |
| `canvas.zoom_to` | "Zoom To…" | | `percent` (`Number { unit: Dimensionless, min: 1, max: 100000 }`, required) |
| `canvas.mode_pieces` | "Select Pieces" | V | |
| `canvas.mode_points` | "Edit Points" | D | |
| `canvas.toggle_grid` | "Show Grid" | | |
| `canvas.toggle_grid_auto` | "Grid Follows Zoom" | | |
| `canvas.toggle_rulers` | "Show Rulers" | | |
| `canvas.toggle_names` | "Show Piece Names" | | |
| `canvas.toggle_lengths` | "Show Segment Lengths" | | |
| `canvas.toggle_autopan` | "Pan at Edges While Dragging" | | |
| `canvas.set_piece_style` | "Piece Style…" | | `style` (`Choice` `opaque`, `transparent`, `monochrome`, `random_colour`, required) |
| `canvas.set_grid_spacing` | "Grid Spacing…" | | `spacing` (mm `0.1..=1000`, required) |

  - `CanvasUiMod` places every `canvas.*` command in the View menu in table order.
  - **Behaviour.** Zoom in and out multiply the zoom by 1.25 about the canvas centre. 100 % is `ACTUAL_ZOOM = 96 / 25.4` points per mm, so `zoom_to { percent }` sets `zoom = ACTUAL_ZOOM × percent / 100`. Zoom to fit uses `Viewport::fit(geometry.bounds(), 0.05)`; zoom to selection fits the union of the selected objects' bounds (all pieces when the selection is empty). The first frame that shows a document fits it when the document has pieces; a document first shown with none keeps the default view, and later changes to it (such as drawing its first piece) never fit the view on their own. After a document change whose new selection lies wholly outside the visible area, the view pans to centre the selection at the same zoom.
  - **Wheel.** When the pointer is over the canvas: notched wheels (line units) zoom by `1.2^lines`, smooth wheels (point units) by `exp(points × 0.0025)`, page units by `1.2^(3 × pages)`, about the pointer. With `NavigationMap::wheel == Pan` the wheel pans instead and Mod+wheel zooms.
  - **Pan.** The `NavigationMap` pan gesture (middle-button drag by default) pans by the pointer delta.
  - **Autopan.** While a primary-button drag started on the canvas is within 24 points of an edge and `autopan` is on, the view pans toward that edge by `(24 − d) × 0.5` points per frame.
  - **Drawing.** The view keeps `PatternGeometry` cached by `(DocumentHandle::raw, revision)` and the document scene cached by `scene_key`. With `gpu_available()` it paints through an `egui_wgpu` paint callback that creates one `CanvasRenderer` per view (kept in `callback_resources` under the view's key, using `GpuTarget::format`), uploads changed scenes in `prepare` and draws in `paint`. Otherwise it draws the same scenes as egui shapes: fills as one `egui::Mesh`, lines as line segments, points as circles and squares. The overlay layer holds the grid and, from Task 18, selection. Labels are egui text in `palette.text`: a piece name, or `Text::CanvasUnnamedPiece` for an empty name; a segment length formatted in display units with their decimals. The palette follows the egui dark-mode flag.
  - **Zoom field.** A combo box in the canvas's bottom-right corner shows `Text::CanvasZoomPercent` and offers `Text::CanvasFitAll`, `Text::CanvasFitSelection`, 25, 50, 100, 200 and 400 %; choosing an entry runs the matching command.
  - **Status bar.** While the canvas status has a cursor, the status bar shows `Text::StatusCursor` with x and y in display units, and `Text::CanvasZoomPercent`.
  - New `Text` variants: `CanvasArea => "canvas.area"` "Pattern canvas"; `CanvasUnnamedPiece => "canvas.unnamed_piece"` "Unnamed piece"; `CanvasZoomPercent => "canvas.zoom_percent"` "{percent} %"; `CanvasFitAll => "canvas.fit_all"` "Fit all"; `CanvasFitSelection => "canvas.fit_selection"` "Fit selection"; `StatusCursor => "status.cursor"` "x {x}  y {y}".
  - Fixtures (documented, in `src/seamwright-ui/src/fixtures.rs`): `Shell::canvas_click(&mut self, at: DVec2)`, `Shell::canvas_drag(&mut self, from: DVec2, to: DVec2, modifiers: Modifiers)` (primary button, at least 8 intermediate moves), `Shell::canvas_wheel(&mut self, at: DVec2, lines: f32)`, `Shell::canvas_pan_drag(&mut self, delta: egui::Vec2)` (middle button), `Shell::run_pattern(&mut self, command: &str, params: &[(&str, Value)])` (runs a command directly on the session and draws a frame). Positions in mm map to the screen through the current `canvas_status().view` and the canvas pane's rectangle.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-ui/src/canvas/tests/view.rs` and `navigation.rs`:

```rust
#[test]
fn the_canvas_is_the_central_panel() {
    let shell = Shell::start();
    assert!(shell.has("Pattern canvas"));
    assert!(shell.has_panel("canvas.pattern"));
    assert!(!shell.has_panel("shell.document"));
    let status = shell.app().canvas_status().unwrap();
    assert_eq!(status.backend, Backend::Cpu);
}

#[test]
fn the_canvas_draws_on_the_cpu_without_a_gpu() {
    let mut shell = Shell::start();
    shell.run_pattern("pattern.create_rectangle", &[("width", Value::mm(100.0)), ("height", Value::mm(50.0))]);
    let status = shell.app().canvas_status().unwrap();
    assert_eq!((status.backend, status.drawn_pieces), (Backend::Cpu, 1));
}

#[test]
fn the_canvas_draws_good_pieces_beside_a_broken_one() {
    let mut shell = Shell::start_with_document(broken_and_good_pieces_file());
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

#[test]
fn view_commands_change_the_view_without_an_undo_step() {
    let mut shell = Shell::start();
    shell.run_pattern("pattern.create_rectangle", &[("width", Value::mm(100.0)), ("height", Value::mm(50.0))]);
    let before = shell.app().canvas_status().unwrap().view;
    let undo = undo_len(&shell);
    shell.press("Mod+Equals");
    assert_close(shell.app().canvas_status().unwrap().view.zoom, before.zoom * 1.25, 1e-9);
    shell.press("Mod+1");
    assert_close(shell.app().canvas_status().unwrap().view.zoom, ACTUAL_ZOOM, 1e-12);
    shell.press("Mod+0");
    assert_close(shell.app().canvas_status().unwrap().view.zoom, before.zoom, 1e-9);
    assert_eq!(undo_len(&shell), undo);
}

#[test]
fn wheel_zoom_keeps_the_point_under_the_cursor() {
    let mut shell = Shell::start();
    let at = dvec2(30.0, -20.0);
    let screen = shell.app().canvas_status().unwrap().view.to_screen(at);
    shell.canvas_wheel(at, 3.0);
    let v = shell.app().canvas_status().unwrap().view;
    assert_close(v.zoom, 1.2f64.powi(3), 1e-9);
    assert_point_close(v.to_world(screen), at, 1e-3);
}

#[test]
fn middle_drag_pans() {
    let mut shell = Shell::start();
    let c = shell.app().canvas_status().unwrap().view.centre;
    shell.canvas_pan_drag(egui::vec2(50.0, 0.0));
    let v = shell.app().canvas_status().unwrap().view;
    assert_close(v.centre.x, c.x - 50.0 / v.zoom, 1e-9);
}

#[test]
fn canvas_settings_persist_across_restarts() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root);
    shell.run_command("canvas.toggle_grid");
    shell.answer_command("canvas.set_grid_spacing", &[("Spacing", "25")]);
    drop(shell);
    let shell = Shell::start_at(&root);
    let s = shell.app().canvas_settings();
    assert!(!s.show_grid);
    assert_close(s.grid_spacing, 25.0, 1e-12);
}
```

`Shell::start_with_document(bytes: Vec<u8>) -> Shell` (opens the bytes as a saved file through `FakeDialogs`), `broken_and_good_pieces_file() -> Vec<u8>` (a native file with one good rectangle and one piece whose outline chain is broken, built through `Editor` and `native::write`), `undo_len(&Shell) -> usize`, `Shell::has_panel(&self, id: &str) -> bool` (a pane shows that panel), `Shell::run_command(&mut self, id: &str)`, `Shell::answer_command(&mut self, id: &str, values: &[(&str, &str)])` (invokes through the palette and answers the prompt) and `#[cfg(test)] pub(crate) fn ShellApp::canvas_settings(&self) -> CanvasSettings` are documented fixtures; add any the m1c `Shell` lacks. In `settings/tests.rs`: `missing_fields_take_their_defaults` (`{"format": "seamwright-canvas", "version": 1, "show_grid": false}` reads with `grid_spacing` 10); `settings_round_trip_through_json`. In `navigation/tests.rs` (pure functions): `wheel_factors_by_unit` (`wheel_factor(WheelUnit::Line, 1.0) = 1.2`, `Point, 100.0` gives `exp(0.25)`, `Page, 1.0` gives `1.2^3`); `autopan_speed_grows_toward_the_edge` (`autopan_delta(rect, pos)` is zero 25 points inside, `(0, 6)` points per frame 12 points from the top edge, signs pointing toward that edge).

- [ ] **Step 2: Run** `cargo test -p seamwright-ui canvas`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases.** `en.json` lines for the new `Text` variants, the `canvas` namespace, panel, commands, parameters and choices. `Before` gains `canvas: Option<CanvasStatus>` and `settings: CanvasSettings`. In `exit_cases/canvas.rs` add one row per command, each checking that the undo length and content are unchanged and that the expected status or setting changed (zoom commands: zoom differs; `zoom_to` with `[("Percent", "200")]`: zoom is `2 × ACTUAL_ZOOM`; modes: mode; toggles: the flag flipped; `set_piece_style` with `[("Style", "Monochrome")]`; `set_grid_spacing` with `[("Spacing", "25")]`). Setup for `zoom_selection`: one rectangle created and selected.
- [ ] **Step 5: Update the skills.** Pattern skill: the canvas view, caching keys, `CanvasShared` and requests, CPU fallback, off-screen selection pan. UI skill: `CanvasMod` and `CanvasUiMod` are built in and registered by `assemble_registry` and `ShellApp::new`.
- [ ] **Step 6: Run** `cargo test --all`, the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS.
- [ ] **Step 7: Manual check.** Run `cargo run -p seamwright`, create a rectangle from the palette, zoom with the wheel, pan with the middle button, and confirm the GPU path draws (status backend shown by a `tracing::info!` at first paint). Report what you saw.
- [ ] **Step 8: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 9: Commit.** `git add src/seamwright-ui .claude/skills Cargo.lock` then `git commit -m "Add the pattern canvas panel with navigation and view commands"`.

---

### Task 18: Canvas selection: click, Shift, box, hover, double-click and keyboard cycling

**Files:**
- Create: `src/seamwright-ui/src/canvas/select.rs`, `src/seamwright-ui/src/canvas/tests/selection.rs`
- Modify: `src/seamwright-ui/src/canvas/{mod.rs, view.rs, shared.rs}`, `src/seamwright-ui/src/canvas/tests/mod.rs`, `src/seamwright-ui/strings/en.json`, `src/seamwright-ui/src/app/tests/exit_cases/canvas.rs`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `src/seamwright-ui/src/canvas/{view.rs, shared.rs, mod.rs}`, `src/seamwright-render/src/canvas/{pick.rs, overlay.rs}`.

**Interfaces:**
- Consumes: Tasks 14 and 17; `PanelContext::set_selection`.
- Produces:
  - **Filters by mode.** Pieces mode picks pieces and internal contours; points mode picks points and segments.
  - **Press classification.** A primary press with no active tool is classified by what `pick` finds under it at tolerance `6 / zoom` mm. Movement under 4 points before release is a click. A drag that starts on empty canvas draws a box (`RubberBand::Box`, autopan on) and selects with `box_select` on release. A drag that starts on an object does nothing in this task (moving arrives with the transform commands).
  - **Click.** No modifier: the selection becomes the hit, or empty on empty canvas. Shift: toggles the hit; an added hit becomes primary. A box with Shift adds its objects.
  - **Double-click** on a point or segment selects its piece.
  - **Hover.** The hit under the pointer is drawn as `OverlayInput::hover`; the selection as `OverlayInput::selection`.
  - **Right-click.** A secondary click on an object opens the shell's context menu for the object `pick_any` finds under it (locked objects included), without changing the selection. A locked target gets one entry that unlocks the object holding the lock: "Unlock" runs `pattern.unlock { objects: [target] }` when the target itself is locked; otherwise "Unlock Piece" or "Unlock Contour" runs it on the locked piece or contour that owns the target. A right-click on empty canvas opens no menu.
  - Command `pattern.unlock` ("Unlock", parameter `objects`: `RefList` of the pattern kinds, required) clears `locked` on each listed object; one run is one undo step. It is registered by `PatternMod` as an internal command: its object list cannot be typed in the parameter prompt and a locked object cannot be selected, so the right-click menu is its only route; Part B's "Unlock All" covers the palette and keyboard.
  - Commands (none changes a document):

| Id | Label | Shortcut |
|---|---|---|
| `canvas.select_next` | "Select Next" | Mod+CloseBracket |
| `canvas.select_previous` | "Select Previous" | Mod+OpenBracket |
| `canvas.clear_selection` | "Clear Selection" | Mod+Shift+A |

  - Next and previous step through the pickable objects of the current mode in ascending id order, wrapping, starting after (or before) the primary: in pieces mode every unlocked piece; in points mode the unlocked points of the primary's piece, or of every piece when nothing is selected.

- [ ] **Step 1: Write the failing tests** in `canvas/tests/selection.rs` (documented helper `two_pieces(shell: &mut Shell) -> (ObjectId, ObjectId)` creates 100 × 100 mm rectangles at the origin and at (200, 0) and zooms to fit; `selection(shell) -> Vec<ObjectId>`):

```rust
#[test]
fn clicking_a_piece_selects_it_and_empty_canvas_clears() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![a]);
    shell.canvas_click(dvec2(150.0, 50.0));
    assert!(selection(&shell).is_empty());
}

#[test]
fn shift_click_toggles() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(50.0, 50.0));
    shell.canvas_click_with(dvec2(250.0, 50.0), Modifiers { shift: true, ..Modifiers::default() });
    assert_eq!(selection(&shell), vec![a, b]);
    shell.canvas_click_with(dvec2(50.0, 50.0), Modifiers { shift: true, ..Modifiers::default() });
    assert_eq!(selection(&shell), vec![b]);
}

#[test]
fn box_selection_needs_full_enclosure() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_drag(dvec2(-10.0, -10.0), dvec2(250.0, 110.0), Modifiers::default());
    assert_eq!(selection(&shell), vec![a]);
}

#[test]
fn points_mode_selects_points_and_double_click_selects_the_piece() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.press("D");
    shell.canvas_click(dvec2(100.0, 100.0));
    let corner = selection(&shell)[0];
    assert_eq!(shell.app().session().active_document().unwrap().editor().document().object(corner).unwrap().kind().to_string(), "pattern.point");
    shell.canvas_double_click(dvec2(100.0, 50.0));
    assert_eq!(selection(&shell), vec![a]);
}

#[test]
fn select_next_cycles_pieces_and_records_no_undo_step() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.press("Mod+Shift+A");
    let undo = undo_len(&shell);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![a]);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![b]);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![a]);
    shell.press("Mod+OpenBracket");
    assert_eq!(selection(&shell), vec![b]);
    assert_eq!(undo_len(&shell), undo);
}
```

`Shell::canvas_click_with(&mut self, at: DVec2, modifiers: Modifiers)` and `Shell::canvas_double_click(&mut self, at: DVec2)` are documented fixtures. `two_pieces` clears the selection the creation commands set before returning.
- [ ] **Step 2: Run** `cargo test -p seamwright-ui selection`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block.
- [ ] **Step 4: Strings and exit cases** for the three commands (setup: two pieces; checks: the selection after the command; no undo step).
- [ ] **Step 5: Update the pattern skill:** press classification, mode filters, tolerance in points divided by zoom.
- [ ] **Step 6: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add src/seamwright-ui .claude/skills` then `git commit -m "Select pieces, points and segments on the canvas"`.

---

### Task 19: Drawing tools and the canvas tool strip

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/tools.rs`, `src/seamwright-cmd/src/builtin/pattern/tools/tests.rs`, `src/seamwright-ui/src/canvas/tool_input.rs`, `src/seamwright-ui/src/canvas/tests/tools.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/mod.rs`, `src/seamwright-ui/src/canvas/{mod.rs, view.rs}`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/icons/tests.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md` (tools), `src/seamwright-cmd/src/builtin/pattern/{mod.rs, create.rs}`, `src/seamwright-ui/src/canvas/{view.rs, select.rs}`, `src/seamwright-ui/src/icons.rs`, `src/seamwright-ui/src/tool_bar.rs`.

**Interfaces:**
- Consumes: Tasks 7, 11, 12, 16, 17, 18.
- Produces:
  - Four `ToolDef`s registered by `PatternMod` (constants `TOOL_POLYGON`, `TOOL_RECTANGLE`, `TOOL_ELLIPSE`, `TOOL_FREEHAND`):

| Id | Label | Shortcut | Command | Options |
|---|---|---|---|---|
| `pattern.polygon` | "Polygon Piece" | P | `pattern.create_polygon` | `mirror`, `name` |
| `pattern.rectangle` | "Rectangle Piece" | R | `pattern.create_rectangle` | `count`, `interval`, `angle`, `name` |
| `pattern.ellipse` | "Ellipse Piece" | E | `pattern.create_ellipse` | `count`, `interval`, `angle`, `name` |
| `pattern.freehand` | "Freehand Piece" | F | `pattern.create_freehand` | `tolerance`, `name` |

  - Each option has the same definition as the command parameter of that name. Prompts are messages registered as `MessageDef`s: `pattern.prompt_polygon_first` "Click to place the first point.", `pattern.prompt_polygon_next` "Click to add a corner, drag for a curve handle, Alt+click for a curve point. Click the first point or press Enter to close.", `pattern.prompt_shape_first` "Drag a shape, or click its first corner. Shift keeps it square or round. Alt draws from the centre.", `pattern.prompt_shape_second` "Click the opposite corner.", `pattern.prompt_freehand` "Drag to draw the outline.".
  - **Polygon tool.** Accepts `Pointer { stream: false, anchor: last vertex }`, `Value { name: length }` (mm, the next edge's length), `Back` when it has a vertex, and `Confirm` when it has 3 or more. A click places a vertex at `press`: `curve` with Alt held, else `corner`. A drag places a `bezier` vertex at `press` with handle `release − press` (a drag shorter than `tolerance` counts as a click). A typed length makes the next vertex lie at that distance from the last vertex toward the click (a click on the last vertex is rejected with `OutOfRange { what: "length" }`). A click within `tolerance` of the first vertex with 3 or more vertices, or `Confirm`, finishes. `Back` removes the last vertex. The length is typed in the status-bar value editor: `ToolDef` gains `values: ParamSchema`, the typed values a tool's prompt can ask for that are not parameters of its command, and the editor reads a `PickKind::Value` name from the command's parameters, then from the tool's `values`. The polygon tool's `values` holds `length` (type Length, mm, greater than 0, label "Edge length"). It finishes with `vertices`, `kinds`, `handles` and its options. Preview: the placed vertices and the cursor as an open polyline, and a point at each vertex.
  - **Rectangle and ellipse tools.** Accept `Pointer { stream: false, anchor: None }`. A drag gives both corners from `press` and `release`; a click stores the first corner and the next pointer input gives the second from its `press`. On the input that completes the shape: Shift makes the sides equal (the larger of the two, keeping each side's sign); Alt makes the first point the centre. A width or height under 0.01 mm is rejected with `OutOfRange { what: "size" }` and the tool returns to waiting for a first corner. The rectangle finishes with `width`, `height`, `corner` (the lower-left corner) and its options; the ellipse with `width`, `height`, `centre`. Preview: the shape's outline from the stored corner to the cursor.
  - **Freehand tool.** Accepts `Pointer { stream: true, anchor: None }`. A drag with 3 or more samples finishes with `samples` and its options; anything else is rejected with `TooFewPoints { needed: 3, found }`.
  - **Canvas tool input** (`tool_input.rs`). While a tool is active and its prompt accepts `Pointer`, primary presses go to the tool, not to selection. During a drag the canvas collects samples (for `stream`) whenever the pointer moved at least 0.5 points, draws the drag (the sample polyline, or a line from press to cursor) on the overlay, and autopans. With Shift held and an `anchor`, the release (and a click's press) is snapped to the nearest 45° direction from the anchor at the same distance. On release it sends one `ToolInput::Pointer` with `dragged` true when the pointer moved 4 points or more and `tolerance = 6 / zoom` mm. The tool's `Preview` shapes draw on the overlay. A rejection shows its message in the status line.
  - **Tool strip.** A vertical strip of buttons along the canvas's left edge: the two mode commands, the four tools, then `pattern.create_circle` and `pattern.create_spiral` (which open their parameter prompts). Each button shows its icon in the `icons` font, has the item's translated label as accessible name and its label plus shortcut as tooltip, and is highlighted while its mode or tool is active. A click runs the command through `invoke` or starts the tool through `start_tool`. The strip's group has the accessible name `Text::CanvasToolStrip` "Drawing tools".
  - New icons, each named after its Font Awesome Free solid icon: `Icon::ARROW_POINTER` (`'\u{f245}'`), `BEZIER_CURVE` (`'\u{f55b}'`), `DRAW_POLYGON` (`'\u{f5ee}'`), `VECTOR_SQUARE` (`'\u{f5cb}'`), `CIRCLE` (`'\u{f111}'`), `SIGNATURE` (`'\u{f5b7}'`), `CIRCLE_DOT` (`'\u{f192}'`), `HURRICANE` (`'\u{f751}'`). `Icon::ALL` lists all 15. Unverified: these code points; the glyph test confirms each against the bundled font. A code point the font lacks is looked up by icon name in the bundled release's metadata (fetch the same release into `temp/` as the font's provenance row records) and corrected; never substitute another icon set.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-cmd/src/builtin/pattern/tools/tests.rs` drives each tool through `Session::start_tool` and `tool_input` (documented helpers `click(at) -> ToolInput`, `drag(from, to, modifiers) -> ToolInput`, `stroke(points) -> ToolInput`):

```rust
#[test]
fn the_polygon_tool_builds_corners_curves_and_bezier_vertices() {
    let mut s = pattern_session();
    s.start_tool(&tool("pattern.polygon"), &ParamValues::new()).unwrap();
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(100.0, 0.0))).unwrap();
    s.tool_input(click_with(dvec2(120.0, 50.0), Modifiers { alt: true, ..Modifiers::default() })).unwrap();
    s.tool_input(drag(dvec2(100.0, 100.0), dvec2(70.0, 100.0), Modifiers::default())).unwrap();
    s.tool_input(click(dvec2(0.0, 100.0))).unwrap();
    assert_eq!(s.tool_input(click(dvec2(0.2, 0.1))).unwrap(), ToolProgress::Finished);
    let g = geometry(&s);
    let shapes: Vec<SegmentShape> = g.pieces()[0].outline.edges.iter().map(|e| e.shape).collect();
    assert_eq!(shapes, [SegmentShape::Line, SegmentShape::Spline, SegmentShape::Bezier, SegmentShape::Line]);
}

#[test]
fn back_removes_the_last_vertex_and_a_typed_length_places_the_next() {
    let mut s = pattern_session();
    s.start_tool(&tool("pattern.polygon"), &ParamValues::new()).unwrap();
    s.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(5.0, 5.0))).unwrap();
    s.tool_input(ToolInput::Back).unwrap();
    s.tool_input(ToolInput::Value { name: pn("length"), value: Value::mm(80.0) }).unwrap();
    s.tool_input(click(dvec2(10.0, 0.0))).unwrap();
    s.tool_input(click(dvec2(40.0, 60.0))).unwrap();
    assert_eq!(s.tool_input(ToolInput::Confirm).unwrap(), ToolProgress::Finished);
    let g = geometry(&s);
    let v = g.pieces()[0].outline.vertices();
    assert_point_close(g.point(v[1]).unwrap(), dvec2(80.0, 0.0), 1e-9);
}

#[test]
fn rectangle_tool_drags_clicks_squares_and_centres() {
    let mut s = pattern_session();
    s.start_tool(&tool("pattern.rectangle"), &ParamValues::new()).unwrap();
    s.tool_input(drag(dvec2(10.0, 10.0), dvec2(110.0, 60.0), Modifiers::default())).unwrap();
    let mut s2 = pattern_session();
    s2.start_tool(&tool("pattern.rectangle"), &ParamValues::new()).unwrap();
    s2.tool_input(click(dvec2(0.0, 0.0))).unwrap();
    s2.tool_input(click_with(dvec2(30.0, 50.0), Modifiers { shift: true, alt: true, ..Modifiers::default() })).unwrap();
    let a = geometry(&s).pieces()[0].bounds;
    assert_point_close(a.min, dvec2(10.0, 10.0), 1e-12);
    assert_point_close(a.max, dvec2(110.0, 60.0), 1e-12);
    let b = geometry(&s2).pieces()[0].bounds;
    assert_point_close(b.min, dvec2(-50.0, -50.0), 1e-12);
    assert_point_close(b.max, dvec2(50.0, 50.0), 1e-12);
}

#[test]
fn a_zero_size_shape_is_rejected_and_the_tool_continues() {
    let mut s = pattern_session();
    s.start_tool(&tool("pattern.ellipse"), &ParamValues::new()).unwrap();
    let err = s.tool_input(drag(dvec2(10.0, 10.0), dvec2(60.0, 10.0), Modifiers::default())).unwrap_err();
    assert_eq!(err, ToolError::Rejected(PatternError::OutOfRange { what: "size" }.message()));
    assert_eq!(s.active_tool(), Some(&tool("pattern.ellipse")));
    assert_eq!(s.tool_input(drag(dvec2(0.0, 0.0), dvec2(40.0, 20.0), Modifiers::default())).unwrap(), ToolProgress::Finished);
}

#[test]
fn the_freehand_tool_finishes_with_its_samples() {
    let mut s = pattern_session();
    s.start_tool(&tool("pattern.freehand"), &ParamValues::new()).unwrap();
    let ring: Vec<DVec2> = (0..120).map(|i| { let a = i as f64 * std::f64::consts::TAU / 120.0; dvec2(40.0 * a.cos(), 40.0 * a.sin()) }).collect();
    assert_eq!(s.tool_input(stroke(&ring)).unwrap(), ToolProgress::Finished);
    assert_eq!(geometry(&s).pieces().len(), 1);
}
```

`src/seamwright-ui/src/canvas/tests/tools.rs`:

```rust
#[test]
fn drawing_a_rectangle_on_the_canvas_creates_one_undo_step() {
    let mut shell = Shell::start();
    shell.press("R");
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(80.0, 40.0), Modifiers::default());
    assert_eq!(undo_len(&shell), 1);
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

#[test]
fn shift_constrains_polygon_edges_to_45_degrees() {
    let mut shell = Shell::start();
    shell.press("P");
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click_with(dvec2(50.0, 47.0), Modifiers { shift: true, ..Modifiers::default() });
    shell.canvas_click(dvec2(60.0, 0.0));
    shell.press("Enter");
    let g = pattern_geometry(&shell);
    let v = g.pieces()[0].outline.vertices();
    let p = g.point(v[1]).unwrap();
    assert_close(p.x, p.y, 1e-6);
}

#[test]
fn the_tool_strip_names_and_starts_its_tools() {
    let mut shell = Shell::start();
    for label in ["Select Pieces", "Edit Points", "Polygon Piece", "Rectangle Piece", "Ellipse Piece", "Freehand Piece", "New Circle Piece…", "New Spiral Piece…"] {
        assert!(shell.has(label), "{label}");
    }
    shell.click("Freehand Piece");
    assert_eq!(shell.app().session().active_tool().map(|t| t.to_string()), Some("pattern.freehand".into()));
}
```

`pattern_geometry(&Shell) -> PatternGeometry` is a documented fixture. Canvas positions in these tests are snapped to the screen grid, so the 45° test compares with 1e-6 mm after the constraint.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd tools` and `cargo test -p seamwright-ui canvas`. Expected: FAIL.
- [ ] **Step 3: Implement** to the Interfaces block. Add the tool keys (`tool.<id>`, `param.tool.<id>.<param>`, choice keys) and `Text::CanvasToolStrip` to `en.json`.
- [ ] **Step 4: Update the pattern skill:** the tools, the rule that the canvas applies the Shift constraint and the tool applies square and centre modifiers, and pointer tolerance in mm.
- [ ] **Step 5: Run** `cargo test --all` and the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add src .claude/skills` then `git commit -m "Add the drawing tools and the canvas tool strip"`.

---

### Task 20: Part A exit: draw, select, save and reload; finish the render skill

**Files:**
- Create: `src/seamwright-cmd/src/builtin/pattern/create/tests/round_trip.rs`, `src/seamwright-ui/src/canvas/tests/exit.rs`
- Modify: `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`, `src/seamwright-ui/src/canvas/tests/mod.rs`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-ui/SKILL.md`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map states)
- Read first: `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-render/SKILL.md`, `src/seamwright-ui/src/app/tests/exit.rs` (the m1c save and reload test), `src/seamwright-cmd/src/builtin/pattern/create/tests/mod.rs`.

**Interfaces:**
- Consumes: Tasks 1-19.
- Produces: the Part A exit tests and finished render skill. No production code changes unless a test exposes a defect (fix it in the module at fault and say which in the report).

- [ ] **Step 1: Write the tests.** `round_trip.rs`:

```rust
#[test]
fn created_pieces_round_trip_through_the_native_format() {
    let mut s = pattern_session();
    run(&mut s, "pattern.create_rectangle", &[("width", Value::mm(100.0)), ("height", Value::mm(50.0)), ("count", Value::Int(2))]).unwrap();
    run(&mut s, "pattern.create_ellipse", &[("width", Value::mm(60.0)), ("height", Value::mm(30.0)), ("centre", Value::Point(dvec2(300.0, 0.0)))]).unwrap();
    run(&mut s, "pattern.create_circle", &[("size", Value::mm(40.0)), ("centre", Value::Point(dvec2(400.0, 0.0)))]).unwrap();
    run(&mut s, "pattern.create_polygon", &[("vertices", points(&[(0.0, 200.0), (80.0, 210.0), (60.0, 290.0)])), ("kinds", choices(&["corner", "bezier", "curve"])), ("handles", points(&[(0.0, 0.0), (10.0, 15.0), (0.0, 0.0)]))]).unwrap();
    run(&mut s, "pattern.create_spiral", &[("width", Value::mm(5.0)), ("pitch", Value::mm(10.0)), ("length", Value::mm(400.0)), ("centre", Value::Point(dvec2(600.0, 0.0)))]).unwrap();
    run(&mut s, "pattern.create_freehand", &[("samples", points(&[(700.0, 0.0), (760.0, 10.0), (750.0, 70.0), (705.0, 60.0)]))]).unwrap();
    let doc = s.active_document().unwrap().editor().document().clone();
    let catalog = s.registry().catalog().clone();
    let bytes = native::write(&doc, None, &catalog).unwrap();
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert_eq!(loaded.document.content(), doc.content());
    let (a, b) = (PatternGeometry::build(&doc), PatternGeometry::build(&loaded.document));
    assert_eq!(a.pieces().len(), 7);
    for (p, q) in a.pieces().iter().zip(b.pieces()) {
        assert_eq!(p.outline.path.flatten(0.01), q.outline.path.flatten(0.01));
        assert_eq!(p.outline.path.length().to_bits(), q.outline.path.length().to_bits());
    }
}
```

`src/seamwright-ui/src/canvas/tests/exit.rs`:

```rust
#[test]
fn pieces_drawn_on_the_canvas_save_and_reload_identically() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.press("R");
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(120.0, 60.0), Modifiers::default());
    shell.press("P");
    for at in [dvec2(200.0, 0.0), dvec2(280.0, 10.0), dvec2(260.0, 90.0)] { shell.canvas_click(at); }
    shell.press("Enter");
    shell.press("Escape");
    shell.press("V");
    shell.canvas_drag(dvec2(-20.0, -20.0), dvec2(300.0, 110.0), Modifiers::default());
    assert_eq!(selection(&shell).len(), 2);
    let path = shell.root().join("pieces.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    dialogs.answer_open(Some(path));
    shell.click("File");
    shell.click("Open…");
    let docs: Vec<Document> = shell.app().session().documents().map(|(_, d)| d.editor().document().clone()).collect();
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].content(), docs[1].content());
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 2);
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd round_trip` and `cargo test -p seamwright-ui canvas::tests::exit`. Expected: PASS. A failure is a defect in an earlier task's code: fix it there, never in the test's expectations.
- [ ] **Step 3: Finish the render skill** from the code: module map, seams (`build_scene`, `build_overlay`, `pick_all`, `CanvasRenderer`), invariants (no window code; origin cell; document layer keyed by `SceneKey`; overlay rebuilt per frame; CPU fallback draws the same scenes), gotchas (premultiplied colours, byte layouts, GPU tests and CI adapters). Update the pattern skill with the Part A state (kinds, ops, commands, tools, canvas modes and selection) and the UI skill with the canvas host. Set the core crate map states for `seamwright-geom` and `seamwright-render`. Measure each `SKILL.md` (under 20,000 characters).
- [ ] **Step 4: Run** `cargo test --all`, the five push-tier Rust commands, `cargo build --release` and `pnpm lint:binary-size`. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Clean up** with `trash temp/*` for folders this plan's tests created, then commit: `git add src .claude/skills` then `git commit -m "Prove pieces drawn on the canvas save and reload identically"`.

---

## Model/Effort directives

- Execution method: parallel (parallel-subagent-development).
- Loop owner: the mainline session.
- Builders: `seamwright-coder`, escalating to `seamwright-coder-opus`. Group reviews: `seamwright-spec-reviewer` and `seamwright-code-reviewer` as a pair. Final review: `sdd-final-reviewer`. No dispatch passes a model or effort.

## Stop kinds

- A crate outside the Global Constraints dependency list is needed: stops this lane.
- Task 15 Step 4 finds two `wgpu` versions: stops this lane.

## Buddy-check directives

- No task is flagged. A task that shows high-risk signals stops its lane and goes to the owner.
