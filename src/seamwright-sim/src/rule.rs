// SPDX-License-Identifier: GPL-3.0-only
//! The after-edit rule that keeps stored cloth and pins in step with the pattern.
//!
//! Every command edit runs the rule, so no command declares what kind of edit it made; the rule
//! reads it from the document. A piece that keeps its particle distance and its segments, and
//! whose sampled boundary moved as one rigid motion of the pattern plane, stays where it is in the
//! world: the placement absorbs the motion, as does the start stored with the cloth, and the
//! stored mesh and the anchors of the pins held on it follow it in the pattern plane, as do the
//! pinned points of the pins pinned to it. Any other
//! change to a piece's outline, holes or internal lines, and a change of its segments or its
//! particle distance, carries the drape over to the new pattern: the cloth stays in place in 3D,
//! its mesh is moved or made again, each seam with a side on the piece stays sewn or unsewn as it
//! was and holds no pulls, and, when the segments are kept, the pins stay on their spots of the
//! cloth. A piece turned over, or whose new outline cannot be meshed when a new mesh is needed,
//! goes flat at its placement, and each seam with a side on it is then not sewn and holds no
//! pulls. A placement changed by the edit itself carries the drape rigidly with the piece and
//! leaves every pin alone, since a pin moves only with what it is pinned to. A pin whose target no
//! longer exists is removed. The flat pattern stays the rest state: the rule never derives a rest
//! shape from a drape.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandError;
use seamwright_doc::cloth::{ClothKinds, ClothView, PinView};
use seamwright_doc::pattern::{PatternGeometry, PieceGeom, PieceView, Placement};
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{Document, KindId, ObjectId, ParamName, Transaction, Value};

use crate::carry::{carry_cloth, carry_point, keeps_segments};
use crate::mesh::{PieceMesh, PieceRings, piece_rings};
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

/// The seams of `document` with a side on `piece`, as `geometry` places the sides, with their ids.
fn seams_on(
    document: &Document,
    geometry: &PatternGeometry,
    piece: ObjectId,
) -> Vec<(ObjectId, SeamView)> {
    document
        .objects_of_kind(&SewingKinds::new().seam)
        .filter_map(|object| Some((object.id(), SeamView::read(object).ok()?)))
        .filter(|(_, seam)| {
            seam.sides.iter().any(|side| {
                geometry
                    .owner(side.contour)
                    .is_some_and(|owner| owner.piece == piece)
            })
        })
        .collect()
}

/// Clears what a run stored of each seam with a side on `piece`, as `geometry` places the sides:
/// the seam is then not sewn and holds no pulls. A value that is so already is not written.
pub(crate) fn clear_seam_runs(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    piece: ObjectId,
) -> Result<(), CommandError> {
    for (id, seam) in seams_on(tx.document(), geometry, piece) {
        if seam.sewn {
            tx.set(id, &pn("sewn"), Value::Bool(false))?;
        }
    }
    clear_seam_pulls(tx, geometry, piece)
}

/// Clears the stored pulls of each seam with a side on `piece`; `sewn` stays.
fn clear_seam_pulls(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    piece: ObjectId,
) -> Result<(), CommandError> {
    for (id, seam) in seams_on(tx.document(), geometry, piece) {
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
        // The start takes the motion in as the placement does, so it stays put in the world.
        if let Some(start) = view.start {
            let start = start.after_rigid_2d(motion.angle, motion.offset);
            let position = Value::List(vec![Value::Point3(start.position)]);
            let rotation = Value::List(vec![Value::Rotation(start.rotation)]);
            tx.set(id, &pn("start_position"), position)?;
            tx.set(id, &pn("start_rotation"), rotation)?;
        }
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

/// Carries the drape of the piece `was` over to the edited piece `is` of `geometry`, whose
/// particle distance was and is `particle_mm` millimetres. A piece with no stored cloth only has
/// its seams cleared.
fn carry_drape(
    tx: &mut Transaction<'_>,
    geometry: &PatternGeometry,
    was: &PieceGeom,
    is: &PieceGeom,
    particle_mm: [f64; 2],
) -> Result<(), CommandError> {
    let cloths = cloths_of(tx.document(), is.id);
    if cloths.is_empty() {
        return clear_seam_runs(tx, geometry, is.id);
    }
    for (id, view) in cloths {
        let held = pins_of(tx.document(), is.id);
        let pinned = pins_pinned_to(tx.document(), is.id);
        let Some(carried) = carry_cloth(tx.document(), geometry, was, is, particle_mm, &view)
        else {
            tx.remove(id)?;
            clear_seam_runs(tx, geometry, is.id)?;
            continue;
        };
        let stored = view.values();
        for (name, value) in carried.cloth.values() {
            if stored.get(&name) != Some(&value) {
                tx.set(id, &name, value)?;
            }
        }
        clear_seam_pulls(tx, geometry, is.id)?;
        let Some(moved) = carried.moved else {
            continue;
        };
        let old = PieceMesh {
            vertices: view.vertices,
            triangles: view.triangles,
            boundary: view.boundary,
        };
        for (pin, view) in held {
            let anchor = carry_point(&old, &moved, view.anchor);
            if anchor != view.anchor {
                tx.set(pin, &pn("anchor"), Value::Point(anchor))?;
            }
        }
        for (pin, view) in pinned {
            let at = carry_point(&old, &moved, view.at.truncate()).extend(view.at.z);
            if at != view.at {
                tx.set(pin, &pn("at"), Value::Point3(at))?;
            }
        }
    }
    Ok(())
}

/// Keeps stored cloth and pins consistent with what the edit did to the pattern.
///
/// First, when a touched id names no object now, it removes every pin whose target names no
/// object, whatever the kinds touched. Then it returns when no touched object is of a pattern or
/// simulation kind, now or before the edit. Otherwise it removes the cloth and pins of removed
/// pieces and carries the drape with a placement the edit changed (pins stay). A piece whose
/// particle distance and sampled boundary are both unchanged is left alone. A piece that keeps
/// its particle distance and its segments, and whose every boundary point moved by one rigid 2D
/// motion, has the motion absorbed into its placement (the piece stays still in 3D; its pins'
/// anchors and the pinned points of the pins pinned to it follow). Each other changed piece keeps
/// its drape on its new pattern: the stored cloth is moved or meshed again, the seams with a side
/// on it lose their pulls and stay sewn or unsewn, and, when the segments are kept, its pins and
/// the pins pinned to it stay on their spots of the cloth. When the drape cannot be carried the
/// cloth is removed (the piece is flat at its placement) and the record of its seams cleared, as
/// is the record of the seams of a changed piece that has no cloth. A value of the cloth or of a
/// pin that does not change is not written. Source of the rigid fit: Kabsch 1976, "A solution for
/// the best rotation to relate two sets of vectors", through [`rigid_motion`].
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
    seamwright_prof::scope!(crate::prof::SIM, "sim.keep_in_step");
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
        if was_mm == is_mm {
            let (was, is) = (piece_rings(previous, was_mm), piece_rings(piece, is_mm));
            if was == is {
                continue;
            }
            // A hole turned into an internal shape leaves every sampled point where it was, which
            // reads as no motion, and its mesh still lacks the filled part.
            if keeps_segments(previous, piece)
                && let Some(motion) = rigid_motion(&flatten(&was), &flatten(&is))
            {
                absorb_motion(tx, piece.id, motion)?;
                continue;
            }
        }
        carry_drape(tx, &now, previous, piece, [was_mm, is_mm])?;
    }
    Ok(())
}
