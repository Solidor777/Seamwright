// SPDX-License-Identifier: GPL-3.0-only
//! Shared scene builders and measurements for the solver tests.

mod cantilever;
mod cube;
mod elements;
mod floor;
mod hanging;
mod layers;
mod normal;
mod parallel;
mod pins;
mod profile;
mod pull;
mod sphere;
mod stepping;
mod timing;
mod unchanged;

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;
use seamwright_geom::{Solid, SolidShape};

use super::{PinGoal, SimPiece, SimPin, SimScene, Solver};
use crate::fabric::{COTTON, Fabric};
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};
use crate::settings::SolverSettings;

/// The mesh of a rectangle with a corner at the origin, millimetres.
pub(super) fn rectangle(width_mm: f64, height_mm: f64, particle_mm: f64) -> PieceMesh {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(width_mm, 0.0),
            dvec2(width_mm, height_mm),
            dvec2(0.0, height_mm),
        ],
        holes: vec![],
        lines: vec![],
    };
    mesh_rings(&rings, particle_mm).unwrap()
}

/// A piece over `mesh` with each vertex placed by `place` (millimetres) and the vertices chosen by
/// `pinned` pulled toward where they start by pins of the default strength.
pub(super) fn piece(
    mesh: &PieceMesh,
    place: impl Fn(DVec2) -> DVec3,
    pinned: impl Fn(DVec2) -> bool,
) -> SimPiece {
    let positions: Vec<DVec3> = mesh.vertices.iter().map(|&p| place(p)).collect();
    let pins = mesh
        .vertices
        .iter()
        .enumerate()
        .filter(|&(_, &p)| pinned(p))
        .map(|(i, _)| SimPin {
            vertex: i as u32,
            goal: PinGoal::Point(positions[i]),
            strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
            target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
        })
        .collect();
    SimPiece {
        piece: ObjectId::from_raw(1).unwrap(),
        rest: mesh.vertices.clone(),
        triangles: mesh.triangles.clone(),
        positions,
        pins,
    }
}

/// The strength of a pin that stands in for a clamp, newtons per metre: the top of the range a pin
/// can be given.
pub(super) const CLAMP_N_M: f64 = 100_000.0;

/// `piece` with every pin set to `strength_n_m`.
pub(super) fn with_strength(mut piece: SimPiece, strength_n_m: f64) -> SimPiece {
    for pin in &mut piece.pins {
        pin.strength_n_m = strength_n_m;
    }
    piece
}

/// A Fitting solver over one piece of `fabric` with no solids.
pub(super) fn solver(piece: SimPiece, fabric: Fabric) -> Solver {
    Solver::with_settings(
        SimScene {
            pieces: vec![piece],
            solids: vec![],
            fabric,
        },
        SolverSettings::FITTING,
    )
}

/// A Fitting solver over one piece of the default fabric with no solids.
pub(super) fn cotton_solver(piece: SimPiece) -> Solver {
    solver(piece, COTTON)
}

/// A Fitting solver over a horizontal square of side `side_mm` at height `height_mm`
/// (millimetres) in the default fabric, with `solids` and no pins. Pattern (x, y) maps to world
/// (x - side/2, height, -(y - side/2)).
pub(super) fn horizontal_square_over(
    solids: Vec<Solid>,
    side_mm: f64,
    height_mm: f64,
) -> (PieceMesh, Solver) {
    horizontal_square_with(SolverSettings::FITTING, solids, side_mm, height_mm)
}

/// The scene of `horizontal_square_over` stepped with `settings`.
pub(super) fn horizontal_square_with(
    settings: SolverSettings,
    solids: Vec<Solid>,
    side_mm: f64,
    height_mm: f64,
) -> (PieceMesh, Solver) {
    let mesh = rectangle(side_mm, side_mm, 20.0);
    let half = side_mm / 2.0;
    let piece = piece(
        &mesh,
        |p| dvec3(p.x - half, height_mm, -(p.y - half)),
        |_| false,
    );
    let solver = Solver::with_settings(
        SimScene {
            pieces: vec![piece],
            solids,
            fabric: COTTON,
        },
        settings,
    );
    (mesh, solver)
}

/// A cube of side 200 mm standing on the ground, centred on the Y axis.
pub(super) fn cube_on_the_ground() -> Solid {
    Solid::new(
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        dvec3(0.0, 0.0, 0.0),
        dvec3(0.0, 0.0, 0.0),
        1.0,
    )
    .unwrap()
}

/// The smallest signed distance from any of `positions` to `solid`, millimetres.
pub(super) fn min_signed_distance(solid: &Solid, positions: &[DVec3]) -> f64 {
    positions
        .iter()
        .map(|&p| solid.signed_distance(p).distance)
        .fold(f64::INFINITY, f64::min)
}

/// The smallest signed distance from any point of any of `triangles` (indices into `positions`) to
/// `solid`, millimetres, over a barycentric grid of `steps` divisions per side of each triangle.
pub(super) fn min_signed_distance_in_triangles(
    solid: &Solid,
    positions: &[DVec3],
    triangles: &[[u32; 3]],
    steps: usize,
) -> f64 {
    let mut min = f64::INFINITY;
    for triangle in triangles {
        let [a, b, c] = triangle.map(|i| positions[i as usize]);
        for i in 0..=steps {
            for j in 0..=steps - i {
                let (u, v) = (i as f64 / steps as f64, j as f64 / steps as f64);
                let p = a * (1.0 - u - v) + b * u + c * v;
                min = min.min(solid.signed_distance(p).distance);
            }
        }
    }
    min
}

/// Steps `solver` until it reports settled, at most `limit` steps; the step count when it settled.
pub(super) fn steps_to_settle(solver: &mut Solver, limit: usize) -> Option<usize> {
    (1..=limit).find(|_| {
        solver.step();
        solver.is_settled()
    })
}

/// The mean of the y coordinates of `positions`, millimetres.
pub(super) fn mean_y(positions: &[DVec3]) -> f64 {
    positions.iter().map(|p| p.y).sum::<f64>() / positions.len() as f64
}
