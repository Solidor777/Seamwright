// SPDX-License-Identifier: GPL-3.0-only
//! The shared delete command: it removes the selected objects of every kind together.
//!
//! Each kind registers a [`DeleteRule`] that says how its objects are removed. The command
//! assigns each target to the rule of its kind and runs every rule that has targets inside one
//! edit, in the order the rules were registered, so a selection of several kinds is one undo
//! step and a failing rule leaves the document unchanged. The run ends with an empty selection.

use seamwright_doc::{
    ChoiceOption, Document, KindId, ObjectId, ParamDef, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, Value,
};

use super::pattern::ops::targets;
use crate::{
    CommandContext, CommandDef, CommandError, CommandId, DeleteRule, KeyChord, MessageDef,
    PromptField, PromptLayout, Registrar, RegistryError, Selection, Session,
};

/// The id of the command that deletes objects with their dependents.
pub const CMD_DELETE: &str = "seamwright.delete";

/// The name of the parameter that lists the objects to delete.
const OBJECTS: &str = "objects";
/// The name of the parameter that says how a changed curve is treated.
pub(super) const CURVES: &str = "curves";
/// The curves choice that merges segments by fixed rules.
pub(super) const CHANGE: &str = "change";
/// The curves choice that keeps the shape of a changed curve.
pub(super) const KEEP_SHAPE: &str = "keep_shape";
/// The key of the message for an object whose kind has no delete rule.
const MSG_NO_RULE: &str = "seamwright.delete_no_rule";

/// The parameter name `text`, one of the constants of this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The parameter schema of the delete command.
fn delete_params() -> ParamSchema {
    let option = |id: &str, label: &str, tip: &str| ChoiceOption {
        id: id.to_owned(),
        label: label.to_owned(),
        tip: tip.to_owned(),
    };
    let objects = ParamDef {
        name: name(OBJECTS),
        label: "Objects".to_owned(),
        tip: String::new(),
        ty: ParamType::RefList { kinds: Vec::new() },
        default: Some(Value::RefList(Vec::new())),
    };
    let curves = ParamDef {
        name: name(CURVES),
        label: "Curves".to_owned(),
        tip: String::new(),
        ty: ParamType::Choice {
            options: vec![
                option(CHANGE, "Change", "Change the neighbouring curve."),
                option(KEEP_SHAPE, "Keep shape", "Keep its shape."),
            ],
        },
        default: Some(Value::Choice(CHANGE.to_owned())),
    };
    ParamSchema::new(vec![objects, curves])
        .expect("the delete parameter names are distinct")
        .grouped_as_options()
}

/// The objects of `ids` that exist in `document` and have a kind of `rule`, in the order given.
fn rule_targets(rule: &DeleteRule, document: &Document, ids: &[ObjectId]) -> Vec<ObjectId> {
    ids.iter()
        .copied()
        .filter(|id| {
            document
                .object(*id)
                .is_some_and(|object| rule.kinds.contains(object.kind()))
        })
        .collect()
}

/// The parameter prompt of a delete of the active selection: the fields of the prompt of each rule
/// that has targets in it, in registration order. No fields give no prompt.
fn delete_prompt(session: &Session) -> Option<PromptLayout> {
    let open = session.active_document()?;
    let document = open.editor().document();
    let selected = open.selection().ids();
    let fields: Vec<PromptField> = session
        .registry()
        .delete_rules()
        .filter_map(|rule| {
            let prompt = rule.prompt?;
            let ids = rule_targets(rule, document, selected);
            if ids.is_empty() {
                return None;
            }
            Some(prompt(session, &ids)?.fields)
        })
        .flatten()
        .collect();
    (!fields.is_empty()).then(|| PromptLayout::new(fields))
}

/// Deletes the listed objects, or the selection, with their dependents.
fn run_delete(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let objects = targets(cx, params, OBJECTS)?;
    let registry = cx.session().registry().clone();
    let open = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let document = open.editor().document();
    let kinds: Vec<&KindId> = objects
        .iter()
        .filter_map(|id| document.object(*id))
        .map(|object| object.kind())
        .collect();
    if let Some(kind) = kinds
        .iter()
        .find(|kind| registry.delete_rule(kind).is_none())
    {
        let key = QualifiedName::parse(MSG_NO_RULE).expect("the message key is a qualified name");
        let message =
            seamwright_doc::Message::new(key).with_arg(name("kind"), Value::Text(kind.to_string()));
        return Err(CommandError::Failed(message));
    }
    let groups: Vec<(&DeleteRule, Vec<ObjectId>)> = registry
        .delete_rules()
        .map(|rule| (rule, rule_targets(rule, document, &objects)))
        .filter(|(_, ids)| !ids.is_empty())
        .collect();
    cx.edit_active(|tx| {
        for (rule, ids) in &groups {
            (rule.delete)(tx, ids, params)?;
        }
        Ok(())
    })?;
    cx.set_selection(Selection::new());
    Ok(())
}

/// Registers the delete command and its message.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let shortcut = KeyChord::parse("Delete").expect("the delete shortcut is chord text");
    registrar.command(
        CommandDef::new(
            CommandId::parse(CMD_DELETE).expect("the delete id is a qualified name"),
            "Delete",
            run_delete,
        )
        .with_params(delete_params())
        .with_shortcut(shortcut)
        .with_prompt(delete_prompt),
    )?;
    let key = QualifiedName::parse(MSG_NO_RULE).expect("the message key is a qualified name");
    registrar.message(MessageDef::new(
        key,
        "Objects of the kind {kind} cannot be deleted",
    ))
}

#[cfg(test)]
mod tests;
