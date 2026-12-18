// SPDX-License-Identifier: GPL-3.0-only
//! A simulated action does what the same real action does: the modifiers it carries, the real
//! mouse and keys beside it, the time between clicks, the wheel, the clipboard chords and the
//! list of controls.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Event, PointerButton, Pos2};
use glam::dvec2;
use seamwright_cmd::control::{
    ControlAnswer, ControlRequest, KeysAction, MouseAction, MouseButton, Place,
};
use seamwright_cmd::{KeyChord, Modifiers};
use seamwright_doc::Value;

use super::input::DoubleClicks;
use super::{begin, call, click, mouse, press};
use crate::fixtures::{Shell, object_ids, pattern_geometry};

/// What the toolkit handled of the pointer buttons: for each button event whether it pressed,
/// the modifiers the event carries and the modifiers the toolkit holds at the end of its frame.
type ButtonLog = Arc<Mutex<Vec<(bool, egui::Modifiers, egui::Modifiers)>>>;

/// Records the pointer button events of every frame.
struct Buttons(ButtonLog);

impl egui::Plugin for Buttons {
    /// The plugin's name in egui's debug output.
    fn debug_name(&self) -> &'static str {
        "button_log"
    }

    /// Notes the button events of the frame that just ended.
    fn output_hook(&mut self, ctx: &egui::Context, _output: &mut egui::FullOutput) {
        ctx.input(|input| {
            for event in &input.events {
                if let Event::PointerButton {
                    pressed, modifiers, ..
                } = event
                {
                    self.0
                        .lock()
                        .unwrap()
                        .push((*pressed, *modifiers, input.modifiers));
                }
            }
        });
    }
}

/// Records where the toolkit saw the pointer in every frame that held a wheel event.
struct WheelAt(Arc<Mutex<Vec<Option<Pos2>>>>);

impl egui::Plugin for WheelAt {
    /// The plugin's name in egui's debug output.
    fn debug_name(&self) -> &'static str {
        "wheel_log"
    }

    /// Notes the pointer position of a frame with a wheel event.
    fn output_hook(&mut self, ctx: &egui::Context, _output: &mut egui::FullOutput) {
        ctx.input(|input| {
            let wheel = input
                .events
                .iter()
                .any(|event| matches!(event, Event::MouseWheel { .. }));
            if wheel {
                self.0.lock().unwrap().push(input.pointer.latest_pos());
            }
        });
    }
}

/// A Ctrl click that a closed connection ends after its first move leaves no modifier set, though
/// no button or key is held at that moment.
#[test]
fn a_closed_connection_leaves_no_modifier_set_when_nothing_is_held() {
    let mut shell = Shell::start_real_rate();
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let pending = begin(&shell, with(ctrl, click_at([300.0, 300.0])));
    shell.frame();
    shell.app().control().release_held();
    shell.frame();
    let held = |shell: &Shell| shell.context().input(|input| input.modifiers.ctrl);
    assert!(held(&shell), "the first move sets Ctrl");
    for _ in 0..10 {
        shell.frame();
    }
    assert!(matches!(pending.lock().unwrap().take(), Some(Err(_))));
    assert!(!held(&shell));
}

/// A call that presses a button waits before it starts, so the real pointer is not shut out
/// during the wait.
#[test]
fn the_real_pointer_is_free_while_a_press_waits_for_a_double_click_gap() {
    let mut shell = Shell::start_real_rate();
    call(&mut shell, mouse(click_at([600.0, 500.0]))).unwrap();
    let pending = begin(&shell, mouse(click_at([610.0, 510.0])));
    let away = egui::pos2(900.0, 600.0);
    for _ in 0..5 {
        shell.frame_with(vec![Event::PointerMoved(away)]);
    }
    assert!(
        pending.lock().unwrap().is_none(),
        "the call is still waiting"
    );
    let seen = shell.context().input(|input| input.pointer.latest_pos());
    assert_eq!(seen, Some(away));
}

/// The control a call names is located after the wait before its press, so a control that a dialog
/// covers during the wait is refused and nothing is pressed.
#[test]
fn a_control_covered_during_the_wait_before_a_press_is_not_clicked() {
    let mut shell = Shell::start_real_rate();
    call(&mut shell, mouse(click_at([600.0, 500.0]))).unwrap();
    let pending = begin(&shell, click("Objects"));
    for _ in 0..4 {
        shell.frame();
    }
    let preferences = seamwright_cmd::CommandId::parse("shell.preferences").unwrap();
    let values = seamwright_doc::ParamValues::new();
    shell
        .app_mut()
        .session_mut()
        .run(&preferences, &values, None)
        .unwrap();
    shell.frame();
    shell.frame();
    let reply = super::finish(&mut shell, &pending);
    assert!(
        matches!(
            reply,
            Err(seamwright_cmd::control::ControlError::Refused(_))
        ),
        "{reply:?}"
    );
}

/// Shift as the control layer names it.
fn shift_held() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

/// The request `action` made with `modifiers` held.
fn with(modifiers: Modifiers, action: MouseAction) -> ControlRequest {
    ControlRequest::Mouse { action, modifiers }
}

/// A primary-button click at the window position `at`.
fn click_at(at: [f64; 2]) -> MouseAction {
    MouseAction::Click(Place::At(at), MouseButton::Primary)
}

/// The window position of the pattern point `at` in millimetres.
fn canvas_at(shell: &Shell, at: glam::DVec2) -> [f64; 2] {
    let screen = shell.canvas_screen_of(at);
    [f64::from(screen.x), f64::from(screen.y)]
}

/// The ids selected in the active document.
fn selected(shell: &Shell) -> Vec<seamwright_doc::ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// The list of controls as a caller reads it.
fn controls(shell: &mut Shell) -> Vec<seamwright_cmd::control::ControlInfo> {
    match call(shell, ControlRequest::ListControls) {
        Ok(ControlAnswer::Controls(list)) => list,
        other => panic!("{other:?}"),
    }
}

/// Runs frames until `pending` is answered, with a real pointer move and a real primary release
/// far from the call's place in every one of them.
fn finish_amid_real_mouse(shell: &mut Shell, pending: &super::Pending) -> super::ControlReply {
    let away = egui::pos2(900.0, 600.0);
    for _ in 0..2000 {
        if let Some(reply) = pending.lock().unwrap().take() {
            return reply;
        }
        shell.frame_with(vec![
            Event::PointerMoved(away),
            Event::PointerButton {
                pos: away,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    panic!("the call was not answered");
}

#[test]
fn a_modifier_given_in_the_call_is_held_at_the_press_and_at_the_release() {
    let mut shell = Shell::start_real_rate();
    let seen = ButtonLog::default();
    shell.context().add_plugin(Buttons(Arc::clone(&seen)));
    call(&mut shell, with(shift_held(), click_at([600.0, 500.0]))).unwrap();
    let shift = egui::Modifiers::SHIFT;
    assert_eq!(
        *seen.lock().unwrap(),
        vec![(true, shift, shift), (false, shift, shift)]
    );
}

#[test]
fn a_modifier_held_by_a_keys_call_is_held_at_the_press_and_at_the_release() {
    let mut shell = Shell::start_real_rate();
    let seen = ButtonLog::default();
    shell.context().add_plugin(Buttons(Arc::clone(&seen)));
    let chord = KeyChord::parse("Shift+A").unwrap();
    call(&mut shell, ControlRequest::Keys(KeysAction::Down(chord))).unwrap();
    call(&mut shell, mouse(click_at([600.0, 500.0]))).unwrap();
    call(&mut shell, ControlRequest::Keys(KeysAction::Up(chord))).unwrap();
    let shift = egui::Modifiers::SHIFT;
    assert_eq!(
        *seen.lock().unwrap(),
        vec![(true, shift, shift), (false, shift, shift)]
    );
}

#[test]
fn an_alt_click_on_the_canvas_reads_alt_at_the_press() {
    let mut shell = Shell::start_real_rate();
    for (corner, name) in [(0.0, "Lower"), (50.0, "Upper")] {
        let params = [
            ("width", Value::mm(100.0)),
            ("height", Value::mm(100.0)),
            ("corner", Value::Point(dvec2(corner, 0.0))),
            ("name", Value::Text(name.to_owned())),
        ];
        shell.run_pattern("pattern.create_rectangle", &params);
    }
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let at = canvas_at(&shell, dvec2(75.0, 50.0));
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    call(&mut shell, with(alt, click_at(at))).unwrap();
    for name in ["Lower", "Upper"] {
        assert_eq!(
            shell.texts_drawn(name),
            3,
            "list, canvas label and overlap list"
        );
    }
    assert!(selected(&shell).is_empty());
}

#[test]
fn a_shift_click_in_the_object_list_reads_shift_at_the_release() {
    let mut shell = Shell::start_real_rate();
    shell.run_command("scene.add_cone");
    shell.run_command("scene.add_cone");
    shell.select(&[]);
    call(&mut shell, click("Cone 1")).unwrap();
    let shifted = MouseAction::Click(Place::Control("Cone 2".into()), MouseButton::Primary);
    call(&mut shell, with(shift_held(), shifted)).unwrap();
    assert_eq!(selected(&shell), object_ids(&shell));
}

#[test]
fn a_shift_drag_with_the_rectangle_tool_draws_a_square() {
    let mut shell = Shell::start_real_rate();
    call(&mut shell, click("Rectangle Piece")).unwrap();
    let drag = MouseAction::Drag {
        points: vec![[300.0, 300.0], [400.0, 320.0], [500.0, 350.0]],
        button: MouseButton::Primary,
    };
    call(&mut shell, with(shift_held(), drag)).unwrap();
    let geometry = pattern_geometry(&shell);
    let outline = geometry.pieces()[0].outline.vertices();
    let corners: Vec<_> = outline
        .iter()
        .map(|vertex| geometry.point(*vertex).unwrap())
        .collect();
    let extent = |value: fn(&glam::DVec2) -> f64| {
        let all = corners.iter().map(value);
        all.clone().fold(f64::MIN, f64::max) - all.fold(f64::MAX, f64::min)
    };
    let (width, height) = (extent(|p| p.x), extent(|p| p.y));
    assert!(
        width > 1.0 && (width - height).abs() < 1e-6,
        "{width} by {height}"
    );
}

#[test]
fn the_real_mouse_does_not_change_what_a_click_does() {
    let mut shell = Shell::start_real_rate();
    let pending = begin(&shell, click("File"));
    assert_eq!(
        finish_amid_real_mouse(&mut shell, &pending),
        Ok(ControlAnswer::Done)
    );
    shell.step();
    assert!(shell.has_in_menu("New"));
}

#[test]
fn two_click_calls_at_one_place_are_two_clicks_for_the_toolkit() {
    let mut shell = Shell::start_real_rate();
    let doubles = Arc::new(AtomicUsize::new(0));
    shell
        .context()
        .add_plugin(DoubleClicks(Arc::clone(&doubles)));
    let at = Place::At([600.0, 500.0]);
    let click = |at: &Place| mouse(MouseAction::Click(at.clone(), MouseButton::Primary));
    call(&mut shell, click(&at)).unwrap();
    call(&mut shell, click(&at)).unwrap();
    let separate = doubles.swap(0, Ordering::SeqCst);
    let double = mouse(MouseAction::DoubleClick(at, MouseButton::Primary));
    call(&mut shell, double).unwrap();
    assert_eq!((separate, doubles.load(Ordering::SeqCst)), (0, 1));
}

/// The kinds selected after a click on a piece's corner point, a click at each of `between` and a
/// second click on that point, with the point tool. One click selects the point; a double click
/// selects the piece.
fn kinds_after_two_clicks_on_a_point(between: &[[f64; 2]]) -> Vec<String> {
    let mut shell = Shell::start_real_rate();
    let params = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &params);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    shell.press("D");
    let at = canvas_at(&shell, dvec2(100.0, 100.0));
    for place in [&[at], between, &[at]].concat() {
        call(&mut shell, mouse(click_at(place))).unwrap();
    }
    let open = shell.app().session().active_document().unwrap();
    selected(&shell)
        .iter()
        .map(|id| {
            open.editor()
                .document()
                .object(*id)
                .unwrap()
                .kind()
                .to_string()
        })
        .collect()
}

#[test]
fn two_click_calls_at_one_place_are_two_clicks_for_the_canvas() {
    assert_eq!(kinds_after_two_clicks_on_a_point(&[]), ["pattern.point"]);
}

#[test]
fn a_click_elsewhere_between_two_clicks_leaves_them_two_clicks() {
    let menu_bar = [900.0, 12.0];
    assert_eq!(
        kinds_after_two_clicks_on_a_point(&[menu_bar]),
        ["pattern.point"]
    );
}

#[test]
fn a_real_button_let_go_during_a_simulated_press_is_not_left_pressed() {
    let mut shell = Shell::start_real_rate();
    let real = |pressed| Event::PointerButton {
        pos: egui::pos2(700.0, 400.0),
        button: PointerButton::Middle,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    shell.send(real(true));
    let held = Place::At([300.0, 300.0]);
    call(
        &mut shell,
        mouse(MouseAction::Press(held.clone(), MouseButton::Primary)),
    )
    .unwrap();
    shell.send(real(false));
    call(
        &mut shell,
        mouse(MouseAction::Release(held, MouseButton::Primary)),
    )
    .unwrap();
    shell.step();
    let down = shell
        .context()
        .input(|input| input.pointer.button_down(PointerButton::Middle));
    assert!(!down);
}

#[test]
fn a_wheel_call_acts_where_it_says_and_ends_with_the_scrolling() {
    let mut shell = Shell::start_real_rate();
    let seen = Arc::new(Mutex::new(Vec::new()));
    shell.context().add_plugin(WheelAt(Arc::clone(&seen)));
    let wheel = MouseAction::Wheel {
        at: Place::At([400.0, 300.0]),
        by: [0.0, -120.0],
    };
    let pending = begin(&shell, mouse(wheel));
    assert_eq!(
        finish_amid_real_mouse(&mut shell, &pending),
        Ok(ControlAnswer::Done)
    );
    let scrolling = shell.context().input(|input| input.is_scrolling());
    let at = Some(egui::pos2(400.0, 300.0));
    assert_eq!(
        (seen.lock().unwrap().first().copied(), scrolling),
        (Some(at), false)
    );
}

#[test]
fn the_clipboard_chords_work_in_a_text_field_in_each_spelling() {
    let spellings: &[&str] = if cfg!(target_os = "macos") {
        &["Mod"]
    } else {
        &["Mod", "Ctrl"]
    };
    for held in spellings {
        let mut shell = Shell::start();
        call(&mut shell, click("Snap Step…")).unwrap();
        call(&mut shell, press("Mod+A")).unwrap();
        let typed = ControlRequest::Keys(KeysAction::Type("12".into()));
        call(&mut shell, typed).unwrap();
        call(&mut shell, press("Mod+A")).unwrap();
        call(&mut shell, press(&format!("{held}+C"))).unwrap();
        assert_eq!(shell.copied_text().as_deref(), Some("12"), "{held}+C");
        call(&mut shell, press(&format!("{held}+X"))).unwrap();
        shell.step();
        assert_eq!(
            shell.field_text("Snap Step…").as_deref(),
            Some(""),
            "{held}+X"
        );
        call(&mut shell, press(&format!("{held}+V"))).unwrap();
        shell.step();
        assert_eq!(
            shell.field_text("Snap Step…").as_deref(),
            Some("12"),
            "{held}+V"
        );
    }
}

#[test]
fn the_list_of_controls_names_the_panels_with_their_places() {
    let mut shell = Shell::start();
    let list = controls(&mut shell);
    let panel = |name: &str| list.iter().find(|c| c.name == name && c.kind == "panel");
    let canvas = panel("Pattern canvas").expect("the pattern canvas is listed");
    let objects = panel("Objects").expect("the object list panel is listed");
    assert!(
        canvas.rect[2] > 100.0 && canvas.rect[3] > 100.0,
        "{canvas:?}"
    );
    assert!(
        objects.rect[2] > 50.0 && objects.rect[3] > 50.0,
        "{objects:?}"
    );
    shell.show_panel("view3d.main");
    let list = controls(&mut shell);
    let view = list
        .iter()
        .find(|c| c.name == "3D view" && c.kind == "panel");
    assert!(view.is_some_and(|view| view.rect[2] > 100.0 && view.rect[3] > 100.0));
}

/// The hidden-handles line is listed as a status control a caller can read.
#[test]
fn the_hidden_handles_line_is_listed_as_a_status_control() {
    let mut shell = Shell::start_real_rate();
    shell.show_panel("view3d.main");
    shell.run_command("scene.add_cube");
    let cube = object_ids(&shell)[0];
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![cube]))]);
    shell.select(&[cube]);
    let listed = controls(&mut shell);
    assert!(
        listed
            .iter()
            .any(|c| c.name == "The selection is locked." && c.kind == "status"),
        "{listed:?}"
    );
}

/// During a handle drag the readout is listed as a status control a caller can read.
#[test]
fn the_drag_readout_is_listed_as_a_status_control() {
    let mut shell = Shell::start_real_rate();
    shell.show_panel("view3d.main");
    shell.run_command("scene.add_cone");
    let cone = object_ids(&shell)[0];
    let (centre, unit) = crate::fixtures::centre_and_unit(&shell, cone);
    let from = shell.view3d_point(centre + glam::DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + glam::DVec3::X * (60.0 * unit + 47.0));
    shell.press_view3d(from, true);
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
    let listed = controls(&mut shell);
    assert!(
        listed
            .iter()
            .any(|c| c.name == "50.00 mm" && c.kind == "status"),
        "{listed:?}"
    );
}
