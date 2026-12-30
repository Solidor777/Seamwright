// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the step: free fall, determinism, pins, grab, settling and iteration limits.

use glam::{DVec2, dvec3};

use super::{cotton_solver, mean_y, piece, rectangle};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{
    DAMPING_PER_S, GRAVITY_M_S2, Grab, SETTLE_J_PER_KG, SimScene, Solver, TIME_STEP_S,
};

/// A 100 mm square sheet high above any solid, placed upright, with the vertices chosen by `pinned`.
fn sheet(pinned: impl Fn(DVec2) -> bool) -> crate::solver::Solver {
    let mesh = rectangle(100.0, 100.0, 20.0);
    cotton_solver(piece(&mesh, |p| dvec3(p.x, 1000.0 + p.y, 0.0), pinned))
}

#[test]
fn a_free_sheet_falls_with_gravity() {
    let mut solver = sheet(|_| false);
    let before = mean_y(&solver.positions_mm()[0]);
    for _ in 0..24 {
        solver.step();
    }
    let drop = before - mean_y(&solver.positions_mm()[0]);
    let t = 24.0 * TIME_STEP_S;
    let a = DAMPING_PER_S;
    let expected_mm = 1000.0 * GRAVITY_M_S2 / a * (t - (1.0 - (-a * t).exp()) / a);
    assert!(
        (drop - expected_mm).abs() <= 0.05 * expected_mm,
        "dropped {drop} mm, expected {expected_mm} mm"
    );
}

#[test]
fn stepping_is_deterministic() {
    let build = || sheet(|p| p.y > 99.0 && (p.x < 1.0 || p.x > 99.0));
    let (mut a, mut b) = (build(), build());
    for _ in 0..100 {
        a.step();
        b.step();
    }
    assert_eq!(a.positions_mm(), b.positions_mm());
}

#[test]
fn pinned_vertices_rest_within_half_a_millimetre_of_their_places() {
    // Pass: after 100 steps each of the two pinned vertices is within 0.5 mm of its place, and the
    // free vertices have moved.
    let mut solver = sheet(|p| p.y > 99.0 && (p.x < 1.0 || p.x > 99.0));
    let held = solver.positions_mm();
    for _ in 0..100 {
        solver.step();
    }
    let now = solver.positions_mm();
    let pinned: Vec<usize> = (0..held[0].len())
        .filter(|&i| held[0][i].y > 1099.0 && (held[0][i].x < 1.0 || held[0][i].x > 99.0))
        .collect();
    assert_eq!(pinned.len(), 2);
    for i in pinned {
        assert!(
            now[0][i].distance(held[0][i]) <= 0.5,
            "{}",
            now[0][i].distance(held[0][i])
        );
    }
    assert!(now[0].iter().zip(&held[0]).any(|(a, b)| a != b));
}

#[test]
fn a_grab_pulls_its_vertex_toward_the_target() {
    let mut solver = sheet(|_| false);
    let start = solver.positions_mm();
    let corner = (0..start[0].len())
        .find(|&i| start[0][i].x < 1.0 && start[0][i].y > 1099.0)
        .unwrap();
    let target = start[0][corner] + dvec3(0.0, 100.0, 0.0);
    solver.set_grab(Some(Grab {
        piece: 0,
        vertex: corner as u32,
        target,
    }));
    for _ in 0..240 {
        solver.step();
    }
    let distance = solver.positions_mm()[0][corner].distance(target);
    assert!(distance < 50.0, "{distance} mm from the target");
}

#[test]
fn a_grab_toward_a_point_below_the_floor_leaves_its_vertex_above_it() {
    // Pass: the corner of a 100 mm square lying 10 mm above the floor, grabbed toward a point
    // 400 mm below the floor, is above the floor after 240 steps.
    let mesh = rectangle(100.0, 100.0, 20.0);
    let mut solver = cotton_solver(piece(&mesh, |p| dvec3(p.x, 10.0, -p.y), |_| false));
    let start = solver.positions_mm();
    let corner = (0..start[0].len())
        .find(|&i| start[0][i].x < 1.0 && start[0][i].z > -1.0)
        .unwrap();
    solver.set_grab(Some(Grab {
        piece: 0,
        vertex: corner as u32,
        target: start[0][corner] - dvec3(0.0, 410.0, 0.0),
    }));
    for _ in 0..240 {
        solver.step();
    }
    let height = solver.positions_mm()[0][corner].y;
    assert!(height >= 0.0, "the grabbed vertex is at {height} mm");
}

#[test]
fn a_settled_scene_reports_settled() {
    let mut solver = sheet(|_| true);
    assert!(!solver.is_settled());
    for _ in 0..59 {
        solver.step();
        assert!(!solver.is_settled());
    }
    solver.step();
    assert!(solver.is_settled());
}

#[test]
fn a_turning_point_of_a_swinging_strip_does_not_read_as_settled() {
    // A strip clamped at one end, high enough above the floor to swing freely, swings under gravity. Its kinetic energy per kilogram dips below
    // the settle threshold, then rises above it again; the run never reads settled, so a single calm
    // step does not count as settled.
    let mesh = rectangle(200.0, 50.0, 10.0);
    let strip = piece(&mesh, |p| dvec3(p.x, 400.0, p.y), |p| p.x <= 50.0 + 1e-6);
    let mut solver = cotton_solver(strip);
    let mut dipped = false;
    let mut rose_after_dip = false;
    for step in 0..1200 {
        let report = solver.step();
        assert!(!solver.is_settled(), "read settled at step {step}");
        if report.kinetic_j_per_kg < SETTLE_J_PER_KG {
            dipped = true;
        } else if dipped {
            rose_after_dip = true;
        }
    }
    assert!(dipped, "the energy never dipped below the settle threshold");
    assert!(
        rose_after_dip,
        "the energy never rose above the threshold after a dip"
    );
}

#[test]
fn newton_and_pcg_stay_within_their_limits() {
    let mut solver = sheet(|p| p.y > 99.0 && (p.x < 1.0 || p.x > 99.0));
    for _ in 0..100 {
        let report = solver.step();
        assert!(report.newton_iterations <= 4);
        assert!(report.cg_iterations <= 1600);
    }
}

#[test]
fn solver_new_uses_the_normal_settings() {
    let mesh = rectangle(100.0, 100.0, 20.0);
    let piece = piece(&mesh, |p| dvec3(p.x, 1000.0 + p.y, 0.0), |_| false);
    let solver = Solver::new(SimScene {
        pieces: vec![piece],
        solids: vec![],
        fabric: COTTON,
        seams: Vec::new(),
    });
    assert_eq!(solver.settings(), SolverSettings::NORMAL);
}

#[test]
fn a_step_stays_within_its_newton_limit() {
    for settings in [SolverSettings::NORMAL, SolverSettings::FITTING] {
        let mesh = rectangle(100.0, 100.0, 20.0);
        let piece = piece(
            &mesh,
            |p| dvec3(p.x, 1000.0 + p.y, 0.0),
            |p| p.y > 99.0 && (p.x < 1.0 || p.x > 99.0),
        );
        let mut solver = Solver::with_settings(
            SimScene {
                pieces: vec![piece],
                solids: vec![],
                fabric: COTTON,
                seams: Vec::new(),
            },
            settings,
        );
        for _ in 0..100 {
            let report = solver.step();
            assert!(report.newton_iterations <= settings.max_newton_iterations);
        }
    }
}

/// A solver over a fully pinned sheet that steps with `settings`.
fn pinned_sheet(settings: SolverSettings) -> Solver {
    let mesh = rectangle(100.0, 100.0, 20.0);
    let piece = piece(&mesh, |p| dvec3(p.x, 1000.0 + p.y, 0.0), |_| true);
    Solver::with_settings(
        SimScene {
            pieces: vec![piece],
            solids: vec![],
            fabric: COTTON,
            seams: Vec::new(),
        },
        settings,
    )
}

#[test]
fn the_settle_window_is_a_quarter_second_at_either_time_step() {
    for (settings, window) in [
        (SolverSettings::FITTING, 60),
        (SolverSettings::ANIMATION, 120),
    ] {
        let mut solver = pinned_sheet(settings);
        for step in 1..window {
            solver.step();
            assert!(!solver.is_settled(), "settled after {step} steps");
        }
        solver.step();
        assert!(solver.is_settled(), "not settled after {window} steps");
    }
}

#[test]
fn set_settings_changes_the_time_step_from_the_next_step() {
    let mut solver = pinned_sheet(SolverSettings::NORMAL);
    solver.step();
    solver.set_settings(SolverSettings::ANIMATION);
    solver.step();
    assert!((solver.time_s() - (1.0 / 240.0 + 1.0 / 480.0)).abs() < 1e-12);
}
