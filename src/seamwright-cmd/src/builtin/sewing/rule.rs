// SPDX-License-Identifier: GPL-3.0-only
//! The after-edit rule that keeps seams in step with the pattern.
//!
//! A place of a seam is a segment and a share of its length, so an edit that leaves a contour's
//! list of segments as it is needs no change. After an edit that changes the list, an end whose
//! point is still on the contour stays there. Another end goes to the nearest point, in the pattern
//! plane, of the edges that the edit made or reshaped, or of the whole contour when there is none.
//! A side round a whole closed contour goes round the new one. A seam is removed when the contour
//! of a side is gone, when a side has no length left, or when the new side covers an unchanged edge
//! that the side did not cover, as when its ends pass each other. A locked seam is kept in step like
//! any other, and the record of a run is left alone.

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourGeom, ContourPlace, EdgeGeom, MIN_SIDE_MM, PatternGeometry, SeamSide, SideGeom,
    nearest_place, place_at,
};
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{Document, ObjectId, Transaction};

use super::store;
use crate::CommandError;

/// Whether the object `id` of `document` is a pattern object.
fn is_pattern(document: &Document, id: ObjectId) -> bool {
    document.object(id).is_some_and(|object| {
        object.kind().to_string().split('.').next() == Some(seamwright_doc::pattern::NAMESPACE)
    })
}

/// Whether the two contours list the same segments in the same order.
fn same_segments(a: &ContourGeom, b: &ContourGeom) -> bool {
    a.edges
        .iter()
        .map(|edge| edge.segment)
        .eq(b.edges.iter().map(|edge| edge.segment))
}

/// Whether `was` holds the segment of `edge`, an edge of `contour`, along the same curves.
fn is_unchanged(was: &ContourGeom, contour: &ContourGeom, edge: &EdgeGeom) -> bool {
    was.edges.iter().any(|old| {
        old.segment == edge.segment
            && was.path.curves()[old.curves.clone()] == contour.path.curves()[edge.curves.clone()]
    })
}

/// The place on `contour` for an end of a side that was at the point `at` of `was`.
fn new_place(was: &ContourGeom, contour: &ContourGeom, at: DVec2) -> ContourPlace {
    let (nearest, distance_mm) = nearest_place(contour, at);
    if distance_mm < MIN_SIDE_MM {
        return nearest;
    }
    // The point is gone, so its end belongs to what replaces it. An edge the edit left alone can
    // be closer, on the far side of the other end.
    let curves = contour.path.curves();
    contour
        .edges
        .iter()
        .filter(|edge| !is_unchanged(was, contour, edge))
        .flat_map(|edge| edge.curves.clone())
        .map(|index| (index, curves[index].closest(at)))
        .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
        .map_or(nearest, |(index, found)| {
            place_at(contour, contour.path.length_at(index, found.t))
        })
}

/// `side`, read from `old`, placed on `contour` of `now`, which lists other segments than the one
/// in `old` does. [`None`] when the side did not read, or its new ends leave it no length.
fn moved(
    old: &PatternGeometry,
    now: &PatternGeometry,
    contour: &ContourGeom,
    side: &SeamSide,
) -> Option<SeamSide> {
    let was = SideGeom::read(old, side)?;
    let whole = was.contour().closed && was.contour().path.length() - was.length_mm() < MIN_SIDE_MM;
    let (from, to) = if whole {
        let start = place_at(contour, 0.0);
        let end = place_at(contour, contour.path.length());
        if side.forward {
            (start, end)
        } else {
            (end, start)
        }
    } else {
        (
            new_place(was.contour(), contour, was.at(0.0).point),
            new_place(was.contour(), contour, was.at(1.0).point),
        )
    };
    let side = SeamSide { from, to, ..*side };
    let new = SideGeom::read(now, &side)?;
    // Ends that pass each other leave the walk between them to cover the rest of the contour.
    let covered = was.segments();
    let ran_on = !whole
        && new.segments().iter().any(|segment| {
            !covered.contains(segment)
                && contour.edges.iter().any(|edge| {
                    edge.segment == *segment && is_unchanged(was.contour(), contour, edge)
                })
        });
    (!ran_on).then_some(side)
}

/// `seam` as it is after the edit, or [`None`] when the edit leaves it no usable side.
fn kept(old: &PatternGeometry, now: &PatternGeometry, seam: &SeamView) -> Option<SeamView> {
    let mut kept = seam.clone();
    for side in &mut kept.sides {
        let contour = now.contour(side.contour)?;
        if let Some(was) = old.contour(side.contour)
            && !same_segments(was, contour)
        {
            *side = moved(old, now, contour, side)?;
        }
        SideGeom::read(now, side)?;
    }
    Some(kept)
}

/// Brings every seam in step after an edit that touched a pattern object.
pub(super) fn keep_seams_in_step(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    let kind = SewingKinds::new().seam;
    let seams: Vec<(ObjectId, SeamView)> = tx
        .document()
        .objects_of_kind(&kind)
        .filter_map(|object| Some((object.id(), SeamView::read(object).ok()?)))
        .collect();
    if seams.is_empty() {
        return Ok(());
    }
    let touched = tx.touched();
    let before = tx.before();
    if !touched
        .iter()
        .any(|&id| is_pattern(tx.document(), id) || is_pattern(&before, id))
    {
        return Ok(());
    }
    let old = PatternGeometry::build(&before);
    let now = PatternGeometry::build(tx.document());
    for (id, seam) in seams {
        match kept(&old, &now, &seam) {
            Some(kept) => store(tx, id, &kept)?,
            None => {
                tx.remove(id)?;
            }
        }
    }
    Ok(())
}
