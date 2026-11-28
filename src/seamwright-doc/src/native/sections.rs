// SPDX-License-Identifier: GPL-3.0-only
//! Section entries: the objects of one namespace to and from JSON.
//!
//! A section entry is `{"objects": [OBJECT, ...]}` with objects in ascending id order, and an
//! object is `{"id": 1, "kind": "geo.note", "values": {"<parameter>": VALUE, ...}}`.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};

use super::values::{
    At, BlobBook, BlobReader, Unwritable, as_array, as_object, as_object_id, as_str, json_bytes,
    member, value_from_json, value_to_json,
};
use crate::{
    Blob, Catalog, Document, KindId, KindSchema, Namespace, Object, ObjectId, ParamName,
    ParamValues, ReadError, ReadErrorKind, SchemaError, WriteError,
};

/// One section ready to be stored.
#[derive(Debug)]
pub(crate) struct WrittenSection {
    /// The namespace the section belongs to.
    pub(crate) namespace: Namespace,
    /// The version of the section's layout.
    pub(crate) version: u32,
    /// The name of the section's entry.
    pub(crate) entry: String,
    /// The bytes of the section's entry.
    pub(crate) content: Vec<u8>,
    /// The names of the blob entries the section's values refer to.
    pub(crate) blobs: Vec<String>,
}

/// The name of the entry that holds the section of `namespace`.
pub(crate) fn entry_name(namespace: &Namespace) -> String {
    format!("sections/{namespace}.json")
}

/// The folder that holds the blob entries of the section of `namespace`.
pub(crate) fn blob_folder(namespace: &Namespace) -> String {
    format!("blobs/{namespace}")
}

/// The write error for the value of the parameter `param` of the object `object`.
pub(crate) fn unwritable(why: Unwritable, object: ObjectId, param: &ParamName) -> WriteError {
    let param = param.clone();
    match why {
        Unwritable::NonFinite => WriteError::NonFiniteNumber { object, param },
        Unwritable::NonUtf8Path => WriteError::NonUtf8Path { object, param },
    }
}

/// The JSON form of `object`. `blob_name` returns the entry name a blob's bytes are stored under.
pub(crate) fn object_to_json(
    object: &Object,
    blob_name: &mut dyn FnMut(&Blob) -> String,
) -> Result<Json, WriteError> {
    let mut values = Map::new();
    for (name, value) in object.values() {
        let json =
            value_to_json(value, blob_name).map_err(|why| unwritable(why, object.id(), name))?;
        values.insert(name.as_str().to_owned(), json);
    }
    Ok(json!({
        "id": object.id().raw(),
        "kind": object.kind().to_string(),
        "values": values,
    }))
}

/// The sections of `document`, one per namespace that holds at least one object, sorted by
/// namespace. Blobs go to the folder `blobs/<namespace>`, and a section shares blob entries only
/// with itself.
pub(crate) fn write_sections(
    document: &Document,
    catalog: &Catalog,
    book: &mut BlobBook,
) -> Result<Vec<WrittenSection>, WriteError> {
    let mut by_namespace: BTreeMap<&Namespace, Vec<&Object>> = BTreeMap::new();
    for object in document.objects() {
        by_namespace
            .entry(object.kind().namespace())
            .or_default()
            .push(object);
    }
    let mut sections = Vec::new();
    for (namespace, objects) in by_namespace {
        let schema = catalog
            .section(namespace)
            .ok_or_else(|| WriteError::UnknownSection(namespace.clone()))?;
        let folder = blob_folder(namespace);
        let start = book.mark();
        let objects = objects
            .into_iter()
            .map(|object| object_to_json(object, &mut |blob| book.name_in(blob, &folder, start)))
            .collect::<Result<Vec<_>, _>>()?;
        sections.push(WrittenSection {
            namespace: namespace.clone(),
            version: schema.version,
            entry: entry_name(namespace),
            content: json_bytes(&json!({ "objects": objects }))?,
            blobs: book
                .names_from(start)
                .into_iter()
                .map(str::to_owned)
                .collect(),
        });
    }
    Ok(sections)
}

/// Reads a map from parameter names to values.
pub(crate) fn values_from_json(
    json: &Json,
    at: &At<'_>,
    blobs: &mut BlobReader<'_>,
) -> Result<ParamValues, ReadError> {
    let mut values = ParamValues::new();
    for (key, value) in as_object(json, at)? {
        let value_at = at.key(key);
        let name = ParamName::new(key)
            .map_err(|error| value_at.error(ReadErrorKind::InvalidName(error)))?;
        values.insert(name, value_from_json(value, &value_at, blobs)?);
    }
    Ok(values)
}

/// Reads an object as stored, without checking it against a schema.
pub(crate) fn object_from_json(
    json: &Json,
    at: &At<'_>,
    blobs: &mut BlobReader<'_>,
) -> Result<Object, ReadError> {
    let form = as_object(json, at)?;
    let (id, id_at) = member(form, "id", at);
    let id = as_object_id(id, &id_at)?;
    let (kind, kind_at) = member(form, "kind", at);
    let kind = KindId::parse(as_str(kind, &kind_at)?)
        .map_err(|error| kind_at.error(ReadErrorKind::InvalidName(error)))?;
    let (values, values_at) = member(form, "values", at);
    Ok(Object::new(
        id,
        kind,
        values_from_json(values, &values_at, blobs)?,
    ))
}

/// Checks `stored` against `schema` and returns it with the defaults of the parameters it leaves
/// out. `values_at` is the position of the values in the entry.
pub(crate) fn checked_values(
    schema: &KindSchema,
    stored: &ParamValues,
    values_at: &At<'_>,
) -> Result<ParamValues, ReadError> {
    for (name, value) in stored {
        let fault = match schema.params.get(name) {
            Some(def) => def.check(value).err(),
            None => Some(SchemaError::UnknownParam { name: name.clone() }),
        };
        if let Some(fault) = fault {
            return Err(values_at
                .key(name.as_str())
                .error(ReadErrorKind::Schema(fault)));
        }
    }
    schema
        .params
        .resolve(stored)
        .map_err(|fault| values_at.error(ReadErrorKind::Schema(fault)))
}

/// Reads the section of `namespace` stored in the entry `entry` into `objects`.
///
/// Each object's id must be below `next_object_id` and unused. Each object is checked against its
/// kind's schema, and a parameter the entry leaves out gets its default.
pub(crate) fn read_section(
    json: &Json,
    entry: &str,
    namespace: &Namespace,
    catalog: &Catalog,
    next_object_id: ObjectId,
    blobs: &mut BlobReader<'_>,
    objects: &mut BTreeMap<ObjectId, Object>,
) -> Result<(), ReadError> {
    let root = At::root(entry);
    let (list, list_at) = member(as_object(json, &root)?, "objects", &root);
    for (index, item) in as_array(list, &list_at)?.iter().enumerate() {
        let at = list_at.index(index);
        let stored = object_from_json(item, &at, blobs)?;
        let id = stored.id();
        if id >= next_object_id {
            return Err(at.key("id").error(ReadErrorKind::IdBeyondCounter(id)));
        }
        if objects.contains_key(&id) {
            return Err(at.key("id").error(ReadErrorKind::DuplicateObject(id)));
        }
        let kind = stored.kind();
        let kind_at = at.key("kind");
        if kind.namespace() != namespace {
            return Err(kind_at.error(ReadErrorKind::KindOutsideSection { kind: kind.clone() }));
        }
        let schema = catalog
            .kind(kind)
            .ok_or_else(|| kind_at.error(ReadErrorKind::UnknownKind(kind.clone())))?;
        let values = checked_values(schema, stored.values(), &at.key("values"))?;
        objects.insert(id, Object::new(id, kind.clone(), values));
    }
    Ok(())
}
