// SPDX-License-Identifier: GPL-3.0-only
//! Exact signed distance from a point to a placed solid.
//!
//! Source: Quilez, "Distance functions" (public article): sphere, box and vertical capsule. The
//! cone is the exact distance to its profile triangle in the half-plane (radius, height), which
//! is the minimum over the base segment and the slant segment.

use super::{Solid, SolidShape, capsule_half_axis, rotation_matrix};
use glam::{DVec2, DVec3};

/// The signed distance from a point to a solid's surface and its gradient.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{Solid, SolidShape};
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
///     .unwrap();
/// let d = ball.signed_distance(DVec3::new(0.0, 250.0, 0.0));
/// assert!((d.distance - 150.0).abs() < 1e-9);
/// assert_eq!(d.normal, DVec3::Y);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignedDistance {
    /// Millimetres; negative inside the solid.
    pub distance: f64,
    /// Unit gradient of the distance: the outward direction to the nearest surface point.
    pub normal: DVec3,
}

impl Solid {
    /// The exact signed distance from `point` (world millimetres) to the surface, with the unit
    /// outward normal of the nearest surface point.
    ///
    /// The distance is computed in the local frame and mapped to the world by the uniform scale
    /// and the rotation. Where the gradient is undefined the normal is chosen per kind, in the
    /// local frame and then rotated to the world: the centre of a sphere and the points on a
    /// capsule axis take local +Y; a point inside a box takes the axis of its nearest face (see
    /// `cuboid_distance` for the ties); a point on a cone axis takes the normal of its nearest
    /// profile edge (see `cone_distance` for the ties).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let cube = SolidShape::Cuboid { width: 200.0, height: 200.0, depth: 200.0 };
    /// let solid = Solid::new(cube, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    /// let d = solid.signed_distance(DVec3::new(0.0, 250.0, 0.0));
    /// assert!((d.distance - 50.0).abs() < 1e-9);
    /// assert_eq!(d.normal, DVec3::Y);
    /// ```
    pub fn signed_distance(&self, point: DVec3) -> SignedDistance {
        let rot = rotation_matrix(self.rotation);
        let local = rot.transpose() * (point - self.position) / self.scale;
        let (distance, normal) = match self.shape {
            SolidShape::Sphere { radius } => capsule_distance(local, radius, 0.0),
            SolidShape::Capsule { radius, height } => {
                capsule_distance(local, radius, capsule_half_axis(radius, height))
            }
            SolidShape::Cuboid {
                width,
                height,
                depth,
            } => cuboid_distance(local, DVec3::new(width, height, depth) / 2.0),
            SolidShape::Cone { radius, height } => cone_distance(local, radius, height),
        };
        SignedDistance {
            distance: distance * self.scale,
            normal: rot * normal,
        }
    }
}

/// Distance to a capsule of `radius` whose axis segment runs along local y over
/// [-`half_axis`, `half_axis`]; a zero `half_axis` is a sphere. Local millimetres.
fn capsule_distance(p: DVec3, radius: f64, half_axis: f64) -> (f64, DVec3) {
    let offset = p - DVec3::new(0.0, p.y.clamp(-half_axis, half_axis), 0.0);
    let length = offset.length();
    let normal = if length > 0.0 {
        offset / length
    } else {
        DVec3::Y
    };
    (length - radius, normal)
}

/// Distance to a box centred on (0, `half.y`, 0) with half sizes `half`. Local millimetres.
///
/// Outside, the gradient points from the clamped nearest point; inside, it is the signed axis of
/// the nearest face, with ties broken toward y, then x, then z. The sign is negative for a
/// negative offset from the box centre and positive otherwise, so a zero offset counts as
/// positive.
fn cuboid_distance(p: DVec3, half: DVec3) -> (f64, DVec3) {
    let rel = p - DVec3::new(0.0, half.y, 0.0);
    let q = rel.abs() - half;
    let outside = q.max(DVec3::ZERO);
    let outside_length = outside.length();
    if outside_length > 0.0 {
        let signed = DVec3::new(
            if rel.x < 0.0 { -1.0 } else { 1.0 },
            if rel.y < 0.0 { -1.0 } else { 1.0 },
            if rel.z < 0.0 { -1.0 } else { 1.0 },
        );
        return (outside_length, signed * outside / outside_length);
    }
    let (axis, sign_source) = if q.y >= q.x && q.y >= q.z {
        (DVec3::Y, rel.y)
    } else if q.x >= q.z {
        (DVec3::X, rel.x)
    } else {
        (DVec3::Z, rel.z)
    };
    let sign = if sign_source < 0.0 { -1.0 } else { 1.0 };
    (q.max_element(), axis * sign)
}

/// The nearest point to `p` on the segment from `a` to `b`.
fn nearest_on_segment(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    a + t * ab
}

/// Distance to a cone with base radius `radius` on y = 0 and apex at (0, `height`, 0). Local
/// millimetres.
///
/// The profile in (radius, height) is the triangle (0, 0), (`radius`, 0), (0, `height`); the
/// surface is its base and slant edges. On the axis the radial direction is undefined: when the
/// base is nearest, or tied with the slant, the normal is the base normal, local -Y; when the
/// slant is strictly nearer, the normal is local +Y.
fn cone_distance(p: DVec3, radius: f64, height: f64) -> (f64, DVec3) {
    let rho = p.x.hypot(p.z);
    let q = DVec2::new(rho, p.y);
    let base_normal = DVec2::new(0.0, -1.0);
    let slant_normal = DVec2::new(height, radius).normalize();
    let corner = DVec2::new(radius, 0.0);
    let apex = DVec2::new(0.0, height);
    let on_base = nearest_on_segment(q, DVec2::ZERO, corner);
    let on_slant = nearest_on_segment(q, corner, apex);
    let (nearest, face_normal) = if (q - on_base).length() <= (q - on_slant).length() {
        (on_base, base_normal)
    } else {
        (on_slant, slant_normal)
    };
    let inside = p.y >= 0.0 && height * rho + radius * p.y <= radius * height;
    let length = (q - nearest).length();
    let direction = if length > 0.0 {
        let toward = (q - nearest) / length;
        if inside { -toward } else { toward }
    } else {
        face_normal
    };
    let distance = if inside { -length } else { length };
    let normal = if rho > 0.0 {
        DVec3::new(
            direction.x * p.x / rho,
            direction.y,
            direction.x * p.z / rho,
        )
    } else if direction.x == 0.0 {
        DVec3::new(0.0, direction.y, 0.0)
    } else {
        DVec3::Y
    };
    (distance, normal)
}

#[cfg(test)]
mod tests;
