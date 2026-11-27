// SPDX-License-Identifier: GPL-3.0-only
//! Tests for picking and box and lasso selection.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{ContourView, PatternGeometry, PatternKinds, PieceView, SegmentView};
use seamwright_doc::{ObjectId, ParamName, ParamValues, Value};
use seamwright_geom::Aabb;
use std::f64::consts::FRAC_PI_4;

use super::{
    HandleEnd, PickFilter, PickTarget, box_select, lasso_select, pick, pick_all, pick_any,
};
use crate::fixtures::{
    bezier_piece, geometry_and, guide, handle_position, rect_hole, rect_internal, rect_piece,
};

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

/// A 100 mm square piece with a 20 mm internal square at (40, 40) mm, the internal contour locked
/// when `locked`; returns the geometry, the piece and the contour.
fn piece_with_internal(locked: bool) -> (PatternGeometry, ObjectId, ObjectId) {
    let (g, (piece, inner)) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        let c = rect_internal(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0));
        tx.set(c, &pn("locked"), Value::Bool(locked)).unwrap();
        (p, c)
    });
    (g, piece, inner)
}

/// A locked contour, its segments and its points are not hit; the unlocked contour is.
#[test]
fn a_locked_contour_and_what_it_owns_are_not_picked() {
    let (g, piece, inner) = piece_with_internal(true);
    let corner = dvec2(40.0, 40.0);
    let edge_middle = dvec2(50.0, 40.0);
    assert_eq!(
        pick_all(&g, corner, 1.0, &all(), &[]),
        vec![PickTarget::Piece(piece)]
    );
    assert_eq!(
        pick_all(&g, edge_middle, 1.0, &all(), &[]),
        vec![PickTarget::Piece(piece)]
    );
    let (open, open_piece, open_inner) = piece_with_internal(false);
    assert_eq!(open_piece, piece);
    let hits = pick_all(&open, edge_middle, 1.0, &all(), &[]);
    assert!(matches!(hits[0], PickTarget::Segment { .. }));
    assert!(hits.contains(&PickTarget::Contour(open_inner)));
    assert_eq!(open_inner, inner);
}

/// A box over a locked contour selects none of its contour, segments or points.
#[test]
fn a_locked_contour_is_not_box_selected() {
    let rect = Aabb::from_points([dvec2(35.0, 35.0), dvec2(65.0, 65.0)]).unwrap();
    let (locked, _, inner) = piece_with_internal(true);
    assert!(box_select(&locked, rect, &all()).is_empty());
    let (open, _, _) = piece_with_internal(false);
    let selected = box_select(&open, rect, &all());
    assert!(selected.contains(&inner));
    let contour = open.contour(inner).unwrap();
    for edge in &contour.edges {
        assert!(selected.contains(&edge.segment));
    }
    for vertex in contour.vertices() {
        assert!(selected.contains(&vertex));
    }
}

/// A guide is hit within the tolerance of its line, along its whole length.
#[test]
fn a_guide_is_picked_by_its_distance_from_the_line() {
    let (g, id) = geometry_and(|tx| guide(tx, dvec2(0.0, 0.0), FRAC_PI_4));
    let only = PickFilter {
        guides: true,
        ..PickFilter::default()
    };
    assert_eq!(
        pick(&g, dvec2(300.0, 300.5), 1.0, &only, &[]),
        Some(PickTarget::Guide(id))
    );
    assert_eq!(pick(&g, dvec2(300.0, 302.0), 1.0, &only, &[]), None);
    assert_eq!(
        pick(&g, dvec2(-300.0, -300.0), 1.0, &only, &[]),
        Some(PickTarget::Guide(id))
    );
    assert_eq!(pick(&g, dvec2(300.0, -300.0), 1.0, &only, &[]), None);
}

/// A locked guide is not hit; an unlocked one at the same place is.
#[test]
fn a_locked_guide_is_not_picked() {
    let (g, (locked, open)) = geometry_and(|tx| {
        let locked = guide(tx, dvec2(0.0, 10.0), 0.0);
        tx.set(locked, &pn("locked"), Value::Bool(true)).unwrap();
        (locked, guide(tx, dvec2(0.0, 50.0), 0.0))
    });
    let only = PickFilter {
        guides: true,
        ..PickFilter::default()
    };
    assert_eq!(pick(&g, dvec2(20.0, 10.0), 1.0, &only, &[]), None);
    assert_eq!(
        pick(&g, dvec2(20.0, 50.0), 1.0, &only, &[]),
        Some(PickTarget::Guide(open))
    );
    assert_ne!(locked, open);
}

/// A closed internal contour is hit on its path and inside it, and the outline contour never is.
#[test]
fn an_internal_contour_is_picked_on_its_path_and_inside() {
    let (g, piece, inner) = piece_with_internal(false);
    assert_eq!(g.piece(piece).unwrap().internals[0].id, inner);
    let only = PickFilter {
        contours: true,
        ..PickFilter::default()
    };
    assert_eq!(
        pick(&g, dvec2(40.0, 50.0), 1.0, &only, &[]),
        Some(PickTarget::Contour(inner))
    );
    assert_eq!(
        pick(&g, dvec2(50.0, 50.0), 1.0, &only, &[]),
        Some(PickTarget::Contour(inner))
    );
    assert_eq!(pick(&g, dvec2(10.0, 50.0), 1.0, &only, &[]), None);
    assert_eq!(pick(&g, dvec2(0.0, 50.0), 1.0, &only, &[]), None);
}

/// A hole contour is hit on its path but not inside it.
#[test]
fn a_hole_contour_is_picked_on_its_path_only() {
    let (g, hole) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        rect_hole(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0))
    });
    let only = PickFilter {
        contours: true,
        ..PickFilter::default()
    };
    assert_eq!(
        pick(&g, dvec2(40.0, 50.0), 1.0, &only, &[]),
        Some(PickTarget::Contour(hole))
    );
    assert_eq!(pick(&g, dvec2(50.0, 50.0), 1.0, &only, &[]), None);
}

/// Of two equally near hits of one class, the higher id comes first.
#[test]
fn equal_hits_list_the_higher_id_first() {
    let (g, (a, b)) = geometry_and(|tx| {
        (
            rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)),
            rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)),
        )
    });
    assert!(b > a);
    let pieces = PickFilter {
        pieces: true,
        ..PickFilter::default()
    };
    assert_eq!(
        pick_all(&g, dvec2(5.0, 5.0), 1.0, &pieces, &[]),
        vec![PickTarget::Piece(b), PickTarget::Piece(a)]
    );
}

/// The end handle of a Bezier segment is a hit at the second control point.
#[test]
fn the_end_handle_is_picked_at_the_second_control_point() {
    let (g, seg) = geometry_and(|tx| {
        let seg = bezier_piece(tx);
        tx.set(seg, &pn("handle_end"), Value::Point(dvec2(-10.0, 20.0)))
            .unwrap();
        seg
    });
    let only = PickFilter {
        handles: true,
        ..PickFilter::default()
    };
    assert_eq!(
        pick(&g, dvec2(90.0, 20.0), 0.5, &only, &[seg]),
        Some(PickTarget::Handle {
            segment: seg,
            end: HandleEnd::End
        })
    );
    assert_eq!(
        pick(&g, dvec2(10.0, 20.0), 0.5, &only, &[seg]),
        Some(PickTarget::Handle {
            segment: seg,
            end: HandleEnd::Start
        })
    );
}

/// Two 10 mm squares at x 0 and x 20 mm, the first holding a 4 mm internal square at (2, 2) mm.
fn two_squares() -> (PatternGeometry, ObjectId, ObjectId, ObjectId) {
    let (g, (a, b, inner)) = geometry_and(|tx| {
        let a = rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        let b = rect_piece(tx, dvec2(20.0, 0.0), dvec2(10.0, 10.0));
        (a, b, rect_internal(tx, a, dvec2(2.0, 2.0), dvec2(4.0, 4.0)))
    });
    (g, a, b, inner)
}

/// The sorted ids of the points of the outline and the internal contour of `piece`.
fn point_ids(g: &PatternGeometry, piece: ObjectId) -> Vec<ObjectId> {
    let p = g.piece(piece).unwrap();
    let mut ids: Vec<ObjectId> = p.outline.vertices();
    ids.extend(p.internals[0].vertices());
    ids.sort();
    ids
}

/// The sorted ids of the segments of the outline and the internal contour of `piece`.
fn segment_ids(g: &PatternGeometry, piece: ObjectId) -> Vec<ObjectId> {
    let p = g.piece(piece).unwrap();
    let mut ids: Vec<ObjectId> = p.outline.edges.iter().map(|e| e.segment).collect();
    ids.extend(p.internals[0].edges.iter().map(|e| e.segment));
    ids.sort();
    ids
}

/// The rectangle from (-1, -1) mm to (15, 11) mm as a box and as a lasso.
fn first_square_region() -> (Aabb, [DVec2; 4]) {
    let corners = [
        dvec2(-1.0, -1.0),
        dvec2(15.0, -1.0),
        dvec2(15.0, 11.0),
        dvec2(-1.0, 11.0),
    ];
    (Aabb::from_points(corners).unwrap(), corners)
}

/// A box and a lasso select the points inside them, including those of internal contours.
#[test]
fn box_and_lasso_select_enclosed_points() {
    let (g, a, _, _) = two_squares();
    let (rect, lasso) = first_square_region();
    let points = PickFilter {
        points: true,
        ..PickFilter::default()
    };
    assert_eq!(box_select(&g, rect, &points), point_ids(&g, a));
    assert_eq!(lasso_select(&g, &lasso, &points), point_ids(&g, a));
}

/// A box and a lasso select the segments whose curves lie inside them.
#[test]
fn box_and_lasso_select_enclosed_segments() {
    let (g, a, _, _) = two_squares();
    let (rect, lasso) = first_square_region();
    let segments = PickFilter {
        segments: true,
        ..PickFilter::default()
    };
    assert_eq!(box_select(&g, rect, &segments), segment_ids(&g, a));
    assert_eq!(lasso_select(&g, &lasso, &segments), segment_ids(&g, a));
}

/// A region around only the internal contour selects it and no piece; the outline is not a contour
/// selection.
#[test]
fn box_and_lasso_select_enclosed_contours() {
    let (g, _, _, inner) = two_squares();
    let rect = Aabb::from_points([dvec2(1.0, 1.0), dvec2(7.0, 7.0)]).unwrap();
    let lasso = [
        dvec2(1.0, 1.0),
        dvec2(7.0, 1.0),
        dvec2(7.0, 7.0),
        dvec2(1.0, 7.0),
    ];
    let both = PickFilter {
        pieces: true,
        contours: true,
        ..PickFilter::default()
    };
    assert_eq!(box_select(&g, rect, &both), vec![inner]);
    assert_eq!(lasso_select(&g, &lasso, &both), vec![inner]);
    let (wide, wide_lasso) = first_square_region();
    let contours = PickFilter {
        contours: true,
        ..PickFilter::default()
    };
    assert_eq!(box_select(&g, wide, &contours), vec![inner]);
    assert_eq!(lasso_select(&g, &wide_lasso, &contours), vec![inner]);
}

/// A concave lasso excludes a piece lying in its notch although its bounding box covers it.
#[test]
fn a_concave_lasso_excludes_what_lies_in_its_notch() {
    let (g, (a, c)) = geometry_and(|tx| {
        let a = rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        rect_piece(tx, dvec2(20.0, 20.0), dvec2(10.0, 10.0));
        (a, rect_piece(tx, dvec2(0.0, 20.0), dvec2(10.0, 10.0)))
    });
    let lasso = [
        dvec2(-1.0, -1.0),
        dvec2(35.0, -1.0),
        dvec2(35.0, 12.0),
        dvec2(15.0, 12.0),
        dvec2(15.0, 35.0),
        dvec2(-1.0, 35.0),
    ];
    let pieces = PickFilter {
        pieces: true,
        ..PickFilter::default()
    };
    assert_eq!(lasso_select(&g, &lasso, &pieces), vec![a, c]);
}

/// A 100 mm square piece with the first vertex, the first segment and a via point on the second
/// segment locked; returns the geometry and those three ids.
fn locked_vertex_via_and_segment() -> (PatternGeometry, ObjectId, ObjectId, ObjectId) {
    let (g, (vertex, segment, via)) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        let outline = PieceView::read(tx.document().object(p).unwrap())
            .unwrap()
            .outline;
        let segments = ContourView::read(tx.document().object(outline).unwrap())
            .unwrap()
            .segments;
        let first = SegmentView::read(tx.document().object(segments[0]).unwrap()).unwrap();
        let via = tx
            .insert(
                &PatternKinds::new().point,
                ParamValues::from([(pn("at"), Value::Point(dvec2(100.0, 50.0)))]),
            )
            .unwrap();
        tx.set(
            segments[1],
            &pn("shape"),
            Value::Choice("spline".to_owned()),
        )
        .unwrap();
        tx.set(segments[1], &pn("via"), Value::RefList(vec![via]))
            .unwrap();
        for id in [first.start, segments[0], via] {
            tx.set(id, &pn("locked"), Value::Bool(true)).unwrap();
        }
        (first.start, segments[0], via)
    });
    (g, vertex, segment, via)
}

/// A locked vertex, via point and segment are not hit; an unlocked neighbour still is.
#[test]
fn a_locked_point_or_segment_is_not_picked() {
    let (g, vertex, segment, via) = locked_vertex_via_and_segment();
    let hits = |at| pick_all(&g, at, 1.0, &all(), &[]);
    assert!(!hits(dvec2(0.0, 0.0)).contains(&PickTarget::Point(vertex)));
    assert!(!hits(dvec2(100.0, 50.0)).contains(&PickTarget::Point(via)));
    assert!(
        !hits(dvec2(50.0, 0.0))
            .iter()
            .any(|t| matches!(t, PickTarget::Segment { segment: s, .. } if *s == segment))
    );
    let corner = g.piece(g.pieces()[0].id).unwrap().outline.vertices()[1];
    assert_eq!(
        pick(&g, dvec2(100.0, 0.0), 1.0, &all(), &[]),
        Some(PickTarget::Point(corner))
    );
    let side = hits(dvec2(100.0, 20.0));
    assert!(side.iter().any(|t| matches!(t, PickTarget::Segment { .. })));
}

/// A box and a lasso over everything skip a locked vertex, via point and segment only.
#[test]
fn a_locked_point_or_segment_is_not_box_or_lasso_selected() {
    let (g, vertex, segment, via) = locked_vertex_via_and_segment();
    let rect = Aabb::from_points([dvec2(-10.0, -10.0), dvec2(110.0, 110.0)]).unwrap();
    let region = [
        dvec2(-10.0, -10.0),
        dvec2(110.0, -10.0),
        dvec2(110.0, 110.0),
        dvec2(-10.0, 110.0),
    ];
    for selected in [
        box_select(&g, rect, &all()),
        lasso_select(&g, &region, &all()),
    ] {
        for locked in [vertex, segment, via] {
            assert!(!selected.contains(&locked));
        }
        let outline = &g.pieces()[0].outline;
        assert!(selected.contains(&outline.vertices()[1]));
        assert!(selected.contains(&outline.edges[2].segment));
    }
}

/// `pick_any` returns the locked piece and the locked point that `pick` misses.
#[test]
fn pick_any_finds_locked_objects() {
    let (piece_geom, piece) = geometry_and(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        tx.set(p, &pn("locked"), Value::Bool(true)).unwrap();
        p
    });
    let centre = dvec2(50.0, 50.0);
    assert_eq!(pick(&piece_geom, centre, 1.0, &all(), &[]), None);
    assert_eq!(
        pick_any(&piece_geom, centre, 1.0, &all(), &[]),
        Some(PickTarget::Piece(piece))
    );
    let (g, vertex, _, _) = locked_vertex_via_and_segment();
    assert!(!matches!(
        pick(&g, dvec2(0.0, 0.0), 1.0, &all(), &[]),
        Some(PickTarget::Point(_))
    ));
    assert_eq!(
        pick_any(&g, dvec2(0.0, 0.0), 1.0, &all(), &[]),
        Some(PickTarget::Point(vertex))
    );
}
