// SPDX-License-Identifier: GPL-3.0-only
//! The solver with the contact geometry of a graphics card.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::{DVec3, dvec3};
use seamwright_doc::ObjectId;

use super::card::{stack_of_five, two_hung_squares};
use super::seams::{CLOSED_MM, squares_over_the_cube, widest_mm};
use super::{assert_clean_step, cube_on_the_ground, horizontal_square_scene, level_piece};
use crate::cloth_contact::card::CardContact;
use crate::cloth_contact::card::tests::{pair_key, shared_run};
use crate::cloth_contact::{ClothContact, ContactPair};
use crate::cloth_solver::ClothSolver;
use crate::fabric::COTTON;
use crate::linear::card::tests::with_own_device;
use crate::linear::card::{CardCg, CardRun, GraphicsCard, MSG_CARD_FAILED};
use crate::settings::SolverSettings;
use crate::sim_mod::qn;
use crate::solver::{ContactGeometry, ProcessorCg, ProcessorContact, SimScene, Solver};

/// The card's contact geometry with its pairs checked against the processor's.
struct Compared {
    /// The card's geometry.
    card: CardContact,
    /// The pairs compared so far.
    seen: Arc<AtomicUsize>,
}

impl ContactGeometry for Compared {
    fn pairs(&mut self, contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair> {
        let pairs = self.card.pairs(contact, x);
        let want = ProcessorContact.pairs(contact, x);
        assert_eq!(
            pairs.iter().map(pair_key).collect::<Vec<_>>(),
            want.iter().map(pair_key).collect::<Vec<_>>()
        );
        self.seen.fetch_add(pairs.len(), Ordering::Relaxed);
        pairs
    }

    fn safe_share(&mut self, contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64 {
        self.card.safe_share(contact, x, dx)
    }
}

/// A Normal solver over `scene` with the processor's linear solve and the card's contact geometry,
/// its pairs checked against the processor's; with the card's run and the count of pairs compared.
fn compared(scene: SimScene) -> (Solver, Arc<CardRun>, Arc<AtomicUsize>) {
    let run = shared_run();
    let seen = Arc::new(AtomicUsize::new(0));
    let geometry = Compared {
        card: CardContact::new(Arc::clone(&run)),
        seen: Arc::clone(&seen),
    };
    let solver = Solver::with_parts(
        scene,
        SolverSettings::NORMAL,
        Box::new(ProcessorCg),
        Box::new(geometry),
    );
    (solver, run, seen)
}

/// One step of `solver` that is clean and in which the card of `run` has not failed.
fn step_on_the_card(solver: &mut Solver, run: &CardRun) {
    solver.step();
    assert_clean_step(solver);
    assert!(run.failure().is_none(), "{:?}", run.failure());
}

/// Steps `scene` `steps` times as `compared` builds it and asserts that it met pairs.
fn assert_the_processors_pairs(scene: SimScene, steps: usize) {
    let (mut solver, run, seen) = compared(scene);
    for _ in 0..steps {
        step_on_the_card(&mut solver, &run);
    }
    assert!(seen.load(Ordering::Relaxed) > 0, "nothing touched");
}

#[test]
fn a_sheet_over_a_cube_has_the_processors_pairs() {
    // Pass: a 500 mm square dropped onto the cube, stepped 240 times in Normal with the card's
    // contact geometry, has the processor's pairs in every Newton iteration, finds some, and
    // every step is clean.
    let (_, scene) = horizontal_square_scene(vec![cube_on_the_ground()], 500.0, 210.0);
    assert_the_processors_pairs(scene, 240);
}

#[test]
fn a_stack_and_a_far_piece_have_the_processors_pairs() {
    // Pass: as above for a stack of five squares with a sixth square of side 100 mm 6 m away,
    // over 80 steps. The far square makes the coordinates from the middle about 3 m.
    let mut scene = stack_of_five(20.0);
    let mut far = level_piece(100.0, 10.0, 6000.0, 0.0, false);
    far.piece = ObjectId::from_raw(6).unwrap();
    scene.pieces.push(far);
    assert_the_processors_pairs(scene, 80);
}

#[test]
fn pinned_squares_have_the_processors_pairs() {
    // Pass: as above for two hung squares with a pin between their centres, over 20 steps past
    // the first that has a pair, which comes within 240 steps.
    let (mut solver, run, seen) = compared(two_hung_squares());
    let mut touching = 0;
    for _ in 0..240 {
        step_on_the_card(&mut solver, &run);
        if seen.load(Ordering::Relaxed) > 0 {
            touching += 1;
            if touching > 20 {
                break;
            }
        }
    }
    assert!(seen.load(Ordering::Relaxed) > 0, "nothing touched");
}

#[test]
fn the_card_finds_the_same_pairs_with_a_seam() {
    // Pass: two squares sewn at their facing edges and dropped onto the cube, stepped 480 times in
    // Normal with the card's contact geometry, have the processor's pairs in every Newton
    // iteration, close the seam and cross nowhere. A closed tie's two points lie within the reach
    // of contact, so a card that did not leave them out would list pairs the processor does not.
    let scene = squares_over_the_cube();
    let (mut solver, run, _) = compared(scene.clone());
    for _ in 0..480 {
        solver.step();
    }
    assert!(run.failure().is_none(), "{:?}", run.failure());
    let widest = widest_mm(&solver, &scene);
    assert!(widest < CLOSED_MM, "a tie is {widest} mm long");
    assert_eq!(solver.crossing_count(), 0, "edges pass through triangles");
}

#[test]
fn cloth_thrown_onto_cloth_has_the_processors_pairs_and_does_not_cross() {
    // Pass: as above for a square moving down at 5 m/s from 50 mm above a clamped square, over
    // 120 steps. Each step is clean, so no edge passes through a triangle.
    let clamped = level_piece(300.0, 100.0, 0.0, 0.0, true);
    let mut thrown = level_piece(200.0, 150.0, 0.0, 0.0, false);
    thrown.piece = ObjectId::from_raw(2).unwrap();
    let first = clamped.positions.len();
    let scene = SimScene {
        pieces: vec![clamped, thrown],
        solids: vec![],
        fabric: COTTON,
        seams: Vec::new(),
    };
    let (mut solver, run, seen) = compared(scene);
    // Metres per second.
    solver.v[first..].fill(dvec3(0.0, -5.0, 0.0));
    for _ in 0..120 {
        step_on_the_card(&mut solver, &run);
    }
    assert!(seen.load(Ordering::Relaxed) > 0, "nothing touched");
}

#[test]
fn cloth_that_starts_overlapping_moves_on_the_card() {
    // Pass: two squares that overlap in one plane have marked pairs, and in 60 Normal steps with
    // the card's contact geometry no Newton iteration finds no safe move.
    let first = level_piece(300.0, 100.0, 0.0, 0.0, false);
    let mut second = level_piece(300.0, 100.0, 100.0, 0.0, false);
    second.piece = ObjectId::from_raw(2).unwrap();
    let scene = SimScene {
        pieces: vec![first, second],
        solids: vec![],
        fabric: COTTON,
        seams: Vec::new(),
    };
    let run = shared_run();
    let mut solver = Solver::with_parts(
        scene,
        SolverSettings::NORMAL,
        Box::new(ProcessorCg),
        Box::new(CardContact::new(Arc::clone(&run))),
    );
    assert!(solver.marked_pairs() > 0);
    for _ in 0..60 {
        solver.step();
    }
    assert!(run.failure().is_none(), "{:?}", run.failure());
    assert_eq!(
        solver.held_iterations(),
        0,
        "a Newton iteration found no safe move"
    );
}

#[test]
fn a_card_lost_before_contact_work_leaves_the_run_on_the_processor() {
    // Pass: a run whose linear solve and contact work are on the card, which is lost after 30
    // steps, goes on for 10 clean steps and reports that the card failed. A card made from a
    // device has no adapter, so asking for a second device would report that there is no card.
    with_own_device(|device| {
        let card = Arc::new(GraphicsCard::of(device));
        let run = Arc::new(CardRun::new(Arc::clone(&card)));
        let mut solver = Solver::with_parts(
            stack_of_five(34.0),
            SolverSettings::NORMAL,
            Box::new(CardCg::new(Arc::clone(&run))),
            Box::new(CardContact::new(run)),
        );
        for _ in 0..30 {
            solver.step();
        }
        assert_eq!(ClothSolver::fallback(&solver), None);
        card.lose_device();
        let time_at_loss = solver.time_s();
        for _ in 0..10 {
            solver.step();
            assert_clean_step(&solver);
        }
        let fallback = ClothSolver::fallback(&solver).expect("the loss is reported");
        assert_eq!(*fallback.key(), qn(MSG_CARD_FAILED));
        assert!(solver.time_s() > time_at_loss);
    });
}
