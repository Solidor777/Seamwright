// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the spiral command.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::PatternError;

use super::{geometry, pattern_session, run};
use crate::CommandError;

#[test]
fn spiral_inner_edge_has_the_requested_length() {
    for (length_of, length) in [("inner", 660.4630900926562), ("outer", 754.9488191279937)] {
        let mut s = pattern_session();
        run(
            &mut s,
            "pattern.create_spiral",
            &[
                ("width", Value::mm(5.0)),
                ("pitch", Value::mm(10.0)),
                ("length", Value::mm(length)),
                ("length_of", Value::Choice(length_of.into())),
            ],
        )
        .unwrap();
        let g = geometry(&s);
        let o = &g.pieces()[0].outline;
        assert!(o.path.self_intersections().is_empty(), "{length_of}");
        assert!(
            o.vertices()
                .iter()
                .any(|v| g.point(*v).unwrap().distance(dvec2(50.0, 0.0)) < 0.05),
            "{length_of}"
        );
    }
}

#[test]
fn spiral_strips_may_not_overlap_the_next_turn() {
    let mut s = pattern_session();
    let err = run(
        &mut s,
        "pattern.create_spiral",
        &[
            ("width", Value::mm(10.0)),
            ("pitch", Value::mm(10.0)),
            ("length", Value::mm(300.0)),
        ],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::SpiralOverlap.message())
    );
}
