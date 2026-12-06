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
    nearest_hit(solids.iter().map(|(id, solid)| (*id, solid)), ray).map(|(_, id)| id)
}

/// The point where the ray meets the nearest solid, in millimetres, or `None` when it meets none.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{Ray3, Solid, SolidShape};
/// use seamwright_render::view3d::first_hit;
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
///     .unwrap();
/// let ray = Ray3::new(DVec3::new(0.0, 0.0, 500.0), DVec3::NEG_Z).unwrap();
/// let hit = first_hit(&[ball], &ray).unwrap();
/// assert!((hit - DVec3::new(0.0, 0.0, 100.0)).length() < 1e-6);
/// ```
pub fn first_hit(solids: &[Solid], ray: &Ray3) -> Option<DVec3> {
    nearest_hit(solids.iter().map(|solid| ((), solid)), ray).map(|(t, ())| ray.at(t))
}

/// The smallest ray parameter at which the ray meets one of the solids, with that solid's key;
/// the earlier listed solid wins a tie.
fn nearest_hit<'a, K>(
    solids: impl IntoIterator<Item = (K, &'a Solid)>,
    ray: &Ray3,
) -> Option<(f64, K)> {
    let mut best: Option<(f64, K)> = None;
    for (key, solid) in solids {
        if let Some(t) = solid.ray_hit(ray)
            && best.as_ref().is_none_or(|(nearest, _)| t < *nearest)
        {
            best = Some((t, key));
        }
    }
    best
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
