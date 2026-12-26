// SPDX-License-Identifier: GPL-3.0-only
//! The solver with the contact geometry of a graphics card.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::DVec3;

use super::{assert_clean_step, cube_on_the_ground, horizontal_square_scene};
use crate::cloth_contact::card::CardContact;
use crate::cloth_contact::card::tests::{pair_key, shared_run};
use crate::cloth_contact::{ClothContact, ContactPair};
use crate::settings::SolverSettings;
use crate::solver::{ContactGeometry, ProcessorCg, ProcessorContact, Solver};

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

#[test]
fn a_sheet_over_a_cube_has_the_processors_pairs() {
    // Pass: a 500 mm square dropped onto the cube, stepped 240 times in Normal with the card's
    // contact geometry, has the processor's pairs in every Newton iteration, finds some, and
    // every step is clean.
    let (_, scene) = horizontal_square_scene(vec![cube_on_the_ground()], 500.0, 210.0);
    let run = shared_run();
    let seen = Arc::new(AtomicUsize::new(0));
    let geometry = Compared {
        card: CardContact::new(Arc::clone(&run)),
        seen: Arc::clone(&seen),
    };
    let mut solver = Solver::with_parts(
        scene,
        SolverSettings::NORMAL,
        Box::new(ProcessorCg),
        Box::new(geometry),
    );
    for _ in 0..240 {
        solver.step();
        assert_clean_step(&solver);
        assert!(run.failure().is_none(), "{:?}", run.failure());
    }
    assert!(seen.load(Ordering::Relaxed) > 0, "the folds did not touch");
}
