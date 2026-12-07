---
name: seamwright-codebase-render
description: Use before reading, planning, implementing or reviewing code under src/seamwright-render/, or code that draws, picks or snaps on the 2D canvas. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the render crate

The render crate turns the assembled pattern geometry into data the canvas draws. Load `seamwright-codebase-core` first for the project-wide rules, and `seamwright-codebase-pattern` for the geometry it reads.

## Module map

Under `seamwright_render::canvas`, each with its own tests beside it: `viewport` (`Viewport`), `style` (`Rgba`, `CanvasPalette`, `PieceStyle`, `DisplayOptions`), `scene` (`build_scene`, `scene_key`, `grid_lines`, `guide_lines`, the instance types), `pick` (`pick_all`, `pick`, `pick_any`, `box_select`, `lasso_select`), `overlay` (`build_overlay`, `OverlayInput`) and `gpu` (`CanvasRenderer`, `ViewUniform`, `canvas.wgsl`). The interface crate's `canvas` module is the only caller.

Under `seamwright_render::view3d`: `camera` (`Camera`, `Camera::from_pose`, `Camera::fixed`, `ray`, `project`, `pixel_size_at`), `navigate` (`orbit`, `pan`, `zoom`, `frame`, `side_camera`, `bounding_sphere`, `orbit_pivot`, `PivotMode`, `GizmoAxes`), `pick` (`pick`, `first_hit`, `selection_centre`), `gizmo` (`Gizmo`, `GizmoPointer`, `GizmoSnap`, `GizmoDrawing`, hit tests and drag maths) and `gpu` (`View3dRenderer`, `DEPTH_FORMAT`, `MESH_TOLERANCE_MM`, `view3d.wgsl`), with tests beside each. Camera, navigate, pick and gizmo are pure functions with no window or GPU; the scene skill (`seamwright-codebase-scene`) holds their rules.

## Seams

- **`build_scene`** (module `seamwright_render::canvas`): `PatternGeometry`, a `Viewport`, `DisplayOptions` and a `CanvasPalette` in; a `CanvasScene` of fill vertices, line instances, point instances and labels out. It is the only reader of `PatternGeometry` for drawing.
- **`Viewport`**: the maths between pattern space (millimetres) and the canvas (points). `to_screen`, `to_world`, `zoom_about`, `pan_pixels`, `fit`, `visible` and `zoom_band` live here and nowhere else.
- **`scene_key`**: what a scene depends on (document revision, zoom band, origin cell, display options). A caller rebuilds the scene only when the key changes.
- **`pick_all` / `pick` / `pick_any`**: the objects under a pointer position. Order is class (handles, points, segments, guides, contours, pieces), then distance, then higher id first. `pick_any` follows the same order and tie-break but also hits locked objects and returns the best one; the canvas uses it only to find the target of a right-click. A handle is a hit only for a segment in `handles_of`. `box_select` and `lasso_select` return objects entirely inside the region (exact curve bounds for a box, points flattened at 0.1 mm with the even-odd rule for a lasso), ids ascending.
- **`build_overlay`**: selection and hover highlights, handles of selected Bezier and conic segments, the rubber band, preview lines and snap markers, as a `CanvasScene` with the same origin cell as the document scene.
- **`snap::constrain_angle(anchor, point, step)`** (module `seamwright_render::canvas::snap`): the point at the same distance from `anchor` on the nearest multiple of `step` radians. The tool-input Shift constraint (45 degrees) and the object-drag constraint call it.
- **`snap::snap(geom, cursor, view, settings, exclude)`**: one arbiter. Candidates within `tolerance_px / view.zoom` mm of the cursor compete (vertices, via points, edge midpoints at half the edge length, crossings from `Curve::intersect` between curves whose expanded bounds hold the cursor, the nearest point on a curve, guides, guide crossings, the grid node); objects in `exclude` and anything `is_locked` are skipped. The winner has the best `SnapKind` (declaration order is the priority: Vertex, Intersection, Midpoint, CurvePoint, GuideCrossing, Guide, OnSegment, Grid), then the least distance. When no hit or a hit of kind `OnSegment` or `Grid` wins and `smart_guides` is set, x and y each take the coordinate of the nearest vertex whose coordinate is within the tolerance (independently), with one `SmartGuide` per axis; the `hit` is kept and `point` is the final position. Vertices for smart guides are used even when `geometry` is off. The grid node is the nearest multiple of `SnapSettings::snap_step` from the origin, a step that is its own setting: it does not read the zoom, the drawn grid (`grid_step`, `grid_lines`) or whether the grid is shown, and a node is offered whenever `grid` is set. `snap_step` must be positive and finite (the interface parser and the settings file enforce it).
- **`gpu::CanvasRenderer`** (module `seamwright_render::canvas::gpu`): draws a `CanvasScene` with wgpu into a render pass the caller supplies. Two layers, `Layer::Document` then `Layer::Overlay`; `upload` replaces a layer's buffers (they grow, never shrink), `set_view` sets its `ViewUniform`, `paint` draws document fills, lines, points, then the overlay's. One WGSL file, `canvas.wgsl`, with a vertex and fragment entry point per primitive.
- **`grid_step`**: the drawn grid step in millimetres for a spacing and auto-adjust flag at the view's zoom, or `None` when no lines are drawn; the one place the rule lives. Only `grid_lines` uses it; grid snapping uses `snap_step`.
- **`handle_point`**: the position of a Bezier or conic segment's handle; the pick and the overlay use it, and a handle drag reads it for its grabbed point.
- **Rulers are not drawn here.** The interface crate computes ticks in display units and paints the strips (`canvas/rulers.rs`); this crate supplies only `guide_lines`, `grid_step` and `snap`.
- **`grid_lines`**: grid lines as `LineInstance` values, built each time the overlay scene is rebuilt; they are not part of the document scene.
- **`guide_lines`**: one `LineInstance` per guide, each reaching past the corners of `Viewport::visible` (colour `palette.guide`, `palette.locked` when `is_locked`), none when `DisplayOptions::show_guides` is off. It depends on the visible box, so the interface crate builds it with the overlay scene; `build_scene` draws no guide.

## Invariants

- The CPU fallback in the interface crate draws the same `CanvasScene` values the GPU renderer uploads, so a scene is the one drawing description for both backends.
- `build_overlay` returns a fresh scene on every call. The interface crate's `CanvasView` caches that scene (with the grid lines) by the geometry handle and revision, the `OverlayInput`, the whole `Viewport`, the grid settings and the dark flag; only the document scene is keyed by `SceneKey`.
- No window or egui code. The crate depends on `seamwright-geom` and `seamwright-doc` among workspace crates.
- Every position in a scene is `(p - origin)` as `f32`, where `origin` is 1000 mm times the origin cell of the view (`round(centre / 1000)`). Labels carry absolute millimetre positions in `f64`.
- The document layer is keyed by `SceneKey`: anything that changes the scene must change the key, or the cached scene goes stale.
- Curves flatten at a tolerance tied to the zoom band, a quarter of a point at the band's largest zoom, so a scene stays valid inside its band.
- A piece whose outline cannot be triangulated (a self-intersecting outline) keeps its lines and has no fill; the scene never fails.

- A locked object of any kind (piece, contour, segment, point, guide) and anything owned by a locked piece or contour is never picked, box selected or lasso selected. Every check reads `PatternGeometry::is_locked`; only `pick_any` skips it.

## GPU renderer

- Byte layouts (native endianness, no padding): fill vertex 12 bytes, line instance 24, point instance 20 (shape u32: disc 0, square 1, ring 2), `ViewUniform` 32 (scale, offset, viewport in physical pixels, pixels per point, one float of padding). `fill_bytes`, `line_bytes`, `point_bytes` pack them; the WGSL attribute locations must match.
- `ViewUniform::new` maps a scene position to clip space as `q * scale + offset`; line widths and point radii are points, scaled by pixels per point in the shader.
- Pipelines blend premultiplied alpha, one sample, no stencil, for the target format given to `CanvasRenderer::new`. Its third argument is the pass's depth format: `Some` makes every pipeline declare it with depth compare `Always` and depth writes off, so the canvas never hides or is hidden by depth; `None` is for a pass with no depth attachment (the window's pass, `GpuTarget::depth_format`).
- **`view3d::Camera`.** Its `projection` is the document crate's `Projection`: a vertical field of view in radians (perspective) or a view height in millimetres (orthographic). `Camera::projection(aspect)` and `Camera::ray` build the matrix and the pointer ray for either; an orthographic ray has the view direction and starts on the plane through the eye. `pixel_size_at` is depth-free under orthographic projection. `first_hit(solids, ray)` is the nearest hit point of a ray and serves the Smart pivot and the wheel zoom. The navigation functions in `navigate.rs` take the camera as it was at the start of a gesture and return a new one.
- **`view3d::View3dRenderer`** (module `seamwright_render::view3d`, file `view3d/gpu/mod.rs`, shaders `view3d.wgsl`): draws a `View3dScene` (`SceneSolid` list, a `GizmoDrawing` and a `DisplayMode`) into a pass with a `DEPTH_FORMAT` (`Depth32Float`) attachment and one sample, in order: solids (meshed at `MESH_TOLERANCE_MM`, depth `Less`; Lit culls back faces with Lambert light at the eye, Shaded the same faces with the colour unchanged via `shaded_fs`, Wireframe the three edges of every mesh triangle as a line list through `flat_fs`, no faces), the 41 by 41 line ground grid (depth `Less`), then the gizmo (depth `Always`, no writes). `set_camera` takes the viewport in points; its aspect ratio drives the projection. It reuses `canvas::gpu::GrowBuffer`. Offscreen tests render a square target, so a point sideways of the view axis by more than tan(22.5 degrees), about 0.41, of its depth along the view projects off screen (a 45 degree vertical field of view; for `Camera::fixed()` the target at depth 2236 mm has a limit of about 926 mm sideways). An orthographic camera shows a width of `height * aspect` at every depth.
- Tests that need an adapter (`canvas/gpu/tests.rs`, `view3d/gpu/tests.rs`) call `gpu_device` from `fixtures.rs`, which requests one device per test process (a device per test stalled the process when many tests ran at once on Windows) from a normal adapter, then the fallback (software) adapter, and panics with "no GPU adapter; on Linux install the Mesa software Vulkan driver" when neither exists. `render_offscreen` draws to an `Rgba8UnormSrgb` texture cleared to white and reads it back; `block_on` (also in `fixtures.rs`) polls the thread's device between polls.
- Adapters in CI: Linux runners install the Mesa software Vulkan driver in a setup step of the `rust` job; Windows runners use the WARP software adapter (not confirmed on a runner); macOS uses Metal (not confirmed on a runner).
- wgpu 30 differs from older documentation: `Device::push_error_scope` returns a guard whose `pop` is the future; `get_mapped_range` returns a `Result`; bind group layouts in a pipeline layout are `Option`s; vertex buffer layouts are `Option`s.

## Gotchas

- The pattern plane is y up in millimetres; the canvas is y down in points. Only `Viewport` crosses between them.
- A zoom of 1 is one point per millimetre. `MIN_ZOOM` and `MAX_ZOOM` bound it.
- Colours are premultiplied alpha. The transparent style scales all four channels.
- Locked objects draw in the locked colour ahead of the warning colour. `build_scene` reads `PatternGeometry::is_locked` for every drawn object: each edge is flattened and drawn on its own so a single locked segment takes the locked colour, and a locked vertex or via marker does too, as do all lines of a locked piece or contour. `guide_lines` reads `is_locked` the same way.

## Tests and fixtures

- Tests sit beside each file: `view3d/camera/tests.rs`, `view3d/navigate/tests.rs`, `view3d/pick/tests.rs`, `view3d/gizmo/tests.rs`, `view3d/gpu/tests.rs`, `canvas/gpu/tests.rs`, `canvas/viewport/tests.rs`, `canvas/style/tests.rs`, `canvas/scene/tests.rs`, `canvas/pick/tests.rs`, `canvas/overlay/tests.rs`.
- Fixtures are in the crate's private `fixtures` module: `geometry_of`, `geometry_and`, `bezier_piece`, `handle_position`, `rect_piece`, `rect_hole`, `polygon_piece`, `fill_area`, `assert_close` and `assert_point_close`; the GPU helpers `gpu_device`, `render_offscreen` and `block_on` are described under GPU renderer.
