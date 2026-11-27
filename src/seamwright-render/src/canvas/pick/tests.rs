// SPDX-License-Identifier: GPL-3.0-only
//! Tests for picking and box and lasso selection.

use glam::{DVec2, dvec2};
use seamwright_doc::{ParamName, Value};
use seamwright_geom::Aabb;

use super::{HandleEnd, PickFilter, PickTarget, box_select, lasso_select, pick};
use crate::fixtures::{bezier_piece, geometry_and, handle_position, rect_hole, rect_piece};

/// A parameter name known to be valid.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// A filter that allows every kind of object.
fn all() -> PickFilter {
    PickFilter {
        pieces: true,
        contours: true,
        points: true,
        segments: true,
        handles: true,
        guides: true,
    }
}

/// A point beats a segment, a segment beats the piece, and a click outside everything misses.
#[test]
fn points_win_over_segments_and_segments_over_pieces() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0)));
    let corner = g.piece(piece).unwrap().outline.vertices()[0];
    assert_eq!(
        pick(&g, dvec2(0.5, 0.5), 1.0, &all(), &[]),
        Some(PickTarget::Point(corner))
    );
    assert!(matches!(
        pick(&g, dvec2(50.0, 0.5), 1.0, &all(), &[]),
        Some(PickTarget::Segment { t, .. }) if (t - 0.5).abs() < 1e-9
    ));
    assert_eq!(
        pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]),
        Some(PickTarget::Piece(piece))
    );
    assert_eq!(pick(&g, dvec2(150.0, 50.0), 1.0, &all(), &[]), None);
}

/// The inside of a hole is not part of the piece.
#[test]
fn clicking_inside_a_hole_misses_the_piece() {
    let (g, _) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        rect_hole(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0));
        p
    });
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]), None);
}

/// A locked piece and everything it owns cannot be picked.
#[test]
fn locked_objects_cannot_be_picked() {
    let (g, _) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        tx.set(p, &pn("locked"), Value::Bool(true)).unwrap();
        p
    });
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &all(), &[]), None);
    assert_eq!(pick(&g, dvec2(0.0, 0.0), 1.0, &all(), &[]), None);
}

/// A box or lasso selects only what it fully encloses.
#[test]
fn box_and_lasso_selection_need_full_enclosure() {
    let (g, (a, b)) = geometry_and(|tx| {
        (
            rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)),
            rect_piece(tx, dvec2(20.0, 0.0), dvec2(10.0, 10.0)),
        )
    });
    let pieces = PickFilter {
        pieces: true,
        ..PickFilter::default()
    };
    let rect = |max: DVec2| Aabb::from_points([dvec2(-1.0, -1.0), max]).unwrap();
    assert_eq!(box_select(&g, rect(dvec2(25.0, 11.0)), &pieces), vec![a]);
    assert_eq!(box_select(&g, rect(dvec2(31.0, 11.0)), &pieces), vec![a, b]);
    let lasso = [
        dvec2(-1.0, -1.0),
        dvec2(15.0, -1.0),
        dvec2(15.0, 15.0),
        dvec2(-1.0, 15.0),
    ];
    assert_eq!(lasso_select(&g, &lasso, &pieces), vec![a]);
}

/// A handle is a hit only for a segment in the handle list.
#[test]
fn handles_are_picked_only_for_listed_segments() {
    let (g, seg) = geometry_and(bezier_piece);
    let handle = handle_position(&g, seg);
    assert!(!matches!(
        pick(&g, handle, 0.5, &all(), &[]),
        Some(PickTarget::Handle { .. })
    ));
    assert_eq!(
        pick(&g, handle, 0.5, &all(), &[seg]),
        Some(PickTarget::Handle {
            segment: seg,
            end: HandleEnd::Start
        })
    );
}
