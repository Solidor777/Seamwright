// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the selection: order, distinct ids and the primary object.

use super::*;

/// The object id with the number `n`.
fn id(n: u64) -> ObjectId {
    ObjectId::from_raw(n).unwrap()
}

/// A selection keeps each id once, in first-seen order, and its last id is the primary.
#[test]
fn from_ids_keeps_first_occurrences_in_order_and_the_last_is_primary() {
    let (a, b, c) = (id(1), id(2), id(3));
    let s = Selection::from_ids([b, a, b, c]);
    assert_eq!(s.ids(), &[b, a, c]);
    assert_eq!(s.primary(), Some(c));
    assert!(s.contains(a));
    assert!(!s.contains(id(4)));
    assert_eq!(s.len(), 3);
    assert!(Selection::new().is_empty());
    assert_eq!(Selection::new().primary(), None);
    assert_eq!(Selection::default(), Selection::new());
}
