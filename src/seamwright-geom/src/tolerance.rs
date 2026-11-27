// SPDX-License-Identifier: GPL-3.0-only
//! Tolerances shared by every constructor and comparison in the crate.

/// Smallest length, in millimetres, that counts as non-zero. Lengths below it are degenerate.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_geom::LENGTH_TOLERANCE, 1e-6);
/// ```
pub const LENGTH_TOLERANCE: f64 = 1e-6;

/// Smallest angle, in radians, that counts as non-zero. Angles below it are degenerate.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_geom::ANGLE_TOLERANCE, 1e-6);
/// ```
pub const ANGLE_TOLERANCE: f64 = 1e-6;
