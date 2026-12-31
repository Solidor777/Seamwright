// SPDX-License-Identifier: GPL-3.0-only
//! Objects and their identity.
//!
//! Objects refer to each other by id and never by position, so an id stays valid when other
//! objects are inserted or removed.

use std::fmt;
use std::num::NonZeroU64;

use crate::{KindId, ParamName, ParamValues, Value};

#[cfg(test)]
mod tests;

/// The stable id of one object in a document. Zero is not an id.
///
/// # Examples
///
/// ```
/// let id = seamwright_doc::ObjectId::from_raw(7).unwrap();
/// assert_eq!(id.to_string(), "7");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(NonZeroU64);

impl ObjectId {
    /// The id a new document hands out first.
    pub(crate) const FIRST: ObjectId = ObjectId(NonZeroU64::MIN);

    /// The id after this one, or `None` when this is the largest id.
    pub(crate) fn next(self) -> Option<ObjectId> {
        self.0.checked_add(1).map(ObjectId)
    }

    /// The id with the number `raw`, or `None` for zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::ObjectId;
    ///
    /// assert_eq!(ObjectId::from_raw(0), None);
    /// assert_eq!(ObjectId::from_raw(7).map(ObjectId::raw), Some(7));
    /// ```
    pub fn from_raw(raw: u64) -> Option<ObjectId> {
        NonZeroU64::new(raw).map(ObjectId)
    }

    /// The id's number.
    ///
    /// # Examples
    ///
    /// ```
    /// let id = seamwright_doc::ObjectId::from_raw(7).unwrap();
    /// assert_eq!(id.raw(), 7);
    /// ```
    pub fn raw(self) -> u64 {
        self.0.get()
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// One object of a document: an id, a kind and a value for every parameter of the kind.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::*;
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
/// # let (note, width) = (KindId::parse("geo.note").unwrap(), ParamName::new("width").unwrap());
/// # let ty = ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 };
/// # let def = ParamDef { name: width.clone(), label: "Width".into(), tip: String::new(), ty, default: Some(Value::mm(10.0)) };
/// # catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::new(vec![def]).unwrap() }).unwrap();
/// # let (catalog, label) = (Arc::new(catalog), Message::parse("geo.add_note").unwrap());
/// let mut editor = Editor::new(catalog);
/// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
/// let object = editor.document().object(id).unwrap();
/// assert_eq!(object.kind(), &note);
/// assert_eq!(object.value(&width), Some(&Value::mm(10.0)));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// The object's id, unique in its document.
    id: ObjectId,
    /// The kind whose schema the values follow.
    kind: KindId,
    /// One value per parameter of the kind.
    values: ParamValues,
}

impl Object {
    /// An object with the given parts. The caller has resolved `values` through the kind's schema.
    pub(crate) fn new(id: ObjectId, kind: KindId, values: ParamValues) -> Object {
        Object { id, kind, values }
    }

    /// Stores `value` under `name` and returns the value it replaces.
    pub(crate) fn replace_value(&mut self, name: &ParamName, value: Value) -> Option<Value> {
        self.values.insert(name.clone(), value)
    }

    /// The object's id.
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
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
    /// assert_eq!(editor.document().object(id).map(Object::id), Some(id));
    /// ```
    pub fn id(&self) -> ObjectId {
        self.id
    }

    /// The object's kind.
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
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
    /// assert_eq!(editor.document().object(id).map(Object::kind), Some(&note));
    /// ```
    pub fn kind(&self) -> &KindId {
        &self.kind
    }

    /// Every value of the object, by parameter name.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
    /// # let (note, width) = (KindId::parse("geo.note").unwrap(), ParamName::new("width").unwrap());
    /// # let ty = ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 };
    /// # let def = ParamDef { name: width.clone(), label: "Width".into(), tip: String::new(), ty, default: Some(Value::mm(10.0)) };
    /// # catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::new(vec![def]).unwrap() }).unwrap();
    /// # let (catalog, label) = (Arc::new(catalog), Message::parse("geo.add_note").unwrap());
    /// let mut editor = Editor::new(catalog);
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
    /// assert_eq!(editor.document().object(id).map(|object| object.values().len()), Some(1));
    /// ```
    pub fn values(&self) -> &ParamValues {
        &self.values
    }

    /// The value of the parameter `name`, if the object's kind defines it.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
    /// # let (note, width) = (KindId::parse("geo.note").unwrap(), ParamName::new("width").unwrap());
    /// # let ty = ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 };
    /// # let def = ParamDef { name: width.clone(), label: "Width".into(), tip: String::new(), ty, default: Some(Value::mm(10.0)) };
    /// # catalog.add_kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::new(vec![def]).unwrap() }).unwrap();
    /// # let (catalog, label) = (Arc::new(catalog), Message::parse("geo.add_note").unwrap());
    /// let mut editor = Editor::new(catalog);
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, ParamValues::new())).unwrap();
    /// let object = editor.document().object(id).unwrap();
    /// assert_eq!(object.value(&width), Some(&Value::mm(10.0)));
    /// ```
    pub fn value(&self, name: &ParamName) -> Option<&Value> {
        self.values.get(name)
    }
}
