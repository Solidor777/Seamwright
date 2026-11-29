// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pattern measurement functions.

use glam::{DVec2, dvec2};

use super::*;
use crate::fixtures::{
    assert_close, assert_point_close, doc_with, insert_internal_polygon, insert_internal_rect,
    insert_line, insert_point, insert_polygon_piece, insert_rect_piece, p as pn,
};
use crate::pattern::PatternKinds;
use crate::{ParamValues, Value};

/// The outline contour of `piece` in `geom`.
fn outline_id(geom: &PatternGeometry, piece: ObjectId) -> ObjectId {
    geom.piece(piece).unwrap().outline.id
}

/// Lengths along a closed outline run both ways and add up to its perimeter.
#[test]
fn lengths_along_a_closed_outline_go_both_ways() {
    let (doc, piece) = doc_with(|tx| insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "P"));
    let g = PatternGeometry::build(&doc);
    let c = outline_id(&g, piece);
    let a = contour_position(&g, c, dvec2(50.0, -1.0)).unwrap();
    let b = contour_position(&g, c, dvec2(101.0, 25.0)).unwrap();
    let l = length_along(&g, a, b).unwrap();
    assert_close(l.forward, 75.0, 1e-9);
    assert_close(l.backward.unwrap(), 225.0, 1e-9);
    let back = length_along(&g, b, a).unwrap();
    assert_close(back.forward, 225.0, 1e-9);
    assert_close(back.backward.unwrap(), 75.0, 1e-9);
}

/// Positions on two contours cannot be compared and the refusal names the second contour.
#[test]
fn positions_on_different_contours_are_refused() {
    let (doc, (a, b)) = doc_with(|tx| {
        (
            insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "A"),
            insert_rect_piece(tx, dvec2(0.0, 100.0), dvec2(80.0, 40.0), "B"),
        )
    });
    let g = PatternGeometry::build(&doc);
    let (ca, cb) = (outline_id(&g, a), outline_id(&g, b));
    let from = contour_position(&g, ca, DVec2::ZERO).unwrap();
    let to = contour_position(&g, cb, dvec2(0.0, 100.0)).unwrap();
    assert_eq!(
        length_along(&g, from, to),
        Err(PatternError::NotOnContour(cb))
    );
    assert!(contour_position(&g, a, DVec2::ZERO).is_none());
}

/// Distances from an internal shape reach the outline from its four sides, or from its centre.
#[test]
fn internal_distances_to_the_outline_and_from_the_centre() {
    let (doc, shape) = doc_with(|tx| {
        let p = insert_rect_piece(tx, DVec2::ZERO, dvec2(200.0, 100.0), "P");
        insert_internal_rect(tx, p, dvec2(20.0, 30.0), dvec2(40.0, 20.0), "internal")
    });
    let g = PatternGeometry::build(&doc);
    let d = internal_distances(&g, shape, DistanceMode::ToOutline).unwrap();
    assert_close(d.left.unwrap(), 20.0, 1e-9);
    assert_close(d.right.unwrap(), 140.0, 1e-9);
    assert_close(d.top.unwrap(), 50.0, 1e-9);
    assert_close(d.bottom.unwrap(), 30.0, 1e-9);
    let c = internal_distances(&g, shape, DistanceMode::ToCentre).unwrap();
    assert_close(c.left.unwrap(), 40.0, 1e-9);
    assert_close(c.right.unwrap(), 160.0, 1e-9);
    assert_close(c.top.unwrap(), 60.0, 1e-9);
    assert_close(c.bottom.unwrap(), 40.0, 1e-9);
}

/// A point measures from itself; an open internal line measures from its centre only; an outline
/// and an object outside every piece are refused.
#[test]
fn open_lines_only_measure_from_the_centre() {
    let (doc, (piece, line, point)) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(200.0, 100.0), "P");
        let line =
            insert_internal_rect(tx, piece, dvec2(20.0, 30.0), dvec2(40.0, 20.0), "internal");
        tx.set(line, &pn("closed"), Value::Bool(false)).unwrap();
        let point = insert_point(tx, dvec2(5.0, 5.0));
        (piece, line, point)
    });
    let g = PatternGeometry::build(&doc);
    assert_eq!(
        internal_distances(&g, line, DistanceMode::ToOutline),
        Err(PatternError::OutOfRange { what: "mode" })
    );
    let centre = internal_distances(&g, line, DistanceMode::ToCentre).unwrap();
    assert_close(centre.left.unwrap(), 40.0, 1e-9);
    assert_eq!(
        internal_distances(&g, point, DistanceMode::ToCentre),
        Err(PatternError::MissingObject(point))
    );
    assert_eq!(
        internal_distances(&g, outline_id(&g, piece), DistanceMode::ToCentre),
        Err(PatternError::OutOfRange { what: "role" })
    );
}

/// A triangle's four rays start at its leftmost, rightmost, top and bottom points, not at the
/// points nearest the middles of its bounds' sides. The outline is 200 by 100 and the triangle
/// has the vertices (30, 20), (90, 40) and (50, 70): the leftmost and lowest point is (30, 20),
/// the rightmost is (90, 40) and the top is (50, 70).
#[test]
fn internal_distances_start_at_the_extreme_points_of_a_triangle() {
    let (doc, shape) = doc_with(|tx| {
        let p = insert_rect_piece(tx, DVec2::ZERO, dvec2(200.0, 100.0), "P");
        let corners = [dvec2(30.0, 20.0), dvec2(90.0, 40.0), dvec2(50.0, 70.0)];
        insert_internal_polygon(tx, p, &corners, "internal")
    });
    let g = PatternGeometry::build(&doc);
    let d = internal_distances(&g, shape, DistanceMode::ToOutline).unwrap();
    assert_close(d.left.unwrap(), 30.0, 1e-9);
    assert_close(d.right.unwrap(), 110.0, 1e-9);
    assert_close(d.top.unwrap(), 30.0, 1e-9);
    assert_close(d.bottom.unwrap(), 20.0, 1e-9);
}

/// A side with a whole straight edge on it measures from the middle of the edge. The outline is
/// the triangle (0, 0), (200, 0), (100, 200), whose slanted sides make each distance depend on
/// where its ray starts; the internal pentagon has vertical walls from (50, 30) to (50, 34) and
/// from (60, 30) to (60, 34), a bottom edge on y = 30 and its top vertex at (55, 40).
#[test]
fn internal_distances_start_at_the_middle_of_a_flat_edge() {
    let (doc, shape) = doc_with(|tx| {
        let outline = [dvec2(0.0, 0.0), dvec2(200.0, 0.0), dvec2(100.0, 200.0)];
        let p = insert_polygon_piece(tx, &outline, "P");
        let corners = [
            dvec2(50.0, 30.0),
            dvec2(60.0, 30.0),
            dvec2(60.0, 34.0),
            dvec2(55.0, 40.0),
            dvec2(50.0, 34.0),
        ];
        insert_internal_polygon(tx, p, &corners, "internal")
    });
    let g = PatternGeometry::build(&doc);
    let d = internal_distances(&g, shape, DistanceMode::ToOutline).unwrap();
    assert_close(d.left.unwrap(), 50.0 - 16.0, 1e-9);
    assert_close(d.right.unwrap(), 184.0 - 60.0, 1e-9);
    assert_close(d.top.unwrap(), 110.0 - 40.0, 1e-9);
    assert_close(d.bottom.unwrap(), 30.0, 1e-9);
}

/// A point that a piece owns measures from its own position and refuses the outline mode.
#[test]
fn a_piece_point_measures_from_itself() {
    let (doc, vertex) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "P");
        let kinds = PatternKinds::new();
        let a = insert_point(tx, dvec2(30.0, 20.0));
        let b = insert_point(tx, dvec2(60.0, 20.0));
        let segment = insert_line(tx, a, b);
        let contour = tx
            .insert(
                &kinds.contour,
                ParamValues::from([
                    (pn("segments"), Value::RefList(vec![segment])),
                    (pn("closed"), Value::Bool(false)),
                    (pn("role"), Value::Choice("internal".to_owned())),
                ]),
            )
            .unwrap();
        tx.set(piece, &pn("internals"), Value::RefList(vec![contour]))
            .unwrap();
        a
    });
    let g = PatternGeometry::build(&doc);
    let d = internal_distances(&g, vertex, DistanceMode::ToCentre).unwrap();
    assert_close(d.left.unwrap(), 30.0, 1e-9);
    assert_close(d.right.unwrap(), 70.0, 1e-9);
    assert_close(d.top.unwrap(), 30.0, 1e-9);
    assert_close(d.bottom.unwrap(), 20.0, 1e-9);
    assert_eq!(
        internal_distances(&g, vertex, DistanceMode::ToOutline),
        Err(PatternError::OutOfRange { what: "mode" })
    );
}

/// Two rectangles to walk: a fixed 100 by 50 piece at the origin and a moving 80 by 40 piece.
fn two_pieces() -> (PatternGeometry, ObjectId, ObjectId) {
    let (doc, (a, b)) = doc_with(|tx| {
        (
            insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0), "A"),
            insert_rect_piece(tx, dvec2(0.0, 100.0), dvec2(80.0, 40.0), "B"),
        )
    });
    let g = PatternGeometry::build(&doc);
    let (fixed, moving) = (outline_id(&g, a), outline_id(&g, b));
    (g, fixed, moving)
}

/// Walking puts the moving point on the fixed point and lists the vertices passed so far.
#[test]
fn walking_aligns_the_moving_point_and_lists_marks() {
    let (g, fixed, moving) = two_pieces();
    let setup = WalkSetup {
        fixed: ContourPosition {
            contour: fixed,
            length: 0.0,
        },
        moving: ContourPosition {
            contour: moving,
            length: 0.0,
        },
        reverse: false,
        mirror: false,
    };
    let pose = walk_pose(&g, &setup, 90.0).unwrap();
    assert_point_close(
        pose.transform.transform_point2(pose.moving_point),
        pose.fixed_point,
        1e-9,
    );
    assert_point_close(pose.fixed_point, dvec2(90.0, 0.0), 1e-9);
    assert_point_close(pose.moving_point, dvec2(80.0, 110.0), 1e-9);
    assert_eq!(pose.fixed_marks.len(), 1);
    assert_eq!(pose.moving_marks.len(), 2);
    assert_close(pose.moving_marks[1].1, 80.0, 1e-9);
    let tangent = pose.transform.transform_vector2(dvec2(0.0, 1.0));
    assert_point_close(tangent, dvec2(1.0, 0.0), 1e-9);
}

/// A reversed walk runs the moving contour against its path and still turns its walking direction
/// onto the fixed one's.
#[test]
fn a_reversed_walk_runs_against_the_moving_path() {
    let (g, fixed, moving) = two_pieces();
    let setup = WalkSetup {
        fixed: ContourPosition {
            contour: fixed,
            length: 0.0,
        },
        moving: ContourPosition {
            contour: moving,
            length: 0.0,
        },
        reverse: true,
        mirror: false,
    };
    let pose = walk_pose(&g, &setup, 10.0).unwrap();
    assert_point_close(pose.moving_point, dvec2(0.0, 110.0), 1e-9);
    assert_point_close(
        pose.transform.transform_point2(pose.moving_point),
        pose.fixed_point,
        1e-9,
    );
    let walking = pose.transform.transform_vector2(dvec2(0.0, 1.0));
    assert_point_close(walking, dvec2(1.0, 0.0), 1e-9);
    assert_eq!(pose.moving_marks.len(), 1);
}

/// A mirrored walk reflects the moving contour and still lands its walking point on the fixed one.
#[test]
fn a_mirrored_walk_flips_the_moving_contour() {
    let (g, fixed, moving) = two_pieces();
    let setup = WalkSetup {
        fixed: ContourPosition {
            contour: fixed,
            length: 0.0,
        },
        moving: ContourPosition {
            contour: moving,
            length: 0.0,
        },
        reverse: false,
        mirror: true,
    };
    let pose = walk_pose(&g, &setup, 90.0).unwrap();
    assert!(pose.transform.matrix2.determinant() < 0.0);
    assert_point_close(
        pose.transform.transform_point2(pose.moving_point),
        pose.fixed_point,
        1e-9,
    );
}

/// A walk past the end of a closed contour wraps to its start, and an unknown contour is refused.
#[test]
fn walks_wrap_on_closed_contours_and_refuse_unknown_ones() {
    let (g, fixed, moving) = two_pieces();
    let setup = WalkSetup {
        fixed: ContourPosition {
            contour: fixed,
            length: 0.0,
        },
        moving: ContourPosition {
            contour: moving,
            length: 0.0,
        },
        reverse: false,
        mirror: false,
    };
    let pose = walk_pose(&g, &setup, 310.0).unwrap();
    assert_point_close(pose.fixed_point, dvec2(10.0, 0.0), 1e-9);
    assert_point_close(pose.moving_point, dvec2(70.0, 100.0), 1e-9);
    let unknown = ObjectId::from_raw(9999).unwrap();
    let bad = WalkSetup {
        fixed: ContourPosition {
            contour: unknown,
            length: 0.0,
        },
        ..setup
    };
    assert_eq!(
        walk_pose(&g, &bad, 1.0),
        Err(PatternError::MissingObject(unknown))
    );
}
