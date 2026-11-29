// SPDX-License-Identifier: GPL-3.0-only
//! Tests of curve intersection.

use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::fixtures::assert_close;
use crate::line::LineSeg;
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
