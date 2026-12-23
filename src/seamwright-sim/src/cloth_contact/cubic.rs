// SPDX-License-Identifier: GPL-3.0-only
// File: cubic.hpp
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to Rust from src/cpp/barrier/cubic.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//! The cubic barrier: energy, gradient and curvature of a gap that is pushed away from 0.
//!
//! Source: Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM
//! Transactions on Graphics 43, 6). The gap `g` is measured above the barrier's offset and `ghat`
//! is the barrier's width; both are lengths in metres. Each function is 0 from `g = ghat` on.

/// The barrier energy at gap `g` for width `ghat`: -2 (g - ghat)^3 / (3 ghat), metres squared
/// (times a stiffness in newtons per metre it is joules), 0 for `g` at or above `ghat`.
pub(crate) fn energy(g: f64, ghat: f64) -> f64 {
    let y = g - ghat;
    if y < 0.0 {
        -2.0 * (y * y * y) / (3.0 * ghat)
    } else {
        0.0
    }
}

/// The derivative of the energy by the gap: -2 (g - ghat)^2 / ghat, metres (times a stiffness in
/// newtons per metre it is newtons), 0 for `g` at or above `ghat`.
pub(crate) fn gradient(g: f64, ghat: f64) -> f64 {
    let y = g - ghat;
    if y < 0.0 { -2.0 * y * y / ghat } else { 0.0 }
}

/// The second derivative of the energy by the gap: 4 (1 - g / ghat), dimensionless (times a
/// stiffness in newtons per metre it is newtons per metre), 0 for `g` at or above `ghat`.
pub(crate) fn curvature(g: f64, ghat: f64) -> f64 {
    if g - ghat < 0.0 {
        4.0 * (1.0 - g / ghat)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
