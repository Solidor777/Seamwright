// SPDX-License-Identifier: GPL-3.0-only
//! The undo history: recorded operations grouped into undo steps.
//!
//! Each step stores the operations that produced it, with the value each one replaces and the
//! value it stores. Undo applies them backwards and redo forwards, and each operation first checks
//! that the document is in the state it expects, so a history that does not fit its document is
//! refused and cannot corrupt it.

use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Document, EditError, Message, Object, ObjectId, ParamName, Value};

/// The number of undo steps a new history keeps.
pub const DEFAULT_UNDO_LIMIT: usize = 256;

/// Marks edits that belong to one continuous user action, such as one drag.
///
/// Edits made with the same gesture, with nothing recorded between them, form one undo step.
///
/// # Examples
///
/// ```
/// use seamwright_doc::GestureId;
///
/// assert_ne!(GestureId::fresh(), GestureId::fresh());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureId(u64);

impl GestureId {
    /// A gesture id that no other call in this process returns.
    ///
    /// # Examples
    ///
    /// ```
    /// let drag = seamwright_doc::GestureId::fresh();
    /// assert_eq!(drag, drag);
    /// ```
    pub fn fresh() -> GestureId {
        /// The number the next gesture gets.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        GestureId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// One recorded operation on a document.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Op {
    /// Adds the object.
    Insert(Object),
    /// Removes the object.
    Remove(Object),
    /// Replaces one value of an object.
    Set {
        /// The object the value belongs to.
        id: ObjectId,
        /// The parameter the value belongs to.
        name: ParamName,
        /// The value the operation replaces.
        old: Value,
        /// The value the operation stores.
        new: Value,
    },
}

impl Op {
    /// Applies the operation. Returns false and leaves the document alone when the document is
    /// not in the state the operation starts from.
    pub(crate) fn redo(&self, document: &mut Document) -> bool {
        match self {
            Op::Insert(object) => document.insert_object(object.clone()),
            Op::Remove(object) => document.remove_object(object),
            Op::Set { id, name, old, new } => document.swap_value(*id, name, old, new),
        }
    }

    /// Reverts the operation. Returns false and leaves the document alone when the document is
    /// not in the state the operation produces.
    pub(crate) fn undo(&self, document: &mut Document) -> bool {
        match self {
            Op::Insert(object) => document.remove_object(object),
            Op::Remove(object) => document.insert_object(object.clone()),
            Op::Set { id, name, old, new } => document.swap_value(*id, name, new, old),
        }
    }
}

/// Applies `ops` in order. On the first one that does not fit, reverts the ones applied and
/// returns false, so the document ends as it started.
fn redo_all(ops: &[Op], document: &mut Document) -> bool {
    let revision = document.revision();
    for (applied, op) in ops.iter().enumerate() {
        if !op.redo(document) {
            for done in ops.iter().take(applied).rev() {
                done.undo(document);
            }
            document.restore_revision(revision);
            return false;
        }
    }
    true
}

/// Reverts `ops` from last to first. On the first one that does not fit, applies the reverted ones
/// again and returns false, so the document ends as it started.
pub(crate) fn undo_all(ops: &[Op], document: &mut Document) -> bool {
    let revision = document.revision();
    for (reverted, op) in ops.iter().rev().enumerate() {
        if !op.undo(document) {
            for done in ops.iter().rev().take(reverted).rev() {
                done.redo(document);
            }
            document.restore_revision(revision);
            return false;
        }
    }
    true
}

/// One undo step: a label and the operations it covers, in application order.
#[derive(Debug, Clone)]
pub(crate) struct HistoryEntry {
    /// The label of the first edit of the step. It is stored and never rendered here.
    label: Message,
    /// The operations, in application order.
    ops: Vec<Op>,
    /// The number of the document state this step leads to. Each recorded or merged step gets a
    /// number no other state has.
    seq: u64,
}

impl HistoryEntry {
    /// The label of the first edit of the step.
    pub(crate) fn label(&self) -> &Message {
        &self.label
    }

    /// The operations, in application order.
    pub(crate) fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// The number of operations in the step.
    #[cfg(test)]
    pub(crate) fn op_count(&self) -> usize {
        self.ops.len()
    }

    /// Adds the operations of a further edit of the same gesture.
    ///
    /// A set of a parameter the step already sets replaces that operation's stored value, so the
    /// first replaced value is kept and a long drag stays one operation per parameter. A set on an
    /// object the step inserts updates the inserted object.
    fn merge(&mut self, ops: Vec<Op>) {
        for op in ops {
            let Op::Set { id, name, old, new } = op else {
                self.ops.push(op);
                continue;
            };
            let target = self.ops.iter_mut().rev().find(|recorded| match recorded {
                Op::Set {
                    id: set_id,
                    name: set_name,
                    ..
                } => *set_id == id && *set_name == name,
                Op::Insert(object) => object.id() == id,
                Op::Remove(_) => false,
            });
            match target {
                Some(Op::Set { new: stored, .. }) => *stored = new,
                Some(Op::Insert(object)) => {
                    object.replace_value(&name, new);
                }
                _ => self.ops.push(Op::Set { id, name, old, new }),
            }
        }
    }
}

/// The undo and redo steps of one document.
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
/// assert_eq!(editor.history().undo_len(), 1);
/// assert_eq!(editor.history().undo_label(), Some(&label));
/// ```
#[derive(Debug, Clone)]
pub struct History {
    /// The steps that can be undone, oldest first.
    undo: VecDeque<HistoryEntry>,
    /// The steps that can be redone, with the next one to redo last.
    redo: Vec<HistoryEntry>,
    /// The most undo steps kept.
    limit: NonZeroUsize,
    /// The number the next recorded or merged step gets.
    next_seq: u64,
    /// The number of the state below the oldest undo step: zero in a new history, else the number
    /// of the step most recently dropped.
    base_seq: u64,
}

impl Default for History {
    fn default() -> History {
        History::new(NonZeroUsize::new(DEFAULT_UNDO_LIMIT).unwrap_or(NonZeroUsize::MIN))
    }
}

impl History {
    /// An empty history that keeps at most `limit` undo steps.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroUsize;
    ///
    /// let history = seamwright_doc::History::new(NonZeroUsize::new(8).unwrap());
    /// assert_eq!(history.limit(), 8);
    /// ```
    pub fn new(limit: NonZeroUsize) -> History {
        History {
            undo: VecDeque::new(),
            redo: Vec::new(),
            limit,
            next_seq: 1,
            base_seq: 0,
        }
    }

    /// The most undo steps kept.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{DEFAULT_UNDO_LIMIT, History};
    ///
    /// assert_eq!(History::default().limit(), DEFAULT_UNDO_LIMIT);
    /// ```
    pub fn limit(&self) -> usize {
        self.limit.get()
    }

    /// The number of steps that can be undone.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::History::default().undo_len(), 0);
    /// ```
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// The number of steps that can be redone.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::History::default().redo_len(), 0);
    /// ```
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// The label of the step undo would revert.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::History::default().undo_label().is_none());
    /// ```
    pub fn undo_label(&self) -> Option<&Message> {
        self.undo.back().map(|entry| &entry.label)
    }

    /// The label of the step redo would apply.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::History::default().redo_label().is_none());
    /// ```
    pub fn redo_label(&self) -> Option<&Message> {
        self.redo.last().map(|entry| &entry.label)
    }

    /// A history holding stored steps. `undo` is oldest first and `redo` has the next step to redo
    /// first. Undo steps beyond `limit` are dropped, oldest first.
    pub(crate) fn from_entries(
        undo: Vec<(Message, Vec<Op>)>,
        redo: Vec<(Message, Vec<Op>)>,
        limit: NonZeroUsize,
    ) -> History {
        let mut history = History::new(limit);
        for (label, ops) in undo {
            let seq = history.fresh_seq();
            history.undo.push_back(HistoryEntry { label, ops, seq });
        }
        history.trim();
        for (label, ops) in redo.into_iter().rev() {
            let seq = history.fresh_seq();
            history.redo.push(HistoryEntry { label, ops, seq });
        }
        history
    }

    /// The undo steps, oldest first.
    pub(crate) fn undo_entries(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.undo.iter()
    }

    /// The redo steps, with the next one to redo first.
    pub(crate) fn redo_entries(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.redo.iter().rev()
    }

    /// Checks that every undo step can be reverted in turn from `document`, and that every redo
    /// step can be applied in turn to it. Works on scratch copies.
    pub(crate) fn verify(&self, document: &Document) -> Result<(), EditError> {
        let mut scratch = document.clone();
        let undoable = self
            .undo
            .iter()
            .rev()
            .all(|entry| undo_all(&entry.ops, &mut scratch));
        let mut scratch = document.clone();
        let redoable = self
            .redo
            .iter()
            .rev()
            .all(|entry| redo_all(&entry.ops, &mut scratch));
        if undoable && redoable {
            Ok(())
        } else {
            Err(EditError::HistoryMismatch)
        }
    }

    /// The number of the current document state: the top undo step's, or the base state's when
    /// nothing can be undone.
    pub(crate) fn position(&self) -> u64 {
        self.undo.back().map_or(self.base_seq, |entry| entry.seq)
    }

    /// A state number no other state has.
    fn fresh_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = seq.saturating_add(1);
        seq
    }

    /// Drops the oldest undo steps beyond the limit.
    fn trim(&mut self) {
        while self.undo.len() > self.limit.get() {
            if let Some(dropped) = self.undo.pop_front() {
                self.base_seq = dropped.seq;
            }
        }
    }

    /// Sets the most undo steps kept and drops the oldest steps beyond it.
    pub(crate) fn set_limit(&mut self, limit: NonZeroUsize) {
        self.limit = limit;
        self.trim();
    }

    /// Records applied operations as a new undo step, or into the top step when `merge` is set
    /// and a step exists. Either way the redo steps are dropped.
    pub(crate) fn record(&mut self, label: &Message, ops: Vec<Op>, merge: bool) {
        let seq = self.fresh_seq();
        self.redo.clear();
        match self.undo.back_mut() {
            Some(top) if merge => {
                top.merge(ops);
                top.seq = seq;
            }
            _ => {
                self.undo.push_back(HistoryEntry {
                    label: label.clone(),
                    ops,
                    seq,
                });
                self.trim();
            }
        }
    }

    /// Reverts the top undo step on `document`. Returns whether there is a step to revert.
    ///
    /// A step that does not fit the document leaves the document unchanged, drops every undo and
    /// redo step, and returns `HistoryMismatch`.
    pub(crate) fn undo(&mut self, document: &mut Document) -> Result<bool, EditError> {
        let Some(entry) = self.undo.pop_back() else {
            return Ok(false);
        };
        if !undo_all(&entry.ops, document) {
            self.drop_all(entry.seq);
            return Err(EditError::HistoryMismatch);
        }
        self.redo.push(entry);
        Ok(true)
    }

    /// Reverts the top undo step on `document` and drops it without a redo step. Returns whether
    /// there is a step to revert. A step that does not fit the document is handled as in
    /// `undo`.
    pub(crate) fn undo_and_discard(&mut self, document: &mut Document) -> Result<bool, EditError> {
        let Some(entry) = self.undo.pop_back() else {
            return Ok(false);
        };
        if !undo_all(&entry.ops, document) {
            self.drop_all(entry.seq);
            return Err(EditError::HistoryMismatch);
        }
        Ok(true)
    }

    /// Applies the next redo step on `document`. Returns whether there is a step to apply.
    ///
    /// A step that does not fit the document leaves the document unchanged, drops every undo and
    /// redo step, and returns `HistoryMismatch`.
    pub(crate) fn redo(&mut self, document: &mut Document) -> Result<bool, EditError> {
        let Some(entry) = self.redo.pop() else {
            return Ok(false);
        };
        if !redo_all(&entry.ops, document) {
            self.drop_all(self.position());
            return Err(EditError::HistoryMismatch);
        }
        self.undo.push_back(entry);
        self.trim();
        Ok(true)
    }

    /// Drops every step. `position` is the number of the current document state; it becomes the
    /// base state, so the modified flag keeps its meaning.
    fn drop_all(&mut self, position: u64) {
        self.undo.clear();
        self.redo.clear();
        self.base_seq = position;
    }
}
