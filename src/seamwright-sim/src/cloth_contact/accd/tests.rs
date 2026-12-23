// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the swept checks of a point against a triangle and of an edge against an edge.

use glam::{DVec3, dvec3};

use super::{CcdParams, edge_edge_ccd, point_triangle_ccd};
use crate::cloth_contact::distance::{
    edge_edge_distance_coeff_unclassified, point_triangle_distance_coeff_unclassified,
};
use crate::cloth_contact::{GAP_REDUCTION, LOOK_AHEAD, SWEEP_MAX_ITERATIONS};

/// The offset the tests stop short of, metres.
const OFFSET_M: f64 = 1e-3;

/// The swept-check settings of the solver.
fn params() -> CcdParams {
    CcdParams {
        line_search_max_t: LOOK_AHEAD,
        ccd_reduction: GAP_REDUCTION,
        ccd_max_iter: SWEEP_MAX_ITERATIONS,
    }
}

/// A triangle of side 100 mm in the plane y = 0, metres.
const TRIANGLE: [DVec3; 3] = [
    dvec3(-0.05, 0.0, -0.05),
    dvec3(0.05, 0.0, -0.05),
    dvec3(0.0, 0.0, 0.05),
];

/// The distance from `p` to the triangle `t`, metres.
fn point_triangle_gap(p: DVec3, t: [DVec3; 3]) -> f64 {
    let c = point_triangle_distance_coeff_unclassified(p, t[0], t[1], t[2]);
    p.distance(t[0] * c.x + t[1] * c.y + t[2] * c.z)
}

/// The distance between the edges `a0`, `a1` and `b0`, `b1`, metres.
fn edge_edge_gap(a0: DVec3, a1: DVec3, b0: DVec3, b1: DVec3) -> f64 {
    let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
    (a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w)
}

#[test]
fn a_point_moving_straight_at_a_triangle_stops_short_of_the_offset() {
    // Pass: a point 10 mm over the inside of a still triangle, moving 20 mm straight down, gets a
    // time whose gap is at least the offset and at most the offset plus 1% of (10 mm - offset)
    // plus 1e-9 m.
    let p0 = dvec3(0.0, 0.01, 0.0);
    let p1 = dvec3(0.0, -0.01, 0.0);
    let t = point_triangle_ccd([p0, p1], TRIANGLE, TRIANGLE, OFFSET_M, &params());
    let gap = point_triangle_gap(p0 + t * (p1 - p0), TRIANGLE);
    assert!(gap >= OFFSET_M, "time {t}, gap {gap} m");
    assert!(
        gap <= OFFSET_M + GAP_REDUCTION * (0.01 - OFFSET_M) + 1e-9,
        "time {t}, gap {gap} m"
    );
}

#[test]
fn a_move_that_stays_clear_returns_the_look_ahead() {
    // Pass: a point 10 mm over a still triangle, moving 20 mm parallel to it, gets exactly 1.25.
    let p0 = dvec3(0.0, 0.01, -0.01);
    let p1 = dvec3(0.0, 0.01, 0.01);
    let t = point_triangle_ccd([p0, p1], TRIANGLE, TRIANGLE, OFFSET_M, &params());
    assert_eq!(t, 1.25);
}

#[test]
fn two_edges_moving_through_each_other_stop_short_of_the_offset() {
    // Pass: two crossing edges 5 mm apart, each moving 5 mm toward the other (10 mm of closing),
    // get a time whose gap is at least the offset.
    let (a00, a01) = (dvec3(-0.05, 0.0, 0.0), dvec3(0.05, 0.0, 0.0));
    let (b00, b01) = (dvec3(0.0, 0.005, -0.05), dvec3(0.0, 0.005, 0.05));
    let up = dvec3(0.0, 0.005, 0.0);
    let (a10, a11, b10, b11) = (a00 + up, a01 + up, b00 - up, b01 - up);
    let t = edge_edge_ccd(
        [a00, a01, b00, b01],
        [a10, a11, b10, b11],
        OFFSET_M,
        &params(),
    );
    let at = |p0: DVec3, p1: DVec3| p0 + t * (p1 - p0);
    let gap = edge_edge_gap(at(a00, a10), at(a01, a11), at(b00, b10), at(b01, b11));
    assert!(gap >= OFFSET_M, "time {t}, gap {gap} m");
}

#[test]
fn a_pair_with_no_relative_motion_returns_the_look_ahead() {
    // Pass: a point and a triangle 10 mm apart that all move by the same 30 mm get exactly 1.25.
    let p0 = dvec3(0.0, 0.01, 0.0);
    let d = dvec3(0.01, -0.02, 0.02);
    let [t0, t1, t2] = TRIANGLE;
    let t = point_triangle_ccd(
        [p0, p0 + d],
        TRIANGLE,
        [t0 + d, t1 + d, t2 + d],
        OFFSET_M,
        &params(),
    );
    assert_eq!(t, 1.25);
}

#[test]
fn non_finite_input_returns_zero() {
    // Pass: a NaN in the move of the point, and a NaN in the move of an edge, each give 0.0.
    let p0 = dvec3(0.0, 0.01, 0.0);
    let p1 = dvec3(0.0, f64::NAN, 0.0);
    assert_eq!(
        point_triangle_ccd([p0, p1], TRIANGLE, TRIANGLE, OFFSET_M, &params()),
        0.0
    );
    let (a0, a1) = (dvec3(-0.05, 0.0, 0.0), dvec3(0.05, 0.0, 0.0));
    let (b0, b1) = (dvec3(0.0, 0.005, -0.05), dvec3(0.0, 0.005, 0.05));
    let bad = dvec3(0.0, f64::NAN, 0.05);
    assert_eq!(
        edge_edge_ccd([a0, a1, b0, b1], [a0, a1, b0, bad], OFFSET_M, &params()),
        0.0
    );
}
