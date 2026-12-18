// SPDX-License-Identifier: GPL-3.0-only
//! Tests of solids and cloths against a screen rectangle, and the move parallel to the screen.

use glam::{DVec2, DVec3};
use seamwright_geom::Solid;

use super::camera::Camera;
use super::gizmo::{GizmoPointer, GizmoSnap, stepped};
use super::gpu::MESH_TOLERANCE_MM;

/// A rectangle on the screen, in points from the top-left corner of the viewport.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_render::view3d::ScreenRect;
///
/// let rect = ScreenRect::spanning(DVec2::new(30.0, 20.0), DVec2::new(10.0, 50.0));
/// assert_eq!(rect.min, DVec2::new(10.0, 20.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    /// The corner with the smaller x and the smaller y, in points.
    pub min: DVec2,
    /// The corner with the larger x and the larger y, in points.
    pub max: DVec2,
}

impl ScreenRect {
    /// The rectangle whose opposite corners are `a` and `b`, in either order.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_render::view3d::ScreenRect;
    ///
    /// let rect = ScreenRect::spanning(DVec2::new(30.0, 20.0), DVec2::new(10.0, 50.0));
    /// assert_eq!(rect.max, DVec2::new(30.0, 50.0));
    /// ```
    pub fn spanning(a: DVec2, b: DVec2) -> ScreenRect {
        ScreenRect {
            min: a.min(b),
            max: a.max(b),
        }
    }

    /// The four corners, in points.
    fn corners(self) -> [DVec2; 4] {
        [
            self.min,
            DVec2::new(self.max.x, self.min.y),
            self.max,
            DVec2::new(self.min.x, self.max.y),
        ]
    }
}

/// Whether any part of the drawn shape of `solid` lies inside or crosses `rect`. The solid is
/// tested by its mesh at `MESH_TOLERANCE_MM`; parts nearer the eye than the camera's near plane
/// are cut away first. Objects behind others count.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_geom::{Solid, SolidShape};
/// use seamwright_render::view3d::{Camera, ScreenRect, solid_in_rect};
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 50.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
///     .unwrap();
/// let viewport = DVec2::new(800.0, 600.0);
/// let whole = ScreenRect { min: DVec2::ZERO, max: viewport };
/// assert!(solid_in_rect(&ball, &Camera::fixed(), viewport, whole));
/// ```
pub fn solid_in_rect(solid: &Solid, camera: &Camera, viewport: DVec2, rect: ScreenRect) -> bool {
    let mesh = solid.mesh(MESH_TOLERANCE_MM);
    mesh.indices.as_chunks::<3>().0.iter().any(|corners| {
        let corner = |i: u32| mesh.positions[i as usize];
        let triangle = [corner(corners[0]), corner(corners[1]), corner(corners[2])];
        triangle_in_rect(triangle, camera, viewport, rect)
    })
}

/// Whether any part of the cloth triangles `triangles` (vertex indices into `positions`, world
/// millimetres) lies inside or crosses `rect`; parts nearer the eye than the near plane are cut
/// away first.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_render::view3d::{Camera, ScreenRect, cloth_in_rect};
///
/// let positions = [
///     DVec3::new(-50.0, 0.0, 0.0),
///     DVec3::new(50.0, 0.0, 0.0),
///     DVec3::new(0.0, 50.0, 0.0),
/// ];
/// let viewport = DVec2::new(800.0, 600.0);
/// let whole = ScreenRect { min: DVec2::ZERO, max: viewport };
/// assert!(cloth_in_rect(&positions, &[[0, 1, 2]], &Camera::fixed(), viewport, whole));
/// ```
pub fn cloth_in_rect(
    positions: &[DVec3],
    triangles: &[[u32; 3]],
    camera: &Camera,
    viewport: DVec2,
    rect: ScreenRect,
) -> bool {
    triangles.iter().any(|t| {
        let corner = |i: u32| positions[i as usize];
        triangle_in_rect(
            [corner(t[0]), corner(t[1]), corner(t[2])],
            camera,
            viewport,
            rect,
        )
    })
}

/// The move, in world millimetres, that keeps the pressed point `anchor` under the pointer. The
/// plane goes through `anchor` and faces the camera; the move is the point under the pointer now
/// minus the point under the pointer at the press, both on that plane. With Ctrl held or the move
/// snap toggle on, the screen-right and screen-up parts of the move are each rounded to the move
/// step.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_render::view3d::{Camera, GizmoPointer, GizmoSnap, screen_move};
///
/// let camera = Camera::fixed();
/// let viewport = DVec2::new(800.0, 600.0);
/// let anchor = DVec3::new(0.0, 100.0, 100.0);
/// let from = camera.project(anchor, viewport).unwrap();
/// let pointer = GizmoPointer { from, to: from + DVec2::new(40.0, 0.0), ctrl: false };
/// let moved = screen_move(&camera, viewport, anchor, pointer, GizmoSnap::default());
/// let to = camera.project(anchor + moved, viewport).unwrap();
/// assert!((to - pointer.to).length() < 1e-6);
/// ```
pub fn screen_move(
    camera: &Camera,
    viewport: DVec2,
    anchor: DVec3,
    pointer: GizmoPointer,
    snap: GizmoSnap,
) -> DVec3 {
    let (forward, right, up) = camera.axes();
    let on_plane = |pixel: DVec2| {
        let ray = camera.ray(pixel, viewport);
        // Ray and plane through `anchor` with normal `forward`; the ray is never parallel to
        // it because every camera ray has a positive component along `forward`.
        ray.at(forward.dot(anchor - ray.origin) / forward.dot(ray.dir))
    };
    let delta = on_plane(pointer.to) - on_plane(pointer.from);
    if snap.move_on || pointer.ctrl {
        right * stepped(delta.dot(right), snap.move_step, true)
            + up * stepped(delta.dot(up), snap.move_step, true)
    } else {
        delta
    }
}

/// Whether the part of `corners` in front of the near plane, projected, meets `rect`.
fn triangle_in_rect(
    corners: [DVec3; 3],
    camera: &Camera,
    viewport: DVec2,
    rect: ScreenRect,
) -> bool {
    let polygon: Vec<DVec2> = clip_near(corners, camera)
        .into_iter()
        .filter_map(|p| camera.project(p, viewport))
        .collect();
    polygon.len() >= 3 && polygon_meets_rect(&polygon, rect)
}

/// The polygon left of the triangle `corners` in front of the camera's near plane. Source:
/// Sutherland and Hodgman 1974, "Reentrant polygon clipping", against the one plane
/// `(p - eye) . forward = near`.
fn clip_near(corners: [DVec3; 3], camera: &Camera) -> Vec<DVec3> {
    let (forward, _, _) = camera.axes();
    let depth = |p: DVec3| (p - camera.eye).dot(forward) - camera.near;
    let mut out = Vec::with_capacity(4);
    for (i, &p) in corners.iter().enumerate() {
        let q = corners[(i + 1) % 3];
        let (dp, dq) = (depth(p), depth(q));
        if dp >= 0.0 {
            out.push(p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            out.push(p + (q - p) * (dp / (dp - dq)));
        }
    }
    out
}

/// Whether the convex `polygon` and `rect` overlap, touching included. Source: the separating
/// axis theorem for convex polygons (Ericson 2005, "Real-Time Collision Detection", 5.2.1): the
/// two axes of the rectangle and the normal of each polygon edge.
fn polygon_meets_rect(polygon: &[DVec2], rect: ScreenRect) -> bool {
    let x = polygon.iter().map(|p| p.x);
    let y = polygon.iter().map(|p| p.y);
    if x.clone().fold(f64::INFINITY, f64::min) > rect.max.x
        || x.fold(f64::NEG_INFINITY, f64::max) < rect.min.x
        || y.clone().fold(f64::INFINITY, f64::min) > rect.max.y
        || y.fold(f64::NEG_INFINITY, f64::max) < rect.min.y
    {
        return false;
    }
    let extent = |points: &[DVec2], axis: DVec2| {
        points
            .iter()
            .map(|p| p.dot(axis))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
                (lo.min(d), hi.max(d))
            })
    };
    let corners = rect.corners();
    polygon.iter().enumerate().all(|(i, &p)| {
        let edge = polygon[(i + 1) % polygon.len()] - p;
        let normal = DVec2::new(-edge.y, edge.x);
        if normal == DVec2::ZERO {
            return true;
        }
        let (lo, hi) = extent(polygon, normal);
        let (rect_lo, rect_hi) = extent(&corners, normal);
        lo <= rect_hi && rect_lo <= hi
    })
}

#[cfg(test)]
mod tests;
