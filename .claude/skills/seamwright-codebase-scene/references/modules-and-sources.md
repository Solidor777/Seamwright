# Modules and sources of the scene domain

Detail for the scene skill: which crate and path holds what, and the published sources of the scene's maths.

| Crate and path | Holds |
|---|---|
| `seamwright-geom/src/solid/` | `Solid`, `SolidShape`, `TriMesh`, `Ray3`, `Aabb3`, `rotation_matrix`, `rotation_angles` |
| `seamwright-doc/src/scene/` | the five kinds (including `scene.view`), their groups, `solid_of`, `default_values`, `placement_values` |
| `seamwright-cmd/src/builtin/scene/` | `SceneMod`, `scene.transform`, the delete rule, the panel, the named-view commands (`views.rs`) and `scene.no_applied_view` |
| `seamwright-render/src/view3d/` | `camera`, `navigate`, `pick`, `gizmo`, `screen` and `gpu` (`View3dRenderer`, `view3d.wgsl`) |
| `seamwright-doc/src/view/`, `seamwright-doc/src/scene/view.rs` | `ViewState`, `CameraPose`, `ViewCamera`, `DisplayMode`; the named-view kind, `NamedView`, `view_of`, `view_values` |
| `seamwright-cmd/src/builtin/scene/views.rs` | the four named-view commands |
| `seamwright-ui/src/view3d/` | `view.rs` (the panel view, navigation, picking, gizmo drags, framing), `paint.rs` (the paint callback), `commands.rs` (camera, projection, display, pivot, axes and snap commands), `mod.rs` (the mods, the button grid and the 3D bar) |
| `seamwright-ui/src/object_list.rs`, `scene_ui_mod.rs` | the object list and its registration |

Sources: Ericson 2005, "Real-Time Collision Detection", 5.1.8 (closest points of two lines) and 5.3.1 (ray and plane) for the gizmo drag; Kay and Kajiya 1986 (slab test) and closed-form ray and quadric roots for the solids; the ring tangent drag fits a one-parameter motion to the pointer displacement by least squares (Golub and Van Loan 2013).
