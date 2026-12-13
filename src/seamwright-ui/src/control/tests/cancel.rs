// SPDX-License-Identifier: GPL-3.0-only
//! Tests of drags that a call cuts short, of a press that waits when its caller goes away and of
//! the system clipboard for a script's Paste.

use glam::{DVec3, dvec2};
use seamwright_cmd::control::{
    ControlError, ControlReply, ControlRequest, MouseAction, MouseButton, Place,
};
use seamwright_doc::{ObjectId, ParamValues};

use super::commands::copied_piece_text;
use super::{Pending, begin, button_down, call, drag, finish, mouse, press};
use crate::fixtures::{
    Shell, centre_and_unit, length, pattern_geometry, piece_count, shell_rect, triple, undo_len,
};
use crate::view3d::CMD_TRANSFORM_TOOL;

/// Asserts that `reply` is a refusal.
fn assert_refused(reply: ControlReply) {
    assert!(matches!(reply, Err(ControlError::Refused(_))), "{reply:?}");
}

/// A request that turns the tool `tool` on.
fn start_tool(tool: &str) -> ControlRequest {
    ControlRequest::SetTool {
        tool: tool.to_owned(),
        on: true,
        options: ParamValues::new(),
    }
}

/// The points of a drag that starts at `from` and goes right, one per frame, four points apart.
fn rightwards(from: egui::Pos2) -> Vec<[f64; 2]> {
    (0..60)
        .map(|i| [f64::from(from.x) + f64::from(i) * 4.0, f64::from(from.y)])
        .collect()
}

/// A shell with the 3D view in front, a cone selected and the Transform tool on, and the window
/// position of the cone's X arrow.
fn cone_shell(tool: Option<&str>) -> (Shell, ObjectId, egui::Pos2) {
    let mut shell = Shell::start();
    if let Some(tool) = tool {
        call(&mut shell, start_tool(tool)).unwrap();
    }
    shell.show_panel("view3d.main");
    shell.run_command("scene.add_cone");
    let cone = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects()
        .last()
        .unwrap()
        .id();
    shell.select(&[cone]);
    shell.run_command(CMD_TRANSFORM_TOOL);
    let (centre, unit) = centre_and_unit(&shell, cone);
    let arrow = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    (shell, cone, arrow)
}

/// Starts a long drag from `from`, runs frames until the button is down and the drag has moved,
/// and returns the call.
fn drag_part_way(shell: &mut Shell, from: egui::Pos2) -> Pending {
    let pending = begin(shell, drag(&rightwards(from)));
    for _ in 0..12 {
        shell.frame();
    }
    assert!(button_down(shell), "the drag holds the button");
    pending
}

/// The pointer-moving drag of the cone's arrow that a call cuts short puts the cone back and leaves
/// no undo step, also while a canvas tool is running: the tool keeps the Escape press for itself
/// only when no drag is running.
#[test]
fn a_cut_short_3d_drag_puts_the_cone_back_while_a_canvas_tool_runs() {
    let (mut shell, cone, arrow) = cone_shell(Some("pattern.polygon"));
    assert!(shell.app().session().active_tool().is_some());
    let steps = undo_len(&shell);
    let pending = drag_part_way(&mut shell, arrow);
    assert_ne!(triple(&shell, cone, "position"), DVec3::ZERO);
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(undo_len(&shell), steps);
    assert!(!button_down(&shell));
}

/// The same cut-short drag puts the cone back while a text field has the keyboard focus.
#[test]
fn a_cut_short_3d_drag_puts_the_cone_back_while_a_text_field_has_the_focus() {
    let (mut shell, cone, arrow) = cone_shell(None);
    let before_typing = undo_len(&shell);
    shell.type_into("Radius", "12");
    assert!(shell.context().text_edit_focused());
    let pending = drag_part_way(&mut shell, arrow);
    assert_ne!(triple(&shell, cone, "position"), DVec3::ZERO);
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    // The press on the 3D view commits the typed radius as one step; the drag adds none.
    assert_eq!(undo_len(&shell), before_typing + 1);
}

/// A drag of a number field in the Properties panel that a call cuts short puts the value back and
/// leaves no undo step.
#[test]
fn a_cut_short_drag_of_a_number_field_puts_the_value_back() {
    let (mut shell, cone, _) = cone_shell(None);
    let radius = length(&shell, cone, "radius");
    let steps = undo_len(&shell);
    let from = shell.rect_of("Radius").center();
    let pending = drag_part_way(&mut shell, from);
    assert_ne!(
        length(&shell, cone, "radius"),
        radius,
        "the drag changes the radius"
    );
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(length(&shell, cone, "radius"), radius);
    assert_eq!(undo_len(&shell), steps);
}

/// A drag of a number field in the Properties panel that a call cuts short also while a canvas tool
/// runs.
#[test]
fn a_cut_short_number_field_drag_puts_the_value_back_while_a_canvas_tool_runs() {
    let (mut shell, cone, _) = cone_shell(Some("pattern.polygon"));
    assert!(shell.app().session().active_tool().is_some());
    let radius = length(&shell, cone, "radius");
    let steps = undo_len(&shell);
    let from = shell.rect_of("Radius").center();
    let pending = drag_part_way(&mut shell, from);
    assert_ne!(
        length(&shell, cone, "radius"),
        radius,
        "the drag changes the radius"
    );
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(length(&shell, cone, "radius"), radius);
    assert_eq!(undo_len(&shell), steps);
}

/// A drag from a ruler into the canvas that a call cuts short adds no guide.
#[test]
fn a_cut_short_drag_from_a_ruler_adds_no_guide() {
    let mut shell = Shell::start();
    let before = (pattern_geometry(&shell).guides().len(), undo_len(&shell));
    let view = shell.app().canvas_status().unwrap().view;
    let from = shell.canvas_screen_of(view.to_world(dvec2(120.0, 10.0)));
    let pending = begin(
        &shell,
        drag(
            &(0..60)
                .map(|i| [f64::from(from.x), f64::from(from.y) + f64::from(i) * 4.0])
                .collect::<Vec<_>>(),
        ),
    );
    for _ in 0..12 {
        shell.frame();
    }
    assert!(button_down(&shell));
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.step();
    assert_eq!(
        (pattern_geometry(&shell).guides().len(), undo_len(&shell)),
        before
    );
}

/// A press that waits for the double-click gap when its caller goes away is refused and never
/// runs.
#[test]
fn a_press_waiting_for_the_double_click_gap_is_refused_when_its_caller_goes_away() {
    let mut shell = Shell::start_real_rate();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.run_command("canvas.zoom_fit");
    let centre = shell.canvas_screen_of(dvec2(100.0, 100.0));
    let at = Place::At([f64::from(centre.x), f64::from(centre.y)]);
    let click = || mouse(MouseAction::Click(at.clone(), MouseButton::Primary));
    call(&mut shell, click()).unwrap();
    shell.select(&[]);
    let pending = begin(&shell, click());
    for _ in 0..4 {
        shell.frame();
    }
    assert!(
        pending.lock().unwrap().is_none(),
        "the call waits for the gap"
    );
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    shell.advance(2.0);
    shell.step();
    let selected = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .selection()
        .ids()
        .len();
    assert_eq!(selected, 0, "the click never ran");
}

/// A release refuses only the press that waits for the double-click gap: the key press queued
/// behind it still runs and later calls are still answered.
#[test]
fn a_release_keeps_the_key_press_queued_behind_a_waiting_press() {
    let mut shell = Shell::start_real_rate();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    shell.run_command("canvas.zoom_fit");
    let centre = shell.canvas_screen_of(dvec2(100.0, 100.0));
    let at = Place::At([f64::from(centre.x), f64::from(centre.y)]);
    let click = || mouse(MouseAction::Click(at.clone(), MouseButton::Primary));
    call(&mut shell, click()).unwrap();
    let waiting = begin(&shell, click());
    let queued = begin(&shell, press("Mod+A"));
    shell.frame();
    shell.frame();
    assert!(
        waiting.lock().unwrap().is_none(),
        "the click waits for the gap"
    );
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &waiting));
    finish(&mut shell, &queued).unwrap();
    call(&mut shell, press("Mod+A")).unwrap();
}

/// A release that cuts a drag short keeps the key press queued behind it, and later calls are still
/// answered.
#[test]
fn a_release_keeps_the_key_press_queued_behind_a_cut_short_drag() {
    let (mut shell, _, arrow) = cone_shell(None);
    let pending = drag_part_way(&mut shell, arrow);
    let queued = begin(&shell, press("Mod+A"));
    shell.frame();
    shell.frame();
    shell.app().control().release_held();
    assert_refused(finish(&mut shell, &pending));
    finish(&mut shell, &queued).unwrap();
    call(&mut shell, press("Mod+A")).unwrap();
}

/// The command Paste of a script reads the system clipboard while a text field has the focus.
#[test]
fn run_command_paste_works_while_a_text_field_has_the_focus() {
    let text = copied_piece_text();
    let (mut shell, _, _) = cone_shell(None);
    shell.set_system_clipboard(&text);
    shell.type_into("Radius", "12");
    assert!(shell.context().text_edit_focused());
    call(&mut shell, super::commands::run("pattern.paste")).unwrap();
    assert_eq!(piece_count(&shell), 1);
}

/// The command Paste of a script reads the system clipboard while the command palette is open.
#[test]
fn run_command_paste_works_while_the_palette_is_open() {
    let text = copied_piece_text();
    let mut shell = Shell::start();
    shell.set_system_clipboard(&text);
    shell.press("Mod+Shift+P");
    assert!(shell.app().palette_labels().is_some());
    call(&mut shell, super::commands::run("pattern.paste")).unwrap();
    assert_eq!(piece_count(&shell), 1);
}

/// Turning on the tool labelled Paste reads the system clipboard, as a person's start of it does,
/// and not the program's older copy.
#[test]
fn set_tool_paste_takes_the_system_clipboards_fragment() {
    let text = copied_piece_text();
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(30.0, 30.0));
    shell.press("Mod+C");
    assert_ne!(shell.copied_text().unwrap(), text);
    shell.set_system_clipboard(&text);
    call(&mut shell, start_tool("pattern.paste_here")).unwrap();
    let held = shell
        .app()
        .session()
        .clipboard()
        .map(|fragment| fragment.to_json());
    assert_eq!(held.as_deref(), Some(text.as_str()));
}
