// SPDX-License-Identifier: GPL-3.0-only
//! A sheet with no cloth near other cloth steps to the listed positions.

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::{piece, rectangle};
use crate::fabric::COTTON;
use crate::settings::SolverSettings;
use crate::solver::{SimScene, Solver};

/// The pattern points whose nearest vertices are recorded, millimetres.
const PROBES_MM: [DVec2; 4] = [
    dvec2(0.0, 0.0),
    dvec2(300.0, 0.0),
    dvec2(150.0, 0.0),
    dvec2(150.0, 100.0),
];

/// The positions of the probed vertices after 240 Normal steps, millimetres.
const RECORDED_NORMAL: [DVec3; 4] = [
    dvec3(-0.00015219948511845783, 399.9887373884186, 0.0),
    dvec3(300.0000699869819, 399.9886932795058, 0.0),
    dvec3(139.99994671571395, 399.9874356732035, 0.0),
    dvec3(157.7014159511017, 496.95981065861173, 0.0),
];

/// The positions of the probed vertices after 240 Fitting steps, millimetres.
const RECORDED_FITTING: [DVec3; 4] = [
    dvec3(-0.00015219808943762854, 399.98873738836147, 0.0),
    dvec3(300.0000699883719, 399.98869327955885, 0.0),
    dvec3(139.99994671710394, 399.9874356732035, 0.0),
    dvec3(157.70141595206124, 496.9598106586116, 0.0),
];

/// The positions of the vertices nearest `PROBES_MM` after 240 steps of a sheet hanging from its
/// top edge in `settings`, millimetres.
fn probed_positions(settings: SolverSettings) -> Vec<DVec3> {
    let mesh = rectangle(300.0, 200.0, 20.0);
    let piece = piece(&mesh, |p| dvec3(p.x, p.y + 400.0, 0.0), |p| p.y > 199.0);
    let mut solver = Solver::with_settings(
        SimScene {
            pieces: vec![piece],
            solids: vec![],
            fabric: COTTON,
            seams: Vec::new(),
        },
        settings,
    );
    for _ in 0..240 {
        solver.step();
    }
    let now = &solver.positions_mm()[0];
    PROBES_MM
        .iter()
        .map(|probe| {
            let nearest = (0..mesh.vertices.len())
                .min_by(|&a, &b| {
                    let (da, db) = (
                        mesh.vertices[a].distance(*probe),
                        mesh.vertices[b].distance(*probe),
                    );
                    da.total_cmp(&db)
                })
                .unwrap();
            now[nearest]
        })
        .collect()
}

#[test]
fn a_sheet_with_no_cloth_near_cloth_reaches_the_listed_positions() {
    // Pass: each listed vertex lies within 1e-6 mm of its listed position on every axis after 240
    // steps. The sheet hangs flat from its whole top edge, so no cloth comes within the collision
    // thickness of other cloth and cloth contact adds nothing. The tolerance allows for a different
    // maths library on another system.
    let normal = probed_positions(SolverSettings::NORMAL);
    let fitting = probed_positions(SolverSettings::FITTING);
    for (got, want) in normal.iter().zip(RECORDED_NORMAL) {
        assert!(
            (*got - want).abs().max_element() <= 1e-6,
            "{got} against {want}"
        );
    }
    for (got, want) in fitting.iter().zip(RECORDED_FITTING) {
        assert!(
            (*got - want).abs().max_element() <= 1e-6,
            "{got} against {want}"
        );
    }
}
