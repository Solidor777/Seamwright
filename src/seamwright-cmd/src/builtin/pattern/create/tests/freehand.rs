// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the freehand command.

use glam::dvec2;
use seamwright_doc::pattern::Severity;

use crate::builtin::pattern::fixtures::{geometry, pattern_session, points, run};

#[test]
fn freehand_strokes_fit_within_tolerance() {
    let mut s = pattern_session();
    let samples: Vec<(f64, f64)> = (0..360)
        .map(|i| {
            let a = f64::from(i).to_radians();
            (50.0 * a.cos(), 50.0 * a.sin())
        })
        .collect();
    run(
        &mut s,
        "pattern.create_freehand",
        &[("samples", points(&samples))],
    )
    .unwrap();
    let g = geometry(&s);
    let path = &g.pieces()[0].outline.path;
    for (x, y) in &samples {
        assert!(path.closest(dvec2(*x, *y)).distance <= 0.5 + 1e-6);
    }
}

#[test]
fn self_intersecting_freehand_creates_a_piece() {
    let mut s = pattern_session();
    let eight: Vec<(f64, f64)> = (0..400)
        .map(|i| {
            let t = f64::from(i) * std::f64::consts::TAU / 400.0;
            (100.0 * t.sin(), 50.0 * (2.0 * t).sin())
        })
        .collect();
    run(
        &mut s,
        "pattern.create_freehand",
        &[("samples", points(&eight))],
    )
    .unwrap();
    let g = geometry(&s);
    assert_eq!(g.pieces().len(), 1);
    assert!(g.issues().iter().all(|i| i.severity != Severity::Error));
    assert!(!g.pieces()[0].outline.path.self_intersections().is_empty());
}
