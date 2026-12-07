// SPDX-License-Identifier: GPL-3.0-only
//! The selection commands and the lock commands of the pattern mod. The lock commands cover the
//! four primitive kinds as well as the pattern kinds.
//!
//! Selection commands change only the session's selection and record no undo step. Lock commands
//! set or clear the `locked` flag of pattern objects and primitives as one recorded edit; a lock command whose targets
//! hold a locked object is refused whole.

use std::collections::BTreeSet;

use seamwright_doc::pattern::{
    ContourRole, ContourView, PatternError, PatternGeometry, PatternKinds,
};
use seamwright_doc::scene::SceneKinds;
use seamwright_doc::{Document, ObjectId, ParamName, ParamSchema, ParamType, ParamValues, Value};

use super::chord;
use super::create::{choice, choice_type, def, id, missing, pn};
use super::ops::{ensure_unlocked, targets};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError, Selection};

#[cfg(test)]
mod tests;

/// The id of the command that selects every unlocked piece.
pub const CMD_SELECT_ALL_PIECES: &str = "pattern.select_all_pieces";
/// The id of the command that selects the unlocked pieces the selection does not touch.
pub const CMD_INVERT_SELECTION: &str = "pattern.invert_selection";
/// The id of the command that selects the objects sharing the primary's value of a parameter.
pub const CMD_SELECT_SAME: &str = "pattern.select_same";
/// The id of the command that locks the selection and clears it.
pub const CMD_LOCK_SELECTION: &str = "pattern.lock_selection";
/// The id of the command that locks the listed objects.
pub const CMD_LOCK: &str = "pattern.lock";
/// The id of the command that locks every object of a category.
pub const CMD_LOCK_ALL: &str = "pattern.lock_all";
/// The id of the command that unlocks every object of a category.
pub const CMD_UNLOCK_ALL: &str = "pattern.unlock_all";

/// The name of the parameter that names the parameter to compare.
const PARAM: &str = "param";
/// The name of the parameter that lists the objects to lock.
const OBJECTS: &str = "objects";
/// The name of the parameter that picks a category of objects.
const CATEGORY: &str = "category";
/// The name of the locked flag every pattern kind carries.
const LOCKED: &str = "locked";
/// The longest parameter name `select_same` accepts, in characters.
const PARAM_MAX_CHARS: usize = 64;

/// The category of every piece.
const PIECES: &str = "pieces";
/// The category of every internal contour and hole.
const INTERNALS: &str = "internals";
/// The category of every guide.
const GUIDES: &str = "guides";
/// The category of every primitive.
const PRIMITIVES: &str = "primitives";
/// The unlock category of every object.
const ALL: &str = "all";
/// The unlock category of every point and segment.
const POINTS: &str = "points";

/// The geometry and document of the active document.
fn active(context: &CommandContext<'_>) -> Result<(PatternGeometry, Document), CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let document = open.editor().document().clone();
    Ok((PatternGeometry::build(&document), document))
}

/// The active selection's ids and primary.
fn current_selection(
    context: &CommandContext<'_>,
) -> Result<(Vec<ObjectId>, Option<ObjectId>), CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    Ok((open.selection().ids().to_vec(), open.selection().primary()))
}

/// Whether `object` is locked itself or owned by a locked piece or contour.
fn is_locked(geometry: &PatternGeometry, document: &Document, object: ObjectId) -> bool {
    ensure_unlocked(geometry, document, &[object]).is_err()
}

/// Selects every unlocked piece in ascending id order.
fn select_all_pieces(
    context: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let (geometry, document) = active(context)?;
    let pieces = geometry
        .pieces()
        .iter()
        .map(|piece| piece.id)
        .filter(|&piece| !is_locked(&geometry, &document, piece));
    context.set_selection(Selection::from_ids(pieces));
    Ok(())
}

/// Selects every unlocked piece that is not selected and owns no selected object.
fn invert_selection(
    context: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let (geometry, document) = active(context)?;
    let (selected, _) = current_selection(context)?;
    let touched: BTreeSet<ObjectId> = selected
        .iter()
        .map(|&object| geometry.owner(object).map_or(object, |owner| owner.piece))
        .collect();
    let pieces = geometry
        .pieces()
        .iter()
        .map(|piece| piece.id)
        .filter(|piece| !touched.contains(piece) && !is_locked(&geometry, &document, *piece));
    context.set_selection(Selection::from_ids(pieces));
    Ok(())
}

/// Selects every unlocked object of the primary's kind whose value of `param` equals the
/// primary's.
fn select_same(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::Text(name)) = params.get(&pn(PARAM)) else {
        return Err(missing(PARAM));
    };
    let (geometry, document) = active(context)?;
    let (_, primary) = current_selection(context)?;
    let primary = primary.ok_or(PatternError::NothingSelected)?;
    let object = document
        .object(primary)
        .ok_or(PatternError::MissingObject(primary))?;
    let bad = PatternError::BadValue {
        object: primary,
        param: PARAM,
    };
    let name = ParamName::new(name).map_err(|_| bad.clone())?;
    let wanted = object.value(&name).ok_or(bad)?;
    let same = document
        .objects_of_kind(object.kind())
        .filter(|other| other.value(&name) == Some(wanted))
        .map(|other| other.id())
        .filter(|&other| !is_locked(&geometry, &document, other));
    context.set_selection(Selection::from_ids(same));
    Ok(())
}

/// Sets `locked` to `value` on every object of `objects` that does not hold it yet, as one edit.
/// Nothing to change records nothing.
fn set_locked(
    context: &mut CommandContext<'_>,
    objects: &[ObjectId],
    value: bool,
) -> Result<(), CommandError> {
    let (_, document) = active(context)?;
    let flag = pn(LOCKED);
    let changing: Vec<ObjectId> = objects
        .iter()
        .copied()
        .filter(|&object| {
            let held = document
                .object(object)
                .and_then(|o| o.value(&flag))
                .is_some_and(|v| *v == Value::Bool(true));
            held != value
        })
        .collect();
    if changing.is_empty() {
        return Ok(());
    }
    context.edit_active(|tx| {
        for &object in &changing {
            tx.set(object, &flag, Value::Bool(value))?;
        }
        Ok(())
    })
}

/// Refuses with `Locked` for the lowest-id object of `objects` that is locked, and returns the
/// objects in ascending id order otherwise.
fn sorted_unlocked(
    context: &CommandContext<'_>,
    objects: Vec<ObjectId>,
) -> Result<Vec<ObjectId>, CommandError> {
    let (geometry, document) = active(context)?;
    let sorted: BTreeSet<ObjectId> = objects.into_iter().collect();
    let sorted: Vec<ObjectId> = sorted.into_iter().collect();
    ensure_unlocked(&geometry, &document, &sorted)?;
    Ok(sorted)
}

/// Locks every selected object, then clears the selection.
fn lock_selection(
    context: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let (selected, _) = current_selection(context)?;
    if selected.is_empty() {
        return Err(PatternError::NothingSelected.into());
    }
    let objects = sorted_unlocked(context, selected)?;
    set_locked(context, &objects, true)?;
    context.set_selection(Selection::new());
    Ok(())
}

/// Locks every listed object.
fn lock(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let listed = targets(context, params, OBJECTS)?;
    let objects = sorted_unlocked(context, listed)?;
    set_locked(context, &objects, true)
}

/// The ids of the objects of `document` in the lock category `category`. The category
/// `primitives` holds every cone, cube, capsule and sphere.
fn category_objects(document: &Document, category: &str) -> Result<Vec<ObjectId>, CommandError> {
    let kinds = PatternKinds::new();
    let of = |kind: &seamwright_doc::KindId| -> Vec<ObjectId> {
        document.objects_of_kind(kind).map(|o| o.id()).collect()
    };
    let internal = || -> Vec<ObjectId> {
        document
            .objects_of_kind(&kinds.contour)
            .filter(|o| ContourView::read(o).is_ok_and(|view| view.role != ContourRole::Outline))
            .map(|o| o.id())
            .collect()
    };
    let mut objects = match category {
        PIECES => of(&kinds.piece),
        INTERNALS => internal(),
        GUIDES => of(&kinds.guide),
        PRIMITIVES => SceneKinds::new().all().into_iter().flat_map(of).collect(),
        POINTS => {
            let mut points = of(&kinds.point);
            points.extend(of(&kinds.segment));
            points
        }
        ALL => document.objects().map(|o| o.id()).collect(),
        _ => return Err(missing(CATEGORY)),
    };
    objects.sort();
    Ok(objects)
}

/// Locks every object of the category.
fn lock_all(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let (_, document) = active(context)?;
    let objects = category_objects(&document, choice(params, CATEGORY)?)?;
    set_locked(context, &objects, true)
}

/// Clears the locked flag of every object of the category.
fn unlock_all(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let (_, document) = active(context)?;
    let objects = category_objects(&document, choice(params, CATEGORY)?)?;
    set_locked(context, &objects, false)
}

/// A command with no parameters.
fn plain(
    command: &str,
    label: &str,
    shortcut: Option<&str>,
    run: fn(&mut CommandContext<'_>, &ParamValues) -> Result<(), CommandError>,
) -> CommandDef {
    let def = CommandDef::new(id(command), label, run);
    match shortcut {
        Some(text) => def.with_shortcut(chord(text)),
        None => def,
    }
}

/// Registers the selection and lock commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar.command(plain(
        CMD_SELECT_ALL_PIECES,
        "Select All Pieces",
        Some("Mod+A"),
        select_all_pieces,
    ))?;
    registrar.command(plain(
        CMD_INVERT_SELECTION,
        "Invert Selection",
        Some("Mod+I"),
        invert_selection,
    ))?;
    let param = def(
        PARAM,
        "Param",
        ParamType::Text {
            multiline: false,
            max_chars: PARAM_MAX_CHARS,
        },
        None,
    );
    registrar.command(
        CommandDef::new(id(CMD_SELECT_SAME), "Select Same…", select_same).with_params(
            ParamSchema::new(vec![param])
                .expect("one parameter cannot repeat a name")
                .grouped_as_options(),
        ),
    )?;
    registrar.command(plain(
        CMD_LOCK_SELECTION,
        "Lock Selected",
        Some("Mod+L"),
        lock_selection,
    ))?;
    let kinds = PatternKinds::new();
    let objects = def(
        OBJECTS,
        "Objects",
        ParamType::RefList {
            kinds: vec![
                kinds.point,
                kinds.segment,
                kinds.contour,
                kinds.piece,
                kinds.guide,
            ]
            .into_iter()
            .chain(SceneKinds::new().all().into_iter().cloned())
            .collect(),
        },
        None,
    );
    registrar.command(
        CommandDef::new(id(CMD_LOCK), "Lock", lock)
            .internal()
            .with_params(
                ParamSchema::new(vec![objects])
                    .expect("one parameter cannot repeat a name")
                    .grouped_as_options(),
            ),
    )?;
    let lock_category = def(
        CATEGORY,
        "Category",
        choice_type(&[PIECES, INTERNALS, GUIDES, PRIMITIVES]),
        None,
    );
    registrar.command(
        CommandDef::new(id(CMD_LOCK_ALL), "Lock All…", lock_all).with_params(
            ParamSchema::new(vec![lock_category])
                .expect("one parameter cannot repeat a name")
                .grouped_as_options(),
        ),
    )?;
    let unlock_category = def(
        CATEGORY,
        "Category",
        choice_type(&[ALL, PIECES, INTERNALS, GUIDES, POINTS, PRIMITIVES]),
        Some(Value::Choice(ALL.to_owned())),
    );
    registrar.command(
        CommandDef::new(id(CMD_UNLOCK_ALL), "Unlock All", unlock_all)
            .with_shortcut(chord("Mod+Shift+L"))
            .with_params(
                ParamSchema::new(vec![unlock_category])
                    .expect("one parameter cannot repeat a name")
                    .grouped_as_options(),
            ),
    )
}
