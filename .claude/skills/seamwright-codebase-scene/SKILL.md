---
name: seamwright-codebase-scene
description: Use before reading, planning, implementing or reviewing code under src/seamwright-doc/src/scene/, src/seamwright-cmd/src/builtin/scene/, src/seamwright-render/src/view3d/, src/seamwright-ui/src/view3d/ or src/seamwright-ui/src/object_list.rs, or any work on primitives (cone, cube, capsule, sphere), the 3D view, the transform gizmo, the object list or the solids in seamwright-geom. Holds the scene domain's seams across five crates, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the scene domain

The scene domain is what lives in 3D: the primitive objects stored in the document, the commands that add and place them, the exact solids they stand for, the 3D renderer, the picking and the transform gizmo, the 3D view panel and the object list. It spans five crates. Load `seamwright-codebase-core` first, then the skill of each crate you touch: `seamwright-codebase-geom` (solids), `seamwright-codebase-doc` (kinds and values), `seamwright-codebase-cmd` (commands), `seamwright-codebase-render` (renderer) and `seamwright-codebase-ui` (panels, menus; its `references/view3d.md` holds the gizmo interaction rules).

## Seams

- **World space.** Millimetres, right-handed, Y up, the ground at Y = 0. A rotation is three angles in radians about world X, then Y, then Z: `seamwright_geom::rotation_matrix(angles)` is `Rz(z) * Ry(y) * Rx(x)`, and `rotation_angles` inverts it (the x and z split at |y| = pi/2 is one of several).
- **Four kinds** (`seamwright_doc::scene`, namespace `scene`): `scene.cone`, `scene.cube`, `scene.capsule`, `scene.sphere` (`SceneKinds`, `kind_schemas`). Every kind has the group `GROUP_TRANSFORM` (`scene.transform`: `position` a `Point3`, `rotation` a `Rotation`, `scale` a dimensionless number from 0.01 to 100) and the group `GROUP_SHAPE` (`scene.shape`: its sizes, lengths from 1 to 100 000 mm). Sizes: cone `radius` 150 and `height` 300; cube `width`, `height`, `depth` 200; capsule `radius` 100 and `height` 400; sphere `radius` 150 (mm). A capsule's inspector size is its radius, not a width.
- **New-primitive values** (`default_values`): the defaults above at position (0, y, 0) with y the height that makes the shape stand on the ground (0 for the cone and cube, whose local origin is the base centre; 200 for the capsule and 150 for the sphere, whose local origin is the centre), rotation zero, scale 1.
- **`solid_of` and `placement_values`.** `solid_of(&Object)` is the one conversion from an object to a placed `Solid` (`None` for another kind, a missing or mistyped value or values that make no solid); `placement_values(&Solid)` is its inverse, the position, rotation, scale and sizes by parameter name. Nothing else reads a primitive's parameters to draw or pick it.
- **The capsule height rule.** `height` is the length end to end. The geometry (mesh, ray hit, bounds) treats a height under twice the radius as a sphere of that radius; the gizmo's resize keeps height at least twice the radius.
- **Solids** (`seamwright_geom::solid`): `Solid::new(shape, position, rotation, scale)` (uniform scale), `mesh(tolerance)`, `ray_hit(&Ray3)`, `bounds()`, `to_world()`. Exact: picking is a closed-form ray hit, bounds are exact, and only the mesh is approximate (`MESH_TOLERANCE_MM`, the deviation bound in the doc of `Solid::mesh`). The geom skill has the sources.
- **`SceneMod`** (`seamwright_cmd::builtin::SceneMod`, in `builtin_mods` after `PatternMod`): the four kinds, `scene.add_cone`, `add_cube`, `add_capsule`, `add_sphere` (each adds one object with its defaults and makes it the whole selection), the internal `scene.transform` (`CMD_TRANSFORM`), the delete rule for the four kinds, two messages and the panel `scene.objects` (left dock; its `PanelContent` is empty because the object list view draws it).
- **`scene.transform` contract.** Parameters: `objects` (a reference list) and the lists `position`, `rotation`, `scale`, `radius`, `height`, `width`, `depth` (at most 100 000 items each). A list is empty (the parameter is left alone) or holds one entry per object, in the order of `objects`; any other length is refused with `scene.transform_count` before anything changes. A size entry is set only on an object whose kind has that size (a `radius` entry for a cube is skipped). An object that is not a primitive refuses the run with `scene.transform_not_primitive`, checked inside the edit, so nothing is half applied. The whole run is one undo step, and a run with the same `GestureId` as the previous one merges into it. Each value goes through `Transaction::set`, which checks it against the kind's schema.
- **Delete.** `seamwright.delete` (the shared command) hands primitives to the scene rule, which removes the objects; there is nothing to repair because no object refers to a primitive. A selection that holds pieces and primitives deletes both in one undo step, in registration order of the rules.
- **Camera, picking, gizmo** (`seamwright_render::view3d`, pure functions that run without a window or a GPU): `Camera::fixed()` (eye (0, 1000, 2000) mm, target the origin, 45 degree vertical field of view, near 10 mm, far 100 000 mm; `ray`, `project`, `pixel_size_at`), `pick(&[(ObjectId, Solid)], &Ray3)` (the nearest hit; the earlier listed wins a tie), `selection_centre` (the middle of the joined bounds) and `Gizmo`, `GizmoMode` (Move, Rotate, Scale), `Handle` (`Arrow`, `Plane`, `Ring`, `ScaleBox`, `ScaleCentre`), `GizmoPointer`, `GizmoDrawing`.
- **Renderer** (`View3dRenderer`, `View3dScene`, `SceneSolid`, `DEPTH_FORMAT` = `Depth32Float`, `MESH_TOLERANCE_MM`): draws solids, the ground grid, then the gizmo; the render skill has the pass details.
- **The 3D view** (`seamwright_ui::view3d`: `View3dMod`, `View3dUiMod`, `View3dView`, `View3dShared`): the centre panel `view3d.main`, the commands `view3d.transform_tool`, `gizmo_move`, `gizmo_rotate` and `gizmo_scale`, the grid of icon buttons along its left edge and the paint callback. The interaction rules (Escape, tool on and off, drags) are in the ui skill's `references/view3d.md`.
- **The object list** (`seamwright_ui::object_list`, `ObjectListView`, `SceneUiMod`): lists the pieces, then the primitives, in object id order; shares the session selection with the 2D canvas and the 3D view.

## Invariants

- **Millimetres and radians in the document.** Every length in a primitive's values is millimetres and every angle radians; the interface converts to the display unit at its edge (`DisplayUnits`), never the commands.
- **One drag is one gesture is one undo step.** A gizmo press starts a drag with a fresh `GestureId`; every `scene.transform` run of the drag carries it, so the document is one undo step, and Escape during the drag calls `Session::cancel_gesture` for that id, which restores the document exactly and leaves no redo step. Every step of a drag sends the value of every dragged primitive for the pointer position, so the document equals the gizmo at every frame, including a drag back to the start.
- **The drag is computed from the start.** `Gizmo::drag` takes the solids as they were at the press and the pointer movement from the press point to the current point, so repeated steps do not accumulate error. Each handle's size is a fixed number of points (arrow 90, ring radius 80, hit tolerance 8) converted to millimetres at the gizmo centre with `Camera::pixel_size_at`, so the gizmo keeps its on-screen size; the constants are the `const` items at the top of `view3d/gizmo.rs`.
- **Picking works without a GPU.** `View3dView` picks with `Camera::fixed().ray` and `pick` on the CPU, from `solid_of` of the document's primitives. A click reads Shift from the release event's modifiers: Shift adds to or removes from the selection (the 2D canvas rule).
- **The depth format is shared.** `View3dRenderer` needs a `Depth32Float` attachment and one sample. The window's pass has one (`NativeOptions::depth_buffer` 32), so `CanvasRenderer::new` takes the pass's depth format and declares it on every canvas pipeline (compare `Always`, no writes) next to the 3D pipelines. A pass with no depth attachment gives `None`.
- **The gizmo shows only while the Transform tool is on and the selection holds a primitive**; pattern objects in the selection are ignored. Tool off at start, Move mode at start.
- **The object list's anchor rule.** `after_list_click` is the pure click rule: a plain click selects the row alone and makes it the anchor; Ctrl-click toggles the row and makes it the anchor; Shift-click replaces the selection with every row from the anchor to the clicked row, both included, and the anchor stays; with no anchor Shift-click acts as a plain click. The anchor lives in `ObjectListView`, is not saved and is not part of the selection.
- **Selection is shared.** The list, the 2D canvas and the 3D view read and write the session's per-document `Selection`; none keeps its own copy, so a click in one shows in the others on the next frame.

## Gotchas

- **The fixed camera sits in the plane x = 0.** A primitive placed at x = 0 is seen edge on by the X rotation ring and the YZ plane square. The hit test never takes a plane square whose normal is within a cosine of 0.1 of the pointer ray (`PLANE_MIN_COSINE`), and a ring seen with a cosine under 0.25 is dragged along its screen tangent (`RING_PLANE_MIN_COSINE`, `ring_tangent_angle`) instead of by the angle in the ring plane. On equal distance a plane square beats an arrow, because the Plane(X) centre projects onto the Y arrow.
- **Rotate turns about the gizmo centre.** A ring turn rotates every dragged primitive about the centre of the joined bounds, so positions move as well as angles (`rotation_angles(turn * rotation_matrix(rotation))`).
- **A scale box maps a world axis to a local size**: X to width (or radius), Y to height, Z to depth (or radius), whatever the solid's rotation. The factor is limited to 0.01 to 100 (a drag) and each size to 1 to 100 000 mm; the centre box changes the scale ratio. An invalid result leaves the solid unchanged.
- **Snapping and axes.** A drag snaps to its step when `GizmoPointer::ctrl` is held or the toggle in `Gizmo::snap` (`GizmoSnap`: move mm, turn radians, scale ratio; defaults 10 mm, 15 degrees, 0.1, all toggles off) is on. `Gizmo::axes` holds the gizmo's X, Y and Z as matrix columns (identity for world axes, a primitive's `rotation_matrix` for relative); arrows, squares, rings and boxes all use the columns, and a scale box still resizes width (X), height (Y) or depth (Z).
- **The mesh tolerance is not the picking tolerance.** Picking is exact; the drawn mesh may deviate from the surface by up to `MESH_TOLERANCE_MM`.
- **A short capsule is allowed in the document.** The schema does not refuse a height under twice the radius; the geometry reads it as a sphere (the capsule rule above).
- **Every test that lists the visible panels in order includes `view3d.main` after `canvas.pattern`, and `scene.objects` is the front tab of the left group**; a test that needs another left panel clicks its tab first.
- **Offscreen GPU tests render a square target**, so a point more than about 0.41 of its depth sideways of the view axis is off screen.

## Modules and sources

| Crate and path | Holds |
|---|---|
| `seamwright-geom/src/solid/` | `Solid`, `SolidShape`, `TriMesh`, `Ray3`, `Aabb3`, `rotation_matrix`, `rotation_angles` |
| `seamwright-doc/src/scene/` | the four kinds, their groups, `solid_of`, `default_values`, `placement_values` |
| `seamwright-cmd/src/builtin/scene/` | `SceneMod`, `scene.transform`, the delete rule, the panel |
| `seamwright-render/src/view3d/` | `camera`, `pick`, `gizmo` and `gpu` (`View3dRenderer`, `view3d.wgsl`) |
| `seamwright-ui/src/view3d/` | `view.rs` (the panel view, picking, gizmo drags), `paint.rs` (the paint callback), `mod.rs` (the mods, the commands, the button grid) |
| `seamwright-ui/src/object_list.rs`, `scene_ui_mod.rs` | the object list and its registration |

Sources: Ericson 2005, "Real-Time Collision Detection", 5.1.8 (closest points of two lines) and 5.3.1 (ray and plane) for the gizmo drag; Kay and Kajiya 1986 (slab test) and closed-form ray and quadric roots for the solids; the ring tangent drag fits a one-parameter motion to the pointer displacement by least squares (Golub and Van Loan 2013).

## Who calls what

- `solid_of`: `View3dView` (drawing, picking, gizmo input), the exit tests. `placement_values`: the tests that compare a gizmo result with the document.
- `Gizmo::drag` and `Gizmo::hit`: `View3dView`; the drag result goes to the document through `PanelContext::run_command` as `scene.transform` runs with the drag's `GestureId`, each step sending, for every list the handle can change, every dragged primitive's value.
- `pick` and `selection_centre`: `View3dView`. `View3dRenderer`: the paint callback in `view3d/paint.rs`, which keeps one renderer in the callback resources.
- `scene.add_*`: the Piece menu's Add Primitive submenu and the four buttons in the 3D view's grid. `scene.transform`: the 3D view's drags, the property panel's typed fields (through `seamwright.set_param`, not this command) and the exit tests.

## Tests

- `seamwright-geom/src/solid/tests.rs` (closed-form hits, bounds against meshes, mesh deviation); `seamwright-doc/src/scene/tests.rs`; `seamwright-cmd/src/builtin/scene/tests.rs` (own small helpers; the pattern fixtures are private to the pattern module).
- `seamwright-render/src/view3d/camera/tests.rs`, `pick/tests.rs`, `gizmo/tests.rs` (no GPU) and `gpu/tests.rs` (offscreen render through `gpu_device`, `render_offscreen` and `block_on` in `fixtures.rs`).
- `seamwright-ui/src/view3d/tests/` (`gizmo.rs`, `picking.rs`, `row.rs`) and `object_list/tests.rs`; fixtures on `Shell`: `view3d_point`, `click_view3d`, `press_view3d`, `move_view3d`, `release_view3d`, `drag_view3d`, `click_with` and `is_selected`.
- Exit rows: `app/tests/exit_cases/scene.rs` and `view3d.rs`. The exit check of the whole domain is `app/tests/primitives.rs`: one of each primitive added from the menu, placed with the gizmo and typed fields (arithmetic included), saved, closed and reopened with the same values.
