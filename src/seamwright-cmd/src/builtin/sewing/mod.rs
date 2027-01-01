// SPDX-License-Identifier: GPL-3.0-only
//! The sewing mod: the seam kind and its error messages, the commands that sew two sides,
//! reverse a seam and move an end of a side, the Sew and Free Sew tools, the delete rule of the
//! seam kind, and the after-edit rule that keeps seams in step with the pattern.

use std::sync::Arc;

use seamwright_doc::sewing::{NAMESPACE, SECTION_VERSION, SeamView, kind_schemas, migrate_section};
use seamwright_doc::{Message, ObjectId, ParamValues, QualifiedName, Transaction};

use crate::{CommandError, MessageDef, Mod, Registrar, RegistryError};

mod commands;
mod rule;
#[cfg(test)]
mod tests;
mod tools;

pub use commands::{CMD_MOVE_SEAM_END, CMD_REVERSE_SEAM, CMD_SEW};
pub use tools::{TOOL_FREE_SEW, TOOL_SEW};

/// The key of the message for a side with no length.
const MSG_NO_LENGTH: &str = "sewing.no_length";
/// The key of the message for two sides that share a stretch of a contour.
const MSG_OVERLAP: &str = "sewing.overlap";
/// The key of the message for an edit of a locked seam.
const MSG_LOCKED: &str = "sewing.locked";

/// The message key `text`, one of the constants of this module.
fn key(text: &str) -> QualifiedName {
    QualifiedName::parse(text).expect("the sewing message keys are valid names")
}

/// The refusal with the message keyed `text`.
fn refusal(text: &str) -> CommandError {
    CommandError::Failed(Message::new(key(text)))
}

/// Sets the values of the seam object `id` that differ from those of `seam`.
fn store(tx: &mut Transaction<'_>, id: ObjectId, seam: &SeamView) -> Result<(), CommandError> {
    let values: ParamValues = seam.values();
    for (name, value) in values {
        let stored = tx
            .document()
            .object(id)
            .and_then(|object| object.value(&name));
        if stored != Some(&value) {
            tx.set(id, &name, value)?;
        }
    }
    Ok(())
}

/// The built-in mod of the seam kind and the sewing commands.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::{CMD_REVERSE_SEAM, PatternMod, SewingMod};
/// use seamwright_cmd::{CommandId, Mod, Registry};
///
/// let mods: [&dyn Mod; 2] = [&PatternMod, &SewingMod];
/// let registry = Registry::from_mods(mods).unwrap();
/// let id = CommandId::parse(CMD_REVERSE_SEAM).unwrap();
/// assert_eq!(registry.command(&id).unwrap().label, "Reverse Seam");
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SewingMod;

impl Mod for SewingMod {
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, Some(Arc::new(migrate_section)))?;
        for kind in kind_schemas() {
            registrar.kind(kind)?;
        }
        for (text, english) in [
            (MSG_NO_LENGTH, "A side of the seam has no length."),
            (MSG_OVERLAP, "The two sides overlap."),
            (MSG_LOCKED, "This seam is locked."),
        ] {
            registrar.message(MessageDef::new(key(text), english))?;
        }
        commands::register(registrar)?;
        tools::register(registrar)?;
        registrar.after_edit(Arc::new(rule::keep_seams_in_step));
        Ok(())
    }
}
