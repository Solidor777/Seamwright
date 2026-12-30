// SPDX-License-Identifier: GPL-3.0-only
//! The document model, its schema, the undo log and the native file format.
//!
//! Objects refer to each other by stable id, and every edit goes through a recorded change. Among
//! the workspace crates this crate may depend only on `seamwright-geom`.

mod catalog;
pub mod cloth;
mod document;
mod editor;
mod file;
#[cfg(test)]
mod fixtures;
mod fragment;
mod history;
mod message;
mod name;
pub mod native;
mod object;
pub mod pattern;
pub mod scene;
mod schema;
pub mod sewing;
mod value;
pub mod view;

pub use catalog::{Catalog, CatalogError};
pub use document::{Document, DocumentContent, OpaqueSection};
pub use editor::{EditError, Editor, Transaction};
pub use file::{
    HistoryDiscardReason, LoadWarning, Loaded, Location, ReadError, ReadErrorKind, WriteError,
};
pub use fragment::{
    FRAGMENT_FORMAT_TAG, FRAGMENT_FORMAT_VERSION, Fragment, FragmentObject, MAX_FRAGMENT_BYTES,
};
pub use history::{DEFAULT_UNDO_LIMIT, GestureId, History};
pub use message::Message;
pub use name::{KindId, NameError, Namespace, ParamName, QualifiedName};
pub use object::{Object, ObjectId};
pub use schema::{
    ChoiceOption, KindSchema, OPTIONS_GROUP, ParamDef, ParamGroup, ParamSchema, ParamType,
    ParamValues, SchemaError, SectionMigration, SectionSchema,
};
pub use value::{Blob, Unit, Value};
