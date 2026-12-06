// SPDX-License-Identifier: GPL-3.0-only
//! A front bodice block built from commands survives the native format with identical geometry.

use glam::dvec2;
use seamwright_doc::pattern::{PatternGeometry, SegmentShape, Severity};
use seamwright_doc::{Value, native};

use crate::builtin::pattern::fixtures::{
    choices, geometry, pattern_session, point_at, points, run, segment_between, selected, snapshot,
    vertex_at,
};

/// A bodice block with curve points, a moved shoulder tip, a split waist, a bent side, an
/// internal perpendicular line and a rounded corner writes to the native format and reads back
/// with the same content, outline length, flattened outline and bit-identical point positions.
#[test]
fn a_bodice_block_round_trips_with_identical_geometry() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_polygon",
        &[
            (
                "vertices",
                points(&[
                    (0.0, 0.0),
                    (230.0, 0.0),
                    (245.0, 220.0),
                    (200.0, 260.0),
                    (185.0, 395.0),
                    (75.0, 420.0),
                    (30.0, 395.0),
                    (0.0, 350.0),
                ]),
            ),
            (
                "kinds",
                choices(&[
                    "corner", "corner", "corner", "curve", "corner", "corner", "curve", "corner",
                ]),
            ),
            ("name", Value::Text("Front bodice".into())),
        ],
    )
    .unwrap();
    let piece = selected(&s)[0];
    let shoulder_tip = vertex_at(&s, piece, dvec2(185.0, 395.0));
    run(
        &mut s,
        "pattern.move",
        &[
            ("objects", Value::RefList(vec![shoulder_tip])),
            ("delta", Value::Point(dvec2(5.0, -3.0))),
        ],
    )
    .unwrap();
    assert_eq!(point_at(&s, shoulder_tip), dvec2(190.0, 392.0));
    let waist = segment_between(&s, piece, dvec2(0.0, 0.0), dvec2(230.0, 0.0));
    run(
        &mut s,
        "pattern.split_segment",
        &[
            ("segment", Value::Ref(Some(waist))),
            ("mode", Value::Choice("at_ratio".into())),
        ],
    )
    .unwrap();
    let side = segment_between(&s, piece, dvec2(230.0, 0.0), dvec2(245.0, 220.0));
    run(
        &mut s,
        "pattern.bend_segment",
        &[
            ("segment", Value::Ref(Some(side))),
            ("t", Value::number(0.5)),
            ("to", Value::Point(dvec2(233.0, 110.0))),
        ],
    )
    .unwrap();
    let bent = geometry(&s);
    assert_ne!(bent.edge(side).unwrap().shape, SegmentShape::Line);
    let waist_mid = vertex_at(&s, piece, dvec2(115.0, 0.0));
    run(
        &mut s,
        "pattern.add_perpendicular_line",
        &[
            ("source", Value::Ref(Some(waist_mid))),
            ("reference", Value::Choice("x_axis".into())),
            ("length", Value::mm(300.0)),
        ],
    )
    .unwrap();
    let underarm = vertex_at(&s, piece, dvec2(245.0, 220.0));
    run(
        &mut s,
        "pattern.smooth_corner",
        &[
            ("point", Value::Ref(Some(underarm))),
            ("length", Value::mm(8.0)),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let p = g.piece(piece).unwrap();
    assert_eq!(p.name, "Front bodice");
    assert_eq!(p.internals.len(), 1);
    assert!(g.issues().iter().all(|i| i.severity != Severity::Error));
    let doc = snapshot(&s);
    let catalog = s.registry().catalog().clone();
    let loaded = native::read(
        &native::write(&doc, None, None, &catalog).unwrap(),
        &catalog,
    )
    .unwrap();
    assert_eq!(loaded.document.content(), doc.content());
    let (a, b) = (
        PatternGeometry::build(&doc),
        PatternGeometry::build(&loaded.document),
    );
    let (pa, pb) = (a.piece(piece).unwrap(), b.piece(piece).unwrap());
    assert_eq!(
        pa.outline.path.length().to_bits(),
        pb.outline.path.length().to_bits()
    );
    assert_eq!(pa.outline.path.flatten(0.01), pb.outline.path.flatten(0.01));
    for v in pa.outline.vertices() {
        assert_eq!(
            a.point(v).unwrap().to_array().map(f64::to_bits),
            b.point(v).unwrap().to_array().map(f64::to_bits)
        );
    }
}
