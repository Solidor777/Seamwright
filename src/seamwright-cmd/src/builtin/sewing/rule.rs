// SPDX-License-Identifier: GPL-3.0-only
//! The after-edit rule that keeps seams in step with the pattern.
//!
//! A place of a seam is a segment and a share of its length, so an edit that leaves a contour's
//! segments as they are needs no change. An edit that changes the list moves each end to the place
//! of the new contour nearest to where it was, in the pattern plane; a side round a whole closed
//! contour goes round the new one. A seam with a side whose contour is gone or that has no length
//! left, as when its ends pass each other, is removed. A locked seam is kept in step like any other, and the record of a run is left
//! alone.

use seamwright_doc::pattern::{
    ContourGeom, MIN_SIDE_MM, PatternGeometry, SeamSide, SideGeom, nearest_place, place_at,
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
            nearest_place(contour, was.at(0.0).point).0,
            nearest_place(contour, was.at(1.0).point).0,
        )
    };
    let side = SeamSide { from, to, ..*side };
    // Each end moves on its own, so the two can pass each other, and the walk between them then
    // covers the rest of the contour. A side that keeps its order still holds the place nearest to
    // its old middle.
    let middle = contour.path.closest(was.at(0.5).point);
    SideGeom::read(now, &side)?.fraction_of(contour.path.length_at(middle.index, middle.t))?;
    Some(side)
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
