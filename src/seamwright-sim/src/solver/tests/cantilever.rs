// SPDX-License-Identifier: GPL-3.0-only
//! The cantilever bend: a strip clamped at one end sags under its own weight as beam theory says.

use glam::dvec3;

use super::{CLAMP_N_M, piece, rectangle, solver, steps_to_settle, with_strength};
use crate::fabric::{COTTON, Fabric};

/// The strip length, millimetres.
const LENGTH_MM: f64 = 200.0;

/// The length of the strip held by the clamp, millimetres.
const CLAMPED_MM: f64 = 50.0;

/// The height of the strip above the floor, millimetres.
const HEIGHT_MM: f64 = 100.0;

/// The mean downward deflection, millimetres, of the tip of the strip once settled, for a bending
/// stiffness of `bending_n_m` newton metres.
fn tip_deflection_mm(bending_n_m: f64) -> f64 {
    let mesh = rectangle(LENGTH_MM, 50.0, 5.0);
    let strip = with_strength(
        piece(
            &mesh,
            |p| dvec3(p.x, HEIGHT_MM, p.y),
            |p| p.x <= CLAMPED_MM + 1e-6,
        ),
        CLAMP_N_M,
    );
    let fabric = Fabric {
        bending_n_m,
        ..COTTON
    };
    let mut solver = solver(strip, fabric);
    assert!(
        steps_to_settle(&mut solver, 2400).is_some(),
        "not settled in 2400 steps"
    );
    let now = &solver.positions_mm()[0];
    let tip: Vec<f64> = (0..mesh.vertices.len())
        .filter(|&i| mesh.vertices[i].x >= LENGTH_MM - 1e-6)
        .map(|i| HEIGHT_MM - now[i].y)
        .collect();
    tip.iter().sum::<f64>() / tip.len() as f64
}

#[test]
fn cantilever_tip_deflection_matches_beam_theory() {
    // Source: the clamped beam under uniform load (Euler-Bernoulli), deflection rho g L^4 / (8 B)
    // with L = 0.15 m, 7.45 mm at B = 1e-2 N m. Pass: within 10 percent.
    let measured = tip_deflection_mm(1e-2);
    let l = (LENGTH_MM - CLAMPED_MM) * 1e-3;
    let expected = COTTON.density_kg_m2 * 9.81 * l.powi(4) / (8.0 * 1e-2) * 1e3;
    assert!(
        (measured - expected).abs() <= 0.10 * expected,
        "measured {measured} mm, expected {expected} mm"
    );
}

#[test]
fn doubling_the_bending_stiffness_halves_the_tip_deflection() {
    // Pass: the ratio of the deflections at 1e-2 and 2e-2 N m is within 10 percent of 2.
    let ratio = tip_deflection_mm(1e-2) / tip_deflection_mm(2e-2);
    assert!((ratio - 2.0).abs() <= 0.2, "ratio {ratio}");
}
