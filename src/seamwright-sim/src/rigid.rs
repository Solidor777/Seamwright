// SPDX-License-Identifier: GPL-3.0-only
//! The 2D rigid motion that carries one list of points onto another.
//!
//! Algorithm: least-squares proper rotation and translation of two paired point sets in the plane.
//! Source: Kabsch 1976, "A solution for the best rotation to relate two sets of vectors". In 2D the
//! optimal angle has the closed form atan2(sum of cross products, sum of dot products) of the
//! centred pairs, so no matrix decomposition is needed. The fit is accepted only when every point
//! lands within [`RIGID_TOLERANCE_MM`], which refuses reflections, scales and partial moves.

use glam::{DMat2, DVec2};

#[cfg(test)]
mod tests;

/// The farthest, in millimetres, a point may land from its target for a fit to count as one rigid
/// motion.
pub const RIGID_TOLERANCE_MM: f64 = 1.0e-6;

/// A rotation about the origin followed by a translation, in the pattern plane.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_sim::Rigid2d;
///
/// let motion = Rigid2d { angle: std::f64::consts::FRAC_PI_2, offset: DVec2::new(1.0, 0.0) };
/// assert!((motion.apply(DVec2::new(1.0, 0.0)) - DVec2::new(1.0, 1.0)).length() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rigid2d {
    /// The counter-clockwise rotation about the origin, in radians.
    pub angle: f64,
    /// The translation applied after the rotation, in millimetres.
    pub offset: DVec2,
}

impl Rigid2d {
    /// The point `point`, in millimetres, after the motion: `Rz(angle) * point + offset`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_sim::Rigid2d;
    ///
    /// let shift = Rigid2d { angle: 0.0, offset: DVec2::new(3.0, -2.0) };
    /// assert_eq!(shift.apply(DVec2::new(1.0, 1.0)), DVec2::new(4.0, -1.0));
    /// ```
    pub fn apply(&self, point: DVec2) -> DVec2 {
        DMat2::from_angle(self.angle) * point + self.offset
    }
}

/// The rigid motion that carries each point of `from` onto the point of `to` at the same index,
/// both in millimetres.
///
/// Returns [`None`] when the lists differ in length or are empty, or when the best proper rotation
/// and translation leave any point more than [`RIGID_TOLERANCE_MM`] from its target. A reflection,
/// a scale and a move of only some points all fail that test.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_sim::rigid_motion;
///
/// let from = [DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0), DVec2::new(0.0, 5.0)];
/// let to = from.map(|p| p + DVec2::new(4.0, 1.0));
/// let motion = rigid_motion(&from, &to).unwrap();
/// assert!(motion.angle.abs() < 1e-12);
/// assert!((motion.offset - DVec2::new(4.0, 1.0)).length() < 1e-12);
/// ```
pub fn rigid_motion(from: &[DVec2], to: &[DVec2]) -> Option<Rigid2d> {
    if from.len() != to.len() || from.is_empty() {
        return None;
    }
    let count = from.len() as f64;
    let from_centre = from.iter().sum::<DVec2>() / count;
    let to_centre = to.iter().sum::<DVec2>() / count;
    let (mut dot, mut cross) = (0.0, 0.0);
    for (a, b) in from.iter().zip(to) {
        let (a, b) = (*a - from_centre, *b - to_centre);
        dot += a.dot(b);
        cross += a.perp_dot(b);
    }
    let angle = cross.atan2(dot);
    let motion = Rigid2d {
        angle,
        offset: to_centre - DMat2::from_angle(angle) * from_centre,
    };
    let fits = from
        .iter()
        .zip(to)
        .all(|(a, b)| motion.apply(*a).distance(*b) <= RIGID_TOLERANCE_MM);
    fits.then_some(motion)
}
