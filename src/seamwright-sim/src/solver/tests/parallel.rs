// SPDX-License-Identifier: GPL-3.0-only
//! The parallel loops of a step against the one-thread loops they split, bit for bit.

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;

use super::{cotton_solver, piece, rectangle};
use crate::contact::penalty;
use crate::fabric::COTTON;
use crate::fixtures::{in_pools, vector_bits};
use crate::linear::BlockMatrix;
use crate::mesh::PieceMesh;
use crate::place::locate;
use crate::scene::nearest_vertex;
use crate::settings::SolverSettings;
use crate::solver::{
    DAMPING_PER_S, GRAB_STIFFNESS_N_M, GRAVITY_M_S2, Grab, PinGoal, SimPiece, SimPin, SimScene,
    Solver, StepData, block,
};

/// A pin of the default strengths from the vertex of `held` nearest the pattern point `at` to the
/// pattern point `to` of `target`, the piece with the scene index `target_piece`.
fn cloth_pin(
    held: &PieceMesh,
    at: DVec2,
    target_piece: usize,
    target: &PieceMesh,
    to: DVec2,
) -> SimPin {
    let (corners, weights) = locate(target, to);
    SimPin {
        vertex: nearest_vertex(held, at),
        goal: PinGoal::Cloth {
            piece: target_piece,
            corners,
            weights,
        },
        strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
        target_strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
    }
}

/// A Fitting solver whose step assembles every kind of term. Piece 0 is a 300 mm square 1 mm above
/// the floor, so floor contact and friction act, with a point pin at its corner and a cloth pin
/// whose held vertex is a corner of its own target triangle. Piece 1 is a 100 mm square 200 mm up
/// with a cloth pin to piece 0, so its held vertex comes after its target's corners. A vertex of
/// piece 0 is grabbed.
fn oracle_scene() -> Solver {
    let lower_mesh = rectangle(300.0, 300.0, 20.0);
    let upper_mesh = rectangle(100.0, 100.0, 20.0);
    let centre = dvec2(150.0, 150.0);
    let mut lower = piece(
        &lower_mesh,
        |p| dvec3(p.x, 1.0, -p.y),
        |p| p.x < 1.0 && p.y < 1.0,
    );
    lower
        .pins
        .push(cloth_pin(&lower_mesh, centre, 0, &lower_mesh, centre));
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
/// element's terms computed and added one block at a time, in element order, on one thread.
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
    for (pin, place) in solver.pins.iter().zip(&data.places) {
        let Some(pull) = &pin.pull else {
            gradient[pin.vertex] += pin.spring.gradient(x[pin.vertex], *place);
            matrix.add(pin.vertex as u32, pin.vertex as u32, pin.spring.hessian());
            continue;
        };
        for (vertex, share) in pull.gradient(x, &pull.step(*place, &data.start)) {
            gradient[vertex as usize] += share;
        }
        for (row, column, block) in pull.hessian(x) {
            matrix.add(row, column, block);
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

/// The incremental potential of `solver` at `x`, joules, by the plain loop: every term added in
/// order on one thread, vertices, then pins, membranes, hinges and the grab.
fn energy_oracle(solver: &Solver, x: &[DVec3], data: &StepData) -> f64 {
    let h = solver.settings.time_step_s;
    let mut energy = 0.0;
    for (i, &xi) in x.iter().enumerate() {
        let m = solver.mass[i];
        energy += m / (2.0 * h * h) * (xi - data.predicted[i]).length_squared();
        energy += DAMPING_PER_S * m / (2.0 * h) * (xi - data.start[i]).length_squared();
        energy += m * GRAVITY_M_S2 * xi.y;
        energy += penalty(&solver.solids, x[i], m, &data.targets[i]).energy;
        energy += data.friction[i].iter().map(|f| f.energy(x[i])).sum::<f64>();
    }
    for (pin, place) in solver.pins.iter().zip(&data.places) {
        energy += match &pin.pull {
            Some(pull) => pull.energy(x, &pull.step(*place, &data.start)),
            None => pin.spring.energy(x[pin.vertex], *place),
        };
    }
    for (triangle, membrane) in &solver.membranes {
        energy += membrane.energy(triangle.map(|v| x[v as usize]));
    }
    for hinge in &solver.hinges {
        energy += hinge.energy(x);
    }
    if let Some((vertex, target)) = solver.grab {
        energy += 0.5 * GRAB_STIFFNESS_N_M * (x[vertex] - target).length_squared();
    }
    energy
}

#[test]
fn assembly_matches_the_element_loop() {
    // Pass: the gradient and every block of the Newton matrix of the oracle scene, at deformed
    // positions, equal bit for bit those of the plain loop over elements.
    let mut solver = oracle_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &data);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}

#[test]
fn assembly_matches_the_element_loop_when_a_degenerate_triangle_is_dropped() {
    // Pass: with one of two triangles dropped for its zero rest area, the solver keeps one
    // membrane and one list of block positions, and the assembly equals the plain loop bit for
    // bit.
    let mut solver = degenerate_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    let (want_gradient, want_matrix) = assemble_oracle(&solver, &x, &data);
    let (gradient, matrix) = solver.assemble(&x, &data);
    assert_eq!(solver.membranes.len(), 1);
    assert_eq!(solver.membrane_slots.len(), 1);
    assert_eq!(vector_bits(&gradient), vector_bits(&want_gradient));
    assert_eq!(matrix.entry_bits(), want_matrix.entry_bits());
}

#[test]
fn assembly_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    // Pass: the gradient and the Newton matrix of the oracle scene are equal bit for bit whether
    // the assembly's tasks run in a pool of one, two or seven threads.
    let runs = in_pools(|| {
        let mut solver = oracle_scene();
        let data = solver.step_data();
        let (gradient, matrix) = solver.assemble(&deformed(&data), &data);
        (vector_bits(&gradient), matrix.entry_bits())
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}

#[test]
fn energy_matches_the_element_loop() {
    // Pass: the incremental potential of the oracle scene at deformed positions equals, bit for
    // bit, that of the plain loop over elements.
    let solver = oracle_scene();
    let data = solver.step_data();
    let x = deformed(&data);
    assert_eq!(
        solver.energy(&x, &data).to_bits(),
        energy_oracle(&solver, &x, &data).to_bits()
    );
}

#[test]
fn energy_gives_the_same_bits_in_pools_of_one_two_and_seven_threads() {
    // Pass: the incremental potential of the oracle scene is equal bit for bit whether its tasks
    // run in a pool of one, two or seven threads.
    let runs = in_pools(|| {
        let solver = oracle_scene();
        let data = solver.step_data();
        solver.energy(&deformed(&data), &data).to_bits()
    });
    assert!(runs.iter().all(|run| *run == runs[0]));
}

/// The positions of the oracle scene after 20 steps, as bits, piece by piece.
fn positions_after_twenty_steps() -> Vec<Vec<u64>> {
    let mut solver = oracle_scene();
    for _ in 0..20 {
        solver.step();
    }
    solver
        .positions_mm()
        .iter()
        .map(|piece| vector_bits(piece))
        .collect()
}

#[test]
fn a_step_gives_the_same_positions_in_pools_of_one_two_and_seven_threads() {
    // Pass: 20 steps of the oracle scene end at positions equal bit for bit whether the step's
    // tasks run in a pool of one, two or seven threads.
    let runs = in_pools(positions_after_twenty_steps);
    assert!(runs.iter().all(|run| *run == runs[0]));
}

#[test]
fn two_solvers_stepping_at_once_match_one_stepping_alone() {
    // Pass: two solvers of the oracle scene stepped 20 times on two threads at once, sharing the
    // one pool, each end at the positions a solver stepped alone ends at, bit for bit.
    let alone = positions_after_twenty_steps();
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(positions_after_twenty_steps);
        let second = scope.spawn(positions_after_twenty_steps);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_eq!(first, alone);
    assert_eq!(second, alone);
}
