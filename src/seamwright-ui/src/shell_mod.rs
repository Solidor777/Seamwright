// SPDX-License-Identifier: GPL-3.0-only
//! The shell's own mod: the commands and panels that belong to the window, not to a document.
//!
//! A shell command cannot reach the window from its body, which gets only the session. It posts
//! a request to a bus instead, and the shell drains the bus after the command returns.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use seamwright_cmd::{
    CommandDef, CommandId, DockSide, KeyChord, Mod, PanelContent, PanelDef, PanelId, PanelItem,
    Registrar, RegistryError, Session,
};

#[cfg(test)]
mod tests;

/// The id of the command that closes the program.
pub(crate) const CMD_QUIT: &str = "shell.quit";

/// The id of the command that makes the next open document the active one.
pub(crate) const CMD_NEXT_DOCUMENT: &str = "shell.next_document";

/// The id of the command that makes the previous open document the active one.
pub(crate) const CMD_PREVIOUS_DOCUMENT: &str = "shell.previous_document";

/// The id of the panel that stands for the active document in the middle of the window.
pub(crate) const PANEL_DOCUMENT: &str = "shell.document";

/// The id of the panel that shows the parameters of the selected objects.
pub(crate) const PANEL_PROPERTIES: &str = "shell.properties";

/// Something a shell command asks the window to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShellRequest {
    /// Close the program.
    Quit,
    /// Make the next open document the active one.
    NextDocument,
    /// Make the previous open document the active one.
    PreviousDocument,
}

/// The queue of requests shell commands post and the shell drains. Copies share one queue.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShellBus(Arc<Mutex<Vec<ShellRequest>>>);

impl ShellBus {
    /// The queue. A lock poisoned by a panic elsewhere is still used: a list of requests has no
    /// state a panic can leave half changed.
    fn queue(&self) -> MutexGuard<'_, Vec<ShellRequest>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds `request` to the end of the queue.
    pub(crate) fn push(&self, request: ShellRequest) {
        self.queue().push(request);
    }

    /// Removes and returns every request, oldest first.
    pub(crate) fn drain(&self) -> Vec<ShellRequest> {
        std::mem::take(&mut *self.queue())
    }
}

/// The mod of the namespace `shell`.
#[derive(Debug)]
pub(crate) struct ShellMod {
    /// Where the commands post their requests.
    bus: ShellBus,
}

impl ShellMod {
    /// The shell mod whose commands post to `bus`.
    pub(crate) fn new(bus: ShellBus) -> ShellMod {
        ShellMod { bus }
    }

    /// The command `id` labelled `label` with the default shortcut `chord`, which posts
    /// `request`.
    fn command(&self, id: &str, label: &str, chord: &str, request: ShellRequest) -> CommandDef {
        let bus = self.bus.clone();
        let id = CommandId::parse(id).expect("the id constants of this module are qualified names");
        let chord = KeyChord::parse(chord).expect("the shortcuts of this module are chord text");
        let def = CommandDef::new(id, label, move |_context, _params| {
            bus.push(request.clone());
            Ok(())
        });
        def.with_shortcut(chord)
    }
}

/// Whether two or more documents are open, so that there is another one to go to.
fn has_other_document(session: &Session) -> bool {
    session.documents().nth(1).is_some()
}

/// One `Properties` item for each selected object of the active document.
fn properties_content(session: &Session) -> PanelContent {
    let selected = session
        .active_document()
        .map_or(&[][..], |document| document.selection().ids());
    let item = |object: &_| PanelItem::Properties { object: *object };
    PanelContent {
        items: selected.iter().map(item).collect(),
    }
}

impl Mod for ShellMod {
    fn namespace(&self) -> &str {
        "shell"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.command(self.command(CMD_QUIT, "Quit", "Mod+Q", ShellRequest::Quit))?;
        let next = self.command(
            CMD_NEXT_DOCUMENT,
            "Next Document",
            "Mod+PageDown",
            ShellRequest::NextDocument,
        );
        registrar.command(next.with_enabled(has_other_document))?;
        let previous = self.command(
            CMD_PREVIOUS_DOCUMENT,
            "Previous Document",
            "Mod+PageUp",
            ShellRequest::PreviousDocument,
        );
        registrar.command(previous.with_enabled(has_other_document))?;
        let panel_id =
            |id| PanelId::parse(id).expect("the id constants of this module are qualified names");
        registrar.panel(PanelDef {
            id: panel_id(PANEL_DOCUMENT),
            label: "Document".to_owned(),
            default_dock: DockSide::Center,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })?;
        registrar.panel(PanelDef {
            id: panel_id(PANEL_PROPERTIES),
            label: "Properties".to_owned(),
            default_dock: DockSide::Right,
            build: Arc::new(properties_content),
        })
    }
}
