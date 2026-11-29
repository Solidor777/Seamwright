// SPDX-License-Identifier: GPL-3.0-only
//! The pattern mod: the pattern kinds, their error messages, the commands that create pieces and
//! add internal shapes, lines and holes to them, the commands that edit their points, the commands
//! that move, rotate, scale and flip objects, copy and paste pieces and internal shapes, delete
//! objects with their dependents, add and move guides, and the tools that draw pieces.
//!
//! Every creation and internal-shape command builds its geometry through [`ops`] and ends with
//! [`ops::check_pieces`], so a piece that would be left unusable refuses the command and records
//! no undo step. The transform commands do the same on every piece they touch. The selection
//! commands, `pattern.unlock` and the other lock commands change only the selection or the
//! `locked` flag and do not call it.

use seamwright_doc::QualifiedName;
use seamwright_doc::pattern::{ERROR_KEYS, NAMESPACE, PatternError, SECTION_VERSION, kind_schemas};

use crate::{KeyChord, MessageDef, Mod, Registrar, RegistryError};

mod clipboard;
mod create;
mod curves;
mod delete;
#[cfg(test)]
mod exit;
#[cfg(test)]
mod fixtures;
mod guides;
mod internals;
mod lock;
pub mod ops;
mod points;
mod select;
mod tools;
mod transform;

/// The default shortcut with the chord text `text`.
fn chord(text: &str) -> KeyChord {
    KeyChord::parse(text).expect("the shortcuts of this module are chord text")
}

pub use clipboard::{CMD_COPY, CMD_MIRROR_PASTE, CMD_PASTE};
pub use create::{
    CMD_CREATE_CIRCLE, CMD_CREATE_ELLIPSE, CMD_CREATE_FREEHAND, CMD_CREATE_POLYGON,
    CMD_CREATE_RECTANGLE, CMD_CREATE_SPIRAL,
};
pub use curves::{CMD_BEND_SEGMENT, CMD_REDUCE_POINTS, CMD_SCALE_CURVATURE, CMD_SMOOTH_CORNER};
pub use delete::CMD_DELETE;
pub use guides::{
    CMD_ADD_GUIDE, CMD_ADD_GUIDE_ALONG_SEGMENT, CMD_ADD_GUIDE_THROUGH_POINTS,
    CMD_DELETE_ALL_GUIDES, CMD_FLIP_GUIDE, CMD_MOVE_GUIDE, CMD_OFFSET_GUIDES,
};
pub use internals::{
    CMD_ADD_INTERNAL_CIRCLE, CMD_ADD_INTERNAL_ELLIPSE, CMD_ADD_INTERNAL_POLYGON,
    CMD_ADD_INTERNAL_RECTANGLE, CMD_ADD_PERPENDICULAR_LINE, CMD_SET_CONTOUR_ROLE,
};
pub use lock::CMD_UNLOCK;
pub use points::{
    CMD_ADD_CURVE_POINT, CMD_ADD_POINT, CMD_ADD_POINT_AT_INTERSECTION, CMD_CONVERT_POINT,
    CMD_CURVE_TO_CURVE_POINTS, CMD_SET_HANDLE, CMD_SPLIT_SEGMENT, CMD_STRAIGHTEN_SEGMENT,
};
pub use select::{
    CMD_INVERT_SELECTION, CMD_LOCK, CMD_LOCK_ALL, CMD_LOCK_SELECTION, CMD_SELECT_ALL_PIECES,
    CMD_SELECT_SAME, CMD_UNLOCK_ALL,
};
pub use tools::{
    TOOL_ELLIPSE, TOOL_FREEHAND, TOOL_INTERNAL_ELLIPSE, TOOL_INTERNAL_POLYGON,
    TOOL_INTERNAL_RECTANGLE, TOOL_PASTE_HERE, TOOL_PERPENDICULAR_LINE, TOOL_POLYGON,
    TOOL_RECTANGLE, TOOL_ROUND_CORNER,
};
pub use transform::{CMD_ALIGN, CMD_DISTRIBUTE, CMD_FLIP, CMD_MOVE, CMD_ROTATE, CMD_SCALE};

/// The built-in mod of the pattern kinds and the pattern commands.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::{CMD_CREATE_RECTANGLE, PatternMod};
/// use seamwright_cmd::{CommandId, Mod, Registry};
///
/// let registry = Registry::from_mods([&PatternMod as &dyn Mod]).unwrap();
/// let id = CommandId::parse(CMD_CREATE_RECTANGLE).unwrap();
/// assert_eq!(registry.command(&id).unwrap().label, "New Rectangle Piece…");
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct PatternMod;

impl Mod for PatternMod {
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, None)?;
        for kind in kind_schemas() {
            registrar.kind(kind)?;
        }
        for key in ERROR_KEYS {
            let qualified = QualifiedName::parse(&format!("{NAMESPACE}.{key}"))
                .expect("the pattern error keys are valid names");
            let english =
                PatternError::english(key).expect("every pattern error key has an English text");
            registrar.message(MessageDef::new(qualified, english))?;
        }
        clipboard::register(registrar)?;
        create::register(registrar)?;
        curves::register(registrar)?;
        delete::register(registrar)?;
        guides::register(registrar)?;
        internals::register(registrar)?;
        lock::register(registrar)?;
        points::register(registrar)?;
        select::register(registrar)?;
        tools::register(registrar)?;
        transform::register(registrar)
    }
}
