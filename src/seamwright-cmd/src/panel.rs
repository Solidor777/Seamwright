// SPDX-License-Identifier: GPL-3.0-only
//! Panels: a mod describes what a panel shows, and the interface draws it.
//!
//! A panel is data, not drawing code, so a mod needs no interface library and the engine stays
//! headless.

use std::fmt;
use std::sync::Arc;

use seamwright_doc::{Message, ObjectId};

use crate::{CommandId, PanelId, Session};

/// The part of the window a panel docks to until the user moves it.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::DockSide;
///
/// assert_ne!(DockSide::Left, DockSide::Right);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    /// The left edge.
    Left,
    /// The right edge.
    Right,
    /// The bottom edge.
    Bottom,
    /// The middle of the window, as a tab beside the other centre panels.
    Center,
}

/// One item of a panel, top to bottom.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{CommandId, PanelItem};
///
/// let button = PanelItem::CommandButton { command: CommandId::parse("notes.clear").unwrap() };
/// assert_eq!(button.clone(), button);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum PanelItem {
    /// A heading.
    Heading(Message),
    /// A line of text.
    Text(Message),
    /// The editable parameters of one object.
    Properties {
        /// The object.
        object: ObjectId,
    },
    /// A button that runs a command with its default parameters.
    CommandButton {
        /// The command.
        command: CommandId,
    },
}

/// What a panel shows now.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{PanelContent, PanelItem};
/// use seamwright_doc::Message;
///
/// let heading = PanelItem::Heading(Message::parse("notes.heading").unwrap());
/// let content = PanelContent { items: vec![heading] };
/// assert_eq!(content.items.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PanelContent {
    /// The items, top to bottom.
    pub items: Vec<PanelItem>,
}

/// Builds a panel's content from the session.
pub type PanelBuildFn = Arc<dyn Fn(&Session) -> PanelContent + Send + Sync>;

/// The definition of one panel.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{DockSide, PanelContent, PanelDef, PanelId};
///
/// let notes = PanelDef {
///     id: PanelId::parse("notes.list").unwrap(),
///     label: "Notes".into(),
///     tip: String::new(),
///     default_dock: DockSide::Right,
///     build: Arc::new(|_session| PanelContent { items: Vec::new() }),
/// };
/// assert_eq!(notes.default_dock, DockSide::Right);
/// ```
#[derive(Clone)]
pub struct PanelDef {
    /// The panel's id.
    pub id: PanelId,
    /// The panel's English text.
    pub label: String,
    /// What the panel is for, in English, for its tooltip; empty for none.
    pub tip: String,
    /// The side the panel docks to until the user moves it.
    pub default_dock: DockSide,
    /// Builds the panel's content.
    pub build: PanelBuildFn,
}

impl fmt::Debug for PanelDef {
    /// Prints the id, the label and the dock side; the builder has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PanelDef")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("default_dock", &self.default_dock)
            .finish_non_exhaustive()
    }
}
