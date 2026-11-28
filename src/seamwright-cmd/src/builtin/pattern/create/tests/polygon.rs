// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the polygon command.

use glam::{DVec2, dvec2};
use seamwright_doc::Value;
use seamwright_doc::pattern::{PatternError, SegmentShape};
use seamwright_geom::ParamCurve;

use crate::CommandError;
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, choices, geometry, pattern_session, points, run, snapshot,
    undo,
};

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

/// The reflection of `point` across the line through `origin` with the direction `axis`, computed
/// from the projection onto the axis.
fn reflect(point: DVec2, origin: DVec2, axis: DVec2) -> DVec2 {
    let unit = axis.normalize();
    let rel = point - origin;
    origin + 2.0 * rel.dot(unit) * unit - rel
}

/// Draws a polygon of corner end vertices and bezier middle vertices off the mirror axis, mirrored
/// in `mode`, and asserts that every mirrored edge is the reflection of its drawn edge, travelled
/// backwards, within 1e-6 mm.
fn assert_bezier_mirror(mode: &str, vertices: &[(f64, f64)], handles: &[(f64, f64)], axis: DVec2) {
    let count = vertices.len();
    let mut kinds = vec!["bezier"; count];
    kinds[0] = "corner";
    kinds[count - 1] = "corner";
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_polygon",
        &[
            ("vertices", points(vertices)),
            ("kinds", choices(&kinds)),
            ("handles", points(handles)),
            ("mirror", Value::Choice(mode.into())),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let outline = &g.pieces()[0].outline;
    let drawn = count - 1;
    assert_eq!(outline.edges.len(), 2 * drawn, "{mode}");
    let curves = outline.path.curves();
    let origin = dvec2(vertices[0].0, vertices[0].1);
    for m in 0..drawn {
        let original = &outline.edges[drawn - 1 - m];
        let mirror = &outline.edges[drawn + m];
        assert_eq!(original.curves.len(), 1, "{mode}");
        assert_eq!(mirror.curves.len(), 1, "{mode}");
        let original = &curves[original.curves.start];
        let mirror = &curves[mirror.curves.start];
        for step in 0..=10 {
            let t = f64::from(step) / 10.0;
            assert_point_close(
                mirror.eval(t),
                reflect(original.eval(1.0 - t), origin, axis),
                1e-6,
            );
        }
    }
}

#[test]
fn mirror_of_a_bezier_polygon_is_the_reflection_in_the_local_mode() {
    assert_bezier_mirror(
        "local",
        &[(0.0, 0.0), (50.0, 10.0), (70.0, 50.0), (60.0, 80.0)],
        &[(0.0, 0.0), (10.0, 5.0), (-4.0, 12.0), (0.0, 0.0)],
        dvec2(3.0, 4.0),
    );
}

#[test]
fn mirror_of_a_bezier_polygon_is_the_reflection_in_the_x_axis_mode() {
    assert_bezier_mirror(
        "x_axis",
        &[(0.0, 0.0), (30.0, 40.0), (70.0, 50.0), (100.0, 0.0)],
        &[(0.0, 0.0), (10.0, 5.0), (10.0, -5.0), (0.0, 0.0)],
        dvec2(1.0, 0.0),
    );
}

#[test]
fn mirror_of_a_bezier_polygon_is_the_reflection_in_the_y_axis_mode() {
    assert_bezier_mirror(
        "y_axis",
        &[(0.0, 0.0), (30.0, 20.0), (35.0, 70.0), (0.0, 100.0)],
        &[(0.0, 0.0), (5.0, 10.0), (5.0, -10.0), (0.0, 0.0)],
        dvec2(0.0, 1.0),
    );
}
