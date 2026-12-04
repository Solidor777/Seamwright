// SPDX-License-Identifier: GPL-3.0-only
//! The fixed 3D camera, picking of solids and the transform gizmo, as pure functions that run
//! without a window.
//!
//! World space is millimetres, right-handed, Y up. Screen positions are points from the top-left
//! corner of the viewport.

mod camera;
mod gizmo;
mod pick;

pub use camera::Camera;
pub use gizmo::{
    Axis, Gizmo, GizmoDrawing, GizmoLine, GizmoMode, GizmoPointer, GizmoTriangle, Handle,
};
pub use pick::{pick, selection_centre};
