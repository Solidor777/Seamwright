// SPDX-License-Identifier: GPL-3.0-only
//! Shared scene builders and measurements for the solver tests.

mod cantilever;
mod hanging;
mod stepping;

use glam::{DVec2, DVec3, dvec2};
use seamwright_doc::ObjectId;

use super::{SimPiece, SimScene, Solver};
use crate::fabric::{COTTON, Fabric};
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};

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
/// `pinned` held where they start.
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
        .map(|(i, _)| (i as u32, positions[i]))
        .collect();
    SimPiece {
        piece: ObjectId::from_raw(1).unwrap(),
        rest: mesh.vertices.clone(),
        triangles: mesh.triangles.clone(),
        positions,
        pins,
    }
}

/// A solver over one piece of `fabric` with no solids.
pub(super) fn solver(piece: SimPiece, fabric: Fabric) -> Solver {
    Solver::new(SimScene {
        pieces: vec![piece],
        solids: vec![],
        fabric,
    })
}

/// A solver over one piece of the default fabric with no solids.
pub(super) fn cotton_solver(piece: SimPiece) -> Solver {
    solver(piece, COTTON)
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
