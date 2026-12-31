// SPDX-License-Identifier: GPL-3.0-only
//! The commands that sew two sides, reverse a seam and move an end of a side, and the delete rule
//! of the seam kind.
//!
//! Sewing, reversing and moving an end change no pattern object, so a locked piece does not stop
//! them. A locked seam refuses all three edits and the delete.

use seamwright_doc::pattern::{ContourPlace, KIND_SEGMENT, PatternGeometry, SideGeom};
use seamwright_doc::sewing::{KIND_SEAM, SeamView, SewingKinds, kind_schemas};
use seamwright_doc::{
    ChoiceOption, Document, KindId, ObjectId, ParamDef, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, SchemaError, Transaction, Unit, Value,
};

use super::{MSG_LOCKED, MSG_NO_LENGTH, MSG_OVERLAP, key, refusal, store};
use crate::{
    CommandContext, CommandDef, CommandError, CommandId, DeleteRule, Registrar, RegistryError,
    Selection, Session,
};

/// The id of the command that sews two sides. Its parameters are the twelve side parameters of the
/// seam kind.
pub const CMD_SEW: &str = "sewing.sew";
/// The id of the command that reverses the selected seams.
pub const CMD_REVERSE_SEAM: &str = "sewing.reverse";
/// The id of the command that moves one end of a side of a seam.
pub const CMD_MOVE_SEAM_END: &str = "sewing.move_end";

/// The name of the parameter that names the seam.
const SEAM: &str = "seam";
/// The name of the parameter that gives the side, 0 or 1.
const SIDE: &str = "side";
/// The name of the parameter that says which end of the side moves.
const END: &str = "end";
/// The end choice for the place the walk starts at.
const FROM: &str = "from";
/// The end choice for the place the walk ends at.
const TO: &str = "to";
/// The name of the parameter that gives the segment the end goes to.
const SEGMENT: &str = "segment";
/// The name of the parameter that gives the share of the segment's length, 0 to 1.
const AT: &str = "at";

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The command id `text`, one of the constants of this module.
fn id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the command id constants are qualified names")
}

/// The value of the parameter `param`.
fn given<'a>(params: &'a ParamValues, param: &str) -> Result<&'a Value, CommandError> {
    params
        .get(&pn(param))
        .ok_or(CommandError::Params(SchemaError::MissingParam {
            name: pn(param),
        }))
}

/// Refuses a seam of which a side reads as none, or whose sides overlap.
fn check_sides(document: &Document, seam: &SeamView) -> Result<(), CommandError> {
    let geometry = PatternGeometry::build(document);
    let [a, b] = &seam.sides;
    let (Some(a), Some(b)) = (SideGeom::read(&geometry, a), SideGeom::read(&geometry, b)) else {
        return Err(refusal(MSG_NO_LENGTH));
    };
    if a.overlaps(&b) {
        return Err(refusal(MSG_OVERLAP));
    }
    Ok(())
}

/// The seam stored in the object `id`; an object that reads as no seam has no usable side.
fn seam_of(document: &Document, id: ObjectId) -> Result<SeamView, CommandError> {
    document
        .object(id)
        .and_then(|object| SeamView::read(object).ok())
        .ok_or_else(|| refusal(MSG_NO_LENGTH))
}

/// Inserts a seam with the given sides and selects it.
fn sew(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let kind = SewingKinds::new().seam;
    let seam = cx.edit_active(|tx| {
        let seam = tx.insert(&kind, params.clone())?;
        let view = seam_of(tx.document(), seam)?;
        check_sides(tx.document(), &view)?;
        Ok(seam)
    })?;
    cx.set_selection(Selection::from_ids(vec![seam]));
    Ok(())
}

/// The seams of the active selection, with their ids.
fn selected_seams(session: &Session) -> Vec<(ObjectId, SeamView)> {
    let Some(open) = session.active_document() else {
        return Vec::new();
    };
    let document = open.editor().document();
    open.selection()
        .ids()
        .iter()
        .filter_map(|&id| Some((id, SeamView::read(document.object(id)?).ok()?)))
        .collect()
}

/// Makes the walk of side 1 of every selected seam run the other way over the same stretch, and
/// clears the record of each. A locked seam among them refuses the whole run.
fn reverse(cx: &mut CommandContext<'_>, _params: &ParamValues) -> Result<(), CommandError> {
    let mut seams = selected_seams(cx.session());
    if seams.iter().any(|(_, seam)| seam.locked) {
        return Err(refusal(MSG_LOCKED));
    }
    for (_, seam) in &mut seams {
        let side = &mut seam.sides[1];
        std::mem::swap(&mut side.from, &mut side.to);
        side.forward = !side.forward;
        clear_record(seam);
    }
    cx.edit_active(|tx| {
        for (id, seam) in &seams {
            store(tx, *id, seam)?;
        }
        Ok(())
    })
}

/// Forgets what a run stored of the seam.
fn clear_record(seam: &mut SeamView) {
    seam.sewn = false;
    seam.pulls_n.clear();
}

/// Sets one end of a side on a place of a segment and clears the seam's record.
fn move_end(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let &Value::Ref(Some(id)) = given(params, SEAM)? else {
        return Err(refusal(MSG_NO_LENGTH));
    };
    let &Value::Ref(Some(segment)) = given(params, SEGMENT)? else {
        return Err(refusal(MSG_NO_LENGTH));
    };
    let &Value::Number {
        value: fraction, ..
    } = given(params, AT)?
    else {
        return Err(refusal(MSG_NO_LENGTH));
    };
    let index = usize::from(*given(params, SIDE)? == Value::Int(1));
    let from = *given(params, END)? == Value::Choice(FROM.to_owned());
    let document = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?
        .editor()
        .document();
    let mut seam = seam_of(document, id)?;
    if seam.locked {
        return Err(refusal(MSG_LOCKED));
    }
    let side = &mut seam.sides[index];
    let place = ContourPlace { segment, fraction };
    if from {
        side.from = place;
    } else {
        side.to = place;
    }
    clear_record(&mut seam);
    cx.edit_active(|tx| {
        store(tx, id, &seam)?;
        check_sides(tx.document(), &seam)
    })
}

/// Removes the listed seams; a locked one refuses the delete.
fn delete_seams(
    tx: &mut Transaction<'_>,
    objects: &[ObjectId],
    _params: &ParamValues,
) -> Result<(), CommandError> {
    for &id in objects {
        if seam_of(tx.document(), id).is_ok_and(|seam| seam.locked) {
            return Err(refusal(MSG_LOCKED));
        }
        tx.remove(id)?;
    }
    Ok(())
}

/// The parameters of the sew command: those of the seam kind that describe its two sides.
fn sew_params() -> ParamSchema {
    let stored = ["locked", "sewn", "pulls"].map(pn);
    let sides = kind_schemas()
        .iter()
        .flat_map(|kind| kind.params.defs())
        .filter(|def| !stored.contains(&def.name))
        .cloned()
        .collect();
    ParamSchema::new(sides)
        .expect("the side parameters are those of a valid schema")
        .grouped_as_options()
}

/// The parameters of the command that moves an end.
fn move_end_params() -> ParamSchema {
    let def = |name: &str, label: &str, ty: ParamType| ParamDef {
        name: pn(name),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default: None,
    };
    let reference = |kind: &str| ParamType::Ref {
        kinds: vec![KindId::parse(kind).expect("the kind id constants are qualified names")],
        optional: false,
    };
    let option = |id: &str, label: &str| ChoiceOption {
        id: id.to_owned(),
        label: label.to_owned(),
        tip: String::new(),
    };
    let ends = ParamType::Choice {
        options: vec![option(FROM, "From"), option(TO, "To")],
    };
    let share = ParamType::Number {
        unit: Unit::Dimensionless,
        min: 0.0,
        max: 1.0,
    };
    ParamSchema::new(vec![
        def(SEAM, "Seam", reference(KIND_SEAM)),
        def(SIDE, "Side", ParamType::Int { min: 0, max: 1 }),
        def(END, "End", ends),
        def(SEGMENT, "Segment", reference(KIND_SEGMENT)),
        def(AT, "At", share),
    ])
    .expect("the move parameter names are distinct")
    .grouped_as_options()
}

/// Registers the three commands and the delete rule.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar.command(
        CommandDef::new(id(CMD_SEW), "Sew", sew)
            .with_params(sew_params())
            .internal(),
    )?;
    let locked: QualifiedName = key(MSG_LOCKED);
    registrar.command(
        CommandDef::new(id(CMD_REVERSE_SEAM), "Reverse Seam", reverse)
            .with_enabled(|session| selected_seams(session).iter().any(|(_, s)| !s.locked))
            .with_reason_when(
                |session| selected_seams(session).iter().any(|(_, s)| s.locked),
                locked,
            ),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_MOVE_SEAM_END), "Move Seam End", move_end)
            .with_params(move_end_params())
            .internal(),
    )?;
    registrar.delete_rule(DeleteRule::new(vec![SewingKinds::new().seam], delete_seams))
}
