// SPDX-License-Identifier: GPL-3.0-only
//! The creation commands' output survives the native file format.

use glam::dvec2;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{Value, native};

use crate::builtin::pattern::fixtures::{choices, pattern_session, points, run};

/// Every kind of created piece writes to the native format and reads back with the same content,
/// outlines and lengths.
#[test]
fn created_pieces_round_trip_through_the_native_format() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_rectangle",
        &[
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
            ("count", Value::Int(2)),
        ],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.create_ellipse",
        &[
            ("width", Value::mm(60.0)),
            ("height", Value::mm(30.0)),
            ("centre", Value::Point(dvec2(300.0, 0.0))),
        ],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.create_circle",
        &[
            ("size", Value::mm(40.0)),
            ("centre", Value::Point(dvec2(400.0, 0.0))),
        ],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.create_polygon",
        &[
            (
                "vertices",
                points(&[(0.0, 200.0), (80.0, 210.0), (60.0, 290.0)]),
            ),
            ("kinds", choices(&["corner", "bezier", "curve"])),
            ("handles", points(&[(0.0, 0.0), (10.0, 15.0), (0.0, 0.0)])),
        ],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.create_spiral",
        &[
            ("width", Value::mm(5.0)),
            ("pitch", Value::mm(10.0)),
            ("length", Value::mm(400.0)),
            ("centre", Value::Point(dvec2(600.0, 0.0))),
        ],
    )
    .unwrap();
    run(
        &mut s,
        "pattern.create_freehand",
        &[(
            "samples",
            points(&[(700.0, 0.0), (760.0, 10.0), (750.0, 70.0), (705.0, 60.0)]),
        )],
    )
    .unwrap();
    let doc = s.active_document().unwrap().editor().document().clone();
    let catalog = s.registry().catalog().clone();
    let bytes = native::write(&doc, None, None, &catalog).unwrap();
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert_eq!(loaded.document.content(), doc.content());
    let (a, b) = (
        PatternGeometry::build(&doc),
        PatternGeometry::build(&loaded.document),
    );
    assert_eq!(a.pieces().len(), 7);
    assert_eq!(b.pieces().len(), 7);
    for (p, q) in a.pieces().iter().zip(b.pieces()) {
        assert_eq!(p.outline.path.flatten(0.01), q.outline.path.flatten(0.01));
        assert_eq!(
            p.outline.path.length().to_bits(),
            q.outline.path.length().to_bits()
        );
    }
}
