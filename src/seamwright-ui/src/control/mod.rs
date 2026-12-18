// SPDX-License-Identifier: GPL-3.0-only
//! The control layer's interface half: simulated mouse and keys, the list of named controls, and
//! the requests that read and change the project.
//!
//! The requests and the channel are in `seamwright_cmd::control`; this module carries them out on
//! the interface thread, once per frame. Mouse and keys go through the toolkit's inspection
//! plugin; every other request goes through the application.

mod commands;
mod controls;
mod find;
mod input;
mod picture;
mod read;
mod wait;

#[cfg(test)]
mod tests;

use seamwright_cmd::control::{ControlAnswer, ControlError, ControlRequest, WaitUntil};
use seamwright_cmd::{Action, CommandId};
use seamwright_doc::ParamValues;

use crate::app::ShellApp;

pub(crate) use controls::{mark_panel, mark_status, name_panel};
pub(crate) use input::{Driver, Reply, wake};

/// A change of the application, answered a frame after it was made.
enum Change {
    /// A command was run; its answer reports what it did.
    Ran(commands::Started),
    /// A tool was switched or the selection was set.
    Done,
}

/// A command or tool that reads the system clipboard, held until the toolkit delivers the
/// clipboard's text.
enum Pasting {
    /// A command to run once the text is a pattern fragment.
    Command {
        /// The command to run.
        command: CommandId,
        /// The values the call gave it.
        params: ParamValues,
    },
    /// A tool to turn on once the text is a pattern fragment.
    Tool {
        /// The tool's name as the call gave it.
        tool: String,
        /// The option values the call gave it.
        options: ParamValues,
    },
}

/// Carries out the requests that read and change the project, and keeps the ones that wait for
/// a later frame: a change's answer, a command's paste, a picture and the cloth settling.
#[derive(Default)]
pub(crate) struct Service {
    /// The changes made in an earlier frame, waiting to answer after the frame that shows
    /// their result.
    changed: Vec<(Change, Reply)>,
    /// The commands that wait for the text of the system clipboard.
    pastes: Vec<(Pasting, Reply)>,
    /// The waits for the cloth to settle.
    waits: Vec<(wait::Wait, Reply)>,
    /// The pictures not yet delivered.
    pictures: Vec<(picture::Taking, Reply)>,
}

impl Service {
    /// Whether a call waits for a later frame, so the window must keep drawing.
    pub(crate) fn busy(&self) -> bool {
        !self.changed.is_empty()
            || !self.pastes.is_empty()
            || !self.waits.is_empty()
            || !self.pictures.is_empty()
    }

    /// Answers the changes made in the last frame, carries out `calls` in order, and answers the
    /// waits and pictures that are over. Runs once per frame.
    pub(crate) fn serve(
        &mut self,
        ctx: &egui::Context,
        app: &mut ShellApp,
        calls: Vec<(ControlRequest, Reply)>,
    ) {
        let now = ctx.input(|input| input.time);
        for (change, reply) in std::mem::take(&mut self.changed) {
            reply(Ok(match change {
                Change::Ran(started) => ControlAnswer::Ran(started.finish(app)),
                Change::Done => ControlAnswer::Done,
            }));
        }
        for (pasting, reply) in std::mem::take(&mut self.pastes) {
            self.poll_paste(ctx, app, pasting, reply);
        }
        for (request, reply) in calls {
            self.handle(ctx, app, now, request, reply);
        }
        for (wait, reply) in std::mem::take(&mut self.waits) {
            match wait.poll(app, now) {
                Some(answer) => reply(answer),
                None => self.waits.push((wait, reply)),
            }
        }
        for (mut taking, reply) in std::mem::take(&mut self.pictures) {
            match taking.poll(ctx, app, now) {
                Some(answer) => reply(answer),
                None => self.pictures.push((taking, reply)),
            }
        }
        if self.busy() {
            ctx.request_repaint();
        }
    }

    /// Runs the command of `pasting`, or turns on its tool, once the toolkit has delivered the system clipboard's text,
    /// as a person's paste does: the text is taken from the frame's input, a pattern fragment
    /// becomes the session clipboard and the command runs; any other text is refused with the
    /// status bar's message. Keeps the command while the toolkit has not answered yet, and refuses
    /// it with the same message when no text came.
    fn poll_paste(
        &mut self,
        ctx: &egui::Context,
        app: &mut ShellApp,
        pasting: Pasting,
        reply: Reply,
    ) {
        let text = ctx.input_mut(|input| {
            let at = input
                .events
                .iter()
                .position(|event| matches!(event, egui::Event::Paste(_)))?;
            match input.events.remove(at) {
                egui::Event::Paste(text) => Some(text),
                _ => None,
            }
        });
        let outcome = match text {
            Some(text) => app.take_pasted(&text),
            None if app.is_waiting_for_paste() => {
                self.pastes.push((pasting, reply));
                return;
            }
            None => Err(app.not_pattern_text()),
        };
        match (outcome, pasting) {
            (Ok(()), Pasting::Command { command, params }) => {
                match commands::Started::begin(app, &command, &params) {
                    Ok(started) => self.changed.push((Change::Ran(started), reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            (Ok(()), Pasting::Tool { tool, options }) => {
                match commands::set_tool(app, &tool, true, &options) {
                    Ok(()) => self.changed.push((Change::Done, reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            (Err(text), _) => reply(Err(ControlError::Refused(text))),
        }
    }

    /// Carries out one request, answering it now or keeping it for a later frame.
    fn handle(
        &mut self,
        ctx: &egui::Context,
        app: &mut ShellApp,
        now: f64,
        request: ControlRequest,
        reply: Reply,
    ) {
        match request {
            ControlRequest::ListCommands => reply(Ok(ControlAnswer::Commands(commands::list(app)))),
            ControlRequest::RunCommand { command, params } => {
                if app.reads_system_clipboard(&command) {
                    match commands::Started::check(app, &command) {
                        Ok(()) => {
                            app.wait_for_paste(Action::Command(command.clone()));
                            self.pastes
                                .push((Pasting::Command { command, params }, reply));
                        }
                        Err(error) => reply(Err(error)),
                    }
                    return;
                }
                match commands::Started::begin(app, &command, &params) {
                    Ok(started) => self.changed.push((Change::Ran(started), reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            ControlRequest::ListTools => reply(Ok(ControlAnswer::Tools(commands::tools(app)))),
            ControlRequest::SetTool { tool, on, options } => {
                if on && let Some(id) = app.tool_reading_system_clipboard(&tool) {
                    app.wait_for_paste(Action::Tool(id));
                    self.pastes.push((Pasting::Tool { tool, options }, reply));
                    return;
                }
                match commands::set_tool(app, &tool, on, &options) {
                    Ok(()) => self.changed.push((Change::Done, reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            ControlRequest::ReadProject { objects } => {
                reply(Ok(ControlAnswer::Project(read::project(app, &objects))));
            }
            ControlRequest::Select { project, objects } => {
                match read::select(app, project, objects) {
                    Ok(()) => self.changed.push((Change::Done, reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            ControlRequest::FindPoint(place) => {
                reply(find::find(ctx, app, &place).map(ControlAnswer::Found))
            }
            ControlRequest::Picture { panel } => match picture::Taking::start(app, panel, now) {
                Ok(taking) => self.pictures.push((taking, reply)),
                Err(error) => reply(Err(error)),
            },
            ControlRequest::Wait {
                until: WaitUntil::ClothSettled,
                limit_s,
            } => match wait::Wait::start(app, now, limit_s) {
                Ok(wait) => self.waits.push((wait, reply)),
                Err(error) => reply(Err(error)),
            },
            other => reply(Err(ControlError::BadRequest(format!(
                "not served: {other:?}"
            )))),
        }
    }
}
