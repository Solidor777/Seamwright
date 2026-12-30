// SPDX-License-Identifier: GPL-3.0-only
//! The commands that copy pieces, primitives and internal contours to the session clipboard and
//! paste them back, plain or mirrored, once or several times.
//!
//! A copy is a [`Fragment`] of the selected pieces and primitives, or of the internal contours
//! when neither is selected. A paste inserts the clipboard `count` times, measures the first
//! insertion's exact piece bounds, then moves (and for a mirror paste reflects) every inserted
//! piece through [`ops::transform_points`](super::ops::transform_points). Pieces paste as new
//! pieces; a pasted primitive keeps the placement and size it was copied with, so it lands on its
//! original whatever the placement, count, interval and angle say, and a mirror paste refuses
//! one. The seams between copied pieces are copied with them; a pasted seam has no record of a run
//! and is not selected. Contours paste into [`ops::target_piece`](super::ops::target_piece), each one checked by
//! [`ops::check_inside`](super::ops::check_inside). Copy records no undo step; a paste is one.

use std::collections::BTreeSet;

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{
    ContourRole, PatternError, PatternGeometry, PatternKinds, PieceView,
};
use seamwright_doc::scene::SceneKinds;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{Fragment, ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Value};
use seamwright_geom::{Aabb, reflection_across, rotation_about};

use super::chord;
use super::create::{
    ANGLE, COUNT, INTERVAL, choice, choice_type, copies_defs, def, id, missing, number, pn, point,
};
use super::ops::{
    check_inside, check_pieces, extent_along, objects_bounds, replica_offsets, resolve_points,
    target_piece, transform_points,
};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError, Selection};

#[cfg(test)]
mod tests;

/// The id of the command that copies the selected pieces or internal contours.
pub const CMD_COPY: &str = "pattern.copy";
/// The id of the command that pastes the clipboard.
pub const CMD_PASTE: &str = "pattern.paste";
/// The id of the command that pastes the clipboard with each copy reflected in place.
pub const CMD_MIRROR_PASTE: &str = "pattern.mirror_paste";

/// The name of the parameter that says where the first copy goes.
const PLACEMENT: &str = "placement";
/// The name of the parameter that gives the target of the `at_point` placement, in millimetres.
const AT: &str = "at";
/// The name of the mirror line parameter.
const AXIS: &str = "axis";
/// The placement choice that offsets the first copy from the original.
const OFFSET: &str = "offset";
/// The placement choice that centres the first copy on the `at` point.
const AT_POINT: &str = "at_point";
/// The axis choice that reflects y across a horizontal line through the centre of the bounds.
const VERTICAL: &str = "vertical";
/// The axis choice that reflects x across a vertical line through the centre of the bounds.
const HORIZONTAL: &str = "horizontal";
/// The offset in millimetres of the first copy of the `offset` placement: right and down.
const PASTE_OFFSET: DVec2 = DVec2::new(10.0, -10.0);

/// Whether a paste reflects its copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reflect {
    /// The copies keep their orientation.
    No,
    /// Each copy is reflected across a line through the centre of its own bounds.
    Yes,
}

/// The internal contours a copy takes when no piece is selected: each selected contour that is not
/// an outline, and the non-outline contour that owns each other selected object, in ascending id
/// order.
fn selected_internals(geometry: &PatternGeometry, selected: &[ObjectId]) -> Vec<ObjectId> {
    let mut found = BTreeSet::new();
    for &object in selected {
        let contour = geometry
            .contour(object)
            .map(|_| object)
            .or_else(|| geometry.owner(object).and_then(|owner| owner.contour));
        let internal = contour
            .and_then(|contour| geometry.contour(contour))
            .is_some_and(|contour| contour.role != ContourRole::Outline);
        if let (true, Some(contour)) = (internal, contour) {
            found.insert(contour);
        }
    }
    found.into_iter().collect()
}

/// Sets the clipboard to the fragment of the selected pieces and primitives, or of the selected
/// internal contours when neither is selected. A seam between two copied pieces comes with them.
fn run_copy(cx: &mut CommandContext<'_>, _params: &ParamValues) -> Result<(), CommandError> {
    let open = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let document = open.editor().document();
    let geometry = PatternGeometry::build(document);
    let scene = SceneKinds::new();
    let selected = open.selection().ids().to_vec();
    let mut roots: Vec<ObjectId> = selected
        .iter()
        .copied()
        .filter(|&object| {
            geometry.piece(object).is_some()
                || document
                    .object(object)
                    .is_some_and(|object| scene.contains(object.kind()))
        })
        .collect();
    if roots.is_empty() {
        roots = selected_internals(&geometry, &selected);
    }
    if roots.is_empty() {
        return Err(PatternError::NothingSelected.into());
    }
    let seams: Vec<ObjectId> = document
        .objects_of_kind(&SewingKinds::new().seam)
        .filter(|object| {
            SeamView::read(object).is_ok_and(|seam| {
                seam.sides.iter().all(|side| {
                    geometry
                        .owner(side.contour)
                        .is_some_and(|owner| roots.contains(&owner.piece))
                })
            })
        })
        .map(|object| object.id())
        .collect();
    roots.extend(seams);
    let fragment = Fragment::extract(document, &roots)?;
    cx.set_clipboard(fragment);
    Ok(())
}

/// The exact extent in millimetres along the direction `angle` radians of the outlines and
/// internal contours of `roots` together.
fn extent_of(geometry: &PatternGeometry, roots: &[ObjectId], angle: f64) -> f64 {
    let turn = rotation_about(DVec2::ZERO, -angle);
    let mut paths = Vec::new();
    for &root in roots {
        if let Some(piece) = geometry.piece(root) {
            paths.push(&piece.outline.path);
            paths.extend(piece.internals.iter().map(|contour| &contour.path));
        } else if let Some(contour) = geometry.contour(root) {
            paths.push(&contour.path);
        }
    }
    match paths.as_slice() {
        [only] => extent_along(only, angle),
        _ => paths
            .iter()
            .map(|path| path.transformed(&turn).bounds())
            .reduce(Aabb::union)
            .map_or(0.0, |bounds| bounds.size().x),
    }
}

/// The base translation in millimetres of the first copy.
fn base_offset(params: &ParamValues, bounds: &Aabb) -> Result<DVec2, CommandError> {
    match choice(params, PLACEMENT)? {
        AT_POINT => Ok(point(params, AT)? - bounds.centre()),
        _ => Ok(PASTE_OFFSET),
    }
}

/// Whether the root `root` of `fragment` is a primitive.
fn is_primitive_root(fragment: &Fragment, root: ObjectId) -> bool {
    let scene = SceneKinds::new();
    fragment
        .objects()
        .iter()
        .find(|object| object.id == root)
        .is_some_and(|object| scene.contains(&object.kind))
}

/// Whether `fragment` has at least one root and every root is a primitive. A pasted primitive
/// keeps the values it was copied with, so such a paste needs no click to place it.
pub(super) fn holds_only_primitives(fragment: &Fragment) -> bool {
    !fragment.roots().is_empty()
        && fragment
            .roots()
            .iter()
            .all(|&root| is_primitive_root(fragment, root))
}

/// Inserts the clipboard `count` times, moves each insertion, and selects what was inserted.
fn run_paste(
    cx: &mut CommandContext<'_>,
    params: &ParamValues,
    reflect: Reflect,
) -> Result<(), CommandError> {
    let fragment = cx
        .session()
        .clipboard()
        .cloned()
        .ok_or(PatternError::ClipboardEmpty)?;
    let kinds = PatternKinds::new();
    let seam_kind = SewingKinds::new().seam;
    let kind_of = |root: ObjectId| {
        fragment
            .objects()
            .iter()
            .find(|object| object.id == root)
            .map(|object| object.kind.clone())
    };
    let contours = fragment
        .roots()
        .iter()
        .all(|&root| kind_of(root).as_ref() == Some(&kinds.contour));
    if fragment.roots().is_empty() {
        return Err(PatternError::ClipboardEmpty.into());
    }
    if !contours {
        let wrong = fragment.roots().iter().find(|&&root| {
            kind_of(root).as_ref() != Some(&kinds.piece)
                && kind_of(root).as_ref() != Some(&seam_kind)
                && !is_primitive_root(&fragment, root)
        });
        if let Some(&object) = wrong {
            return Err(PatternError::WrongKind {
                object,
                expected: "piece",
            }
            .into());
        }
    }
    if reflect == Reflect::Yes {
        let primitive = fragment
            .roots()
            .iter()
            .find(|&&root| is_primitive_root(&fragment, root));
        if let Some(&object) = primitive {
            return Err(PatternError::WrongKind {
                object,
                expected: "piece",
            }
            .into());
        }
    }
    let count = match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => usize::try_from(*count).map_err(|_| missing(COUNT))?,
        _ => return Err(missing(COUNT)),
    };
    let interval = number(params, INTERVAL)?;
    let angle = number(params, ANGLE)?;
    let axis = match reflect {
        Reflect::No => None,
        Reflect::Yes => Some(choice(params, AXIS)?.to_owned()),
    };
    let target = if contours {
        Some(target_piece(cx, params)?)
    } else {
        None
    };
    let created = cx.edit_active(|tx| {
        let mut copies: Vec<Vec<ObjectId>> = Vec::with_capacity(count);
        for _ in 0..count {
            let map = tx.insert_fragment(&fragment)?;
            copies.push(fragment.roots().iter().map(|root| map[root]).collect());
        }
        let mut all: Vec<ObjectId> = copies.iter().flatten().copied().collect();
        let seams: BTreeSet<ObjectId> = all
            .iter()
            .copied()
            .filter(|&id| {
                tx.document()
                    .object(id)
                    .is_some_and(|object| *object.kind() == seam_kind)
            })
            .collect();
        for &seam in &seams {
            tx.set(seam, &pn("sewn"), Value::Bool(false))?;
            tx.set(seam, &pn("pulls"), Value::List(Vec::new()))?;
        }
        all.retain(|id| !seams.contains(id));
        let piece_roots: Vec<usize> = fragment
            .roots()
            .iter()
            .enumerate()
            .filter(|&(_, &root)| contours || kind_of(root).as_ref() == Some(&kinds.piece))
            .map(|(index, _)| index)
            .collect();
        let moved: Vec<Vec<ObjectId>> = copies
            .iter()
            .map(|roots| piece_roots.iter().map(|&index| roots[index]).collect())
            .collect();
        let touched: BTreeSet<ObjectId> = match target {
            Some(piece) => {
                let object = tx
                    .document()
                    .object(piece)
                    .ok_or(PatternError::MissingObject(piece))?;
                let mut internals = PieceView::read(object)?.internals;
                internals.extend(all.iter().copied());
                tx.set(piece, &pn("internals"), Value::RefList(internals))?;
                BTreeSet::from([piece])
            }
            None => moved.iter().flatten().copied().collect(),
        };
        if piece_roots.is_empty() {
            return Ok(all);
        }
        let geometry = check_pieces(tx.document(), &touched)?;
        let first = &moved[0];
        let bounds = objects_bounds(&geometry, first).ok_or(PatternError::NothingSelected)?;
        let base = base_offset(params, &bounds)?;
        let extent = extent_of(&geometry, first, angle);
        let offsets = replica_offsets(extent, count, interval, angle);
        for (roots, offset) in moved.iter().zip(offsets) {
            let mut affine = DAffine2::from_translation(base + offset);
            if let Some(axis) = &axis {
                let direction = if axis == HORIZONTAL {
                    DVec2::Y
                } else {
                    DVec2::X
                };
                let mirror = reflection_across(bounds.centre(), direction)
                    .map_err(|_| PatternError::OutOfRange { what: "axis" })?;
                affine *= mirror;
            }
            let points = resolve_points(&geometry, roots);
            transform_points(tx, &geometry, &points, &affine)?;
        }
        let geometry = check_pieces(tx.document(), &touched)?;
        if let Some(piece) = target {
            for &contour in &all {
                check_inside(&geometry, piece, contour)?;
            }
        }
        Ok(all)
    })?;
    cx.set_selection(Selection::from_ids(created));
    Ok(())
}

/// The parameters every paste command has: the placement, its point, and the copy parameters.
fn paste_defs() -> Vec<ParamDef> {
    let mut defs = vec![
        def(
            PLACEMENT,
            "Placement",
            choice_type(&[OFFSET, AT_POINT]),
            Some(Value::Choice(OFFSET.to_owned())),
        ),
        def(AT, "At", ParamType::Point, Some(Value::Point(DVec2::ZERO))),
    ];
    defs.extend(copies_defs());
    defs
}

/// Registers the copy and paste commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar
        .command(CommandDef::new(id(CMD_COPY), "Copy", run_copy).with_shortcut(chord("Mod+C")))?;
    let paste = ParamSchema::new(paste_defs())
        .expect("the paste parameter names are distinct")
        .grouped_as_options();
    registrar.command(
        CommandDef::new(id(CMD_PASTE), "Paste in Place", |cx, params| {
            run_paste(cx, params, Reflect::No)
        })
        .with_params(paste)
        .with_system_clipboard_read(),
    )?;
    let mut defs = paste_defs();
    defs.push(def(
        AXIS,
        "Axis",
        choice_type(&[HORIZONTAL, VERTICAL]),
        Some(Value::Choice(HORIZONTAL.to_owned())),
    ));
    let mirrored = ParamSchema::new(defs)
        .expect("the mirror paste parameter names are distinct")
        .grouped_as_options();
    registrar.command(
        CommandDef::new(id(CMD_MIRROR_PASTE), "Mirror Paste", |cx, params| {
            run_paste(cx, params, Reflect::Yes)
        })
        .with_params(mirrored)
        .with_system_clipboard_read()
        .with_shortcut(chord("Mod+Shift+V")),
    )
}
