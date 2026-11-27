// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pattern building blocks.

use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;

use glam::DVec2;
use seamwright_doc::pattern::{ContourRole, PatternGeometry};
use seamwright_doc::{Editor, Message, ParamName, Value};
use seamwright_geom::{Curve, LineSeg, ellipse};

use super::{
    ContourDesc, EdgeDesc, NodeDesc, PieceDesc, check_pieces, extent_along, insert_piece,
    read_piece, replica_offsets,
};
use crate::CommandError;
use crate::builtin::builtin_registry;

/// An editor over the built-in catalog with an empty document.
fn editor() -> Editor {
    let registry = builtin_registry().unwrap();
    Editor::new(registry.catalog().clone())
}

/// The label of every edit in this file.
fn label() -> Message {
    Message::parse("pattern.create_rectangle").unwrap()
}

/// A node at (`x`, `y`) millimetres with the edge `edge`.
fn node(x: f64, y: f64, smooth: bool, edge: EdgeDesc) -> NodeDesc {
    NodeDesc {
        at: DVec2::new(x, y),
        smooth,
        edge,
    }
}

/// A piece whose closed outline has one edge of each kind, and one open internal contour.
fn varied_piece() -> PieceDesc {
    let outline = ContourDesc {
        role: ContourRole::Outline,
        closed: true,
        nodes: vec![
            node(0.0, 0.0, false, EdgeDesc::Line),
            node(
                100.0,
                0.0,
                true,
                EdgeDesc::Bezier {
                    handle_start: DVec2::new(10.0, -5.0),
                    handle_end: DVec2::new(-10.0, -5.0),
                },
            ),
            node(
                100.0,
                100.0,
                false,
                EdgeDesc::Conic {
                    control: DVec2::new(-20.0, 30.0),
                    weight: 0.8,
                },
            ),
            node(
                0.0,
                100.0,
                false,
                EdgeDesc::Spline {
                    via: vec![DVec2::new(-10.0, 60.0), DVec2::new(-5.0, 30.0)],
                    start_handle: DVec2::ZERO,
                    end_handle: DVec2::new(0.0, 10.0),
                },
            ),
        ],
    };
    let internal = ContourDesc {
        role: ContourRole::Internal,
        closed: false,
        nodes: vec![
            node(20.0, 20.0, false, EdgeDesc::Line),
            node(50.0, 50.0, true, EdgeDesc::Line),
            node(70.0, 30.0, false, EdgeDesc::Line),
        ],
    };
    PieceDesc {
        name: "Varied".into(),
        outline,
        internals: vec![internal],
    }
}

#[test]
fn contour_descriptions_round_trip_through_the_document() {
    let mut editor = editor();
    let desc = varied_piece();
    let id = editor
        .edit(&label(), None, |tx| insert_piece(tx, &desc))
        .unwrap();
    let read = read_piece(editor.document(), id).unwrap();
    assert_eq!(read, desc);
    let again = editor
        .edit(&label(), None, |tx| insert_piece(tx, &read))
        .unwrap();
    let geometry = PatternGeometry::build(editor.document());
    let (first, second) = (geometry.piece(id).unwrap(), geometry.piece(again).unwrap());
    assert_eq!(first.outline.path, second.outline.path);
    assert_eq!(first.internals.len(), second.internals.len());
}

#[test]
fn from_curves_marks_smooth_joins() {
    let conics: Vec<Curve> = ellipse(DVec2::new(5.0, 5.0), 100.0, 50.0, 0.0)
        .unwrap()
        .into_iter()
        .map(Curve::Conic)
        .collect();
    let round = ContourDesc::from_curves(ContourRole::Outline, true, &conics).unwrap();
    assert_eq!(round.nodes.len(), 4);
    assert!(round.nodes.iter().all(|n| n.smooth));
    let corners = [
        DVec2::ZERO,
        DVec2::new(10.0, 0.0),
        DVec2::new(10.0, 10.0),
        DVec2::new(0.0, 10.0),
    ];
    let lines: Vec<Curve> = (0..4)
        .map(|i| Curve::Line(LineSeg::new(corners[i], corners[(i + 1) % 4]).unwrap()))
        .collect();
    let square = ContourDesc::from_curves(ContourRole::Outline, true, &lines).unwrap();
    assert!(square.nodes.iter().all(|n| !n.smooth));
}

#[test]
fn check_pieces_refuses_a_broken_piece() {
    let mut editor = editor();
    let id = editor
        .edit(&label(), None, |tx| insert_piece(tx, &varied_piece()))
        .unwrap();
    let outline = match editor
        .document()
        .object(id)
        .unwrap()
        .value(&ParamName::new("outline").unwrap())
    {
        Some(Value::Ref(Some(outline))) => *outline,
        other => panic!("unexpected outline value {other:?}"),
    };
    let pieces = BTreeSet::from([id]);
    assert!(check_pieces(editor.document(), &pieces).is_ok());
    editor
        .edit(&label(), None, |tx| {
            tx.set(
                outline,
                &ParamName::new("closed").unwrap(),
                Value::Bool(false),
            )
        })
        .unwrap();
    match check_pieces(editor.document(), &pieces) {
        Err(CommandError::Failed(message)) => {
            assert_eq!(message.key().to_string(), "pattern.error_open_outline");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn replica_offsets_follow_the_direction() {
    let offsets = replica_offsets(100.0, 3, 10.0, 0.0);
    let xs: Vec<f64> = offsets.iter().map(|o| o.x).collect();
    assert_eq!(xs, [0.0, 110.0, 220.0]);
    assert!(offsets.iter().all(|o| o.y == 0.0));
    let up = replica_offsets(50.0, 2, 10.0, FRAC_PI_2);
    assert!((up[1].y - 60.0).abs() < 1e-9);
    let conics = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap();
    let path =
        seamwright_geom::Path::new(conics.into_iter().map(Curve::Conic).collect(), true).unwrap();
    assert!((extent_along(&path, FRAC_PI_2) - 100.0).abs() < 1e-9);
    assert!((extent_along(&path, 0.0) - 200.0).abs() < 1e-9);
}
