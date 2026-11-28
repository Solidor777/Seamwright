// SPDX-License-Identifier: GPL-3.0-only
//! The bridge between the session's pattern clipboard and the system clipboard.

use seamwright_cmd::Session;
use seamwright_doc::Fragment;

#[cfg(test)]
mod tests;

/// Tracks which session clipboard change the system clipboard already holds.
#[derive(Debug, Default)]
pub(crate) struct SystemClipboard {
    /// The `Session::clipboard_serial` value whose fragment was last written to, or read from,
    /// the system clipboard.
    synced: u64,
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
