// SPDX-License-Identifier: GPL-3.0-only
//! The history entry: the undo and redo steps to and from JSON.
//!
//! The entry is `{"undo": [STEP, ...], "redo": [STEP, ...]}`, undo steps oldest first and redo
//! steps with the next one to redo first. A step is `{"label": LABEL, "ops": [OP, ...]}`. A label
//! is `{"key": "geo.add_note", "args": {"<argument>": VALUE, ...}}`: the key and the arguments
//! are stored and never rendered text, so a reopened history can be shown in any language. An
//! operation is `{"insert": OBJECT}`, `{"remove": OBJECT}` or
//! `{"set": {"id": 1, "param": "width", "old": VALUE, "new": VALUE}}`.

use serde_json::{Map, Value as Json, json};

use super::sections::{
    checked_values, object_from_json, object_to_json, unwritable, values_from_json,
};
use super::values::{
    At, BlobBook, BlobReader, as_array, as_object, as_object_id, as_str, member, value_from_json,
    value_to_json,
};
use crate::history::{HistoryEntry, Op};
use crate::{
    Blob, Catalog, History, KindId, Message, Object, ParamName, QualifiedName, ReadError,
    ReadErrorKind, WriteError,
};

/// The name of the history entry.
pub(super) const ENTRY: &str = "history.json";

/// The folder of the blob entries only the history refers to.
const BLOB_FOLDER: &str = "history/blobs";

/// Stored steps: each a label and its operations in application order.
pub(super) type Steps = Vec<(Message, Vec<Op>)>;

/// The JSON form of a label.
///
/// An argument JSON cannot hold, which is a number that is not finite or a path that is not valid
/// Unicode, is left out: a label never stops a document from being saved.
fn label_to_json(label: &Message, blob_name: &mut dyn FnMut(&Blob) -> String) -> Json {
    let mut args = Map::new();
    for (name, value) in label.args() {
        match value_to_json(value, blob_name) {
            Ok(json) => {
                args.insert(name.as_str().to_owned(), json);
            }
            Err(_) => tracing::warn!(
                key = %label.key(),
                argument = %name,
                "a label argument the file cannot hold is left out of the saved history"
            ),
        }
    }
    json!({ "key": label.key().to_string(), "args": args })
}

/// The JSON form of an operation.
fn op_to_json(op: &Op, blob_name: &mut dyn FnMut(&Blob) -> String) -> Result<Json, WriteError> {
    Ok(match op {
        Op::Insert(object) => json!({ "insert": object_to_json(object, blob_name)? }),
        Op::Remove(object) => json!({ "remove": object_to_json(object, blob_name)? }),
        Op::Set { id, name, old, new } => {
            let mut value =
                |value| value_to_json(value, blob_name).map_err(|why| unwritable(why, *id, name));
            let (old, new) = (value(old)?, value(new)?);
            json!({ "set": { "id": id.raw(), "param": name.as_str(), "old": old, "new": new } })
        }
    })
}

/// The JSON form of a step.
fn step_to_json(
    step: &HistoryEntry,
    blob_name: &mut dyn FnMut(&Blob) -> String,
) -> Result<Json, WriteError> {
    let label = label_to_json(step.label(), blob_name);
    let ops = step
        .ops()
        .iter()
        .map(|op| op_to_json(op, blob_name))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "label": label, "ops": ops }))
}

/// The JSON form of `history`.
///
/// A blob that shares its allocation with one a section stores refers to the section's entry.
/// Any other blob goes to the history's own folder.
pub(super) fn to_json(history: &History, book: &mut BlobBook) -> Result<Json, WriteError> {
    let mut blob_name = |blob: &Blob| book.name_in(blob, BLOB_FOLDER, 0);
    let undo = history
        .undo_entries()
        .map(|step| step_to_json(step, &mut blob_name))
        .collect::<Result<Vec<_>, _>>()?;
    let redo = history
        .redo_entries()
        .map(|step| step_to_json(step, &mut blob_name))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "undo": undo, "redo": redo }))
}

/// The kind of the first inserted or removed object in `steps` whose namespace `catalog` does not
/// define.
pub(super) fn first_foreign_kind<'s>(steps: &'s Steps, catalog: &Catalog) -> Option<&'s KindId> {
    let ops = steps.iter().flat_map(|(_, ops)| ops);
    let mut kinds = ops.filter_map(|op| match op {
        Op::Insert(object) | Op::Remove(object) => Some(object.kind()),
        Op::Set { .. } => None,
    });
    kinds.find(|kind| catalog.section(kind.namespace()).is_none())
}

/// `object` checked against its kind's schema in `catalog`, with the defaults of the parameters
/// it leaves out: the same fill and check the section reader applies.
fn object_with_defaults(
    object: &Object,
    catalog: &Catalog,
    at: &At<'_>,
) -> Result<Object, ReadError> {
    let kind_at = at.key("kind");
    let schema = catalog
        .kind(object.kind())
        .ok_or_else(|| kind_at.error(ReadErrorKind::UnknownKind(object.kind().clone())))?;
    let values = checked_values(schema, object.values(), &at.key("values"))?;
    Ok(Object::new(object.id(), object.kind().clone(), values))
}

/// `steps` with every inserted or removed object checked against its kind's schema in `catalog`
/// and filled with the defaults of the parameters it leaves out, so a step stored before a
/// parameter existed equals the object the section reader builds. `entry` names the history
/// entry in a fault's location.
pub(super) fn with_schema_defaults(
    steps: Steps,
    catalog: &Catalog,
    entry: &str,
) -> Result<Steps, ReadError> {
    let root = At::root(entry);
    steps
        .into_iter()
        .map(|(label, ops)| {
            let ops = ops
                .into_iter()
                .map(|op| {
                    Ok(match op {
                        Op::Insert(object) => {
                            Op::Insert(object_with_defaults(&object, catalog, &root)?)
                        }
                        Op::Remove(object) => {
                            Op::Remove(object_with_defaults(&object, catalog, &root)?)
                        }
                        set @ Op::Set { .. } => set,
                    })
                })
                .collect::<Result<Vec<_>, ReadError>>()?;
            Ok((label, ops))
        })
        .collect()
}

/// Reads a label.
fn label_from_json(
    json: &Json,
    at: &At<'_>,
    blobs: &mut BlobReader<'_>,
) -> Result<Message, ReadError> {
    let form = as_object(json, at)?;
    let (key, key_at) = member(form, "key", at);
    let key = QualifiedName::parse(as_str(key, &key_at)?)
        .map_err(|error| key_at.error(ReadErrorKind::InvalidName(error)))?;
    let (args, args_at) = member(form, "args", at);
    let args = values_from_json(args, &args_at, blobs)?;
    Ok(args
        .into_iter()
        .fold(Message::new(key), |label, (name, value)| {
            label.with_arg(name, value)
        }))
}

/// Reads an operation. Its objects and values are taken as stored; `with_schema_defaults` checks
/// them afterwards.
fn op_from_json(json: &Json, at: &At<'_>, blobs: &mut BlobReader<'_>) -> Result<Op, ReadError> {
    let form = as_object(json, at)?;
    let (Some((key, inner)), 1) = (form.iter().next(), form.len()) else {
        return Err(at.shape("object"));
    };
    let inner_at = at.key(key);
    Ok(match key.as_str() {
        "insert" => Op::Insert(object_from_json(inner, &inner_at, blobs)?),
        "remove" => Op::Remove(object_from_json(inner, &inner_at, blobs)?),
        "set" => {
            let set = as_object(inner, &inner_at)?;
            let (id, id_at) = member(set, "id", &inner_at);
            let (param, param_at) = member(set, "param", &inner_at);
            let (old, old_at) = member(set, "old", &inner_at);
            let (new, new_at) = member(set, "new", &inner_at);
            Op::Set {
                id: as_object_id(id, &id_at)?,
                name: ParamName::new(as_str(param, &param_at)?)
                    .map_err(|error| param_at.error(ReadErrorKind::InvalidName(error)))?,
                old: value_from_json(old, &old_at, blobs)?,
                new: value_from_json(new, &new_at, blobs)?,
            }
        }
        _ => return Err(at.shape("object")),
    })
}

/// Reads a list of steps.
fn steps_from_json(
    json: &Json,
    at: &At<'_>,
    blobs: &mut BlobReader<'_>,
) -> Result<Steps, ReadError> {
    let mut steps = Steps::new();
    for (index, item) in as_array(json, at)?.iter().enumerate() {
        let step_at = at.index(index);
        let form = as_object(item, &step_at)?;
        let (label, label_at) = member(form, "label", &step_at);
        let label = label_from_json(label, &label_at, blobs)?;
        let (ops, ops_at) = member(form, "ops", &step_at);
        let ops = as_array(ops, &ops_at)?
            .iter()
            .enumerate()
            .map(|(op_index, op)| op_from_json(op, &ops_at.index(op_index), blobs))
            .collect::<Result<Vec<_>, _>>()?;
        steps.push((label, ops));
    }
    Ok(steps)
}

/// Reads the history stored in the entry `entry`: the undo steps oldest first, then the redo
/// steps with the next one to redo first.
pub(super) fn from_json(
    json: &Json,
    entry: &str,
    blobs: &mut BlobReader<'_>,
) -> Result<(Steps, Steps), ReadError> {
    let root = At::root(entry);
    let form = as_object(json, &root)?;
    let (undo, undo_at) = member(form, "undo", &root);
    let undo = steps_from_json(undo, &undo_at, blobs)?;
    let (redo, redo_at) = member(form, "redo", &root);
    Ok((undo, steps_from_json(redo, &redo_at, blobs)?))
}
