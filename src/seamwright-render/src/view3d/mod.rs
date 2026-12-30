// SPDX-License-Identifier: GPL-3.0-only
//! The fixed 3D camera, picking of solids and the transform gizmo, as pure functions that run
//! without a window.
//!
//! World space is millimetres, right-handed, Y up. Screen positions are points from the top-left
//! corner of the viewport.

mod camera;
mod gizmo;
mod gpu;
mod navigate;
mod pick;
mod screen;
mod thread;

pub use camera::Camera;
pub use gizmo::{
    Axis, DragAmount, Gizmo, GizmoDrawing, GizmoLine, GizmoMode, GizmoPointer, GizmoSnap,
    GizmoTriangle, Handle,
};
pub use gpu::{
    DEPTH_FORMAT, MESH_TOLERANCE_MM, PIN_COLOUR, PIN_RADIUS_MM, SELECTED_COLOUR, SceneBuffers,
    SceneCloth, SceneLine, ScenePin, ScenePreparer, SceneSolid, SharedPositions, SharedTriangles,
    View3dRenderer, View3dScene,
};
pub use navigate::{
    GizmoAxes, ORBIT_RADIANS_PER_POINT, PivotMode, TILT_LIMIT, bounding_sphere, frame, orbit,
    orbit_pivot, pan, side_camera, zoom,
};
pub use pick::{ClothHit, first_hit, pick, pick_cloth, selection_centre};
pub use screen::{ScreenRect, cloth_in_rect, screen_move, solid_in_rect};
pub use thread::{RenderLink, RenderThread};
