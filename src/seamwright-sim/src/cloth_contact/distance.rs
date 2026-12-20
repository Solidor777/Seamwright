// SPDX-License-Identifier: GPL-3.0-only
// File: distance.hpp
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/contact/distance.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! Closest-point coefficients between a point, edges and triangles, in 64-bit arithmetic.
//!
//! A coefficient vector holds the weights of the corners of the first element followed by the
//! weights of the corners of the second; the closest points are the weighted sums of the corners.
//! The plain forms give the closest points of the infinite line or plane (so a weight can lie
//! outside 0 to 1); the `_unclassified` forms return weights within 0 to 1, so the points lie on the
//! elements. Source: the
//! distance functions of Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness"
//! (ACM Transactions on Graphics 43, 6), as the open reference solver implements them.

use glam::{DMat2, DVec2, DVec3, DVec4};

/// Solves the 2 by 2 system `a x = b` without dividing: the adjugate of `a` times `b`, and the
/// determinant of `a`. The solution is that product divided by the determinant.
fn solve(a: DMat2, b: DVec2) -> (DVec2, f64) {
    let (a00, a10, a01, a11) = (a.x_axis.x, a.x_axis.y, a.y_axis.x, a.y_axis.y);
    let det = a00 * a11 - a10 * a01;
    (
        DVec2::new(a11 * b.x - a01 * b.y, -a10 * b.x + a00 * b.y),
        det,
    )
}

/// The coefficients (1 - t, t) of the point on the line through `e0` and `e1` that is nearest
/// `p`, where t may lie outside 0 to 1; (0.5, 0.5) when the edge has no length.
pub(crate) fn point_edge_distance_coeff(p: DVec3, e0: DVec3, e1: DVec3) -> DVec2 {
    let r = e1 - e0;
    let d = r.dot(r);
    if d > 0.0 {
        let t = r.dot(p - e0) / d;
        DVec2::new(1.0 - t, t)
    } else {
        DVec2::splat(0.5)
    }
}

/// The barycentric coefficients of the point on the plane of the triangle `t0`, `t1`, `t2` that is
/// nearest `p`, so a weight can lie outside 0 to 1; a degenerate triangle falls back to the point
/// of the line through its longest edge that is nearest `p`, with the weight of the opposite corner 0.
pub(crate) fn point_triangle_distance_coeff(p: DVec3, t0: DVec3, t1: DVec3, t2: DVec3) -> DVec3 {
    let r0 = t1 - t0;
    let r1 = t2 - t0;
    let b = p - t0;
    let normal_matrix = DMat2::from_cols(
        DVec2::new(r0.dot(r0), r1.dot(r0)),
        DVec2::new(r0.dot(r1), r1.dot(r1)),
    );
    let (c, det) = solve(normal_matrix, DVec2::new(r0.dot(b), r1.dot(b)));
    if det != 0.0 {
        let (u, v) = (c.x / det, c.y / det);
        DVec3::new(1.0 - u - v, u, v)
    } else {
        let len0 = (t1 - t0).length_squared();
        let len1 = (t2 - t1).length_squared();
        let len2 = (t0 - t2).length_squared();
        if len0 >= len1 && len0 >= len2 {
            let w = point_edge_distance_coeff(p, t0, t1);
            DVec3::new(w.x, w.y, 0.0)
        } else if len1 >= len2 {
            let w = point_edge_distance_coeff(p, t1, t2);
            DVec3::new(0.0, w.x, w.y)
        } else {
            let w = point_edge_distance_coeff(p, t2, t0);
            DVec3::new(w.y, 0.0, w.x)
        }
    }
}

/// The coefficients (1 - s, s, 1 - t, t) of the closest points of the lines through `ea0`, `ea1`
/// and through `eb0`, `eb1`, so a weight can lie outside 0 to 1: the direct solution when the lines
/// are not parallel and it is nearer than the point-to-line fallback, then four alternating
/// projections of one line's point onto the other. The result is an iterate, not a proven nearest pair.
pub(crate) fn edge_edge_distance_coeff(ea0: DVec3, ea1: DVec3, eb0: DVec3, eb1: DVec3) -> DVec4 {
    let r0 = ea1 - ea0;
    let r1 = eb1 - eb0;
    let b = eb0 - ea0;
    let normal_matrix = DMat2::from_cols(
        DVec2::new(r0.dot(r0), -r0.dot(r1)),
        DVec2::new(-r1.dot(r0), r1.dot(r1)),
    );
    let (mut x, det) = solve(normal_matrix, DVec2::new(r0.dot(b), -r1.dot(b)));
    let c = point_edge_distance_coeff(ea0, eb0, eb1);
    let mut result = DVec4::new(1.0, 0.0, c.x, c.y);
    let pb = eb0 * c.x + eb1 * c.y;
    let min_dist = (ea0 - pb).length_squared();
    if det != 0.0 {
        x /= det;
        let direct = DVec4::new(1.0 - x.x, x.x, 1.0 - x.y, x.y);
        let pa_direct = ea0 * direct.x + ea1 * direct.y;
        let pb_direct = eb0 * direct.z + eb1 * direct.w;
        if (pa_direct - pb_direct).length_squared() < min_dist {
            result = direct;
        }
    }
    let mut x = DVec2::new(result.y, result.w);
    let q0 = eb0 - ea0;
    let q1 = eb1 - ea0;
    let p0 = ea0 - eb0;
    let p1 = ea1 - eb0;
    for _ in 0..4 {
        let w1 = point_edge_distance_coeff(r1 * x.y, p0, p1);
        x.x = w1.y;
        let w0 = point_edge_distance_coeff(r0 * x.x, q0, q1);
        x.y = w0.y;
    }
    DVec4::new(1.0 - x.x, x.x, 1.0 - x.y, x.y)
}

/// The coefficients of the point of the triangle `t0`, `t1`, `t2` that is nearest `p`, all within
/// 0 to 1. The plane solution is returned when it lies inside the triangle. Otherwise the nearest
/// point lies on an edge (Ericson 2005, "Real-Time Collision Detection", section 5.1.5), and the
/// result is the nearest of the three clamped edge points; the reference instead takes only the
/// edge opposite the first negative coefficient, which is not the nearest edge for an obtuse or a
/// needle triangle.
pub(crate) fn point_triangle_distance_coeff_unclassified(
    p: DVec3,
    t0: DVec3,
    t1: DVec3,
    t2: DVec3,
) -> DVec3 {
    let c = point_triangle_distance_coeff(p, t0, t1, t2);
    if c.min_element() >= 0.0 && c.max_element() <= 1.0 {
        return c;
    }
    let w0 = point_edge_distance_coeff_unclassified(p, t0, t1);
    let w1 = point_edge_distance_coeff_unclassified(p, t1, t2);
    let w2 = point_edge_distance_coeff_unclassified(p, t2, t0);
    let candidates = [
        DVec3::new(w0.x, w0.y, 0.0),
        DVec3::new(0.0, w1.x, w1.y),
        DVec3::new(w2.y, 0.0, w2.x),
    ];
    let mut nearest = candidates[0];
    let mut nearest_squared = f64::MAX;
    for candidate in candidates {
        let squared = p.distance_squared(t0 * candidate.x + t1 * candidate.y + t2 * candidate.z);
        if squared < nearest_squared {
            nearest = candidate;
            nearest_squared = squared;
        }
    }
    nearest
}

/// The coefficients (1 - t, t) of the point of the edge `e0`, `e1` that is nearest `p`, within
/// 0 to 1.
pub(crate) fn point_edge_distance_coeff_unclassified(p: DVec3, e0: DVec3, e1: DVec3) -> DVec2 {
    clamp_edge_coeff(point_edge_distance_coeff(p, e0, e1))
}

/// `c` when its first weight lies within 0 to 1, else the nearer end: (1, 0) above 1, (0, 1) below 0.
fn clamp_edge_coeff(c: DVec2) -> DVec2 {
    if (0.0..=1.0).contains(&c.x) {
        c
    } else if c.x > 1.0 {
        DVec2::new(1.0, 0.0)
    } else {
        DVec2::new(0.0, 1.0)
    }
}

/// The coefficients of the closest points of the edges `ea0`, `ea1` and `eb0`, `eb1`, all within
/// 0 to 1. When the line solution leaves an edge, the nearest of the four end-to-edge pairs is
/// taken, compared about the centre of the four corners.
pub(crate) fn edge_edge_distance_coeff_unclassified(
    ea0: DVec3,
    ea1: DVec3,
    eb0: DVec3,
    eb1: DVec3,
) -> DVec4 {
    let c = edge_edge_distance_coeff(ea0, ea1, eb0, eb1);
    if c.min_element() >= 0.0 && c.max_element() <= 1.0 {
        return c;
    }
    let c1 = clamp_edge_coeff(point_edge_distance_coeff(ea0, eb0, eb1));
    let c2 = clamp_edge_coeff(point_edge_distance_coeff(ea1, eb0, eb1));
    let c3 = clamp_edge_coeff(point_edge_distance_coeff(eb0, ea0, ea1));
    let c4 = clamp_edge_coeff(point_edge_distance_coeff(eb1, ea0, ea1));
    let types = [
        DVec4::new(1.0, 0.0, c1.x, c1.y),
        DVec4::new(0.0, 1.0, c2.x, c2.y),
        DVec4::new(c3.x, c3.y, 1.0, 0.0),
        DVec4::new(c4.x, c4.y, 0.0, 1.0),
    ];
    let centre = (ea0 + ea1 + eb0 + eb1) * 0.25;
    let (a0, a1, b0, b1) = (ea0 - centre, ea1 - centre, eb0 - centre, eb1 - centre);
    let mut index = 0;
    let mut nearest = f64::MAX;
    for (i, t) in types.iter().enumerate() {
        let x0 = a0 * t.x + a1 * t.y;
        let x1 = b0 * t.z + b1 * t.w;
        let d = (x1 - x0).length_squared();
        if d < nearest {
            index = i;
            nearest = d;
        }
    }
    types[index]
}

#[cfg(test)]
mod tests;
