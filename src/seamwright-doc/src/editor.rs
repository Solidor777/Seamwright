// SPDX-License-Identifier: GPL-3.0-only
//! The editor: the one way to change a document.
//!
//! An edit runs a closure against a `Transaction`. Each operation is applied at once and recorded;
//! a failing closure is rolled back, and a successful one becomes an undo step. Because the
//! transaction records exactly what it applies, undo and redo restore the document exactly.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::sync::Arc;

use crate::history::{Op, undo_all};
use crate::{
    Catalog, Document, GestureId, History, KindId, Message, Object, ObjectId, ParamDef, ParamName,
    ParamType, ParamValues, SchemaError, Value,
};

#[cfg(test)]
mod tests;

/// Why an edit, an undo or a redo cannot be done.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::*;
/// # let (catalog, label) = (Arc::new(Catalog::new()), Message::parse("geo.add_note").unwrap());
/// let mut editor = Editor::new(catalog);
/// let missing = KindId::parse("geo.missing").unwrap();
/// let result = editor.edit(&label, None, |tx| tx.insert(&missing, ParamValues::new()));
/// assert_eq!(result, Err(EditError::UnknownKind(missing)));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditError {
    /// The catalog does not define the kind.
    #[error("kind `{0}` is not defined")]
    UnknownKind(KindId),
    /// The document holds no object with the id.
    #[error("object {0} is not in the document")]
    UnknownObject(ObjectId),
    /// A value does not fit the kind's schema.
    #[error("a value does not fit kind `{kind}`: {error}")]
    Schema {
        /// The kind whose schema refused the value.
        kind: KindId,
        /// What the schema refused.
        error: SchemaError,
    },
    /// A reference points at a missing object or at an object of a kind the parameter does not
    /// allow.
    #[error("parameter `{name}` cannot refer to object {target}")]
    RefTarget {
        /// The parameter holding the reference.
        name: ParamName,
        /// The first target that is missing or of a kind not allowed.
        target: ObjectId,
    },
    /// An undo or redo step does not fit the document. The history is dropped.
    #[error("the undo history does not match the document")]
    HistoryMismatch,
    /// The document has handed out every object id.
    #[error("the document has no object id left")]
    IdsExhausted,
}

/// A document, its undo history and the catalog its values are checked against.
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
/// editor.edit(&label, None, |tx| tx.set(id, &width, Value::mm(25.0))).unwrap();
/// assert_eq!(editor.undo(), Ok(true));
/// assert_eq!(editor.document().object(id).and_then(|o| o.value(&width)), Some(&Value::mm(10.0)));
/// ```
#[derive(Debug, Clone)]
pub struct Editor {
    /// The document being edited.
    document: Document,
    /// The undo and redo steps of `document`.
    history: History,
    /// The sections and kinds the document may hold.
    catalog: Arc<Catalog>,
    /// The gesture of the edit recorded most recently, while nothing closes it. An edit with the
    /// same gesture merges into the top undo step.
    open_gesture: Option<GestureId>,
    /// The history position of the saved state, or `None` when no state counts as saved.
    saved: Option<u64>,
}

impl Editor {
    /// An editor over an empty document.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_doc::{Catalog, Editor};
    ///
    /// let editor = Editor::new(Arc::new(Catalog::new()));
    /// assert!(editor.document().is_empty());
    /// assert!(!editor.is_modified());
    /// ```
    pub fn new(catalog: Arc<Catalog>) -> Editor {
        Editor::from_parts(Document::new(), History::default(), catalog)
    }

    /// An editor over a loaded document and its history. The loaded state counts as saved.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_doc::{Catalog, Document, Editor, History};
    ///
    /// let editor = Editor::from_parts(Document::new(), History::default(), Arc::new(Catalog::new()));
    /// assert!(!editor.is_modified());
    /// ```
    pub fn from_parts(document: Document, history: History, catalog: Arc<Catalog>) -> Editor {
        let saved = Some(history.position());
        Editor {
            document,
            history,
            catalog,
            open_gesture: None,
            saved,
        }
    }

    /// The document.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.document().len(), 0);
    /// ```
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The gesture the next edit merges into when it carries the same gesture: the gesture of the
    /// edit recorded most recently, until an undo or a redo.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.open_gesture(), None);
    /// ```
    pub fn open_gesture(&self) -> Option<GestureId> {
        self.open_gesture
    }

    /// The undo history.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.history().undo_len(), 0);
    /// ```
    pub fn history(&self) -> &History {
        &self.history
    }

    /// The catalog the document's values are checked against.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.catalog().kinds().count(), 0);
    /// ```
    pub fn catalog(&self) -> &Arc<Catalog> {
        &self.catalog
    }

    /// Runs `f` as one recorded edit and returns its result.
    ///
    /// When `f` fails, everything it did is rolled back and nothing is recorded. When it succeeds
    /// and changed something, the edit becomes an undo step labelled `label`. An edit whose
    /// `gesture` equals that of the edit recorded just before it joins that edit's undo step and
    /// keeps that step's label.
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
    /// let drag = GestureId::fresh();
    /// for width_mm in [20.0, 30.0, 40.0] {
    ///     editor.edit(&label, Some(drag), |tx| tx.set(id, &width, Value::mm(width_mm))).unwrap();
    /// }
    /// assert_eq!(editor.history().undo_len(), 2);
    /// ```
    pub fn edit<R, E>(
        &mut self,
        label: &Message,
        gesture: Option<GestureId>,
        f: impl FnOnce(&mut Transaction<'_>) -> Result<R, E>,
    ) -> Result<R, E> {
        let revision = self.document.revision();
        let mut transaction = Transaction {
            document: &mut self.document,
            catalog: &self.catalog,
            ops: Vec::new(),
        };
        let result = f(&mut transaction);
        let Transaction { document, ops, .. } = transaction;
        match result {
            Ok(value) => {
                if !ops.is_empty() {
                    let merge = gesture.is_some() && gesture == self.open_gesture;
                    self.history.record(label, ops, merge);
                    self.open_gesture = gesture;
                }
                Ok(value)
            }
            Err(error) => {
                let rolled_back = undo_all(&ops, document);
                debug_assert!(rolled_back, "operations just applied revert cleanly");
                document.restore_revision(revision);
                Err(error)
            }
        }
    }

    /// Reverts the top undo step. Returns whether there is a step to revert.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.undo(), Ok(false));
    /// ```
    pub fn undo(&mut self) -> Result<bool, EditError> {
        self.open_gesture = None;
        self.history.undo(&mut self.document)
    }

    /// Reverts the top undo step and drops it without leaving a redo step, when that step was
    /// recorded under `gesture`. Returns whether it did. When the newest edit was made under
    /// another gesture, or none, or an undo or redo came after it, nothing changes and the result
    /// is false.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// let gesture = seamwright_doc::GestureId::fresh();
    /// assert_eq!(editor.cancel_gesture(gesture), Ok(false));
    /// ```
    pub fn cancel_gesture(&mut self, gesture: GestureId) -> Result<bool, EditError> {
        if self.open_gesture != Some(gesture) {
            return Ok(false);
        }
        self.open_gesture = None;
        self.history.undo_and_discard(&mut self.document)
    }

    /// Applies the next redo step. Returns whether there is a step to apply.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.redo(), Ok(false));
    /// ```
    pub fn redo(&mut self) -> Result<bool, EditError> {
        self.open_gesture = None;
        self.history.redo(&mut self.document)
    }

    /// Whether there is a step to undo.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert!(!editor.can_undo());
    /// ```
    pub fn can_undo(&self) -> bool {
        self.history.undo_len() > 0
    }

    /// Whether there is a step to redo.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert!(!editor.can_redo());
    /// ```
    pub fn can_redo(&self) -> bool {
        self.history.redo_len() > 0
    }

    /// Sets the most undo steps kept and drops the oldest steps beyond it.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// use std::num::NonZeroUsize;
    ///
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// editor.set_undo_limit(NonZeroUsize::new(8).unwrap());
    /// assert_eq!(editor.history().limit(), 8);
    /// ```
    pub fn set_undo_limit(&mut self, limit: NonZeroUsize) {
        self.history.set_limit(limit);
    }

    /// Marks the current state as the saved one.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// editor.mark_unsaved();
    /// editor.mark_saved();
    /// assert!(!editor.is_modified());
    /// ```
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.history.position());
    }

    /// Marks every state as differing from the saved one, as when the file on disk is gone.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// editor.mark_unsaved();
    /// assert!(editor.is_modified());
    /// ```
    pub fn mark_unsaved(&mut self) {
        self.saved = None;
    }

    /// A number for the document state the history is at. It differs after every recorded
    /// edit, and returns to an earlier value when undo or redo returns to that state.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert_eq!(editor.clone().position(), editor.position());
    /// ```
    pub fn position(&self) -> u64 {
        self.history.position()
    }

    /// Records that the state numbered `position`, as `Editor::position` returned it, is the
    /// saved one, so a document edited since then stays modified.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// editor.mark_unsaved();
    /// editor.mark_saved_at(editor.position());
    /// assert!(!editor.is_modified());
    /// ```
    pub fn mark_saved_at(&mut self, position: u64) {
        self.saved = Some(position);
    }

    /// Whether the current state differs from the saved one.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let editor = seamwright_doc::Editor::new(Arc::new(seamwright_doc::Catalog::new()));
    /// assert!(!editor.is_modified());
    /// ```
    pub fn is_modified(&self) -> bool {
        self.saved != Some(self.history.position())
    }
}

/// The handle an edit closure changes the document through.
///
/// Each method checks its input against the catalog, applies the operation at once and records
/// it, so later steps of the same edit see the result.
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
/// let count = editor.edit(&label, None, |tx| {
///     tx.insert(&note, ParamValues::new())?;
///     tx.insert(&note, ParamValues::new())?;
///     Ok::<usize, EditError>(tx.document().len())
/// });
/// assert_eq!(count, Ok(2));
/// ```
#[derive(Debug)]
pub struct Transaction<'a> {
    /// The document being edited.
    document: &'a mut Document,
    /// The sections and kinds the document may hold.
    catalog: &'a Catalog,
    /// The operations applied so far, in order.
    ops: Vec<Op>,
}

impl Transaction<'_> {
    /// The document as the edit has left it so far.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # let label = Message::parse("geo.count").unwrap();
    /// let mut editor = Editor::new(Arc::new(Catalog::new()));
    /// let count = editor.edit(&label, None, |tx| Ok::<usize, EditError>(tx.document().len()));
    /// assert_eq!(count, Ok(0));
    /// ```
    pub fn document(&self) -> &Document {
        self.document
    }

    /// A copy of the document as it was when the transaction began.
    ///
    /// The copy is the current document with this transaction's recorded operations reverted,
    /// newest first.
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
    /// let before_len = editor.edit(&label, None, |tx| {
    ///     tx.insert(&note, ParamValues::new())?;
    ///     Ok::<usize, EditError>(tx.before().len())
    /// });
    /// assert_eq!(before_len, Ok(0));
    /// ```
    pub fn before(&self) -> Document {
        let mut document = self.document.clone();
        let reverted = undo_all(&self.ops, &mut document);
        debug_assert!(reverted, "recorded operations revert cleanly");
        document
    }

    /// Ids this transaction inserted, set or removed, ascending, each once.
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
    /// let (id, touched) = editor.edit(&label, None, |tx| {
    ///     let id = tx.insert(&note, ParamValues::new())?;
    ///     Ok::<_, EditError>((id, tx.touched()))
    /// }).unwrap();
    /// assert_eq!(touched, vec![id]);
    /// ```
    pub fn touched(&self) -> Vec<ObjectId> {
        let ids: BTreeSet<ObjectId> = self
            .ops
            .iter()
            .map(|op| match op {
                Op::Insert(object) | Op::Remove(object) => object.id(),
                Op::Set { id, .. } => *id,
            })
            .collect();
        ids.into_iter().collect()
    }

    /// The catalog the edit's values are checked against.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # let label = Message::parse("geo.count").unwrap();
    /// let mut editor = Editor::new(Arc::new(Catalog::new()));
    /// let kinds = editor.edit(&label, None, |tx| Ok::<usize, EditError>(tx.catalog().kinds().count()));
    /// assert_eq!(kinds, Ok(0));
    /// ```
    pub fn catalog(&self) -> &Catalog {
        self.catalog
    }

    /// Adds an object of the kind `kind` and returns its id.
    ///
    /// `values` holds the parameters to set; the rest take their defaults.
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
    /// let values = ParamValues::from([(width.clone(), Value::mm(40.0))]);
    /// let id = editor.edit(&label, None, |tx| tx.insert(&note, values)).unwrap();
    /// assert_eq!(editor.document().object(id).and_then(|o| o.value(&width)), Some(&Value::mm(40.0)));
    /// ```
    pub fn insert(&mut self, kind: &KindId, values: ParamValues) -> Result<ObjectId, EditError> {
        let schema = self
            .catalog
            .kind(kind)
            .ok_or_else(|| EditError::UnknownKind(kind.clone()))?;
        let resolved = schema
            .params
            .resolve(&values)
            .map_err(|error| EditError::Schema {
                kind: kind.clone(),
                error,
            })?;
        for def in schema.params.defs() {
            if let Some(value) = resolved.get(&def.name) {
                self.check_targets(def, value)?;
            }
        }
        let id = self.document.allocate_id().ok_or(EditError::IdsExhausted)?;
        self.apply(Op::Insert(Object::new(id, kind.clone(), resolved)));
        Ok(id)
    }

    /// Stores `value` as the parameter `name` of the object `id`.
    ///
    /// Storing the value the object already holds records nothing.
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
    /// let too_wide = editor.edit(&label, None, |tx| tx.set(id, &width, Value::mm(2000.0)));
    /// assert!(matches!(too_wide, Err(EditError::Schema { .. })));
    /// ```
    pub fn set(&mut self, id: ObjectId, name: &ParamName, value: Value) -> Result<(), EditError> {
        let object = self
            .document
            .object(id)
            .ok_or(EditError::UnknownObject(id))?;
        let kind = object.kind();
        let schema = self
            .catalog
            .kind(kind)
            .ok_or_else(|| EditError::UnknownKind(kind.clone()))?;
        let refused = |error| EditError::Schema {
            kind: kind.clone(),
            error,
        };
        let def = schema
            .params
            .get(name)
            .ok_or_else(|| refused(SchemaError::UnknownParam { name: name.clone() }))?;
        def.check(&value).map_err(refused)?;
        self.check_targets(def, &value)?;
        let old = object
            .value(name)
            .ok_or_else(|| refused(SchemaError::MissingParam { name: name.clone() }))?;
        if *old == value {
            return Ok(());
        }
        let op = Op::Set {
            id,
            name: name.clone(),
            old: old.clone(),
            new: value,
        };
        self.apply(op);
        Ok(())
    }

    /// Removes the object `id` and returns it.
    ///
    /// References that other objects hold to it are left as they are.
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
    /// let removed = editor.edit(&label, None, |tx| tx.remove(id)).unwrap();
    /// assert_eq!(removed.id(), id);
    /// assert!(editor.document().is_empty());
    /// ```
    pub fn remove(&mut self, id: ObjectId) -> Result<Object, EditError> {
        let object = self
            .document
            .object(id)
            .ok_or(EditError::UnknownObject(id))?
            .clone();
        self.apply(Op::Remove(object.clone()));
        Ok(object)
    }

    /// Applies `op` to the document and records it. The caller builds `op` from the document's
    /// current state, so it fits.
    fn apply(&mut self, op: Op) {
        let applied = op.redo(self.document);
        debug_assert!(applied, "an operation built from the current state applies");
        self.ops.push(op);
    }

    /// Checks that every object `value` refers to exists and has a kind `def` allows.
    fn check_targets(&self, def: &ParamDef, value: &Value) -> Result<(), EditError> {
        let kinds: &[KindId] = match &def.ty {
            ParamType::Ref { kinds, .. } | ParamType::RefList { kinds } => kinds,
            _ => &[],
        };
        let targets: &[ObjectId] = match value {
            Value::Ref(Some(target)) => std::slice::from_ref(target),
            Value::RefList(targets) => targets,
            _ => &[],
        };
        let allowed = |target: &ObjectId| {
            self.document
                .object(*target)
                .is_some_and(|object| kinds.is_empty() || kinds.contains(object.kind()))
        };
        match targets.iter().find(|target| !allowed(target)) {
            Some(&target) => Err(EditError::RefTarget {
                name: def.name.clone(),
                target,
            }),
            None => Ok(()),
        }
    }
}
