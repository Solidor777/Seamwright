// SPDX-License-Identifier: GPL-3.0-only
//! The scene mod: the cone, cube, capsule and sphere kinds, the commands that add them and set
//! their placement and sizes, their delete rule, the named-view kind and its commands, and the
//! object list panel.
//!
//! Every command goes through `CommandContext::edit_active`, so one run is one undo step. The add
//! commands insert one object with the default values of its kind and select it alone. The
//! transform command is internal: the transform gizmo and scripts supply its object lists.

use std::sync::Arc;

use seamwright_doc::pattern::KIND_PIECE;
use seamwright_doc::scene::{
    KIND_CAPSULE, KIND_CONE, KIND_CUBE, KIND_SPHERE, SceneKinds, default_values, is_locked,
    kind_schemas,
};
use seamwright_doc::{
    KindId, Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues,
    QualifiedName, SchemaError, Unit, Value,
};

use crate::{
    CommandContext, CommandDef, CommandError, CommandId, DeleteRule, DockSide, MessageDef, Mod,
    PanelContent, PanelDef, PanelId, Registrar, RegistryError, Selection,
};

mod views;

pub use views::{CMD_DELETE_VIEW, CMD_RENAME_VIEW, CMD_SAVE_VIEW, CMD_UPDATE_VIEW};

#[cfg(test)]
mod tests;

/// The id of the command that adds a cone.
pub const CMD_ADD_CONE: &str = "scene.add_cone";

/// The id of the command that adds a cube.
pub const CMD_ADD_CUBE: &str = "scene.add_cube";

/// The id of the command that adds a capsule.
pub const CMD_ADD_CAPSULE: &str = "scene.add_capsule";

/// The id of the command that adds a sphere.
pub const CMD_ADD_SPHERE: &str = "scene.add_sphere";

/// The id of the internal command that sets the placement and sizes of primitives.
pub const CMD_TRANSFORM: &str = "scene.transform";

/// The id of the panel that lists the primitives.
pub const PANEL_OBJECTS: &str = "scene.objects";

/// The namespace of the scene mod.
const NAMESPACE: &str = "scene";

/// The version of the scene section.
const SECTION_VERSION: u32 = 1;

/// The key of the message for a list whose length is neither zero nor the object count.
const MSG_COUNT: &str = "scene.transform_count";

/// The key of the message for a delete that holds a locked primitive.
const MSG_LOCKED: &str = "scene.locked";

/// The key of the message for an object that is not a primitive.
const MSG_NOT_PRIMITIVE: &str = "scene.transform_not_primitive";

/// The most items a list parameter of the transform command holds.
const MAX_ITEMS: usize = 100_000;

/// The smallest length of a size, in millimetres.
const MIN_LENGTH_MM: f64 = 1.0;

/// The largest length of a size, in millimetres.
const MAX_LENGTH_MM: f64 = 100_000.0;

/// The smallest scale ratio.
const MIN_SCALE: f64 = 0.01;

/// The largest scale ratio.
const MAX_SCALE: f64 = 100.0;

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter names of this module are valid")
}

/// The qualified name `text`, one of the constants of this module.
fn qn(text: &str) -> QualifiedName {
    QualifiedName::parse(text).expect("the key constants of this module are qualified names")
}

/// The message with the key `key` and no arguments.
fn message(key: &str) -> Message {
    Message::new(qn(key))
}

/// Adds one object of the kind `kind` with its default values and makes it the whole selection.
fn add(context: &mut CommandContext<'_>, kind: &str) -> Result<(), CommandError> {
    let kind = KindId::parse(kind).expect("the kind constants are qualified names");
    let values = default_values(&kind).expect("the add commands name scene kinds");
    let id = context.edit_active(|tx| Ok(tx.insert(&kind, values)?))?;
    context.set_selection(Selection::from_ids([id]));
    Ok(())
}

/// The items of the list parameter `name` of `params`; an absent list is empty.
fn list<'a>(params: &'a ParamValues, name: &str) -> Result<&'a [Value], CommandError> {
    match params.get(&pn(name)) {
        Some(Value::List(items)) => Ok(items),
        None => Ok(&[]),
        Some(_) => Err(CommandError::Params(SchemaError::MissingParam {
            name: pn(name),
        })),
    }
}

/// The parameters that carry one list of values, in the order the command applies them.
const LISTS: [&str; 7] = [
    "position", "rotation", "scale", "radius", "height", "width", "depth",
];

/// Sets the listed values on the listed primitives and pieces as one recorded edit. A list is empty, which
/// leaves its parameter alone, or holds one entry per object. A size or scale entry is set only on
/// an object whose kind has that parameter, so a piece takes only position and rotation. Nothing
/// changes when a list has another length or an object is neither a primitive nor a piece.
fn transform(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::RefList(objects)) = params.get(&pn("objects")) else {
        return Err(CommandError::Params(SchemaError::MissingParam {
            name: pn("objects"),
        }));
    };
    let mut lists = Vec::new();
    for name in LISTS {
        let items = list(params, name)?;
        if !items.is_empty() && items.len() != objects.len() {
            return Err(CommandError::Failed(message(MSG_COUNT)));
        }
        lists.push((pn(name), items));
    }
    let kinds = SceneKinds::new();
    context.edit_active(|tx| {
        let all_primitives = objects.iter().all(|id| {
            tx.document()
                .object(*id)
                .is_some_and(|object| kinds.contains(object.kind()) || is_piece(object.kind()))
        });
        if !all_primitives {
            return Err(CommandError::Failed(message(MSG_NOT_PRIMITIVE)));
        }
        for (at, id) in objects.iter().enumerate() {
            for (name, items) in &lists {
                let Some(value) = items.get(at) else {
                    continue;
                };
                let has = tx
                    .document()
                    .object(*id)
                    .is_some_and(|object| object.value(name).is_some());
                if has {
                    tx.set(*id, name, value.clone())?;
                }
            }
        }
        Ok(())
    })
}

/// Whether `kind` is the piece kind.
fn is_piece(kind: &KindId) -> bool {
    kind.to_string() == KIND_PIECE
}

/// Removes each object, which is a primitive, from the document. A locked primitive among them
/// refuses the whole run before anything is removed.
fn delete(
    tx: &mut seamwright_doc::Transaction<'_>,
    objects: &[ObjectId],
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let any_locked = objects
        .iter()
        .any(|id| tx.document().object(*id).is_some_and(is_locked));
    if any_locked {
        return Err(CommandError::Failed(message(MSG_LOCKED)));
    }
    for id in objects {
        tx.remove(*id)?;
    }
    Ok(())
}

/// A list parameter of lengths in millimetres, empty by default.
fn lengths(name: &str, label: &str) -> ParamDef {
    list_of(
        name,
        label,
        ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_LENGTH_MM,
            max: MAX_LENGTH_MM,
        },
    )
}

/// A list parameter of `item`, empty by default.
fn list_of(name: &str, label: &str, item: ParamType) -> ParamDef {
    ParamDef {
        name: pn(name),
        label: label.to_owned(),
        tip: String::new(),
        ty: ParamType::List {
            item: Box::new(item),
            min_len: 0,
            max_len: MAX_ITEMS,
        },
        default: Some(Value::List(Vec::new())),
    }
}

/// The parameter table of the transform command.
fn transform_params() -> ParamSchema {
    let kinds = SceneKinds::new();
    let objects = ParamDef {
        name: pn("objects"),
        label: "Objects".to_owned(),
        tip: String::new(),
        ty: ParamType::RefList {
            kinds: kinds
                .all()
                .into_iter()
                .cloned()
                .chain([KindId::parse(KIND_PIECE).expect("the piece kind id is qualified")])
                .collect(),
        },
        default: None,
    };
    let scale = ParamType::Number {
        unit: Unit::Dimensionless,
        min: MIN_SCALE,
        max: MAX_SCALE,
    };
    ParamSchema::new(vec![
        objects,
        list_of("position", "Positions", ParamType::Point3),
        list_of("rotation", "Rotations", ParamType::Rotation),
        list_of("scale", "Scales", scale),
        lengths("radius", "Radii"),
        lengths("height", "Heights"),
        lengths("width", "Widths"),
        lengths("depth", "Depths"),
    ])
    .expect("the transform parameters have distinct names")
    .grouped_as_options()
}

/// The built-in mod of the cone, cube, capsule and sphere primitives.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::{CMD_ADD_CONE, SceneMod};
/// use seamwright_cmd::{CommandId, Mod, Registry};
///
/// let registry = Registry::from_mods([&SceneMod as &dyn Mod]).unwrap();
/// let id = CommandId::parse(CMD_ADD_CONE).unwrap();
/// assert_eq!(registry.command(&id).unwrap().label, "Add Cone");
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SceneMod;

impl Mod for SceneMod {
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, None)?;
        for kind in kind_schemas() {
            registrar.kind(kind)?;
        }
        let adds = [
            (CMD_ADD_CONE, "Add Cone", KIND_CONE),
            (CMD_ADD_CUBE, "Add Cube", KIND_CUBE),
            (CMD_ADD_CAPSULE, "Add Capsule", KIND_CAPSULE),
            (CMD_ADD_SPHERE, "Add Sphere", KIND_SPHERE),
        ];
        for (id, label, kind) in adds {
            let id = CommandId::parse(id).expect("the command ids are qualified names");
            registrar.command(CommandDef::new(id, label, move |context, _params| {
                add(context, kind)
            }))?;
        }
        let id = CommandId::parse(CMD_TRANSFORM).expect("the command id is a qualified name");
        registrar.command(
            CommandDef::new(id, "Transform Primitives", transform)
                .with_params(transform_params())
                .internal(),
        )?;
        registrar.message(MessageDef::new(
            qn(MSG_COUNT),
            "Each list holds one entry per object, or none",
        ))?;
        registrar.message(MessageDef::new(qn(MSG_LOCKED), "This object is locked."))?;
        registrar.message(MessageDef::new(
            qn(MSG_NOT_PRIMITIVE),
            "This object is not a primitive or a piece.",
        ))?;
        let served = SceneKinds::new().all().into_iter().cloned().collect();
        registrar.delete_rule(DeleteRule::new(served, delete))?;
        views::register(registrar)?;
        registrar.panel(PanelDef {
            id: PanelId::parse(PANEL_OBJECTS).expect("the panel id is a qualified name"),
            label: "Objects".to_owned(),
            tip: String::new(),
            default_dock: DockSide::Left,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })
    }
}
