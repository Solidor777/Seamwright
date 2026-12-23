// SPDX-License-Identifier: GPL-3.0-only
// File: accd.hpp
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/contact/accd.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! The additive swept check: how far a pair of mesh elements may move along a straight move
//! before their distance falls to an offset.
//!
//! Source: the open reference solver of Ando 2024, "A Cubic Barrier with Elasticity-Inclusive
//! Dynamic Stiffness" (ACM Transactions on Graphics 43, 6). The positions are centred and the
//! largest relative move of two vertices bounds how fast the distance can shrink, so each advance
//! of (distance - target) / largest relative move cannot pass the target. The check stops when the
//! distance has fallen to the offset plus `ccd_reduction` times the starting gap above the offset.
//! Times are in units of the move: 1 is the whole move. Lengths are metres. Every number is 64-bit
//! here; the reference uses 32-bit numbers.

use glam::DVec3;

use super::distance::{
    edge_edge_distance_coeff_unclassified, point_triangle_distance_coeff_unclassified,
};

#[cfg(test)]
mod tests;

/// The settings of the swept check.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CcdParams {
    /// How far past the whole move the check looks, in units of the move.
    pub(crate) line_search_max_t: f64,
    /// The share of the starting gap above the offset that the check leaves, dimensionless.
    pub(crate) ccd_reduction: f64,
    /// The most advances the check makes for one pair.
    pub(crate) ccd_max_iter: usize,
}

/// Moves the columns of `x` so their mean is the origin.
fn centerize<const C: usize>(x: &mut [DVec3; C]) {
    let mut mov = DVec3::ZERO;
    let scale = 1.0 / C as f64;
    for column in x.iter() {
        mov += scale * *column;
    }
    for column in x.iter_mut() {
        *column -= mov;
    }
}

/// The largest distance between two columns of `u`, metres.
fn max_relative_u<const C: usize>(u: &[DVec3; C]) -> f64 {
    let mut max_u = 0.0_f64;
    for i in 0..C {
        for j in i + 1..C {
            max_u = max_u.max((u[i] - u[j]).length_squared());
        }
    }
    max_u.sqrt()
}

/// The time of impact of the elements at `x0` moving by `dx` (both centred, metres), with
/// `u_max` (metres) the largest relative move and `square_dist` the squared distance of the
/// elements (square metres): the first time in units of the move, at most
/// `line_search_max_t`, at which the distance falls to the offset plus the reduction. A time
/// that is not above 0 gives 0.0, where the reference asserts.
fn ccd_helper<const C: usize>(
    x0: &[DVec3; C],
    dx: &[DVec3; C],
    u_max: f64,
    square_dist: impl Fn(&[DVec3; C]) -> f64,
    offset: f64,
    param: &CcdParams,
) -> f64 {
    let mut toi = 0.0_f64;
    let max_t = param.line_search_max_t;
    let eps = param.ccd_reduction * (square_dist(x0).sqrt() - offset);
    let target = eps + offset;
    let eps_sqr = eps * eps;
    let inv_u_max = 1.0 / u_max;
    for _ in 0..param.ccd_max_iter {
        let mut x = *x0;
        for (column, d) in x.iter_mut().zip(dx) {
            *column += toi * *d;
        }
        let d2 = square_dist(&x);
        let d_minus_target = (d2 - target * target) / (d2.sqrt() + target);
        if (max_t - toi) * u_max < d_minus_target - eps {
            toi = max_t;
            break;
        } else if toi > 0.0 && d_minus_target * d_minus_target < eps_sqr {
            break;
        }
        let toi_next = toi + d_minus_target * inv_u_max;
        if toi_next != toi {
            toi = toi_next;
        } else {
            break;
        }
        if toi > max_t {
            toi = max_t;
            break;
        }
    }
    if toi > 0.0 { toi } else { 0.0 }
}

/// The squared distance between the edges `x[0]`, `x[1]` and `x[2]`, `x[3]`, square metres.
pub(super) fn edge_edge_squared_dist(x: &[DVec3; 4]) -> f64 {
    let [p0, p1, q0, q1] = *x;
    let c = edge_edge_distance_coeff_unclassified(p0, p1, q0, q1);
    let x0 = c.x * p0 + c.y * p1;
    let x1 = c.z * q0 + c.w * q1;
    (x1 - x0).dot(x1 - x0)
}

/// The squared distance between the point `x[0]` and the triangle `x[1]`, `x[2]`, `x[3]`,
/// square metres.
pub(super) fn point_triangle_squared_dist(x: &[DVec3; 4]) -> f64 {
    let [p, t0, t1, t2] = *x;
    let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
    let y = c.x * (t0 - p) + c.y * (t1 - p) + c.z * (t2 - p);
    y.dot(y)
}

/// The time of impact, in units of the move, of four vertices moving from `x0` to `x1`
/// (metres) under the squared distance `square_dist`: `line_search_max_t` when they do not
/// move relative to each other, 0.0 when an input is not finite.
fn ccd4(
    x0: [DVec3; 4],
    x1: [DVec3; 4],
    square_dist: impl Fn(&[DVec3; 4]) -> f64,
    offset: f64,
    param: &CcdParams,
) -> f64 {
    if !(x0.iter().chain(&x1).all(|p| p.is_finite()) && offset.is_finite()) {
        return 0.0;
    }
    let mut x = x0;
    let mut dx = [x1[0] - x0[0], x1[1] - x0[1], x1[2] - x0[2], x1[3] - x0[3]];
    centerize(&mut x);
    centerize(&mut dx);
    let u_max = max_relative_u(&dx);
    if u_max != 0.0 {
        ccd_helper(&x, &dx, u_max, square_dist, offset, param)
    } else {
        param.line_search_max_t
    }
}

/// The time of impact, in units of the move, of the point moving from `p[0]` to `p[1]` against
/// the triangle moving from the corners `t0` to the corners `t1` (metres): the first time, at most
/// `line_search_max_t`, at which their distance falls to `offset_m` (metres) plus the reduction.
/// 0.0 when an input is not finite or the time is not above 0. The positions, read in order, are
/// the reference's arguments p0, p1, t00, t01, t02, t10, t11, t12.
pub(crate) fn point_triangle_ccd(
    p: [DVec3; 2],
    t0: [DVec3; 3],
    t1: [DVec3; 3],
    offset_m: f64,
    params: &CcdParams,
) -> f64 {
    ccd4(
        [p[0], t0[0], t0[1], t0[2]],
        [p[1], t1[0], t1[1], t1[2]],
        point_triangle_squared_dist,
        offset_m,
        params,
    )
}

/// The time of impact, in units of the move, of two edges moving from `x0` (the first edge's
/// ends, then the second's) to `x1` (in the same order), metres: the first time, at most
/// `line_search_max_t`, at which their distance falls to `offset_m` (metres) plus the reduction.
/// 0.0 when an input is not finite or the time is not above 0. The positions, read in order, are
/// the reference's arguments ea00, ea01, eb00, eb01, ea10, ea11, eb10, eb11.
pub(crate) fn edge_edge_ccd(
    x0: [DVec3; 4],
    x1: [DVec3; 4],
    offset_m: f64,
    params: &CcdParams,
) -> f64 {
    ccd4(x0, x1, edge_edge_squared_dist, offset_m, params)
}
