---
name: seamwright-codebase-render
description: Use before reading, planning, implementing or reviewing code under src/seamwright-render/, or code that draws, picks or snaps on the 2D canvas. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the render crate

The render crate turns the assembled pattern geometry into data the canvas draws. Load `seamwright-codebase-core` first for the project-wide rules, and `seamwright-codebase-pattern` for the geometry it reads.

## Seams

- **`build_scene`** (module `seamwright_render::canvas`): `PatternGeometry`, a `Viewport`, `DisplayOptions` and a `CanvasPalette` in; a `CanvasScene` of fill vertices, line instances, point instances and labels out. It is the only reader of `PatternGeometry` for drawing.
- **`Viewport`**: the maths between pattern space (millimetres) and the canvas (points). `to_screen`, `to_world`, `zoom_about`, `pan_pixels`, `fit`, `visible` and `zoom_band` live here and nowhere else.
- **`scene_key`**: what a scene depends on (document revision, zoom band, origin cell, display options). A caller rebuilds the scene only when the key changes.
- **`pick_all` / `pick`**: the objects under a pointer position. Order is class (handles, points, segments, guides, contours, pieces), then distance, then higher id first. A handle is a hit only for a segment in `handles_of`. `box_select` and `lasso_select` return objects entirely inside the region (exact curve bounds for a box, points flattened at 0.1 mm with the even-odd rule for a lasso), ids ascending.
- **`build_overlay`**: selection and hover highlights, handles of selected Bezier and conic segments, the rubber band, preview lines and snap markers, as a `CanvasScene` with the same origin cell as the document scene.
- **`grid_lines`**: grid lines as `LineInstance` values, built per frame; they are not part of the document scene.

## Invariants

- No window or egui code. The crate depends on `seamwright-geom` and `seamwright-doc` among workspace crates.
- Every position in a scene is `(p - origin)` as `f32`, where `origin` is 1000 mm times the origin cell of the view (`round(centre / 1000)`). Labels carry absolute millimetre positions in `f64`.
- The document layer is keyed by `SceneKey`: anything that changes the scene must change the key, or the cached scene goes stale.
- Curves flatten at a tolerance tied to the zoom band, a quarter of a point at the band's largest zoom, so a scene stays valid inside its band.
- A piece whose outline cannot be triangulated (a self-intersecting outline) keeps its lines and has no fill; the scene never fails.

- A locked piece, a locked contour, anything either owns, and a locked guide are never picked or selected. Pick and selection read only `PatternGeometry`, which carries no lock flag for a point or a segment, so those two are not checked individually.

## Gotchas

- The pattern plane is y up in millimetres; the canvas is y down in points. Only `Viewport` crosses between them.
- A zoom of 1 is one point per millimetre. `MIN_ZOOM` and `MAX_ZOOM` bound it.
- Colours are premultiplied alpha. The transparent style scales all four channels.
- Locked objects draw in the locked colour ahead of the warning colour.

## Tests and fixtures

- Tests sit beside each file: `canvas/viewport/tests.rs`, `canvas/style/tests.rs`, `canvas/scene/tests.rs`, `canvas/pick/tests.rs`, `canvas/overlay/tests.rs`.
- Fixtures are in the crate's private `fixtures` module: `geometry_of`, `geometry_and`, `bezier_piece`, `handle_position`, `rect_piece`, `rect_hole`, `polygon_piece`, `fill_area`, `assert_close` and `assert_point_close`.
