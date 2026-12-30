// SPDX-License-Identifier: GPL-3.0-only
//! The after-edit rule that keeps stored cloth and pins in step with the pattern.
//!
//! Every command edit runs the rule, so no command declares what kind of edit it made; the rule
//! reads it from the document. A piece whose sampled boundary moved as one rigid motion of the
//! pattern plane stays where it is in the world: the placement absorbs the motion and the stored
//! mesh and the anchors of the pins held on it follow it in the pattern plane, as do the pinned
//! points of the pins pinned to it. Any other change to a piece's outline, holes or internal lines
//! puts the piece back to flat at its placement, and each seam with a side on it is then not sewn
//! and holds no pulls. A placement changed by the edit itself carries the
//! drape rigidly with the piece and leaves every pin alone, since a pin moves only with what it is
//! pinned to. A pin whose target no longer exists is removed. The flat pattern stays the rest
//! state: the rule never derives a rest shape from a drape.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandError;
use seamwright_doc::cloth::{ClothKinds, ClothView, PinView};
use seamwright_doc::pattern::{PatternGeometry, PieceView, Placement};
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{Document, KindId, ObjectId, ParamName, Transaction, Value};

use crate::mesh::{PieceRings, piece_rings};
use crate::rigid_motion;

#[cfg(test)]
mod tests;

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter names of this module are valid")
}

/// Whether `kind` belongs to the pattern or the simulation namespace.
fn in_scope(kind: &KindId) -> bool {
    let text = kind.to_string();
    text.starts_with("pattern.") || text.starts_with("sim.")
}

/// The placement of the piece `id` in `document`, when it is a readable piece.
pub(crate) fn placement_of(document: &Document, id: ObjectId) -> Option<Placement> {
    let object = document.object(id)?;
    PieceView::read(object).ok().map(|view| view.placement)
}

/// The particle distance of the piece `id` in `document`, in millimetres, when it is a readable
/// piece.
pub(crate) fn particle_distance_of(document: &Document, id: ObjectId) -> Option<f64> {
    let object = document.object(id)?;
    PieceView::read(object)
        .ok()
        .map(|view| view.particle_distance_mm)
}

/// The stored cloth objects of `piece` in `document` that read, with their ids.
pub(crate) fn cloths_of(document: &Document, piece: ObjectId) -> Vec<(ObjectId, ClothView)> {
    document
        .objects_of_kind(&ClothKinds::new().cloth)
        .filter_map(|object| Some((object.id(), ClothView::read(object).ok()?)))
        .filter(|(_, view)| view.piece == piece)
        .collect()
}

/// The pin objects of `piece` in `document` that read, with their ids.
pub(crate) fn pins_of(document: &Document, piece: ObjectId) -> Vec<(ObjectId, PinView)> {
    document
        .objects_of_kind(&ClothKinds::new().pin)
        .filter_map(|object| Some((object.id(), PinView::read(object).ok()?)))
        .filter(|(_, view)| view.piece == piece)
        .collect()
}

/// The pin objects pinned to the object `target` in `document` that read, with their ids.
pub(crate) fn pins_pinned_to(document: &Document, target: ObjectId) -> Vec<(ObjectId, PinView)> {
    document
        .objects_of_kind(&ClothKinds::new().pin)
        .filter_map(|object| Some((object.id(), PinView::read(object).ok()?)))
        .filter(|(_, view)| view.to == Some(target))
        .collect()
}

/// Clears what a run stored of each seam with a side on `piece`, as `geometry` places the sides:
/// the seam is then not sewn and holds no pulls. A value that is so already is not written.
pub(crate) fn clear_seam_runs(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    piece: ObjectId,
) -> Result<(), CommandError> {
    let on_piece: Vec<(ObjectId, SeamView)> = tx
        .document()
        .objects_of_kind(&SewingKinds::new().seam)
        .filter_map(|object| Some((object.id(), SeamView::read(object).ok()?)))
        .filter(|(_, seam)| {
            seam.sides.iter().any(|side| {
                geometry
                    .owner(side.contour)
                    .is_some_and(|owner| owner.piece == piece)
            })
        })
        .collect();
    for (id, seam) in on_piece {
        if seam.sewn {
            tx.set(id, &pn("sewn"), Value::Bool(false))?;
        }
        if !seam.pulls_n.is_empty() {
            tx.set(id, &pn("pulls"), Value::List(Vec::new()))?;
        }
    }
    Ok(())
}

/// Every point of the sampled boundary of a piece in order: the outline, the holes, then the
/// internal lines, in millimetres.
pub(crate) fn flatten(rings: &PieceRings) -> Vec<DVec2> {
    rings
        .outline
        .iter()
        .chain(rings.holes.iter().flatten())
        .chain(rings.lines.iter().flat_map(|line| line.points.iter()))
        .copied()
        .collect()
}

/// A list value of 3D points.
fn points3(points: impl IntoIterator<Item = DVec3>) -> Value {
    Value::List(points.into_iter().map(Value::Point3).collect())
}

/// Removes the cloth and the pins whose piece no longer exists.
fn remove_orphans(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    let kinds = ClothKinds::new();
    let piece = pn("piece");
    let orphans: Vec<ObjectId> = tx
        .document()
        .objects_of_kind(&kinds.cloth)
        .chain(tx.document().objects_of_kind(&kinds.pin))
        .filter(|object| match object.value(&piece) {
            Some(Value::Ref(Some(id))) => tx.document().object(*id).is_none(),
            _ => true,
        })
        .map(|object| object.id())
        .collect();
    for id in orphans {
        tx.remove(id)?;
    }
    Ok(())
}

/// Removes the pins whose target names no object.
fn remove_pins_without_target(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    let to = pn("to");
    let dangling: Vec<ObjectId> = tx
        .document()
        .objects_of_kind(&ClothKinds::new().pin)
        .filter(|object| match object.value(&to) {
            Some(Value::Ref(Some(id))) => tx.document().object(*id).is_none(),
            _ => false,
        })
        .map(|object| object.id())
        .collect();
    for id in dangling {
        tx.remove(id)?;
    }
    Ok(())
}

/// Carries the drape of `piece` from the placement `old` to `new`.
fn carry_with_placement(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    old: &Placement,
    new: &Placement,
) -> Result<(), CommandError> {
    for (id, view) in cloths_of(tx.document(), piece) {
        let positions = points3(view.positions.iter().map(|p| old.carry(new, *p)));
        tx.set(id, &pn("positions"), positions)?;
    }
    Ok(())
}

/// Absorbs the rigid 2D motion `motion` of the piece `piece` into its placement and moves the
/// mesh vertices, the anchors of the pins held on it and the pinned points of the pins pinned to
/// it by it, leaving every world position alone. A pinned point keeps its z, which a piece target
/// does not read.
fn absorb_motion(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    motion: crate::Rigid2d,
) -> Result<(), CommandError> {
    let Some(current) = placement_of(tx.document(), piece) else {
        return Ok(());
    };
    let placed = current.after_rigid_2d(motion.angle, motion.offset);
    tx.set(piece, &pn("position"), Value::Point3(placed.position))?;
    tx.set(piece, &pn("rotation"), Value::Rotation(placed.rotation))?;
    for (id, view) in cloths_of(tx.document(), piece) {
        let vertices = Value::List(
            view.vertices
                .iter()
                .map(|v| Value::Point(motion.apply(*v)))
                .collect(),
        );
        tx.set(id, &pn("vertices"), vertices)?;
    }
    for (id, view) in pins_of(tx.document(), piece) {
        tx.set(id, &pn("anchor"), Value::Point(motion.apply(view.anchor)))?;
    }
    for (id, view) in pins_pinned_to(tx.document(), piece) {
        let moved = motion.apply(view.at.truncate());
        tx.set(id, &pn("at"), Value::Point3(moved.extend(view.at.z)))?;
    }
    Ok(())
}

/// Keeps stored cloth and pins consistent with what the edit did to the pattern.
///
/// First, when a touched id names no object now, it removes every pin whose target names no
/// object, whatever the kinds touched. Then it returns when no touched object is of a pattern or
/// simulation kind, now or before the edit. Otherwise it removes the cloth and pins of removed
/// pieces, carries the drape with a placement the edit changed (pins stay), removes the cloth of a piece whose
/// particle distance changed (the interior refinement differs even when the boundary samples do
/// not), and, for a piece whose sampled boundary changed, either absorbs one rigid 2D motion of
/// every boundary point into the placement (the piece stays still in 3D; its pins' anchors and the
/// pinned points of the pins pinned to it follow) or removes the piece's cloth (the piece is flat
/// at its placement). Where it removes a cloth for either reason it also clears what a run stored of
/// each seam with a side on the piece. Pins keep their anchors and pinned points in that second case. Nothing is written when nothing changes. Source of
/// the rigid fit: Kabsch 1976, "A solution for the best rotation to relate two sets of vectors",
/// through [`rigid_motion`].
///
/// # Errors
///
/// The error of a refused edit step.
pub(crate) fn keep_cloth_in_step(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    let touched = tx.touched();
    let mut relevant = touched.iter().any(|id| {
        tx.document()
            .object(*id)
            .is_some_and(|object| in_scope(object.kind()))
    });
    let mut before = None;
    let any_missing = touched.iter().any(|id| tx.document().object(*id).is_none());
    if any_missing {
        remove_pins_without_target(tx)?;
    }
    if !relevant && any_missing {
        let document = tx.before();
        relevant = touched.iter().any(|id| {
            document
                .object(*id)
                .is_some_and(|object| in_scope(object.kind()))
        });
        before = Some(document);
    }
    if !relevant {
        return Ok(());
    }
    let before = before.unwrap_or_else(|| tx.before());
    remove_orphans(tx)?;
    let now = PatternGeometry::build(tx.document());
    let old = PatternGeometry::build(&before);
    for piece in now.pieces() {
        let (Some(was), Some(is)) = (
            placement_of(&before, piece.id),
            placement_of(tx.document(), piece.id),
        ) else {
            continue;
        };
        if was != is {
            carry_with_placement(tx, piece.id, &was, &is)?;
        }
    }
    for piece in now.pieces() {
        let Some(previous) = old.piece(piece.id) else {
            continue;
        };
        let (Some(was_mm), Some(is_mm)) = (
            particle_distance_of(&before, piece.id),
            particle_distance_of(tx.document(), piece.id),
        ) else {
            continue;
        };
        if was_mm != is_mm {
            for (id, _) in cloths_of(tx.document(), piece.id) {
                tx.remove(id)?;
            }
            clear_seam_runs(tx, &now, piece.id)?;
            continue;
        }
        let (was, is) = (piece_rings(previous, was_mm), piece_rings(piece, is_mm));
        if was == is {
            continue;
        }
        match rigid_motion(&flatten(&was), &flatten(&is)) {
            Some(motion) => absorb_motion(tx, piece.id, motion)?,
            None => {
                for (id, _) in cloths_of(tx.document(), piece.id) {
                    tx.remove(id)?;
                }
                clear_seam_runs(tx, &now, piece.id)?;
            }
        }
    }
    Ok(())
}
