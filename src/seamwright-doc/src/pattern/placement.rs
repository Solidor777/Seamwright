// SPDX-License-Identifier: GPL-3.0-only
//! The 3D placement of a piece: where the flat pattern plane stands in the world.
//!
//! A placement maps a pattern point (x, y), in millimetres, to the world point
//! `position + rotation_matrix(rotation) * (x, y, 0)`. World space is millimetres, right-handed,
//! Y up; the rotation is three angles in radians about world X, then Y, then Z, as for the scene
//! primitives, so one transform treats pieces and primitives alike.

use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::{rotation_angles, rotation_matrix};

#[cfg(test)]
mod tests;

/// The id of the property group that holds a piece's 3D position and rotation.
pub const GROUP_PLACEMENT: &str = "pattern.placement";

/// The distance, in millimetres, along +Z at which a new piece stands: clear of every default
/// primitive, whose largest radius is 150 mm.
pub const DEFAULT_PLACEMENT_DISTANCE_MM: f64 = 300.0;

/// The 3D placement of a piece.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::pattern::Placement;
///
/// let placement = Placement::default();
/// assert_eq!(placement.to_world(DVec2::new(10.0, 20.0)), DVec3::new(10.0, 20.0, 300.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The world position of the pattern origin, in millimetres.
    pub position: DVec3,
    /// The rotation in radians about world X, then Y, then Z.
    pub rotation: DVec3,
}

impl Placement {
    /// A placement at `position` (millimetres) turned by `rotation` (radians).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_doc::pattern::Placement;
    ///
    /// let placement = Placement::new(DVec3::X, DVec3::ZERO);
    /// assert_eq!(placement.position, DVec3::X);
    /// ```
    pub fn new(position: DVec3, rotation: DVec3) -> Placement {
        Placement { position, rotation }
    }

    /// The matrix of the placement's rotation.
    fn matrix(&self) -> DMat3 {
        rotation_matrix(self.rotation)
    }

    /// The world point, in millimetres, of the pattern point `point`, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_doc::pattern::Placement;
    ///
    /// let placement = Placement::new(DVec3::new(0.0, 0.0, 5.0), DVec3::ZERO);
    /// assert_eq!(placement.to_world(DVec2::new(1.0, 2.0)), DVec3::new(1.0, 2.0, 5.0));
    /// ```
    pub fn to_world(&self, point: DVec2) -> DVec3 {
        self.position + self.matrix() * point.extend(0.0)
    }

    /// The placement after the pattern plane moves rigidly: every pattern point p becomes
    /// `Rz(angle) * p + offset` (angle in radians, offset in millimetres) while each point keeps
    /// its world position. With rotation R and position t, the result is R' = R * Rz(-angle) and
    /// t' = t - R' * (offset, 0), so `self.to_world(p)` equals
    /// `result.to_world(Rz(angle) * p + offset)`. The new rotation is stored as
    /// `rotation_angles(R')`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_doc::pattern::Placement;
    ///
    /// let old = Placement::default();
    /// let new = old.after_rigid_2d(0.0, DVec2::new(5.0, 0.0));
    /// let moved = new.to_world(DVec2::new(15.0, 7.0));
    /// assert!((moved - old.to_world(DVec2::new(10.0, 7.0))).length() < 1e-9);
    /// ```
    pub fn after_rigid_2d(&self, angle: f64, offset: DVec2) -> Placement {
        let turned = self.matrix() * DMat3::from_rotation_z(-angle);
        Placement {
            position: self.position - turned * offset.extend(0.0),
            rotation: rotation_angles(turned),
        }
    }

    /// The world point `world` carried from this placement's frame to `to`'s: it keeps its
    /// offset, in millimetres, from the placement origin in the placement's own axes.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_doc::pattern::Placement;
    ///
    /// let from = Placement::default();
    /// let to = Placement::new(DVec3::new(100.0, 0.0, 300.0), DVec3::ZERO);
    /// let carried = from.carry(&to, DVec3::new(1.0, 2.0, 303.0));
    /// assert!((carried - DVec3::new(101.0, 2.0, 303.0)).length() < 1e-9);
    /// ```
    pub fn carry(&self, to: &Placement, world: DVec3) -> DVec3 {
        to.position + to.matrix() * (self.matrix().transpose() * (world - self.position))
    }
}

impl Default for Placement {
    /// Upright in the front-facing plane, [`DEFAULT_PLACEMENT_DISTANCE_MM`] toward +Z, unrotated.
    fn default() -> Placement {
        Placement {
            position: DVec3::new(0.0, 0.0, DEFAULT_PLACEMENT_DISTANCE_MM),
            rotation: DVec3::ZERO,
        }
    }
}
