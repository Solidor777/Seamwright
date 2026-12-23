// SPDX-License-Identifier: GPL-3.0-only
// File: barrier.cu
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/barrier/barrier.cu of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! The cubic barrier on the gap vector of a pair: the stiffness that scales it, and its gradient
//! and Hessian with respect to that vector.
//!
//! Source: Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM
//! Transactions on Graphics 43, 6). Lengths are metres, masses kilograms, stiffnesses newtons per
//! metre. The gap above the offset is `|e| - offset`, where `e` is the gap vector.

use glam::{DMat3, DVec3};

use super::cubic;
use crate::linear::BlockMatrix;

/// The stiffness of the barrier of a pair, newtons per metre: the cloth's stiffness along the
/// pair's gap direction plus a mass term, as the reference adds them. The local matrix has the
/// cloth's block of each vertex pair of `elastic` and `mass / gap^2` (kilograms per square metre)
/// on each vertex's diagonal; the stiffness is its quadratic form along the unit vector that moves
/// vertex k by `weights[k] * e`. The mass term and the cloth's stiffness do not share a unit; the
/// reference adds them as they are. Zero when `|e|` is at or below `offset_m`, where the
/// reference asserts.
///
/// `vertices` and `weights` hold the pair's entries; `mass_kg` is indexed by vertex.
pub(crate) fn compute_stiffness(
    vertices: &[u32],
    weights: &[f64],
    mass_kg: &[f64],
    elastic: &BlockMatrix,
    e: DVec3,
    offset_m: f64,
) -> f64 {
    let gap = e.length() - offset_m;
    if gap <= 0.0 {
        return 0.0;
    }
    let squared = gap * gap;
    let count = vertices.len().min(weights.len());
    let w = |k: usize| weights[k] * e;
    let mut form = 0.0;
    let mut norm_squared = 0.0;
    for k in 0..count {
        norm_squared += w(k).length_squared();
        form += mass_kg[vertices[k] as usize] / squared * w(k).length_squared();
        for l in 0..count {
            form += w(k).dot(elastic.block(vertices[k], vertices[l]) * w(l));
        }
    }
    form / norm_squared
}

/// The gradient of the barrier energy per unit stiffness with respect to the gap vector `e`:
/// the unit vector along `e` times the cubic gradient at `|e| - offset_m`, metres. Zero for a zero
/// `e`, where the reference divides by zero.
pub(crate) fn compute_edge_gradient(e: DVec3, offset_m: f64, ghat_m: f64) -> DVec3 {
    let length = e.length();
    if length <= 0.0 {
        return DVec3::ZERO;
    }
    e / length * cubic::gradient(length - offset_m, ghat_m)
}

/// The Hessian of the barrier energy per unit stiffness with respect to the gap vector `e`: the
/// cubic curvature at `|e| - offset_m` times the outer product of the unit vector along `e`
/// with itself, dimensionless. Positive semi-definite, as in the reference: it leaves out the part
/// of the exact Hessian across `e`. Zero for a zero `e`.
pub(crate) fn compute_edge_hessian(e: DVec3, offset_m: f64, ghat_m: f64) -> DMat3 {
    let squared = e.length_squared();
    if squared <= 0.0 {
        return DMat3::ZERO;
    }
    let curvature = cubic::curvature(squared.sqrt() - offset_m, ghat_m);
    DMat3::from_cols(e * e.x, e * e.y, e * e.z) * (curvature / squared)
}

#[cfg(test)]
mod tests;
