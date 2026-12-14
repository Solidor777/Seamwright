// SPDX-License-Identifier: GPL-3.0-only
//! The places of pins: where each pin pulls the cloth it holds.
//!
//! A pin has a held side (a vertex of a piece's cloth) and a goal: a point in the world, or a point
//! of another piece's cloth carried by that cloth's triangle. The solver and the drawing of pins
//! compute the same place for a point goal and for the stronger side's excess of a cloth pull, so
//! both go through [`goal_place`]. The shared part of a cloth pull is not that place: the solver
//! evaluates it at each Newton iterate, aimed off the target's front by the collision thickness
//! with no floor raise, so the drawing shows only the stronger side's goal.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{ClothKinds, PinView};
use seamwright_doc::scene::solid_of;
use seamwright_doc::{Document, ObjectId};

use crate::cloth::PieceCloth;
use crate::fabric::COTTON;
use crate::mesh::PieceMesh;
use crate::scene::nearest_vertex;
use crate::solver::{PinGoal, SimPin};

#[cfg(test)]
mod tests;

/// Millimetres per metre.
const MM_PER_M: f64 = 1000.0;

/// A pin as drawn: where it pulls to and the spot it holds.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::ObjectId;
/// use seamwright_sim::PlacedPin;
///
/// let placed = PlacedPin {
///     pin: ObjectId::from_raw(1).unwrap(),
///     place: DVec3::new(0.0, 2.0, 0.0),
///     spot: DVec3::ZERO,
/// };
/// assert_eq!(placed.place.y, 2.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPin {
    /// The pin object.
    pub pin: ObjectId,
    /// The world point the pin pulls its spot toward, millimetres, raised to the collision
    /// thickness above the floor when it is lower.
    pub place: DVec3,
    /// The world position of the held vertex, millimetres.
    pub spot: DVec3,
}

/// The triangle of `mesh` nearest `point` (pattern millimetres) and the barycentric weights of
/// the nearest point of that triangle. The corners are ordered counter-clockwise in the pattern
/// plane, with the weights in the same order. A point inside a triangle gives itself; a point
/// outside every triangle gives the nearest point of the mesh, the lowest triangle index winning a
/// tie.
///
/// Source: Ericson 2005, "Real-Time Collision Detection", section 5.1.5 (closest point on a
/// triangle), in the pattern plane. Chosen over a containment test alone so that a point left
/// outside its piece by an edit still has a place.
pub(crate) fn locate(mesh: &PieceMesh, point: DVec2) -> ([u32; 3], DVec3) {
    let mut best: Option<(f64, [u32; 3], DVec3)> = None;
    for triangle in &mesh.triangles {
        let corners = triangle.map(|i| mesh.vertices[i as usize]);
        let counter_clockwise = (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]) >= 0.0;
        let (ordered, corners) = if counter_clockwise {
            (*triangle, corners)
        } else {
            (
                [triangle[0], triangle[2], triangle[1]],
                [corners[0], corners[2], corners[1]],
            )
        };
        let weights = closest_weights(corners, point);
        let nearest = corners[0] * weights.x + corners[1] * weights.y + corners[2] * weights.z;
        let distance = nearest.distance_squared(point);
        if best.is_none_or(|(least, _, _)| distance < least) {
            best = Some((distance, ordered, weights));
        }
    }
    let (_, corners, weights) = best.expect("a piece mesh has a triangle");
    (corners, weights)
}

/// The barycentric weights of the point of the triangle `corners` nearest `p`.
fn closest_weights(corners: [DVec2; 3], p: DVec2) -> DVec3 {
    let [a, b, c] = corners;
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return DVec3::X;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return DVec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return DVec3::new(1.0 - v, v, 0.0);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return DVec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return DVec3::new(1.0 - w, 0.0, w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return DVec3::new(0.0, 1.0 - w, w);
    }
    let denominator = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denominator, vc * denominator);
    DVec3::new(1.0 - v - w, v, w)
}

/// The point of the triangle `corners` at barycentric `weights`, moved `offset` along the front
/// normal (the side the corners' counter-clockwise order faces, the cross product of the first two
/// edges). The offset is in the unit of the corners.
pub(crate) fn cloth_point(corners: [DVec3; 3], weights: DVec3, offset: f64) -> DVec3 {
    let point = corners[0] * weights.x + corners[1] * weights.y + corners[2] * weights.z;
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or_zero();
    point + normal * offset
}

/// `place` with its height raised to `thickness` when lower: the floor wins over a pin, and the
/// cloth rests one collision thickness above it. `place` and `thickness` share one unit.
pub(crate) fn above_floor(place: DVec3, thickness: f64) -> DVec3 {
    DVec3::new(place.x, place.y.max(thickness), place.z)
}

/// The place of a goal, in the unit of `corner` and `thickness`: a point goal is scaled from
/// millimetres by `unit` (1 for millimetres, 0.001 for metres); a cloth goal is the point of the
/// target's triangle given by `corner(piece, vertex)`, moved off the cloth by `thickness`; both
/// are then raised above the floor.
pub(crate) fn goal_place(
    goal: &PinGoal,
    unit: f64,
    corner: impl Fn(usize, u32) -> DVec3,
    thickness: f64,
) -> DVec3 {
    let place = match *goal {
        PinGoal::Point(point) => point * unit,
        PinGoal::Cloth {
            piece,
            corners,
            weights,
        } => cloth_point(corners.map(|v| corner(piece, v)), weights, thickness),
    };
    above_floor(place, thickness)
}

/// Binds a pin to the cloth it holds: the index in `cloths` of the held piece and the pin as the
/// solver takes it. The held vertex is the mesh vertex nearest the anchor. The goal is the pin's
/// point for no target; for a primitive, the point carried by the primitive's placement and moved
/// out along its surface normal there by `thickness_mm`; for a piece, the triangle of that piece's
/// mesh holding the pin's pattern point. `None` when the held piece or the target piece has no
/// cloth in `cloths`, or the target is neither a primitive nor a piece.
pub(crate) fn resolve(
    pin: &PinView,
    document: &Document,
    cloths: &[PieceCloth],
    thickness_mm: f64,
) -> Option<(usize, SimPin)> {
    let held = cloths.iter().position(|cloth| cloth.piece == pin.piece)?;
    let vertex = nearest_vertex(&cloths[held].mesh, pin.anchor);
    let goal = match pin.to {
        None => PinGoal::Point(pin.at),
        Some(target) => match document.object(target).and_then(solid_of) {
            Some(solid) => {
                let world = solid.to_world().transform_point3(pin.at);
                let normal = solid.signed_distance(world).normal;
                PinGoal::Point(world + normal * thickness_mm)
            }
            None => {
                let piece = cloths.iter().position(|cloth| cloth.piece == target)?;
                let (corners, weights) = locate(&cloths[piece].mesh, pin.at.truncate());
                PinGoal::Cloth {
                    piece,
                    corners,
                    weights,
                }
            }
        },
    };
    Some((
        held,
        SimPin {
            vertex,
            goal,
            strength_n_m: pin.strength_n_m,
            target_strength_n_m: pin.target_strength_n_m,
        },
    ))
}

/// Where every pin of `document` pulls to and the spot it holds, in object order, for the cloths
/// `cloths` drawn at `positions`: `positions[i]` holds the world position of each mesh vertex of
/// `cloths[i]`, millimetres. The positions a cloth holds itself are not read, so a caller places
/// pins over a running cloth without copying its positions into a cloth. A pin whose cloth or
/// target has no cloth in `cloths` is left out. The place is the one the solver starts a step
/// with: a cloth target's triangle moved off its front by the collision thickness, then raised to
/// the thickness above the floor.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_sim::pin_places;
///
/// assert!(pin_places(&Document::new(), &[], &[]).is_empty());
/// ```
pub fn pin_places(
    document: &Document,
    cloths: &[PieceCloth],
    positions: &[&[DVec3]],
) -> Vec<PlacedPin> {
    let thickness_mm = COTTON.thickness_m * MM_PER_M;
    document
        .objects_of_kind(&ClothKinds::new().pin)
        .filter_map(|object| {
            let view = PinView::read(object).ok()?;
            let (held, pin) = resolve(&view, document, cloths, thickness_mm)?;
            let place = goal_place(
                &pin.goal,
                1.0,
                |piece, vertex| positions[piece][vertex as usize],
                thickness_mm,
            );
            Some(PlacedPin {
                pin: object.id(),
                place,
                spot: positions[held][pin.vertex as usize],
            })
        })
        .collect()
}
