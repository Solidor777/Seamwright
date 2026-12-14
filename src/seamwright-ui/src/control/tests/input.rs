// SPDX-License-Identifier: GPL-3.0-only
//! Simulated mouse and keys.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Event, Key, Modifiers, PointerButton};
use glam::{DVec3, dvec2};
use seamwright_cmd::CommandId;
use seamwright_cmd::control::{
    ControlAnswer, ControlError, ControlRequest, MouseAction, MouseButton, Place,
};
use seamwright_doc::{ParamName, ParamValues, Value};
use seamwright_sim::CMD_SIMULATE;

use super::{
    begin, button_down, call, click, drag, finish, mouse, objects_and_documents, pointer_position,
    press, wait_seconds,
};
use crate::fixtures::{Shell, corners, piece_centre, shell_rect, undo_depth};

/// The rectangle tool's button.
const RECTANGLE: &str = "Rectangle Piece";

/// The points of a drag over the canvas, one per frame.
const ACROSS_CANVAS: [[f64; 2]; 6] = [
    [300.0, 300.0],
    [340.0, 320.0],
    [380.0, 340.0],
    [420.0, 360.0],
    [460.0, 380.0],
    [500.0, 400.0],
];

/// Asserts that `reply` is a refusal.
fn assert_refused(reply: Result<ControlAnswer, ControlError>) {
    assert!(matches!(reply, Err(ControlError::Refused(_))), "{reply:?}");
}

/// The key event of a real Escape press.
fn real_escape() -> Event {
    Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Counts the Escape presses the toolkit reads.
struct Escapes(Arc<AtomicUsize>);

impl egui::Plugin for Escapes {
    /// The plugin's name in egui's debug output.
    fn debug_name(&self) -> &'static str {
        "escape_log"
    }

    /// Counts the Escape presses of the frame that just ended.
    fn output_hook(&mut self, ctx: &egui::Context, _output: &mut egui::FullOutput) {
        let pressed = ctx.input(|input| input.key_pressed(Key::Escape));
        if pressed {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Makes a piece, starts a long drag of it across the canvas and runs frames until the piece has
/// moved. Returns the call, the piece's corners before the drag and the undo depth before it.
fn drag_a_piece_part_way(shell: &mut Shell) -> (super::Pending, Vec<glam::DVec2>, usize) {
    shell_rect(shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.run_command("canvas.zoom_fit");
    let (before, depth) = (corners(shell), undo_depth(shell));
    let at = piece_centre(shell);
    let points: Vec<[f64; 2]> = (0..60)
        .map(|i| [at[0] + f64::from(i) * 4.0, at[1]])
        .collect();
    let pending = begin(shell, drag(&points));
    for _ in 0..12 {
        shell.frame();
    }
    assert_ne!(corners(shell), before, "the drag moves the piece");
    assert!(button_down(shell));
    (pending, before, depth)
}

/// A drag whose caller goes away is cancelled, as a person's Escape cancels it: the piece goes
/// back and no undo step is left. The Escape press reaches the toolkit once.
#[test]
fn a_drag_whose_caller_goes_away_is_cancelled() {
    let mut shell = Shell::start();
    let escapes = Arc::new(AtomicUsize::new(0));
    shell.context().add_plugin(Escapes(Arc::clone(&escapes)));
    let (pending, before, depth) = drag_a_piece_part_way(&mut shell);
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(corners(&shell), before);
    assert_eq!(undo_depth(&shell), depth);
    assert!(!button_down(&shell));
    assert_eq!(escapes.load(Ordering::SeqCst), 1);
}

/// An Escape press by the real keyboard cancels a simulated drag the same way.
#[test]
fn a_real_escape_cancels_a_simulated_drag() {
    let mut shell = Shell::start();
    let (pending, before, depth) = drag_a_piece_part_way(&mut shell);
    shell.send(real_escape());
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(corners(&shell), before);
    assert_eq!(undo_depth(&shell), depth);
}

/// A drag that a call left held (press, then moves) is cancelled when the hold limit passes.
#[test]
fn a_drag_left_held_is_cancelled_when_the_hold_limit_passes() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.run_command("canvas.zoom_fit");
    let (before, depth) = (corners(&shell), undo_depth(&shell));
    let at = piece_centre(&shell);
    let place = |dx: f64| Place::At([at[0] + dx, at[1]]);
    let button = MouseButton::Primary;
    call(&mut shell, mouse(MouseAction::Press(place(0.0), button))).unwrap();
    call(&mut shell, mouse(MouseAction::Move(place(40.0)))).unwrap();
    call(&mut shell, mouse(MouseAction::Move(place(80.0)))).unwrap();
    assert_ne!(corners(&shell), before, "the held button drags the piece");
    shell.advance(31.0);
    shell.step();
    assert_eq!(corners(&shell), before);
    assert_eq!(undo_depth(&shell), depth);
    assert!(!button_down(&shell));
}

/// A press that is no drag is only released: no Escape press reaches the toolkit.
#[test]
fn a_held_press_that_is_no_drag_is_only_released() {
    let mut shell = Shell::start();
    let escapes = Arc::new(AtomicUsize::new(0));
    shell.context().add_plugin(Escapes(Arc::clone(&escapes)));
    let held = Place::At([300.0, 300.0]);
    let pressed = mouse(MouseAction::Press(held, MouseButton::Primary));
    call(&mut shell, pressed).unwrap();
    shell.app().control().release_held();
    shell.step();
    assert!(!button_down(&shell));
    assert_eq!(escapes.load(Ordering::SeqCst), 0);
}

/// Runs frames until the log holds `count` entries and returns it.
fn log_after(
    shell: &mut Shell,
    log: &Arc<Mutex<Vec<&'static str>>>,
    count: usize,
) -> Vec<&'static str> {
    for _ in 0..2000 {
        if log.lock().unwrap().len() >= count {
            break;
        }
        shell.frame();
    }
    log.lock().unwrap().clone()
}

/// Sends `request` and notes `tag` in `log` when it is answered.
fn send_tagged(
    shell: &Shell,
    request: ControlRequest,
    tag: &'static str,
    log: &Arc<Mutex<Vec<&'static str>>>,
) {
    let log = Arc::clone(log);
    shell.app().control().send(request, move |_| {
        log.lock().unwrap().push(tag);
    });
}

#[test]
fn a_click_on_a_named_control_presses_it() {
    let mut shell = Shell::start();
    assert!(!shell.has_in_menu("New"));
    assert_eq!(call(&mut shell, click("File")), Ok(ControlAnswer::Done));
    assert!(shell.has_in_menu("New"));
}

#[test]
fn a_control_under_a_dialog_is_refused() {
    let mut shell = Shell::start();
    shell.run("shell.preferences", ParamValues::new());
    let before = objects_and_documents(&shell);
    assert_refused(call(&mut shell, click("Objects")));
    assert_eq!(objects_and_documents(&shell), before);
}

#[test]
fn a_name_two_controls_share_is_refused() {
    let mut shell = Shell::start();
    call(&mut shell, click("File")).unwrap();
    let before = objects_and_documents(&shell);
    assert_refused(call(&mut shell, click("New")));
    assert_eq!(objects_and_documents(&shell), before);
}

#[test]
fn a_control_scrolled_out_of_view_is_refused() {
    let mut shell = Shell::start();
    shell.resize(500.0, 260.0);
    let before = objects_and_documents(&shell);
    assert_refused(call(&mut shell, click("Internal Polygon")));
    assert_eq!(objects_and_documents(&shell), before);
}

#[test]
fn a_drag_takes_one_step_per_frame() {
    let mut shell = Shell::start();
    call(&mut shell, click(RECTANGLE)).unwrap();
    let pending = begin(&shell, drag(&ACROSS_CANVAS));
    let mut seen = vec![pointer_position(&shell).unwrap()];
    while pending.lock().unwrap().is_none() {
        shell.frame();
        if let Some(at) = pointer_position(&shell)
            && seen.last() != Some(&at)
        {
            seen.push(at);
        }
    }
    let points: Vec<egui::Pos2> = ACROSS_CANVAS
        .iter()
        .map(|point| egui::pos2(point[0] as f32, point[1] as f32))
        .collect();
    assert_eq!(&seen[1..], points.as_slice());
}

#[test]
fn the_real_mouse_is_ignored_while_a_simulated_button_is_held() {
    let mut shell = Shell::start();
    let held = Place::At([300.0, 300.0]);
    let pressed = mouse(MouseAction::Press(held, MouseButton::Primary));
    call(&mut shell, pressed).unwrap();
    let simulated = pointer_position(&shell);
    shell.send(Event::PointerMoved(egui::pos2(900.0, 600.0)));
    assert_eq!(pointer_position(&shell), simulated);
    assert_eq!(simulated, Some(egui::pos2(300.0, 300.0)));
}

#[test]
fn real_escape_ends_a_simulated_drag() {
    let mut shell = Shell::start();
    call(&mut shell, click(RECTANGLE)).unwrap();
    let many: Vec<[f64; 2]> = (0..40)
        .map(|i| [300.0 + f64::from(i) * 4.0, 300.0])
        .collect();
    let pending = begin(&shell, drag(&many));
    for _ in 0..6 {
        shell.frame();
    }
    assert!(button_down(&shell));
    shell.send(real_escape());
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert!(!button_down(&shell));
}

#[test]
fn a_project_closed_during_a_drag_leaves_no_button_down() {
    let mut shell = Shell::start();
    call(&mut shell, click(RECTANGLE)).unwrap();
    let many: Vec<[f64; 2]> = (0..20)
        .map(|i| [300.0 + f64::from(i) * 4.0, 300.0])
        .collect();
    let pending = begin(&shell, drag(&many));
    for _ in 0..6 {
        shell.frame();
    }
    let discard = ParamName::new("discard").unwrap();
    let params = ParamValues::from([(discard, Value::Bool(true))]);
    let close = CommandId::parse("seamwright.close").unwrap();
    shell
        .app_mut()
        .session_mut()
        .run(&close, &params, None)
        .unwrap();
    assert!(finish(&mut shell, &pending).is_ok());
    shell.step();
    assert!(!button_down(&shell));
}

#[test]
fn a_button_left_held_comes_up_after_thirty_seconds_without_a_call() {
    let mut shell = Shell::start();
    let held = Place::At([300.0, 300.0]);
    call(
        &mut shell,
        mouse(MouseAction::Press(held, MouseButton::Primary)),
    )
    .unwrap();
    shell.advance(29.0);
    let held_at_29_s = button_down(&shell);
    shell.advance(2.0);
    let held_at_31_s = button_down(&shell);
    let elsewhere = egui::pos2(900.0, 600.0);
    shell.send(Event::PointerMoved(elsewhere));
    let real_mouse_moves_at_31_s = pointer_position(&shell) == Some(elsewhere);
    assert_eq!(
        (held_at_29_s, held_at_31_s, real_mouse_moves_at_31_s),
        (true, false, true)
    );
}

#[test]
fn a_button_stays_held_while_a_call_waits() {
    let mut shell = Shell::start();
    let held = Place::At([300.0, 300.0]);
    call(
        &mut shell,
        mouse(MouseAction::Press(held, MouseButton::Primary)),
    )
    .unwrap();
    let waiting = begin(&shell, wait_seconds(40.0, 60.0));
    shell.advance(35.0);
    assert!(button_down(&shell));
    assert_eq!(
        finish(&mut shell, &waiting),
        Ok(ControlAnswer::Waited { reached: true })
    );
}

#[test]
fn only_a_double_click_is_a_double_click() {
    let mut shell = Shell::start();
    let doubles = Arc::new(AtomicUsize::new(0));
    shell
        .context()
        .add_plugin(DoubleClicks(Arc::clone(&doubles)));
    let at = Place::At([600.0, 500.0]);
    let twice = |at: Place| mouse(MouseAction::Click(at, MouseButton::Primary));
    call(&mut shell, twice(at.clone())).unwrap();
    call(&mut shell, twice(at.clone())).unwrap();
    let separate = doubles.swap(0, Ordering::SeqCst);
    shell.advance(1.0);
    let double = mouse(MouseAction::DoubleClick(at, MouseButton::Primary));
    call(&mut shell, double).unwrap();
    assert_eq!((separate, doubles.load(Ordering::SeqCst)), (0, 1));
}

/// Counts the frames in which the toolkit reports a double click of the primary button.
pub(super) struct DoubleClicks(pub(super) Arc<AtomicUsize>);

impl egui::Plugin for DoubleClicks {
    /// The plugin's name in egui's debug output.
    fn debug_name(&self) -> &'static str {
        "double_clicks"
    }

    /// Counts a double click of the frame that just ended.
    fn output_hook(&mut self, ctx: &egui::Context, _output: &mut egui::FullOutput) {
        if ctx.input(|input| input.pointer.button_double_clicked(PointerButton::Primary)) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

#[test]
fn hotkeys_typed_text_and_the_clipboard_chords_reach_the_shell() {
    let mut shell = Shell::start();
    assert_eq!(objects_and_documents(&shell).1, 1);
    call(&mut shell, press("Mod+N")).unwrap();
    assert_eq!(objects_and_documents(&shell).1, 2);

    call(&mut shell, click("Snap Step…")).unwrap();
    call(&mut shell, press("Mod+A")).unwrap();
    let typed = ControlRequest::Keys(seamwright_cmd::control::KeysAction::Type("12".into()));
    call(&mut shell, typed).unwrap();
    call(&mut shell, press("Enter")).unwrap();
    shell.step();
    assert_eq!(shell.field_text("Snap Step…").as_deref(), Some("12.00 mm"));

    shell.run_command("scene.add_cube");
    shell.select_all();
    assert_eq!(objects_and_documents(&shell).0, 1);
    call(&mut shell, press("Mod+C")).unwrap();
    call(&mut shell, press("Mod+V")).unwrap();
    shell.step();
    assert_eq!(objects_and_documents(&shell).0, 2);
}

#[test]
fn a_waiting_caller_does_not_hold_up_a_change() {
    let mut shell = Shell::start();
    let log = Arc::new(Mutex::new(Vec::new()));
    send_tagged(&shell, wait_seconds(2.0, 10.0), "wait", &log);
    send_tagged(&shell, click("File"), "click", &log);
    assert_eq!(log_after(&mut shell, &log, 2), ["click", "wait"]);
}

#[test]
fn waiting_for_input_ends_after_the_changes_sent_before_it() {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.select(&[piece]);
    shell.run_command(CMD_SIMULATE);
    let handle = shell.app().session().active().unwrap();
    assert!(shell.app().sim().is_running(handle));
    let log = Arc::new(Mutex::new(Vec::new()));
    send_tagged(&shell, drag(&ACROSS_CANVAS), "drag", &log);
    let drawn = ControlRequest::Wait {
        until: seamwright_cmd::control::WaitUntil::InputDrawn,
        limit_s: 30.0,
    };
    send_tagged(&shell, drawn, "wait", &log);
    assert_eq!(log_after(&mut shell, &log, 2), ["drag", "wait"]);
}

/// A button a call left held is not let go while a wait for the cloth is still unanswered.
#[test]
fn a_button_stays_held_while_a_cloth_wait_is_unanswered() {
    // The cloth moves in real time on its worker thread. A large piece that hangs from one corner
    // swings for over a minute, far longer than the few long frames below take.
    let mut shell = Shell::start_with_frames_of(5.0);
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(600.0, 600.0));
    shell.run_pattern(
        "sim.add_pin",
        &[
            ("piece", Value::Ref(Some(piece))),
            ("anchor", Value::Point(dvec2(0.0, 600.0))),
            ("at", Value::Point3(DVec3::new(0.0, 900.0, 300.0))),
        ],
    );
    shell.run_command(CMD_SIMULATE);
    let held = Place::At([300.0, 300.0]);
    call(
        &mut shell,
        mouse(MouseAction::Press(held, MouseButton::Primary)),
    )
    .unwrap();
    let waiting = begin(
        &shell,
        ControlRequest::Wait {
            until: seamwright_cmd::control::WaitUntil::ClothSettled,
            limit_s: 100.0,
        },
    );
    shell.advance(45.0);
    assert!(waiting.lock().unwrap().is_none(), "the cloth still moves");
    assert!(button_down(&shell));
    finish(&mut shell, &waiting).unwrap();
}

/// A mouse call sent after a command that a paste holds back is answered after that command.
#[test]
fn a_mouse_call_does_not_overtake_a_command_a_paste_holds_back() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    shell.run_command("pattern.copy");
    let log = Arc::new(Mutex::new(Vec::new()));
    send_tagged(&shell, press("Mod+V"), "paste", &log);
    let cube = ControlRequest::RunCommand {
        command: CommandId::parse("scene.add_cube").unwrap(),
        params: ParamValues::new(),
    };
    send_tagged(&shell, cube, "cube", &log);
    let moved = mouse(MouseAction::Move(Place::At([300.0, 300.0])));
    send_tagged(&shell, moved, "move", &log);
    assert_eq!(log_after(&mut shell, &log, 3), ["paste", "cube", "move"]);
}
