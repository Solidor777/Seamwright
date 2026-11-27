// SPDX-License-Identifier: GPL-3.0-only
//! Tests of triangulation.

use crate::error::GeomError;
use crate::fixtures::{assert_close, triangle_area_sum};
use crate::triangulate::triangulate;
use glam::dvec2;

/// A square with a square hole triangulates to the area between them.
#[test]
fn a_square_with_a_square_hole_keeps_its_area() {
    let outer = vec![
        dvec2(0.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(0.0, 100.0),
    ];
    let hole = vec![
        dvec2(40.0, 40.0),
        dvec2(60.0, 40.0),
        dvec2(60.0, 60.0),
        dvec2(40.0, 60.0),
    ];
    let t = triangulate(&[outer, hole]).unwrap();
    assert_eq!(t.triangles.len(), 8);
    assert_close(triangle_area_sum(&t), 9600.0, 1e-6);
}

/// An L-shaped outline triangulates to its full area.
#[test]
fn a_concave_outline_triangulates() {
    let l = vec![
        dvec2(0.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 50.0),
        dvec2(50.0, 50.0),
        dvec2(50.0, 100.0),
        dvec2(0.0, 100.0),
    ];
    assert_close(triangle_area_sum(&triangulate(&[l]).unwrap()), 7500.0, 1e-6);
}

/// A figure-eight ring and a hole outside the outline are refused with their reasons.
#[test]
fn triangulate_refuses_a_self_intersecting_ring() {
    let eight = vec![
        dvec2(0.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(100.0, 0.0),
        dvec2(0.0, 100.0),
    ];
    assert_eq!(
        triangulate(&[eight]).unwrap_err(),
        GeomError::Triangulation {
            reason: "self_intersecting"
        }
    );
    let outer = vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0)];
    let far = vec![dvec2(50.0, 50.0), dvec2(60.0, 50.0), dvec2(60.0, 60.0)];
    assert_eq!(
        triangulate(&[outer, far]).unwrap_err(),
        GeomError::Triangulation {
            reason: "hole_outside"
        }
    );
}

/// Collinear and repeated vertices do not change the filled area.
#[test]
fn collinear_and_repeated_vertices_are_tolerated() {
    let sq = vec![
        dvec2(0.0, 0.0),
        dvec2(50.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 100.0),
        dvec2(0.0, 100.0),
    ];
    assert_close(
        triangle_area_sum(&triangulate(&[sq]).unwrap()),
        10000.0,
        1e-6,
    );
}

/// No ring, a two-point ring and a non-finite point are refused.
#[test]
fn degenerate_rings_are_refused() {
    let too_few = GeomError::Triangulation {
        reason: "too_few_points",
    };
    assert_eq!(triangulate(&[]).unwrap_err(), too_few);
    assert_eq!(
        triangulate(&[vec![dvec2(0.0, 0.0), dvec2(1.0, 0.0), dvec2(1.0, 0.0)]]).unwrap_err(),
        too_few
    );
    assert_eq!(
        triangulate(&[vec![dvec2(0.0, 0.0), dvec2(1.0, 0.0), dvec2(f64::NAN, 1.0)]]).unwrap_err(),
        GeomError::NonFinite
    );
}
