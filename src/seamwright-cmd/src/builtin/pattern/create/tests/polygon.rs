// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the polygon command.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::{PatternError, SegmentShape};

use super::{
    assert_close, assert_point_close, choices, geometry, pattern_session, points, run, snapshot,
    undo,
};
use crate::CommandError;

#[test]
fn every_new_command_runs_undoes_and_compares() {
    let samples: Vec<(f64, f64)> = (0..60)
        .map(|i| {
            let a = f64::from(i).to_radians() * 6.0;
            (50.0 * a.cos(), 50.0 * a.sin())
        })
        .collect();
    for (id, params) in [
        (
            "pattern.create_polygon",
            vec![(
                "vertices",
                points(&[(0.0, 0.0), (100.0, 0.0), (50.0, 80.0)]),
            )],
        ),
        (
            "pattern.create_spiral",
            vec![
                ("width", Value::mm(5.0)),
                ("pitch", Value::mm(10.0)),
                ("length", Value::mm(300.0)),
            ],
        ),
        (
            "pattern.create_freehand",
            vec![("samples", points(&samples))],
        ),
    ] {
        let mut s = pattern_session();
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        assert_eq!(geometry(&s).pieces().len(), 1, "{id}");
        assert_eq!(
            s.active_document().unwrap().selection().ids().len(),
            1,
            "{id}"
        );
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn polygon_corners_curves_and_bezier_vertices() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_polygon",
        &[
            (
                "vertices",
                points(&[
                    (0.0, 0.0),
                    (100.0, 0.0),
                    (120.0, 50.0),
                    (100.0, 100.0),
                    (0.0, 100.0),
                ]),
            ),
            (
                "kinds",
                choices(&["corner", "corner", "curve", "bezier", "corner"]),
            ),
            (
                "handles",
                points(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (-30.0, 0.0), (0.0, 0.0)]),
            ),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    let shapes: Vec<SegmentShape> = o.edges.iter().map(|e| e.shape).collect();
    assert_eq!(
        shapes,
        [
            SegmentShape::Line,
            SegmentShape::Spline,
            SegmentShape::Bezier,
            SegmentShape::Line
        ]
    );
    assert_eq!(o.edges[1].via.len(), 1);
    assert_point_close(g.point(o.edges[1].via[0]).unwrap(), dvec2(120.0, 50.0), 0.0);
}

#[test]
fn coincident_polygon_vertices_are_merged_or_refused() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_polygon",
        &[(
            "vertices",
            points(&[(0.0, 0.0), (0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]),
        )],
    )
    .unwrap();
    assert_eq!(geometry(&s).pieces()[0].outline.edges.len(), 3);
    let err = run(
        &mut s,
        "pattern.create_polygon",
        &[("vertices", points(&[(0.0, 0.0), (0.0, 0.0), (10.0, 0.0)]))],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(
            PatternError::TooFewPoints {
                needed: 3,
                found: 2
            }
            .message()
        )
    );
    let err = run(
        &mut s,
        "pattern.create_polygon",
        &[
            ("vertices", points(&[(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)])),
            ("kinds", choices(&["corner"])),
        ],
    )
    .unwrap_err();
    assert_eq!(
        err,
        CommandError::Failed(PatternError::ListLengthMismatch { param: "kinds" }.message())
    );
}

#[test]
fn mirror_creation_reflects_the_drawn_half() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_polygon",
        &[
            (
                "vertices",
                points(&[(0.0, 0.0), (50.0, 20.0), (40.0, 80.0), (0.0, 100.0)]),
            ),
            ("mirror", Value::Choice("local".into())),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    assert_eq!(o.edges.len(), 6);
    assert_close(o.path.signed_area().unwrap().abs(), 7200.0, 1e-9);
}
