// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of how Simulate, edits, undo, save, close and Reset behave together: each
//! test drives the real application with positional pointer events and key presses and reads
//! what the window drew or what the document holds.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Modifiers;
use glam::{DVec3, dvec2};
use seamwright_cmd::{CheckKind, CommandId};
use seamwright_doc::cloth::{ClothKinds, ClothView};
use seamwright_doc::pattern::{PatternGeometry, PieceView, Placement};
use seamwright_doc::{ObjectId, Value};
use seamwright_sim::{CMD_SIMULATE, FlatMeshes, SimMode, Snapshot, TIME_STEP_S, piece_cloths};

use super::exit_cases::click_menu;
use crate::Icon;
use crate::button_row::{HOLD_SECONDS, checked_icon};
use crate::fixtures::{FakeDialogs, Shell, piece_bounds, scratch_dir, shell_rect, undo_len};

/// The longest any wait for the worker lasts, in seconds.
const WAIT_BOUND_S: u64 = 10;

/// The longest a wait that only sets a test up lasts, in seconds.
const SETUP_BOUND_S: u64 = 60;

/// The side of the square piece that drapes over the cube, in millimetres.
const BIG_MM: f64 = 500.0;

/// The height of the level big piece above the ground, in millimetres.
const BIG_HEIGHT_MM: f64 = 400.0;

/// The side of the small square piece that rests on the cube top, in millimetres.
const SMALL_MM: f64 = 100.0;

/// The height of the level small piece above the ground, in millimetres: 3 mm above the cube
/// top, so the piece lands at once and settles quickly.
const SMALL_HEIGHT_MM: f64 = 203.0;

/// A shell with the 3D view in front, a cube on the ground and a square piece of side
/// `side_mm` lying level `height_mm` above the ground over the cube, selected. Returns the shell,
/// its file dialogs and the piece.
fn scene(side_mm: f64, height_mm: f64) -> (Shell, FakeDialogs, ObjectId) {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(side_mm, side_mm));
    shell.run_command("scene.add_cube");
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(
                -side_mm / 2.0,
                height_mm,
                side_mm / 2.0,
            ))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(
                -std::f64::consts::FRAC_PI_2,
                0.0,
                0.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &placement);
    shell.select(&[piece]);
    (shell, dialogs, piece)
}

/// The scene of the big piece over the cube.
fn big_scene() -> (Shell, FakeDialogs, ObjectId) {
    scene(BIG_MM, BIG_HEIGHT_MM)
}

/// Runs frames until `done` is true; fails the test after the wait bound.
fn wait_until(shell: &mut Shell, what: &str, mut done: impl FnMut(&mut Shell) -> bool) {
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        if done(shell) {
            return;
        }
        assert!(
            Instant::now() < bound,
            "{what} did not happen within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The latest snapshot of the active document's run, if any.
pub(super) fn snapshot(shell: &Shell) -> Option<Arc<Snapshot>> {
    let handle = shell.app().session().active()?;
    shell.app().sim().snapshot(handle)
}

/// Runs frames until the run's latest snapshot has taken at least `steps` steps.
fn wait_for_steps(shell: &mut Shell, steps: u64) -> Arc<Snapshot> {
    wait_until(shell, "the steps", |shell| {
        snapshot(shell).is_some_and(|snapshot| snapshot.steps >= steps)
    });
    snapshot(shell).unwrap()
}

/// Whether Simulate is checked.
pub(super) fn simulate_on(shell: &Shell) -> bool {
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
}

/// Whether the active document has a run going.
pub(super) fn running(shell: &Shell) -> bool {
    let handle = shell.app().session().active().unwrap();
    shell.app().sim().is_running(handle)
}

/// Clicks the Simulate button of the 3D view with the pointer.
pub(super) fn click_simulate(shell: &mut Shell) {
    let at = shell.rect_of("Simulate").center();
    shell.click_view3d(at, false);
}

/// Turns Simulate off with a click when it is on, so no worker outlives the test.
pub(super) fn stop(shell: &mut Shell) {
    if simulate_on(shell) {
        click_simulate(shell);
    }
    assert!(!running(shell));
}

/// The vertex positions of the first cloth the 3D view drew, in millimetres.
fn drawn(shell: &Shell) -> Vec<DVec3> {
    shell.app().view3d_drawn().unwrap().0.cloths[0]
        .positions()
        .to_vec()
}

/// The lowest y of `positions`, in millimetres.
fn lowest(positions: &[DVec3]) -> f64 {
    positions.iter().map(|p| p.y).fold(f64::MAX, f64::min)
}

/// The largest distance between matching vertices of `a` and `b`, in millimetres.
fn largest_move(a: &[DVec3], b: &[DVec3]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(p, q)| p.distance(*q))
        .fold(0.0, f64::max)
}

/// The stored cloths of the active document.
pub(super) fn stored_cloths(shell: &Shell) -> Vec<ClothView> {
    let open = shell.app().session().active_document().unwrap();
    let kinds = ClothKinds::new();
    let objects = open.editor().document().objects_of_kind(&kinds.cloth);
    objects
        .map(|object| ClothView::read(object).unwrap())
        .collect()
}

/// The number of vertices the flat mesh of the only piece has.
fn flat_vertex_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    cloths[0].positions.len()
}

/// Presses the Simulate button, holds it for longer than the hold time so the pop-up opens, and
/// lets go; the pop-up stays open.
pub(super) fn hold_simulate(shell: &mut Shell) {
    let at = shell.rect_of("Simulate").center();
    shell.press_view3d(at, false);
    shell.advance(HOLD_SECONDS + 0.1);
    shell.release_view3d(at);
}

/// The icon the Simulate button shows.
fn shown_icon(shell: &Shell) -> Option<Icon> {
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    let choices = shell.app().ui_registry().toolbar_hold_choices(&command);
    checked_icon(shell.app().session(), choices)
}

/// A click on Simulate turns it on and the cloth falls: the lowest drawn vertex drops at least
/// 20 mm within the bound.
#[test]
fn timed_clicking_simulate_makes_the_cloth_fall() {
    let (mut shell, _dialogs, _piece) = big_scene();
    let start = lowest(&drawn(&shell));
    click_simulate(&mut shell);
    assert!(simulate_on(&shell));
    wait_until(&mut shell, "the fall", |shell| {
        lowest(&drawn(shell)) <= start - 20.0
    });
    stop(&mut shell);
}

/// Turning Simulate off again stores the drape as one undo step.
#[test]
fn timed_clicking_simulate_again_records_one_undo_step() {
    let (mut shell, _dialogs, _piece) = big_scene();
    let steps = undo_len(&shell);
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    assert_eq!(
        undo_len(&shell),
        steps,
        "a run records nothing while it runs"
    );
    click_simulate(&mut shell);
    assert!(!simulate_on(&shell));
    assert_eq!(undo_len(&shell), steps + 1);
}

/// Typing the three fields of the 3D position of a selected piece moves the drawn cloth.
#[test]
fn typing_a_3d_position_in_the_property_panel_moves_the_piece() {
    let (mut shell, _dialogs, _piece) = big_scene();
    let before = drawn(&shell);
    shell.enter_value("Position X", "0");
    shell.enter_value("Position Y", "600");
    shell.enter_value("Position Z", "0");
    shell.step();
    let after = drawn(&shell);
    assert_eq!(before.len(), after.len());
    let (low, high) = (lowest(&before), lowest(&after));
    assert!((low - BIG_HEIGHT_MM).abs() < 1e-6, "{low}");
    assert!((high - 600.0).abs() < 1e-6, "{high}");
    let first = after[0];
    assert!((first - before[0] - DVec3::new(250.0, 200.0, -250.0)).length() < 1e-6);
}

/// A drag of the piece in the 2D view while Simulate is on is a rigid motion: the piece moves in
/// one undo step, Simulate stays on and the cloth the run draws next is where it was, to within
/// 5 mm.
#[test]
fn timed_moving_a_piece_in_the_2d_view_while_simulating_keeps_it_running_and_still() {
    let (mut shell, _dialogs, piece) = scene(SMALL_MM, SMALL_HEIGHT_MM);
    click_simulate(&mut shell);
    wait_until(&mut shell, "the cloth to settle", |shell| {
        snapshot(shell).is_some_and(|snapshot| snapshot.steps > 0 && snapshot.settled)
    });
    let before = snapshot(&shell).unwrap();
    let steps = undo_len(&shell);
    let bounds = piece_bounds(&shell, piece);
    shell.show_panel("canvas.pattern");
    let middle = dvec2(SMALL_MM / 2.0, SMALL_MM / 2.0);
    shell.canvas_drag(middle, middle + dvec2(60.0, 30.0), Modifiers::default());
    shell.show_panel("view3d.main");
    let shifted = piece_bounds(&shell, piece).min - bounds.min;
    assert!(shifted.length() > 10.0, "the piece moved by {shifted}");
    assert_eq!(
        undo_len(&shell),
        steps + 2,
        "the run's drape and one move are the new undo steps"
    );
    assert!(simulate_on(&shell));
    wait_until(&mut shell, "the restarted run", |shell| {
        snapshot(shell).is_some_and(|now| !Arc::ptr_eq(&now, &before) && now.steps > 0)
    });
    assert!(simulate_on(&shell) && running(&shell));
    let now = snapshot(&shell).unwrap();
    let moved = largest_move(&before.pieces[0].1, &now.pieces[0].1);
    assert!(moved < 5.0, "the cloth jumped by {moved} mm");
    stop(&mut shell);
}

/// Dragging a corner in the 2D view while Simulate is on is a 2D edit: Simulate turns off and no
/// run is left.
#[test]
fn timed_editing_a_corner_while_simulating_turns_simulate_off() {
    let (mut shell, _dialogs, _piece) = scene(SMALL_MM, SMALL_HEIGHT_MM);
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 1);
    shell.show_panel("canvas.pattern");
    shell.press("D");
    let corner = dvec2(SMALL_MM, SMALL_MM);
    shell.canvas_drag(corner, corner + dvec2(20.0, 15.0), Modifiers::default());
    shell.show_panel("view3d.main");
    assert!(!simulate_on(&shell));
    assert!(!running(&shell));
}

/// With the resume preference on, the same 2D edit turns Simulate back on.
#[test]
fn timed_the_resume_preference_turns_simulate_back_on_after_a_2d_edit() {
    let (mut shell, _dialogs, _piece) = scene(SMALL_MM, SMALL_HEIGHT_MM);
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Simulation");
    shell.click("Resume after 2D edits");
    assert!(shell.app().preferences().resume_simulation);
    shell.press("Escape");
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 1);
    shell.show_panel("canvas.pattern");
    shell.press("D");
    let corner = dvec2(SMALL_MM, SMALL_MM);
    shell.canvas_drag(corner, corner + dvec2(20.0, 15.0), Modifiers::default());
    shell.show_panel("view3d.main");
    wait_until(&mut shell, "Simulate back on", |shell| {
        simulate_on(shell) && running(shell)
    });
    stop(&mut shell);
}

/// Ctrl+Z while Simulate is on turns it off and returns the flat cloth; Ctrl+Shift+Z brings
/// the drape back.
#[test]
fn timed_undo_while_simulating_returns_the_cloth_and_turns_simulate_off() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 48);
    shell.press("Mod+Z");
    assert!(!simulate_on(&shell));
    assert!(!running(&shell));
    let flat = drawn(&shell);
    assert!(flat.iter().all(|p| (p.y - BIG_HEIGHT_MM).abs() < 1e-6));
    shell.press("Mod+Shift+Z");
    let draped = drawn(&shell);
    assert!(lowest(&draped) < BIG_HEIGHT_MM - 5.0, "{}", lowest(&draped));
    assert!(!simulate_on(&shell));
}

/// The Redo button is enabled after an undo and disabled while Simulate is on.
#[test]
fn timed_redo_is_disabled_while_simulating() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    shell.press("Mod+Z");
    assert!(shell.is_enabled("Redo"));
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 1);
    assert!(!shell.is_enabled("Redo"));
    stop(&mut shell);
}

/// Save As while Simulate is on writes the drape and leaves the run going; the file opens in a
/// new window with the drape in it.
#[test]
fn timed_saving_while_simulating_saves_the_drape_and_keeps_running() {
    let (mut shell, dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    let seen = wait_for_steps(&mut shell, 48).steps;
    let path = shell.root().join("drape.seamwright");
    dialogs.answer_save(Some(path.clone()));
    click_menu(&mut shell, "seamwright.save_as");
    assert!(path.is_file());
    assert!(simulate_on(&shell) && running(&shell));
    wait_for_steps(&mut shell, seen + 24);

    let opened = Shell::start_with_document(std::fs::read(&path).unwrap());
    let cloths = stored_cloths(&opened);
    assert_eq!(cloths.len(), 1);
    assert!(lowest(&cloths[0].positions) < BIG_HEIGHT_MM - 5.0);
    stop(&mut shell);
}

/// Closing a saved document while Simulate is on stores the drape, which is an unsaved change,
/// so the close dialog shows.
#[test]
fn timed_closing_a_document_while_simulating_asks_to_save_the_drape() {
    let (mut shell, dialogs, _piece) = big_scene();
    let path = shell.root().join("scene.seamwright");
    dialogs.answer_save(Some(path));
    click_menu(&mut shell, "seamwright.save_as");
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    click_menu(&mut shell, "seamwright.close");
    assert!(shell.has("Save and Close"));
    assert_eq!(shell.app().session().documents().count(), 1);
    shell.click("Cancel");
    stop(&mut shell);
}

/// Quitting a saved document while Simulate is on asks first, and Save All writes the drape to
/// the file before the program quits.
#[test]
fn timed_quitting_while_simulating_asks_to_save_the_drape() {
    let (mut shell, dialogs, _piece) = big_scene();
    let path = shell.root().join("scene.seamwright");
    dialogs.answer_save(Some(path.clone()));
    click_menu(&mut shell, "seamwright.save_as");
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    let editor = shell.app().session().active_document().unwrap().editor();
    assert!(!editor.is_modified(), "only the run's result is unwritten");
    click_menu(&mut shell, "shell.quit");
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
    shell.click("Save All");
    assert!(shell.app().should_close());
    let opened = Shell::start_with_document(std::fs::read(&path).unwrap());
    let cloths = stored_cloths(&opened);
    assert_eq!(cloths.len(), 1);
    assert!(lowest(&cloths[0].positions) < BIG_HEIGHT_MM - 5.0);
    stop(&mut shell);
}

/// The window's close button asks about a running drape as Quit does, and Cancel keeps the
/// program open.
#[test]
fn timed_closing_the_window_while_simulating_asks_to_save_the_drape() {
    let (mut shell, dialogs, _piece) = big_scene();
    let path = shell.root().join("scene.seamwright");
    dialogs.answer_save(Some(path));
    click_menu(&mut shell, "seamwright.save_as");
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    shell.request_close();
    assert!(shell.app().quit_asked());
    assert!(!shell.app().should_close());
    shell.click("Cancel");
    assert!(!shell.app().should_close());
    stop(&mut shell);
}

/// Reset Cloth while Simulate is on removes the stored cloth and the run goes on.
#[test]
fn timed_reset_while_simulating_removes_the_cloth_and_keeps_running() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 48);
    let at = shell.view3d_button("Reset Cloth", false).center();
    shell.click_view3d(at, false);
    assert!(simulate_on(&shell) && running(&shell));
    assert!(stored_cloths(&shell).is_empty());
    stop(&mut shell);
}

/// The placement of `piece` in the active document.
fn placement(shell: &Shell, piece: ObjectId) -> Placement {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(piece).unwrap();
    PieceView::read(object).unwrap().placement
}

/// A piece that was draped and then moved in 3D goes back, flat, to where it was draped from on a
/// click on the Reset Cloth button of the 3D view's top bar.
#[test]
fn the_bar_button_takes_a_draped_and_moved_piece_back_to_its_start() {
    let (mut shell, _dialogs, piece) = big_scene();
    let start = placement(&shell, piece);
    click_simulate(&mut shell);
    let bound = Instant::now() + Duration::from_secs(SETUP_BOUND_S);
    while snapshot(&shell).is_none_or(|snapshot| snapshot.steps < 5) {
        assert!(Instant::now() < bound, "no steps within the bound");
        std::thread::sleep(Duration::from_millis(1));
        shell.step();
    }
    click_simulate(&mut shell);
    let moved = Value::List(vec![Value::Point3(DVec3::new(300.0, 700.0, -80.0))]);
    let params = [
        ("objects", Value::RefList(vec![piece])),
        ("position", moved),
    ];
    shell.run_pattern("scene.transform", &params);
    assert_ne!(placement(&shell, piece), start);
    assert_eq!(stored_cloths(&shell).len(), 1);
    let at = shell.view3d_button("Reset Cloth", true).center();
    shell.click_view3d(at, false);
    assert_eq!(placement(&shell, piece), start);
    assert!(stored_cloths(&shell).is_empty());
}

/// While the cloth runs, thirty frames each return within 500 ms.
#[test]
fn timed_the_interface_keeps_drawing_frames_while_simulating() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    for frame in 0..30 {
        let start = Instant::now();
        shell.step();
        let took = start.elapsed();
        assert!(
            took < Duration::from_millis(500),
            "frame {frame} took {took:?}"
        );
    }
    stop(&mut shell);
}

/// Picking Animation from the pop-up makes the run take half-size steps.
#[test]
fn timed_holding_simulate_and_picking_animation_runs_at_half_the_time_step() {
    let (mut shell, _dialogs, _piece) = big_scene();
    hold_simulate(&mut shell);
    shell.click("Animation");
    assert_eq!(shown_icon(&shell), Some(Icon::PERSON_WALKING));
    click_simulate(&mut shell);
    let snapshot = wait_for_steps(&mut shell, 48);
    let expected = snapshot.steps as f64 * TIME_STEP_S / 2.0;
    assert!(
        (snapshot.time_s - expected).abs() < 1e-9,
        "{} against {expected}",
        snapshot.time_s
    );
    stop(&mut shell);
}

/// Picking Fitting while Simulate is on keeps the run on and records no undo step.
#[test]
fn timed_picking_fitting_while_simulating_keeps_the_run_on() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 1);
    let steps = undo_len(&shell);
    hold_simulate(&mut shell);
    shell.click("Fitting");
    assert_eq!(shell.app().sim().mode(), SimMode::Fitting);
    assert!(simulate_on(&shell) && running(&shell));
    assert_eq!(undo_len(&shell), steps);
    stop(&mut shell);
}

/// The picked mode is read by a new window over the same preferences folder.
#[test]
fn the_chosen_mode_survives_a_new_window() {
    let scratch = scratch_dir();
    let mut shell = Shell::start_at(&scratch, |config| config);
    shell.show_panel("view3d.main");
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(SMALL_MM, SMALL_MM));
    hold_simulate(&mut shell);
    shell.click("Fitting");
    let root = shell.quit();
    let next = Shell::start_at(&root, |config| config);
    assert_eq!(next.app().sim().mode(), SimMode::Fitting);
    assert_eq!(shown_icon(&next), Some(Icon::SHIRT));
}

/// A particle distance of 40 mm typed in the property panel meshes the piece with fewer than
/// half the vertices of 20 mm, as one undo step.
#[test]
fn typing_a_particle_distance_re_meshes_the_piece() {
    let (mut shell, _dialogs, _piece) = big_scene();
    let fine = flat_vertex_count(&shell);
    let steps = undo_len(&shell);
    shell.enter_value("Particle distance", "40");
    let coarse = flat_vertex_count(&shell);
    assert!(coarse * 2 < fine, "{coarse} against {fine}");
    assert_eq!(undo_len(&shell), steps + 1);
}

/// A particle distance typed while Simulate is on turns it off and lays the new mesh on the
/// drape.
#[test]
fn timed_typing_a_particle_distance_while_simulating_turns_simulate_off() {
    let (mut shell, _dialogs, _piece) = big_scene();
    click_simulate(&mut shell);
    wait_for_steps(&mut shell, 24);
    let before = drawn(&shell).len();
    shell.enter_value("Particle distance", "30");
    assert!(!simulate_on(&shell));
    assert!(!running(&shell));
    let cloths = stored_cloths(&shell);
    assert_eq!(cloths.len(), 1);
    assert_ne!(cloths[0].vertices.len(), before);
}
