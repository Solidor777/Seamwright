// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the pattern kind schemas.

use super::*;
use crate::fixtures::{p as pn, pattern_catalog};

/// The five kinds register in a catalog, and a parameter default is the one the table states.
#[test]
fn the_kind_schemas_register_in_a_catalog() {
    let cat = pattern_catalog();
    let k = PatternKinds::new();
    for id in [&k.point, &k.segment, &k.contour, &k.piece, &k.guide] {
        assert!(cat.kind(id).is_some(), "{id}");
    }
    assert_eq!(
        cat.kind(&k.segment)
            .unwrap()
            .params
            .get(&pn("weight"))
            .unwrap()
            .default,
        Some(Value::number(1.0))
    );
}
