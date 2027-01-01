// SPDX-License-Identifier: GPL-3.0-only
//! Autosaves and crash copies. The interface thread takes a snapshot of each document to be
//! written and hands it to one writer thread, which writes in the order the snapshots came, so
//! that two writes of one file never cross.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::time::Duration;

use seamwright_cmd::builtin::DocumentSnapshot;
use seamwright_cmd::recovery::RecoveryCopies;
use seamwright_cmd::{BackgroundWriter, DocumentHandle, write_numbered_autosave};

use super::ShellApp;
use crate::prof::UI;
use crate::{AutosaveTarget, Text};

/// What the writer thread reports of one write.
enum Written {
    /// The crash copies.
    CrashCopies(Result<(), String>),
    /// The session and the layouts, whose failures are logged where they are written.
    SettingsFiles,
    /// An autosave of one document.
    Autosave {
        /// The document.
        document: DocumentHandle,
        /// The state of the document that was written, as `Editor::position` numbers it.
        position: u64,
        /// Whether the document's own file was written, not a numbered one.
        project_file: bool,
        /// Why it failed, if it did.
        result: Result<(), String>,
    },
}

impl Written {
    /// Whether taking the result in changes what the window shows: a failure is reported, and a
    /// write of a project's own file takes its changed mark away.
    fn shows(&self) -> bool {
        match self {
            Written::CrashCopies(result) => result.is_err(),
            Written::SettingsFiles => false,
            Written::Autosave {
                project_file,
                result,
                ..
            } => *project_file || result.is_err(),
        }
    }
}

/// When a repeated write is due, on the input clock.
#[derive(Default)]
struct Due {
    /// The time of the next one and the interval it was set with, both in seconds; `None`
    /// before the first frame.
    next: Option<(f64, f64)>,
}

impl Due {
    /// Whether the write is due at `now` with the interval `seconds`, and the seconds until the
    /// next one. An interval that changed counts from now.
    fn poll(&mut self, now: f64, seconds: f64) -> (bool, f64) {
        let set = self.next.filter(|(_, interval)| *interval == seconds);
        let at = set.map_or(now + seconds, |(at, _)| at);
        let due = now >= at;
        let at = if due { now + seconds } else { at };
        self.next = Some((at, seconds));
        (due, at - now)
    }
}

/// The autosaves and crash copies of a shell.
pub(super) struct Saving {
    /// The thread that writes.
    writer: BackgroundWriter<Written>,
    /// The frame context of the window, which a finished write asks for a frame.
    context: egui::Context,
    /// The time between two crash copies in place of the preference's.
    crash_copy_interval: Option<Duration>,
    /// When the next crash copies are due.
    crash_copy_due: Due,
    /// When the next autosave is due.
    autosave_due: Due,
    /// The state of each document that its last numbered autosave holds.
    autosaved: BTreeMap<DocumentHandle, u64>,
    /// Whether the last crash copy failed, so that a run of failures reports once.
    pub(super) copies_failing: bool,
    /// Whether the last autosave failed, so that a run of failures reports once.
    autosave_failing: bool,
}

impl Saving {
    /// Nothing written and nothing due yet. `crash_copy_interval` replaces the preference's.
    pub(super) fn new(crash_copy_interval: Option<Duration>) -> Saving {
        Saving {
            writer: BackgroundWriter::new(),
            context: egui::Context::default(),
            crash_copy_interval,
            crash_copy_due: Due::default(),
            autosave_due: Due::default(),
            autosaved: BTreeMap::new(),
            copies_failing: false,
            autosave_failing: false,
        }
    }

    /// Queues `job`, and asks the window for a frame once it is done if the result changes what
    /// the window shows. Any other result waits for the next frame.
    fn submit(&mut self, job: impl FnOnce() -> Written + Send + 'static) {
        let context = self.context.clone();
        self.writer.submit(move || {
            let written = job();
            if written.shows() {
                context.request_repaint();
            }
            written
        });
    }
}

impl ShellApp {
    /// Starts the writes whose interval has passed on the input clock, and asks for a repaint
    /// when the next one is due, so that an idle window still saves. The session and the layouts
    /// are written with the crash copies.
    pub(super) fn saving_tick(&mut self, ctx: &egui::Context) {
        self.saving.context = ctx.clone();
        let now = ctx.input(|input| input.time);
        let minutes = |minutes: u32| f64::from(minutes) * 60.0;
        let preferences = &self.preferences;
        let copy_seconds = self.saving.crash_copy_interval.map_or_else(
            || minutes(preferences.crash_copy_minutes),
            |interval| interval.as_secs_f64(),
        );
        let autosave_seconds = minutes(preferences.autosave_minutes);
        let (copies_due, until_copies) = self.saving.crash_copy_due.poll(now, copy_seconds);
        let (autosave_due, until_autosave) = self.saving.autosave_due.poll(now, autosave_seconds);
        if copies_due {
            self.write_copies();
            self.submit_settings_files();
        }
        if autosave_due {
            self.autosave_documents();
        }
        let next = until_copies.min(until_autosave);
        ctx.request_repaint_after(Duration::from_secs_f64(next));
    }

    /// Hands the session and the layouts to the writer thread.
    fn submit_settings_files(&mut self) {
        let session = self
            .session_body()
            .map(|body| (self.session_file.clone(), body));
        let layouts = self.dock.to_save();
        self.saving.submit(move || {
            if let Some((file, body)) = session
                && let Err(error) = file.save(body)
            {
                tracing::warn!(%error, "the session could not be saved");
            }
            if let Err(error) = layouts.and_then(|(file, body)| file.save(body)) {
                tracing::warn!(%error, "the layouts could not be saved");
            }
            Written::SettingsFiles
        });
    }

    /// Hands the modified documents to the writer thread for the recovery store.
    pub(super) fn write_copies(&mut self) {
        let Some(store) = self.recovery.clone() else {
            return;
        };
        let copies = {
            seamwright_prof::scope!(UI, "snapshot");
            RecoveryCopies::of(&self.session)
        };
        self.saving.submit(move || {
            let written = copies.and_then(|copies| {
                let mut store = store.lock().unwrap_or_else(PoisonError::into_inner);
                store.write(&copies)
            });
            // The job's hold on the store ends before its result is reported, so a quit that
            // has the result holds the only one.
            drop(store);
            Written::CrashCopies(written.map(drop).map_err(|error| error.to_string()))
        });
    }

    /// Hands every document that has a file and has changed since its last save or autosave to
    /// the writer thread, to be written where the preferences say. A pending edit is not written
    /// first, so a document being simulated is saved with the drape it holds.
    pub(super) fn autosave_documents(&mut self) {
        let changed: Vec<(DocumentHandle, u64)> = self
            .session
            .documents()
            .filter(|(handle, open)| {
                let position = open.editor().position();
                open.path().is_some()
                    && open.editor().is_modified()
                    && self.saving.autosaved.get(handle) != Some(&position)
            })
            .map(|(handle, open)| (handle, open.editor().position()))
            .collect();
        for (document, position) in changed {
            let project_file = self.preferences.autosave_to == AutosaveTarget::ProjectFile;
            let snapshot = {
                seamwright_prof::scope!(UI, "snapshot");
                DocumentSnapshot::of(&self.session, document)
            };
            let snapshot = match snapshot {
                Ok(Some(snapshot)) => snapshot,
                Ok(None) => continue,
                Err(error) => {
                    self.autosave_failed(&error.to_string());
                    continue;
                }
            };
            let cap = self.preferences.autosave_keep;
            let open: Vec<PathBuf> = self
                .session
                .documents()
                .filter_map(|(_, open)| open.path().map(PathBuf::from))
                .collect();
            self.saving.submit(move || {
                let result = if project_file {
                    snapshot.write_to(snapshot.path())
                } else {
                    write_numbered_autosave(&snapshot, cap, &open).map(drop)
                };
                Written::Autosave {
                    document,
                    position,
                    project_file,
                    result: result.map_err(|error| error.to_string()),
                }
            });
        }
    }

    /// Records that the active document was saved by hand, so its next change is autosaved even
    /// when it leads back to the state of an earlier autosave.
    pub(super) fn note_saved_by_hand(&mut self) {
        if let Some(active) = self.session.active() {
            self.saving.autosaved.remove(&active);
        }
    }

    /// Takes in the results of the writes that have finished.
    pub(super) fn collect_written(&mut self) {
        for written in self.saving.writer.finished() {
            self.take_in(written);
        }
    }

    /// Waits until the writer thread has nothing left to write and takes in its results, so
    /// that what follows neither crosses a write nor misses what one saved.
    pub(crate) fn finish_writes(&mut self) {
        while self.saving.writer.is_busy() {
            for written in self.saving.writer.wait() {
                self.take_in(written);
            }
        }
    }

    /// Applies one result. A document whose own file was written is marked saved at the state
    /// written, so one edited since stays modified, and its crash copy is rewritten: a copy
    /// older than the file would otherwise be offered in its place. A failure is reported once,
    /// until a write of its sort succeeds again.
    fn take_in(&mut self, written: Written) {
        match written {
            Written::SettingsFiles => {}
            Written::CrashCopies(Ok(())) => self.saving.copies_failing = false,
            Written::CrashCopies(Err(detail)) => {
                if !self.saving.copies_failing {
                    let args = [("detail", detail.as_str())];
                    self.status = Some(self.strings.format(Text::StatusRecoveryOff, &args));
                }
                self.saving.copies_failing = true;
            }
            Written::Autosave {
                document,
                position,
                project_file,
                result: Ok(()),
            } => {
                self.saving.autosave_failing = false;
                if project_file {
                    self.session.mark_saved_at(document, position);
                    self.write_copies();
                } else {
                    self.saving.autosaved.insert(document, position);
                }
            }
            Written::Autosave {
                result: Err(detail),
                ..
            } => self.autosave_failed(&detail),
        }
    }

    /// Reports a failed autosave in the status bar, unless the one before it failed too.
    fn autosave_failed(&mut self, detail: &str) {
        if !self.saving.autosave_failing {
            let args = [("detail", detail)];
            self.status = Some(self.strings.format(Text::StatusAutosaveFailed, &args));
        }
        self.saving.autosave_failing = true;
    }
}
