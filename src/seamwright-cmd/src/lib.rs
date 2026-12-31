// SPDX-License-Identifier: GPL-3.0-only
//! The registries: commands, tools, parameter schemas, keymaps, panels and file formats, and the
//! interface a mod registers through.
//!
//! Every built-in feature registers through the same interface a mod uses. Among the workspace
//! crates this crate may depend only on `seamwright-geom` and `seamwright-doc`.

mod autosave;
pub mod builtin;
mod command;
pub mod control;
mod delete;
#[cfg(test)]
mod fixtures;
mod format;
mod ids;
mod keymap;
mod keys;
mod panel;
mod prof;
pub mod recovery;
mod registry;
mod retire;
mod selection;
mod session;
mod tool;
mod writer;

pub use autosave::write_numbered_autosave;
pub use command::{
    AfterEditFn, CheckKind, CheckedFn, CommandContext, CommandDef, CommandError, CommandStatus,
    EnabledFn, InterfaceSettings, PendingEditFn, PromptField, PromptFn, PromptLayout, RunFn,
    StartFn, SuggestFn,
};
pub use delete::{DeleteFn, DeletePromptFn, DeleteRule};
pub use format::{FormatDef, FormatDirection, ReadFn, WriteFn};
pub use ids::{CommandId, FormatId, PanelId, ToolId};
pub use keymap::{Action, Keymap, KeymapConflict};
pub use keys::{Key, KeyChord, KeyParseError, Modifiers, Platform};
pub use panel::{DockSide, PanelBuildFn, PanelContent, PanelDef, PanelItem};
pub use recovery::{
    CrashedRun, RECOVERY_FORMAT_TAG, RECOVERY_FORMAT_VERSION, RecoveredDocument, RecoveryCopies,
    RecoveryError, RecoveryStore,
};
pub use registry::{MessageDef, Mod, Registrar, Registry, RegistryBuilder, RegistryError};
pub use retire::recycle;
pub use selection::Selection;
pub use session::{DocumentHandle, OpenDocument, Session};
pub use tool::{
    FinishesWithoutClickFn, PickKind, PointerInput, Preview, PreviewShape, Prompt, Tool, ToolDef,
    ToolError, ToolFactory, ToolInput, ToolProgress, ToolStep, ToolView,
};
pub use writer::BackgroundWriter;
