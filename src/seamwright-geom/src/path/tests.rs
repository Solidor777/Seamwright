// SPDX-License-Identifier: GPL-3.0-only
//! Tests of paths.

use crate::arc::CircleArc;
use crate::conic::ellipse;
use crate::cubic::CubicBez;
use crate::curve::Curve;
use crate::error::GeomError;
use crate::fixtures::{assert_close, assert_point_close, ellipse_path, square};
use crate::line::LineSeg;
use crate::path::Path;
use glam::{DVec2, dvec2};

/// A gap between curves is reported at the earlier curve, and an empty path is refused.
#[test]
fn path_requires_contiguous_curves() {
    let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    let b = Curve::Line(LineSeg::new(dvec2(10.0, 0.1), dvec2(10.0, 10.0)).unwrap());
    assert_eq!(
        Path::new(vec![a, b], false).unwrap_err(),
        GeomError::Discontinuous { index: 0 }
    );
    assert_eq!(
        Path::new(vec![], false).unwrap_err(),
        GeomError::Degenerate {
            what: "too_few_points"
        }
    );
}

/// A closed path whose last curve misses the first start is reported with the last index.
#[test]
fn an_open_loop_cannot_be_closed() {
    let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    let b = Curve::Line(LineSeg::new(dvec2(10.0, 0.0), dvec2(10.0, 10.0)).unwrap());
    assert_eq!(
        Path::new(vec![a, b], true).unwrap_err(),
        GeomError::Discontinuous { index: 1 }
    );
}

/// Arc length crosses curve boundaries and rejects values outside the path.
#[test]
fn point_at_length_crosses_curve_boundaries() {
    let s = square(100.0);
    assert_close(s.length(), 400.0, 1e-12);
    let p = s.point_at_length(250.0).unwrap();
    assert_eq!(p.index, 2);
    assert_point_close(p.point, dvec2(50.0, 100.0), 1e-9);
    assert_point_close(p.tangent, dvec2(-1.0, 0.0), 1e-12);
    assert_close(s.length_at(2, 0.5), 250.0, 1e-9);
    assert!(s.point_at_length(400.5).is_err());
    assert_eq!(s.point_at_length(100.0).unwrap().index, 1);
    let end = s.point_at_length(400.0).unwrap();
    assert_eq!((end.index, end.t), (3, 1.0));
}

/// The signed area follows orientation.
#[test]
fn signed_area_of_an_ellipse_and_a_square() {
    assert_close(
        ellipse_path().signed_area().unwrap(),
        15707.963267948966,
        1e-6,
    );
    assert_close(square(100.0).signed_area().unwrap(), 10000.0, 1e-9);
    assert_close(
        square(100.0).reversed().signed_area().unwrap(),
        -10000.0,
        1e-9,
    );
}

/// Containment follows the exact outline, within the flattening tolerance.
#[test]
fn contains_follows_the_exact_outline() {
    assert!(square(100.0).contains(dvec2(99.99, 50.0)));
    assert!(!square(100.0).contains(dvec2(100.01, 50.0)));
    assert!(ellipse_path().contains(dvec2(99.9, 0.0)));
    assert!(!ellipse_path().contains(dvec2(0.0, 50.01)));
}

/// An open path contains nothing and has no area.
#[test]
fn an_open_path_has_no_inside() {
    let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    let path = Path::new(vec![line], false).unwrap();
    assert!(!path.contains(dvec2(5.0, 0.0)));
    assert!(path.signed_area().is_none());
}

/// A path far from the origin still gets its area.
#[test]
fn area_far_from_the_origin_terminates_and_is_exact() {
    let far = square(100.0).transformed(&glam::DAffine2::from_translation(dvec2(1.0e7, 1.0e7)));
    assert_close(far.signed_area().unwrap(), 10000.0, 1e-3);
}

/// A figure-eight polygon crosses itself once, in its middle.
#[test]
fn a_figure_eight_reports_its_self_intersection() {
    let p = [
        dvec2(0.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(100.0, 0.0),
        dvec2(0.0, 100.0),
    ];
    let path = Path::new(
        (0..4)
            .map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap()))
            .collect(),
        true,
    )
    .unwrap();
    let x = path.self_intersections();
    assert_eq!(x.len(), 1);
    assert_point_close(x[0].point, dvec2(50.0, 50.0), 1e-6);
    assert!(square(100.0).self_intersections().is_empty());
}

/// A line that only touches a circle counts once.
#[test]
fn a_tangent_touch_counts_once() {
    let circle = Path::new(
        CircleArc::new(DVec2::ZERO, 50.0, 0.0, std::f64::consts::TAU)
            .unwrap()
            .to_conics()
            .into_iter()
            .map(Curve::Conic)
            .collect(),
        true,
    )
    .unwrap();
    let line = Path::new(
        vec![Curve::Line(
            LineSeg::new(dvec2(-100.0, 50.0), dvec2(100.0, 50.0)).unwrap(),
        )],
        false,
    )
    .unwrap();
    let x = circle.intersections(&line);
    assert_eq!(x.len(), 1);
    assert_point_close(x[0].point, dvec2(0.0, 50.0), 1e-3);
}

/// A secant through an ellipse crosses twice.
#[test]
fn a_chord_through_an_ellipse_crosses_twice() {
    let line = Path::new(
        vec![Curve::Line(
            LineSeg::new(dvec2(-150.0, 10.0), dvec2(150.0, 10.0)).unwrap(),
        )],
        false,
    )
    .unwrap();
    let x = ellipse_path().intersections(&line);
    assert_eq!(x.len(), 2);
}

/// The closed path through the given corners joined by straight lines.
fn polygon(corners: &[DVec2]) -> Path {
    let sides = (0..corners.len())
        .map(|i| Curve::Line(LineSeg::new(corners[i], corners[(i + 1) % corners.len()]).unwrap()))
        .collect();
    Path::new(sides, true).unwrap()
}

/// A side with a whole straight edge on it starts at the edge's middle, wherever the edge's
/// neighbours go. The pentagon has a vertical wall of height 4 on its left and on its right.
#[test]
fn a_side_with_a_flat_edge_starts_at_the_middle_of_the_edge() {
    let pentagon = polygon(&[
        dvec2(0.0, 0.0),
        dvec2(10.0, 0.0),
        dvec2(10.0, 4.0),
        dvec2(5.0, 10.0),
        dvec2(0.0, 4.0),
    ]);
    assert_point_close(pentagon.side_start(DVec2::NEG_X), dvec2(0.0, 2.0), 1e-9);
    assert_point_close(pentagon.side_start(DVec2::X), dvec2(10.0, 2.0), 1e-9);
    assert_point_close(pentagon.side_start(DVec2::Y), dvec2(5.0, 10.0), 1e-9);
    assert_point_close(pentagon.side_start(DVec2::NEG_Y), dvec2(5.0, 0.0), 1e-9);
}

/// A triangle's sides start at its vertices, which are the single extreme points.
#[test]
fn a_triangle_side_starts_at_its_vertex() {
    let triangle = polygon(&[dvec2(30.0, 20.0), dvec2(90.0, 40.0), dvec2(50.0, 70.0)]);
    assert_point_close(triangle.side_start(DVec2::NEG_X), dvec2(30.0, 20.0), 1e-9);
    assert_point_close(triangle.side_start(DVec2::X), dvec2(90.0, 40.0), 1e-9);
    assert_point_close(triangle.side_start(DVec2::Y), dvec2(50.0, 70.0), 1e-9);
    assert_point_close(triangle.side_start(DVec2::NEG_Y), dvec2(30.0, 20.0), 1e-9);
}

/// A curved side starts at the exact extreme of the curve, inside the curve and off its ends.
/// The cubic from (0, 0) to (10, 0) with controls (0, 10) and (10, 10), closed by a line, peaks
/// at (5, 7.5).
#[test]
fn a_curved_side_starts_at_the_exact_extreme() {
    let cubic = CubicBez::new(
        dvec2(0.0, 0.0),
        dvec2(0.0, 10.0),
        dvec2(10.0, 10.0),
        dvec2(10.0, 0.0),
    )
    .unwrap();
    let line = LineSeg::new(dvec2(10.0, 0.0), dvec2(0.0, 0.0)).unwrap();
    let path = Path::new(vec![Curve::Cubic(cubic), Curve::Line(line)], true).unwrap();
    assert_point_close(path.side_start(DVec2::Y), dvec2(5.0, 7.5), 1e-4);
    assert_point_close(path.side_start(DVec2::NEG_Y), dvec2(5.0, 0.0), 1e-9);
    let ellipse = ellipse_path();
    assert_point_close(ellipse.side_start(DVec2::NEG_X), dvec2(-100.0, 0.0), 1e-4);
    assert_point_close(ellipse.side_start(DVec2::X), dvec2(100.0, 0.0), 1e-4);
    assert_point_close(ellipse.side_start(DVec2::Y), dvec2(0.0, 50.0), 1e-4);
    assert_point_close(ellipse.side_start(DVec2::NEG_Y), dvec2(0.0, -50.0), 1e-4);
}

/// The closed path of the ellipse with semi-axes `rx` and `ry` millimetres, turned by `angle`
/// radians about its centre at `centre`.
fn rotated_ellipse(centre: DVec2, rx: f64, ry: f64, angle: f64) -> Path {
    let conics = ellipse(centre, rx, ry, angle).unwrap();
    Path::new(conics.iter().map(|c| Curve::Conic(*c)).collect(), true).unwrap()
}

/// A curved path laid out far from the origin starts each side on its exact bound, at the same
/// place along the side as the same shape at the origin shifted by the offset. The along
/// coordinate of a curved extreme is found to about the square root of twice the radius of
/// curvature times the on-side tolerance, which is 1e-12 of the coordinate size, so 5e-3 mm
/// covers the 600 by 400 ellipse at (10000, 10000).
#[test]
fn a_curved_side_starts_on_its_exact_bound_at_any_layout_coordinate() {
    let sides = [DVec2::NEG_X, DVec2::X, DVec2::Y, DVec2::NEG_Y];
    for (rx, ry) in [(300.0, 150.0), (600.0, 400.0)] {
        let origin = rotated_ellipse(DVec2::ZERO, rx, ry, 0.5);
        for offset in [dvec2(3000.0, 3000.0), dvec2(10000.0, 10000.0)] {
            let far = rotated_ellipse(offset, rx, ry, 0.5);
            let bounds = far.bounds();
            for side in sides {
                let start = far.side_start(side);
                assert!(start.is_finite(), "{rx} x {ry} at {offset} side {side}");
                let corner = DVec2::select(side.cmpgt(DVec2::ZERO), bounds.max, bounds.min);
                assert_eq!(start.dot(side), corner.dot(side));
                assert_point_close(start, origin.side_start(side) + offset, 5e-3);
            }
        }
    }
}

/// A polygon with flat walls shifted to (10000, 10000) still starts its left and right sides at
/// the middles of its walls. A neighbouring edge that leaves the wall at a slope counts as on the
/// side for the first stretch within the on-side tolerance (1e-8 mm at this size), which moves
/// the middle by about that much, so 1e-7 mm is the bound.
#[test]
fn flat_walls_start_at_their_middles_at_a_large_layout_coordinate() {
    let offset = dvec2(10000.0, 10000.0);
    let pentagon = polygon(&[
        dvec2(0.0, 0.0) + offset,
        dvec2(10.0, 0.0) + offset,
        dvec2(10.0, 4.0) + offset,
        dvec2(5.0, 10.0) + offset,
        dvec2(0.0, 4.0) + offset,
    ]);
    assert_point_close(
        pentagon.side_start(DVec2::NEG_X),
        dvec2(0.0, 2.0) + offset,
        1e-7,
    );
    assert_point_close(
        pentagon.side_start(DVec2::X),
        dvec2(10.0, 2.0) + offset,
        1e-7,
    );
}
