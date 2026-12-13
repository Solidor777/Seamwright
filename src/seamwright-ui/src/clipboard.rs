// SPDX-License-Identifier: GPL-3.0-only
//! The bridge between the session's pattern clipboard and the system clipboard.

use seamwright_cmd::{Action, CommandDef, Session};
use seamwright_doc::Fragment;

#[cfg(test)]
mod tests;

/// The frames a paste request waits for the toolkit's paste event, the frame that sent it
/// included. The toolkit answers in the next frame; a request that sees no event in that time
/// (the system clipboard held no text) is dropped, so a later paste is not taken for it.
const REQUEST_FRAMES: u8 = 2;

/// A command, or a tool whose command, reads the system clipboard, waiting for its text.
#[derive(Debug)]
struct WaitingPaste {
    /// The command or tool to start when the text is a pattern fragment.
    action: Action,
    /// Whether a shortcut started it.
    by_shortcut: bool,
    /// Whether a control call holds it, which a shortcut-blocking state (a text field with the
    /// focus, a prompt, the palette, a dialog) does not drop.
    by_control: bool,
    /// Whether the toolkit has been asked for the clipboard text.
    requested: bool,
    /// The frames left before the request is dropped; counted once `requested` is set.
    frames_left: u8,
}

/// Tracks which session clipboard change the system clipboard already holds, and the action that
/// reads the system clipboard and waits for the system clipboard's text.
#[derive(Debug, Default)]
pub(crate) struct SystemClipboard {
    /// The `Session::clipboard_serial` value whose fragment was last written to, or read from,
    /// the system clipboard.
    synced: u64,
    /// The action that waits for the text of the system clipboard, if any.
    waiting: Option<WaitingPaste>,
    /// Whether the system clipboard was read for the command now being started.
    checked: bool,
}

impl SystemClipboard {
    /// Writes the session's clipboard fragment as JSON text to the system clipboard through the
    /// context's copy-text output when `Session::clipboard_serial` changed since the last sync.
    pub(crate) fn publish(&mut self, session: &Session, ctx: &egui::Context) {
        let serial = session.clipboard_serial();
        if serial == self.synced {
            return;
        }
        self.synced = serial;
        if let Some(fragment) = session.clipboard() {
            ctx.copy_text(fragment.to_json());
        }
    }

    /// Whether starting `command` must first read the system clipboard: it declares
    /// `CommandDef::reads_system_clipboard` and no paste event has just been read.
    pub(crate) fn must_read(&self, command: &CommandDef) -> bool {
        !self.checked && command.reads_system_clipboard
    }

    /// Holds `action`, started by a shortcut or not, until the toolkit delivers the system
    /// clipboard's text. An action held before is replaced.
    pub(crate) fn wait_for(&mut self, action: Action, by_shortcut: bool) {
        self.waiting = Some(WaitingPaste {
            action,
            by_shortcut,
            by_control: false,
            requested: false,
            frames_left: REQUEST_FRAMES,
        });
    }

    /// Holds `action` for a control call until the toolkit delivers the system clipboard's text.
    /// The call itself takes the text from the frame's input and starts the action; the shell never
    /// starts it. An action held before is replaced.
    pub(crate) fn wait_for_control(&mut self, action: Action) {
        self.waiting = Some(WaitingPaste {
            action,
            by_shortcut: false,
            by_control: true,
            requested: false,
            frames_left: REQUEST_FRAMES,
        });
    }

    /// Drops the action a person's start holds, as a frame in which a text field, a prompt, the
    /// palette or a dialog takes the keys does. An action a control call holds stays.
    pub(crate) fn drop_person_wait(&mut self) {
        if self
            .waiting
            .as_ref()
            .is_some_and(|waiting| !waiting.by_control)
        {
            self.waiting = None;
        }
    }

    /// Whether an action waits for the system clipboard's text.
    pub(crate) fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Takes the held action, if any, and whether a shortcut started it.
    pub(crate) fn take_waiting(&mut self) -> Option<(Action, bool)> {
        self.waiting
            .take()
            .map(|waiting| (waiting.action, waiting.by_shortcut))
    }

    /// Sets whether a command started now has had the system clipboard read for it.
    pub(crate) fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    /// Asks the toolkit for the system clipboard's text when a command waits for it and has
    /// not asked yet, and drops the command when no text arrived within `REQUEST_FRAMES`. Run once
    /// at the end of each frame.
    pub(crate) fn request(&mut self, ctx: &egui::Context) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        if !waiting.requested {
            waiting.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            return;
        }
        waiting.frames_left -= 1;
        if waiting.frames_left == 0 {
            self.waiting = None;
        }
    }

    /// Reads pasted system clipboard `text` as a pattern fragment. A fragment becomes the session
    /// clipboard and the call returns true; any other text changes nothing and returns false, so
    /// an earlier in-app copy never stands in for the user's text.
    pub(crate) fn accept(&mut self, session: &mut Session, text: &str) -> bool {
        let catalog = session.registry().catalog().clone();
        let Ok(fragment) = Fragment::from_json(text, &catalog) else {
            return false;
        };
        session.set_clipboard(fragment);
        self.synced = session.clipboard_serial();
        true
    }
}
