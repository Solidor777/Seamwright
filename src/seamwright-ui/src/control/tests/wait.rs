// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the wait for the cloth to settle and of the wait for the drawn input.

use glam::dvec2;
use seamwright_cmd::CommandId;
use seamwright_cmd::control::{ControlAnswer, ControlError, ControlRequest, WaitUntil};
use seamwright_doc::ParamValues;

use super::{answer, begin, call, finish};
use crate::fixtures::{Shell, shell_rect};

/// A wait for the cloth to settle that gives up after `limit_s` seconds of input time.
fn settled(limit_s: f64) -> ControlRequest {
    ControlRequest::Wait {
        until: WaitUntil::ClothSettled,
        limit_s,
    }
}

/// A wait for the input sent so far to be drawn that gives up after `limit_s` seconds of input
/// time.
fn drawn(limit_s: f64) -> ControlRequest {
    ControlRequest::Wait {
        until: WaitUntil::InputDrawn,
        limit_s,
    }
}

/// A wait for the drawn input is not answered while the 3D view's scene is not published, and
/// is answered as reached once it is.
#[test]
fn a_drawn_wait_waits_for_the_3d_scene_to_be_published() {
    let mut shell = Shell::start();
    shell.app().view3d().hold_scene(true);
    let waiting = begin(&shell, drawn(600.0));
    for _ in 0..10 {
        shell.frame();
    }
    assert!(waiting.lock().unwrap().is_none());
    shell.app().view3d().hold_scene(false);
    assert_eq!(
        finish(&mut shell, &waiting),
        Ok(ControlAnswer::Waited { reached: true })
    );
}

/// A frame looks at the waits before its 3D view hands over the scene of the newest change. So a
/// wait is not answered in the first frame that finds its changes answered, and then waits for
/// that scene.
#[test]
fn a_drawn_wait_leaves_a_frame_for_the_scene_of_the_last_change() {
    let mut shell = Shell::start();
    let waiting = begin(&shell, drawn(600.0));
    shell.frame();
    assert!(waiting.lock().unwrap().is_none());
    shell.app().view3d().hold_scene(true);
    for _ in 0..10 {
        shell.frame();
    }
    assert!(waiting.lock().unwrap().is_none());
    shell.app().view3d().hold_scene(false);
    assert_eq!(
        finish(&mut shell, &waiting),
        Ok(ControlAnswer::Waited { reached: true })
    );
}

/// A wait for the drawn input whose scene is never published ends unreached at its limit.
#[test]
fn a_drawn_wait_for_a_scene_never_published_ends_at_its_limit() {
    let mut shell = Shell::start();
    shell.app().view3d().hold_scene(true);
    assert_eq!(
        call(&mut shell, drawn(0.01)),
        Ok(ControlAnswer::Waited { reached: false })
    );
}

/// A wait ends when the cloth settles, or at its limit when it has not.
#[test]
fn waiting_ends_when_the_cloth_settles_or_at_the_limit() {
    let mut shell = Shell::start_owned(|config| config);
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 100.0));
    shell.run("sim.simulate", ParamValues::new());
    let cut_short = call(&mut shell, settled(0.01));
    let settled = call(&mut shell, settled(600.0));
    assert_eq!(
        (settled, cut_short),
        (
            Ok(ControlAnswer::Waited { reached: true }),
            Ok(ControlAnswer::Waited { reached: false })
        )
    );
}

/// With no simulation running the wait is refused.
#[test]
fn waiting_for_a_cloth_that_does_not_run_is_refused() {
    let mut shell = Shell::start();
    let refused = call(&mut shell, settled(1.0));
    assert!(matches!(refused, Err(ControlError::Refused(_))));
    assert_eq!(
        answer(&mut shell, ControlRequest::ListTools).clone(),
        answer(&mut shell, ControlRequest::ListTools)
    );
}

/// An edit that restarts the run does not end a wait for the cloth: it answers when the cloth of
/// the restarted run settles.
#[test]
fn an_edit_that_restarts_the_run_does_not_end_the_wait() {
    let mut shell = Shell::start_owned(|config| config);
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 100.0));
    shell.run("sim.simulate", ParamValues::new());
    let waiting = begin(&shell, settled(600.0));
    let edit = begin(
        &shell,
        ControlRequest::RunCommand {
            command: CommandId::parse("pad.add_note").unwrap(),
            params: ParamValues::new(),
        },
    );
    finish(&mut shell, &edit).unwrap();
    assert_eq!(
        finish(&mut shell, &waiting),
        Ok(ControlAnswer::Waited { reached: true })
    );
}
