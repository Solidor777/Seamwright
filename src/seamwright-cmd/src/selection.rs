// SPDX-License-Identifier: GPL-3.0-only
//! The selection: the objects of one document the user has picked to act on.
//!
//! The session holds one selection per open document, so every view of a document shows and
//! changes the same one, and a command's enabled test can read it.

use seamwright_doc::ObjectId;

#[cfg(test)]
mod tests;

/// An ordered list of distinct objects. The last one is the primary.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::Selection;
/// use seamwright_doc::ObjectId;
///
/// let (first, second) = (ObjectId::from_raw(1).unwrap(), ObjectId::from_raw(2).unwrap());
/// let selection = Selection::from_ids([first, second, first]);
/// assert_eq!(selection.ids(), &[first, second]);
/// assert_eq!(selection.primary(), Some(second));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// The selected objects, each once, in the order they were selected.
    ids: Vec<ObjectId>,
}

impl Selection {
    /// A selection of nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    ///
    /// assert!(Selection::new().is_empty());
    /// ```
    pub fn new() -> Selection {
        Selection::default()
    }

    /// A selection of `ids` in the order given. An id given more than once keeps its first
    /// place.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_doc::ObjectId;
    ///
    /// let id = ObjectId::from_raw(7).unwrap();
    /// assert_eq!(Selection::from_ids([id, id]).len(), 1);
    /// ```
    pub fn from_ids(ids: impl IntoIterator<Item = ObjectId>) -> Selection {
        let mut selection = Selection::new();
        for id in ids {
            if !selection.contains(id) {
                selection.ids.push(id);
            }
        }
        selection
    }

    /// The selected objects, in the order they were selected.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_doc::ObjectId;
    ///
    /// let id = ObjectId::from_raw(7).unwrap();
    /// assert_eq!(Selection::from_ids([id]).ids(), &[id]);
    /// ```
    pub fn ids(&self) -> &[ObjectId] {
        &self.ids
    }

    /// Whether `id` is selected.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_doc::ObjectId;
    ///
    /// let id = ObjectId::from_raw(7).unwrap();
    /// assert!(Selection::from_ids([id]).contains(id));
    /// assert!(!Selection::new().contains(id));
    /// ```
    pub fn contains(&self, id: ObjectId) -> bool {
        self.ids.contains(&id)
    }

    /// The number of selected objects.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    ///
    /// assert_eq!(Selection::new().len(), 0);
    /// ```
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether nothing is selected.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_doc::ObjectId;
    ///
    /// assert!(Selection::new().is_empty());
    /// assert!(!Selection::from_ids([ObjectId::from_raw(7).unwrap()]).is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The object selected last, which single-object actions use.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_doc::ObjectId;
    ///
    /// let (first, second) = (ObjectId::from_raw(1).unwrap(), ObjectId::from_raw(2).unwrap());
    /// assert_eq!(Selection::from_ids([first, second]).primary(), Some(second));
    /// assert_eq!(Selection::new().primary(), None);
    /// ```
    pub fn primary(&self) -> Option<ObjectId> {
        self.ids.last().copied()
    }

    /// Drops every id for which `keep` is false, keeping the order of the rest.
    pub(crate) fn retain(&mut self, keep: impl Fn(ObjectId) -> bool) {
        self.ids.retain(|id| keep(*id));
    }
}
