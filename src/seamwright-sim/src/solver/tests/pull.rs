// SPDX-License-Identifier: GPL-3.0-only
//! Pins between cloths: both sides are pulled, each with its own strength, and a pin to a point in
//! space ignores the strength on its target.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;

use super::{
    assert_clean_step, level_piece, nearest_vertex, piece, rectangle, steps_to_settle, vertex_pin,
};
use crate::fabric::COTTON;
use crate::mesh::PieceMesh;
use crate::place::{cloth_point, locate};
use crate::settings::SolverSettings;
use crate::solver::{PinGoal, SimPiece, SimPin, SimScene, Solver};

/// The side of every square, millimetres.
const SIDE_MM: f64 = 200.0;

/// The settle limit of the layout tests: 40 s of simulated time at 1/240 s.
const SETTLE_STEPS: usize = 9600;

/// The distance between the squares of a stack, millimetres.
const GAP_MM: f64 = 100.0;

/// The height of the lowest edge of a hung square above the floor, millimetres.
const LIFT_MM: f64 = 600.0;

/// The lowest height of a vertex of settled cloth, millimetres: the collision thickness less half
/// of it.
const LOWEST_MM: f64 = 1.5;

/// The mesh of every square: 20 mm particles.
fn mesh() -> PieceMesh {
    rectangle(SIDE_MM, SIDE_MM, 20.0)
}

/// A pin from the pattern point `at` of its piece to the pattern point `to` of the piece `target`
/// with the strengths `held_n_m` and `target_n_m`.
fn cloth_pin(
    mesh: &PieceMesh,
    at: DVec2,
    target: usize,
    to: DVec2,
    held_n_m: f64,
    target_n_m: f64,
) -> SimPin {
    let (corners, weights) = locate(mesh, to);
    let goal = PinGoal::Cloth {
        piece: target,
        corners,
        weights,
    };
    vertex_pin(mesh, nearest_vertex(mesh, at), goal, held_n_m, target_n_m)
}

/// A square with the object id `id`, hung in the XY plane at the depth `z_mm` with its bottom edge
/// `LIFT_MM` above the floor, held in space by default-strength pins at the pattern points
/// `supports` and carrying `pins`.
fn hung(mesh: &PieceMesh, id: u64, z_mm: f64, supports: &[DVec2], pins: Vec<SimPin>) -> SimPiece {
    let mut square = piece(
        mesh,
        |p| dvec3(p.x, p.y + LIFT_MM, z_mm),
        |p| supports.contains(&p),
    );
    square.piece = ObjectId::from_raw(id).unwrap();
    square.pins.extend(pins);
    square
}

/// A solver over `pieces` with no solids, stepping with `settings`.
fn solver_with(pieces: Vec<SimPiece>, settings: SolverSettings) -> Solver {
    Solver::with_settings(
        SimScene {
            pieces,
            solids: vec![],
            fabric: COTTON,
        },
        settings,
    )
}

/// A Normal solver over `pieces` with no solids.
fn solver_of(pieces: Vec<SimPiece>) -> Solver {
    solver_with(pieces, SolverSettings::NORMAL)
}

/// Settings that solve each step to convergence, so that two scenes differ only where the pin
/// acts: the loose conjugate gradient tolerance and few Newton iterations of the Normal mode couple
/// pieces that share no force through the solve's global residual and step length.
const CONVERGED: SolverSettings = SolverSettings {
    time_step_s: 1.0 / 240.0,
    max_newton_iterations: 40,
    cg_tolerance: 1e-10,
    cg_max_iterations: 6000,
};

/// Steps `solver` up to `SETTLE_STEPS` steps with the solver and its lowest vertex height after
/// each step passed to `check`; the step count when it settled.
fn settle_checking(solver: &mut Solver, mut check: impl FnMut(&Solver, f64)) -> Option<usize> {
    (1..=SETTLE_STEPS).find(|_| {
        solver.step();
        let lowest = solver
            .positions_mm()
            .iter()
            .flatten()
            .map(|p| p.y)
            .fold(f64::MAX, f64::min);
        check(solver, lowest);
        solver.is_settled()
    })
}

#[test]
fn a_square_hung_by_its_top_middle_with_its_left_middle_pinned_to_its_right_middle_settles() {
    // Pass: a 200 mm square hung by one pin at the middle of its top edge, with its left middle
    // pinned to its own right middle at the default strengths, settles within 9600 steps (40 s).
    let mesh = mesh();
    let pin = cloth_pin(
        &mesh,
        dvec2(0.0, 100.0),
        0,
        dvec2(200.0, 100.0),
        DEFAULT_PIN_STRENGTH_N_M,
        DEFAULT_PIN_STRENGTH_N_M,
    );
    let mut solver = solver_of(vec![hung(&mesh, 1, 0.0, &[dvec2(100.0, 200.0)], vec![pin])]);
    let steps = steps_to_settle(&mut solver, SETTLE_STEPS);
    assert!(steps.is_some(), "not settled in {SETTLE_STEPS} steps");
}

#[test]
fn a_square_dropped_flat_with_its_centre_pinned_to_itself_settles_on_the_floor() {
    // Pass: a 200 mm square 10 mm above the floor, its centre pinned to itself at the default
    // strengths, settles within 9600 steps (40 s) and no vertex is lower than 1.5 mm after any
    // step.
    let mesh = mesh();
    let centre = dvec2(100.0, 100.0);
    let pin = cloth_pin(
        &mesh,
        centre,
        0,
        centre,
        DEFAULT_PIN_STRENGTH_N_M,
        DEFAULT_PIN_STRENGTH_N_M,
    );
    let mut square = piece(&mesh, |p| dvec3(p.x, 10.0, -p.y), |_| false);
    square.pins = vec![pin];
    let mut solver = solver_of(vec![square]);
    let mut lowest = f64::MAX;
    let steps = settle_checking(&mut solver, |_, height| lowest = lowest.min(height));
    assert!(steps.is_some(), "not settled in {SETTLE_STEPS} steps");
    assert!(lowest >= LOWEST_MM, "a vertex went down to {lowest} mm");
}

#[test]
fn two_squares_pinned_edge_to_edge_each_to_the_other_with_one_corner_held_settle() {
    // Pass: two 200 mm squares, 100 mm apart in depth, the first hung by a pin at its top left
    // corner, the first's bottom right corner pinned to the second's bottom left corner and the
    // second's top left corner pinned to the first's top right corner, at the default strengths,
    // settle within 9600 steps (40 s).
    let mesh = mesh();
    let default = DEFAULT_PIN_STRENGTH_N_M;
    let first_pin = cloth_pin(
        &mesh,
        dvec2(200.0, 0.0),
        1,
        dvec2(0.0, 0.0),
        default,
        default,
    );
    let second_pin = cloth_pin(
        &mesh,
        dvec2(0.0, 200.0),
        0,
        dvec2(200.0, 200.0),
        default,
        default,
    );
    let first = hung(&mesh, 1, 0.0, &[dvec2(0.0, 200.0)], vec![first_pin]);
    let second = hung(&mesh, 2, GAP_MM, &[], vec![second_pin]);
    let mut solver = solver_of(vec![first, second]);
    let steps = steps_to_settle(&mut solver, SETTLE_STEPS);
    assert!(steps.is_some(), "not settled in {SETTLE_STEPS} steps");
}

/// The mean depth (z) of each of the two squares of `free_run`, millimetres.
fn depths_after(pin: Option<(f64, f64)>) -> [f64; 2] {
    let positions = free_run(pin);
    let mean = |piece: &Vec<DVec3>| piece.iter().map(|p| p.z).sum::<f64>() / piece.len() as f64;
    [mean(&positions[0]), mean(&positions[1])]
}

/// The steps of the two-piece pull tests: 0.1 s at 1/240 s, before the squares meet.
const PULL_STEPS: usize = 24;

#[test]
fn a_pin_between_two_free_pieces_with_equal_strengths_pulls_both_toward_each_other() {
    // Pass: after 24 steps of converged solves, the first square has moved toward the second (+z) and the second
    // toward the first (-z), each by at least 1 mm.
    let default = DEFAULT_PIN_STRENGTH_N_M;
    let [first, second] = depths_after(Some((default, default)));
    assert!(first >= 1.0, "the first moved {first} mm");
    assert!(
        GAP_MM - second >= 1.0,
        "the second moved {} mm",
        GAP_MM - second
    );
}

#[test]
fn a_ten_times_weaker_target_strength_moves_the_target_piece_less() {
    // Pass: after 24 steps with a target strength ten times lower than the strength on the held
    // piece, the second square has moved less than the first.
    let default = DEFAULT_PIN_STRENGTH_N_M;
    let [first, second] = depths_after(Some((default, default / 10.0)));
    let (moved_first, moved_second) = (first, GAP_MM - second);
    assert!(
        moved_second < moved_first,
        "the first moved {moved_first} mm, the second {moved_second} mm"
    );
}

#[test]
fn a_target_strength_of_zero_leaves_the_target_piece_as_if_there_were_no_pin() {
    // Pass: after 24 steps with a target strength of 0 and a held strength of 0.05 N/m (weak enough
    // that no cloth pair forms in any step of the pinned run, so contact never pushes the pieces
    // apart; measured: the first square moves 15.6 mm), every vertex of the second square is within
    // 1e-9 mm of where it is with no pin, and the first square has moved at least 10 mm.
    let free = free_run(None);
    let pinned = contact_free_run(WEAK_PIN_N_M, 0.0);
    let worst = max_distance(&free[1], &pinned[1]);
    assert!(worst <= 1e-9, "the second square differs by {worst} mm");
    let moved = max_distance(&free[0], &pinned[0]);
    assert!(moved >= 10.0, "the first square moved only {moved} mm");
}

#[test]
fn a_held_strength_of_zero_leaves_the_held_piece_as_if_there_were_no_pin() {
    // Pass: after 24 steps with a strength of 0 on the held piece and a target strength of 0.05 N/m
    // (weak enough that no cloth pair forms in any step of the pinned run, so contact never pushes
    // the pieces apart; measured: the second square moves 15.4 mm), every vertex of the first square
    // is within 1e-9 mm of where it is with no pin, and the second square has moved at least 10 mm.
    let free = free_run(None);
    let pinned = contact_free_run(0.0, WEAK_PIN_N_M);
    let worst = max_distance(&free[0], &pinned[0]);
    assert!(worst <= 1e-9, "the first square differs by {worst} mm");
    let moved = max_distance(&free[1], &pinned[1]);
    assert!(moved >= 10.0, "the second square moved only {moved} mm");
}

/// The positions of two squares falling together after `PULL_STEPS` steps, millimetres, with a pin
/// from the first's centre to the second's centre of strengths (held, target), or with no pin.
fn free_run(pin: Option<(f64, f64)>) -> Vec<Vec<DVec3>> {
    run_of(pin, false)
}

/// A pin strength, newtons per metre, weak enough that the pulled square of `free_run` does not
/// reach the other within `PULL_STEPS` steps.
const WEAK_PIN_N_M: f64 = 0.05;

/// `free_run` with a pin of strengths (held, target), asserting after every step that the solver
/// holds no cloth pair.
fn contact_free_run(held_n_m: f64, target_n_m: f64) -> Vec<Vec<DVec3>> {
    run_of(Some((held_n_m, target_n_m)), true)
}

/// The run of `free_run`; with `no_pairs` it asserts after every step that no cloth pair formed.
fn run_of(pin: Option<(f64, f64)>, no_pairs: bool) -> Vec<Vec<DVec3>> {
    let mesh = mesh();
    let centre = dvec2(100.0, 100.0);
    let pins = pin
        .map(|(held, target)| cloth_pin(&mesh, centre, 1, centre, held, target))
        .into_iter()
        .collect();
    let first = hung(&mesh, 1, 0.0, &[], pins);
    let second = hung(&mesh, 2, GAP_MM, &[], vec![]);
    let mut solver = solver_with(vec![first, second], CONVERGED);
    for step in 0..PULL_STEPS {
        solver.step();
        if no_pairs {
            assert_eq!(solver.most_pairs(), 0, "cloth pairs formed in step {step}");
        }
    }
    solver.positions_mm()
}

/// The largest distance between matching points of `a` and `b`, millimetres.
fn max_distance(a: &[DVec3], b: &[DVec3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| p.distance(*q))
        .fold(0.0, f64::max)
}

#[test]
fn a_pin_to_a_point_in_space_ignores_its_target_strength() {
    // Pass: a square hung by a pin at the middle of its top edge to a point in space, and held
    // sideways by a pin at its bottom right corner, gives bit-equal positions after 240 steps
    // whether the target strength is 1 or 100,000 newtons per metre.
    let run = |target_n_m: f64| {
        let mesh = mesh();
        let mut square = hung(&mesh, 1, 0.0, &[dvec2(100.0, 200.0)], vec![]);
        square.pins.push(vertex_pin(
            &mesh,
            nearest_vertex(&mesh, dvec2(200.0, 0.0)),
            PinGoal::Point(dvec3(400.0, LIFT_MM, 0.0)),
            DEFAULT_PIN_STRENGTH_N_M,
            target_n_m,
        ));
        for pin in &mut square.pins {
            pin.target_strength_n_m = target_n_m;
        }
        let mut solver = solver_of(vec![square]);
        for _ in 0..240 {
            solver.step();
        }
        solver.positions_mm()
    };
    assert_eq!(run(1.0), run(100_000.0));
}

/// The centroid of every vertex of `solver`, millimetres.
fn centroid(solver: &Solver) -> DVec3 {
    let all: Vec<DVec3> = solver.positions_mm().iter().flatten().copied().collect();
    all.iter().copied().sum::<DVec3>() / all.len() as f64
}

/// A 200 mm square at `height_mm`, facing down when `facing` is 1 and up when it is -1, with its
/// left middle pinned to its right middle at `strength_n_m` on both sides when `strength_n_m` is
/// above zero.
fn square_pinned_across(
    mesh: &PieceMesh,
    height_mm: f64,
    facing: f64,
    strength_n_m: f64,
) -> SimPiece {
    let mut square = piece(mesh, |p| dvec3(p.x, height_mm, facing * p.y), |_| false);
    if strength_n_m > 0.0 {
        let (left, right) = (dvec2(0.0, 100.0), dvec2(SIDE_MM, 100.0));
        square.pins = vec![cloth_pin(mesh, left, 0, right, strength_n_m, strength_n_m)];
    }
    square
}

#[test]
fn a_pin_across_a_square_in_free_fall_does_not_move_its_centroid_weak_in_normal_stiff_in_fitting() {
    // Pass: a 200 mm square falls from 5,000 mm for 200 steps with its left middle pinned to its
    // right middle on both sides, at 1,000 N/m in Normal mode and at 100,000 N/m in Fitting mode;
    // its centroid ends within 10 mm of the centroid of the same square without a pin in the same
    // mode, in every axis. The pin's forces sum to zero, so it cannot move the cloth as a whole.
    let mesh = mesh();
    let fall = |strength_n_m: f64, settings: SolverSettings| {
        let square = square_pinned_across(&mesh, 5000.0, 1.0, strength_n_m);
        let mut solver = solver_with(vec![square], settings);
        for _ in 0..200 {
            solver.step();
        }
        centroid(&solver)
    };
    for (strength_n_m, settings) in [
        (1000.0, SolverSettings::NORMAL),
        (100_000.0, SolverSettings::FITTING),
    ] {
        let moved = fall(strength_n_m, settings) - fall(0.0, settings);
        assert!(
            moved.abs().max_element() < 10.0,
            "strength {strength_n_m}: centroid moved {moved:?} mm against the unpinned square"
        );
    }
}

/// The centre of mass of every vertex of `solver`, millimetres.
fn mass_centre(solver: &Solver) -> DVec3 {
    let moments = solver.x.iter().zip(&solver.mass).map(|(x, m)| *x * *m);
    moments.sum::<DVec3>() / solver.mass.iter().sum::<f64>() * 1000.0
}

#[test]
fn two_squares_lying_on_each_other_and_pinned_together_fall_as_the_free_pair_does() {
    // Pass: two level 200 mm squares fall 1.8 mm apart from 5,000 mm, a spot of the upper one pinned
    // on both sides to a spot of the lower one 60 mm away, with cloth pairs between them; the centre
    // of mass of the two ends within 0.01 mm of where it is without the pin after 60 Normal steps at
    // 1,000 N/m, and within 10 mm after 200 Fitting steps at 100,000 N/m, where the swept check cuts
    // the Newton moves. The pin, the push and the friction all act between the squares, so their
    // forces sum to zero over the two, though not over either one. In both, the pinned run's clock
    // and the time its last step missed add up to the steps times the time step within 1e-9 s: a
    // step makes up what the one before it missed, up to one time step, and no step here misses
    // more.
    let mesh = mesh();
    let level = |id: u64, height_mm: f64| {
        let mut square = piece(&mesh, |p| dvec3(p.x, height_mm, -p.y), |_| false);
        square.piece = ObjectId::from_raw(id).unwrap();
        square
    };
    let fall = |pins: Vec<SimPin>, settings: SolverSettings, steps: usize| {
        let mut upper = level(2, 5001.8);
        upper.pins = pins;
        let mut solver = solver_with(vec![level(1, 5000.0), upper], settings);
        for _ in 0..steps {
            solver.step();
        }
        solver
    };
    let (at, to) = (dvec2(60.0, 100.0), dvec2(120.0, 100.0));
    for (strength_n_m, settings, steps, limit_mm) in [
        (1000.0, SolverSettings::NORMAL, 60, 0.01),
        (100_000.0, SolverSettings::FITTING, 200, 10.0),
    ] {
        let pin = cloth_pin(&mesh, at, 0, to, strength_n_m, strength_n_m);
        let pinned = fall(vec![pin], settings, steps);
        assert!(pinned.most_pairs() > 0, "no cloth pair formed");
        let unmade_s = steps as f64 * settings.time_step_s - pinned.time_s() - pinned.missed_s;
        assert!(
            unmade_s.abs() < 1e-9,
            "strength {strength_n_m}: {unmade_s} s were missed and not made up"
        );
        let moved = mass_centre(&pinned) - mass_centre(&fall(vec![], settings, steps));
        assert!(
            moved.length() < limit_mm,
            "strength {strength_n_m}: the centre of mass moved {moved} mm"
        );
    }
}

/// Drops the square pinned across, flat from 10 mm, in `settings` facing `facing`, and asserts that
/// no vertex goes below `first_floor_mm` (millimetres) after the first step or below the floor
/// after any later step, and that it settles.
fn assert_dropped_square_stays_above_the_floor(
    settings: SolverSettings,
    facing: f64,
    first_floor_mm: f64,
) {
    let mesh = mesh();
    let square = square_pinned_across(&mesh, 10.0, facing, DEFAULT_PIN_STRENGTH_N_M);
    let mut solver = solver_with(vec![square], settings);
    let mut first = None;
    let mut lowest = f64::MAX;
    let steps = settle_checking(&mut solver, |_, height| match first {
        None => first = Some(height),
        Some(_) => lowest = lowest.min(height),
    });
    let first = first.expect("the drop takes a first step");
    assert!(
        first >= first_floor_mm,
        "facing {facing}: the lowest vertex reached {first} mm after the first step"
    );
    assert!(
        lowest >= 0.0,
        "facing {facing}: the lowest vertex reached {lowest} mm after a later step"
    );
    assert!(
        steps.is_some(),
        "facing {facing}: not settled in {SETTLE_STEPS} steps"
    );
}

#[test]
fn a_pin_across_a_square_dropped_flat_keeps_it_above_the_floor_in_normal_mode() {
    // Pass: the square pinned left middle to right middle at the default strength, dropped flat from
    // 10 mm facing up and facing down, has no vertex below -2 mm after the first step (one that
    // pulls hard may dip under the floor by less than the 2 mm thickness, even when it converges)
    // or below 0 mm after a later one, and settles within 9,600 steps.
    for facing in [1.0, -1.0] {
        assert_dropped_square_stays_above_the_floor(SolverSettings::NORMAL, facing, -2.0);
    }
}

#[test]
fn a_pin_across_a_square_dropped_flat_keeps_it_above_the_floor_in_fitting_mode() {
    // Pass: as in Normal mode, in Fitting mode, except that the lowest vertex may reach -2 mm after
    // the first step: a first step that pulls hard may dip under the floor by less than the 2 mm
    // thickness (measured -1.672 mm).
    for facing in [1.0, -1.0] {
        assert_dropped_square_stays_above_the_floor(SolverSettings::FITTING, facing, -2.0);
    }
}

#[test]
fn a_square_pinned_centre_to_centre_to_one_below_it_stays_above_the_floor_in_normal_mode() {
    // Pass: two squares face down, the upper 30 mm above the lower and pinned centre to centre to it
    // at the default strength on both sides; no vertex goes below 0 mm after any step, no edge
    // passes through a triangle and no Newton iteration lacks a safe move after any step, some step
    // finds cloth pairs, and they settle within 9,600 steps.
    let mesh = mesh();
    let centre = dvec2(SIDE_MM / 2.0, SIDE_MM / 2.0);
    let mut upper = piece(&mesh, |p| dvec3(p.x, 40.0, p.y), |_| false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    upper.pins = vec![cloth_pin(
        &mesh,
        centre,
        1,
        centre,
        DEFAULT_PIN_STRENGTH_N_M,
        DEFAULT_PIN_STRENGTH_N_M,
    )];
    let lower = piece(&mesh, |p| dvec3(p.x, 10.0, p.y), |_| false);
    let mut solver = solver_of(vec![upper, lower]);
    let mut lowest = f64::MAX;
    let mut most_pairs = 0;
    let steps = settle_checking(&mut solver, |solver, height| {
        assert_clean_step(solver);
        most_pairs = most_pairs.max(solver.most_pairs());
        lowest = lowest.min(height);
    });
    assert!(most_pairs > 0, "the pin brought no cloth near cloth");
    assert!(lowest >= 0.0, "the lowest vertex reached {lowest} mm");
    assert!(steps.is_some(), "not settled in {SETTLE_STEPS} steps");
}

/// A Normal solver over a clamped level 100 mm square at a height of 100 mm, its front facing up,
/// and a free level 40 mm square at `height_mm` (millimetres) 300 mm to its side, out of contact
/// reach, whose vertex nearest its centre is pinned at zero strengths to the centre of the clamped
/// square.
fn side_scene(height_mm: f64) -> Solver {
    let target = level_piece(100.0, 100.0, 0.0, 0.0, true);
    let mut held = level_piece(40.0, height_mm, 300.0, 0.0, false);
    held.piece = ObjectId::from_raw(2).unwrap();
    let (corners, weights) = locate(&rectangle(100.0, 100.0, 20.0), dvec2(50.0, 50.0));
    let mesh = rectangle(40.0, 40.0, 20.0);
    let goal = PinGoal::Cloth {
        piece: 0,
        corners,
        weights,
    };
    let middle = nearest_vertex(&mesh, dvec2(20.0, 20.0));
    held.pins.push(vertex_pin(&mesh, middle, goal, 0.0, 0.0));
    solver_of(vec![target, held])
}

/// The place of the pin to cloth of a `side_scene` solver for a step from its positions, and the
/// point `side` collision thicknesses along its target triangle's front normal from its target
/// point, metres.
fn place_and_aim(solver: &Solver, side: f64) -> (DVec3, DVec3) {
    let pull = solver.pins.last().unwrap().pull().unwrap();
    let corners = pull.target.vertices.map(|v| solver.x[v as usize]);
    let aim = cloth_point(corners, pull.target.weights, side * COTTON.thickness_m);
    (*solver.step_data().places.last().unwrap(), aim)
}

#[test]
fn a_held_vertex_behind_its_target_is_aimed_one_thickness_behind_it() {
    // Pass: with the held vertex 10 mm behind the target's plane at the first step, the pin's
    // place is within 1e-9 m of the target point one collision thickness behind the target.
    let solver = side_scene(90.0);
    let (place, aim) = place_and_aim(&solver, -1.0);
    assert!(place.distance(aim) < 1e-9, "{place} m against {aim} m");
}

#[test]
fn a_held_vertex_in_front_of_its_target_is_aimed_one_thickness_in_front_of_it() {
    // Pass: with the held vertex 10 mm in front of the target's plane at the first step, the
    // pin's place is within 1e-9 m of the target point one collision thickness in front of it.
    let solver = side_scene(110.0);
    let (place, aim) = place_and_aim(&solver, 1.0);
    assert!(place.distance(aim) < 1e-9, "{place} m against {aim} m");
}

#[test]
fn a_held_vertex_moved_within_the_thickness_across_its_target_keeps_its_side() {
    // Pass: the held piece starts 10 mm behind the target's plane, is moved to 1 mm in front of
    // it (less than the 2 mm collision thickness) and stepped once; the held vertex is then still
    // in front of the plane by less than the thickness, and the pin's place for the next step is
    // within 1e-9 m of the target point one collision thickness behind the target.
    let mut solver = side_scene(90.0);
    for i in solver.ranges[1].clone() {
        solver.x[i].y = 0.101;
    }
    solver.step();
    let held_y = solver
        .pins
        .last()
        .unwrap()
        .pull()
        .unwrap()
        .held
        .point(&solver.x)
        .y;
    assert!(
        held_y > 0.1 && held_y < 0.1 + COTTON.thickness_m,
        "the held vertex is at {held_y} m"
    );
    let (place, aim) = place_and_aim(&solver, -1.0);
    assert!(place.distance(aim) < 1e-9, "{place} m against {aim} m");
}

#[test]
fn a_held_vertex_moved_more_than_the_thickness_across_its_target_changes_side() {
    // Pass: the held piece starts 10 mm behind the target's plane, is moved to 3 mm in front of it
    // (more than the 2 mm collision thickness) and stepped once; the held vertex is then still more
    // than the thickness in front of the plane, and the pin's place for the next step is within
    // 1e-9 m of the target point one collision thickness in front of the target.
    let mut solver = side_scene(90.0);
    for i in solver.ranges[1].clone() {
        solver.x[i].y = 0.103;
    }
    solver.step();
    let held_y = solver
        .pins
        .last()
        .unwrap()
        .pull()
        .unwrap()
        .held
        .point(&solver.x)
        .y;
    assert!(
        held_y > 0.1 + COTTON.thickness_m,
        "the held vertex is at {held_y} m"
    );
    let (place, aim) = place_and_aim(&solver, 1.0);
    assert!(place.distance(aim) < 1e-9, "{place} m against {aim} m");
}

#[test]
fn a_held_vertex_in_its_target_plane_is_aimed_one_thickness_in_front_of_it() {
    // Pass: with the held vertex 1e-13 m behind the target's plane at the first step (in the plane
    // up to rounding), the pin's place is within 1e-9 m of the target point one collision
    // thickness in front of the target.
    let solver = side_scene(100.0 - 1e-10);
    let (place, aim) = place_and_aim(&solver, 1.0);
    assert!(place.distance(aim) < 1e-9, "{place} m against {aim} m");
}
