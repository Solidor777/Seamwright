// SPDX-License-Identifier: GPL-3.0-only
//! The places of pins: where each pin pulls the cloth it holds.
//!
//! A pin has a held side (a point of a piece's cloth, in a triangle of its mesh) and a goal: a point in the world, or a point
//! of another piece's cloth carried by that cloth's triangle. The solver and the drawing of pins
//! both compute the place of a point goal, and of the stronger side's excess of a cloth pull,
//! through [`goal_place`]. A cloth goal lies one collision thickness off the target on a side of
//! it, given by [`held_side`]. The solver keeps each pin's side between steps, and [`pin_places`]
//! takes the side from those kept sides when a run gives them, so for a run's own positions the
//! drawn place is the solved place; with no run it takes the side of the held point as drawn. The
//! shared part of a cloth pull is not that place: the solver evaluates
//! it at each Newton iterate, aimed one collision thickness off the target on the pin's side, with
//! no floor raise, so the drawing shows only the stronger side's goal.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::{ClothKinds, PinView};
use seamwright_doc::scene::solid_of;
use seamwright_doc::{Document, ObjectId};

use crate::cloth::PieceCloth;
use crate::fabric::COTTON;
use crate::mesh::PieceMesh;
use crate::solver::{PinGoal, SimPin};

#[cfg(test)]
mod tests;

/// Millimetres per metre.
const MM_PER_M: f64 = 1000.0;

/// The distance from a target triangle's plane within which a held point counts as in the plane
/// and takes the front at a pin's first step, metres. Far below the 2 mm collision thickness, and
/// far above the rounding of a distance worked out from positions of a few metres (about 1e-15 m),
/// so a point placed in the plane takes the front in the solver's metres and in the drawing's
/// millimetres alike.
pub(crate) const IN_PLANE_M: f64 = 1e-9;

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
    /// The world position of the held point, millimetres.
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
///
/// # Panics
///
/// When `mesh` has no triangle.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_sim::locate;
/// use seamwright_sim::mesh::PieceMesh;
///
/// let mesh = PieceMesh {
///     vertices: vec![DVec2::ZERO, DVec2::new(10.0, 0.0), DVec2::new(0.0, 10.0)],
///     triangles: vec![[0, 1, 2]],
///     boundary: 3,
/// };
/// let (corners, weights) = locate(&mesh, DVec2::new(5.0, 0.0));
/// assert_eq!((corners, weights), ([0, 1, 2], DVec3::new(0.5, 0.5, 0.0)));
/// ```
pub fn locate(mesh: &PieceMesh, point: DVec2) -> ([u32; 3], DVec3) {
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
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_sim::cloth_point;
///
/// let corners = [DVec3::ZERO, DVec3::X, DVec3::Y];
/// let point = cloth_point(corners, DVec3::new(0.5, 0.25, 0.25), 2.0);
/// assert_eq!(point, DVec3::new(0.25, 0.25, 2.0));
/// ```
pub fn cloth_point(corners: [DVec3; 3], weights: DVec3, offset: f64) -> DVec3 {
    let point = corners[0] * weights.x + corners[1] * weights.y + corners[2] * weights.z;
    point + front_normal(corners) * offset
}

/// The unit front normal of the triangle `corners`: the cross product of its first two edges,
/// normalised; zero for a degenerate triangle.
fn front_normal(corners: [DVec3; 3]) -> DVec3 {
    (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or_zero()
}

/// The side of the target triangle `corners` that a pin to cloth aims its held point `held` at:
/// 1 for the front (along the normal of [`cloth_point`]), -1 for the back. With no side `kept`
/// from the step before, it is the sign of the held point's distance to the triangle's plane
/// through the point at `weights`, the front when that distance is within `in_plane` of zero. A
/// kept side changes only when the held point is more than `thickness` from that plane on the
/// other side, so rounding near the plane cannot flip it. `held`, `corners`, `thickness` and
/// `in_plane` share one unit.
pub(crate) fn held_side(
    held: DVec3,
    corners: [DVec3; 3],
    weights: DVec3,
    kept: Option<f64>,
    thickness: f64,
    in_plane: f64,
) -> f64 {
    let distance = (held - cloth_point(corners, weights, 0.0)).dot(front_normal(corners));
    match kept {
        Some(side) if side * distance >= -thickness => side,
        _ if distance < -in_plane => -1.0,
        _ => 1.0,
    }
}

/// `place` with its height raised to `thickness` when lower: the floor wins over a pin, and the
/// cloth rests one collision thickness above it. `place` and `thickness` share one unit.
pub(crate) fn above_floor(place: DVec3, thickness: f64) -> DVec3 {
    DVec3::new(place.x, place.y.max(thickness), place.z)
}

/// The place of a goal, in the unit of `corner` and `thickness`: a point goal is scaled from
/// millimetres by `unit` (1 for millimetres, 0.001 for metres); a cloth goal is the point of the
/// target's triangle given by `corner(piece, vertex)`, moved `side` times `thickness` along the
/// triangle's front normal (`side` 1 in front, -1 behind, as [`held_side`] gives it); both are
/// then raised above the floor. A point goal does not read `side`.
pub(crate) fn goal_place(
    goal: &PinGoal,
    side: f64,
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
        } => cloth_point(corners.map(|v| corner(piece, v)), weights, side * thickness),
    };
    above_floor(place, thickness)
}

/// Binds a pin to the cloth it holds: the index in `cloths` of the held piece and the pin as the
/// solver takes it. The held point is the point of the held piece's mesh at the anchor
/// ([`locate`]). The goal is the pin's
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
    let (held_corners, held_weights) = locate(&cloths[held].mesh, pin.anchor);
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
            corners: held_corners,
            weights: held_weights,
            goal,
            strength_n_m: pin.strength_n_m,
            target_strength_n_m: pin.target_strength_n_m,
        },
    ))
}

/// Every pin of `document` that [`resolve`] binds over `cloths`, with its object id: one list per
/// cloth of `cloths`, holding in object order the pins whose held point is on that cloth. A run's
/// scene lists its pins in this order, piece by piece, and so does a snapshot's `pin_sides`.
pub(crate) fn resolve_pins(
    document: &Document,
    cloths: &[PieceCloth],
    thickness_mm: f64,
) -> Vec<Vec<(ObjectId, SimPin)>> {
    let mut pins = vec![Vec::new(); cloths.len()];
    for object in document.objects_of_kind(&ClothKinds::new().pin) {
        let Ok(view) = PinView::read(object) else {
            continue;
        };
        if let Some((held, pin)) = resolve(&view, document, cloths, thickness_mm) {
            pins[held].push((object.id(), pin));
        }
    }
    pins
}

/// Where every pin of `document` pulls to and the spot it holds, in object order, for the cloths
/// `cloths` drawn at `positions`: `positions[i]` holds the world position of each mesh vertex of
/// `cloths[i]`, millimetres. The positions a cloth holds itself are not read, so a caller places
/// pins over a running cloth without copying its positions into a cloth. A pin whose cloth or
/// target has no cloth in `cloths` is left out. A cloth target's place is its point moved one
/// collision thickness off the triangle on a side, then raised to the thickness above the floor.
///
/// `sides` is the `pin_sides` of a run's snapshot: the side the solver keeps for each pin, in the
/// order the run's scene lists its pins. With it, a pin's side is the one the solver's next step
/// takes from these positions: the kept side, changed only when the held point is more than the
/// thickness from the target's plane on the other side; so for a snapshot's own positions the
/// drawn place is the solved place. With `None` (no run), and for a pin with no entry in `sides`,
/// the side is the one a run's first step takes: the side of the held point, the front for a held
/// point within `IN_PLANE_M` of the triangle's plane.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_sim::pin_places;
///
/// assert!(pin_places(&Document::new(), &[], &[], None).is_empty());
/// ```
pub fn pin_places(
    document: &Document,
    cloths: &[PieceCloth],
    positions: &[&[DVec3]],
    sides: Option<&[f64]>,
) -> Vec<PlacedPin> {
    let thickness_mm = COTTON.thickness_m * MM_PER_M;
    let corner = |piece: usize, vertex: u32| positions[piece][vertex as usize];
    let mut placed: Vec<PlacedPin> = resolve_pins(document, cloths, thickness_mm)
        .into_iter()
        .enumerate()
        .flat_map(|(held, pins)| pins.into_iter().map(move |(id, pin)| (held, id, pin)))
        .enumerate()
        .map(|(index, (held, id, pin))| {
            let spot = cloth_point(pin.corners.map(|v| corner(held, v)), pin.weights, 0.0);
            let side = match pin.goal {
                PinGoal::Point(_) => 1.0,
                PinGoal::Cloth {
                    piece,
                    corners,
                    weights,
                } => held_side(
                    spot,
                    corners.map(|v| corner(piece, v)),
                    weights,
                    sides.and_then(|sides| sides.get(index).copied()),
                    thickness_mm,
                    IN_PLANE_M * MM_PER_M,
                ),
            };
            PlacedPin {
                pin: id,
                place: goal_place(&pin.goal, side, 1.0, corner, thickness_mm),
                spot,
            }
        })
        .collect();
    placed.sort_by_key(|placed| placed.pin);
    placed
}
