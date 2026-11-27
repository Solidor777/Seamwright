---
name: seamwright-codebase-pattern
description: Use before reading, planning, implementing or reviewing code under src/seamwright-doc/src/pattern/, src/seamwright-cmd/src/builtin/pattern/ or src/seamwright-ui/src/canvas/, or any code that creates, edits, selects or draws pattern pieces. Holds the pattern model's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the pattern domain

The pattern domain is the sewing-pattern model stored in the document, the commands that edit it and the canvas that draws it. Load `seamwright-codebase-core` first for the project-wide rules, and `seamwright-codebase-doc` for the document crate the model sits on.

## Seams

- **Five kinds** (module `seamwright_doc::pattern`, not re-exported at the crate root): `pattern.point`, `pattern.segment`, `pattern.contour`, `pattern.piece` and `pattern.guide`. `kind_schemas` is their one definition; `PatternKinds` holds their ids. A mod registers them under the section `NAMESPACE` at `SECTION_VERSION`.
- **Typed views** (`PointView`, `SegmentView`, `ContourView`, `PieceView`, `GuideView`): each has `read(&Object)` and returns `PatternError::WrongKind` for another kind or `PatternError::BadValue` for a value of the wrong type. Code reads pattern objects through views, never by parameter name.
- **`segment_curves`**: the one place a segment's shape and handles become curves. Callers pass the resolved end points and via points. A geometry refusal comes back as the `GeomError` unchanged.
- **`PatternGeometry::build`**: the one reader of a whole document. It assembles every `pattern.piece` in ascending id order into `PieceGeom`, `ContourGeom` and `EdgeGeom` values and reads the guides. Lookups: `piece`, `contour`, `edge`, `point`, `owner`, `is_locked`, `issues_for`, `bounds`. `is_locked(id)` is true when the object, or a piece or contour that owns it, has `locked` set (guides and via points included) and false for an id the geometry does not hold; picking reads it for every kind. An `EdgeGeom::curves` range indexes the contour `path` curves that segment produced.
- **`PatternError`**: every pattern failure. `message` builds a `Message` keyed `pattern.error_<key>`; `ERROR_KEYS` lists the keys and `english` gives each one's text for `MessageDef` registration.
- **`PatternMod`** (module `seamwright_cmd::builtin::pattern`, namespace `pattern`, in `builtin_mods`): registers the section at `SECTION_VERSION`, every kind of `kind_schemas`, one `MessageDef` per `ERROR_KEYS` entry (`pattern.error_*`, English from `PatternError::english`) and the creation commands (`pattern.create_rectangle`, `pattern.create_ellipse`, `pattern.create_circle`, `pattern.create_polygon`, `pattern.create_spiral`, `pattern.create_freehand`).
- **`ops`** (`builtin::pattern::ops`): the one way commands build and read geometry. `ContourDesc` and `PieceDesc` are plain data; `insert_contour` and `insert_piece` write them, `read_contour` and `read_piece` read them back, `ContourDesc::to_path` builds curves through `segment_curves`. `From<PatternError> for CommandError` lives there.

- **The canvas view** (`seamwright-ui/src/canvas/`, panel `canvas.pattern`, centre). `CanvasView` follows the active document handle: it resets its `Viewport` when the handle changes, fits the pieces (margin 0.05) on the first frame that has bounds and a non-empty canvas, and after an edit pans to the selection's bounds only when they miss `Viewport::visible`. Caches: the `PatternGeometry` by `(handle, revision)`; the document scene by `SceneKey` plus the dark flag; the grid scene by the whole `Viewport` plus the grid settings plus the dark flag. A rebuilt scene takes a new generation, and each view's GPU renderer uploads a layer only when its generation differs.
- **`CanvasShared` and requests.** A command body only sees the session, so each `canvas.*` command posts a `CanvasRequest` to the `CanvasShared` the shell and the view share. A request that changes a setting (toggles, piece style, grid spacing) applies at once and marks the settings changed, so it works with no canvas shown; the shell then writes `canvas.json` (format `seamwright-canvas`). A request that moves the view (zoom, mode) waits for the next canvas frame; the shell asks for a repaint while one waits. `CanvasStatus` is the last frame's mode, `Viewport`, pointer position in mm, `Backend` and drawn piece count.
- **CPU fallback.** With `PanelContext::gpu_available` false the view draws the same scenes with `egui` shapes (`paint_cpu`); otherwise a paint callback keeps one `CanvasRenderer` per view in the render state's callback resources, created from the `GpuTarget` format that `gpu::attach` stores.

## Invariants

- One object per point, segment, contour and piece. A point is shared by the segments that meet at it.
- Each segment is owned by one contour, each contour by one piece, each piece by the document.
- A handle is an offset from its own end point: `handle_start` from the segment's start, `handle_end` from its end. A conic's control point is `start + handle_start`.
- The pattern plane is y up. Lengths are millimetres and angles radians, both `f64`.
- **`check_pieces` goes last in every command**, inside the `edit_active` closure on `tx.document()`. Insertion never validates, so a piece the build would drop refuses with its `pattern.error_*` message and the run rolls back with no undo step.
- **Replication.** Copy `k` of a created piece sits at `k × (extent + interval)` mm along the angle, where `extent` is `extent_along` of the outline (exact curve bounds of the outline rotated by the negative angle). Copy 0 keeps the `name` parameter and copy `k ≥ 1` is named `"<name> <k + 1>"` (`copy_name`); an empty name stays empty on every copy; every created piece is selected, the last one primary.

## Gotchas

- **Polygon, spiral and freehand creation** make one selected piece with no copies. A polygon's `curve` vertices are via points of the spline on their edge, and a mirrored vertex has its handle negated as well as reflected because the reflected half is travelled backwards. The spiral's Archimedean curve is the inner edge for `side = outside` and the outer edge for `inside`; the other edge is its offset, and the turns for a measured offset edge come from a bracketed Newton solve (`offset_edge_angle`).
- **The build is lenient.** `PatternGeometry::build` never fails. A piece whose outline has a missing or wrong-kind object, a broken chain, no segments, an open outline, a non-outline role, a geometry refusal or an object another piece owns is left out of `pieces` with a `Severity::Error` issue whose object is the piece. An internal contour with the same faults, an open hole, or the role `outline` is left out of `internals` with an error issue whose object is the contour. `issues_for(piece)` yields both. A guide that fails to read gets an error issue filed under no piece, so `issues_for` never returns it; read `issues()` for it. The piece bounds cover the outline and the kept internals only. The build itself refuses nothing; commands refuse through `check_pieces` (see Invariants).
- **Internals outside the outline are warnings.** A kept internal or hole contour with a point outside the outline (flattened at 0.01 mm, within 0.01 mm counts as on) gets `Severity::Warning` `OutsideOutline` and stays in `internals`.
- **Ownership index.** `owner` maps the piece to `{piece, None, None}`, a contour, vertex point to `{piece, Some(contour), None}`, and a segment or a via point to `{.., segment: Some(segment)}`. Only kept objects are indexed. An object claimed by an earlier kept piece or contour is `OwnedTwice` for the later one, so a point shared by two contours is refused; segments of one contour may share points. An internal contour that an earlier piece already owns is dropped alone: the later piece is kept and its `issues_for` holds `OwnedTwice` with the contour as object.

- A zero spline handle means automatic: `segment_curves` passes `None` to `catmull_rom`. A line ignores handles, and a Bezier or conic uses them as given, zero included.
- `PatternError` keys are message keys prefixed `error_`, so they never collide with a command id in the same namespace.
- Required references (a segment's end points, a piece's outline) have no default, so inserting such an object without them fails the schema.
- Every kind has a `locked` flag. Views read it; refusing an edit on a locked object is the commands' job. `PatternGeometry::is_locked` is the one lock lookup for kept objects; canvas picking honours it for all five kinds, and `pick_any` ignores it so a right-click finds a locked object.

## Tests and fixtures

- Command tests: `builtin/pattern/ops/tests.rs` and `builtin/pattern/create/tests/` (helpers `pattern_session`, `run`, `geometry`, `snapshot`, `undo` in its `mod.rs`). Exit-case rows: `seamwright-ui/src/app/tests/exit_cases/pattern.rs`.
- Tests sit beside each file: `pattern/kinds/tests.rs`, `pattern/views/tests.rs`, `pattern/error/tests.rs` and `pattern/geometry/tests.rs`.
- Canvas tests: `seamwright-ui/src/canvas/tests/` (`view.rs`, `navigation.rs`), `canvas/settings/tests.rs`, `canvas/navigation/tests.rs`; exit rows in `exit_cases/canvas.rs`. Fixtures `Shell::run_pattern`, `start_with_document`, `broken_and_good_pieces_file`, `canvas_wheel`, `canvas_pan_drag`, `answer_command`.
- Fixtures are in the document crate's private `fixtures` module: `pattern_catalog`, `insert_point`, `insert_line`, `insert_rect_piece`, `segment_view`, `assert_close` and `assert_point_close`.
