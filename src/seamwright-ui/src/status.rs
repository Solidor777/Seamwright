// SPDX-License-Identifier: GPL-3.0-only
//! The status bar: the last message at the left, the remote-control state, the 3D view's reason for
//! showing no handles, the canvas text, the cloth solver in use and the active document at the
//! right.

use std::path::Path;

use seamwright_cmd::Session;

use crate::{Strings, Text, labels};

/// The title of a document saved in `path`: the file's name, or the untitled text for a document
/// with no file.
pub(crate) fn file_title(strings: &Strings, path: Option<&Path>) -> String {
    match path.and_then(Path::file_name) {
        Some(name) => name.to_string_lossy().into_owned(),
        None => strings.text(Text::DocumentUntitled).to_owned(),
    }
}

/// The text that names the active document, or `None` when no document is open.
///
/// It is the document's file name, or the untitled text for a document with no file. A
/// modified document is marked as such. With two or more documents open, the text also says
/// which of them this one is, counting from one in the order the documents were opened.
pub(crate) fn document_text(strings: &Strings, session: &Session) -> Option<String> {
    let active = session.active()?;
    let open = session.document(active)?;
    let mut title = file_title(strings, open.path());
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

/// A line of the status bar and the text of its tooltip, if it has one.
type Line<'a> = (&'a str, Option<&'a str>);

/// Draws the status bar into `ui`: the running tool's prompt, then `message`, or the ready text
/// when there is neither, and the text of the active document at the right edge. A message comes
/// with the text of its tooltip, if it has one.
///
/// `canvas` is the text about the canvas, shown left of the document text when there is one,
/// `view3d` is the text that says why the 3D view shows no handles, with its tooltip if it has
/// one, shown left of that,
/// `remote` is the remote-control text, shown left of that, and `solver` names the cloth solver
/// in use, shown left of that. `tool_prompt` draws the prompt into
/// the bar and returns whether a tool runs.
pub(crate) fn show(
    ui: &mut egui::Ui,
    strings: &Strings,
    session: &Session,
    message: Option<Line<'_>>,
    (canvas, view3d, remote, solver): (Option<&str>, Option<Line<'_>>, Option<&str>, Option<&str>),
    tool_prompt: impl FnOnce(&mut egui::Ui) -> bool,
) {
    ui.horizontal(|ui| {
        let tool_runs = tool_prompt(ui);
        match message {
            Some((message, detail)) => {
                let label = ui.label(message);
                if let Some(detail) = detail {
                    label.on_hover_text(detail);
                }
            }
            None if !tool_runs => {
                ui.label(strings.text(Text::StatusReady));
            }
            None => {}
        }
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            if let Some(document) = document_text(strings, session) {
                ui.label(document);
            }
            if let Some(canvas) = canvas {
                ui.label(canvas);
            }
            if let Some((view3d, tip)) = view3d {
                let label = labels::tipped(ui.label(view3d), tip.unwrap_or_default());
                crate::control::mark_status(&label);
            }
            if let Some(remote) = remote {
                ui.label(remote);
            }
            if let Some(solver) = solver {
                let label = ui.label(solver);
                crate::control::mark_status(&label);
            }
        });
    });
}
