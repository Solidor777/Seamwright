// SPDX-License-Identifier: GPL-3.0-only
//! The release-build timing check of the Normal settings against the Fitting settings.

use std::time::Instant;

use super::{cube_on_the_ground, horizontal_square_with};
use crate::settings::SolverSettings;

/// The side of the timing piece, millimetres: a square meshed at 20 mm into about 625 vertices.
const TIMING_SIDE_MM: f64 = 445.0;

/// The mean wall time per step over steps 101 to 400 of the drape over the cube, milliseconds, and
/// the vertex count of the piece.
fn mean_step_ms(settings: SolverSettings) -> (usize, f64) {
    let (mesh, mut solver) =
        horizontal_square_with(settings, vec![cube_on_the_ground()], TIMING_SIDE_MM, 300.0);
    let mut wall_ms = Vec::new();
    let (mut newton, mut cg) = (0usize, 0usize);
    for _ in 0..400 {
        let started = Instant::now();
        let report = solver.step();
        wall_ms.push(started.elapsed().as_secs_f64() * 1e3);
        newton += report.newton_iterations;
        cg += report.cg_iterations;
    }
    let mean = wall_ms[100..].iter().sum::<f64>() / 300.0;
    println!(
        "{settings:?}: vertices {}, mean ms per step over steps 101..=400 {mean:.3}, over 1..=400 {:.3}, Newton iterations per step {:.2}, CG iterations per Newton iteration {:.1}",
        mesh.vertices.len(),
        wall_ms.iter().sum::<f64>() / 400.0,
        newton as f64 / 400.0,
        cg as f64 / newton as f64,
    );
    (mesh.vertices.len(), mean)
}

#[test]
#[ignore = "release-build timing check: cargo test --release -p seamwright-sim -- --ignored timed_normal_mode_steps_at_least_twice_as_fast --nocapture"]
fn timed_normal_mode_steps_at_least_twice_as_fast_as_fitting() {
    if cfg!(debug_assertions) {
        panic!("the check measures release code only");
    }
    // The fastest of three runs per mode: a run slowed by other load on the machine does not count.
    let best = |settings: SolverSettings| {
        (0..3)
            .map(|_| mean_step_ms(settings))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    };
    let (vertices, normal) = best(SolverSettings::NORMAL);
    let (_, fitting) = best(SolverSettings::FITTING);
    println!("best of three: Normal {normal:.3} ms per step, Fitting {fitting:.3} ms per step");
    assert!(
        (600..=650).contains(&vertices),
        "the timing piece has {vertices} vertices"
    );
    assert!(
        normal * 2.0 <= fitting,
        "Normal {normal:.3} ms per step is not at least twice as fast as Fitting {fitting:.3} ms"
    );
}
