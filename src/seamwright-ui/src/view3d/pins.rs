// SPDX-License-Identifier: GPL-3.0-only
//! The pin tool of the 3D view: what a primary click does while the tool is on.
//!
//! A click on a pin marker removes that pin. A click on cloth pins the mesh vertex of the hit
//! triangle that lies nearest the hit point, at the position the vertex is drawn at, so the pin
//! holds the cloth where it is.

use glam::{DVec2, DVec3};
use seamwright_doc::cloth::ClothKinds;
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::{Ray3, Solid};

use super::cloth::ClothLayer;

/// What a click of the pin tool does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PinClick {
    /// Remove the pin.
    Remove(ObjectId),
    /// Add a pin on `piece` at the pattern position `anchor`, pinned in space at `at` in the world.
    Add {
        /// The piece whose vertex is pinned.
        piece: ObjectId,
        /// The vertex's position in the piece's pattern plane, in millimetres.
        anchor: DVec2,
        /// The vertex's drawn position in the world, in millimetres.
        at: DVec3,
    },
}

/// The action of a click along `ray`: the nearest primitive of `solids`, pin or unlocked cloth
/// among the last built lists of `layer` decides, and a click that meets no pin or cloth first
/// does nothing.
pub(crate) fn pin_click(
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
        return Some(PinClick::Remove(id));
    }
    let hit = layer.hit(ray, true).filter(|hit| hit.piece == id)?;
    let (anchor, at) = layer.nearest_vertex(&hit)?;
    Some(PinClick::Add {
        piece: hit.piece,
        anchor,
        at,
    })
}
