// SPDX-License-Identifier: GPL-3.0-only
//! Tests of remote control: the preferences page, the key, the restart rule and what the status
//! bar says, with a server that records what the shell asks of it.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glam::dvec2;
use seamwright_cmd::Modifiers;
use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
use seamwright_cmd::control::{
    ControlHandle, ControlReply, ControlRequest, MouseAction, MouseButton, Place,
};

use crate::fixtures::{Shell, corners, piece_centre, scratch_dir, shell_rect, undo_depth};
use crate::prefs_window::PrefsChange;

/// The address the recording server reports.
const ADDRESS: &str = "127.0.0.1:47630";

/// What a recording server was asked, and the time of the call it pretends to have had.
#[derive(Clone, Default)]
struct Record {
    /// One entry per request: `start <key>` or `stop`.
    log: Arc<Mutex<Vec<String>>>,
    /// The time of the last call, set by the test.
    last: Arc<Mutex<Option<Instant>>>,
    /// The handle the last start was given.
    handle: Arc<Mutex<Option<ControlHandle>>>,
}

impl Record {
    /// The requests so far, in order.
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// The number of starts so far.
    fn starts(&self) -> usize {
        self.log()
            .iter()
            .filter(|entry| entry.starts_with("start"))
            .count()
    }

    /// Sets the time of the last call to `age` before now.
    fn called_ago(&self, age: Duration) {
        *self.last.lock().unwrap() = Some(Instant::now() - age);
    }
}

/// A server that makes the keys `k1`, `k2`, and so on, and records every request. It cannot start
/// when `full` is set.
struct Recording {
    /// Where the requests are recorded.
    record: Record,
    /// The number of keys made.
    keys: Mutex<u32>,
    /// Whether every port is taken.
    full: bool,
}

impl Recording {
    /// A server that records into `record`.
    fn new(record: &Record) -> Recording {
        Recording {
            record: record.clone(),
            keys: Mutex::new(0),
            full: false,
        }
    }
}

impl RemoteServer for Recording {
    fn new_key(&self) -> Result<String, RemoteServerError> {
        let mut keys = self.keys.lock().unwrap();
        *keys += 1;
        Ok(format!("k{keys}"))
    }

    fn start(&mut self, key: &str, calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
        if self.full {
            return Err(RemoteServerError::NoFreePort {
                first: 47630,
                last: 47639,
            });
        }
        self.record.log.lock().unwrap().push(format!("start {key}"));
        *self.record.handle.lock().unwrap() = Some(calls);
        Ok(ADDRESS.parse().unwrap())
    }

    fn stop(&mut self) {
        self.record.log.lock().unwrap().push("stop".to_owned());
    }

    fn last_call(&self) -> Option<Instant> {
        *self.record.last.lock().unwrap()
    }
}

/// A shell whose program has the recording server `server`, with the Remote control page open.
fn shell_with(server: Recording) -> Shell {
    let mut shell = Shell::start_owned(|config| config.with_remote_server(Box::new(server)));
    open_page(&mut shell);
    shell
}

/// Opens the preferences window from the Edit menu and shows the Remote control page.
fn open_page(shell: &mut Shell) {
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Remote control");
}

/// Whether the toolkit sees a pointer button held down.
fn button_down(shell: &Shell) -> bool {
    shell.context().input(|input| input.pointer.any_down())
}

/// Sends `request` to the shell without running a frame, and returns where its answer goes.
fn begin(shell: &Shell, request: ControlRequest) -> Arc<Mutex<Option<ControlReply>>> {
    let slot: Arc<Mutex<Option<ControlReply>>> = Arc::default();
    let put = Arc::clone(&slot);
    shell.app().control().send(request, move |reply| {
        *put.lock().unwrap() = Some(reply);
    });
    slot
}

/// The mouse request of `action` with `modifiers` held.
fn mouse_request(action: MouseAction, modifiers: Modifiers) -> ControlRequest {
    ControlRequest::Mouse { action, modifiers }
}

/// A press of the primary button at a point of the window, with no modifier held.
fn press_at_a_point() -> ControlRequest {
    ControlRequest::Mouse {
        action: MouseAction::Press(Place::At([300.0, 300.0]), MouseButton::Primary),
        modifiers: Modifiers::default(),
    }
}

/// Neither choice is on at first, the page says what a key allows, and no server runs.
#[test]
fn remote_control_is_off_at_first() {
    let record = Record::default();
    let shell = shell_with(Recording::new(&record));
    assert!(shell.has("Allow remote control"));
    assert!(shell.has("Keep on after a restart"));
    assert!(shell.has(
        "A program with this key can change open projects and open and save files, as you can."
    ));
    let remote = &shell.app().preferences().remote;
    assert!(!remote.on && !remote.keep_on && remote.key.is_none());
    assert!(record.log().is_empty());
    assert!(!shell.has("Renew"));
}

/// The first turn-on makes the key, starts the server with it and shows the address and the key.
#[test]
fn turning_it_on_starts_the_server_with_a_key_and_shows_it() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    assert_eq!(record.log(), ["start k1"]);
    let remote = &shell.app().preferences().remote;
    assert!(remote.on);
    assert_eq!(remote.key.as_deref(), Some("k1"));
    assert!(shell.has("k1"));
    assert!(shell.has("http://127.0.0.1:47630/mcp"));
    assert!(!shell.has("Port"));
    assert!(shell.has("Remote control on (127.0.0.1:47630)"));
}

/// The button beside the address puts the full address on the clipboard.
#[test]
fn the_copy_address_button_copies_the_full_address() {
    let mut shell = shell_with(Recording::new(&Record::default()));
    shell.click("Allow remote control");
    shell.click("Copy Address");
    let url = "http://127.0.0.1:47630/mcp";
    assert_eq!(shell.copied_text().as_deref(), Some(url));
}

/// After a restart the server runs only when both choices are on, with the stored key.
#[test]
fn a_restart_turns_it_off_unless_keep_on_is_chosen() {
    for keep_on in [false, true] {
        let scratch = scratch_dir();
        let first = Record::default();
        let mut shell = Shell::start_at(&scratch, |config| {
            config.with_remote_server(Box::new(Recording::new(&first)))
        });
        open_page(&mut shell);
        shell.click("Allow remote control");
        if keep_on {
            shell.click("Keep on after a restart");
        }
        assert_eq!(first.log(), ["start k1"]);
        drop(shell);

        let second = Record::default();
        let shell = Shell::start_at(&scratch, |config| {
            config.with_remote_server(Box::new(Recording::new(&second)))
        });
        assert_eq!(second.starts(), usize::from(keep_on), "keep_on {keep_on}");
        let remote = &shell.app().preferences().remote;
        assert_eq!(remote.on, keep_on);
        assert_eq!(remote.key.as_deref(), Some("k1"));
        if keep_on {
            assert_eq!(second.log(), ["start k1"]);
        }
    }
}

/// Renew replaces the key and restarts the server with the new one.
#[test]
fn a_renewed_key_replaces_the_old_one() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    let click = begin(
        &shell,
        mouse_request(
            MouseAction::Click(Place::Control("Renew".to_owned()), MouseButton::Primary),
            Modifiers::default(),
        ),
    );
    for _ in 0..80 {
        shell.frame();
    }
    let reply = click.lock().unwrap().take();
    assert!(
        matches!(reply, Some(Err(_))),
        "the click that renews the key is ended by it: {reply:?}"
    );
    assert_eq!(record.log(), ["start k1", "stop", "start k2"]);
    assert_eq!(shell.app().preferences().remote.key.as_deref(), Some("k2"));
    assert!(shell.app().preferences().remote.on);
}

/// Turning remote control off stops the server and lets go of a button a caller holds.
#[test]
fn turning_off_releases_a_held_button() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    let pressed = begin(&shell, press_at_a_point());
    for _ in 0..20 {
        shell.frame();
    }
    assert!(pressed.lock().unwrap().is_some());
    assert!(button_down(&shell));
    let ctx = shell.context();
    shell
        .app_mut()
        .change_preference(PrefsChange::RemoteOn(false), &ctx);
    shell.step();
    assert!(!button_down(&shell));
    assert_eq!(record.log(), ["start k1", "stop"]);
    assert!(!shell.app().preferences().remote.on);
}

/// Turning remote control off ends a call that is running and one that is queued behind it, and
/// neither presses anything afterwards.
#[test]
fn turning_off_ends_calls_that_are_running_or_queued() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    let points: Vec<[f64; 2]> = (0..40)
        .map(|i| [300.0 + f64::from(i) * 4.0, 300.0])
        .collect();
    let running = begin(
        &shell,
        ControlRequest::Mouse {
            action: MouseAction::Drag {
                points,
                button: MouseButton::Primary,
            },
            modifiers: Modifiers::default(),
        },
    );
    for _ in 0..6 {
        shell.frame();
    }
    assert!(button_down(&shell));
    let queued = begin(&shell, press_at_a_point());
    let ctx = shell.context();
    shell
        .app_mut()
        .change_preference(PrefsChange::RemoteOn(false), &ctx);
    for slot in [&running, &queued] {
        let reply = slot.lock().unwrap().take().expect("the call is answered");
        assert!(reply.is_err());
    }
    for _ in 0..10 {
        shell.frame();
    }
    assert!(!button_down(&shell));
}

/// Starts a drag that holds the primary button, then queues a command that adds a sphere behind
/// it. Returns the slot the command's answer goes to.
fn drag_with_a_command_queued_behind(shell: &mut Shell) -> Arc<Mutex<Option<ControlReply>>> {
    let points: Vec<[f64; 2]> = (0..40)
        .map(|i| [300.0 + f64::from(i) * 4.0, 300.0])
        .collect();
    let _drag = begin(
        shell,
        ControlRequest::Mouse {
            action: MouseAction::Drag {
                points,
                button: MouseButton::Primary,
            },
            modifiers: Modifiers::default(),
        },
    );
    for _ in 0..6 {
        shell.frame();
    }
    assert!(button_down(shell));
    begin(
        shell,
        ControlRequest::RunCommand {
            command: seamwright_cmd::CommandId::parse("scene.add_sphere").unwrap(),
            params: seamwright_doc::ParamValues::new(),
        },
    )
}

/// The number of objects of the active document.
fn object_count(shell: &Shell) -> usize {
    let session = shell.app().session();
    session
        .active_document()
        .map_or(0, |open| open.editor().document().objects().count())
}

/// A command queued behind a running drag is refused when remote control is turned off or the
/// key is renewed, and changes nothing afterwards.
#[test]
fn turning_off_or_renewing_ends_a_queued_command() {
    for renew in [false, true] {
        let record = Record::default();
        let mut shell = shell_with(Recording::new(&record));
        shell.click("Allow remote control");
        let before = object_count(&shell);
        let queued = drag_with_a_command_queued_behind(&mut shell);
        shell.frame();
        let ctx = shell.context();
        let change = if renew {
            PrefsChange::RenewKey
        } else {
            PrefsChange::RemoteOn(false)
        };
        shell.app_mut().change_preference(change, &ctx);
        for _ in 0..80 {
            shell.frame();
        }
        let reply = queued.lock().unwrap().take();
        assert!(matches!(reply, Some(Err(_))), "renew {renew}: {reply:?}");
        assert_eq!(object_count(&shell), before, "renew {renew}");
    }
}

/// A server with no free port leaves remote control off and the page says why.
#[test]
fn a_server_that_cannot_start_says_why_and_stays_off() {
    let record = Record::default();
    let mut server = Recording::new(&record);
    server.full = true;
    let mut shell = shell_with(server);
    shell.click("Allow remote control");
    assert!(shell.has("No free port from 47630 to 47639"));
    assert!(!shell.app().preferences().remote.on);
    assert!(!shell.has("Remote control on (127.0.0.1:47630)"));
}

/// The status bar adds the caller note for 30 seconds after the last call.
#[test]
fn timed_a_caller_shows_in_the_status_bar_for_thirty_seconds() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    let with_caller = "Remote control on (127.0.0.1:47630), caller connected";
    record.called_ago(Duration::from_secs(29));
    shell.step();
    assert!(shell.has(with_caller));
    record.called_ago(Duration::from_secs(31));
    shell.step();
    assert!(!shell.has(with_caller));
    assert!(shell.has("Remote control on (127.0.0.1:47630)"));
}

/// Turning remote control off while a drag runs cancels the drag: the piece goes back and the drag
/// leaves no undo step.
#[test]
fn turning_off_cancels_a_drag_that_runs() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    shell.press("Escape");
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.run_command("canvas.zoom_fit");
    let (before, depth) = (corners(&shell), undo_depth(&shell));
    let at = piece_centre(&shell);
    let points: Vec<[f64; 2]> = (0..60)
        .map(|i| [at[0] + f64::from(i) * 4.0, at[1]])
        .collect();
    let drag = MouseAction::Drag {
        points,
        button: MouseButton::Primary,
    };
    let pending = begin(&shell, mouse_request(drag, Modifiers::default()));
    for _ in 0..12 {
        shell.frame();
    }
    assert_ne!(corners(&shell), before, "the drag moves the piece");
    let ctx = shell.context();
    shell
        .app_mut()
        .change_preference(PrefsChange::RemoteOn(false), &ctx);
    shell.step();
    assert!(matches!(pending.lock().unwrap().take(), Some(Err(_))));
    assert_eq!(corners(&shell), before);
    assert_eq!(undo_depth(&shell), depth);
    assert!(!button_down(&shell));
}

/// Turning remote control off after a call set a modifier leaves no modifier set, though no button
/// is down.
#[test]
fn turning_off_leaves_no_modifier_set_when_no_button_is_down() {
    let record = Record::default();
    let mut shell = shell_with(Recording::new(&record));
    shell.click("Allow remote control");
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let wheel = MouseAction::Wheel {
        at: Place::At([300.0, 300.0]),
        by: [0.0, -120.0],
    };
    let pending = begin(&shell, mouse_request(wheel, control));
    shell.frame();
    shell.frame();
    let held = |shell: &Shell| shell.context().input(|input| input.modifiers.ctrl);
    assert!(held(&shell), "the call sets Ctrl");
    let ctx = shell.context();
    shell
        .app_mut()
        .change_preference(PrefsChange::RemoteOn(false), &ctx);
    shell.step();
    assert!(matches!(pending.lock().unwrap().take(), Some(Err(_))));
    assert!(!held(&shell));
}
