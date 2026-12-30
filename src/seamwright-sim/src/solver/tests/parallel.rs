// SPDX-License-Identifier: GPL-3.0-only
//! The parallel loops of a step against the one-thread loops they split, bit for bit.

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;

use super::{cotton_solver, nearest_vertex, piece, rectangle, vertex_pin};
use crate::contact::penalty;
use crate::fabric::COTTON;
use crate::fixtures::{in_pools, vector_bits};
use crate::linear::BlockMatrix;
use crate::mesh::PieceMesh;
use crate::place::locate;
use crate::settings::SolverSettings;
use crate::solver::{
    DAMPING_PER_S, GRAB_STIFFNESS_N_M, GRAVITY_M_S2, Grab, MEMBRANES_PER_TASK, PinForce, PinGoal,
    SimPiece, SimPin, SimScene, Solver, StepData, block,
};

/// A pin of the default strength from the vertex of `held` nearest the pattern point `at` to the
/// pattern point `to` of `target`, the piece with the scene index `target_piece`.
fn cloth_pin(
    held: &PieceMesh,
    at: DVec2,
    target_piece: usize,
    target: &PieceMesh,
    to: DVec2,
) -> SimPin {
    let (corners, weights) = locate(target, to);
    let goal = PinGoal::Cloth {
        piece: target_piece,
        corners,
        weights,
    };
    let mut pin = vertex_pin(
        held,
        nearest_vertex(held, at),
        goal,
        DEFAULT_PIN_STRENGTH_N_M,
    );
    // The pull of a pin stretched over 1 m, longer than any gap here, so the pin is closed and
    // pulls at full strength from the first step, which brings cloth near cloth within ten steps.
    pin.pull_n = DEFAULT_PIN_STRENGTH_N_M;
    pin
}

/// The side of the lower piece of the small oracle scene, millimetres.
const SMALL_SIDE_MM: f64 = 300.0;

/// The side of the lower piece of the wide oracle scene, millimetres: its membrane loop is long
/// enough for eight tasks, which `wide_scene` asserts.
const WIDE_SIDE_MM: f64 = 800.0;

/// A Fitting solver whose step assembles every kind of term. Piece 0 is a square of `side_mm`
/// 1 mm above the floor, so floor contact and friction act, with a point pin at its corner and a
/// cloth pin whose held vertex is a corner of its own target triangle. Piece 1 is a 100 mm square
/// 200 mm up with a cloth pin to piece 0, so its held vertex comes after its target's corners. A
/// vertex of piece 0 is grabbed.
fn oracle_scene_of(side_mm: f64) -> Solver {
    let lower_mesh = rectangle(side_mm, side_mm, 20.0);
    let upper_mesh = rectangle(100.0, 100.0, 20.0);
    let centre = dvec2(side_mm / 2.0, side_mm / 2.0);
    let mut lower = piece(
        &lower_mesh,
        |p| dvec3(p.x, 1.0, -p.y),
        |p| p.x < 1.0 && p.y < 1.0,
    );
    let own = cloth_pin(&lower_mesh, centre, 0, &lower_mesh, centre);
    assert!(
        matches!(&own.goal, PinGoal::Cloth { corners, .. }
            if corners.contains(&nearest_vertex(&lower_mesh, centre))),
        "the held vertex is not a corner of its own target"
    );
    lower.pins.push(own);
    let mut upper = piece(
        &upper_mesh,
        |p| dvec3(p.x + 50.0, 200.0, -p.y - 50.0),
        |_| false,
    );
    upper.piece = ObjectId::from_raw(2).unwrap();
    upper.pins.push(cloth_pin(
        &upper_mesh,
        dvec2(0.0, 0.0),
        0,
        &lower_mesh,
        dvec2(120.0, 80.0),
    ));
    let mut solver = Solver::with_settings(
        SimScene {
            pieces: vec![lower, upper],
            solids: vec![],
            fabric: COTTON,
            seams: Vec::new(),
        },
        SolverSettings::FITTING,
    );
    solver.set_grab(Some(Grab {
        piece: 0,
        vertex: 5,
        target: dvec3(0.0, 300.0, 0.0),
    }));
    solver
}

/// The oracle scene with a lower piece of `SMALL_SIDE_MM`.
fn oracle_scene() -> Solver {
    oracle_scene_of(SMALL_SIDE_MM)
}

/// The oracle scene with a lower piece of `WIDE_SIDE_MM`. A parallel loop splits only while half
/// of it holds the fewest items a task gets, so eight times that many membranes can run as
/// eight tasks. A small pool splits the loop into fewer.
fn wide_scene() -> Solver {
    let solver = oracle_scene_of(WIDE_SIDE_MM);
    assert!(
        solver.membranes.len() >= 8 * MEMBRANES_PER_TASK,
        "{} membranes are too few for eight tasks",
        solver.membranes.len()
    );
    solver
}

/// A Fitting solver over one piece of two triangles, 500 mm up, whose second triangle has its
/// corners on one line: its rest area is zero, so the solver gives it no membrane.
fn degenerate_scene() -> Solver {
    let rest = vec![
        dvec2(0.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(0.0, 100.0),
        dvec2(50.0, 0.0),
    ];
    cotton_solver(SimPiece {
        piece: ObjectId::from_raw(1).unwrap(),
        positions: rest.iter().map(|p| dvec3(p.x, 500.0, -p.y)).collect(),
        rest,
        triangles: vec![[0, 1, 2], [0, 3, 1]],
        pins: vec![],
    })
}

/// The start positions of `data` (metres) stretched along x, compressed along z and sheared
/// upward along x, so the membrane projection clamps eigenvalues and every term is non-zero.
fn deformed(data: &StepData) -> Vec<DVec3> {
    data.start
        .iter()
        .map(|&s| s * dvec3(1.1, 1.0, 0.9) + dvec3(0.0, 0.002 * s.x, 0.0))
        .collect()
}

/// The gradient and the Newton matrix of `solver` at `x` by the plain loop over elements: each
/// element's terms computed and added one block at a time, in element order, on one thread. The
/// terms of the vertices, the pins and the grab repeat `Solver::assemble` line for line; only the
/// membrane and hinge loops differ from it.
fn assemble_oracle(solver: &Solver, x: &[DVec3], data: &StepData) -> (Vec<DVec3>, BlockMatrix) {
    let h = solver.settings.time_step_s;
    let mut gradient = vec![DVec3::ZERO; x.len()];
    let mut matrix = BlockMatrix::zeroed(&solver.pattern);
    for i in 0..x.len() {
        let m = solver.mass[i];
        gradient[i] += m / (h * h) * (x[i] - data.predicted[i])
            + DAMPING_PER_S * m / h * (x[i] - data.start[i])
            + DVec3::new(0.0, m * GRAVITY_M_S2, 0.0);
        let inertia = m / (h * h) + DAMPING_PER_S * m / h;
        matrix.add(
            i as u32,
            i as u32,
            DMat3::from_diagonal(DVec3::splat(inertia)),
        );
        let contact = penalty(&solver.solids, x[i], m, &data.targets[i]);
        gradient[i] += contact.gradient;
        matrix.add(i as u32, i as u32, contact.hessian);
        for friction in &data.friction[i] {
            gradient[i] += friction.gradient(x[i]);
            matrix.add(i as u32, i as u32, friction.hessian(x[i]));
        }
    }
    for pin in &solver.pins {
        match &pin.force {
            PinForce::Spring(spring) => {
                for (vertex, share) in spring.gradient(x) {
                    gradient[vertex as usize] += share;
                }
                for (row, column, block) in spring.hessian(x) {
                    matrix.add(row, column, block);
                }
            }
            PinForce::Pull(pull) => {
                for (vertex, share) in pull.gradient(x) {
                    gradient[vertex as usize] += share;
                }
                for (row, column, block) in pull.hessian(x) {
                    matrix.add(row, column, block);
                }
            }
        }
    }
    for (triangle, membrane) in &solver.membranes {
        let corners = triangle.map(|v| x[v as usize]);
        let g = membrane.gradient(corners);
        let hessian = membrane.projected_hessian(corners);
        for k in 0..3 {
            gradient[triangle[k] as usize] += g[k];
            matrix.add(triangle[k], triangle[k], block(&hessian, k, k));
            for l in k + 1..3 {
                matrix.add(triangle[k], triangle[l], block(&hessian, k, l));
            }
        }
    }
    for hinge in &solver.hinges {
        let g = hinge.gradient(x);
        let q = hinge.hessian();
        for i in 0..4 {
            gradient[hinge.vertices[i] as usize] += g[i];
            matrix.add(
                hinge.vertices[i],
                hinge.vertices[i],
                DMat3::from_diagonal(DVec3::splat(q[i][i])),
            );
            for (j, &vertex_j) in hinge.vertices.iter().enumerate().skip(i + 1) {
                matrix.add(
                    hinge.vertices[i],
                    vertex_j,
                    DMat3::from_diagonal(DVec3::splat(q[i][j])),
                );
            }
        }
    }
    if let Some((vertex, target)) = solver.grab {
        gradient[vertex] += GRAB_STIFFNESS_N_M * (x[vertex] - target);
        matrix.add(
            vertex as u32,
            vertex as u32,
            DMat3::from_diagonal(DVec3::splat(GRAB_STIFFNESS_N_M)),
        );
    }
    (gradient, matrix)
}

#[test]
fn assembly_matches_the_element_loop() {
    // Pass: the gradient and every block of the Newton matrix of the oracle scene, at deformed
    // positions, equal bit for bit those of the plain loop over elements.
    let mut solver = oracle_scene();
    let mut data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &mut data);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}

#[test]
fn assembly_matches_the_element_loop_when_a_degenerate_triangle_is_dropped() {
    // Pass: with one of two triangles dropped for its zero rest area, the solver keeps one
    // membrane and one list of block positions, and the assembly equals the plain loop bit for
    // bit.
    let mut solver = degenerate_scene();
    let mut data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &mut data);
    assert_eq!(solver.membranes.len(), 1);
    assert_eq!(solver.membrane_slots.len(), 1);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}

#[test]
fn assembly_gives_the_bits_of_the_element_loop_in_pools_of_one_two_and_seven_threads() {
    // Pass: the gradient and the Newton matrix of the wide scene, whose membrane loop is long
    // enough for eight tasks, equal bit for bit those of the plain loop over elements whether the tasks run
    // in a pool of one, two or seven threads.
    let want = {
        let mut solver = wide_scene();
        let data = solver.step_data();
        let (gradient, matrix) = assemble_oracle(&solver, &deformed(&data), &data);
        (vector_bits(&gradient), matrix.entry_bits())
    };
    let runs = in_pools(|| {
        let mut solver = wide_scene();
        let mut data = solver.step_data();
        let (gradient, matrix) = solver.assemble(&deformed(&data), &mut data);
        (vector_bits(&gradient), matrix.entry_bits())
    });
    assert!(runs.iter().all(|run| *run == want));
}

/// The positions of the wide scene after 10 steps, as bits, piece by piece. Asserts that some
/// step finds cloth pairs.
fn positions_after_ten_steps() -> Vec<Vec<u64>> {
    let mut solver = wide_scene();
    let mut pairs = 0;
    for _ in 0..10 {
        solver.step();
        pairs = pairs.max(solver.most_pairs());
    }
    assert!(pairs > 0, "no cloth pair formed");
    solver
        .positions_mm()
        .iter()
        .map(|piece| vector_bits(piece))
        .collect()
}

#[test]
fn a_step_gives_the_same_positions_in_pools_of_one_two_and_seven_threads() {
    // Pass: 10 steps of the wide scene, with cloth pairs active, end at positions equal bit for
    // bit whether the step's tasks run in a pool of one, two or seven threads.
    let runs = in_pools(positions_after_ten_steps);
    assert!(runs.iter().all(|run| *run == runs[0]));
}

#[test]
fn two_solvers_sharing_the_pool_match_one_stepping_alone() {
    // Pass: two solvers of the wide scene, stepped 10 times on two threads that start their steps
    // together and share the one pool, each end at the positions a solver stepped alone ends at,
    // bit for bit.
    let alone = positions_after_ten_steps();
    let start = std::sync::Barrier::new(2);
    let stepped = || {
        start.wait();
        positions_after_ten_steps()
    };
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(stepped);
        let second = scope.spawn(stepped);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_eq!(first, alone);
    assert_eq!(second, alone);
}
