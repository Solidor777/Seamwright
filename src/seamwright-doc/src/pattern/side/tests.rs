// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the sides a seam may run along.

use glam::{DVec2, dvec2};

use super::{ContourPlace, SeamSide, SideGeom, nearest_place, place_at};
use crate::fixtures::{
    assert_close, assert_point_close, doc_with, insert_line, insert_point, insert_rect_piece, p,
};
use crate::pattern::{PatternGeometry, PatternKinds};
use crate::{ObjectId, ParamValues, Value};

/// A 100 by 60 mm rectangle piece with an open inner line of two 50 mm segments.
struct Scene {
    /// The geometry of the document.
    geometry: PatternGeometry,
    /// The outline, its segments running counter-clockwise from the origin.
    outline: ObjectId,
    /// The four outline segments.
    s: Vec<ObjectId>,
    /// The inner line, running towards positive x.
    line: ObjectId,
    /// The two segments of the inner line.
    l: [ObjectId; 2],
}

/// Builds the scene.
fn scene() -> Scene {
    let (document, (piece, line, l)) = doc_with(|tx| {
        let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 60.0), "Front");
        let points = [0.0, 50.0, 100.0].map(|x| insert_point(tx, dvec2(x, 30.0)));
        let l = [
            insert_line(tx, points[0], points[1]),
            insert_line(tx, points[1], points[2]),
        ];
        let values = ParamValues::from([
            (p("segments"), Value::RefList(l.to_vec())),
            (p("role"), Value::Choice("internal".to_owned())),
            (p("closed"), Value::Bool(false)),
        ]);
        let line = tx.insert(&PatternKinds::new().contour, values).unwrap();
        tx.set(piece, &p("internals"), Value::RefList(vec![line]))
            .unwrap();
        (piece, line, l)
    });
    let geometry = PatternGeometry::build(&document);
    assert!(geometry.issues().is_empty(), "{:?}", geometry.issues());
    let outline = &geometry.piece(piece).unwrap().outline;
    let (outline, s) = (
        outline.id,
        outline.edges.iter().map(|edge| edge.segment).collect(),
    );
    Scene {
        geometry,
        outline,
        s,
        line,
        l,
    }
}

/// The place at `fraction` of `segment`.
fn place(segment: ObjectId, fraction: f64) -> ContourPlace {
    ContourPlace { segment, fraction }
}

/// The side of `contour` from `from` to `to`.
fn side(contour: ObjectId, from: ContourPlace, to: ContourPlace, forward: bool) -> SeamSide {
    SeamSide {
        contour,
        from,
        to,
        forward,
    }
}

#[test]
fn a_side_runs_over_several_segments() {
    let scene = scene();
    let [s0, s1] = [scene.s[0], scene.s[1]];
    let across = side(scene.outline, place(s0, 0.5), place(s1, 0.5), true);
    let across = SideGeom::read(&scene.geometry, &across).unwrap();
    assert_close(across.length_mm(), 80.0, 1e-9);
    assert_eq!(across.segments(), vec![s0, s1]);
    let corner = across.at(0.625);
    assert_point_close(corner.point, dvec2(100.0, 0.0), 1e-9);
    assert_point_close(corner.direction, DVec2::Y, 1e-9);
    let (fraction, distance) = across.closest(dvec2(90.0, 3.0));
    assert_close(fraction, 0.5, 1e-9);
    assert_close(distance, 3.0, 1e-9);
    assert_close(across.closest(dvec2(10.0, 0.0)).0, 0.0, 1e-9);
}

#[test]
fn a_side_runs_past_the_start_of_a_closed_outline() {
    let scene = scene();
    let [s0, s3] = [scene.s[0], scene.s[3]];
    let (from, to) = (place(s3, 0.5), place(s0, 0.2));
    let short = SideGeom::read(&scene.geometry, &side(scene.outline, from, to, true)).unwrap();
    assert_close(short.length_mm(), 50.0, 1e-9);
    assert_eq!(short.segments(), vec![s3, s0]);
    assert_point_close(short.at(0.0).point, dvec2(0.0, 30.0), 1e-9);
    assert_point_close(short.at(1.0).point, dvec2(20.0, 0.0), 1e-9);
    assert_close(short.fraction_of(10.0).unwrap(), 0.8, 1e-9);
    assert!(short.fraction_of(100.0).is_none());
    let walked = short.polyline(0.01);
    assert_eq!(walked.len(), 3);
    assert_point_close(walked[1], DVec2::ZERO, 1e-9);
    let long = SideGeom::read(&scene.geometry, &side(scene.outline, from, to, false)).unwrap();
    assert_close(long.length_mm(), 270.0, 1e-9);
    assert_eq!(long.segments(), vec![s3, scene.s[2], scene.s[1], s0]);
    assert_point_close(long.at(1.0).point, dvec2(20.0, 0.0), 1e-9);
    assert_point_close(long.polyline(0.01)[0], dvec2(0.0, 30.0), 1e-9);
}

#[test]
fn a_whole_edge_is_one_segment_from_0_to_1() {
    let scene = scene();
    let s0 = scene.s[0];
    let forward = side(scene.outline, place(s0, 0.0), place(s0, 1.0), true);
    let backward = side(scene.outline, place(s0, 1.0), place(s0, 0.0), false);
    let forward = SideGeom::read(&scene.geometry, &forward).unwrap();
    let backward = SideGeom::read(&scene.geometry, &backward).unwrap();
    for whole in [&forward, &backward] {
        assert_close(whole.length_mm(), 100.0, 1e-9);
        assert_eq!(whole.segments(), vec![s0]);
    }
    assert_point_close(forward.at(0.0).point, backward.at(1.0).point, 1e-9);
    assert_point_close(backward.at(0.0).direction, DVec2::NEG_X, 1e-9);

    let contour = forward.contour();
    assert_eq!(place_at(contour, 100.0), place(scene.s[1], 0.0));
    assert_eq!(place_at(contour, 320.0), place(scene.s[3], 1.0));
    let (nearest, distance) = nearest_place(contour, dvec2(25.0, -4.0));
    assert_eq!(nearest.segment, s0);
    assert_close(nearest.fraction, 0.25, 1e-9);
    assert_close(distance, 4.0, 1e-9);
}

#[test]
fn a_side_without_length_or_against_an_open_line_reads_as_none() {
    let scene = scene();
    let [s0, s1, s3] = [scene.s[0], scene.s[1], scene.s[3]];
    let [l0, l1] = scene.l;
    let read = |side: SeamSide| SideGeom::read(&scene.geometry, &side).is_some();
    for forward in [true, false] {
        let same = place(s1, 0.0);
        assert!(!read(side(scene.outline, same, same, forward)));
        assert!(!read(side(scene.outline, place(s0, 1.0), same, forward)));
        let (end, start) = (place(s3, 1.0), place(s0, 0.0));
        assert_eq!(read(side(scene.outline, end, start, forward)), !forward);
    }
    let (near, far) = (place(l0, 0.5), place(l1, 0.5));
    assert!(read(side(scene.line, near, far, true)));
    assert!(!read(side(scene.line, far, near, true)));
}

#[test]
fn sides_that_share_a_stretch_overlap() {
    let scene = scene();
    let [s0, s1] = [scene.s[0], scene.s[1]];
    let whole = |s| side(scene.outline, place(s, 0.0), place(s, 1.0), true);
    let across = side(scene.outline, place(s0, 0.5), place(s1, 0.5), true);
    let first = whole(s0);
    let first = SideGeom::read(&scene.geometry, &first).unwrap();
    let across = SideGeom::read(&scene.geometry, &across).unwrap();
    let second = SideGeom::read(&scene.geometry, &whole(s1)).unwrap();
    assert!(first.overlaps(&across));
    assert!(!first.overlaps(&second));
}
