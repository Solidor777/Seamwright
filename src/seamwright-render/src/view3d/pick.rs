// SPDX-License-Identifier: GPL-3.0-only
//! Picking solids with a ray and the centre of a selection.

use glam::DVec3;
use seamwright_doc::ObjectId;
use seamwright_geom::{Ray3, Solid};

/// One cloth for [pick_cloth]: its piece id, world vertices in millimetres and triangles as vertex
/// indices.
type ClothRef<'a> = (ObjectId, &'a [DVec3], &'a [[u32; 3]]);

/// The nearest cloth triangle a ray meets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothHit {
    /// The piece whose cloth was hit.
    pub piece: ObjectId,
    /// The index of the hit triangle in the piece's triangle list.
    pub triangle: usize,
    /// The hit point, in millimetres.
    pub point: DVec3,
    /// The ray parameter of the hit, in millimetres along the unit direction.
    pub distance: f64,
}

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

/// The nearest triangle of any cloth that the ray meets, from either side, or `None` when it meets
/// none. Each cloth is a piece id, its world vertices in millimetres and its triangles as vertex
/// indices; the earlier listed cloth wins a tie. Algorithm: Moller and Trumbore 1997, "Fast,
/// minimum storage ray-triangle intersection", with no back-face culling because a draped sheet
/// is seen from both sides.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::ObjectId;
/// use seamwright_geom::Ray3;
/// use seamwright_render::view3d::pick_cloth;
///
/// let vertices = [
///     DVec3::new(0.0, 0.0, 0.0),
///     DVec3::new(100.0, 0.0, 0.0),
///     DVec3::new(0.0, 100.0, 0.0),
/// ];
/// let triangles = [[0, 1, 2]];
/// let id = ObjectId::from_raw(1).unwrap();
/// let ray = Ray3::new(DVec3::new(10.0, 10.0, 50.0), DVec3::NEG_Z).unwrap();
/// let hit = pick_cloth(&[(id, &vertices, &triangles)], &ray).unwrap();
/// assert_eq!((hit.piece, hit.triangle), (id, 0));
/// assert!((hit.distance - 50.0).abs() < 1e-9);
/// ```
pub fn pick_cloth(cloths: &[ClothRef<'_>], ray: &Ray3) -> Option<ClothHit> {
    let mut best: Option<ClothHit> = None;
    for (piece, vertices, triangles) in cloths {
        for (triangle, corners) in triangles.iter().enumerate() {
            let [a, b, c] = corners.map(|i| vertices[i as usize]);
            if let Some(distance) = triangle_hit(a, b, c, ray)
                && best.is_none_or(|hit| distance < hit.distance)
            {
                best = Some(ClothHit {
                    piece: *piece,
                    triangle,
                    point: ray.at(distance),
                    distance,
                });
            }
        }
    }
    best
}

/// The ray parameter at which the ray meets the triangle `a b c`, or `None` for a miss, a ray
/// parallel to the triangle or a hit behind the origin (Moller and Trumbore 1997).
fn triangle_hit(a: DVec3, b: DVec3, c: DVec3, ray: &Ray3) -> Option<f64> {
    let e1 = b - a;
    let e2 = c - a;
    let p = ray.dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = ray.origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = ray.dir.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t >= 0.0).then_some(t)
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
