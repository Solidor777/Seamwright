// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the typed views and segment shapes.

use super::*;
use crate::fixtures::{
    assert_close, assert_point_close, insert_point, insert_rect_piece, label, pattern_catalog,
    segment_view,
};
use crate::{EditError, Editor};
use glam::{DVec3, dvec2};
use seamwright_geom::ParamCurve;

/// Views read the parameters of their kind and refuse an object of another kind.
#[test]
fn views_read_objects_and_refuse_wrong_kinds() {
    let mut ed = Editor::new(pattern_catalog());
    let (p, piece) = ed
        .edit(&label(), None, |tx| {
            let p = insert_point(tx, dvec2(3.0, 4.0));
            Ok::<_, EditError>((
                p,
                insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 5.0), "Back"),
            ))
        })
        .unwrap();
    let doc = ed.document();
    let pv = PointView::read(doc.object(p).unwrap()).unwrap();
    assert_eq!(
        (pv.at, pv.smooth, pv.locked),
        (dvec2(3.0, 4.0), false, false)
    );
    assert_eq!(
        PieceView::read(doc.object(piece).unwrap()).unwrap().name,
        "Back"
    );
    assert_eq!(
        SegmentView::read(doc.object(p).unwrap()).unwrap_err(),
        PatternError::WrongKind {
            object: p,
            expected: "segment"
        }
    );
}

/// A piece view carries the placement the piece stores.
#[test]
fn piece_view_reads_the_placement() {
    let mut ed = Editor::new(pattern_catalog());
    let piece = ed
        .edit(&label(), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 5.0), "Back");
            tx.set(
                piece,
                &ParamName::new("position").unwrap(),
                Value::Point3(DVec3::new(1.0, 2.0, 3.0)),
            )?;
            tx.set(
                piece,
                &ParamName::new("rotation").unwrap(),
                Value::Rotation(DVec3::new(0.1, 0.2, 0.3)),
            )?;
            Ok::<_, EditError>(piece)
        })
        .unwrap();
    let view = PieceView::read(ed.document().object(piece).unwrap()).unwrap();
    assert_eq!(
        view.placement,
        Placement::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.1, 0.2, 0.3))
    );
}

/// A piece view carries the particle distance the piece stores.
#[test]
fn a_piece_view_reads_its_particle_distance() {
    let mut ed = Editor::new(pattern_catalog());
    let piece = ed
        .edit(&label(), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(10.0, 5.0), "Back");
            tx.set(
                piece,
                &ParamName::new("particle_distance").unwrap(),
                Value::mm(35.0),
            )?;
            Ok::<_, EditError>(piece)
        })
        .unwrap();
    let view = PieceView::read(ed.document().object(piece).unwrap()).unwrap();
    assert_eq!(view.particle_distance_mm, 35.0);
}

/// Each segment shape evaluates to the curve its handles describe.
#[test]
fn segment_shapes_evaluate_to_exact_curves() {
    let mut seg = segment_view(SegmentShape::Bezier);
    seg.handle_start = dvec2(0.0, 100.0);
    seg.handle_end = dvec2(0.0, 100.0);
    let c = segment_curves(&seg, dvec2(0.0, 0.0), dvec2(100.0, 0.0), &[]).unwrap();
    assert_close(c[0].length(), 200.0, 1e-9);
    seg.shape = SegmentShape::Conic;
    seg.handle_start = dvec2(0.0, 100.0);
    seg.weight = std::f64::consts::FRAC_1_SQRT_2;
    let q = segment_curves(&seg, dvec2(100.0, 0.0), dvec2(0.0, 100.0), &[]).unwrap();
    assert_close(q[0].length(), 157.07963267948966, 1e-6);
    seg.shape = SegmentShape::Spline;
    seg.handle_start = DVec2::ZERO;
    seg.handle_end = DVec2::ZERO;
    let s = segment_curves(
        &seg,
        dvec2(0.0, 0.0),
        dvec2(100.0, 0.0),
        &[dvec2(50.0, 30.0)],
    )
    .unwrap();
    assert_eq!(s.len(), 2);
    assert_point_close(s[0].end(), dvec2(50.0, 30.0), 0.0);
}

/// A line whose ends coincide returns the geometry error unchanged.
#[test]
fn a_degenerate_segment_is_a_typed_error() {
    let seg = segment_view(SegmentShape::Line);
    assert_eq!(
        segment_curves(&seg, DVec2::ONE, DVec2::ONE, &[]).unwrap_err(),
        GeomError::Degenerate {
            what: "zero_length"
        }
    );
}
