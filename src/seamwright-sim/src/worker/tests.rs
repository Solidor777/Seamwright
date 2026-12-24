// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the worker thread: pace, settling, wake on input, stop and drop.

use std::time::{Duration, Instant};

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;

use super::{Snapshot, Worker};
use crate::fabric::COTTON;
use crate::mesh::{PieceRings, mesh_rings};
use crate::place::locate;
use crate::settings::SolverSettings;
use crate::solver::{Grab, PinGoal, SimPiece, SimPin, SimScene, TIME_STEP_S};

/// The longest any test waits for the worker, seconds.
const BOUND_S: u64 = 30;

/// A 100 mm square meshed at 20 mm, hung in the XY plane with its top edge at y = 100 mm; the
/// vertices chosen by `pinned` (pattern millimetres) are held.
fn square(pinned: impl Fn(DVec2) -> bool) -> (SimScene, Vec<DVec2>) {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(100.0, 0.0),
            dvec2(100.0, 100.0),
            dvec2(0.0, 100.0),
        ],
        holes: vec![],
        lines: vec![],
    };
    let mesh = mesh_rings(&rings, 20.0).unwrap();
    let positions: Vec<DVec3> = mesh
        .vertices
        .iter()
        .map(|p| dvec3(p.x, 100.0 - p.y, 0.0))
        .collect();
    let pins = mesh
        .vertices
        .iter()
        .enumerate()
        .filter(|&(_, &p)| pinned(p))
        .map(|(i, &p)| {
            let (corners, weights) = locate(&mesh, p);
            SimPin {
                corners,
                weights,
                goal: PinGoal::Point(positions[i]),
                strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
                target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
            }
        })
        .collect();
    let piece = SimPiece {
        piece: ObjectId::from_raw(1).unwrap(),
        rest: mesh.vertices.clone(),
        triangles: mesh.triangles,
        positions,
        pins,
    };
    let scene = SimScene {
        pieces: vec![piece],
        solids: vec![],
        fabric: COTTON,
    };
    (scene, mesh.vertices)
}

/// Polls `worker` every millisecond until `done` accepts its snapshot, failing at the bound.
fn wait_for(worker: &Worker, done: impl Fn(&Snapshot) -> bool) -> std::sync::Arc<Snapshot> {
    let start = Instant::now();
    loop {
        let snapshot = worker.snapshot();
        if done(&snapshot) {
            return snapshot;
        }
        assert!(
            start.elapsed() < Duration::from_secs(BOUND_S),
            "the worker did not reach the awaited state within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_first_snapshot_holds_the_start_positions() {
    let (scene, _) = square(|_| true);
    let start = scene.pieces[0].positions.clone();
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    let snapshot = worker.snapshot();
    assert_eq!(snapshot.pieces.len(), 1);
    assert_eq!(snapshot.pieces[0].0, ObjectId::from_raw(1).unwrap());
    // Every vertex is pinned, so the positions are the start positions at any step.
    for (got, want) in snapshot.pieces[0].1.iter().zip(&start) {
        assert!(got.distance(*want) < 1e-9, "{got} against {want}");
    }
    // Simulated time is a running sum of steps, so it matches the product to rounding only.
    assert!((snapshot.time_s - snapshot.steps as f64 * TIME_STEP_S).abs() < 1e-9);
}

#[test]
fn timed_the_worker_steps_at_real_time_pace() {
    let (scene, _) = square(|p| p.y == 0.0);
    let begun = Instant::now();
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    std::thread::sleep(Duration::from_millis(600));
    let snapshot = worker.snapshot();
    let elapsed = begun.elapsed().as_secs_f64();
    assert!(elapsed >= 0.5);
    assert!(snapshot.steps > 0);
    assert!(
        snapshot.time_s <= elapsed + TIME_STEP_S,
        "simulated {} s over {} s of wall time",
        snapshot.time_s,
        elapsed
    );
}

#[test]
fn timed_a_settled_run_stops_stepping() {
    let (scene, _) = square(|_| true);
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    let settled = wait_for(&worker, |s| s.settled);
    std::thread::sleep(Duration::from_millis(200));
    let later = worker.snapshot();
    assert!(later.steps >= settled.steps);
    let steps = later.steps;
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(worker.snapshot().steps, steps);
}

#[test]
fn a_grab_wakes_a_settled_run() {
    let (scene, vertices) = square(|p| p.y == 0.0 && (p.x == 0.0 || p.x == 100.0));
    let bottom = vertices
        .iter()
        .position(|p| p.x == 0.0 && p.y == 100.0)
        .unwrap() as u32;
    let start = scene.pieces[0].positions[bottom as usize];
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    let settled = wait_for(&worker, |s| s.settled);
    worker.set_grab(Some(Grab {
        piece: 0,
        vertex: bottom,
        target: start + dvec3(0.0, 0.0, 50.0),
    }));
    let woken = wait_for(&worker, |s| s.steps > settled.steps);
    assert!(woken.steps > settled.steps);
}

#[test]
fn stop_joins_the_thread_and_returns_the_last_snapshot() {
    let (scene, _) = square(|p| p.y == 0.0);
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    let seen = wait_for(&worker, |s| s.steps > 0);
    let last = worker.stop();
    assert!(last.steps >= seen.steps);
}

#[test]
fn dropping_a_worker_stops_it() {
    let (scene, _) = square(|p| p.y == 0.0);
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    wait_for(&worker, |s| s.steps > 0);
    let begun = Instant::now();
    drop(worker);
    assert!(begun.elapsed() < Duration::from_secs(BOUND_S));
}

#[test]
fn a_worker_steps_at_its_settings_time_step() {
    let (scene, _) = square(|p| p.y == 0.0);
    let worker = Worker::start(scene, SolverSettings::ANIMATION);
    let snapshot = wait_for(&worker, |s| s.steps >= 10);
    assert!((snapshot.time_s - snapshot.steps as f64 / 480.0).abs() < 1e-9);
}

#[test]
fn set_settings_reaches_a_running_worker() {
    let (scene, _) = square(|p| p.y == 0.0);
    let worker = Worker::start(scene, SolverSettings::NORMAL);
    wait_for(&worker, |s| s.steps >= 3);
    worker.set_settings(SolverSettings::ANIMATION);
    let changed_at = worker.snapshot().steps;
    // One step may already be in flight when the settings are set; later ones use the new step.
    let first = wait_for(&worker, |s| s.steps >= changed_at + 3);
    let later = wait_for(&worker, |s| s.steps >= first.steps + 10);
    let advanced = later.time_s - first.time_s;
    let expected = (later.steps - first.steps) as f64 / 480.0;
    assert!(
        (advanced - expected).abs() < 1e-9,
        "advanced {advanced} s over {} steps",
        later.steps - first.steps
    );
}
