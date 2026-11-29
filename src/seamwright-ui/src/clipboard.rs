// SPDX-License-Identifier: GPL-3.0-only
//! The bridge between the session's pattern clipboard and the system clipboard.

use seamwright_cmd::builtin::pattern::{CMD_MIRROR_PASTE, CMD_PASTE};
use seamwright_cmd::{CommandId, Session};
use seamwright_doc::Fragment;

#[cfg(test)]
mod tests;

/// The commands that paste the session clipboard, and so run only after the system clipboard has
/// been read.
const PASTE_COMMANDS: [&str; 2] = [CMD_PASTE, CMD_MIRROR_PASTE];

/// The frames a paste request waits for the toolkit's paste event, the frame that sent it
/// included. The toolkit answers in the next frame; a request that sees no event in that time
/// (the system clipboard held no text) is dropped, so a later paste is not taken for it.
const REQUEST_FRAMES: u8 = 2;

/// A paste command waiting for the text of the system clipboard.
#[derive(Debug)]
struct WaitingPaste {
    /// The command to run when the text is a pattern fragment.
    command: CommandId,
    /// Whether the toolkit has been asked for the clipboard text.
    requested: bool,
    /// The frames left before the request is dropped; counted once `requested` is set.
    frames_left: u8,
}

/// Tracks which session clipboard change the system clipboard already holds, and the paste command
/// that waits for the system clipboard's text.
#[derive(Debug, Default)]
pub(crate) struct SystemClipboard {
    /// The `Session::clipboard_serial` value whose fragment was last written to, or read from,
    /// the system clipboard.
    synced: u64,
    /// The paste command that waits for the text of the system clipboard, if any.
    waiting: Option<WaitingPaste>,
    /// Whether the system clipboard was read for the paste command now being started.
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

    /// Whether starting `command` must first read the system clipboard: it pastes the session
    /// clipboard and no paste event has just been read.
    pub(crate) fn must_read(&self, command: &CommandId) -> bool {
        !self.checked && PASTE_COMMANDS.contains(&command.to_string().as_str())
    }

    /// Holds `command` until the toolkit delivers the system clipboard's text. A command held
    /// before is replaced.
    pub(crate) fn wait_for(&mut self, command: CommandId) {
        self.waiting = Some(WaitingPaste {
            command,
            requested: false,
            frames_left: REQUEST_FRAMES,
        });
    }

    /// Takes the held paste command, if any.
    pub(crate) fn take_waiting(&mut self) -> Option<CommandId> {
        self.waiting.take().map(|waiting| waiting.command)
    }

    /// Sets whether a command started now has had the system clipboard read for it.
    pub(crate) fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    /// Asks the toolkit for the system clipboard's text when a paste command waits for it and has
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
