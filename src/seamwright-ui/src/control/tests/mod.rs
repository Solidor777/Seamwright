// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the simulated input.

mod cancel;
mod commands;
mod find;
mod input;
mod like_real;
mod picture;
mod read;
mod wait;

use std::sync::{Arc, Mutex};

use seamwright_cmd::control::{
    ControlAnswer, ControlReply, ControlRequest, KeysAction, MouseAction, MouseButton, Place,
    WaitUntil,
};
use seamwright_cmd::{KeyChord, Modifiers};

use crate::fixtures::Shell;

/// The most frames a call may take before the test gives up.
const FRAME_LIMIT: usize = 2000;

/// The answer of a call that has not been answered yet.
pub(super) type Pending = Arc<Mutex<Option<ControlReply>>>;

/// Sends `request` to the shell without running a frame.
pub(super) fn begin(shell: &Shell, request: ControlRequest) -> Pending {
    let slot: Pending = Arc::default();
    let put = Arc::clone(&slot);
    shell.app().control().send(request, move |reply| {
        *put.lock().unwrap() = Some(reply);
    });
    slot
}

/// Runs frames until `pending` is answered and returns the answer.
pub(super) fn finish(shell: &mut Shell, pending: &Pending) -> ControlReply {
    for _ in 0..FRAME_LIMIT {
        if let Some(reply) = pending.lock().unwrap().take() {
            return reply;
        }
        shell.frame();
    }
    panic!("the call was not answered within {FRAME_LIMIT} frames");
}

/// Sends `request` to the shell and runs frames until it is answered.
pub(super) fn call(shell: &mut Shell, request: ControlRequest) -> ControlReply {
    let pending = begin(shell, request);
    finish(shell, &pending)
}

/// Sends `request` to the shell, runs frames until it is answered and returns the answer. Fails
/// the test when the call is refused.
pub(super) fn answer(shell: &mut Shell, request: ControlRequest) -> ControlAnswer {
    call(shell, request).expect("the call is answered")
}

/// A primary-button click on the control named `name`.
pub(super) fn click(name: &str) -> ControlRequest {
    mouse(MouseAction::Click(
        Place::Control(name.to_owned()),
        MouseButton::Primary,
    ))
}

/// A mouse request with no modifier held.
pub(super) fn mouse(action: MouseAction) -> ControlRequest {
    ControlRequest::Mouse {
        action,
        modifiers: Modifiers::default(),
    }
}

/// A primary-button drag through `points`.
pub(super) fn drag(points: &[[f64; 2]]) -> ControlRequest {
    mouse(MouseAction::Drag {
        points: points.to_vec(),
        button: MouseButton::Primary,
    })
}

/// A press and release of the chord `chord`, written as in a keymap.
pub(super) fn press(chord: &str) -> ControlRequest {
    ControlRequest::Keys(KeysAction::Press(KeyChord::parse(chord).unwrap()))
}

/// A wait of `seconds` of input time that gives up after `limit_s` seconds.
pub(super) fn wait_seconds(seconds: f64, limit_s: f64) -> ControlRequest {
    ControlRequest::Wait {
        until: WaitUntil::Seconds(seconds),
        limit_s,
    }
}

/// The number of objects of the active document and the number of open documents.
pub(super) fn objects_and_documents(shell: &Shell) -> (usize, usize) {
    let session = shell.app().session();
    let objects = session
        .active_document()
        .map_or(0, |open| open.editor().document().objects().count());
    (objects, session.documents().count())
}

/// Where the toolkit last saw the pointer.
pub(super) fn pointer_position(shell: &Shell) -> Option<egui::Pos2> {
    shell.context().input(|input| input.pointer.latest_pos())
}

/// Whether the toolkit sees a pointer button held down.
pub(super) fn button_down(shell: &Shell) -> bool {
    shell.context().input(|input| input.pointer.any_down())
}
