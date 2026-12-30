// SPDX-License-Identifier: GPL-3.0-only
//! Shared scene builders and measurements for the solver tests.

mod bad_start;
mod cantilever;
mod card;
mod card_contact;
mod closing;
mod cloth_friction;
mod cube;
mod elements;
mod floor;
mod hanging;
mod layers;
mod linear_solve;
mod normal;
mod parallel;
mod pins;
mod profile;
mod pull;
mod seams;
mod slope;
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
use crate::place::locate;
use crate::settings::SolverSettings;

/// The centre of mass of every vertex of `solver`, millimetres.
pub(super) fn mass_centre_mm(solver: &Solver) -> DVec3 {
    let moments = solver.x.iter().zip(&solver.mass).map(|(x, m)| *x * *m);
    moments.sum::<DVec3>() / solver.mass.iter().sum::<f64>() * 1000.0
}

/// The index of the vertex of `mesh` nearest the pattern point `at`; the lower index wins a tie.
pub(super) fn nearest_vertex(mesh: &PieceMesh, at: DVec2) -> u32 {
    let distance = |v: &u32| mesh.vertices[*v as usize].distance_squared(at);
    (0..mesh.vertices.len() as u32)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .expect("a mesh has a vertex")
}

/// A pin of `strength_n_m` that holds the vertex `vertex` of `mesh` and pulls it toward `goal`, with
/// an even split and no pull from an earlier run.
pub(super) fn vertex_pin(
    mesh: &PieceMesh,
    vertex: u32,
    goal: PinGoal,
    strength_n_m: f64,
) -> SimPin {
    let (corners, weights) = locate(mesh, mesh.vertices[vertex as usize]);
    SimPin {
        corners,
        weights,
        goal,
        strength_n_m,
        split: 0.5,
        pull_n: 0.0,
    }
}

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
        .map(|(i, _)| {
            vertex_pin(
                mesh,
                i as u32,
                PinGoal::Point(positions[i]),
                DEFAULT_PIN_STRENGTH_N_M,
            )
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

/// A square piece of side `side_mm` meshed at 20 mm, level at `height_mm` above the floor, its centre
/// at (`centre_x_mm`, `centre_z_mm`) in the ground plane, millimetres. Pattern (x, y) maps to world
/// (x - side/2 + centre_x, height, -(y - side/2) + centre_z). When `clamped`, every vertex is pinned
/// where it starts with the strength `CLAMP_N_M`.
pub(super) fn level_piece(
    side_mm: f64,
    height_mm: f64,
    centre_x_mm: f64,
    centre_z_mm: f64,
    clamped: bool,
) -> SimPiece {
    let mesh = rectangle(side_mm, side_mm, 20.0);
    let half = side_mm / 2.0;
    let piece = piece(
        &mesh,
        |p| {
            dvec3(
                p.x - half + centre_x_mm,
                height_mm,
                -(p.y - half) + centre_z_mm,
            )
        },
        |_| clamped,
    );
    if clamped {
        with_strength(piece, CLAMP_N_M)
    } else {
        piece
    }
}

/// A solver over `pieces` and `solids` in the default fabric, stepping with `settings`.
pub(super) fn scene_solver(
    pieces: Vec<SimPiece>,
    solids: Vec<Solid>,
    settings: SolverSettings,
) -> Solver {
    Solver::with_settings(
        SimScene {
            pieces,
            solids,
            fabric: COTTON,
            seams: Vec::new(),
        },
        settings,
    )
}

/// A Fitting solver over one piece of `fabric` with no solids.
pub(super) fn solver(piece: SimPiece, fabric: Fabric) -> Solver {
    Solver::with_settings(
        SimScene {
            pieces: vec![piece],
            solids: vec![],
            fabric,
            seams: Vec::new(),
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
    let (mesh, scene) = horizontal_square_scene(solids, side_mm, height_mm);
    (mesh, Solver::with_settings(scene, settings))
}

/// The mesh and the scene of `horizontal_square_over`.
pub(super) fn horizontal_square_scene(
    solids: Vec<Solid>,
    side_mm: f64,
    height_mm: f64,
) -> (PieceMesh, SimScene) {
    let mesh = rectangle(side_mm, side_mm, 20.0);
    let half = side_mm / 2.0;
    let piece = piece(
        &mesh,
        |p| dvec3(p.x - half, height_mm, -(p.y - half)),
        |_| false,
    );
    let scene = SimScene {
        pieces: vec![piece],
        solids,
        fabric: COTTON,
        seams: Vec::new(),
    };
    (mesh, scene)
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

/// Asserts that every position of `solver` is finite, that the scan of the start positions left no
/// pair of vertices out of contact, that no mesh edge passes through a triangle, and that no Newton
/// iteration since the solver was built found no safe move.
pub(super) fn assert_clean_step(solver: &Solver) {
    assert!(
        solver
            .positions_mm()
            .iter()
            .flatten()
            .all(|p| p.is_finite()),
        "a position is not finite"
    );
    assert_eq!(solver.marked_pairs(), 0, "cloth was left out of contact");
    assert_eq!(solver.crossing_count(), 0, "edges pass through triangles");
    assert_eq!(
        solver.held_iterations(),
        0,
        "a Newton iteration found no safe move"
    );
}

/// The mean of the y coordinates of `positions`, millimetres.
pub(super) fn mean_y(positions: &[DVec3]) -> f64 {
    positions.iter().map(|p| p.y).sum::<f64>() / positions.len() as f64
}
