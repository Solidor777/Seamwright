// SPDX-License-Identifier: GPL-3.0-only
//! Document fragments: a reference-closed set of objects with a JSON text form.
//!
//! A fragment carries objects out of one document so another document, or the same one later, can
//! insert copies. The text form is one JSON object holding the format tag and version, the root
//! ids and the objects, each object in the form of a native-format section entry.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value as Json, json};

use crate::native::sections::{checked_values, object_from_json};
use crate::native::values::{
    At, BlobReader, as_array, as_object, as_object_id, as_str, member, parse_json, value_to_json,
};
use crate::{
    Catalog, Document, EditError, KindId, Location, ObjectId, ParamName, ParamValues, ReadError,
    ReadErrorKind, Transaction, Value,
};

/// The format tag of a fragment's text form.
pub const FRAGMENT_FORMAT_TAG: &str = "seamwright-fragment";

/// The version of the fragment text form this build writes and reads.
pub const FRAGMENT_FORMAT_VERSION: u32 = 1;

/// The largest fragment text `Fragment::from_json` reads, in bytes.
pub const MAX_FRAGMENT_BYTES: usize = 64 << 20;

/// The name `Fragment::from_json` gives the text in error locations.
const ENTRY: &str = "fragment";

/// One object of a fragment: its id in the source document, its kind and its values.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{FragmentObject, KindId, ObjectId, ParamValues};
///
/// let object = FragmentObject {
///     id: ObjectId::from_raw(1).unwrap(),
///     kind: KindId::parse("geo.note").unwrap(),
///     values: ParamValues::new(),
/// };
/// assert_eq!(object.id.raw(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FragmentObject {
    /// The object's id in the document the fragment came from, or in the text.
    pub id: ObjectId,
    /// The object's kind.
    pub kind: KindId,
    /// Every parameter of the kind, defaults included.
    pub values: ParamValues,
}

/// A reference-closed set of objects: every object a `Ref` or `RefList` value of a member names is a
/// member too.
///
/// The text form carries no blobs. A blob value is written as an entry name that no reader resolves,
/// so text holding one is refused by `Fragment::from_json`; a path that is not valid Unicode is
/// written as null and is refused the same way.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use seamwright_doc::{
///     Catalog, Document, Editor, Fragment, KindId, KindSchema, Message, Namespace, ParamSchema,
///     ParamValues, SectionSchema,
/// };
///
/// let mut catalog = Catalog::new();
/// catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
/// let note = KindId::parse("geo.note").unwrap();
/// catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::empty() }).unwrap();
/// let catalog = Arc::new(catalog);
/// let mut editor = Editor::new(Arc::clone(&catalog));
/// let label = Message::parse("geo.add_note").unwrap();
/// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
/// let fragment = Fragment::extract(editor.document(), &[id]).unwrap();
/// assert_eq!(Fragment::from_json(&fragment.to_json(), &catalog).unwrap(), fragment);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    /// The ids the fragment was made for, in the order given, without duplicates.
    roots: Vec<ObjectId>,
    /// Every member, in the order the constructor left them.
    objects: Vec<FragmentObject>,
}

/// The objects a value refers to.
fn targets(value: &Value) -> &[ObjectId] {
    match value {
        Value::Ref(Some(target)) => std::slice::from_ref(target),
        Value::RefList(targets) => targets,
        _ => &[],
    }
}

/// `roots` without repeated ids, in order.
fn distinct(roots: impl IntoIterator<Item = ObjectId>) -> Vec<ObjectId> {
    let mut kept = Vec::new();
    for root in roots {
        if !kept.contains(&root) {
            kept.push(root);
        }
    }
    kept
}

impl Fragment {
    /// The fragment of `roots`: those objects and every object reachable from them through `Ref`
    /// and `RefList` values, in ascending id order. `roots()` keeps the order of `roots`, without
    /// duplicates.
    ///
    /// Fails with `EditError::UnknownObject` when a root, or an object a value refers to, is not in
    /// `doc`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, EditError, Fragment, ObjectId};
    ///
    /// let missing = ObjectId::from_raw(1).unwrap();
    /// assert_eq!(
    ///     Fragment::extract(&Document::new(), &[missing]),
    ///     Err(EditError::UnknownObject(missing))
    /// );
    /// ```
    pub fn extract(doc: &Document, roots: &[ObjectId]) -> Result<Fragment, EditError> {
        let roots = distinct(roots.iter().copied());
        let mut members = BTreeSet::new();
        let mut pending = roots.clone();
        while let Some(id) = pending.pop() {
            if !members.insert(id) {
                continue;
            }
            let object = doc.object(id).ok_or(EditError::UnknownObject(id))?;
            for value in object.values().values() {
                pending.extend_from_slice(targets(value));
            }
        }
        let objects = members
            .into_iter()
            .filter_map(|id| doc.object(id))
            .map(|object| FragmentObject {
                id: object.id(),
                kind: object.kind().clone(),
                values: object.values().clone(),
            })
            .collect();
        Ok(Fragment { roots, objects })
    }

    /// The ids the fragment was made for, in the order given.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, Fragment};
    ///
    /// assert!(Fragment::extract(&Document::new(), &[]).unwrap().roots().is_empty());
    /// ```
    pub fn roots(&self) -> &[ObjectId] {
        &self.roots
    }

    /// Every member of the fragment.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, Fragment};
    ///
    /// assert!(Fragment::extract(&Document::new(), &[]).unwrap().objects().is_empty());
    /// ```
    pub fn objects(&self) -> &[FragmentObject] {
        &self.objects
    }

    /// The text form: `{"format": "seamwright-fragment", "version": 1, "roots": [...], "objects":
    /// [...]}`, with each object as `{"id", "kind", "values"}` and the values in the native value
    /// encoding.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, Fragment};
    ///
    /// let text = Fragment::extract(&Document::new(), &[]).unwrap().to_json();
    /// assert!(text.contains("seamwright-fragment"));
    /// ```
    pub fn to_json(&self) -> String {
        let objects: Vec<Json> = self
            .objects
            .iter()
            .map(|object| {
                let mut values = Map::new();
                for (name, value) in &object.values {
                    let json = value_to_json(value, &mut |_| String::new()).unwrap_or(Json::Null);
                    values.insert(name.as_str().to_owned(), json);
                }
                json!({
                    "id": object.id.raw(),
                    "kind": object.kind.to_string(),
                    "values": values,
                })
            })
            .collect();
        json!({
            "format": FRAGMENT_FORMAT_TAG,
            "version": FRAGMENT_FORMAT_VERSION,
            "roots": self.roots.iter().map(|id| id.raw()).collect::<Vec<_>>(),
            "objects": objects,
        })
        .to_string()
    }

    /// Reads the text form. The checks run in this order, and the first failure is returned: the
    /// size (`EntryTooLarge`), JSON syntax (`Json`), shape (`Shape`), format tag
    /// (`WrongFormatTag`), version (`UnsupportedFormatVersion`), kinds known to `catalog`
    /// (`UnknownKind`), each object's values against its kind's schema (`Schema`), repeated ids
    /// (`DuplicateObject`), and every reference and root naming a member (`DanglingReference`). The
    /// error's location holds the JSON pointer of the failing part.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, Fragment, ReadErrorKind};
    ///
    /// let error = Fragment::from_json("hello", &Catalog::new()).unwrap_err();
    /// assert!(matches!(error.kind, ReadErrorKind::Json { .. }));
    /// ```
    pub fn from_json(text: &str, catalog: &Catalog) -> Result<Fragment, ReadError> {
        if text.len() > MAX_FRAGMENT_BYTES {
            return Err(Location::entry(ENTRY).error(ReadErrorKind::EntryTooLarge {
                limit: MAX_FRAGMENT_BYTES as u64,
            }));
        }
        let json = parse_json(ENTRY, text.as_bytes())?;
        let root = At::root(ENTRY);
        let form = as_object(&json, &root)?;
        let (tag, tag_at) = member(form, "format", &root);
        let tag = as_str(tag, &tag_at)?;
        let (version, version_at) = member(form, "version", &root);
        let version = version
            .as_u64()
            .ok_or_else(|| version_at.shape("unsigned"))?;
        let (roots_json, roots_at) = member(form, "roots", &root);
        let roots_json = as_array(roots_json, &roots_at)?;
        let (objects_json, objects_at) = member(form, "objects", &root);
        let objects_json = as_array(objects_json, &objects_at)?;
        let roots = roots_json
            .iter()
            .enumerate()
            .map(|(index, id)| as_object_id(id, &roots_at.index(index)))
            .collect::<Result<Vec<_>, _>>()?;
        let entries = BTreeMap::new();
        let mut blobs = BlobReader::new(&entries);
        let stored = objects_json
            .iter()
            .enumerate()
            .map(|(index, item)| object_from_json(item, &objects_at.index(index), &mut blobs))
            .collect::<Result<Vec<_>, _>>()?;
        if tag != FRAGMENT_FORMAT_TAG {
            return Err(tag_at.error(ReadErrorKind::WrongFormatTag {
                found: tag.to_owned(),
            }));
        }
        if version != u64::from(FRAGMENT_FORMAT_VERSION) {
            return Err(version_at.error(ReadErrorKind::UnsupportedFormatVersion {
                found: version,
                supported: FRAGMENT_FORMAT_VERSION,
            }));
        }
        let mut objects = Vec::with_capacity(stored.len());
        for (index, object) in stored.iter().enumerate() {
            let at = objects_at.index(index);
            if catalog.kind(object.kind()).is_none() {
                return Err(at
                    .key("kind")
                    .error(ReadErrorKind::UnknownKind(object.kind().clone())));
            }
            objects.push(at);
        }
        let mut members = BTreeSet::new();
        let mut checked = Vec::with_capacity(stored.len());
        for (object, at) in stored.iter().zip(&objects) {
            let schema = catalog.kind(object.kind()).ok_or_else(|| {
                at.key("kind")
                    .error(ReadErrorKind::UnknownKind(object.kind().clone()))
            })?;
            let values = checked_values(schema, object.values(), &at.key("values"))?;
            checked.push(FragmentObject {
                id: object.id(),
                kind: object.kind().clone(),
                values,
            });
        }
        for (object, at) in checked.iter().zip(&objects) {
            if !members.insert(object.id) {
                return Err(at
                    .key("id")
                    .error(ReadErrorKind::DuplicateObject(object.id)));
            }
        }
        for (object, at) in checked.iter().zip(&objects) {
            for (name, value) in &object.values {
                if let Some(&missing) = targets(value).iter().find(|id| !members.contains(id)) {
                    return Err(at
                        .key("values")
                        .key(name.as_str())
                        .error(ReadErrorKind::DanglingReference(missing)));
                }
            }
        }
        for (index, root) in roots.iter().enumerate() {
            if !members.contains(root) {
                return Err(roots_at
                    .index(index)
                    .error(ReadErrorKind::DanglingReference(*root)));
            }
        }
        Ok(Fragment {
            roots: distinct(roots),
            objects: checked,
        })
    }
}

impl Transaction<'_> {
    /// Inserts a copy of every object of `fragment` with a fresh id and returns the map from each
    /// object's id in the fragment to its new id.
    ///
    /// `Ref` and `RefList` values are rewritten through the map, and each object is inserted after
    /// the objects it refers to. A reference to an object outside the fragment, or a reference
    /// cycle, fails with `EditError::RefTarget`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use seamwright_doc::{
    ///     Catalog, Editor, Fragment, KindId, KindSchema, Message, Namespace, ParamSchema,
    ///     ParamValues, SectionSchema,
    /// };
    ///
    /// let mut catalog = Catalog::new();
    /// catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
    /// let note = KindId::parse("geo.note").unwrap();
    /// catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::empty() }).unwrap();
    /// let mut editor = Editor::new(Arc::new(catalog));
    /// let label = Message::parse("geo.add_note").unwrap();
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
    /// let fragment = Fragment::extract(editor.document(), &[id]).unwrap();
    /// let map = editor.edit(&label, None, |tx| tx.insert_fragment(&fragment)).unwrap();
    /// assert_ne!(map[&id], id);
    /// assert_eq!(editor.document().len(), 2);
    /// ```
    pub fn insert_fragment(
        &mut self,
        fragment: &Fragment,
    ) -> Result<BTreeMap<ObjectId, ObjectId>, EditError> {
        let mut map = BTreeMap::new();
        let mut waiting: Vec<&FragmentObject> = fragment.objects.iter().collect();
        while !waiting.is_empty() {
            let (ready, blocked): (Vec<_>, Vec<_>) = waiting
                .into_iter()
                .map(|object| (object, first_unmapped(object, &map)))
                .partition(|(_, unmapped)| unmapped.is_none());
            if ready.is_empty()
                && let Some((_, Some((name, target)))) = blocked.first()
            {
                return Err(EditError::RefTarget {
                    name: name.clone(),
                    target: *target,
                });
            }
            for (object, _) in ready {
                let values = object
                    .values
                    .iter()
                    .map(|(name, value)| (name.clone(), rewrite(value, &map)))
                    .collect();
                let new = self.insert(&object.kind, values)?;
                map.insert(object.id, new);
            }
            waiting = blocked.into_iter().map(|(object, _)| object).collect();
        }
        Ok(map)
    }
}

/// `value` with every reference replaced by its entry in `map`. A reference with no entry stays.
fn rewrite(value: &Value, map: &BTreeMap<ObjectId, ObjectId>) -> Value {
    let new = |id: &ObjectId| map.get(id).copied().unwrap_or(*id);
    match value {
        Value::Ref(target) => Value::Ref(target.as_ref().map(new)),
        Value::RefList(ids) => Value::RefList(ids.iter().map(new).collect()),
        other => other.clone(),
    }
}

/// The first parameter of `object` that names an object `map` has no entry for, with that object.
fn first_unmapped(
    object: &FragmentObject,
    map: &BTreeMap<ObjectId, ObjectId>,
) -> Option<(ParamName, ObjectId)> {
    object.values.iter().find_map(|(name, value)| {
        targets(value)
            .iter()
            .find(|target| !map.contains_key(target))
            .map(|target| (name.clone(), *target))
    })
}

#[cfg(test)]
mod tests;
