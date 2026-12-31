// SPDX-License-Identifier: GPL-3.0-only
//! The built-in mods: the features every installation has.
//!
//! A built-in mod registers through the same `Mod` interface as any other mod, so nothing here
//! can do what a third-party mod cannot.

use crate::{Mod, Registry, RegistryError};

mod delete;
mod document;
pub mod pattern;
mod scene;
mod sewing;

pub use delete::CMD_DELETE;
pub use document::{
    CMD_CLOSE, CMD_NEW, CMD_OPEN, CMD_OPEN_RECOVERED, CMD_REDO, CMD_SAVE, CMD_SAVE_AS,
    CMD_SET_PARAM, CMD_UNDO, DocumentMod, DocumentSnapshot, FORMAT_NATIVE,
};
pub use pattern::PatternMod;
pub use scene::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_DELETE_VIEW, CMD_RENAME_VIEW,
    CMD_SAVE_VIEW, CMD_TRANSFORM, CMD_UPDATE_VIEW, PANEL_OBJECTS, SceneMod,
};
pub use sewing::{
    CMD_MOVE_SEAM_END, CMD_REVERSE_SEAM, CMD_SEW, SewingMod, TOOL_FREE_SEW, TOOL_SEW,
};

/// The built-in mods, in the order they register.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_mods;
///
/// let mods = builtin_mods();
/// let namespaces: Vec<&str> = mods.iter().map(|a_mod| a_mod.namespace()).collect();
/// assert_eq!(namespaces, ["seamwright", "pattern", "sewing", "scene"]);
/// ```
pub fn builtin_mods() -> Vec<Box<dyn Mod>> {
    vec![
        Box::new(DocumentMod),
        Box::new(PatternMod),
        Box::new(SewingMod),
        Box::new(SceneMod),
    ]
}

/// The registry of the built-in mods alone.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::CommandId;
/// use seamwright_cmd::builtin::{CMD_SAVE, builtin_registry};
///
/// let registry = builtin_registry().unwrap();
/// assert!(registry.command(&CommandId::parse(CMD_SAVE).unwrap()).is_some());
/// ```
pub fn builtin_registry() -> Result<Registry, RegistryError> {
    let mods = builtin_mods();
    Registry::from_mods(mods.iter().map(|a_mod| a_mod.as_ref()))
}
