// SPDX-License-Identifier: GPL-3.0-only
//! What reading or writing a file returns, whatever the format: located errors, load warnings and
//! the loaded document.
//!
//! Every error carries fields the interface can translate. The `Display` texts are for logs.

use std::fmt;

use crate::view::{ViewState, ViewStateError};
use crate::{
    Document, History, KindId, Message, NameError, Namespace, ObjectId, ParamName, SchemaError,
};

#[cfg(test)]
mod tests;

/// Where in a file an error is.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Location;
///
/// let at = Location { entry: Some("manifest.json".into()), pointer: None, line: Some(3), column: Some(7) };
/// assert_eq!(at.to_string(), "manifest.json:3:7");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// The container entry, or `None` for the container as a whole.
    pub entry: Option<String>,
    /// The JSON pointer (RFC 6901) of the value inside the entry.
    pub pointer: Option<String>,
    /// The 1-based line of a syntax error.
    pub line: Option<usize>,
    /// The 1-based column of a syntax error.
    pub column: Option<usize>,
}

impl Location {
    /// A read error of the kind `kind` at this place.
    pub(crate) fn error(self, kind: ReadErrorKind) -> ReadError {
        ReadError {
            location: Box::new(self),
            kind,
        }
    }

    /// The container as a whole.
    pub(crate) fn container() -> Location {
        Location {
            entry: None,
            pointer: None,
            line: None,
            column: None,
        }
    }

    /// The entry `entry` as a whole.
    pub(crate) fn entry(entry: &str) -> Location {
        Location {
            entry: Some(entry.to_owned()),
            ..Location::container()
        }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.entry.as_deref().unwrap_or("container"))?;
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(f, ":{line}:{column}")?;
        }
        if let Some(pointer) = &self.pointer {
            write!(f, " at {pointer}")?;
        }
        Ok(())
    }
}

/// A file that cannot be read, and where the fault is.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, ReadErrorKind, native};
///
/// let error = native::read(b"not a container", &Catalog::new()).unwrap_err();
/// assert!(matches!(error.kind, ReadErrorKind::NotAContainer { .. }));
/// assert_eq!(error.location.entry, None);
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{location}: {kind}")]
pub struct ReadError {
    /// Where the fault is. Boxed so a result that carries the error stays small.
    pub location: Box<Location>,
    /// What the fault is.
    pub kind: ReadErrorKind,
}

/// What is wrong with a file being read.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ReadErrorKind;
///
/// let kind = ReadErrorKind::Shape { expected: "array" };
/// assert_eq!(kind.to_string(), "expected array");
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReadErrorKind {
    /// The bytes are not a container of the format.
    #[error("not a container: {message}")]
    NotAContainer {
        /// The container library's own error text.
        message: String,
    },
    /// The container holds more entries than the limit.
    #[error("more than {limit} entries")]
    TooManyEntries {
        /// The most entries a container may hold.
        limit: usize,
    },
    /// An entry is larger than the limit.
    #[error("the entry is larger than {limit} bytes")]
    EntryTooLarge {
        /// The largest entry allowed, in bytes.
        limit: u64,
    },
    /// The entries together are larger than the limit.
    #[error("the entries together are larger than {limit} bytes")]
    TotalTooLarge {
        /// The largest total allowed, in bytes.
        limit: u64,
    },
    /// An entry the file refers to is absent.
    #[error("the entry is missing")]
    MissingEntry,
    /// The container holds an entry its manifest does not list.
    #[error("the entry is not listed in the manifest")]
    UnlistedEntry,
    /// An entry is not valid JSON.
    #[error("invalid JSON: {message}")]
    Json {
        /// The JSON library's own error text.
        message: String,
    },
    /// A JSON value has another shape than the format defines.
    #[error("expected {expected}")]
    Shape {
        /// One of `object`, `array`, `string`, `bool`, `integer`, `unsigned`, `object_id`,
        /// `number`, `value`, `point`, `point3`, `rotation`, `camera`, `display`, `projection`.
        expected: &'static str,
    },
    /// The manifest names another format.
    #[error("format tag `{found}` is not this format")]
    WrongFormatTag {
        /// The tag found.
        found: String,
    },
    /// The container's format version is not one this build reads.
    #[error("format version {found} is not supported; the newest supported is {supported}")]
    UnsupportedFormatVersion {
        /// The version found.
        found: u64,
        /// The newest version this build reads.
        supported: u32,
    },
    /// A section is stored at a newer version than the loaded mod writes.
    #[error("section version {found} is newer than the supported version {supported}")]
    NewerSectionVersion {
        /// The version found.
        found: u64,
        /// The version the loaded mod writes.
        supported: u32,
    },
    /// A section is stored at an older version and its mod supplies no migration.
    #[error("section version {found} needs a migration to version {supported}, and there is none")]
    MissingMigration {
        /// The version found.
        found: u64,
        /// The version the loaded mod writes.
        supported: u32,
    },
    /// A section's migration refused the stored data.
    #[error("the section's migration failed: {}", .message.key())]
    MigrationFailed {
        /// The migrating mod's reason, in its namespace.
        message: Message,
    },
    /// A name in the file is not a valid name.
    #[error("invalid name: {0}")]
    InvalidName(NameError),
    /// A known section holds an object of a kind its mod does not define.
    #[error("kind `{0}` is not defined")]
    UnknownKind(KindId),
    /// A section holds an object whose kind belongs to another namespace.
    #[error("kind `{kind}` does not belong to this section")]
    KindOutsideSection {
        /// The kind found.
        kind: KindId,
    },
    /// An object's values do not fit its kind's schema.
    #[error("{0}")]
    Schema(SchemaError),
    /// Two objects share an id.
    #[error("object id {0} is used twice")]
    DuplicateObject(ObjectId),
    /// Two sections share a namespace.
    #[error("section `{0}` is listed twice")]
    DuplicateSection(Namespace),
    /// A reference or a root names an object the fragment does not hold.
    #[error("object {0} is not in the fragment")]
    DanglingReference(ObjectId),
    /// An object's id is not below the file's id counter.
    #[error("object id {0} is not below the id counter")]
    IdBeyondCounter(ObjectId),
    /// An entry's name is not the one its role requires.
    #[error("the entry name must be or start with `{expected}`")]
    EntryNameMismatch {
        /// The required name, or the required start of the name.
        expected: String,
    },
    /// A blob reference names an entry outside the list it may use.
    #[error("the blob is not in the list of blobs it may refer to")]
    BlobOutsideList,
    /// The view state the file stores is not a usable one.
    #[error("bad view state: {0}")]
    BadViewState(ViewStateError),
    /// A format reader refused the file.
    #[error("malformed file: {}", .message.key())]
    Malformed {
        /// The reader's reason, in its mod's namespace.
        message: Message,
    },
}

/// Why a document cannot be written.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Namespace, WriteError};
///
/// let error = WriteError::UnknownSection(Namespace::new("geo").unwrap());
/// assert_eq!(error.to_string(), "no section is defined for namespace `geo`");
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WriteError {
    /// The document holds an object whose namespace has no section in the catalog.
    #[error("no section is defined for namespace `{0}`")]
    UnknownSection(Namespace),
    /// The document holds a namespace as an opaque section while the catalog defines it.
    #[error("namespace `{0}` is held as an opaque section and is also defined")]
    SectionConflict(Namespace),
    /// A path value is not valid Unicode, so the file cannot hold it.
    #[error("parameter `{param}` of object {object} holds a path that is not valid Unicode")]
    NonUtf8Path {
        /// The object holding the path.
        object: ObjectId,
        /// The parameter holding the path.
        param: ParamName,
    },
    /// A number or point is NaN or infinite, so the file cannot hold it.
    #[error("parameter `{param}` of object {object} holds a number that is not finite")]
    NonFiniteNumber {
        /// The object holding the number.
        object: ObjectId,
        /// The parameter holding the number.
        param: ParamName,
    },
    /// The container could not be built.
    #[error("the container could not be written: {message}")]
    Container {
        /// The container library's own error text.
        message: String,
    },
    /// A format writer cannot store the document.
    #[error("the format cannot store the document: {}", .message.key())]
    Unsupported {
        /// The writer's reason, in its mod's namespace.
        message: Message,
    },
}

/// A document read from a file, with its history and what the reader has to report.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, Document, native};
///
/// let bytes = native::write(&Document::new(), None, None, &Catalog::new()).unwrap();
/// let loaded = native::read(&bytes, &Catalog::new()).unwrap();
/// assert!(loaded.document.is_empty());
/// assert!(loaded.warnings.is_empty());
/// ```
#[derive(Debug)]
pub struct Loaded {
    /// The document.
    pub document: Document,
    /// The undo history stored with the document, or an empty one.
    pub history: History,
    /// The saved camera and display state, or `None` when the file stores none or the stored one
    /// was dropped with a warning.
    pub view_state: Option<ViewState>,
    /// What the user should know about the load.
    pub warnings: Vec<LoadWarning>,
}

/// Something a load did that the user should know about.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{LoadWarning, Namespace};
///
/// let warning = LoadWarning::OpaqueSection { namespace: Namespace::new("extra").unwrap() };
/// assert_ne!(warning, LoadWarning::HistoryDiscarded { reason: seamwright_doc::HistoryDiscardReason::Inconsistent });
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum LoadWarning {
    /// A section of a mod that is not loaded is kept unread and written back unchanged.
    OpaqueSection {
        /// The namespace of the mod that is not loaded.
        namespace: Namespace,
    },
    /// The stored undo history is dropped; the document is loaded.
    HistoryDiscarded {
        /// Why the history is dropped.
        reason: HistoryDiscardReason,
    },
    /// The stored view state is dropped; the document and its history are loaded.
    ViewStateDiscarded {
        /// The located fault.
        error: ReadError,
    },
    /// A stored cloth mesh that does not read or no longer lies on its piece is removed; the piece
    /// loads flat.
    ClothDiscarded {
        /// The removed cloth object.
        cloth: ObjectId,
    },
}

/// Why a stored undo history is dropped on load.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{HistoryDiscardReason, KindId};
///
/// let reason = HistoryDiscardReason::ForeignKind { kind: KindId::parse("extra.tag").unwrap() };
/// assert_ne!(reason, HistoryDiscardReason::Inconsistent);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum HistoryDiscardReason {
    /// An operation touches a kind outside the namespaces of the loaded mods.
    ForeignKind {
        /// The first such kind.
        kind: KindId,
    },
    /// A section is migrated on load, so stored operations no longer fit its objects.
    SectionMigrated {
        /// The first migrated namespace.
        namespace: Namespace,
    },
    /// The history entry is not valid JSON or has another shape than the format defines, or a
    /// stored insert or remove object breaks the schema of its kind.
    Unreadable {
        /// The located fault.
        error: ReadError,
    },
    /// The history does not apply to the loaded document.
    Inconsistent,
}
