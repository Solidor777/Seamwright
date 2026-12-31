// SPDX-License-Identifier: GPL-3.0-only
//! The command that clears the locked flag of pattern objects and primitives.

use seamwright_doc::pattern::PatternKinds;
use seamwright_doc::scene::SceneKinds;
use seamwright_doc::{
    ParamDef, ParamName, ParamSchema, ParamType, ParamValues, SchemaError, Value,
};

use crate::{CommandContext, CommandDef, CommandError, CommandId, Registrar, RegistryError};

#[cfg(test)]
mod tests;

/// The id of the command that clears the locked flag of objects.
pub const CMD_UNLOCK: &str = "pattern.unlock";

/// The name of the parameter that lists the objects to unlock.
const OBJECTS: &str = "objects";

/// The name of the locked flag every pattern kind and primitive kind carries.
const LOCKED: &str = "locked";

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// Clears `locked` on every listed object as one recorded edit. A list with no object records
/// nothing; an object that is neither a pattern object nor a primitive refuses the whole run.
fn unlock(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::RefList(objects)) = params.get(&pn(OBJECTS)) else {
        return Err(CommandError::Params(SchemaError::MissingParam {
            name: pn(OBJECTS),
        }));
    };
    if objects.is_empty() {
        return Ok(());
    }
    let locked = pn(LOCKED);
    context.edit_active(|tx| {
        for &object in objects {
            tx.set(object, &locked, Value::Bool(false))?;
        }
        Ok(())
    })
}

/// Registers the unlock command. It takes a list of objects, which only interface code and
/// scripts can supply, so it is internal.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let kinds = PatternKinds::new();
    let ty = ParamType::RefList {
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
    };
    let schema = ParamSchema::new(vec![ParamDef {
        name: pn(OBJECTS),
        label: "Objects".to_owned(),
        tip: String::new(),
        ty,
        default: None,
    }])
    .expect("one parameter cannot repeat a name")
    .grouped_as_options();
    let id = CommandId::parse(CMD_UNLOCK).expect("the id constant is a qualified name");
    registrar.command(
        CommandDef::new(id, "Unlock", unlock)
            .with_params(schema)
            .internal(),
    )
}
