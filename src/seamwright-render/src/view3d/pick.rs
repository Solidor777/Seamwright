// SPDX-License-Identifier: GPL-3.0-only
//! Picking solids with a ray and the centre of a selection.

use glam::DVec3;
use seamwright_doc::ObjectId;
use seamwright_geom::{Ray3, Solid};

/// The id of the solid the ray meets first, or `None` when it meets none. When two hits are
/// equally near, the one listed first wins.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::ObjectId;
/// use seamwright_geom::{Ray3, Solid, SolidShape};
/// use seamwright_render::view3d::pick;
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
///     .unwrap();
/// let id = ObjectId::from_raw(1).unwrap();
/// let ray = Ray3::new(DVec3::new(0.0, 0.0, 500.0), DVec3::NEG_Z).unwrap();
/// assert_eq!(pick(&[(id, ball)], &ray), Some(id));
/// ```
pub fn pick(solids: &[(ObjectId, Solid)], ray: &Ray3) -> Option<ObjectId> {
    let mut best: Option<(f64, ObjectId)> = None;
    for (id, solid) in solids {
        if let Some(t) = solid.ray_hit(ray)
            && best.is_none_or(|(nearest, _)| t < nearest)
        {
            best = Some((t, *id));
        }
    }
    best.map(|(_, id)| id)
}

/// The middle of the box that holds the bounds of every solid, in millimetres, or `None` for no
/// solids.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{Solid, SolidShape};
/// use seamwright_render::view3d::selection_centre;
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
///     .unwrap();
/// assert_eq!(selection_centre(&[ball]), Some(DVec3::ZERO));
/// assert_eq!(selection_centre(&[]), None);
/// ```
pub fn selection_centre(solids: &[Solid]) -> Option<DVec3> {
    solids
        .iter()
        .map(Solid::bounds)
        .reduce(|a, b| a.union(&b))
        .map(|bounds| bounds.centre())
}

#[cfg(test)]
mod tests;
