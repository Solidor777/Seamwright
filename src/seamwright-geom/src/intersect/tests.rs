// SPDX-License-Identifier: GPL-3.0-only
//! Tests of curve intersection.

use super::candidates;
use crate::conic::ellipse;
use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::fixtures::assert_close;
use crate::line::LineSeg;
use crate::transform::rotation_about;
use glam::dvec2;

/// A horizontal line meets an arch where the cubic's analytic roots are.
#[test]
fn line_cubic_intersections_match_the_analytic_roots() {
    let l = Curve::Line(LineSeg::new(dvec2(0.0, 50.0), dvec2(100.0, 50.0)).unwrap());
    let c = Curve::Cubic(
        CubicBez::new(
            dvec2(0.0, 0.0),
            dvec2(0.0, 100.0),
            dvec2(100.0, 100.0),
            dvec2(100.0, 0.0),
        )
        .unwrap(),
    );
    let mut hits = l.intersect(&c);
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(hits.len(), 2);
    assert_close(hits[0].1, 0.21132486540518713, 1e-9);
    assert_close(c.eval(hits[0].1).x, 11.509982054024949, 1e-6);
    assert_close(c.eval(hits[1].1).x, 88.49001794597505, 1e-6);
}

/// Parallel and disjoint segments have no intersection.
#[test]
fn parallel_and_disjoint_lines_do_not_meet() {
    let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    let b = Curve::Line(LineSeg::new(dvec2(0.0, 1.0), dvec2(10.0, 1.0)).unwrap());
    let c = Curve::Line(LineSeg::new(dvec2(20.0, -5.0), dvec2(20.0, 5.0)).unwrap());
    assert!(a.intersect(&b).is_empty());
    assert!(a.intersect(&c).is_empty());
}

/// Two copies of one cubic, one of them moved away and back so its control points differ in
/// the last bits, meet at their two ends and nowhere between.
#[test]
fn coincident_cubics_meet_at_their_two_ends() {
    let c = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(300.0, 500.0),
        dvec2(600.0, -500.0),
        dvec2(1000.0, 0.0),
    )
    .unwrap();
    let shift = dvec2(0.37, -0.11);
    let moved = |p: glam::DVec2| p + shift - shift;
    let copy = CubicBez::new(moved(c.p0), moved(c.p1), moved(c.p2), moved(c.p3)).unwrap();
    let hits = Curve::Cubic(c).intersect(&Curve::Cubic(copy));
    assert_eq!(hits, vec![(0.0, 0.0), (1.0, 1.0)]);
}

/// A copy that runs the other way meets the cubic at the two ends with the parameters swapped.
#[test]
fn a_reversed_copy_meets_the_cubic_at_the_swapped_ends() {
    let c = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(30.0, 50.0),
        dvec2(60.0, -50.0),
        dvec2(100.0, 0.0),
    )
    .unwrap();
    let back = CubicBez::new(c.p3, c.p2, c.p1, c.p0).unwrap();
    let hits = Curve::Cubic(c).intersect(&Curve::Cubic(back));
    assert_eq!(hits, vec![(0.0, 1.0), (1.0, 0.0)]);
}

/// A closed cubic whose ends meet and a copy of it have one end hit, not two at one point.
#[test]
fn a_closed_cubic_and_its_copy_meet_once() {
    let c = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(50.0, 80.0),
        dvec2(-50.0, 80.0),
        dvec2(0.0, 0.0),
    )
    .unwrap();
    assert_eq!(
        Curve::Cubic(c).intersect(&Curve::Cubic(c)),
        vec![(0.0, 0.0)]
    );
}

/// A cubic and its first half overlap on the half: the result is the half's two ends.
#[test]
fn a_cubic_and_its_half_meet_at_the_ends_of_the_half() {
    let whole = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(30.0, 50.0),
        dvec2(60.0, -50.0),
        dvec2(100.0, 0.0),
    )
    .unwrap();
    let half = Curve::Cubic(whole.split(0.5).0);
    let mut hits = Curve::Cubic(whole).intersect(&half);
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(hits.len(), 2);
    assert_close(hits[0].0, 0.0, 1e-4);
    assert_close(hits[1].0, 0.5, 1e-4);
    assert_close(hits[0].1, 0.0, 1e-4);
    assert_close(hits[1].1, 1.0, 1e-4);
}

/// A cubic of the given size in millimetres, an arch with an S bend.
fn arch(size: f64) -> CubicBez {
    CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(0.3 * size, 0.5 * size),
        dvec2(0.6 * size, -0.5 * size),
        dvec2(size, 0.0),
    )
    .unwrap()
}

/// Asserts that `hits` are two, sorted by the first parameter, whose points on `a` lie within
/// 2e-3 mm of `expected`, and whose points on `b` lie on those same points within 1e-6 mm.
fn assert_overlap_ends(a: &Curve, b: &Curve, hits: &[(f64, f64)], expected: [glam::DVec2; 2]) {
    assert_eq!(hits.len(), 2);
    for (hit, want) in hits.iter().zip(expected) {
        assert!(a.eval(hit.0).distance(want) < 2e-3);
        assert!(a.eval(hit.0).distance(b.eval(hit.1)) < 1e-6);
    }
}

/// A cubic against its first half at 100 mm and 1000 mm returns the half's two ends, and the
/// subdivision refines and covers a bounded number of cells whatever the length.
#[test]
fn a_cubic_and_its_half_do_bounded_work_at_any_size() {
    for size in [100.0, 1000.0] {
        let whole = Curve::Cubic(arch(size));
        let half = Curve::Cubic(arch(size).split(0.5).0);
        let cells = candidates(&whole, &half);
        assert!(cells.leaves.len() < 100, "{} leaves", cells.leaves.len());
        assert!(cells.covered.len() < 20, "{} covered", cells.covered.len());
        let mut hits = whole.intersect(&half);
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_overlap_ends(&whole, &half, &hits, [half.start(), half.end()]);
        let mut swapped = half.intersect(&whole);
        swapped.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_overlap_ends(&half, &whole, &swapped, [half.start(), half.end()]);
    }
}

/// A cubic against a piece in its middle returns the piece's two ends.
#[test]
fn a_cubic_and_a_middle_piece_meet_at_the_ends_of_the_piece() {
    let whole = Curve::Cubic(arch(1000.0));
    let (_, rest) = arch(1000.0).split(0.25);
    let piece = Curve::Cubic(rest.split(1.0 / 3.0).0);
    let mut hits = whole.intersect(&piece);
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_overlap_ends(&whole, &piece, &hits, [piece.start(), piece.end()]);
}

/// A quarter of a circle and a copy of the circle turned by 45 degrees share a 45 degree arc,
/// whatever the radius; the result is the arc's two ends with bounded work.
#[test]
fn a_conic_arc_and_a_rotated_copy_meet_at_the_ends_of_the_shared_arc() {
    for radius in [100.0, 1000.0] {
        let quarters = ellipse(dvec2(0.0, 0.0), radius, radius, 0.0).unwrap();
        let turn = rotation_about(dvec2(0.0, 0.0), std::f64::consts::FRAC_PI_4);
        let a = Curve::Conic(quarters[0]);
        let b = a.transformed(&turn);
        let cells = candidates(&a, &b);
        assert!(cells.leaves.len() < 100, "{} leaves", cells.leaves.len());
        assert!(cells.covered.len() < 20, "{} covered", cells.covered.len());
        let mut hits = a.intersect(&b);
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        let half_diagonal = radius * std::f64::consts::FRAC_1_SQRT_2;
        assert_overlap_ends(
            &a,
            &b,
            &hits,
            [dvec2(half_diagonal, half_diagonal), dvec2(0.0, radius)],
        );
    }
}

/// Two cubics that cross once give the same point as the plain subdivision, without any piece
/// being taken for an overlap, and the subdivision refines a few cells.
#[test]
fn two_crossing_cubics_meet_once_with_bounded_work() {
    let a = Curve::Cubic(arch(50.0));
    let b = Curve::Cubic(
        CubicBez::new(
            dvec2(0.0, -20.0),
            dvec2(20.0, 40.0),
            dvec2(30.0, -40.0),
            dvec2(50.0, 20.0),
        )
        .unwrap(),
    );
    let cells = candidates(&a, &b);
    assert!(cells.covered.is_empty());
    assert!(cells.leaves.len() < 20, "{} leaves", cells.leaves.len());
    let hits = a.intersect(&b);
    assert_eq!(hits.len(), 1);
    let point = a.eval(hits[0].0);
    assert!(point.distance(dvec2(18.502529, 3.472327)) < 2e-6);
    assert!(point.distance(b.eval(hits[0].1)) < 1e-6);
}

/// Circles of 300 mm and 300.5 mm radius touching internally meet at the contact and at the point
/// 0.0004 mm from it that the plain subdivision also reports; no piece is taken for an overlap.
#[test]
fn circles_touching_internally_keep_their_two_hits() {
    let small = Curve::Conic(ellipse(dvec2(0.0, 0.0), 300.0, 300.0, 0.0).unwrap()[1]);
    let large = Curve::Conic(ellipse(dvec2(0.5, 0.0), 300.5, 300.5, 0.0).unwrap()[1]);
    assert!(candidates(&small, &large).covered.is_empty());
    let mut hits = small.intersect(&large);
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    assert_eq!(hits.len(), 2);
    assert!(small.eval(hits[0].0).distance(dvec2(-300.0, 0.000405)) < 2e-6);
    assert!(small.eval(hits[1].0).distance(dvec2(-300.0, 0.0)) < 2e-6);
}

/// A cubic against a copy of its first half moved by 1e-7 mm is not an overlap, so it has no
/// covered piece, and it meets the cubic at the same four points as the plain subdivision.
#[test]
fn a_copy_off_by_a_hair_is_not_covered() {
    let whole = Curve::Cubic(arch(100.0));
    let h = arch(100.0).split(0.5).0;
    let up = dvec2(0.0, 1e-7);
    let off = Curve::Cubic(CubicBez::new(h.p0 + up, h.p1 + up, h.p2 + up, h.p3 + up).unwrap());
    assert!(candidates(&whole, &off).covered.is_empty());
    assert_eq!(whole.intersect(&off).len(), 4);
}
