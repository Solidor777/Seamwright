// SPDX-License-Identifier: GPL-3.0-only
//! The control layer's interface half: simulated mouse and keys, the list of named controls, and
//! the requests that read and change the project.
//!
//! The requests and the channel are in `seamwright_cmd::control`; this module carries them out on
//! the interface thread, once per frame. Mouse and keys go through the toolkit's inspection
//! plugin; every other request goes through the application.

mod commands;
mod controls;
mod input;
mod picture;
mod read;
mod wait;

#[cfg(test)]
mod tests;

use seamwright_cmd::control::{ControlAnswer, ControlError, ControlRequest, WaitUntil};

use crate::app::ShellApp;

pub(crate) use controls::{mark_panel, name_panel};
pub(crate) use input::{Driver, Reply, wake};

/// Carries out the requests that read and change the project, and keeps the ones that wait for
/// a later frame: a command's report, a picture and the cloth settling.
#[derive(Default)]
pub(crate) struct Service {
    /// The commands run in an earlier frame, waiting to answer with the status bar's text.
    ran: Vec<(commands::Started, Reply)>,
    /// The waits for the cloth to settle.
    waits: Vec<(wait::Wait, Reply)>,
    /// The pictures not yet delivered.
    pictures: Vec<(picture::Taking, Reply)>,
}

impl Service {
    /// Whether a call waits for a later frame, so the window must keep drawing.
    pub(crate) fn busy(&self) -> bool {
        !self.ran.is_empty() || !self.waits.is_empty() || !self.pictures.is_empty()
    }

    /// Answers the commands run in the last frame, carries out `calls` in order, and answers the
    /// waits and pictures that are over. Runs once per frame.
    pub(crate) fn serve(
        &mut self,
        ctx: &egui::Context,
        app: &mut ShellApp,
        calls: Vec<(ControlRequest, Reply)>,
    ) {
        let now = ctx.input(|input| input.time);
        for (started, reply) in std::mem::take(&mut self.ran) {
            reply(Ok(ControlAnswer::Ran(started.finish(app))));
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
        for (taking, reply) in std::mem::take(&mut self.pictures) {
            match taking.poll(ctx, app, now) {
                Some(answer) => reply(answer),
                None => self.pictures.push((taking, reply)),
            }
        }
        if self.busy() {
            ctx.request_repaint();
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
                match commands::Started::begin(app, &command, &params) {
                    Ok(started) => self.ran.push((started, reply)),
                    Err(error) => reply(Err(error)),
                }
            }
            ControlRequest::ListTools => reply(Ok(ControlAnswer::Tools(commands::tools(app)))),
            ControlRequest::SetTool { tool, on, options } => {
                reply(commands::set_tool(app, &tool, on, &options).map(|()| ControlAnswer::Done));
            }
            ControlRequest::ReadProject { objects } => {
                reply(Ok(ControlAnswer::Project(read::project(app, &objects))));
            }
            ControlRequest::Select { project, objects } => {
                reply(read::select(app, project, objects));
            }
            ControlRequest::Picture { panel } => match picture::Taking::start(ctx, app, panel, now)
            {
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
