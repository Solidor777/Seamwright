// SPDX-License-Identifier: GPL-3.0-only
//! The recovery store: copies of modified documents that outlive a crash.
//!
//! Each run of the program owns one slot folder under the store's root and holds an exclusive
//! lock on a file in it for as long as it runs. A slot whose lock can be taken and whose
//! manifest still says `running` with documents listed belongs to a run that crashed. A slot
//! whose lock cannot be taken belongs to a run that is still alive, so it is skipped: that is
//! what tells a crash apart from a second running copy of the program.
//!
//! A slot holds the lock file, the manifest `recovery.json`, and one native-format copy per
//! modified document. Files the store no longer needs go to the recycle bin.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use seamwright_doc::native::FILE_EXTENSION;
use seamwright_doc::view::ViewState;
use seamwright_doc::{Editor, WriteError};
use serde_json::{Value as Json, json};

use crate::builtin::FORMAT_NATIVE;
use crate::retire::{recycle, write_replacing};
use crate::{FormatId, Session, WriteFn};

#[cfg(test)]
mod tests;

/// The `format` tag of a slot's manifest.
pub const RECOVERY_FORMAT_TAG: &str = "seamwright-recovery";
/// The manifest layout version this build reads and writes.
pub const RECOVERY_FORMAT_VERSION: u32 = 1;

/// The name of the file in a slot that the owning run keeps locked.
const LOCK_FILE: &str = "lock";
/// The name of a slot's manifest.
const MANIFEST_FILE: &str = "recovery.json";
/// What the name of a slot folder starts with; a decimal number follows.
const SLOT_PREFIX: &str = "slot-";
/// What the name of a document copy starts with; the document handle's number follows.
const COPY_PREFIX: &str = "doc-";
/// The largest manifest read, in bytes. A larger file is treated as unreadable.
const MANIFEST_LIMIT: u64 = 1 << 20;

/// Why the recovery store could not do its work.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::recovery::RecoveryError;
///
/// let error = RecoveryError::NoNativeFormat;
/// assert_eq!(error.to_string(), "no native file format is registered");
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RecoveryError {
    /// The operating system refused a file operation.
    #[error("file operation on `{}` failed: {message}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The operating system's own error text.
        message: String,
    },
    /// A document could not be written in the native format.
    #[error("cannot write `{}`: {error}", .path.display())]
    Write {
        /// The copy that was being written.
        path: PathBuf,
        /// The fault.
        error: WriteError,
    },
    /// The session's registry has no native format with a writer.
    #[error("no native file format is registered")]
    NoNativeFormat,
}

/// An operating system refusal of a file operation on `path`.
fn io_error(path: &Path, error: &io::Error) -> RecoveryError {
    RecoveryError::Io {
        path: path.to_owned(),
        message: error.to_string(),
    }
}

/// One document a crashed run left a copy of.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
///
/// use seamwright_cmd::recovery::RecoveredDocument;
///
/// let never_saved = RecoveredDocument { file: PathBuf::from("doc-0.seamwright"), original: None };
/// assert_eq!(never_saved.clone(), never_saved);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveredDocument {
    /// The copy, in the native format with its undo history.
    pub file: PathBuf,
    /// The file the document was saved in, or `None` for a document that never was saved.
    pub original: Option<PathBuf>,
}

/// What a slot's manifest says its run is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// The run is alive, or it crashed.
    Running,
    /// The run ended in order.
    Closed,
    /// The run crashed and the user has answered what to do with its copies.
    Resolved,
}

impl State {
    /// The text of the state in a manifest.
    fn token(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Closed => "closed",
            State::Resolved => "resolved",
        }
    }

    /// The state with the manifest text `token`.
    fn parse(token: &str) -> Option<State> {
        [State::Running, State::Closed, State::Resolved]
            .into_iter()
            .find(|state| state.token() == token)
    }
}

/// One document line of a manifest.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// The name of the copy inside the slot.
    file: String,
    /// The file the document was saved in, if it was.
    original: Option<PathBuf>,
}

/// What a readable manifest holds.
#[derive(Debug)]
struct Manifest {
    /// What the slot's run is doing.
    state: State,
    /// The copies the slot holds.
    documents: Vec<Entry>,
}

/// The name of the copy of the document whose handle has the number `raw`.
fn copy_name(raw: u64) -> String {
    format!("{COPY_PREFIX}{raw}.{FILE_EXTENSION}")
}

/// Whether `name` is the name `copy_name` gives some document. A manifest line with any other
/// name is refused, so a manifest cannot point the store at a file outside its slot.
fn is_copy_name(name: &str) -> bool {
    let number = name
        .strip_prefix(COPY_PREFIX)
        .and_then(|rest| rest.strip_suffix(FILE_EXTENSION))
        .and_then(|rest| rest.strip_suffix('.'));
    number.is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// The document line `json` of a manifest, or `None` when it does not have the layout.
fn parse_entry(json: &Json) -> Option<Entry> {
    let object = json.as_object().filter(|object| object.len() == 2)?;
    let file = object.get("file")?.as_str()?;
    let original = match object.get("original")? {
        Json::Null => None,
        Json::String(path) => Some(PathBuf::from(path)),
        _ => return None,
    };
    is_copy_name(file).then(|| Entry {
        file: file.to_owned(),
        original,
    })
}

/// The manifest in `bytes`, or `None` when the bytes are not a manifest of the layout and
/// version this build reads.
fn parse_manifest(bytes: &[u8]) -> Option<Manifest> {
    let json: Json = serde_json::from_slice(bytes).ok()?;
    let object = json.as_object().filter(|object| object.len() == 4)?;
    if object.get("format")?.as_str()? != RECOVERY_FORMAT_TAG {
        return None;
    }
    if object.get("version")?.as_u64()? != u64::from(RECOVERY_FORMAT_VERSION) {
        return None;
    }
    let state = State::parse(object.get("state")?.as_str()?)?;
    let documents = object.get("documents")?.as_array()?;
    Some(Manifest {
        state,
        documents: documents.iter().map(parse_entry).collect::<Option<_>>()?,
    })
}

/// The manifest of the slot folder `dir`, or `None` when it is missing, too large or not a
/// manifest this build reads.
fn read_manifest(dir: &Path) -> Option<Manifest> {
    let file = File::open(dir.join(MANIFEST_FILE)).ok()?;
    let mut bytes = Vec::new();
    file.take(MANIFEST_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    let within_limit = u64::try_from(bytes.len()).is_ok_and(|len| len <= MANIFEST_LIMIT);
    within_limit.then(|| parse_manifest(&bytes)).flatten()
}

/// The bytes of a manifest with the state `state` and the document lines `entries`.
fn manifest_bytes(state: State, entries: &[Entry]) -> Vec<u8> {
    let line = |entry: &Entry| {
        let original = entry.original.as_deref().and_then(|path| {
            let text = path.to_str();
            if text.is_none() {
                tracing::warn!(
                    path = %path.display(),
                    "a document's file path is not Unicode text; its recovery copy records no path"
                );
            }
            text
        });
        json!({ "file": entry.file, "original": original })
    };
    let manifest = json!({
        "format": RECOVERY_FORMAT_TAG,
        "version": RECOVERY_FORMAT_VERSION,
        "state": state.token(),
        "documents": entries.iter().map(line).collect::<Vec<_>>(),
    });
    manifest.to_string().into_bytes()
}

/// The name of the slot folder with the number `n`.
fn slot_name(n: u64) -> String {
    format!("{SLOT_PREFIX}{n}")
}

/// The numbers of the slot folders under `root`, ascending.
fn slot_numbers(root: &Path) -> Result<Vec<u64>, RecoveryError> {
    let fault = |error: io::Error| io_error(root, &error);
    let mut numbers = Vec::new();
    for entry in fs::read_dir(root).map_err(fault)? {
        let entry = entry.map_err(fault)?;
        let name = entry.file_name();
        let number = name
            .to_str()
            .and_then(|name| name.strip_prefix(SLOT_PREFIX))
            .and_then(|digits| {
                digits
                    .parse::<u64>()
                    .ok()
                    .filter(|n| n.to_string() == digits)
            });
        if let Some(n) = number.filter(|_| entry.path().is_dir()) {
            numbers.push(n);
        }
    }
    numbers.sort_unstable();
    Ok(numbers)
}

/// A slot folder this process holds the lock of. Dropping it releases the lock.
#[derive(Debug)]
struct Slot {
    /// The slot folder.
    dir: PathBuf,
    /// The open lock file. The lock lasts as long as this handle.
    lock: File,
}

impl Slot {
    /// Takes the lock of the slot folder `dir`, creating its lock file if needed. `None` when
    /// another holder has the lock.
    fn take(dir: PathBuf) -> io::Result<Option<Slot>> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(LOCK_FILE))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Slot { dir, lock })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Makes and locks a new slot folder under `root`, numbered one above `highest`, or zero
    /// when there is no slot. A number another process takes first is skipped.
    fn create(root: &Path, highest: Option<u64>) -> Result<Slot, RecoveryError> {
        let mut n = highest.map_or(0, |highest| highest.wrapping_add(1));
        loop {
            let dir = root.join(slot_name(n));
            n = n.wrapping_add(1);
            match fs::create_dir(&dir) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(io_error(&dir, &error)),
            }
            let taken = Slot::take(dir.clone()).map_err(|error| io_error(&dir, &error))?;
            if let Some(slot) = taken {
                return Ok(slot);
            }
        }
    }

    /// Writes `bytes` to the file `name` of the slot by way of `<name>.tmp`, so a failure
    /// leaves the file as it was.
    fn replace(&self, name: &str, bytes: &[u8]) -> Result<(), RecoveryError> {
        let path = self.dir.join(name);
        let temporary = self.dir.join(format!("{name}.tmp"));
        write_replacing(&path, &temporary, bytes).map_err(|error| io_error(&path, &error))
    }

    /// Writes the slot's manifest with the state `state` and the document lines `entries`.
    fn write_manifest(&self, state: State, entries: &[Entry]) -> Result<(), RecoveryError> {
        self.replace(MANIFEST_FILE, &manifest_bytes(state, entries))
    }

    /// Moves every entry of the slot whose name passes `retire` to the recycle bin.
    fn retire_where(&self, retire: impl Fn(&str) -> bool) -> Result<(), RecoveryError> {
        let fault = |error: io::Error| io_error(&self.dir, &error);
        for entry in fs::read_dir(&self.dir).map_err(fault)? {
            let entry = entry.map_err(fault)?;
            if retire(&entry.file_name().to_string_lossy()) {
                recycle(&entry.path());
            }
        }
        Ok(())
    }

    /// Releases the lock.
    fn release(self) -> Result<(), RecoveryError> {
        self.lock
            .unlock()
            .map_err(|error| io_error(&self.dir.join(LOCK_FILE), &error))
    }
}

/// The copies a run that crashed left behind, held so that no other process offers them.
///
/// Dropping the value without resolving it keeps the copies, and a later run offers them
/// again.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use seamwright_cmd::recovery::RecoveryStore;
///
/// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
/// let root = temp.join(format!("seamwright-cmd-doc-{}-crashed", std::process::id()));
/// let slot = root.join("slot-0");
/// std::fs::create_dir_all(&slot).unwrap();
/// std::fs::write(slot.join("doc-0.seamwright"), b"").unwrap();
/// let manifest = r#"{"format":"seamwright-recovery","version":1,"state":"running",
///     "documents":[{"file":"doc-0.seamwright","original":null}]}"#;
/// std::fs::write(slot.join("recovery.json"), manifest).unwrap();
///
/// let (store, crashed) = RecoveryStore::open(&root).unwrap();
/// assert_eq!(crashed.len(), 1);
/// store.close().unwrap();
/// # drop(crashed);
/// # seamwright_cmd::recycle(&root);
/// ```
#[derive(Debug)]
pub struct CrashedRun {
    /// The crashed run's slot.
    slot: Slot,
    /// The document lines of the slot's manifest.
    entries: Vec<Entry>,
    /// The documents, with the full paths of their copies.
    documents: Vec<RecoveredDocument>,
}

impl CrashedRun {
    /// The crashed run of `slot`, whose manifest lists `entries`.
    fn new(slot: Slot, entries: Vec<Entry>) -> CrashedRun {
        let document = |entry: &Entry| RecoveredDocument {
            file: slot.dir.join(&entry.file),
            original: entry.original.clone(),
        };
        CrashedRun {
            documents: entries.iter().map(document).collect(),
            slot,
            entries,
        }
    }

    /// The documents the run left copies of, in the order its manifest lists them.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-documents", std::process::id()));
    /// let slot = root.join("slot-0");
    /// std::fs::create_dir_all(&slot).unwrap();
    /// std::fs::write(slot.join("doc-0.seamwright"), b"").unwrap();
    /// let manifest = r#"{"format":"seamwright-recovery","version":1,"state":"running",
    ///     "documents":[{"file":"doc-0.seamwright","original":null}]}"#;
    /// std::fs::write(slot.join("recovery.json"), manifest).unwrap();
    ///
    /// let (store, crashed) = RecoveryStore::open(&root).unwrap();
    /// let documents = crashed[0].documents();
    /// assert_eq!(documents[0].file, slot.join("doc-0.seamwright"));
    /// assert_eq!(documents[0].original, None);
    /// store.close().unwrap();
    /// # drop(crashed);
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn documents(&self) -> &[RecoveredDocument] {
        &self.documents
    }

    /// Records that the user has answered what to do with the copies, then moves the copies to
    /// the recycle bin. No later run offers them.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-resolve", std::process::id()));
    /// let slot = root.join("slot-0");
    /// std::fs::create_dir_all(&slot).unwrap();
    /// std::fs::write(slot.join("doc-0.seamwright"), b"").unwrap();
    /// let manifest = r#"{"format":"seamwright-recovery","version":1,"state":"running",
    ///     "documents":[{"file":"doc-0.seamwright","original":null}]}"#;
    /// std::fs::write(slot.join("recovery.json"), manifest).unwrap();
    ///
    /// let (store, mut crashed) = RecoveryStore::open(&root).unwrap();
    /// crashed.remove(0).resolve().unwrap();
    /// store.close().unwrap();
    /// let (store, crashed) = RecoveryStore::open(&root).unwrap();
    /// assert!(crashed.is_empty());
    /// store.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn resolve(self) -> Result<(), RecoveryError> {
        self.slot.write_manifest(State::Resolved, &self.entries)?;
        self.slot.retire_where(is_copy_name)?;
        self.slot.release()
    }
}

/// One modified document as `RecoveryCopies` holds it.
struct DocumentCopy {
    /// The number of the document's handle, which names its copy.
    number: u64,
    /// The file the document is saved in, if it was.
    original: Option<PathBuf>,
    /// The document, its history and its catalog as they were.
    editor: Editor,
    /// The view as it was.
    view_state: ViewState,
}

/// The modified documents of a session as they are now, which another thread can write to a
/// recovery store while the session goes on editing.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::Session;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::recovery::RecoveryCopies;
///
/// let session = Session::new(Arc::new(builtin_registry().unwrap()));
/// assert!(RecoveryCopies::of(&session).is_ok());
/// ```
pub struct RecoveryCopies {
    /// The documents, in the session's order.
    copies: Vec<DocumentCopy>,
    /// The writer of the native format.
    writer: WriteFn,
}

impl RecoveryCopies {
    /// The modified documents of `session`.
    ///
    /// # Errors
    ///
    /// Fails when the session's registry has no native format with a writer.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::recovery::RecoveryCopies;
    ///
    /// let session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// assert!(RecoveryCopies::of(&session).is_ok());
    /// ```
    pub fn of(session: &Session) -> Result<RecoveryCopies, RecoveryError> {
        let writer = FormatId::parse(FORMAT_NATIVE)
            .ok()
            .and_then(|id| session.registry().format(&id))
            .and_then(|format| format.writer.clone())
            .ok_or(RecoveryError::NoNativeFormat)?;
        let copies = session
            .documents()
            .filter(|(_, open)| open.editor().is_modified())
            .map(|(handle, open)| DocumentCopy {
                number: handle.raw(),
                original: open.path().map(Path::to_owned),
                editor: open.editor().clone(),
                view_state: open.view_state().clone(),
            })
            .collect();
        Ok(RecoveryCopies { copies, writer })
    }
}

/// This run's slot of the recovery store.
///
/// Dropping the store without closing it writes nothing, which is what a crash leaves behind:
/// the next run offers the copies the manifest lists.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use seamwright_cmd::recovery::RecoveryStore;
///
/// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
/// let root = temp.join(format!("seamwright-cmd-doc-{}-store", std::process::id()));
/// let (store, crashed) = RecoveryStore::open(&root).unwrap();
/// assert!(crashed.is_empty());
/// store.close().unwrap();
/// # seamwright_cmd::recycle(&root);
/// ```
#[derive(Debug)]
pub struct RecoveryStore {
    /// This run's slot.
    slot: Slot,
    /// The document lines of the manifest as last written.
    listed: Vec<Entry>,
}

impl RecoveryStore {
    /// Takes a slot under `root` for this run and returns it with the runs that crashed.
    ///
    /// `root` is created if needed. A slot another process holds is skipped. A slot whose
    /// manifest cannot be read as this build's layout is left as it is. The slot of a run that
    /// closed, or of a crashed run the user has answered, is reused, and what it still holds
    /// besides its lock and manifest goes to the recycle bin.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-open", std::process::id()));
    /// let (first, _) = RecoveryStore::open(&root).unwrap();
    /// let (second, crashed) = RecoveryStore::open(&root).unwrap();
    /// assert!(crashed.is_empty());
    /// assert_ne!(first.slot_dir(), second.slot_dir());
    /// first.close().unwrap();
    /// second.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn open(root: &Path) -> Result<(RecoveryStore, Vec<CrashedRun>), RecoveryError> {
        fs::create_dir_all(root).map_err(|error| io_error(root, &error))?;
        let numbers = slot_numbers(root)?;
        let mut crashed = Vec::new();
        let mut reusable: Option<Slot> = None;
        for &n in &numbers {
            let dir = root.join(slot_name(n));
            let slot = match Slot::take(dir.clone()) {
                Ok(Some(slot)) => slot,
                Ok(None) => continue,
                Err(error) => {
                    tracing::warn!(
                        path = %dir.display(),
                        %error,
                        "a recovery slot could not be locked and is left alone"
                    );
                    continue;
                }
            };
            match read_manifest(&slot.dir) {
                None => tracing::warn!(
                    path = %dir.display(),
                    "a recovery slot has no manifest this build reads and is left alone"
                ),
                Some(manifest) if manifest.state == State::Running => {
                    if manifest.documents.is_empty() {
                        reusable.get_or_insert(slot);
                    } else {
                        crashed.push(CrashedRun::new(slot, manifest.documents));
                    }
                }
                Some(_) => {
                    reusable.get_or_insert(slot);
                }
            }
        }
        let slot = match reusable {
            Some(slot) => {
                slot.retire_where(|name| name != LOCK_FILE && name != MANIFEST_FILE)?;
                slot
            }
            None => Slot::create(root, numbers.last().copied())?,
        };
        slot.write_manifest(State::Running, &[])?;
        let store = RecoveryStore {
            slot,
            listed: Vec::new(),
        };
        Ok((store, crashed))
    }

    /// This run's slot folder.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-slot", std::process::id()));
    /// let (store, _) = RecoveryStore::open(&root).unwrap();
    /// assert!(store.slot_dir().starts_with(&root));
    /// assert!(store.slot_dir().join("recovery.json").is_file());
    /// store.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn slot_dir(&self) -> &Path {
        &self.slot.dir
    }

    /// Writes a copy of every modified document of `session`, with its undo history, and
    /// returns how many it wrote.
    ///
    /// The manifest is replaced only after every copy is written, so an error leaves the
    /// earlier manifest in force. The copy of a document that is no longer open or no longer
    /// modified goes to the recycle bin.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-write", std::process::id()));
    /// let (mut store, _) = RecoveryStore::open(&root).unwrap();
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// assert_eq!(store.write_modified(&session), Ok(0));
    /// store.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn write_modified(&mut self, session: &Session) -> Result<usize, RecoveryError> {
        self.write(&RecoveryCopies::of(session)?)
    }

    /// Writes a copy of every document `copies` holds, with its undo history, and returns how
    /// many it wrote.
    ///
    /// The manifest is replaced only after every copy is written, so an error leaves the
    /// earlier manifest in force. The copy of a document that `copies` does not hold goes to
    /// the recycle bin.
    ///
    /// # Errors
    ///
    /// Fails when a document cannot be written or the file system refuses.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::recovery::{RecoveryCopies, RecoveryStore};
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-copies", std::process::id()));
    /// let (mut store, _) = RecoveryStore::open(&root).unwrap();
    /// let session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// let copies = RecoveryCopies::of(&session).unwrap();
    /// assert_eq!(store.write(&copies), Ok(0));
    /// store.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn write(&mut self, copies: &RecoveryCopies) -> Result<usize, RecoveryError> {
        let mut listed = Vec::new();
        for copy in &copies.copies {
            let file = copy_name(copy.number);
            let written = (copies.writer)(
                copy.editor.document(),
                Some(copy.editor.history()),
                Some(&copy.view_state),
                copy.editor.catalog(),
            );
            let bytes = written.map_err(|error| RecoveryError::Write {
                path: self.slot.dir.join(&file),
                error,
            })?;
            self.slot.replace(&file, &bytes)?;
            listed.push(Entry {
                file,
                original: copy.original.clone(),
            });
        }
        self.slot.write_manifest(State::Running, &listed)?;
        self.listed = listed;
        let listed = &self.listed;
        self.slot.retire_where(|name| {
            is_copy_name(name) && !listed.iter().any(|entry| entry.file == name)
        })?;
        Ok(self.listed.len())
    }

    /// Records that the run ended in order, so no later run offers its copies, and releases
    /// the slot.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::recovery::RecoveryStore;
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// let root = temp.join(format!("seamwright-cmd-doc-{}-close", std::process::id()));
    /// let (store, _) = RecoveryStore::open(&root).unwrap();
    /// let slot = store.slot_dir().to_path_buf();
    /// store.close().unwrap();
    /// let (store, _) = RecoveryStore::open(&root).unwrap();
    /// assert_eq!(store.slot_dir(), slot);
    /// store.close().unwrap();
    /// # seamwright_cmd::recycle(&root);
    /// ```
    pub fn close(self) -> Result<(), RecoveryError> {
        self.slot.write_manifest(State::Closed, &self.listed)?;
        self.slot.release()
    }
}
