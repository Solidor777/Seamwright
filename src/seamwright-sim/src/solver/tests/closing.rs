// SPDX-License-Identifier: GPL-3.0-only
//! Pins that start away from their goal: they share their pull between two cloths by their split,
//! pull cloth that cannot follow with a level pull, carry what hangs from their piece and leave
//! resting cloth where it is in a rebuilt solver.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;
use seamwright_geom::{Solid, SolidShape};

use super::{
    CLAMP_N_M, assert_clean_step, cube_on_the_ground, level_piece, mass_centre_mm, nearest_vertex,
    piece, rectangle, scene_solver, steps_to_settle, vertex_pin, with_strength,
};
use crate::place::{cloth_point, locate};
use crate::settings::SolverSettings;
use crate::solver::{GRAVITY_M_S2, PinForce, PinGoal, SimPiece, SimPin, Solver};

/// The distance of the vertex `vertex` of the first piece of `solver` from `place`, millimetres.
fn gap_mm(solver: &Solver, vertex: usize, place: DVec3) -> f64 {
    solver.positions_mm()[0][vertex].distance(place)
}

/// A pin of `strength_n_m` from the pattern point `at` of a level square of side `side_mm` to the
/// pattern point `to` of the first piece, a square of the same side.
fn level_pin(side_mm: f64, at: DVec2, to: DVec2, strength_n_m: f64) -> SimPin {
    let mesh = rectangle(side_mm, side_mm, 20.0);
    let (corners, weights) = locate(&mesh, to);
    let goal = PinGoal::Cloth {
        piece: 0,
        corners,
        weights,
    };
    let (corners, weights) = locate(&mesh, at);
    let mut pin = vertex_pin(&mesh, 0, goal, strength_n_m);
    (pin.corners, pin.weights) = (corners, weights);
    pin
}

/// The pattern point of the upper square that each of the 30 pins of a pair holds, millimetres.
fn pair_points() -> impl Iterator<Item = DVec2> {
    (0..30).map(|i| {
        dvec2(
            20.0 + 50.0 * f64::from(i % 5),
            25.0 + 50.0 * f64::from(i / 5),
        )
    })
}

/// Two level 300 mm squares at the heights `low_mm` and `high_mm`, the upper pinned by the 30 pins
/// of `split` to the points of the lower 60 mm farther along its pattern x axis when `pinned`.
fn pair(low_mm: f64, high_mm: f64, split: f64, pinned: bool) -> Vec<SimPiece> {
    let lower = level_piece(300.0, low_mm, 0.0, 0.0, false);
    let mut upper = level_piece(300.0, high_mm, 0.0, 0.0, false);
    upper.piece = ObjectId::from_raw(2).unwrap();
    if pinned {
        upper.pins = pair_points()
            .map(|at| {
                let to = at + dvec2(60.0, 0.0);
                let mut pin = level_pin(300.0, at, to, DEFAULT_PIN_STRENGTH_N_M);
                pin.split = split;
                pin
            })
            .collect();
    }
    vec![lower, upper]
}

/// The held point and the target point of each pin of `pair` at `positions`, millimetres.
fn pair_spots(positions: &[Vec<DVec3>]) -> Vec<(DVec3, DVec3)> {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let spot = |piece: &[DVec3], at: DVec2| {
        let (corners, weights) = locate(&mesh, at);
        cloth_point(corners.map(|v| piece[v as usize]), weights, 0.0)
    };
    pair_points()
        .map(|at| {
            let to = at + dvec2(60.0, 0.0);
            (spot(&positions[1], at), spot(&positions[0], to))
        })
        .collect()
}

/// Steps `solver` 240 times, asserting that each step is clean.
fn step_pair(solver: &mut Solver) {
    for _ in 0..240 {
        solver.step();
        assert_clean_step(solver);
    }
}

/// Asserts that every pin of `pair` has closed: its two points less than `apart_mm` apart in the
/// ground plane.
fn assert_closed(positions: &[Vec<DVec3>], apart_mm: f64) {
    for (held, target) in pair_spots(positions) {
        let apart = (held.x - target.x).hypot(held.z - target.z);
        assert!(apart < apart_mm, "a pin's points are {apart} mm apart");
    }
}

#[test]
fn a_pair_on_the_floor_closes_its_pins_flat_and_comes_to_rest_at_uneven_splits() {
    // Pass: of two squares on the floor, the upper pinned to the lower 60 mm along by 30 pins, at
    // the splits 0.25 and 1, the run is settled within 480 steps; every pin's points end less than
    // 1 mm apart in the ground plane at 0.25 and less than 5 mm at 1, where a one-sided pin may
    // stay up to 4 mm open, and each piece spans less than 6 mm in height.
    for (split, apart_mm) in [(0.25, 1.0), (1.0, 5.0)] {
        let pieces = pair(2.0, 3.8, split, true);
        let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
        let settled = (1..=480).find(|_| {
            solver.step();
            assert_clean_step(&solver);
            solver.is_settled()
        });
        assert!(settled.is_some(), "split {split}: not settled");
        let positions = solver.positions_mm();
        assert_closed(&positions, apart_mm);
        for piece in &positions {
            let low = piece.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
            let high = piece.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
            assert!(high - low < 6.0, "a piece spans {} mm", high - low);
        }
    }
}

#[test]
fn a_falling_pair_closes_its_pins_and_falls_level_with_a_free_pair() {
    // Pass: two squares falling from 10 m, pinned by 30 pins of split 0.5, end 240 steps with their
    // centre of mass less than 1 mm from the height of the same pair with no pins and every pin's
    // points less than 1 mm apart in the ground plane.
    let run = |pinned: bool| {
        let pieces = pair(10_000.0, 10_001.8, 0.5, pinned);
        let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
        step_pair(&mut solver);
        solver
    };
    let (pinned, free) = (run(true), run(false));
    let apart = (mass_centre_mm(&pinned).y - mass_centre_mm(&free).y).abs();
    assert!(apart < 1.0, "{apart} mm from the free pair's height");
    assert_closed(&pinned.positions_mm(), 1.0);
}

#[test]
fn an_uneven_split_moves_a_falling_pair_the_way_its_larger_share_points() {
    // Pass: two squares falling from 10 m, the upper pinned to the lower 60 mm along x by 30 pins
    // of split 1, have their centre of mass more than 10 mm along x after 60 steps. A pull shared
    // equally leaves it where it is.
    let pieces = pair(10_000.0, 10_001.8, 1.0, true);
    let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
    let start_mm = mass_centre_mm(&solver).x;
    for _ in 0..60 {
        solver.step();
        assert_clean_step(&solver);
    }
    let moved = mass_centre_mm(&solver).x - start_mm;
    assert!(moved > 10.0, "the pair moved {moved} mm along x");
}

/// A 300 mm square hung in the XY plane from y = 600 mm at the positions `positions`, or flat there
/// when `None`, with point pins of `strength_n_m` on its two top corners to where they hang flat.
/// Returns the solver, the held vertices and the places.
fn hung_by_corners(
    positions: Option<Vec<DVec3>>,
    strength_n_m: f64,
) -> (Solver, [usize; 2], [DVec3; 2]) {
    let mesh = rectangle(300.0, 300.0, 20.0);
    let flat = |p: DVec2| dvec3(p.x, p.y + 600.0, 0.0);
    let corners = [dvec2(0.0, 300.0), dvec2(300.0, 300.0)];
    let held = corners.map(|c| nearest_vertex(&mesh, c));
    let places = corners.map(flat);
    let mut square = piece(&mesh, flat, |_| false);
    if let Some(positions) = positions {
        square.positions = positions;
    }
    square.pins = (0..2)
        .map(|i| {
            let goal = PinGoal::Point(places[i]);
            vertex_pin(&mesh, held[i], goal, strength_n_m)
        })
        .collect();
    let solver = scene_solver(vec![square], vec![], SolverSettings::NORMAL);
    (solver, held.map(|v| v as usize), places)
}

#[test]
fn a_weak_pin_rests_and_a_new_solver_leaves_the_cloth_where_it_is() {
    // Pass: a 300 mm square hung by its top corners with pins of 5 N/m rests with each corner more
    // than 2 mm from its place; a new solver from those positions moves no vertex 0.5 mm in 240
    // steps.
    let (mut first, ..) = hung_by_corners(None, 5.0);
    assert!(
        steps_to_settle(&mut first, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let positions = first.positions_mm().remove(0);
    let (mut solver, held, places) = hung_by_corners(Some(positions.clone()), 5.0);
    for (vertex, place) in held.into_iter().zip(places) {
        let gap = gap_mm(&first, vertex, place);
        assert!(gap > 2.0, "{gap} mm from its place");
    }
    for _ in 0..240 {
        solver.step();
    }
    let worst = solver.positions_mm()[0]
        .iter()
        .zip(&positions)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max);
    assert!(worst < 0.5, "a vertex moved {worst} mm");
}

#[test]
fn a_pin_to_a_point_closes_when_it_also_carries_a_heavier_piece_pinned_to_its_own() {
    // Pass: a 100 mm by 20 mm strap with one pin of the default strength from its top middle to a
    // point 60 mm above it, and a 100 mm square of five times its weight pinned by its top corners
    // to the strap's lower corners, settle within 4800 steps with the strap's pin open by the
    // weight of both over its strength, within 1 percent.
    let (band, skirt) = (rectangle(100.0, 20.0, 20.0), rectangle(100.0, 100.0, 20.0));
    let mut strap = piece(&band, |p| dvec3(p.x, p.y + 700.0, 0.0), |_| false);
    let top = nearest_vertex(&band, dvec2(50.0, 20.0));
    let place = strap.positions[top as usize] + dvec3(0.0, 60.0, 0.0);
    let goal = PinGoal::Point(place);
    strap.pins = vec![vertex_pin(&band, top, goal, DEFAULT_PIN_STRENGTH_N_M)];
    let mut square = piece(&skirt, |p| dvec3(p.x, p.y + 600.0, 4.0), |_| false);
    square.piece = ObjectId::from_raw(2).unwrap();
    square.pins = [0.0, 100.0]
        .map(|x| {
            let (corners, weights) = locate(&band, dvec2(x, 0.0));
            let goal = PinGoal::Cloth {
                piece: 0,
                corners,
                weights,
            };
            let corner = nearest_vertex(&skirt, dvec2(x, 100.0));
            vertex_pin(&skirt, corner, goal, DEFAULT_PIN_STRENGTH_N_M)
        })
        .to_vec();
    let mut solver = scene_solver(vec![strap, square], vec![], SolverSettings::NORMAL);
    let sag_mm = weight_n(&solver) / DEFAULT_PIN_STRENGTH_N_M * 1000.0;
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let gap = gap_mm(&solver, top as usize, place);
    assert!(
        (gap - sag_mm).abs() < 0.01 * sag_mm,
        "{gap} mm open, {sag_mm} mm is the spring's sag"
    );
}

/// The weight of every piece of `solver` together, newtons.
fn weight_n(solver: &Solver) -> f64 {
    GRAVITY_M_S2 * solver.mass.iter().sum::<f64>()
}

/// The size of the pull, newtons, of the last pin of `solver`, a pin to a point.
fn last_pull_n(solver: &Solver) -> f64 {
    let Some(PinForce::Spring(spring)) = solver.pins.last().map(|pin| &pin.force) else {
        panic!("the last pin is not a pin to a point");
    };
    spring.law.pull(spring.gap(&solver.x)).length()
}

#[test]
fn a_pin_that_cannot_close_pulls_the_same_after_1_and_after_5_seconds() {
    // Pass: a 100 mm square clamped at every vertex, with a pin of the default strength from its
    // middle to a point 200 mm above it, pulls within 1 percent of twice its weight after 240 steps
    // and after 1,200, its held vertex moves less than 0.05 mm between the two, and the run is
    // settled at the end.
    let mut square = level_piece(100.0, 100.0, 0.0, 0.0, true);
    let mesh = rectangle(100.0, 100.0, 20.0);
    let middle = nearest_vertex(&mesh, dvec2(50.0, 50.0));
    let goal = PinGoal::Point(square.positions[middle as usize] + dvec3(0.0, 200.0, 0.0));
    square
        .pins
        .push(vertex_pin(&mesh, middle, goal, DEFAULT_PIN_STRENGTH_N_M));
    let mut solver = scene_solver(vec![square], vec![], SolverSettings::NORMAL);
    let want_n = 2.0 * weight_n(&solver);
    let mut held = Vec::new();
    for steps in [240, 960] {
        for _ in 0..steps {
            solver.step();
        }
        let pull = last_pull_n(&solver);
        assert!(
            (pull - want_n).abs() < 0.01 * want_n,
            "{pull} N of {want_n} at {} s",
            solver.time_s()
        );
        held.push(solver.positions_mm()[0][middle as usize]);
    }
    let moved = held[0].distance(held[1]);
    assert!(moved < 0.05, "the held vertex moved {moved} mm");
    assert!(solver.is_settled(), "not settled after 1,200 steps");
}

#[test]
fn a_pair_over_a_cube_is_not_thrown_by_its_pins_and_comes_to_rest() {
    // Pass: two squares over a 200 mm cube, the upper pinned to the lower 60 mm along by 5 pins at
    // the split 0.25, settle within 960 steps with no vertex ever above 260 mm and their centre of
    // mass never below 150 mm; the upper square starts at 203.8 mm, and a pair that slides off the
    // cube falls to the floor.
    let mut pieces = pair(202.0, 203.8, 0.25, true);
    let chosen = [0, 4, 12, 25, 29].map(|i| pieces[1].pins[i]);
    pieces[1].pins = chosen.to_vec();
    let solids = vec![cube_on_the_ground()];
    let mut solver = scene_solver(pieces, solids, SolverSettings::NORMAL);
    let settled = (1..=960).find(|&step| {
        solver.step();
        assert_clean_step(&solver);
        let highest = solver.x.iter().map(|x| x.y * 1000.0).fold(0.0, f64::max);
        assert!(
            highest < 260.0,
            "a vertex is {highest} mm up in step {step}"
        );
        let centre = mass_centre_mm(&solver).y;
        assert!(centre > 150.0, "the pair is {centre} mm up in step {step}");
        solver.is_settled()
    });
    assert!(settled.is_some(), "not settled in 960 steps");
}

#[test]
fn a_pair_over_a_sphere_pinned_at_an_uneven_split_comes_to_rest() {
    // Pass: two squares over a sphere of 150 mm radius, the upper pinned to the lower 60 mm along
    // by 5 pins at the split 0.75, are settled within 480 steps (2 s).
    let mut pieces = pair(302.0, 303.8, 0.75, true);
    let chosen = [0, 4, 12, 25, 29].map(|i| pieces[1].pins[i]);
    pieces[1].pins = chosen.to_vec();
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        dvec3(0.0, 150.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    let mut solver = scene_solver(pieces, vec![sphere], SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 480).is_some(),
        "not settled in 480 steps"
    );
}

/// The widest distance, millimetres, of a pin to cloth of `solver` from its aim.
fn widest_cloth_gap_mm(solver: &Solver) -> f64 {
    let pulls = solver.pins.iter().filter_map(|pin| pin.pull());
    pulls
        .map(|pull| pull.gap(&solver.x).length() * 1000.0)
        .fold(0.0, f64::max)
}

#[test]
fn a_strong_pin_closes_no_slower_than_a_default_one() {
    // Pass: of two squares falling from 10 m, the upper pinned to the lower 60 mm along by one pin,
    // the pin is less than 2 mm from its aim within 480 steps at the default strength, and at
    // 100,000 N/m after no more steps than that.
    let steps_to_close = |strength_n_m: f64| {
        let mut pieces = pair(10_000.0, 10_001.8, 0.5, true);
        pieces[1].pins = vec![SimPin {
            strength_n_m,
            ..pieces[1].pins[12]
        }];
        let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
        (1..=480).find(|_| {
            solver.step();
            widest_cloth_gap_mm(&solver) < 2.0
        })
    };
    let default = steps_to_close(DEFAULT_PIN_STRENGTH_N_M).expect("the default pin closes");
    let strong = steps_to_close(100_000.0);
    assert!(
        strong.is_some_and(|steps| steps <= default),
        "the strong pin took {strong:?} steps, the default one {default}"
    );
}

#[test]
fn a_pair_joined_by_closed_pins_stays_closed_under_a_strong_tug() {
    // Pass: of two hanging 300 mm squares, the upper clamped at every vertex and the lower joined
    // edge to edge below it by 5 closed pins, with 10 times its weight pulling down on its lowest
    // row for 0.5 s and then let go, every pin stays less than 1 mm from its aim in every step, the
    // 2 s after the tug included.
    let mesh = rectangle(300.0, 300.0, 20.0);
    let upper = with_strength(
        piece(&mesh, |p| dvec3(p.x, p.y + 400.0, 0.0), |_| true),
        CLAMP_N_M,
    );
    let mut lower = piece(&mesh, |p| dvec3(p.x, p.y + 100.0, 2.0), |_| false);
    lower.piece = ObjectId::from_raw(2).unwrap();
    lower.pins = (0..5)
        .map(|i| {
            let x = 75.0 * f64::from(i);
            let (at, to) = (dvec2(x, 300.0), dvec2(x, 0.0));
            level_pin(300.0, at, to, DEFAULT_PIN_STRENGTH_N_M)
        })
        .collect();
    let mut solver = scene_solver(vec![upper, lower], vec![], SolverSettings::NORMAL);
    for _ in 0..480 {
        solver.step();
    }
    let below = solver.ranges[1].clone();
    let weight_n = GRAVITY_M_S2 * solver.mass[below.clone()].iter().sum::<f64>();
    let low = below
        .clone()
        .map(|i| solver.x[i].y)
        .fold(f64::INFINITY, f64::min);
    let row: Vec<usize> = below.filter(|&i| solver.x[i].y < low + 0.003).collect();
    let force_n = 10.0 * weight_n / row.len() as f64;
    let h = solver.settings().time_step_s;
    for step in 1..=600 {
        if step <= 120 {
            // A steady force over one step of backward Euler is the change of velocity h F / m.
            for &i in &row {
                solver.v[i].y -= h * force_n / solver.mass[i];
            }
        }
        solver.step();
        let gap = widest_cloth_gap_mm(&solver);
        assert!(gap < 1.0, "a pin is {gap} mm open in step {step}");
    }
}
