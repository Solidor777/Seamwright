// SPDX-License-Identifier: GPL-3.0-only
//! The built-in mods: the features every installation has.
//!
//! A built-in mod registers through the same `Mod` interface as any other mod, so nothing here
//! can do what a third-party mod cannot.

use crate::{Mod, Registry, RegistryError};

use pattern::PatternMod;

mod delete;
mod document;
pub mod pattern;

pub use delete::CMD_DELETE;
pub use document::{
    CMD_CLOSE, CMD_NEW, CMD_OPEN, CMD_OPEN_RECOVERED, CMD_REDO, CMD_SAVE, CMD_SAVE_AS,
    CMD_SET_PARAM, CMD_UNDO, DocumentMod, FORMAT_NATIVE,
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
/// assert_eq!(namespaces, ["seamwright", "pattern"]);
/// ```
pub fn builtin_mods() -> Vec<Box<dyn Mod>> {
    vec![Box::new(DocumentMod), Box::new(PatternMod)]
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
