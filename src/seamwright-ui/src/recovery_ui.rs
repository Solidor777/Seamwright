// SPDX-License-Identifier: GPL-3.0-only
//! What the shell keeps between runs and asks when work could be lost: the recent files, the
//! documents of the last session, the recovery dialog, and the state that saves a document
//! before closing it or quitting.

use std::path::{Path, PathBuf};

use egui::Context;
use seamwright_cmd::recovery::CrashedRun;
use seamwright_cmd::{DocumentHandle, Session};
use serde_json::{Map, Value as Json};

use crate::status::file_title;
use crate::{Strings, Text, labels};

#[cfg(test)]
mod tests;

/// The most files the recent-files list holds.
pub(crate) const MAX_RECENT: usize = 10;

/// The name of the recent-files file in the data folder.
pub(crate) const RECENT_FILE: &str = "recent.json";

/// The `format` field of the recent-files file.
pub(crate) const RECENT_TAG: &str = "seamwright-recent";

/// The name of the session file in the data folder.
pub(crate) const SESSION_FILE: &str = "session.json";

/// The `format` field of the session file.
pub(crate) const SESSION_TAG: &str = "seamwright-session";

/// The name of the recovery folder in the data folder.
pub(crate) const RECOVERY_FOLDER: &str = "recovery";

/// The files opened or saved last, newest first, each once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RecentFiles {
    /// The paths, newest first. At most `MAX_RECENT`.
    paths: Vec<PathBuf>,
}

impl RecentFiles {
    /// The list of `paths`, newest first. Paths past `MAX_RECENT` are dropped.
    pub(crate) fn from_paths(mut paths: Vec<PathBuf>) -> RecentFiles {
        paths.truncate(MAX_RECENT);
        RecentFiles { paths }
    }

    /// Puts `path` first. An entry for the same path moves to the front instead of repeating,
    /// and the oldest entry drops out when the list grows past `MAX_RECENT`.
    pub(crate) fn add(&mut self, path: PathBuf) {
        self.paths.retain(|known| *known != path);
        self.paths.insert(0, path);
        self.paths.truncate(MAX_RECENT);
    }

    /// Takes `path` out of the list.
    pub(crate) fn remove(&mut self, path: &Path) {
        self.paths.retain(|known| known != path);
    }

    /// The paths, newest first.
    pub(crate) fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

/// The list of paths under `key` in a settings body.
fn path_list(body: &Map<String, Json>, key: &str) -> Result<Vec<PathBuf>, String> {
    let list = body.get(key).and_then(Json::as_array);
    let list = list.ok_or_else(|| format!("`{key}` is not a list"))?;
    let path = |item: &Json| item.as_str().map(PathBuf::from);
    let not_text = || format!("`{key}` holds a value that is not text");
    list.iter()
        .map(|item| path(item).ok_or_else(not_text))
        .collect()
}

/// The paths of `paths` that are valid Unicode text, as JSON values. A path that is not is left
/// out, because the file holds text.
fn path_values(paths: &[PathBuf]) -> Vec<Json> {
    paths
        .iter()
        .filter_map(|path| path.to_str())
        .map(Json::from)
        .collect()
}

/// The body of the recent-files file for `recent`.
pub(crate) fn recent_to_json(recent: &RecentFiles) -> Map<String, Json> {
    let mut body = Map::new();
    body.insert("paths".to_owned(), Json::Array(path_values(recent.paths())));
    body
}

/// The recent files a settings body holds.
pub(crate) fn recent_from_json(body: &Map<String, Json>) -> Result<RecentFiles, String> {
    Ok(RecentFiles::from_paths(path_list(body, "paths")?))
}

/// The documents that were open with a file when the program last wrote its session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SessionList {
    /// The files of the open documents, in the order opened.
    pub(crate) documents: Vec<PathBuf>,
    /// The position in `documents` of the active document, or `None` when the active document
    /// has no file or no document is active.
    pub(crate) active: Option<usize>,
}

impl SessionList {
    /// The files of the documents of `session` that have one, and which of them is active.
    /// A file whose path is not valid Unicode text is left out.
    pub(crate) fn of(session: &Session) -> SessionList {
        let active = session.active();
        let mut list = SessionList::default();
        for (handle, open) in session.documents() {
            let Some(path) = open.path().filter(|path| path.to_str().is_some()) else {
                continue;
            };
            if Some(handle) == active {
                list.active = Some(list.documents.len());
            }
            list.documents.push(path.to_path_buf());
        }
        list
    }
}

/// The body of the session file for `list`.
pub(crate) fn session_to_json(list: &SessionList) -> Map<String, Json> {
    let mut body = Map::new();
    body.insert(
        "documents".to_owned(),
        Json::Array(path_values(&list.documents)),
    );
    body.insert(
        "active".to_owned(),
        list.active.map_or(Json::Null, Json::from),
    );
    body
}

/// The session list a settings body holds.
pub(crate) fn session_from_json(body: &Map<String, Json>) -> Result<SessionList, String> {
    let documents = path_list(body, "documents")?;
    let active = match body.get("active") {
        Some(Json::Null) => None,
        Some(Json::Number(number)) => {
            let index = number.as_u64().and_then(|n| usize::try_from(n).ok());
            Some(index.ok_or("`active` is not a position")?)
        }
        _ => return Err("`active` is not a position or null".to_owned()),
    };
    Ok(SessionList { documents, active })
}

/// What follows a successful save of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterSave {
    /// Close the document.
    CloseDocument,
    /// Save the next modified document, and quit when there is none.
    NextDocument,
}

/// A save the shell is waiting on: the document being saved and what follows once it is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingSave {
    /// The document being saved.
    pub(crate) handle: DocumentHandle,
    /// What follows a successful save.
    pub(crate) then: AfterSave,
}

/// What the user decided in one frame of a three-button dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DialogAnswer {
    /// The dialog stays open.
    Open,
    /// The user chose the button at this position. Escape is the last button.
    Button(usize),
}

/// Draws a modal dialog over `ctx` with the heading `title`, a line of text for each of `lines`
/// and the three `buttons`, the last with the tooltip `last_tip` when that is not empty, and
/// returns what the user decided.
///
/// `source` names the dialog's interface id. Enter chooses the first button only when no widget
/// has the keyboard focus, so a focused button keeps the Enter. Escape chooses the last button.
/// A click outside the window does nothing.
pub(crate) fn show_dialog(
    ctx: &Context,
    source: &str,
    title: &str,
    lines: &[String],
    buttons: [&str; 3],
    last_tip: &str,
) -> DialogAnswer {
    let mut clicked = None;
    let modal = egui::Modal::new(egui::Id::unique(source)).show(ctx, |ui| {
        ui.heading(title);
        for line in lines {
            ui.label(line);
        }
        ui.horizontal(|ui| {
            for (index, text) in buttons.iter().enumerate() {
                let response = ui.button(*text);
                let tip = if index == buttons.len() - 1 {
                    last_tip
                } else {
                    ""
                };
                if labels::tipped(response, tip).clicked() {
                    clicked = Some(index);
                }
            }
        });
    });
    let escape = modal.should_close() && !modal.backdrop_response.clicked();
    let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter))
        && ctx.memory(|memory| memory.focused().is_none());
    match clicked {
        Some(index) => DialogAnswer::Button(index),
        None if escape => DialogAnswer::Button(buttons.len() - 1),
        None if enter => DialogAnswer::Button(0),
        None => DialogAnswer::Open,
    }
}

/// Answers every run of `runs` for good: no later start offers its documents, and its copies go
/// to the recycle bin. A run that cannot be answered is logged and left for the next start.
pub(crate) fn resolve_all(runs: Vec<CrashedRun>) {
    for run in runs {
        if let Err(error) = run.resolve() {
            tracing::warn!(%error, "a crashed run could not be answered");
        }
    }
}

/// The dialog that offers the documents the runs that crashed left behind.
pub(crate) struct RecoveryDialog {
    /// The crashed runs, still holding their slots.
    runs: Vec<CrashedRun>,
}

impl RecoveryDialog {
    /// A dialog for `runs`.
    pub(crate) fn new(runs: Vec<CrashedRun>) -> RecoveryDialog {
        RecoveryDialog { runs }
    }

    /// The crashed runs the dialog offers.
    pub(crate) fn into_runs(self) -> Vec<CrashedRun> {
        self.runs
    }

    /// Draws the dialog over `ctx`: the intro, the title of each document of each run, and the
    /// buttons to recover, discard and decide later, in that order.
    pub(crate) fn show(&self, ctx: &Context, strings: &Strings) -> DialogAnswer {
        let documents = self.runs.iter().flat_map(CrashedRun::documents);
        let titles = documents.map(|document| file_title(strings, document.original.as_deref()));
        let lines: Vec<String> = std::iter::once(strings.text(Text::RecoveryIntro).to_owned())
            .chain(titles)
            .collect();
        let buttons = [
            strings.text(Text::RecoveryRecover),
            strings.text(Text::RecoveryDiscard),
            strings.text(Text::RecoveryLater),
        ];
        let title = strings.text(Text::RecoveryTitle);
        let tip = strings.text(Text::RecoveryLaterTip);
        show_dialog(ctx, "recovery_dialog", title, &lines, buttons, tip)
    }
}
