// SPDX-License-Identifier: GPL-3.0-only
//! The release-build timing check of the Normal settings.

use std::time::Instant;

use super::{cube_on_the_ground, horizontal_square_over};

/// The wall time one step may take on average, milliseconds: one step covers 1/240 s of simulated
/// time, which is 4.17 ms of real time.
const STEP_BUDGET_MS: f64 = 4.2;

#[test]
#[ignore = "release-build timing check: cargo test --release -p seamwright-sim -- --ignored normal_mode_keeps_real_time"]
fn normal_mode_keeps_real_time_on_the_exit_square() {
    assert!(
        !cfg!(debug_assertions),
        "the check measures release code only"
    );
    let (mesh, mut solver) = horizontal_square_over(vec![cube_on_the_ground()], 500.0, 300.0);
    let (mut newton, mut cg) = (0usize, 0usize);
    let mut wall_ms = Vec::new();
    for _ in 0..400 {
        let started = Instant::now();
        let report = solver.step();
        wall_ms.push(started.elapsed().as_secs_f64() * 1e3);
        newton += report.newton_iterations;
        cg += report.cg_iterations;
    }
    let mean_all = wall_ms.iter().sum::<f64>() / 400.0;
    let mean_contact = wall_ms[100..].iter().sum::<f64>() / 300.0;
    println!(
        "vertices {}, mean ms per step over steps 101..=400 {mean_contact:.3}, over 1..=400 {mean_all:.3}, Newton iterations per step {:.2}, CG iterations per Newton iteration {:.1}",
        mesh.vertices.len(),
        newton as f64 / 400.0,
        cg as f64 / newton as f64,
    );
    assert!(
        mean_contact <= STEP_BUDGET_MS,
        "{mean_contact:.3} ms per step exceeds {STEP_BUDGET_MS} ms"
    );
}
