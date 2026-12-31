// SPDX-License-Identifier: GPL-3.0-only
//! The session: the open documents, which of them is active, and running commands on it.
//!
//! Code outside this crate changes a document only by running a command, so every change is
//! recorded for undo.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use seamwright_doc::view::ViewState;
use seamwright_doc::{Editor, Fragment, GestureId, LoadWarning, Message, ObjectId, ParamValues};

use crate::tool::ActiveTool;
use crate::{
    Action, CheckKind, CommandContext, CommandDef, CommandError, CommandId, CommandStatus, Keymap,
    KeymapConflict, PanelContent, PanelId, PendingEditFn, Platform, PointerInput, Preview, Prompt,
    Registry, Selection, ToolError, ToolId, ToolInput, ToolProgress, ToolStep, ToolView,
};

#[cfg(test)]
mod tests;

/// Names one open document of a session.
///
/// Handles come from a counter that never moves back, so the handle of a closed document is
/// never given to another.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{RegistryBuilder, Session};
///
/// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
/// let first = session.add_document(session.new_editor(), None, Vec::new());
/// let second = session.add_document(session.new_editor(), None, Vec::new());
/// assert!(first < second);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentHandle(u64);

impl DocumentHandle {
    /// The handle's number. Numbers grow with each document a session adds and are never
    /// reused within that session.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let first = session.add_document(session.new_editor(), None, Vec::new());
    /// let second = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(first.raw() < second.raw());
    /// ```
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// One open document: its editor, the file it is saved in, what its load reported, and its
/// selection.
///
/// # Examples
///
/// ```
/// use std::path::{Path, PathBuf};
/// use std::sync::Arc;
///
/// use seamwright_cmd::{RegistryBuilder, Session};
///
/// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
/// let path = PathBuf::from("coat.seamwright");
/// let handle = session.add_document(session.new_editor(), Some(path), Vec::new());
/// let open = session.document(handle).unwrap();
/// assert_eq!(open.path(), Some(Path::new("coat.seamwright")));
/// ```
#[derive(Clone)]
pub struct OpenDocument {
    /// The document and its undo history.
    editor: Editor,
    /// The file the document is saved in, if it has one.
    path: Option<PathBuf>,
    /// What the load that produced the document reported.
    load_warnings: Vec<LoadWarning>,
    /// The selected objects. Every id names an object of the document. Not part of the undo
    /// history.
    selection: Selection,
    /// The cameras and display mode. Not part of the undo history and never marks the document
    /// modified.
    view_state: ViewState,
    /// The named view applied last. It names an object of the document and is not saved.
    applied_view: Option<ObjectId>,
    /// Work written as its own undo step before the next edit, undo, save or close. Not saved.
    pending_edit: Option<PendingEditFn>,
}

impl fmt::Debug for OpenDocument {
    /// Prints the fields; the pending edit shows as present or absent because a closure has no
    /// text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenDocument")
            .field("editor", &self.editor)
            .field("path", &self.path)
            .field("load_warnings", &self.load_warnings)
            .field("selection", &self.selection)
            .field("view_state", &self.view_state)
            .field("applied_view", &self.applied_view)
            .field("pending_edit", &self.pending_edit.is_some())
            .finish()
    }
}

impl OpenDocument {
    /// Whether the document holds a pending edit.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(!session.active_document().unwrap().has_pending_edit());
    /// ```
    pub fn has_pending_edit(&self) -> bool {
        self.pending_edit.is_some()
    }

    /// A handle on the pending edit, if any.
    pub(crate) fn pending_edit(&self) -> Option<PendingEditFn> {
        self.pending_edit.clone()
    }

    /// The named view that was applied last, or `None` when none was or its object is gone.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert_eq!(session.active_document().unwrap().applied_view(), None);
    /// ```
    pub fn applied_view(&self) -> Option<ObjectId> {
        self.applied_view
    }

    /// The cameras and display mode of the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_doc::view::ViewState;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert_eq!(session.active_document().unwrap().view_state(), &ViewState::new());
    /// ```
    pub fn view_state(&self) -> &ViewState {
        &self.view_state
    }

    /// The selected objects of the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.active_document().unwrap().selection().is_empty());
    /// ```
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Drops from the selection and from the applied view every id the document has no object
    /// for.
    fn prune(&mut self) {
        let document = self.editor.document();
        self.selection.retain(|id| document.object(id).is_some());
        if self
            .applied_view
            .is_some_and(|id| document.object(id).is_none())
        {
            self.applied_view = None;
        }
    }

    /// The document and its undo history.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.active_document().unwrap().editor().document().is_empty());
    /// ```
    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// The file the document is saved in, if it has one.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.active_document().unwrap().path().is_none());
    /// ```
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// What the load that produced the document reported.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.active_document().unwrap().load_warnings().is_empty());
    /// ```
    pub fn load_warnings(&self) -> &[LoadWarning] {
        &self.load_warnings
    }

    /// The editor, for changes. Crate-private so that code outside the crate edits a document
    /// only through a command.
    pub(crate) fn editor_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }

    /// Sets the file the document is saved in.
    pub(crate) fn set_path(&mut self, path: PathBuf) {
        self.path = Some(path);
    }
}

/// The open documents of one running application, over one registry.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{RegistryBuilder, Session};
///
/// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
/// assert!(session.active().is_none());
/// let handle = session.add_document(session.new_editor(), None, Vec::new());
/// assert_eq!(session.active(), Some(handle));
/// ```
#[derive(Debug)]
pub struct Session {
    /// What the loaded mods contribute.
    registry: Arc<Registry>,
    /// The open documents, by handle.
    documents: BTreeMap<DocumentHandle, OpenDocument>,
    /// The document commands act on.
    active: Option<DocumentHandle>,
    /// The number of the next handle. It only grows.
    next_handle: u64,
    /// The running tool, if there is one.
    tool: Option<ActiveTool>,
    /// The key bindings, for the platform the program runs on.
    keymap: Keymap,
    /// The default shortcuts that lost their chord to an earlier registration.
    keymap_conflicts: Vec<KeymapConflict>,
    /// The fragment the last successful copy left, shared by every document.
    clipboard: Option<Fragment>,
    /// The number of times the clipboard has been set.
    clipboard_serial: u64,
}

impl Session {
    /// A session with no open document.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.documents().count(), 0);
    /// ```
    pub fn new(registry: Arc<Registry>) -> Session {
        let (keymap, keymap_conflicts) = Keymap::from_registry(&registry, Platform::current());
        for conflict in &keymap_conflicts {
            tracing::warn!(
                chord = %conflict.chord,
                kept = ?conflict.kept,
                dropped = ?conflict.dropped,
                "two default shortcuts share a chord; the first registered keeps it"
            );
        }
        Session {
            registry,
            documents: BTreeMap::new(),
            active: None,
            next_handle: 0,
            tool: None,
            keymap,
            keymap_conflicts,
            clipboard: None,
            clipboard_serial: 0,
        }
    }

    /// The fragment the clipboard holds, if anything has been copied.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.clipboard().is_none());
    /// ```
    pub fn clipboard(&self) -> Option<&Fragment> {
        self.clipboard.as_ref()
    }

    /// Makes `fragment` the clipboard and counts the change in `clipboard_serial`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_doc::{Document, Fragment};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.set_clipboard(Fragment::extract(&Document::new(), &[]).unwrap());
    /// assert!(session.clipboard().is_some());
    /// assert_eq!(session.clipboard_serial(), 1);
    /// ```
    pub fn set_clipboard(&mut self, fragment: Fragment) {
        self.clipboard = Some(fragment);
        self.clipboard_serial += 1;
    }

    /// How many times the clipboard has been set. A caller that mirrors the clipboard elsewhere
    /// compares it with the value it saw last to know the clipboard changed.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.clipboard_serial(), 0);
    /// ```
    pub fn clipboard_serial(&self) -> u64 {
        self.clipboard_serial
    }

    /// What the loaded mods contribute.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.registry().commands().count(), 0);
    /// ```
    pub fn registry(&self) -> &Arc<Registry> {
        &self.registry
    }

    /// An editor over an empty document, with the registry's sections and kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.new_editor().document().is_empty());
    /// ```
    pub fn new_editor(&self) -> Editor {
        Editor::new(Arc::clone(self.registry.catalog()))
    }

    /// Adds a document and makes it the active one.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.document(handle).is_some());
    /// ```
    pub fn add_document(
        &mut self,
        editor: Editor,
        path: Option<PathBuf>,
        load_warnings: Vec<LoadWarning>,
    ) -> DocumentHandle {
        let handle = DocumentHandle(self.next_handle);
        self.next_handle += 1;
        let document = OpenDocument {
            editor,
            path,
            load_warnings,
            selection: Selection::new(),
            view_state: ViewState::new(),
            applied_view: None,
            pending_edit: None,
        };
        self.documents.insert(handle, document);
        self.active = Some(handle);
        handle
    }

    /// The open documents, in handle order.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// let handles: Vec<_> = session.documents().map(|(handle, _)| handle).collect();
    /// assert_eq!(handles, [handle]);
    /// ```
    pub fn documents(&self) -> impl Iterator<Item = (DocumentHandle, &OpenDocument)> {
        self.documents.iter().map(|(handle, open)| (*handle, open))
    }

    /// The open document with the handle `handle`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.document(handle).unwrap().path().is_none());
    /// ```
    pub fn document(&self, handle: DocumentHandle) -> Option<&OpenDocument> {
        self.documents.get(&handle)
    }

    /// The handle of the document commands act on.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.active().is_none());
    /// ```
    pub fn active(&self) -> Option<DocumentHandle> {
        self.active
    }

    /// Makes the document with the handle `handle` the active one. Returns false, and changes
    /// nothing, when no open document has the handle.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let first = session.add_document(session.new_editor(), None, Vec::new());
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.set_active(first));
    /// assert_eq!(session.active(), Some(first));
    /// ```
    pub fn set_active(&mut self, handle: DocumentHandle) -> bool {
        let open = self.documents.contains_key(&handle);
        if open {
            self.active = Some(handle);
        }
        open
    }

    /// The document commands act on.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.active_document().is_none());
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.active_document().is_some());
    /// ```
    pub fn active_document(&self) -> Option<&OpenDocument> {
        self.documents.get(&self.active?)
    }

    /// The document commands act on, for changes. Crate-private so that code outside the crate
    /// edits a document only through a command.
    pub(crate) fn active_document_mut(&mut self) -> Option<&mut OpenDocument> {
        self.documents.get_mut(&self.active?)
    }

    /// Removes the active document and ends a running tool, which acts on that document.
    /// Returns whether a document was active.
    ///
    /// The open document with the smallest handle above the closed one becomes active, else the
    /// one with the largest handle below it, else none.
    pub(crate) fn close_active(&mut self) -> bool {
        let Some(closed) = self.active else {
            return false;
        };
        self.documents.remove(&closed);
        self.tool = None;
        let above = self.documents.range(closed..).next();
        let below = self.documents.range(..closed).next_back();
        self.active = above.or(below).map(|(handle, _)| *handle);
        true
    }

    /// Runs the command `id` with the parameters `given`.
    ///
    /// The parameters are resolved against the command's schema first. Everything one run edits
    /// is one undo step. Runs that share a `gesture`, such as the steps of one drag, join one
    /// undo step. After the command returns, every open document's selection loses the ids of
    /// objects that document no longer holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandDef, CommandError, CommandId, Mod, Registrar, Registry, RegistryError, Session};
    /// use seamwright_doc::ParamValues;
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let undo = CommandId::parse("notes.undo").unwrap();
    ///         registrar.command(CommandDef::new(undo, "Undo", |context, _params| {
    ///             context.active_editor_mut()?.undo()?;
    ///             Ok(())
    ///         }))
    ///     }
    /// }
    ///
    /// let mut session = Session::new(Arc::new(Registry::from_mods([&Notes as &dyn Mod]).unwrap()));
    /// let undo = CommandId::parse("notes.undo").unwrap();
    /// let none = ParamValues::new();
    /// assert_eq!(session.run(&undo, &none, None), Err(CommandError::NoActiveDocument));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert_eq!(session.run(&undo, &none, None), Ok(()));
    /// ```
    pub fn run(
        &mut self,
        id: &CommandId,
        given: &ParamValues,
        gesture: Option<GestureId>,
    ) -> Result<(), CommandError> {
        seamwright_prof::scope!(crate::prof::CMD, "command");
        let command = self
            .registry
            .command(id)
            .ok_or_else(|| CommandError::UnknownCommand(id.clone()))?;
        if !(command.enabled)(self) {
            return Err(CommandError::Disabled(id.clone()));
        }
        let params = command
            .params
            .resolve(given)
            .map_err(CommandError::Params)?;
        let run = Arc::clone(&command.run);
        let mut context = CommandContext::new(self, id, gesture);
        let result = run(&mut context, &params);
        let selection = context.take_selection();
        let clipboard = context.take_clipboard();
        let view_state = context.take_view_state();
        let applied_view = context.take_applied_view();
        let pending_edit = context.take_pending_edit();
        if let (Ok(()), Some(fragment)) = (&result, clipboard) {
            self.set_clipboard(fragment);
        }
        if let (Ok(()), Some(selection), Some(active)) = (&result, selection, self.active)
            && let Some(open) = self.documents.get_mut(&active)
        {
            open.selection = selection;
        }
        if let (Ok(()), Some(state), Some(active)) = (&result, view_state, self.active)
            && let Some(open) = self.documents.get_mut(&active)
        {
            open.view_state = state;
        }
        if let (Ok(()), Some(view), Some(active)) = (&result, applied_view, self.active)
            && let Some(open) = self.documents.get_mut(&active)
        {
            open.applied_view = view;
        }
        if let (Ok(()), Some(edit), Some(active)) = (&result, pending_edit, self.active)
            && let Some(open) = self.documents.get_mut(&active)
        {
            open.pending_edit = edit;
        }
        // A run can remove objects, by an edit or by undo and redo, whether it succeeds or not.
        for open in self.documents.values_mut() {
            open.prune();
        }
        result
    }

    /// Cancels the gesture `gesture` on the active document: when the newest undo step was
    /// recorded under it, that step is reverted and dropped with no redo step, and the selection
    /// loses the ids of objects that no longer exist. Returns whether a step was cancelled. False
    /// with no active document, and when the editor reports the history cannot be reverted.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_doc::GestureId;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(!session.cancel_gesture(GestureId::fresh()));
    /// ```
    pub fn cancel_gesture(&mut self, gesture: GestureId) -> bool {
        let Some(open) = self.active_document_mut() else {
            return false;
        };
        let cancelled = open.editor_mut().cancel_gesture(gesture);
        open.prune();
        cancelled.unwrap_or_else(|error| {
            tracing::warn!(%error, "cancelling a gesture failed");
            false
        })
    }

    /// Replaces the selection of the document `document` with the ids of `selection` that name
    /// an object of that document, in order. Returns false, and changes nothing, when no open
    /// document has the handle. Records no undo step.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Selection, Session};
    /// use seamwright_doc::ObjectId;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// let absent = Selection::from_ids([ObjectId::from_raw(7).unwrap()]);
    /// assert!(session.set_selection(handle, absent));
    /// assert!(session.document(handle).unwrap().selection().is_empty());
    /// ```
    pub fn set_selection(&mut self, document: DocumentHandle, selection: Selection) -> bool {
        let Some(open) = self.documents.get_mut(&document) else {
            return false;
        };
        open.selection = selection;
        open.prune();
        true
    }

    /// Sets the pending edit of the document `document`, or clears it with `None`. Records no undo
    /// step. Returns false for a handle no open document has.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(session.set_pending_edit(handle, Some(Arc::new(|_editor, _gesture| Ok(())))));
    /// assert!(session.document(handle).unwrap().has_pending_edit());
    /// assert!(session.set_pending_edit(handle, None));
    /// assert!(!session.document(handle).unwrap().has_pending_edit());
    /// ```
    pub fn set_pending_edit(
        &mut self,
        document: DocumentHandle,
        edit: Option<PendingEditFn>,
    ) -> bool {
        let Some(open) = self.documents.get_mut(&document) else {
            return false;
        };
        open.pending_edit = edit;
        true
    }

    /// Replaces the view state of the document `document`. Returns false, and changes nothing,
    /// when no open document has the handle. Records no undo step and does not mark the document
    /// modified.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    /// use seamwright_doc::view::{DisplayMode, ViewState};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// let mut state = ViewState::new();
    /// state.set_display(DisplayMode::Wireframe);
    /// assert!(session.set_view_state(handle, state.clone()));
    /// assert_eq!(session.document(handle).unwrap().view_state(), &state);
    /// ```
    pub fn set_view_state(&mut self, document: DocumentHandle, state: ViewState) -> bool {
        let Some(open) = self.documents.get_mut(&document) else {
            return false;
        };
        open.view_state = state;
        true
    }

    /// Marks the state `position` of the document `document`, as `Editor::position` returned
    /// it, as the saved one, so a document edited since then stays modified. Returns false when no
    /// open document has the handle.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::builtin_registry;
    ///
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// let handle = session.add_document(session.new_editor(), None, Vec::new());
    /// let position = session.document(handle).unwrap().editor().position();
    /// assert!(session.mark_saved_at(handle, position));
    /// ```
    pub fn mark_saved_at(&mut self, document: DocumentHandle, position: u64) -> bool {
        let Some(open) = self.documents.get_mut(&document) else {
            return false;
        };
        open.editor.mark_saved_at(position);
        true
    }

    /// Whether the command `id` can run now. False for an id that is not registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandId, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(!session.is_enabled(&CommandId::parse("notes.clear").unwrap()));
    /// ```
    pub fn is_enabled(&self, id: &CommandId) -> bool {
        self.registry
            .command(id)
            .is_some_and(|command| (command.enabled)(self))
    }

    /// The kind of check the command `id` carries and whether it is on now, or `None` for an id
    /// that is not registered or a command without a check. The check function runs on each call.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandId, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.check_state(&CommandId::parse("notes.clear").unwrap()), None);
    /// ```
    pub fn check_state(&self, id: &CommandId) -> Option<(CheckKind, bool)> {
        let (kind, checked) = self.registry.command(id)?.checked.as_ref()?;
        Some((*kind, checked(self)))
    }

    /// The message that says why the command `id` cannot run now: `Some` only while it is
    /// disabled and declares a reason.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandId, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.disabled_reason(&CommandId::parse("notes.clear").unwrap()).is_none());
    /// ```
    pub fn disabled_reason(&self, id: &CommandId) -> Option<Message> {
        let command = self.registry.command(id)?;
        if (command.enabled)(self) {
            return None;
        }
        let specific = command
            .reason_when
            .as_ref()
            .filter(|(when, _)| when(self))
            .map(|(_, reason)| reason);
        specific
            .or(command.disabled_reason.as_ref())
            .cloned()
            .map(Message::new)
    }

    /// What a menu or palette shows for every command, in registration order.
    ///
    /// The shortcut is the command's default one while the keymap still binds it to the
    /// command, else the smallest chord bound to the command, else none.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.command_statuses().is_empty());
    /// ```
    pub fn command_statuses(&self) -> Vec<CommandStatus> {
        let status = |command: &CommandDef| {
            let action = Action::Command(command.id.clone());
            let default = command
                .default_shortcut
                .map(|chord| chord.normalized(self.keymap.platform()))
                .filter(|chord| {
                    let limit = self.keymap.limit_of(&action);
                    self.keymap.lookup(chord, limit) == Some(&action)
                });
            CommandStatus {
                id: command.id.clone(),
                label: command.label.clone(),
                shortcut: default.or_else(|| self.keymap.chords_for(&action).first().copied()),
                enabled: (command.enabled)(self),
            }
        };
        self.registry.commands().map(status).collect()
    }

    /// The key bindings.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{Platform, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.keymap().platform(), Platform::current());
    /// ```
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The key bindings, for changes.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{Action, CommandId, KeyChord, RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// let chord = KeyChord::parse("Mod+S").unwrap();
    /// session.keymap_mut().bind(chord, save.clone());
    /// assert_eq!(session.keymap().lookup(&chord, None), Some(&save));
    /// ```
    pub fn keymap_mut(&mut self) -> &mut Keymap {
        &mut self.keymap
    }

    /// The default shortcuts that lost their chord to an earlier registration when the session
    /// was made.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.keymap_conflicts().is_empty());
    /// ```
    pub fn keymap_conflicts(&self) -> &[KeymapConflict] {
        &self.keymap_conflicts
    }

    /// What the panel `id` shows now. `None` for an id that is not registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{PanelId, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.panel_content(&PanelId::parse("notes.list").unwrap()).is_none());
    /// ```
    pub fn panel_content(&self, id: &PanelId) -> Option<PanelContent> {
        Some((self.registry.panel(id)?.build)(self))
    }

    /// Starts the tool `id` with the options `given`, in place of any running tool.
    ///
    /// The options are resolved against the tool's schema first. A tool needs an active
    /// document.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session, ToolError, ToolId};
    /// use seamwright_doc::ParamValues;
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let stamp = ToolId::parse("marks.stamp").unwrap();
    /// let none = ParamValues::new();
    /// assert_eq!(session.start_tool(&stamp, &none), Err(ToolError::NoActiveDocument));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert_eq!(session.start_tool(&stamp, &none), Err(ToolError::UnknownTool(stamp)));
    /// ```
    pub fn start_tool(&mut self, id: &ToolId, given: &ParamValues) -> Result<(), ToolError> {
        if self.active.is_none() {
            return Err(ToolError::NoActiveDocument);
        }
        let tool = self
            .registry
            .tool(id)
            .ok_or_else(|| ToolError::UnknownTool(id.clone()))?;
        let options = tool.options.resolve(given).map_err(ToolError::Options)?;
        self.tool = Some(ActiveTool {
            id: id.clone(),
            command: tool.command.clone(),
            tool: (tool.create)(&options),
        });
        Ok(())
    }

    /// The id of the running tool.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.active_tool().is_none());
    /// ```
    pub fn active_tool(&self) -> Option<&ToolId> {
        self.tool.as_ref().map(|active| &active.id)
    }

    /// What the running tool asks for now. `None` when no tool is running.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(session.tool_prompt().is_none());
    /// ```
    pub fn tool_prompt(&self) -> Option<Prompt> {
        Some(self.tool.as_ref()?.tool.prompt())
    }

    /// What the running tool would create if the gesture `pointer` ended now. `None` when no tool
    /// is running or no document is active. A cursor with no button held is
    /// `PointerInput::click` at the cursor, with the modifier keys held.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use glam::DVec2;
    /// use seamwright_cmd::{PointerInput, RegistryBuilder, Session};
    ///
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// let cursor = PointerInput::click(DVec2::new(10.0, 20.0), 0.5);
    /// assert!(session.tool_preview(&cursor).is_none());
    /// ```
    pub fn tool_preview(&self, pointer: &PointerInput) -> Option<Preview> {
        let open = self.active_document()?;
        let view = ToolView::new(open.editor().document(), open.selection());
        Some(self.tool.as_ref()?.tool.preview(&view, pointer))
    }

    /// Gives the running tool one piece of input.
    ///
    /// Input of a kind the tool's prompt does not take is refused with `UnexpectedInput`, and
    /// the tool keeps its state. When the tool finishes, it ends and its command runs as one
    /// undo step; if the command fails, the tool has still ended. An error from the tool itself
    /// leaves it running.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session, ToolError, ToolInput};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert_eq!(session.tool_input(ToolInput::Confirm), Err(ToolError::NoActiveTool));
    /// ```
    pub fn tool_input(&mut self, input: ToolInput) -> Result<ToolProgress, ToolError> {
        let mut active = self.tool.take().ok_or(ToolError::NoActiveTool)?;
        let step = match self.active_document() {
            None => Err(ToolError::NoActiveDocument),
            Some(open) => {
                let document = open.editor().document();
                if active.tool.prompt().accepts(&input, document) {
                    active
                        .tool
                        .input(&ToolView::new(document, open.selection()), input)
                } else {
                    Err(ToolError::UnexpectedInput)
                }
            }
        };
        match step {
            Ok(ToolStep::Finish(params)) => self
                .run(&active.command, &params, None)
                .map(|()| ToolProgress::Finished)
                .map_err(ToolError::Command),
            Ok(ToolStep::Continue) => {
                self.tool = Some(active);
                Ok(ToolProgress::Continue)
            }
            Err(error) => {
                self.tool = Some(active);
                Err(error)
            }
        }
    }

    /// Ends the running tool without running its command. Returns whether a tool was running.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{RegistryBuilder, Session};
    ///
    /// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(!session.cancel_tool());
    /// ```
    pub fn cancel_tool(&mut self) -> bool {
        self.tool.take().is_some()
    }
}
