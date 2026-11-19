// SPDX-License-Identifier: GPL-3.0-only
//! The status bar: the last message at the left, the active document at the right.

use seamwright_cmd::Session;

use crate::{Strings, Text};

/// The text that names the active document, or `None` when no document is open.
///
/// It is the document's file name, or the untitled text for a document with no file. A
/// modified document is marked as such. With two or more documents open, the text also says
/// which of them this one is, counting from one in the order the documents were opened.
pub(crate) fn document_text(strings: &Strings, session: &Session) -> Option<String> {
    let active = session.active()?;
    let open = session.document(active)?;
    let file_name = open.path().and_then(|path| path.file_name());
    let mut title = match file_name {
        Some(name) => name.to_string_lossy().into_owned(),
        None => strings.text(Text::DocumentUntitled).to_owned(),
    };
    if open.editor().is_modified() {
        title = strings.format(Text::DocumentModified, &[("title", &title)]);
    }
    let count = session.documents().count();
    if count < 2 {
        return Some(title);
    }
    let before = session
        .documents()
        .take_while(|(handle, _)| *handle != active);
    let index = (before.count() + 1).to_string();
    let args = [
        ("title", title.as_str()),
        ("index", index.as_str()),
        ("count", &count.to_string()),
    ];
    Some(strings.format(Text::StatusDocumentIndex, &args))
}

/// Draws the status bar into `ui`: `message`, or the ready text when there is none, and the
/// text of the active document at the right edge.
pub(crate) fn show(ui: &mut egui::Ui, strings: &Strings, session: &Session, message: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(message.unwrap_or_else(|| strings.text(Text::StatusReady)));
        if let Some(document) = document_text(strings, session) {
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| ui.label(document));
        }
    });
}
