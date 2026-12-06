// SPDX-License-Identifier: GPL-3.0-only
//! File formats: a mod registers how files with given extensions are read and written.

use std::fmt;
use std::sync::Arc;

use seamwright_doc::view::ViewState;
use seamwright_doc::{Catalog, Document, History, Loaded, ReadError, WriteError};

use crate::FormatId;

/// Reads a file's bytes into a document.
pub type ReadFn = Arc<dyn Fn(&[u8], &Catalog) -> Result<Loaded, ReadError> + Send + Sync>;

/// Writes a document, its undo history and its view state if the format keeps them, into a file's
/// bytes. A format that keeps no view state ignores the argument.
pub type WriteFn = Arc<
    dyn Fn(&Document, Option<&History>, Option<&ViewState>, &Catalog) -> Result<Vec<u8>, WriteError>
        + Send
        + Sync,
>;

/// Whether a file is being read or written.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::FormatDirection;
///
/// assert_ne!(FormatDirection::Read, FormatDirection::Write);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatDirection {
    /// A file is opened or imported.
    Read,
    /// A file is saved or exported.
    Write,
}

/// The definition of one file format.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{FormatDef, FormatId};
/// use seamwright_doc::native;
///
/// let format = FormatDef {
///     id: FormatId::parse("notes.archive").unwrap(),
///     label: "Notes archive".into(),
///     extensions: vec!["notes".into()],
///     reader: Some(Arc::new(native::read)),
///     writer: None,
/// };
/// assert!(format.writer.is_none());
/// ```
#[derive(Clone)]
pub struct FormatDef {
    /// The format's id.
    pub id: FormatId,
    /// The format's English text.
    pub label: String,
    /// The file extensions of the format, without the dot, in lowercase ASCII letters and
    /// digits.
    pub extensions: Vec<String>,
    /// Reads the format, if it can be read.
    pub reader: Option<ReadFn>,
    /// Writes the format, if it can be written.
    pub writer: Option<WriteFn>,
}

impl FormatDef {
    /// Why this definition cannot be registered, if it cannot: one of `no_extensions`,
    /// `invalid_extension`, `no_codec`.
    pub(crate) fn fault(&self) -> Option<&'static str> {
        let valid = |extension: &String| {
            let mut bytes = extension.bytes();
            !extension.is_empty() && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        };
        if self.extensions.is_empty() {
            Some("no_extensions")
        } else if !self.extensions.iter().all(valid) {
            Some("invalid_extension")
        } else if self.reader.is_none() && self.writer.is_none() {
            Some("no_codec")
        } else {
            None
        }
    }

    /// Whether the format handles files with the lowercase extension `extension` in the
    /// direction `direction`.
    pub(crate) fn handles(&self, extension: &str, direction: FormatDirection) -> bool {
        let codec = match direction {
            FormatDirection::Read => self.reader.is_some(),
            FormatDirection::Write => self.writer.is_some(),
        };
        codec && self.extensions.iter().any(|listed| listed == extension)
    }
}

impl fmt::Debug for FormatDef {
    /// Prints the id, the label, the extensions and which codecs are present; the codecs have
    /// no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormatDef")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("extensions", &self.extensions)
            .field("reader", &self.reader.is_some())
            .field("writer", &self.writer.is_some())
            .finish()
    }
}
