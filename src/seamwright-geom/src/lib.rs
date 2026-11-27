// SPDX-License-Identifier: GPL-3.0-only
//! 2D and 3D geometry: points, lines, arcs, Bezier and spline curves, offsetting, intersection,
//! flattening to polylines, and triangulation.
//!
//! Lengths are millimetres and angles are radians, both 64-bit. This crate depends on no other
//! workspace crate.

mod aabb;
mod arc;
mod curve_trait;
mod error;
#[cfg(test)]
mod fixtures;
mod line;
mod tolerance;
mod transform;

pub use aabb::Aabb;
pub use arc::CircleArc;
pub use curve_trait::ParamCurve;
pub use error::GeomError;
pub use line::LineSeg;
pub use tolerance::{ANGLE_TOLERANCE, LENGTH_TOLERANCE};
pub use transform::{reflection_across, rotation_about, scale_about};
