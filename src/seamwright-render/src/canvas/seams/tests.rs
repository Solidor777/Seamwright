// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the seam lines and of seam picking.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide};
use seamwright_doc::sewing::{SeamEnd, SeamView, SewingKinds};
use seamwright_doc::{Document, ObjectId};

use super::{SeamStyle, pick_seam, seam_colour, seam_lines, seam_point};
use crate::canvas::{CanvasPalette, LineInstance, Rgba, Viewport};
use crate::fixtures::{assert_point_close, document_and, rect_hole, rect_piece};

/// The side along the whole first edge of `piece`, its bottom edge, walked in the order of the
/// contour or against it.
fn bottom(geometry: &PatternGeometry, piece: ObjectId, forward: bool) -> SeamSide {
    let outline = &geometry.piece(piece).unwrap().outline;
    let place = |fraction| ContourPlace {
        segment: outline.edges[0].segment,
        fraction,
    };
    let (from, to) = if forward { (0.0, 1.0) } else { (1.0, 0.0) };
    SeamSide {
        contour: outline.id,
        from: place(from),
        to: place(to),
        forward,
    }
}

/// Two rectangles, 60 mm high, with their bottom edges `first` and `second` millimetres long and
/// sewn: the first from x = 0 walking right, the second from its right end, at x = 200 + `second`,
/// walking left.
fn sewn(first: f64, second: f64) -> (Document, PatternGeometry, ObjectId) {
    sewn_with_lock(first, second, false)
}

/// Like `sewn`, with the seam locked when `locked` is set.
fn sewn_with_lock(first: f64, second: f64, locked: bool) -> (Document, PatternGeometry, ObjectId) {
    let (document, seam) = document_and(|tx| {
        let pieces = [
            rect_piece(tx, DVec2::ZERO, dvec2(first, 60.0)),
            rect_piece(tx, dvec2(200.0, 0.0), dvec2(second, 60.0)),
        ];
        let geometry = PatternGeometry::build(tx.document());
        let view = SeamView {
            sides: [
                bottom(&geometry, pieces[0], true),
                bottom(&geometry, pieces[1], false),
            ],
            locked,
            sewn: false,
            pulls_n: Vec::new(),
        };
        tx.insert(&SewingKinds::new().seam, view.values()).unwrap()
    });
    let geometry = PatternGeometry::build(&document);
    (document, geometry, seam)
}

/// The seam lines of `document` in pattern millimetres, at `zoom` points per millimetre.
fn lines(
    document: &Document,
    geometry: &PatternGeometry,
    zoom: f64,
    style: &SeamStyle<'_>,
) -> Vec<LineInstance> {
    let mut view = Viewport::new(dvec2(800.0, 600.0));
    view.zoom = zoom;
    let palette = CanvasPalette::light();
    seam_lines(document, geometry, &view, style, DVec2::ZERO, &palette)
}

/// The two ends of `line`.
fn ends(line: &LineInstance) -> [DVec2; 2] {
    [line.a, line.b].map(|p| dvec2(f64::from(p[0]), f64::from(p[1])))
}

#[test]
fn a_seam_line_runs_inside_its_edge_with_a_notch_at_the_start() {
    let (document, geometry, _) = sewn(100.0, 100.0);
    let style = SeamStyle {
        selected: &[],
        check_mm: None,
    };
    for zoom in [1.0, 4.0] {
        let found = lines(&document, &geometry, zoom, &style);
        assert_eq!(found.len(), 4, "a line and a notch for each side");
        let inside = 4.0 / zoom;
        // The ends of each side's line; its notch is centred on the first.
        let expected = [
            [dvec2(0.0, inside), dvec2(100.0, inside)],
            [dvec2(300.0, inside), dvec2(200.0, inside)],
        ];
        for (pair, [from, to]) in found.chunks(2).zip(expected) {
            let [a, b] = ends(&pair[0]);
            assert_point_close(a, from, 1e-4);
            assert_point_close(b, to, 1e-4);
            let [c, d] = ends(&pair[1]);
            assert_point_close((c + d) / 2.0, from, 1e-4);
            assert_point_close((c - d).abs(), dvec2(0.0, 8.0 / zoom), 1e-4);
            assert_eq!((pair[0].width, pair[1].width), (2.0, 2.0));
        }
    }
}

#[test]
fn a_seam_whose_sides_differ_too_much_takes_the_warning_colour() {
    let (document, geometry, seam) = sewn(100.0, 104.0);
    let palette = CanvasPalette::light();
    let own = Rgba(seam_colour(seam, &palette).map(|c| (c * 255.0).round() as u8));
    assert_ne!(own, palette.warning);
    for (check_mm, colour) in [(Some(3.0), palette.warning), (Some(5.0), own), (None, own)] {
        let style = SeamStyle {
            selected: &[],
            check_mm,
        };
        let found = lines(&document, &geometry, 1.0, &style);
        assert_eq!(found.len(), 4);
        assert!(found.iter().all(|l| l.colour == colour), "{check_mm:?}");
    }
}

#[test]
fn a_click_on_the_line_hits_the_seam_and_an_end_only_when_selected() {
    let (document, geometry, seam) = sewn(100.0, 100.0);
    let view = Viewport::new(dvec2(800.0, 600.0));
    let click =
        |at, selected: &[ObjectId]| pick_seam(&document, &geometry, &view, at, 2.0, selected);
    let middle = click(dvec2(25.0, 5.0), &[]).unwrap();
    assert_eq!((middle.seam, middle.side, middle.end), (seam, 0, None));
    assert!((middle.fraction - 0.25).abs() < 1e-9);
    assert!((middle.distance_mm - 1.0).abs() < 1e-9);
    assert_eq!(click(dvec2(25.0, 7.0), &[]), None);

    let start = dvec2(299.5, 4.0);
    assert_eq!(click(start, &[]).unwrap().end, None);
    let end = click(start, &[seam]).unwrap();
    assert_eq!(
        (end.side, end.end, end.fraction),
        (1, Some(SeamEnd::From), 0.0)
    );

    let style = SeamStyle {
        selected: &[seam],
        check_mm: None,
    };
    let found = lines(&document, &geometry, 1.0, &style);
    // Each side: its line and its notch, 3 points wide, and the four sides of a square at each end.
    assert_eq!(found.len(), 2 * (2 + 2 * 4));
    assert_eq!(found.iter().filter(|l| l.width == 3.0).count(), 4);
}

#[test]
fn a_locked_seam_is_drawn_but_not_picked() {
    let (document, geometry, seam) = sewn_with_lock(100.0, 100.0, true);
    let view = Viewport::new(dvec2(800.0, 600.0));
    let at = dvec2(25.0, 4.0);
    assert_eq!(
        pick_seam(&document, &geometry, &view, at, 2.0, &[seam]),
        None
    );
    let style = SeamStyle {
        selected: &[],
        check_mm: None,
    };
    assert_eq!(lines(&document, &geometry, 1.0, &style).len(), 4);
}

#[test]
fn a_point_of_a_side_round_a_hole_is_on_the_line_outside_the_hole() {
    let (document, hole) = document_and(|tx| {
        let piece = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        rect_hole(tx, piece, dvec2(40.0, 40.0), dvec2(20.0, 20.0))
    });
    let geometry = PatternGeometry::build(&document);
    let edge = geometry.contour(hole).unwrap().edges[0].segment;
    let side = |from, to, forward| SeamSide {
        contour: hole,
        from: ContourPlace {
            segment: edge,
            fraction: from,
        },
        to: ContourPlace {
            segment: edge,
            fraction: to,
        },
        forward,
    };
    let view = Viewport::new(dvec2(800.0, 600.0));
    let at = |side: SeamSide, share| seam_point(&geometry, &side, share, &view);
    assert_point_close(
        at(side(0.0, 1.0, true), 0.25).unwrap(),
        dvec2(45.0, 36.0),
        1e-6,
    );
    assert_point_close(
        at(side(1.0, 0.0, false), 0.25).unwrap(),
        dvec2(55.0, 36.0),
        1e-6,
    );
    assert_eq!(at(side(0.5, 0.5, true), 0.0), None);
}
