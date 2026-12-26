// SPDX-License-Identifier: GPL-3.0-only
//! The interface the solver asks for the contact geometry of cloth against cloth, and the
//! processor's answer.

use glam::DVec3;

use crate::cloth_contact::{ClothContact, ContactPair};

/// A source of the pairs of cloth elements near each other and of the safe share of a move.
///
/// One geometry serves one `ClothContact` for its whole life. An implementation gives the pairs
/// of `ClothContact::find_pairs`, in its order and with its weights. The share it gives may be
/// smaller than that of `ClothContact::sweep_fraction`.
pub(crate) trait ContactGeometry: Send {
    /// The pairs of `ClothContact::find_pairs` at the positions `x` (metres), in its order.
    fn pairs(&mut self, contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair>;

    /// The share of the move `dx` from `x` (metres) that is safe: 0.0 for no move, exactly 1.0
    /// when nothing limits it.
    fn safe_share(&mut self, contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64;
}

/// The pair search and swept check of `ClothContact` on the processor.
pub(crate) struct ProcessorContact;

impl ContactGeometry for ProcessorContact {
    fn pairs(&mut self, contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair> {
        contact.find_pairs(x)
    }

    fn safe_share(&mut self, contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64 {
        contact.sweep_fraction(x, dx)
    }
}
