// SPDX-License-Identifier: GPL-3.0-only
//! Tests for object ids.

use super::*;

/// Zero is reserved, and every other number round-trips.
#[test]
fn zero_is_not_an_object_id() {
    assert_eq!(ObjectId::from_raw(0), None);
    assert_eq!(ObjectId::from_raw(7).map(ObjectId::raw), Some(7));
}
