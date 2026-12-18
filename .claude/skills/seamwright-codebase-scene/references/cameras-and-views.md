# Cameras, view state and named views

Detail for the scene skill. Load when working on the 3D camera, navigation, display modes, the saved view or named views. A camera move records no undo step and never marks the document modified: it replaces the active document's `ViewState` through `CommandContext::set_view_state` or `PanelContext::set_view_state`, whether a command or a gesture makes it.

## The seven cameras

`seamwright_doc::view::ViewCamera` lists them (ids `free`, `top`, `bottom`, `front`, `back`, `left`, `right`; `ViewCamera::ALL` is in that order). Free is perspective or orthographic; a side camera is always orthographic (`ViewCamera::is_side`).

| Camera | Looks toward | Up |
|---|---|---|
| Front | -Z | +Y |
| Back | +Z | +Y |
| Left | +X | +Y |
| Right | -X | +Y |
| Top | -Y | -Z |
| Bottom | +Y | +Z |

`seamwright_render::view3d::side_camera(camera, centre, radius, aspect)` builds a side camera framed on a sphere (`None` for Free). Digit keys choose the cameras (0 Free, 1 Front, 2 Back, 3 Left, 4 Right, 5 Top, 6 Bottom).

## Camera and poses

- `seamwright_doc::view::CameraPose` holds eye, target, up, pivot (all millimetres) and a `Projection` (`Perspective` with a vertical field of view in radians, or `Orthographic` with a view height in millimetres). `CameraPose::check` returns the first `PoseFault`; `CameraPose::free_default` is eye (0, 1000, 2000), target the origin, up +Y.
- `seamwright_render::view3d::Camera` has `eye`, `target`, `up`, `projection`, `near` (10 mm) and `far` (100 000 mm). `Camera::from_pose` and `Camera::to_pose(pivot)` convert; `Camera::fixed()` is the camera of the default Free pose. `view`, `projection(aspect)`, `ray`, `project` and `pixel_size_at` serve both projections: under orthographic projection every ray has the view direction and `pixel_size_at` ignores depth (view height over viewport height).
- Switching Free between perspective and orthographic keeps the height seen at the target (`with_projection` in `view3d/commands.rs`); the projection commands are disabled (`view3d.free_only`) unless Free is active.

## Navigation (`seamwright_render::view3d::navigate`)

Pure functions of the camera as it was at the start of the gesture, so repeated steps never accumulate error: `orbit(start, pivot, moved)` (`ORBIT_RADIANS_PER_POINT` 0.01; elevation held within `TILT_LIMIT`, 89 degrees; up becomes +Y), `pan(start, from, to, viewport)`, `zoom(camera, pixel, viewport, factor, hit)` (perspective moves the eye toward the point under the pixel and never nearer than the near plane; orthographic divides the height), `frame(camera, centre, radius, aspect)`, `bounding_sphere(solids)` (no solids give the origin and 500 mm), `orbit_pivot(mode, camera, viewport, solids, selected)` and the enums `PivotMode` (`Origin`, `Selection`, `Smart`; Smart is the first hit of `first_hit` along the ray through the viewport centre, the origin on a miss) and `GizmoAxes` (`World`, `Relative`). `pick::first_hit(solids, ray)` returns the nearest hit point.

## Mouse rules (`View3dView::navigate`)

The drag buttons come from `NavigationMap` (default: secondary button orbits, middle button pans, the wheel zooms toward the pointer). A press is a click until the pointer is `CLICK_SLOP_POINTS` (4 points) from it: a right press that moves less never changes the camera, a longer one orbits. The orbit pivot is chosen once, when the drag leaves the click distance. In a side camera an orbit does nothing unless the preference `orbit_side_switches_free` is on; then Free takes the side camera's pose and orthographic height, becomes active and carries the orbit. A right press that moves less than that opens the 3D view's context menu; its rules are in the ui skill's `references/view3d.md`.

## Focus in 3D

`view.focus` (key F) asks the pane under the pointer, else the focused pane, to frame its content. The 3D view moves the active camera to frame the bounding sphere of the selected primitives, or of every primitive when none is selected, keeping its projection; the pivot becomes the middle of that sphere, or the origin under the Origin pivot mode.

## View state per document

`ViewState` (active camera, a pose for every camera used, the display mode) lives in each `OpenDocument`, outside the undo history, and is written to `view.json` in the project file. Each open document keeps its own, so changing the active document changes the cameras shown. A side camera with no pose is first framed by `side_camera` on the `bounding_sphere` of the whole scene, with the aspect of `View3dShared::rect()`. `DisplayMode` is Wireframe (edges only), Shaded (plain colours, no light) or Lit (diffuse light at the camera, the default).

## Named views

Described under Seams in `SKILL.md`. A named view stores its own camera id and pose, so applying it makes that camera active at that pose. Applying one (`view3d.apply_view`) sets `OpenDocument::applied_view`; undoing the save of the applied view removes the object, and the session clears the applied view in its prune pass, so Update, Rename and Delete turn off.

## Screen move

`seamwright_render::view3d::screen_move(camera, viewport, anchor, pointer, snap)` is the move of a direct drag, in world millimetres. `Camera::axes` gives the unit `forward`, `right` and `up` of the camera. The plane goes through `anchor` (the point under the pointer at the press) with normal `forward`; the pointer's ray at the press and at the pointer now each meet it, and the move is the second point minus the first, so the anchor stays under the pointer. Every camera ray has a positive component along `forward`, so the division never meets zero. With Ctrl held or the move snap on, the `right` and `up` parts of the move are each rounded to the move step and nothing is added along `forward`. Under orthographic projection the rays are parallel and the same construction holds.

## Gizmo axes and snap

`GizmoAxes` and the snap steps are canvas settings (`canvas.json`: `pivot_mode`, `gizmo_axes`, `move_snap`, `move_step` in millimetres, `turn_snap`, `turn_step` in radians, `scale_snap`, `scale_step` in percent). `View3dView` builds `Gizmo::axes` and `Gizmo::snap` from them each frame; Ctrl snaps a drag to the same steps. `GizmoSnap::default` (10 mm, 15 degrees, 0.1) is the render crate's own default, not the settings default.
