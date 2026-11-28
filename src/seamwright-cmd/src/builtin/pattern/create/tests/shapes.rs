// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the rectangle, ellipse and circle commands.

use seamwright_doc::pattern::SegmentShape;
use seamwright_doc::{ObjectId, SchemaError, Value};

use crate::CommandError;
use crate::builtin::pattern::fixtures::{
    assert_close, geometry, pattern_session, run, snapshot, undo,
};

#[test]
fn every_creation_command_runs_undoes_and_compares() {
    for (id, params) in [
        (
            "pattern.create_rectangle",
            vec![("width", Value::mm(100.0)), ("height", Value::mm(50.0))],
        ),
        (
            "pattern.create_ellipse",
            vec![("width", Value::mm(100.0)), ("height", Value::mm(50.0))],
        ),
        ("pattern.create_circle", vec![("size", Value::mm(80.0))]),
    ] {
        let mut s = pattern_session();
        let before = snapshot(&s);
        run(&mut s, id, &params).unwrap();
        assert_eq!(geometry(&s).pieces().len(), 1, "{id}");
        undo(&mut s);
        assert_eq!(snapshot(&s).content(), before.content(), "{id}");
    }
}

#[test]
fn replication_spaces_copies_by_extent_plus_interval() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_rectangle",
        &[
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
            ("count", Value::Int(3)),
            ("interval", Value::mm(10.0)),
        ],
    )
    .unwrap();
    let xs: Vec<f64> = geometry(&s)
        .pieces()
        .iter()
        .map(|p| p.bounds.min.x)
        .collect();
    assert_eq!(xs.len(), 3);
    for (x, want) in xs.iter().zip([0.0, 110.0, 220.0]) {
        assert_close(*x, want, 1e-9);
    }
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_rectangle",
        &[
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
            ("count", Value::Int(3)),
            ("interval", Value::mm(10.0)),
            ("angle", Value::rad(std::f64::consts::FRAC_PI_2)),
        ],
    )
    .unwrap();
    let ys: Vec<f64> = geometry(&s)
        .pieces()
        .iter()
        .map(|p| p.bounds.min.y)
        .collect();
    for (y, want) in ys.iter().zip([0.0, 60.0, 120.0]) {
        assert_close(*y, want, 1e-9);
    }
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        1
    );
}

#[test]
fn replicated_copies_get_numbered_names() {
    for (name, want) in [
        ("Front", vec!["Front", "Front 2", "Front 3"]),
        ("", vec!["", "", ""]),
    ] {
        let mut s = pattern_session();
        run(
            &mut s,
            "pattern.create_rectangle",
            &[
                ("width", Value::mm(100.0)),
                ("height", Value::mm(50.0)),
                ("count", Value::Int(3)),
                ("name", Value::Text(name.to_owned())),
            ],
        )
        .unwrap();
        let names: Vec<String> = geometry(&s)
            .pieces()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        assert_eq!(names, want);
    }
}

#[test]
fn ellipses_and_circles_are_exact_conics() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_ellipse",
        &[("width", Value::mm(200.0)), ("height", Value::mm(100.0))],
    )
    .unwrap();
    let g = geometry(&s);
    let o = &g.pieces()[0].outline;
    assert!(o.edges.iter().all(|e| e.shape == SegmentShape::Conic));
    assert_close(o.path.length(), 484.4224110273838, 1e-6);
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_circle",
        &[
            ("size_by", Value::Choice("circumference".into())),
            ("size", Value::mm(300.0)),
        ],
    )
    .unwrap();
    assert_close(geometry(&s).pieces()[0].outline.path.length(), 300.0, 1e-6);
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_circle",
        &[
            ("size_by", Value::Choice("radius".into())),
            ("size", Value::mm(10.0)),
        ],
    )
    .unwrap();
    assert_close(geometry(&s).pieces()[0].bounds.size().x, 20.0, 1e-9);
}

#[test]
fn created_pieces_become_the_selection() {
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_circle",
        &[("size", Value::mm(50.0)), ("count", Value::Int(2))],
    )
    .unwrap();
    let ids: Vec<ObjectId> = geometry(&s).pieces().iter().map(|p| p.id).collect();
    assert_eq!(
        s.active_document().unwrap().selection().ids(),
        ids.as_slice()
    );
    assert_eq!(
        s.active_document().unwrap().selection().primary(),
        ids.last().copied()
    );
}

#[test]
fn zero_or_non_finite_sizes_are_refused_without_an_undo_step() {
    let mut s = pattern_session();
    assert!(matches!(
        run(
            &mut s,
            "pattern.create_rectangle",
            &[("width", Value::mm(0.0)), ("height", Value::mm(5.0))]
        ),
        Err(CommandError::Params(SchemaError::OutOfRange { .. }))
    ));
    assert!(matches!(
        run(
            &mut s,
            "pattern.create_ellipse",
            &[("width", Value::mm(f64::NAN)), ("height", Value::mm(5.0))]
        ),
        Err(CommandError::Params(SchemaError::NotFinite { .. }))
    ));
    assert!(matches!(
        run(
            &mut s,
            "pattern.create_circle",
            &[("size", Value::mm(-3.0))]
        ),
        Err(CommandError::Params(SchemaError::OutOfRange { .. }))
    ));
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        0
    );
}

/// A 64-character name with copies still creates every copy: the base is cut so each copy name
/// fits in 64 characters and ends with its number.
#[test]
fn long_names_are_cut_so_every_copy_is_created() {
    let name = "n".repeat(64);
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_rectangle",
        &[
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
            ("count", Value::Int(3)),
            ("name", Value::Text(name.clone())),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let names: Vec<&str> = g.pieces().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.len(), 3);
    assert_eq!(names[0], name);
    assert!(names[1].ends_with(" 2") && names[1].chars().count() == 64);
    assert!(names[2].ends_with(" 3") && names[2].chars().count() == 64);
}

/// The cut counts characters, so a name of multi-byte characters is never split inside one.
#[test]
fn name_cut_keeps_whole_characters() {
    let name = "é".repeat(64);
    let mut s = pattern_session();
    run(
        &mut s,
        "pattern.create_rectangle",
        &[
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
            ("count", Value::Int(2)),
            ("name", Value::Text(name)),
        ],
    )
    .unwrap();
    let g = geometry(&s);
    let copy = g.pieces()[1].name.clone();
    assert_eq!(copy, format!("{} 2", "é".repeat(62)));
}
