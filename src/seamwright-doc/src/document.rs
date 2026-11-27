// SPDX-License-Identifier: GPL-3.0-only
//! The document: its objects by id, and the sections of mods that are not loaded.
//!
//! A document has no public mutating method. Every change goes through a `Transaction` or a
//! crate-private constructor, so every edit is recorded in the undo history.

use std::collections::BTreeMap;

use crate::{KindId, Namespace, Object, ObjectId, ParamName, Value};

/// A section written by a mod that is not loaded, kept byte for byte so saving does not lose it.
///
/// # Examples
///
/// ```
/// let document = seamwright_doc::Document::new();
/// assert_eq!(document.opaque_sections().map(|section| section.version()).count(), 0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct OpaqueSection {
    /// The namespace of the mod that wrote the section.
    namespace: Namespace,
    /// The version of the section's layout as stored.
    version: u32,
    /// The section's own entry, as stored.
    entry: Vec<u8>,
    /// The section's blob entries by entry name, as stored.
    blobs: BTreeMap<String, Vec<u8>>,
}

impl OpaqueSection {
    /// A section as stored: its namespace, layout version, entry bytes and blob entries by name.
    pub(crate) fn new(
        namespace: Namespace,
        version: u32,
        entry: Vec<u8>,
        blobs: BTreeMap<String, Vec<u8>>,
    ) -> OpaqueSection {
        OpaqueSection {
            namespace,
            version,
            entry,
            blobs,
        }
    }

    /// The section's own entry, as stored.
    pub(crate) fn entry(&self) -> &[u8] {
        &self.entry
    }

    /// The section's blob entries by entry name, as stored.
    pub(crate) fn blobs(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.blobs
    }

    /// The namespace of the mod that wrote the section.
    ///
    /// # Examples
    ///
    /// ```
    /// let document = seamwright_doc::Document::new();
    /// assert!(document.opaque_sections().all(|section| !section.namespace().as_str().is_empty()));
    /// ```
    pub fn namespace(&self) -> &Namespace {
        &self.namespace
    }

    /// The version of the section's layout as stored.
    ///
    /// # Examples
    ///
    /// ```
    /// let document = seamwright_doc::Document::new();
    /// assert!(document.opaque_sections().all(|section| section.version() > 0));
    /// ```
    pub fn version(&self) -> u32 {
        self.version
    }
}

/// The objects of one pattern file and the sections of mods that are not loaded.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::*;
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
/// # let note = KindId::parse("geo.note").unwrap();
/// # catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::empty() }).unwrap();
/// # let (catalog, label) = (Arc::new(catalog), Message::parse("geo.add_note").unwrap());
/// let mut editor = Editor::new(catalog);
/// assert!(editor.document().is_empty());
/// editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
/// assert_eq!(editor.document().len(), 1);
/// ```
#[derive(Debug, Clone)]
pub struct Document {
    /// The objects by id.
    objects: BTreeMap<ObjectId, Object>,
    /// The sections of mods that are not loaded.
    opaque: Vec<OpaqueSection>,
    /// The id the next inserted object gets. It never moves back, so an id is never reused.
    next_id: ObjectId,
    /// The number of insert, set and remove operations applied so far, undo and redo included.
    /// It is not part of the content.
    revision: u64,
}

impl Default for Document {
    fn default() -> Document {
        Document {
            objects: BTreeMap::new(),
            opaque: Vec::new(),
            next_id: ObjectId::FIRST,
            revision: 0,
        }
    }
}

impl Document {
    /// An empty document.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::Document::new().is_empty());
    /// ```
    pub fn new() -> Document {
        Document::default()
    }

    /// The object with the id `id`, if the document holds it.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    ///
    /// assert!(Document::new().object(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }

    /// Every object, in ascending id order.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::Document::new().objects().count(), 0);
    /// ```
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.objects.values()
    }

    /// Every object of the kind `kind`, in ascending id order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, KindId};
    ///
    /// let note = KindId::parse("geo.note").unwrap();
    /// assert_eq!(Document::new().objects_of_kind(&note).count(), 0);
    /// ```
    pub fn objects_of_kind<'a>(
        &'a self,
        kind: &'a KindId,
    ) -> impl Iterator<Item = &'a Object> + 'a {
        self.objects.values().filter(move |o| o.kind() == kind)
    }

    /// The number of objects.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::Document::new().len(), 0);
    /// ```
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Whether the document holds no object.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::Document::new().is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// The sections of mods that are not loaded.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::Document::new().opaque_sections().count(), 0);
    /// ```
    pub fn opaque_sections(&self) -> impl Iterator<Item = &OpaqueSection> {
        self.opaque.iter()
    }

    /// The number of insert, set and remove operations applied to this document.
    ///
    /// It starts at 0 for a new or a loaded document and grows by 1 for every applied operation,
    /// undo, redo and gesture cancellation included. An edit that fails leaves it as it was. It is
    /// not part of `content()`, and a clone keeps it. A caller that caches something built from
    /// the document rebuilds it when the revision differs from the one it built from.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::Document::new().revision(), 0);
    /// ```
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What the document holds, for comparison: its objects and opaque sections.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Document;
    ///
    /// assert_eq!(Document::new().content(), Document::new().content());
    /// ```
    pub fn content(&self) -> DocumentContent<'_> {
        DocumentContent {
            objects: &self.objects,
            opaque: &self.opaque,
        }
    }

    /// A document holding loaded parts. The caller has checked that the object ids are unique and
    /// below `next_id`.
    pub(crate) fn from_parts(
        objects: Vec<Object>,
        opaque: Vec<OpaqueSection>,
        next_id: ObjectId,
    ) -> Document {
        Document {
            objects: objects.into_iter().map(|o| (o.id(), o)).collect(),
            opaque,
            next_id,
            revision: 0,
        }
    }

    /// Sets the revision back to `revision`, after a set of operations was applied and reverted.
    pub(crate) fn restore_revision(&mut self, revision: u64) {
        self.revision = revision;
    }

    /// The id the next inserted object gets.
    pub(crate) fn next_object_id(&self) -> ObjectId {
        self.next_id
    }

    /// Hands out the next id, or `None` when the ids are used up.
    pub(crate) fn allocate_id(&mut self) -> Option<ObjectId> {
        let id = self.next_id;
        self.next_id = id.next()?;
        Some(id)
    }

    /// Adds `object`. Returns false and changes nothing when its id is taken.
    pub(crate) fn insert_object(&mut self, object: Object) -> bool {
        if self.objects.contains_key(&object.id()) {
            return false;
        }
        self.objects.insert(object.id(), object);
        self.revision += 1;
        true
    }

    /// Removes the object equal to `object`. Returns false and changes nothing when the document
    /// holds no object with that id or holds a different one.
    pub(crate) fn remove_object(&mut self, object: &Object) -> bool {
        if self.objects.get(&object.id()) != Some(object) {
            return false;
        }
        self.objects.remove(&object.id());
        self.revision += 1;
        true
    }

    /// Replaces the value `from` of the parameter `name` of the object `id` with `to`. Returns
    /// false and changes nothing when the object is missing or its value is not `from`.
    pub(crate) fn swap_value(
        &mut self,
        id: ObjectId,
        name: &ParamName,
        from: &Value,
        to: &Value,
    ) -> bool {
        let Some(object) = self.objects.get_mut(&id) else {
            return false;
        };
        if object.value(name) != Some(from) {
            return false;
        }
        object.replace_value(name, to.clone());
        self.revision += 1;
        true
    }
}

/// A view of a document that compares its objects and opaque sections, and not its id counter.
///
/// Two documents with the same content can differ in the next id they hand out: undoing an insert
/// removes the object and keeps the counter.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::*;
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
/// # let note = KindId::parse("geo.note").unwrap();
/// # catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::empty() }).unwrap();
/// # let (catalog, label) = (Arc::new(catalog), Message::parse("geo.add_note").unwrap());
/// let mut editor = Editor::new(catalog);
/// editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
/// editor.undo().unwrap();
/// assert_eq!(editor.document().content(), Document::new().content());
/// ```
#[derive(Debug, PartialEq)]
pub struct DocumentContent<'a> {
    /// The objects by id.
    objects: &'a BTreeMap<ObjectId, Object>,
    /// The sections of mods that are not loaded.
    opaque: &'a [OpaqueSection],
}
