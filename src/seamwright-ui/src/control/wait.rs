// SPDX-License-Identifier: GPL-3.0-only
//! The wait for the cloth simulation to settle.

use seamwright_cmd::DocumentHandle;
use seamwright_cmd::control::{ControlAnswer, ControlError, ControlReply};

use crate::app::ShellApp;
use crate::strings::Text;

/// A wait for the cloth of one project to settle.
pub(super) struct Wait {
    /// The project whose simulation is watched.
    document: DocumentHandle,
    /// The input time after which the wait ends unreached, in seconds.
    deadline: f64,
}

impl Wait {
    /// Starts a wait on the simulation of the active project at input time `now`, in seconds, that
    /// ends at `now` plus `limit_s`. Refused when that project runs no simulation.
    pub(super) fn start(app: &ShellApp, now: f64, limit_s: f64) -> Result<Wait, ControlError> {
        let running = app
            .session()
            .active()
            .filter(|handle| app.sim().is_running(*handle));
        match running {
            Some(document) => Ok(Wait {
                document,
                deadline: now + limit_s,
            }),
            None => Err(no_simulation(app)),
        }
    }

    /// The reply once the wait is over, or `None` while the cloth still moves and the limit has
    /// not passed. A simulation that stopped ends the wait with a refusal.
    pub(super) fn poll(&self, app: &ShellApp, now: f64) -> Option<ControlReply> {
        match app.sim().snapshot(self.document) {
            None => Some(Err(no_simulation(app))),
            Some(snapshot) if snapshot.settled => Some(Ok(ControlAnswer::Waited { reached: true })),
            Some(_) if now >= self.deadline => Some(Ok(ControlAnswer::Waited { reached: false })),
            Some(_) => None,
        }
    }
}

/// The refusal that says no cloth simulation is running.
fn no_simulation(app: &ShellApp) -> ControlError {
    ControlError::Refused(app.strings().text(Text::ControlNoSimulation).to_owned())
}
