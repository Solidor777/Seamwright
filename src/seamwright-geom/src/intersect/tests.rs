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
