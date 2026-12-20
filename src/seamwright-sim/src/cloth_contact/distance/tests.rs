// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the closest-point coefficients.

use glam::{DVec3, dvec3};

use super::{
    edge_edge_distance_coeff_unclassified, point_edge_distance_coeff_unclassified,
    point_triangle_distance_coeff, point_triangle_distance_coeff_unclassified,
};

/// The side of the test triangle, metres.
const SIDE_M: f64 = 0.01;

/// Divisions per side of the sampling grids.
const DIVISIONS: usize = 200;

/// The corners of the test triangle, metres.
const TRIANGLE: [DVec3; 3] = [
    dvec3(0.0, 0.0, 0.0),
    dvec3(SIDE_M, 0.0, 0.0),
    dvec3(0.0, SIDE_M, 0.0),
];

#[test]
fn unclassified_point_triangle_coefficients_give_the_nearest_sampled_point() {
    // Pass: for each of 5 triangles (right isosceles, two obtuse, two needles; edges up to 10 mm),
    // 162 points that lie 1 to 4 edge lengths beside and beyond the edges and corners and 0.5 mm
    // above or 2 mm below the plane, the distance from the coefficients is at most the smallest
    // distance over a barycentric grid of 200 divisions plus 1e-12 m, and at least that smallest
    // distance less side / 200.
    let mm = |x: f64, y: f64| dvec3(x, y, 0.0) * 1e-3;
    let triangles = [
        TRIANGLE,
        [mm(0.0, 0.0), mm(10.0, 0.0), mm(5.0, 1.0)],
        [mm(0.0, 0.0), mm(8.0, 0.0), mm(9.5, 1.0)],
        [mm(0.0, 0.0), mm(10.0, 0.0), mm(10.0, 0.3)],
        [mm(0.0, 0.0), mm(9.0, 0.4), mm(0.6, 0.3)],
    ];
    let weights = [-3.0, -1.0, -0.5, -0.1, 0.3, 0.7, 1.1, 1.5, 4.0];
    for [t0, t1, t2] in triangles {
        let mut points = Vec::new();
        for u in weights {
            for v in weights {
                for z in [0.0005, -0.002] {
                    points.push(t0 + (t1 - t0) * u + (t2 - t0) * v + dvec3(0.0, 0.0, z));
                }
            }
        }
        assert_eq!(points.len(), 162);
        for p in points {
            let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
            let got = p.distance(t0 * c.x + t1 * c.y + t2 * c.z);
            let mut sampled = f64::INFINITY;
            for i in 0..=DIVISIONS {
                for j in 0..=DIVISIONS - i {
                    let (u, v) = (i as f64 / DIVISIONS as f64, j as f64 / DIVISIONS as f64);
                    sampled = sampled.min(p.distance(t0 + (t1 - t0) * u + (t2 - t0) * v));
                }
            }
            assert!(got <= sampled + 1e-12, "{p}: {got} above {sampled}");
            assert!(
                got >= sampled - SIDE_M / DIVISIONS as f64,
                "{p}: {got} below {sampled}"
            );
        }
    }
}

#[test]
fn unclassified_edge_edge_coefficients_give_the_nearest_sampled_points() {
    // Pass: for 19 fixed edge pairs (crossing, skew, shallow-angled, nearly parallel, of unequal length, parallel, collinear, end to end, end to side and T-shaped),
    // the distance from the coefficients is at most the smallest distance over a grid of 200 by 200
    // parameter pairs plus 1e-12 m, and at least that smallest distance less the longer edge / 200.
    let mm = |x: f64, y: f64, z: f64| dvec3(x, y, z) * 1e-3;
    let pairs = [
        [
            mm(-5.0, 0.0, 1.0),
            mm(5.0, 0.0, 1.0),
            mm(0.0, -5.0, -1.0),
            mm(0.0, 5.0, -1.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(3.0, 2.0, 4.0),
            mm(7.0, 9.0, 1.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(2.0, 1.0, 0.0),
            mm(12.0, 1.0, 0.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(12.0, 0.0, 0.0),
            mm(20.0, 0.0, 0.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(10.0, 8.0, 0.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(5.0, 3.0, 0.0),
            mm(5.0, 9.0, 0.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(15.0, 4.0, 2.0),
            mm(18.0, -6.0, 5.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 10.0, 0.0),
            mm(10.0, 0.0, 3.0),
            mm(0.0, 10.0, 3.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(-4.0, 3.0, 0.0),
            mm(-1.0, 3.0, 2.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(0.0, 0.0, 5.0),
            mm(10.0, 0.0, 5.0),
        ],
        [
            mm(1.0, 2.0, 3.0),
            mm(4.0, 6.0, 3.0),
            mm(8.0, 8.0, 0.0),
            mm(2.0, 1.0, 9.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(4.0, 5.0, 1.0),
            mm(6.0, 5.0, 1.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(6.0, 2.0, 1.0),
            mm(7.0, 2.5, 1.5),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 1.0, 0.0),
            mm(2.0, 3.0, 1.0),
            mm(9.0, 3.5, 2.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(-3.0, 1.0, 0.5),
            mm(7.0, 1.0, 0.6),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(11.0, 0.5, 0.0),
            mm(14.0, 4.0, 1.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(3.0, 0.0, 0.0),
            mm(5.0, 1.0, 1.0),
            mm(5.0, 9.0, 4.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(2.0, 0.0, 0.0),
            mm(-6.0, 1.0, 1.0),
            mm(1.0, 7.0, 3.0),
        ],
        [
            mm(0.0, 0.0, 0.0),
            mm(10.0, 0.0, 0.0),
            mm(9.0, 2.0, 1.0),
            mm(14.0, 2.0, 6.0),
        ],
    ];
    assert_eq!(pairs.len(), 19);
    for [a0, a1, b0, b1] in pairs {
        let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
        let got = (a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w);
        let mut sampled = f64::INFINITY;
        for i in 0..=DIVISIONS {
            for j in 0..=DIVISIONS {
                let (s, t) = (i as f64 / DIVISIONS as f64, j as f64 / DIVISIONS as f64);
                sampled = sampled.min((a0 + (a1 - a0) * s).distance(b0 + (b1 - b0) * t));
            }
        }
        let longest = (a1 - a0).length().max((b1 - b0).length());
        assert!(got <= sampled + 1e-12, "{a0} {a1}: {got} above {sampled}");
        assert!(
            got >= sampled - longest / DIVISIONS as f64,
            "{a0} {a1}: {got} below {sampled}"
        );
    }
}

#[test]
fn unclassified_point_edge_coefficients_clamp_to_the_ends() {
    // Pass: a point beyond the first end of an edge gets the coefficients (1, 0), a point beyond
    // the second end gets (0, 1), and a point beside the middle gets (0.5, 0.5).
    let (e0, e1) = (dvec3(0.0, 0.0, 0.0), dvec3(1.0, 0.0, 0.0));
    let before = point_edge_distance_coeff_unclassified(dvec3(-1.0, 1.0, 0.0), e0, e1);
    let after = point_edge_distance_coeff_unclassified(dvec3(2.0, 1.0, 0.0), e0, e1);
    let beside = point_edge_distance_coeff_unclassified(dvec3(0.5, 1.0, 0.0), e0, e1);
    assert_eq!((before.x, before.y), (1.0, 0.0));
    assert_eq!((after.x, after.y), (0.0, 1.0));
    assert_eq!((beside.x, beside.y), (0.5, 0.5));
}

#[test]
fn classified_point_triangle_coefficients_of_a_point_over_the_interior_lie_inside() {
    // Pass: the point (0.25, 0.25, 1) over the triangle (0,0,0), (1,0,0), (0,1,0) gives the
    // coefficients (0.5, 0.25, 0.25) to 1e-12.
    let c = point_triangle_distance_coeff(
        dvec3(0.25, 0.25, 1.0),
        dvec3(0.0, 0.0, 0.0),
        dvec3(1.0, 0.0, 0.0),
        dvec3(0.0, 1.0, 0.0),
    );
    assert!(
        (c - dvec3(0.5, 0.25, 0.25)).abs().max_element() <= 1e-12,
        "{c}"
    );
}

#[test]
fn a_degenerate_triangle_falls_back_to_its_longest_edge() {
    // Pass: for three collinear corners at x = 0, 1 and 3, the coefficients of the point (1.5, 1, 0)
    // are (0.5, 0, 0.5): the middle corner, off the longest edge, gets exactly zero.
    let c = point_triangle_distance_coeff(
        dvec3(1.5, 1.0, 0.0),
        dvec3(0.0, 0.0, 0.0),
        dvec3(1.0, 0.0, 0.0),
        dvec3(3.0, 0.0, 0.0),
    );
    assert_eq!(c, dvec3(0.5, 0.0, 0.5));
}
