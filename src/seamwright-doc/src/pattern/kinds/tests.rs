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

/// A kind id with its groups, each an id and the parameter names it holds.
type ExpectedGroups<'a> = (&'a str, &'a [(&'a str, &'a [&'a str])]);

/// Each kind states its property groups, in order, as the table lists them.
#[test]
fn every_pattern_kind_groups_its_parameters_as_listed() {
    let expected: [ExpectedGroups<'_>; 5] = [
        (
            "pattern.point",
            &[
                ("pattern.point", &["at", "smooth"]),
                ("pattern.lock", &["locked"]),
            ],
        ),
        (
            "pattern.segment",
            &[
                (
                    "pattern.segment",
                    &[
                        "start",
                        "end",
                        "shape",
                        "handle_start",
                        "handle_end",
                        "weight",
                        "via",
                    ],
                ),
                ("pattern.lock", &["locked"]),
            ],
        ),
        (
            "pattern.contour",
            &[
                ("pattern.contour", &["segments", "closed", "role"]),
                ("pattern.lock", &["locked"]),
            ],
        ),
        (
            "pattern.piece",
            &[
                ("pattern.piece", &["name", "outline", "internals"]),
                ("pattern.lock", &["locked"]),
            ],
        ),
        (
            "pattern.guide",
            &[
                ("pattern.guide", &["origin", "angle"]),
                ("pattern.lock", &["locked"]),
            ],
        ),
    ];
    let schemas = kind_schemas();
    for (kind, groups) in expected {
        let schema = schemas.iter().find(|s| s.id.to_string() == kind).unwrap();
        let found: Vec<(String, Vec<String>)> = schema
            .params
            .groups()
            .iter()
            .map(|g| {
                (
                    g.id.to_string(),
                    g.params.iter().map(|p| p.to_string()).collect(),
                )
            })
            .collect();
        let want: Vec<(String, Vec<String>)> = groups
            .iter()
            .map(|(id, params)| {
                (
                    id.to_string(),
                    params.iter().map(|p| p.to_string()).collect(),
                )
            })
            .collect();
        assert_eq!(found, want, "{kind}");
    }
}
