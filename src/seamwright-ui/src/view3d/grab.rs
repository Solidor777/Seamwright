// SPDX-License-Identifier: GPL-3.0-only
//! The cloth grab of the 3D view's Move, Rotate, Scale and Transform tools while a run is on: the vertex held by the pointer and the
//! plane it is dragged in.
//!
//! The target of the held vertex is the point where the pointer ray meets the plane through the
//! vertex that faces the camera, so the vertex follows the pointer at its own depth. Source:
//! Ericson 2005, "Real-Time Collision Detection", 5.3.1 (intersecting a ray with a plane).

use glam::DVec3;
use seamwright_doc::ObjectId;
use seamwright_geom::Ray3;
use seamwright_render::view3d::ClothHit;

/// The corner of `triangle` whose position in `positions` lies nearest `point`, in millimetres.
pub(crate) fn nearest_corner(point: DVec3, triangle: [u32; 3], positions: &[DVec3]) -> u32 {
    let distance = |vertex: &u32| positions[*vertex as usize].distance_squared(point);
    triangle
        .into_iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .expect("a triangle has three vertices")
}

/// A grab in progress: the piece and vertex held, and the plane the pointer drags it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GrabDrag {
    /// The piece whose cloth is held.
    pub(crate) piece: ObjectId,
    /// The held vertex, an index into the piece's cloth positions.
    pub(crate) vertex: u32,
    /// The held vertex at the press, a point of the drag plane, in millimetres.
    pub(crate) plane_point: DVec3,
    /// The unit normal of the drag plane: the camera's viewing direction at the press.
    pub(crate) plane_normal: DVec3,
}

impl GrabDrag {
    /// The grab of the vertex of `triangle` nearest `hit.point`; `positions` are the cloth's
    /// vertex positions in millimetres and `camera_forward` is the camera's unit viewing
    /// direction.
    pub(crate) fn start(
        hit: &ClothHit,
        triangle: [u32; 3],
        positions: &[DVec3],
        camera_forward: DVec3,
    ) -> GrabDrag {
        let vertex = nearest_corner(hit.point, triangle, positions);
        GrabDrag {
            piece: hit.piece,
            vertex,
            plane_point: positions[vertex as usize],
            plane_normal: camera_forward,
        }
    }

    /// The point, in millimetres, where `ray` meets the drag plane, or `None` when the ray is
    /// parallel to the plane or meets it behind its origin.
    pub(crate) fn target(&self, ray: &Ray3) -> Option<DVec3> {
        let along = ray.dir.dot(self.plane_normal);
        if along.abs() < 1e-12 {
            return None;
        }
        let distance = (self.plane_point - ray.origin).dot(self.plane_normal) / along;
        (distance >= 0.0).then(|| ray.at(distance))
    }
}
