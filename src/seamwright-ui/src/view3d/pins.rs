// SPDX-License-Identifier: GPL-3.0-only
//! The pin tool of the 3D view: what the two primary clicks of the tool do.
//!
//! The first click either selects a pin marker or starts a pin on the cloth: the mesh vertex of
//! the hit triangle that lies nearest the hit point is the held spot. The second click names what
//! the spot is pinned to: the nearest primitive or cloth under the pointer, else a point in space
//! on the plane through the spot that faces the camera.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::ClothKinds;
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::{Ray3, Solid};
use seamwright_render::view3d::pick;

use super::cloth::ClothLayer;

/// A pin the first click started: the cloth vertex it holds. Where that vertex is drawn is read
/// from the cloth layer each time it is needed, because a running cloth moves it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StartedPin {
    /// The piece whose vertex is held.
    pub(crate) piece: ObjectId,
    /// The held vertex's position in the piece's pattern plane, in millimetres.
    pub(crate) anchor: DVec2,
}

/// What the first click of the pin tool does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PinClick {
    /// Make the pin the whole selection.
    Select(ObjectId),
    /// Start a pin at the cloth spot.
    Start(StartedPin),
}

/// What the second click pins the spot to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PinEnd {
    /// The primitive or piece pinned to, or `None` for a point in space.
    pub(crate) to: Option<ObjectId>,
    /// The pinned point in the frame of `to`, in millimetres: the primitive's own frame, the piece's
    /// pattern plane with z = 0, or the world for a point in space.
    pub(crate) at: DVec3,
    /// The pinned point in the world, in millimetres.
    pub(crate) world: DVec3,
}

/// The action of the first click along `ray`: the nearest primitive of `solids`, pin or unlocked
/// cloth among the last built lists of `layer` decides; a pin is selected, cloth not hidden by a
/// primitive starts a pin, and anything else does nothing.
pub(crate) fn first_click(
    layer: &ClothLayer,
    document: &Document,
    solids: &[(ObjectId, Solid)],
    ray: &Ray3,
) -> Option<PinClick> {
    let (id, _) = layer.pick_nearest(solids, ray, true)?;
    let pin = &ClothKinds::new().pin;
    if document
        .object(id)
        .is_some_and(|object| object.kind() == pin)
    {
        return Some(PinClick::Select(id));
    }
    let hit = layer.hit(ray, true).filter(|hit| hit.piece == id)?;
    let (anchor, _) = layer.nearest_vertex(&hit)?;
    Some(PinClick::Start(StartedPin {
        piece: hit.piece,
        anchor,
    }))
}

/// What the second click along `ray` pins the cloth spot `spot` (world millimetres, where the held
/// vertex is drawn now) to: the nearest hit among every
/// primitive of `solids` and every drawn cloth, locked ones included. A primitive gives its id and
/// the hit in its own frame, a cloth its piece and the hit's pattern point, and no hit a point in
/// space on the plane through the spot facing `view_direction`. Pins are not targets.
pub(crate) fn second_click(
    layer: &ClothLayer,
    solids: &[(ObjectId, Solid)],
    spot: DVec3,
    view_direction: DVec3,
    ray: &Ray3,
) -> PinEnd {
    let primitive = pick(solids, ray).and_then(|id| {
        let (_, solid) = solids.iter().find(|(other, _)| *other == id)?;
        Some((id, solid, solid.ray_hit(ray)?))
    });
    let cloth = layer
        .hit(ray, false)
        .and_then(|hit| Some((hit, layer.pattern_point(&hit)?)));
    match (primitive, cloth) {
        (Some((id, solid, distance)), cloth)
            if cloth.is_none_or(|(hit, _)| distance <= hit.distance) =>
        {
            let world = ray.origin + ray.dir * distance;
            PinEnd {
                to: Some(id),
                at: local_point(solid, world),
                world,
            }
        }
        (_, Some((hit, point))) => PinEnd {
            to: Some(hit.piece),
            at: point.extend(0.0),
            world: hit.point,
        },
        _ => {
            let world = space_point(ray, spot, view_direction);
            PinEnd {
                to: None,
                at: world,
                world,
            }
        }
    }
}

/// The point where `ray` meets the plane through `spot` with normal `view_direction`, in
/// millimetres. The plane faces the camera, so a point in space follows the pointer on the screen.
/// A ray parallel to the plane meets it nowhere; the camera's own rays never are, since the
/// plane's normal is the camera's direction.
/// Source: Ericson 2005, "Real-Time Collision Detection", section 5.3.1 (ray and plane).
pub(crate) fn space_point(ray: &Ray3, spot: DVec3, view_direction: DVec3) -> DVec3 {
    let along = (spot - ray.origin).dot(view_direction) / ray.dir.dot(view_direction);
    ray.origin + ray.dir * along
}

/// The point `world` in the own frame of `solid`, in millimetres: the inverse of
/// `Solid::to_world`.
pub(crate) fn local_point(solid: &Solid, world: DVec3) -> DVec3 {
    solid.to_world().inverse().transform_point3(world)
}
