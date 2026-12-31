// SPDX-License-Identifier: GPL-3.0-only
//! The named-view commands: save the active camera as a view, write it into the applied view,
//! rename the applied view and delete it.
//!
//! The applied view is the one the session counts as applied last (`OpenDocument::applied_view`).
//! Each command is one undo step.

use std::collections::BTreeSet;

use seamwright_doc::scene::{KIND_VIEW, NamedView, kind_schemas, view_of, view_values};
use seamwright_doc::view::{CameraPose, ViewCamera};
use seamwright_doc::{
    Document, KindId, ObjectId, ParamDef, ParamSchema, ParamValues, SchemaError, Value,
};

use super::{message, pn, qn};
use crate::{
    CommandContext, CommandDef, CommandError, CommandId, InterfaceSettings, MessageDef, Registrar,
    RegistryError, Session,
};

/// The id of the command that saves the active camera as a named view.
pub const CMD_SAVE_VIEW: &str = "scene.save_view";

/// The id of the command that writes the active camera into the applied view.
pub const CMD_UPDATE_VIEW: &str = "scene.update_view";

/// The id of the command that renames the applied view.
pub const CMD_RENAME_VIEW: &str = "scene.rename_view";

/// The id of the command that deletes the applied view.
pub const CMD_DELETE_VIEW: &str = "scene.delete_view";

/// The key of the message that says why a command needs an applied view.
const MSG_NO_APPLIED_VIEW: &str = "scene.no_applied_view";

/// The name parameter of the named-view kind and of the rename command.
const NAME: &str = "name";

/// The active document's active camera and its pose.
fn active_camera(context: &CommandContext<'_>) -> Result<(ViewCamera, CameraPose), CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let state = open.view_state();
    Ok((state.active(), *state.active_pose()))
}

/// The view the active document counts as applied, or the refusal that says to apply one.
fn applied(context: &CommandContext<'_>) -> Result<ObjectId, CommandError> {
    context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?
        .applied_view()
        .ok_or_else(|| CommandError::Failed(message(MSG_NO_APPLIED_VIEW)))
}

/// Whether the active document has an applied view.
fn has_applied_view(session: &Session) -> bool {
    session
        .active_document()
        .is_some_and(|open| open.applied_view().is_some())
}

/// The name "View n" for the smallest whole number n from 1 that no named view's name uses.
fn free_name(document: &Document) -> String {
    let kind = KindId::parse(KIND_VIEW).expect("the view kind constant is a qualified name");
    let used: BTreeSet<&str> = document
        .objects_of_kind(&kind)
        .filter_map(|object| match object.value(&pn(NAME)) {
            Some(Value::Text(text)) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (1_u64..)
        .map(|n| format!("View {n}"))
        .find(|name| !used.contains(name.as_str()))
        .expect("an unbounded count has a free name")
}

/// Adds one named view of the active camera and its pose, named by [`free_name`].
fn save_view(context: &mut CommandContext<'_>, _params: &ParamValues) -> Result<(), CommandError> {
    let (camera, pose) = active_camera(context)?;
    let kind = KindId::parse(KIND_VIEW).expect("the view kind constant is a qualified name");
    context.edit_active(|tx| {
        let name = free_name(tx.document());
        let view = NamedView { name, camera, pose };
        tx.insert(&kind, view_values(&view).into_iter().collect())?;
        Ok(())
    })
}

/// Writes the active camera and its pose into the applied view and keeps its name.
fn update_view(
    context: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let id = applied(context)?;
    let (camera, pose) = active_camera(context)?;
    let view = NamedView {
        name: String::new(),
        camera,
        pose,
    };
    context.edit_active(|tx| {
        for (name, value) in view_values(&view) {
            if name != pn(NAME) {
                tx.set(id, &name, value)?;
            }
        }
        Ok(())
    })
}

/// Gives the applied view the name in the parameter `name`.
fn rename_view(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::Text(text)) = params.get(&pn(NAME)) else {
        return Err(CommandError::Params(SchemaError::MissingParam {
            name: pn(NAME),
        }));
    };
    let id = applied(context)?;
    context.edit_active(|tx| Ok(tx.set(id, &pn(NAME), Value::Text(text.clone()))?))
}

/// Removes the applied view and clears it.
fn delete_view(
    context: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let id = applied(context)?;
    context.edit_active(|tx| Ok(tx.remove(id)?))?;
    context.set_applied_view(None);
    Ok(())
}

/// The values the rename prompt opens with: the name of the applied view.
fn rename_start(session: &Session, _interface: &InterfaceSettings) -> ParamValues {
    let mut values = ParamValues::new();
    let name = session.active_document().and_then(|open| {
        let id = open.applied_view()?;
        view_of(open.editor().document().object(id)?).map(|view| view.name)
    });
    if let Some(name) = name {
        values.insert(pn(NAME), Value::Text(name));
    }
    values
}

/// The parameter table of the rename command: the name, typed as the named-view kind's name.
fn rename_params() -> ParamSchema {
    let view = KindId::parse(KIND_VIEW).expect("the view kind constant is a qualified name");
    let ty = kind_schemas()
        .into_iter()
        .find(|schema| schema.id == view)
        .and_then(|schema| schema.params.get(&pn(NAME)).map(|def| def.ty.clone()))
        .expect("the named-view kind has a name parameter");
    ParamSchema::new(vec![ParamDef {
        name: pn(NAME),
        label: "Name".to_owned(),
        tip: String::new(),
        ty,
        default: None,
    }])
    .expect("the rename parameters have distinct names")
    .grouped_as_options()
}

/// Registers the named-view commands and the message that says why three of them are off.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let id = |text: &str| CommandId::parse(text).expect("the command ids are qualified names");
    let reason = || qn(MSG_NO_APPLIED_VIEW);
    registrar.command(
        CommandDef::new(id(CMD_SAVE_VIEW), "Save View", save_view)
            .with_tip("Save the current camera as a named view."),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_UPDATE_VIEW), "Update View", update_view)
            .with_tip("Replace the applied named view with the current camera.")
            .with_enabled_because(has_applied_view, reason()),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_RENAME_VIEW), "Rename View\u{2026}", rename_view)
            .with_params(rename_params())
            .with_start(rename_start)
            .with_enabled_because(has_applied_view, reason()),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_DELETE_VIEW), "Delete View", delete_view)
            .with_enabled_because(has_applied_view, reason()),
    )?;
    registrar.message(MessageDef::new(reason(), "Apply a named view first."))
}
