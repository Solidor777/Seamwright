// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pattern building blocks.

use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourRole, ContourView, PatternError, PatternGeometry, SegmentView,
};
use seamwright_doc::{Editor, Message, ObjectId, ParamName, Value};
use seamwright_geom::{Aabb, Curve, LineSeg, ellipse};

use super::{
    ContourDesc, EdgeDesc, HorizontalFrom, NodeDesc, PieceDesc, Placement, VerticalFrom,
    check_pieces, extent_along, insert_contour, insert_piece, place_inside, read_contour,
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

/// Inserts a contour of line edges through (0,0), (10,0), (10,10), (0,10), then points the
/// `end` of its segment `broken` at the start point of segment 1.
fn contour_with_broken_segment(closed: bool, broken: usize) -> (Editor, ObjectId) {
    let mut editor = editor();
    let desc = ContourDesc {
        role: ContourRole::Internal,
        closed,
        nodes: vec![
            node(0.0, 0.0, false, EdgeDesc::Line),
            node(10.0, 0.0, false, EdgeDesc::Line),
            node(10.0, 10.0, false, EdgeDesc::Line),
            node(0.0, 10.0, false, EdgeDesc::Line),
        ],
    };
    let id = editor
        .edit(&label(), None, |tx| insert_contour(tx, &desc))
        .unwrap();
    let view = ContourView::read(editor.document().object(id).unwrap()).unwrap();
    let second = SegmentView::read(editor.document().object(view.segments[1]).unwrap()).unwrap();
    editor
        .edit(&label(), None, |tx| {
            tx.set(
                view.segments[broken],
                &ParamName::new("end").unwrap(),
                Value::Ref(Some(second.start)),
            )
        })
        .unwrap();
    (editor, id)
}

#[test]
fn read_contour_reports_the_segment_whose_end_misses_the_next_start() {
    let (editor, id) = contour_with_broken_segment(false, 1);
    assert_eq!(
        read_contour(editor.document(), id).unwrap_err(),
        PatternError::BrokenChain {
            contour: id,
            index: 1
        }
    );
    let (editor, id) = contour_with_broken_segment(true, 3);
    assert_eq!(
        read_contour(editor.document(), id).unwrap_err(),
        PatternError::BrokenChain {
            contour: id,
            index: 3
        }
    );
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

/// Each horizontal and vertical rule puts the shape's edge or centre where the rule says, measured
/// from the exact bounds of the outline.
#[test]
fn place_inside_follows_each_rule() {
    let outline = Aabb {
        min: DVec2::new(-10.0, 20.0),
        max: DVec2::new(190.0, 120.0),
    };
    let shape = Aabb {
        min: DVec2::new(5.0, 5.0),
        max: DVec2::new(25.0, 15.0),
    };
    let place = |horizontal_from, vertical_from| {
        let placement = Placement {
            horizontal_from,
            horizontal_distance: 7.0,
            vertical_from,
            vertical_distance: 3.0,
        };
        let moved = Aabb {
            min: shape.min + place_inside(&outline, &shape, &placement),
            max: shape.max + place_inside(&outline, &shape, &placement),
        };
        (moved.min, moved.max)
    };
    let (min, max) = place(HorizontalFrom::Left, VerticalFrom::Top);
    assert!((min.x + 3.0).abs() < 1e-9);
    assert!((max.y - 117.0).abs() < 1e-9);
    let (min, max) = place(HorizontalFrom::Right, VerticalFrom::Bottom);
    assert!((max.x - 183.0).abs() < 1e-9);
    assert!((min.y - 23.0).abs() < 1e-9);
    let (min, max) = place(HorizontalFrom::Centre, VerticalFrom::Centre);
    assert!(((min.x + max.x) / 2.0 - 97.0).abs() < 1e-9);
    assert!(((min.y + max.y) / 2.0 - 73.0).abs() < 1e-9);
}
