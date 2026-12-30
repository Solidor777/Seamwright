// SPDX-License-Identifier: GPL-3.0-only
//! Pins that start away from their goal: they close at 250 mm/s, share their pull between two
//! cloths by their split, wait with a level pull for cloth that is stuck, carry what hangs from their
//! piece, keep their pull across a rebuilt solver and hold a run unsettled while they close.

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;
use seamwright_doc::cloth::DEFAULT_PIN_STRENGTH_N_M;
use seamwright_geom::{Solid, SolidShape};

use super::{
    assert_clean_step, cube_on_the_ground, level_piece, mass_centre_mm, nearest_vertex, piece,
    rectangle, scene_solver, steps_to_settle, vertex_pin,
};
use crate::place::{cloth_point, locate};
use crate::settings::SolverSettings;
use crate::solver::{GRAVITY_M_S2, PinGoal, SimPiece, SimPin, Solver};

/// A 100 mm square hung in the XY plane with its lowest edge at y = 500 mm and one pin on its top
/// middle vertex for each entry of `pins`: the place's offset from the vertex (millimetres), the
/// strength (newtons per metre) and the starting pull (newtons). Returns the solver, the vertex and
/// the places.
fn small_scene(
    pins: &[(DVec3, f64, f64)],
    settings: SolverSettings,
) -> (Solver, usize, Vec<DVec3>) {
    let mesh = rectangle(100.0, 100.0, 20.0);
    let top = nearest_vertex(&mesh, dvec2(50.0, 100.0));
    let mut square = piece(&mesh, |p| dvec3(p.x, p.y + 500.0, 0.0), |_| false);
    let held = square.positions[top as usize];
    let places: Vec<DVec3> = pins.iter().map(|(offset, ..)| held + *offset).collect();
    square.pins = pins
        .iter()
        .zip(&places)
        .map(|(&(_, strength, pull_n), &place)| {
            let mut pin = vertex_pin(&mesh, top, PinGoal::Point(place), strength);
            pin.pull_n = pull_n;
            pin
        })
        .collect();
    let solver = scene_solver(vec![square], vec![], settings);
    (solver, top as usize, places)
}

/// The distance of the vertex `vertex` of the first piece of `solver` from `place`, millimetres.
fn gap_mm(solver: &Solver, vertex: usize, place: DVec3) -> f64 {
    solver.positions_mm()[0][vertex].distance(place)
}

/// Steps `solver` until it has taken `to` steps, given that it has taken `from`.
fn step_to(solver: &mut Solver, from: &mut usize, to: usize) {
    for _ in *from..to {
        solver.step();
    }
    *from = to;
}

#[test]
fn a_pin_300_mm_away_closes_in_1_2_seconds() {
    // Pass: a pin of 1,000 N/m with its place 300 mm above its vertex leaves 45 to 55 mm after
    // 1.00 s, more than 8 mm after 1.15 s and less than 1 mm after 1.25 s, in Normal and in
    // Animation.
    for (settings, per_second) in [
        (SolverSettings::NORMAL, 240),
        (SolverSettings::ANIMATION, 480),
    ] {
        let pins = [(dvec3(0.0, 300.0, 0.0), 1000.0, 0.0)];
        let (mut solver, held, places) = small_scene(&pins, settings);
        let mut taken = 0;
        step_to(&mut solver, &mut taken, per_second);
        let gap = gap_mm(&solver, held, places[0]);
        assert!((45.0..55.0).contains(&gap), "{gap} mm after 1.00 s");
        step_to(&mut solver, &mut taken, per_second * 115 / 100);
        let gap = gap_mm(&solver, held, places[0]);
        assert!(gap > 8.0, "{gap} mm after 1.15 s");
        step_to(&mut solver, &mut taken, per_second * 125 / 100);
        let gap = gap_mm(&solver, held, places[0]);
        assert!(gap < 1.0, "{gap} mm after 1.25 s");
    }
}

#[test]
fn a_pin_whose_cloth_moved_closes_the_new_distance_gradually() {
    // Pass: a pin of 5 N/m that starts with a pull of 0.05 N and its place 100 mm above its vertex
    // leaves more than 25 mm after 48 steps and less than 10 mm after 240.
    let pins = [(dvec3(0.0, 100.0, 0.0), 5.0, 0.05)];
    let (mut solver, held, places) = small_scene(&pins, SolverSettings::NORMAL);
    let mut taken = 0;
    step_to(&mut solver, &mut taken, 48);
    let gap = gap_mm(&solver, held, places[0]);
    assert!(gap > 25.0, "{gap} mm after 48 steps");
    step_to(&mut solver, &mut taken, 240);
    let gap = gap_mm(&solver, held, places[0]);
    assert!(gap < 10.0, "{gap} mm after 240 steps");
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

#[test]
fn a_run_does_not_settle_while_a_pin_is_closing() {
    // Pass: two clamped level 100 mm squares 150 mm apart, the second pinned from its middle to the
    // middle of the first at strength 0, are not settled after 130 steps (the pin closes in 144)
    // and are settled after 150.
    let first = level_piece(100.0, 100.0, 0.0, 0.0, true);
    let mut second = level_piece(100.0, 100.0, 150.0, 0.0, true);
    second.piece = ObjectId::from_raw(2).unwrap();
    let middle = dvec2(50.0, 50.0);
    second.pins.push(level_pin(100.0, middle, middle, 0.0));
    let mut solver = scene_solver(vec![first, second], vec![], SolverSettings::NORMAL);
    let mut taken = 0;
    let mut settled_at = |steps: usize| {
        for _ in taken..steps {
            solver.step();
            assert_clean_step(&solver);
        }
        taken = steps;
        solver.is_settled()
    };
    assert!(!settled_at(130));
    assert!(settled_at(150));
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

/// Asserts that every pin of `pair` has closed flat: its two points less than 1 mm apart in the
/// ground plane, and each piece less than `height_mm` from its lowest vertex to its highest.
fn assert_closed_flat(positions: &[Vec<DVec3>], height_mm: f64) {
    for (held, target) in pair_spots(positions) {
        let apart = (held.x - target.x).hypot(held.z - target.z);
        assert!(apart < 1.0, "a pin's points are {apart} mm apart");
    }
    for piece in positions {
        let low = piece.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let high = piece.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        assert!(high - low < height_mm, "a piece spans {} mm", high - low);
    }
}

#[test]
fn a_pair_on_the_floor_closes_its_pins_flat_and_comes_to_rest_at_uneven_splits() {
    // Pass: of two squares on the floor, the upper pinned to the lower 60 mm along by 30 pins, at
    // the splits 0.25 and 1, the run is settled after 240 steps; every pin's points end less than
    // 1 mm apart in the ground plane and each piece spans less than 6 mm in height.
    for split in [0.25, 1.0] {
        let pieces = pair(2.0, 3.8, split, true);
        let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
        step_pair(&mut solver);
        assert!(solver.is_settled(), "split {split}: not settled");
        assert_closed_flat(&solver.positions_mm(), 6.0);
    }
}

#[test]
fn a_falling_pair_closes_its_pins_flat_and_level_with_a_free_pair() {
    // Pass: two squares falling from 10 m, pinned by 30 pins of split 0.5, end 240 steps with their
    // centre of mass less than 1 mm from the height of the same pair with no pins, every pin's
    // points less than 1 mm apart in the ground plane and each piece spanning less than 15 mm.
    let run = |pinned: bool| {
        let pieces = pair(10_000.0, 10_001.8, 0.5, pinned);
        let mut solver = scene_solver(pieces, vec![], SolverSettings::NORMAL);
        step_pair(&mut solver);
        solver
    };
    let (pinned, free) = (run(true), run(false));
    let apart = (mass_centre_mm(&pinned).y - mass_centre_mm(&free).y).abs();
    assert!(apart < 1.0, "{apart} mm from the free pair's height");
    assert_closed_flat(&pinned.positions_mm(), 15.0);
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
/// when `None`, with point pins of `strength_n_m` on its two top corners to where they hang flat,
/// each starting with the pull of `pulls_n`. Returns the solver, the held vertices and the places.
fn hung_by_corners(
    positions: Option<Vec<DVec3>>,
    strength_n_m: f64,
    pulls_n: [f64; 2],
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
            let mut pin = vertex_pin(&mesh, held[i], goal, strength_n_m);
            pin.pull_n = pulls_n[i];
            pin
        })
        .collect();
    let solver = scene_solver(vec![square], vec![], SolverSettings::NORMAL);
    (solver, held.map(|v| v as usize), places)
}

/// The settled scene of `hung_by_corners` at 5 N/m: its positions (millimetres) and pulls
/// (newtons), with the solver it came from.
fn settled_weak() -> (Solver, Vec<DVec3>, [f64; 2]) {
    let (mut solver, ..) = hung_by_corners(None, 5.0, [0.0; 2]);
    assert!(
        steps_to_settle(&mut solver, 4800).is_some(),
        "not settled in 4800 steps"
    );
    let positions = solver.positions_mm().remove(0);
    let pulls = solver.pin_pulls_n();
    let pulls = [pulls[0], pulls[1]];
    (solver, positions, pulls)
}

#[test]
fn a_weak_pin_rests_and_a_new_solver_leaves_the_cloth_where_it_is() {
    // Pass: a 300 mm square hung by its top corners with pins of 5 N/m rests with each pin pulling
    // and more than 2 mm from its place; a new solver from those positions and pulls moves no
    // vertex 0.5 mm in 240 steps.
    let (first, positions, pulls) = settled_weak();
    let (mut solver, held, places) = hung_by_corners(Some(positions.clone()), 5.0, pulls);
    for (vertex, place) in held.into_iter().zip(places) {
        let gap = gap_mm(&first, vertex, place);
        assert!(gap > 2.0, "{gap} mm from its place");
    }
    assert!(pulls.iter().all(|pull| *pull > 0.0), "pulls {pulls:?}");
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
fn a_stronger_strength_takes_up_the_sag_gradually() {
    // Pass: the settled weak scene rebuilt at 100 N/m moves each corner less than 2 mm in its first
    // step and leaves each less than 2 mm from its place after 120.
    let (_, positions, pulls) = settled_weak();
    let (mut solver, held, places) = hung_by_corners(Some(positions.clone()), 100.0, pulls);
    solver.step();
    for vertex in held {
        let moved = solver.positions_mm()[0][vertex].distance(positions[vertex]);
        assert!(moved < 2.0, "a corner moved {moved} mm in one step");
    }
    for _ in 1..120 {
        solver.step();
    }
    for (vertex, place) in held.into_iter().zip(places) {
        let gap = gap_mm(&solver, vertex, place);
        assert!(gap < 2.0, "{gap} mm from its place");
    }
}

#[test]
fn two_pins_that_pull_one_spot_apart_let_the_run_settle() {
    // Pass: two pins of the default strength on one vertex, to places 50 mm to its left and to its
    // right, settle within 2400 steps with the vertex 49 to 51 mm from each.
    let pins = [-50.0, 50.0].map(|x| (dvec3(x, 0.0, 0.0), DEFAULT_PIN_STRENGTH_N_M, 0.0));
    let (mut solver, held, places) = small_scene(&pins, SolverSettings::NORMAL);
    assert!(
        steps_to_settle(&mut solver, 2400).is_some(),
        "not settled in 2400 steps"
    );
    for place in places {
        let gap = gap_mm(&solver, held, place);
        assert!((49.0..51.0).contains(&gap), "{gap} mm from a place");
    }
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

#[test]
fn a_pin_on_cloth_that_cannot_follow_waits_with_a_level_pull() {
    // Pass: a 100 mm square clamped at every vertex, with a pin of the default strength from its
    // middle to a point 200 mm above it, takes a pull within 1 percent of twice its weight after 60
    // steps and after 180, and is settled then, with the pin still open.
    let mut square = level_piece(100.0, 100.0, 0.0, 0.0, true);
    let mesh = rectangle(100.0, 100.0, 20.0);
    let middle = nearest_vertex(&mesh, dvec2(50.0, 50.0));
    let goal = PinGoal::Point(square.positions[middle as usize] + dvec3(0.0, 200.0, 0.0));
    square
        .pins
        .push(vertex_pin(&mesh, middle, goal, DEFAULT_PIN_STRENGTH_N_M));
    let mut solver = scene_solver(vec![square], vec![], SolverSettings::NORMAL);
    let want_n = 2.0 * weight_n(&solver);
    let mut taken = 0;
    for steps in [60, 180] {
        step_to(&mut solver, &mut taken, steps);
        let pull = *solver.pin_pulls_n().last().unwrap();
        assert!(
            (pull - want_n).abs() < 0.01 * want_n,
            "{pull} N of {want_n} after {steps} steps"
        );
    }
    assert!(solver.is_settled(), "not settled after 180 steps");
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
