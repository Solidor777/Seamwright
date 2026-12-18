// SPDX-License-Identifier: GPL-3.0-only
//! Tests of box select in the 3D view: what a dragged rectangle takes, and when a drag is only a
//! click.

use egui::vec2;
use glam::DVec2;
use glam::{DVec3, dvec3};
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::{ObjectId, ParamValues, Value};
use seamwright_sim::CMD_SIMULATE;

use super::cloth::{shell_with_piece, the_piece};
use super::grab::snapshot_with_steps;
use super::picking::{add, lock, selected, shell_with_view};
use crate::fixtures::{Shell, object_ids};
use crate::view3d::{CMD_GIZMO_MOVE, CMD_PIN_TOOL, CMD_SELECT_TOOL};

/// Adds a cube at (-300, 0, 0) mm and a sphere at (300, 150, 0) mm with their default sizes,
/// clears the selection and returns their ids.
fn two_objects(shell: &mut Shell) -> (ObjectId, ObjectId) {
    let cube = add(shell, "cube", dvec3(-300.0, 0.0, 0.0), None);
    let sphere = add(shell, "sphere", dvec3(300.0, 150.0, 0.0), None);
    shell.select(&[]);
    (cube, sphere)
}

/// The screen position of the world point (`x`, `y`, `z`) in millimetres.
fn screen(shell: &Shell, x: f64, y: f64, z: f64) -> egui::Pos2 {
    shell.view3d_point(dvec3(x, y, z))
}

/// Drags a square box of half side `half` points around `at` in 5 steps, with Shift when
/// `shift` is set.
fn box_over(shell: &mut Shell, at: egui::Pos2, half: f32, shift: bool) {
    let (from, to) = (at - vec2(half, half), at + vec2(half, half));
    if shift {
        shell.drag_view3d_shift(from, to, 5);
    } else {
        shell.drag_view3d(from, to, false, 5);
    }
}

/// A box from empty space around both primitives selects them, with Select and with Move.
#[test]
fn a_box_from_empty_space_selects_two_primitives_with_select_and_with_move() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    for tool in [CMD_SELECT_TOOL, CMD_GIZMO_MOVE] {
        shell.run_command(tool);
        shell.select(&[]);
        let (from, to) = (
            screen(&shell, -600.0, 600.0, 0.0),
            screen(&shell, 600.0, -100.0, 0.0),
        );
        shell.drag_view3d(from, to, false, 5);
        assert_eq!(selected(&shell), vec![cube, sphere], "{tool}");
    }
}

/// A box that only reaches one corner of the cube selects the cube.
#[test]
fn a_box_over_one_corner_selects_the_cube() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    shell.select(&[]);
    let corner = screen(&shell, 100.0, 200.0, 100.0);
    shell.drag_view3d(
        corner + vec2(40.0, -40.0),
        corner + vec2(-6.0, 6.0),
        false,
        5,
    );
    assert_eq!(selected(&shell), vec![cube]);
}

/// A box takes a primitive that another one hides at the box's place.
#[test]
fn a_box_selects_a_primitive_hidden_behind_another() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let ball = add(&mut shell, "sphere", dvec3(0.0, 60.0, -200.0), Some(40.0));
    shell.select(&[]);
    let at = screen(&shell, 0.0, 60.0, -200.0);
    shell.click_view3d(at, false);
    assert_eq!(
        selected(&shell),
        vec![cube],
        "the cube hides the ball at this point"
    );
    shell.select(&[]);
    box_over(&mut shell, at, 8.0, false);
    assert!(selected(&shell).contains(&ball));
}

/// With Shift held at the release, the boxed objects follow the current selection.
#[test]
fn shift_adds_the_boxed_objects_to_the_selection() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    shell.select(&[cube]);
    let at = screen(&shell, 300.0, 150.0, 0.0);
    box_over(&mut shell, at, 20.0, true);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

/// A box that touches nothing clears the selection.
#[test]
fn a_box_over_nothing_clears_the_selection() {
    let mut shell = shell_with_view();
    let (cube, _) = two_objects(&mut shell);
    shell.select(&[cube]);
    let at = screen(&shell, 0.0, 700.0, 0.0);
    box_over(&mut shell, at, 20.0, false);
    assert!(selected(&shell).is_empty());
}

/// A locked primitive is left out of a box.
#[test]
fn a_box_leaves_out_a_locked_primitive() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    lock(&mut shell, cube);
    shell.select(&[]);
    shell.drag_view3d(
        screen(&shell, -600.0, 600.0, 0.0),
        screen(&shell, 600.0, -100.0, 0.0),
        false,
        5,
    );
    assert_eq!(selected(&shell), vec![sphere]);
}

/// A box takes a piece, and never a pin.
#[test]
fn a_box_takes_a_piece_but_not_its_pin() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    let pin = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("at", Value::Point3(dvec3(0.0, 600.0, 300.0))),
    ];
    shell.run_pattern("sim.add_pin", &pin);
    shell.select(&[]);
    let rect = shell.app().view3d_rect().unwrap();
    shell.drag_view3d(
        rect.min + vec2(5.0, 5.0),
        rect.max - vec2(5.0, 5.0),
        false,
        5,
    );
    assert_eq!(selected(&shell), vec![piece]);
}

/// Escape during the drag drops the box and keeps the selection and the tool.
#[test]
fn escape_drops_the_box_and_keeps_the_selection() {
    let mut shell = shell_with_view();
    let (cube, _) = two_objects(&mut shell);
    shell.select(&[cube]);
    let (from, to) = (
        screen(&shell, 0.0, 700.0, 0.0),
        screen(&shell, 600.0, -100.0, 0.0),
    );
    shell.press_view3d(from, false);
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
    shell.press("Escape");
    shell.release_view3d(to);
    assert_eq!(selected(&shell), vec![cube]);
    let check = shell
        .app()
        .session()
        .check_state(&CommandId::parse(CMD_GIZMO_MOVE).unwrap());
    assert_eq!(check, Some((CheckKind::Choice, true)));
}

/// Escape before the box has become real drops it too: the drag that follows draws no box and
/// its release selects nothing new.
#[test]
fn escape_before_the_box_is_real_drops_it() {
    let mut shell = shell_with_view();
    let (cube, _) = two_objects(&mut shell);
    shell.select(&[cube]);
    let (from, to) = (
        screen(&shell, 0.0, 700.0, 0.0),
        screen(&shell, 600.0, -100.0, 0.0),
    );
    shell.press_view3d(from, false);
    shell.press("Escape");
    for step in 1..=5 {
        shell.move_view3d(from + (to - from) * (step as f32 / 5.0));
    }
    shell.release_view3d(to);
    assert_eq!(selected(&shell), vec![cube]);
}

/// A press that moves 3 points is a click: it selects the nearest object only, where a box there
/// would also take the ball the cube hides. The frames are short so the press is not held long
/// enough to be a long press.
#[test]
fn a_three_point_drag_is_a_click() {
    let mut shell = Shell::start_with_frames_of(0.01);
    shell.show_panel("view3d.main");
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    add(&mut shell, "sphere", dvec3(0.0, 60.0, -200.0), Some(40.0));
    shell.select(&[]);
    let at = screen(&shell, 0.0, 60.0, -200.0);
    shell.drag_view3d(at, at + vec2(3.0, 0.0), false, 3);
    assert_eq!(selected(&shell), vec![cube]);
}

/// With the Pin tool active a drag starts no box and adds nothing.
#[test]
fn with_pin_active_a_drag_selects_nothing() {
    let mut shell = shell_with_view();
    two_objects(&mut shell);
    shell.run_command(CMD_PIN_TOOL);
    let objects = object_ids(&shell).len();
    shell.drag_view3d(
        screen(&shell, -600.0, 600.0, 0.0),
        screen(&shell, 600.0, -100.0, 0.0),
        false,
        5,
    );
    assert!(selected(&shell).is_empty());
    assert_eq!(object_ids(&shell).len(), objects);
}

/// A box dragged up and to the left takes what it covers.
#[test]
fn a_box_dragged_up_and_left_selects_what_it_covers() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    shell.drag_view3d(
        screen(&shell, 600.0, -100.0, 0.0),
        screen(&shell, -600.0, 600.0, 0.0),
        false,
        5,
    );
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

/// A box released below the view takes what it covers.
#[test]
fn a_box_released_outside_the_view_selects_what_it_covers() {
    let mut shell = shell_with_view();
    let (cube, sphere) = two_objects(&mut shell);
    let rect = shell.app().view3d_rect().unwrap();
    let from = screen(&shell, -600.0, 600.0, 0.0);
    let to = egui::pos2(screen(&shell, 600.0, -100.0, 0.0).x, rect.max.y + 30.0);
    shell.drag_view3d(from, to, false, 5);
    assert_eq!(selected(&shell), vec![cube, sphere]);
}

/// A box during a run takes the piece the run draws.
#[test]
fn timed_a_box_during_a_simulation_selects_the_running_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[]);
    shell.run(CMD_SIMULATE, ParamValues::new());
    snapshot_with_steps(&mut shell);
    let rect = shell.app().view3d_rect().unwrap();
    shell.drag_view3d(
        rect.min + vec2(5.0, 5.0),
        rect.max - vec2(5.0, 5.0),
        false,
        5,
    );
    assert_eq!(selected(&shell), vec![piece]);
}

/// A box that becomes real in the frame of its release selects what it covers, so the release is
/// not also a click that selects only the nearer of two objects. The travel is inside the
/// distance egui counts as a click.
#[test]
fn a_box_made_and_released_in_one_frame_is_not_also_a_click() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let ball = add(&mut shell, "sphere", dvec3(0.0, 60.0, -200.0), Some(40.0));
    shell.select(&[]);
    let at = screen(&shell, 0.0, 60.0, -200.0);
    shell.press_view3d(at - vec2(1.8, 1.8), true);
    shell.move_and_release_view3d(at + vec2(1.8, 1.8));
    assert_eq!(selected(&shell), vec![cube, ball]);
}
