// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the Simulate command and the run control, headless over a session with the whole
//! simulation mod. Every wait polls the latest snapshot with a bound and fails at the bound.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use seamwright_cmd::builtin::{
    CMD_CLOSE, CMD_OPEN, CMD_REDO, CMD_SAVE_AS, CMD_TRANSFORM, CMD_UNDO,
};
use seamwright_cmd::{CheckKind, CommandId, DocumentHandle, Session};
use seamwright_doc::cloth::{ClothKinds, ClothView, PinView};
use seamwright_doc::pattern::{PatternGeometry, PieceView, Placement};
use seamwright_doc::{GestureId, KindId, ObjectId, ParamName, ParamValues, QualifiedName, Value};

use super::CMD_SIMULATE;
use crate::fixtures::{
    add_pin, add_rectangle, document, pin_view, run, scratch, seam_view, select,
    set_particle_distance, sew, sim_session, snapshot, stored_positions, try_run, undo, undo_len,
};
use crate::sim_mod::MSG_NO_PIECE;
use crate::worker::tests::{FAILING, failing, failing_reason};
use crate::{
    ClothSolverDef, ClothSolverRegistry, FlatMeshes, MachineTest, SOLVER_PROCESSOR, SimControl,
    SimMode, SimScene, Snapshot, Solver, SolverChoice, flat_positions, piece_cloths, pin_places,
    sim_scene,
};

/// The longest a test waits for the worker, seconds.
const WAIT_BOUND_S: u64 = 10;

/// The parameter values `pairs` name.
fn values(pairs: &[(&str, Value)]) -> ParamValues {
    pairs
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect()
}

/// The command `id`.
fn cmd(id: &str) -> CommandId {
    CommandId::parse(id).unwrap()
}

/// A document with a 500 millimetre square piece lying level 400 millimetres up over a cube.
struct Scene {
    /// The session.
    session: Session,
    /// The control of the session's mod.
    control: SimControl,
    /// The handle of the document.
    handle: DocumentHandle,
    /// The piece.
    piece: ObjectId,
    /// The cube.
    cube: ObjectId,
}

/// Builds the scene.
fn scene() -> Scene {
    scene_with(SimControl::new())
}

/// Builds the scene in a session of the mod of `control`.
fn scene_with(control: SimControl) -> Scene {
    let mut session = sim_session(&control);
    let piece = add_rectangle(&mut session, 500.0, 500.0);
    run(&mut session, "scene.add_cube", &[]);
    let cube = document(&session)
        .objects_of_kind(&KindId::parse("scene.cube").unwrap())
        .next()
        .unwrap()
        .id();
    run(
        &mut session,
        CMD_TRANSFORM,
        &[
            ("objects", Value::RefList(vec![piece])),
            (
                "position",
                Value::List(vec![Value::Point3(DVec3::new(-250.0, 400.0, 250.0))]),
            ),
            (
                "rotation",
                Value::List(vec![Value::Rotation(DVec3::new(
                    -std::f64::consts::FRAC_PI_2,
                    0.0,
                    0.0,
                ))]),
            ),
        ],
    );
    let handle = session.active().unwrap();
    Scene {
        session,
        control,
        handle,
        piece,
        cube,
    }
}

/// Waits until the run of `handle` has taken at least `steps` steps.
fn wait_steps(control: &SimControl, handle: DocumentHandle, steps: u64) {
    wait_steps_within(control, handle, steps, WAIT_BOUND_S);
}

/// Waits at most `bound_s` seconds until the run of `handle` has taken at least `steps` steps.
fn wait_steps_within(control: &SimControl, handle: DocumentHandle, steps: u64, bound_s: u64) {
    let bound = Instant::now() + Duration::from_secs(bound_s);
    loop {
        if control
            .snapshot(handle)
            .is_some_and(|snapshot| snapshot.steps >= steps)
        {
            return;
        }
        assert!(Instant::now() < bound, "no {steps} steps within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Whether the Simulate check is on in the active document.
fn simulate_on(session: &Session) -> bool {
    matches!(
        session.check_state(&cmd(CMD_SIMULATE)),
        Some((CheckKind::Toggle, true))
    )
}

/// The stored cloths of the active document.
fn cloths(session: &Session) -> Vec<(ObjectId, ClothView)> {
    document(session)
        .objects_of_kind(&ClothKinds::new().cloth)
        .map(|object| (object.id(), ClothView::read(object).unwrap()))
        .collect()
}

/// The flat world positions of `piece`, millimetres.
fn flat(session: &Session, piece: ObjectId) -> Vec<DVec3> {
    let document = document(session);
    let geometry = PatternGeometry::build(document);
    let placement = PieceView::read(document.object(piece).unwrap())
        .unwrap()
        .placement;
    let cloth = piece_cloths(document, &geometry, &mut FlatMeshes::new())
        .into_iter()
        .find(|cloth| cloth.piece == piece)
        .unwrap();
    flat_positions(&cloth.mesh, &placement)
}

/// Moves the cube to `x` millimetres along X under `gesture`.
fn move_cube(session: &mut Session, cube: ObjectId, x: f64, gesture: Option<GestureId>) {
    let params = values(&[
        ("objects", Value::RefList(vec![cube])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(x, 0.0, 0.0))]),
        ),
    ]);
    session.run(&cmd(CMD_TRANSFORM), &params, gesture).unwrap();
}

#[test]
fn timed_simulate_on_starts_a_run_and_off_writes_one_undo_step() {
    let mut s = scene();
    let original = snapshot(&s.session);
    let flat_before = flat(&s.session, s.piece);
    let steps = undo_len(&s.session);
    run(&mut s.session, CMD_SIMULATE, &[]);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
    wait_steps(&s.control, s.handle, 24);
    let seen = s.control.snapshot(s.handle).unwrap();
    run(&mut s.session, CMD_SIMULATE, &[]);
    assert!(!s.control.is_running(s.handle));
    assert!(!simulate_on(&s.session));
    assert_eq!(undo_len(&s.session), steps + 1);
    let stored = cloths(&s.session);
    assert_eq!(stored.len(), 1);
    let positions = &stored[0].1.positions;
    assert_eq!(positions.len(), seen.pieces[0].1.len());
    assert!(
        positions
            .iter()
            .zip(&flat_before)
            .zip(&seen.pieces[0].1)
            .all(|((now, flat), earlier)| now.y < flat.y && now.y <= earlier.y + 1e-9),
        "the stored cloth is not the fallen cloth the run reached"
    );
    run(&mut s.session, CMD_UNDO, &[]);
    assert_eq!(document(&s.session).content(), original.content());
}

#[test]
fn timed_simulate_off_with_every_vertex_pinned_records_one_step_with_the_cloth_at_its_pins() {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    let piece = add_rectangle(&mut session, 40.0, 40.0);
    // Clear of the floor, which lifts the lowest places by the thickness.
    let lifted = Value::Point3(DVec3::new(0.0, 100.0, 0.0));
    let params = [
        ("objects", Value::RefList(vec![piece])),
        ("position", Value::List(vec![lifted])),
    ];
    run(&mut session, CMD_TRANSFORM, &params);
    let handle = session.active().unwrap();
    let document_ref = document(&session);
    let geometry = PatternGeometry::build(document_ref);
    let placement = PieceView::read(document_ref.object(piece).unwrap())
        .unwrap()
        .placement;
    let mesh = piece_cloths(document_ref, &geometry, &mut FlatMeshes::new())
        .remove(0)
        .mesh;
    let anchors: Vec<(DVec2, DVec3)> = mesh
        .vertices
        .iter()
        .map(|vertex| (*vertex, placement.to_world(*vertex)))
        .collect();
    for (anchor, held) in anchors {
        add_pin(&mut session, piece, anchor, held);
    }
    let steps = undo_len(&session);
    run(&mut session, CMD_SIMULATE, &[]);
    wait_steps(&control, handle, 5);
    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(undo_len(&session), steps + 1);
    let document_ref = document(&session);
    let geometry = PatternGeometry::build(document_ref);
    let cloths = piece_cloths(document_ref, &geometry, &mut FlatMeshes::new());
    let placed = pin_places(document_ref, &cloths, &stored_positions(&cloths), None);
    assert_eq!(placed.len(), cloths[0].mesh.vertices.len());
    for pin in placed {
        assert!(
            pin.spot.distance(pin.place) < 1.0,
            "{} from its place",
            pin.spot.distance(pin.place)
        );
    }
}

#[test]
fn timed_an_edit_while_running_records_the_run_first_and_the_run_continues() {
    let mut s = scene();
    let steps = undo_len(&s.session);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    move_cube(&mut s.session, s.cube, 900.0, None);
    assert_eq!(undo_len(&s.session), steps + 2);
    assert!(!s.control.is_running(s.handle));
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
}

#[test]
fn timed_a_2d_edit_while_running_turns_simulate_off() {
    let mut s = scene();
    select(&mut s.session, &[s.piece]);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(
        &mut s.session,
        "pattern.scale",
        &[("x", Value::number(2.0)), ("y", Value::number(0.5))],
    );
    let stored = cloths(&s.session);
    s.control.sync(&mut s.session, false);
    assert!(!s.control.is_running(s.handle));
    assert!(!simulate_on(&s.session));
    let kept = cloths(&s.session);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].1.positions, stored[0].1.positions);
}

#[test]
fn timed_a_2d_edit_with_the_preference_resumes_the_run() {
    let mut s = scene();
    select(&mut s.session, &[s.piece]);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(
        &mut s.session,
        "pattern.scale",
        &[("x", Value::number(2.0)), ("y", Value::number(0.5))],
    );
    s.control.sync(&mut s.session, true);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
    assert_eq!(cloths(&s.session).len(), 1);
}

#[test]
fn timed_a_rigid_2d_move_while_running_keeps_the_run() {
    let mut s = scene();
    select(&mut s.session, &[s.piece]);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(
        &mut s.session,
        "pattern.move",
        &[("delta", Value::Point(DVec2::new(40.0, -15.0)))],
    );
    let kept = cloths(&s.session);
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
    assert_eq!(kept.len(), 1, "the drape is kept through a rigid move");
}

#[test]
fn timed_undo_while_running_returns_the_cloth_and_turns_simulate_off() {
    let mut s = scene();
    let original = snapshot(&s.session);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(&mut s.session, CMD_UNDO, &[]);
    assert_eq!(document(&s.session).content(), original.content());
    s.control.sync(&mut s.session, false);
    assert!(!s.control.is_running(s.handle));
    assert!(!simulate_on(&s.session));
    run(&mut s.session, CMD_REDO, &[]);
    let stored = cloths(&s.session);
    assert_eq!(stored.len(), 1);
    assert_ne!(stored[0].1.positions, flat(&s.session, s.piece));
}

#[test]
fn a_new_control_chooses_the_solver_by_itself() {
    let control = SimControl::new();
    assert_eq!(control.solver_choice(), SolverChoice::Automatic);
    let processor = SolverChoice::Solver(QualifiedName::parse(SOLVER_PROCESSOR).unwrap());
    control.set_solver_choice(processor.clone());
    assert_eq!(control.solver_choice(), processor);
}

#[test]
fn redo_is_disabled_while_running() {
    let mut s = scene();
    run(&mut s.session, CMD_UNDO, &[]);
    assert!(s.session.is_enabled(&cmd(CMD_REDO)));
    run(&mut s.session, CMD_SIMULATE, &[]);
    assert!(!s.session.is_enabled(&cmd(CMD_REDO)));
    assert_eq!(
        s.session
            .disabled_reason(&cmd(CMD_REDO))
            .unwrap()
            .key()
            .to_string(),
        "seamwright.redo_while_pending"
    );
}

#[test]
fn timed_saving_while_running_records_the_run_and_the_run_continues() {
    let mut s = scene();
    let folder = scratch();
    let steps = undo_len(&s.session);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    let path = folder.0.join("drape.seamwright");
    run(&mut s.session, CMD_SAVE_AS, &[("path", Value::Path(path))]);
    assert_eq!(undo_len(&s.session), steps + 1);
    assert!(!s.session.active_document().unwrap().editor().is_modified());
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
}

#[test]
fn timed_reset_while_running_removes_the_cloth_and_the_run_continues() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(&mut s.session, "sim.reset", &[]);
    assert!(cloths(&s.session).is_empty());
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
}

#[test]
fn timed_a_closed_document_stops_its_worker() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    run(&mut s.session, CMD_CLOSE, &[("discard", Value::Bool(true))]);
    s.control.sync(&mut s.session, false);
    assert!(!s.control.is_running(s.handle));
    assert!(s.control.snapshot(s.handle).is_none());
}

/// Set in the process the full speed test starts for itself.
#[cfg(windows)]
const ALONE: &str = "SEAMWRIGHT_FULL_SPEED_TEST";

/// The choice is one per process and other tests start runs, so the checks run in a process of
/// their own.
#[cfg(windows)]
#[test]
fn a_run_keeps_the_process_at_full_speed() {
    use crate::full_speed::throttling_choice;

    if std::env::var_os(ALONE).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "control::tests::a_run_keeps_the_process_at_full_speed",
            ])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "{text}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let system = (0, 0);
    let full_speed = (1, 0);
    let control = SimControl::new();
    let mut session = sim_session(&control);
    let first = session.active().unwrap();
    add_rectangle(&mut session, 10.0, 10.0);
    let editor = session.new_editor();
    let second = session.add_document(editor, None, Vec::new());
    assert!(session.set_active(second));
    add_rectangle(&mut session, 10.0, 10.0);
    assert_eq!(throttling_choice(), system);

    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(throttling_choice(), full_speed);
    assert!(session.set_active(first));
    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(throttling_choice(), full_speed);

    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(throttling_choice(), full_speed);
    assert!(session.set_active(second));
    run(&mut session, CMD_CLOSE, &[("discard", Value::Bool(true))]);
    control.sync(&mut session, false);
    assert_eq!(throttling_choice(), system);
}

#[test]
fn simulate_is_disabled_without_a_piece() {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    let id = cmd(CMD_SIMULATE);
    assert!(!session.is_enabled(&id));
    assert_eq!(
        session.disabled_reason(&id).unwrap().key().to_string(),
        MSG_NO_PIECE
    );
    add_rectangle(&mut session, 10.0, 10.0);
    assert!(session.is_enabled(&id));
}

#[test]
fn timed_a_document_opens_with_simulate_off() {
    let mut s = scene();
    let folder = scratch();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    let path = folder.0.join("drape.seamwright");
    run(
        &mut s.session,
        CMD_SAVE_AS,
        &[("path", Value::Path(path.clone()))],
    );
    let control = SimControl::new();
    let mut other = sim_session(&control);
    run(&mut other, CMD_OPEN, &[("path", Value::Path(path))]);
    assert_eq!(cloths(&other).len(), 1);
    assert!(!simulate_on(&other));
    assert!(!control.is_running(other.active().unwrap()));
}

#[test]
fn timed_cancelling_a_drag_while_running_keeps_simulate_on() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    let drag = GestureId::fresh();
    let steps = undo_len(&s.session);
    move_cube(&mut s.session, s.cube, 100.0, Some(drag));
    s.control.sync(&mut s.session, false);
    wait_steps(&s.control, s.handle, 2);
    move_cube(&mut s.session, s.cube, 200.0, Some(drag));
    assert_eq!(undo_len(&s.session), steps + 2);
    s.control.sync(&mut s.session, false);
    assert!(s.session.cancel_gesture(drag));
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
    let started_at = s.control.lock().runs[&s.handle].revision;
    assert_eq!(started_at, document(&s.session).revision());
}

#[test]
fn timed_a_command_after_a_cancelled_drag_does_not_write_the_old_run() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    let drag = GestureId::fresh();
    move_cube(&mut s.session, s.cube, 100.0, Some(drag));
    s.control.sync(&mut s.session, false);
    wait_steps(&s.control, s.handle, 2);
    let before: Vec<_> = cloths(&s.session)
        .into_iter()
        .map(|(id, view)| (id, view.positions))
        .collect();
    assert!(!before.is_empty());
    move_cube(&mut s.session, s.cube, 200.0, Some(drag));
    s.control.sync(&mut s.session, false);
    wait_steps(&s.control, s.handle, 2);
    assert!(s.session.cancel_gesture(drag));
    move_cube(&mut s.session, s.cube, 300.0, None);
    let after: Vec<_> = cloths(&s.session)
        .into_iter()
        .map(|(id, view)| (id, view.positions))
        .collect();
    assert_eq!(after, before);
}

#[test]
fn a_drag_merges_into_one_undo_step_when_simulate_is_off() {
    let mut s = scene();
    let drag = GestureId::fresh();
    let steps = undo_len(&s.session);
    for x in [100.0, 200.0, 300.0] {
        move_cube(&mut s.session, s.cube, x, Some(drag));
    }
    assert_eq!(undo_len(&s.session), steps + 1);
    assert!(try_run(&mut s.session, CMD_UNDO, &[]).is_ok());
}

#[test]
fn timed_changing_the_particle_distance_while_running_turns_simulate_off() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    set_particle_distance(&mut s.session, s.piece, 40.0);
    s.control.sync(&mut s.session, false);
    assert!(!s.control.is_running(s.handle));
    assert!(!simulate_on(&s.session));
    assert_eq!(cloths(&s.session).len(), 1);
}

#[test]
fn timed_changing_the_particle_distance_with_the_preference_restarts_on_the_new_mesh() {
    let mut s = scene();
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 24);
    set_particle_distance(&mut s.session, s.piece, 40.0);
    s.control.sync(&mut s.session, true);
    assert!(s.control.is_running(s.handle));
    assert!(simulate_on(&s.session));
    wait_steps(&s.control, s.handle, 1);
    let geometry = PatternGeometry::build(document(&s.session));
    let expected = crate::mesh::mesh_piece(&geometry.pieces()[0], 40.0)
        .unwrap()
        .vertices
        .len();
    let seen = s.control.snapshot(s.handle).unwrap();
    assert_eq!(seen.pieces[0].1.len(), expected);
}

/// Waits until the run of `handle` has taken `more` steps beyond the `steps` of `from`, and
/// returns that snapshot.
fn wait_after(
    control: &SimControl,
    handle: DocumentHandle,
    from: u64,
    more: u64,
) -> std::sync::Arc<crate::Snapshot> {
    wait_steps(control, handle, from + more);
    control.snapshot(handle).unwrap()
}

#[test]
fn timed_a_run_starts_in_the_chosen_mode() {
    let mut s = scene();
    s.control.set_mode(SimMode::Animation);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 10);
    let seen = s.control.snapshot(s.handle).unwrap();
    assert!((seen.time_s - seen.steps as f64 / 480.0).abs() < 1e-9);
}

#[test]
fn timed_changing_the_mode_while_running_keeps_the_run_and_its_new_time_step_applies() {
    let mut s = scene();
    s.control.set_mode(SimMode::Animation);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 5);
    s.control.set_mode(SimMode::Fitting);
    let at_change = s.control.snapshot(s.handle).unwrap().steps;
    // One step may be in flight when the mode changes; later steps use the new time step.
    let first = wait_after(&s.control, s.handle, at_change, 3);
    let later = wait_after(&s.control, s.handle, first.steps, 10);
    assert!(simulate_on(&s.session));
    assert!(s.control.is_running(s.handle));
    let advanced = later.time_s - first.time_s;
    let expected = (later.steps - first.steps) as f64 / 240.0;
    assert!((advanced - expected).abs() < 1e-9, "advanced {advanced} s");
}

#[test]
fn timed_a_restart_after_an_edit_keeps_the_mode() {
    let mut s = scene();
    s.control.set_mode(SimMode::Animation);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps(&s.control, s.handle, 5);
    move_cube(&mut s.session, s.cube, 900.0, None);
    s.control.sync(&mut s.session, false);
    assert!(s.control.is_running(s.handle));
    wait_steps(&s.control, s.handle, 10);
    let seen = s.control.snapshot(s.handle).unwrap();
    assert!((seen.time_s - seen.steps as f64 / 480.0).abs() < 1e-9);
}

/// The longest a test waits for a run to come to rest as set-up for another check, seconds.
const SETTLE_BOUND_S: u64 = 60;

/// A document with two 100 millimetre square pieces lying level, one over the other, 5 and 15
/// millimetres above the floor.
fn two_squares() -> (Session, SimControl) {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    let pieces = [5.0, 15.0].map(|height| (add_rectangle(&mut session, 100.0, 100.0), height));
    for (piece, height) in pieces {
        run(
            &mut session,
            CMD_TRANSFORM,
            &[
                ("objects", Value::RefList(vec![piece])),
                (
                    "position",
                    Value::List(vec![Value::Point3(DVec3::new(-50.0, height, 50.0))]),
                ),
                (
                    "rotation",
                    Value::List(vec![Value::Rotation(DVec3::new(
                        -std::f64::consts::FRAC_PI_2,
                        0.0,
                        0.0,
                    ))]),
                ),
            ],
        );
    }
    (session, control)
}

/// Waits, as set-up for another check, until `done` accepts a snapshot of the run of `handle`.
fn wait_until(control: &SimControl, handle: DocumentHandle, done: impl Fn(&Snapshot) -> bool) {
    let bound = Instant::now() + Duration::from_secs(SETTLE_BOUND_S);
    while !control
        .snapshot(handle)
        .is_some_and(|snapshot| done(&snapshot))
    {
        assert!(Instant::now() < bound, "not reached within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_drape_saved_and_opened_resumes_with_no_marked_pair_and_stays_settled() {
    // Pass: the settled drape of the two squares, saved and opened in a new session, builds a
    // solver that marks no pair, and 60 steps leave it settled with no crossing.
    let (mut session, control) = two_squares();
    let folder = scratch();
    let handle = session.active().unwrap();
    run(&mut session, CMD_SIMULATE, &[]);
    wait_until(&control, handle, |snapshot| snapshot.settled);
    run(&mut session, CMD_SIMULATE, &[]);
    let path = folder.0.join("drape.seamwright");
    run(
        &mut session,
        CMD_SAVE_AS,
        &[("path", Value::Path(path.clone()))],
    );
    let mut other = sim_session(&SimControl::new());
    run(&mut other, CMD_OPEN, &[("path", Value::Path(path))]);
    assert_eq!(cloths(&other).len(), 2);
    let document = document(&other);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let mut solver = Solver::with_settings(
        sim_scene(document, &geometry, &cloths),
        SimMode::Normal.settings(),
    );
    assert_eq!(solver.marked_pairs(), 0);
    for _ in 0..60 {
        solver.step();
        assert_eq!(solver.crossing_count(), 0);
    }
    assert_eq!(solver.held_iterations(), 0);
    assert!(solver.is_settled());
}

/// The choice of the solver that falls back.
fn failing_choice() -> SolverChoice {
    SolverChoice::Solver(QualifiedName::parse(FAILING).unwrap())
}

/// The scene with a run on the solver that falls back, waited until it has fallen back.
fn fallen_run() -> Scene {
    let control = SimControl::with_solvers(failing(&Arc::default()));
    control.set_solver_choice(failing_choice());
    let mut s = scene_with(control);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_until(&s.control, s.handle, |snapshot| snapshot.fallback.is_some());
    s
}

#[test]
fn an_edit_during_a_run_keeps_its_solver_and_tells_a_fallback_once() {
    let mut s = fallen_run();
    assert_eq!(s.control.take_fallback(s.handle), Some(failing_reason()));
    assert_eq!(s.control.take_fallback(s.handle), None);
    move_cube(&mut s.session, s.cube, 900.0, None);
    s.control.sync(&mut s.session, false);
    wait_until(&s.control, s.handle, |snapshot| snapshot.steps >= 5);
    let seen = s.control.snapshot(s.handle).unwrap();
    assert_eq!(seen.solver.to_string(), SOLVER_PROCESSOR);
    assert_eq!(s.control.take_fallback(s.handle), None);
}

#[test]
fn a_fallback_not_read_before_an_edit_is_still_told_once() {
    let mut s = fallen_run();
    move_cube(&mut s.session, s.cube, 900.0, None);
    s.control.sync(&mut s.session, false);
    assert_eq!(s.control.take_fallback(s.handle), Some(failing_reason()));
    assert_eq!(s.control.take_fallback(s.handle), None);
}

#[test]
fn a_cancelled_drag_after_a_fallback_keeps_the_processor() {
    let gate = Arc::new(Mutex::new(()));
    let mut s = scene_with(SimControl::with_solvers(failing(&gate)));
    s.control.set_solver_choice(failing_choice());
    // Held, so the first edit of the drag stops a worker that has not fallen back.
    let held = gate.lock().unwrap();
    run(&mut s.session, CMD_SIMULATE, &[]);
    let drag = GestureId::fresh();
    move_cube(&mut s.session, s.cube, 100.0, Some(drag));
    s.control.sync(&mut s.session, false);
    drop(held);
    wait_until(&s.control, s.handle, |snapshot| snapshot.fallback.is_some());
    // No edit stops this worker: cancelling the gesture only moves the document's revision.
    assert!(s.session.cancel_gesture(drag));
    s.control.sync(&mut s.session, false);
    let seen = s.control.snapshot(s.handle).unwrap();
    assert_eq!(seen.solver.to_string(), SOLVER_PROCESSOR);
}

#[test]
fn a_new_choice_applies_to_the_next_run() {
    let gate = Arc::new(Mutex::new(()));
    let mut s = scene_with(SimControl::with_solvers(failing(&gate)));
    run(&mut s.session, CMD_SIMULATE, &[]);
    s.control.set_solver_choice(failing_choice());
    let seen = s.control.snapshot(s.handle).unwrap();
    assert_eq!(seen.solver.to_string(), SOLVER_PROCESSOR);
    run(&mut s.session, CMD_SIMULATE, &[]);
    // Held, so the new run takes no step and cannot fall back before it is read.
    let held = gate.lock().unwrap();
    run(&mut s.session, CMD_SIMULATE, &[]);
    let seen = s.control.snapshot(s.handle).unwrap();
    assert_eq!(seen.solver.to_string(), FAILING);
    drop(held);
}

/// A running document with one 100 millimetre square piece held by a pin 100 millimetres above
/// one of its corners, waited on until it rests. Returns the session, the control, the piece and
/// the pin, with the undo depth and the pin from before the run started.
fn pinned_and_settled() -> (Session, SimControl, ObjectId, ObjectId, usize, PinView) {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    let piece = add_rectangle(&mut session, 100.0, 100.0);
    let (anchor, corner) = {
        let document = document(&session);
        let geometry = PatternGeometry::build(document);
        let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
        (cloths[0].mesh.vertices[0], cloths[0].positions[0])
    };
    let pin = add_pin(&mut session, piece, anchor, corner + DVec3::Y * 100.0);
    let (steps, before) = (undo_len(&session), pin_view(&session, pin));
    run(&mut session, CMD_SIMULATE, &[]);
    let handle = session.active().unwrap();
    wait_until(&control, handle, |snapshot| snapshot.settled);
    (session, control, piece, pin, steps, before)
}

#[test]
fn a_run_writes_each_pins_pull_with_the_cloth_in_one_undo_step() {
    let (mut session, _control, _piece, pin, steps, before) = pinned_and_settled();
    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(undo_len(&session), steps + 1);
    let stored = pin_view(&session, pin);
    assert!(stored.pull_n > 0.0, "{} N", stored.pull_n);
    assert_eq!(
        PinView {
            pull_n: 0.0,
            ..stored
        },
        before
    );
    undo(&mut session);
    assert_eq!(pin_view(&session, pin).pull_n, 0.0);
    assert!(cloths(&session).is_empty());
}

#[test]
fn a_pin_added_while_simulating_finds_the_earlier_pins_pull_stored() {
    let (mut session, _control, piece, first, _steps, before) = pinned_and_settled();
    let second = add_pin(&mut session, piece, before.anchor, before.at);
    assert!(pin_view(&session, first).pull_n > 0.0);
    assert_eq!(pin_view(&session, second).pull_n, 0.0);
}

/// A document with two level pieces of 100 by 60 millimetres side by side, `apart_mm` between
/// their near edges, 500 millimetres above the floor.
fn two_rectangles(control: SimControl, apart_mm: f64) -> (Session, SimControl, [ObjectId; 2]) {
    let mut session = sim_session(&control);
    let pieces = [0.0, 100.0 + apart_mm].map(|x| {
        let piece = add_rectangle(&mut session, 100.0, 60.0);
        run(
            &mut session,
            CMD_TRANSFORM,
            &[
                ("objects", Value::RefList(vec![piece])),
                (
                    "position",
                    Value::List(vec![Value::Point3(DVec3::new(x, 500.0, 0.0))]),
                ),
                (
                    "rotation",
                    Value::List(vec![Value::Rotation(DVec3::new(
                        -std::f64::consts::FRAC_PI_2,
                        0.0,
                        0.0,
                    ))]),
                ),
            ],
        );
        piece
    });
    (session, control, pieces)
}

/// The number of ties the solver scene of the active document has for its one seam, and the pulls
/// the scene starts them with, newtons.
fn scene_ties(session: &Session) -> (usize, Vec<f64>) {
    let document = document(session);
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let seam = sim_scene(document, &geometry, &cloths).seams.remove(0);
    (seam.ties.len(), seam.pulls_n)
}

#[test]
fn a_run_stores_its_seams_with_the_cloth_in_one_undo_step() {
    let (mut session, control, [a, b]) = two_rectangles(SimControl::new(), 30.0);
    let seam = sew(&mut session, a, 100.0, b, 100.0);
    let (ties, _) = scene_ties(&session);
    let steps = undo_len(&session);
    run(&mut session, CMD_SIMULATE, &[]);
    let handle = session.active().unwrap();
    wait_until(&control, handle, |snapshot| {
        snapshot.seams.iter().all(|seam| seam.sewn)
    });
    run(&mut session, CMD_SIMULATE, &[]);
    assert_eq!(undo_len(&session), steps + 1);
    let stored = seam_view(&session, seam);
    assert!(stored.sewn);
    assert_eq!(stored.pulls_n.len(), ties);
    assert_eq!(cloths(&session).len(), 2);
    undo(&mut session);
    let undone = seam_view(&session, seam);
    assert!(!undone.sewn);
    assert!(undone.pulls_n.is_empty());
    assert!(cloths(&session).is_empty());
}

#[test]
fn a_run_stopped_while_sewing_goes_on_where_it_was() {
    // 3 metres apart, the edges take over 10 seconds to meet, so the stop comes while sewing.
    let (mut session, control, [a, b]) = two_rectangles(SimControl::new(), 3000.0);
    let seam = sew(&mut session, a, 100.0, b, 100.0);
    run(&mut session, CMD_SIMULATE, &[]);
    let handle = session.active().unwrap();
    wait_until(&control, handle, |snapshot| snapshot.time_s >= 0.1);
    run(&mut session, CMD_SIMULATE, &[]);
    let stored = seam_view(&session, seam);
    assert!(!stored.sewn);
    assert!(stored.pulls_n.iter().any(|&pull| pull > 0.0), "{stored:?}");
    let (ties, pulls_n) = scene_ties(&session);
    assert_eq!(stored.pulls_n.len(), ties);
    assert_eq!(pulls_n, stored.pulls_n);
}

/// The id of the solver that [`recording`] registers.
const RECORDING: &str = "test.recording";

/// The built-in solvers and [`RECORDING`], the processor's solver, which adds the scene each run
/// starts from to `scenes`.
fn recording(scenes: &Arc<Mutex<Vec<SimScene>>>) -> ClothSolverRegistry {
    let scenes = Arc::clone(scenes);
    let mut registry = ClothSolverRegistry::builtin();
    registry
        .register(ClothSolverDef {
            id: QualifiedName::parse(RECORDING).unwrap(),
            label: "Recording".to_owned(),
            test: Arc::new(|| MachineTest::Usable),
            prefer_from: |_| None,
            start: Arc::new(move |scene, settings| {
                scenes.lock().unwrap().push(scene.clone());
                Box::new(Solver::with_settings(scene, settings))
            }),
        })
        .unwrap();
    registry
}

#[test]
fn a_seam_added_during_a_run_keeps_the_drape() {
    let scenes = Arc::default();
    let control = SimControl::with_solvers(recording(&scenes));
    control.set_solver_choice(SolverChoice::Solver(
        QualifiedName::parse(RECORDING).unwrap(),
    ));
    let (mut session, control, [a, b]) = two_rectangles(control, 30.0);
    // Held by one corner each, the level pieces fold as they fall, so neither stays in one plane.
    for piece in [a, b] {
        let (anchor, corner) = {
            let document = document(&session);
            let geometry = PatternGeometry::build(document);
            let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
            let cloth = cloths.iter().find(|cloth| cloth.piece == piece).unwrap();
            (cloth.mesh.vertices[0], cloth.positions[0])
        };
        add_pin(&mut session, piece, anchor, corner);
    }
    run(&mut session, CMD_SIMULATE, &[]);
    let handle = session.active().unwrap();
    wait_until(&control, handle, |snapshot| snapshot.time_s >= 0.3);
    sew(&mut session, a, 100.0, b, 100.0);
    let draped = cloths(&session);
    assert_eq!(draped.len(), 2);
    control.sync(&mut session, false);
    assert!(control.is_running(handle));
    let scenes = scenes.lock().unwrap();
    assert_eq!(scenes.len(), 2);
    assert_eq!(scenes[1].seams.len(), 1);
    for (piece, (_, cloth)) in scenes[1].pieces.iter().zip(&draped) {
        assert_eq!(piece.piece, cloth.piece);
        assert_eq!(piece.positions.len(), cloth.positions.len());
        for (is, was) in piece.positions.iter().zip(&cloth.positions) {
            assert!(is.distance(*was) < 0.01, "{is} from {was}");
        }
        let flat = flat(&session, piece.piece);
        assert!(
            piece
                .positions
                .iter()
                .zip(&flat)
                .any(|(is, was)| is.distance(*was) > 10.0),
            "the cloth has not draped"
        );
    }
}

/// The longest a wait that only sets a test up lasts, in seconds.
const SETUP_BOUND_S: u64 = 60;

/// The placement of `piece`.
fn placement(session: &Session, piece: ObjectId) -> Placement {
    PieceView::read(document(session).object(piece).unwrap())
        .unwrap()
        .placement
}

/// Moves and turns `piece` in 3D, away from the place the scene gives it.
fn move_piece_in_3d(session: &mut Session, piece: ObjectId) {
    let params = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(600.0, 700.0, -90.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(0.3, 0.5, 0.1))]),
        ),
    ];
    run(session, CMD_TRANSFORM, &params);
}

#[test]
fn a_reset_takes_a_simulated_and_moved_piece_back_to_its_start() {
    let mut s = scene();
    let start = placement(&s.session, s.piece);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps_within(&s.control, s.handle, 5, SETUP_BOUND_S);
    run(&mut s.session, CMD_SIMULATE, &[]);
    move_piece_in_3d(&mut s.session, s.piece);
    let moved = snapshot(&s.session);
    let steps = undo_len(&s.session);
    run(&mut s.session, "sim.reset", &[]);
    assert_eq!(placement(&s.session, s.piece), start);
    assert!(cloths(&s.session).is_empty());
    assert_eq!(undo_len(&s.session), steps + 1);
    run(&mut s.session, CMD_UNDO, &[]);
    assert_eq!(document(&s.session).content(), moved.content());
}

#[test]
fn a_reset_during_a_later_run_takes_the_piece_to_the_first_start() {
    let mut s = scene();
    let start = placement(&s.session, s.piece);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps_within(&s.control, s.handle, 5, SETUP_BOUND_S);
    run(&mut s.session, CMD_SIMULATE, &[]);
    move_piece_in_3d(&mut s.session, s.piece);
    run(&mut s.session, CMD_SIMULATE, &[]);
    wait_steps_within(&s.control, s.handle, 5, SETUP_BOUND_S);
    run(&mut s.session, "sim.reset", &[]);
    assert_eq!(placement(&s.session, s.piece), start);
    assert!(cloths(&s.session).is_empty());
    run(&mut s.session, CMD_SIMULATE, &[]);
}
