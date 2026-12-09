// SPDX-License-Identifier: GPL-3.0-only
//! 2D and 3D geometry: points, lines, arcs, Bezier and spline curves, offsetting, intersection,
//! flattening to polylines, and triangulation.
//!
//! Lengths are millimetres and angles are radians, both 64-bit. This crate depends on no other
//! workspace crate.

mod aabb;
mod arc;
mod conic;
mod cubic;
mod curve;
mod curve_trait;
mod error;
mod fit;
#[cfg(test)]
mod fixtures;
mod flatten;
mod intersect;
mod line;
mod offset;
mod path;
mod quadrature;
mod reduce;
mod simplify;
mod solid;
mod spiral;
mod spline;
mod tolerance;
mod transform;
mod triangulate;

pub use aabb::Aabb;
pub use arc::CircleArc;
pub use conic::{Conic, ellipse};
pub use cubic::CubicBez;
pub use curve::{Curve, Nearest};
pub use curve_trait::ParamCurve;
pub use error::GeomError;
pub use fit::fit_cubics;
pub use line::LineSeg;
pub use offset::{Join, offset_curve, offset_path};
pub use path::{Crossing, Path, PathNearest, PathPoint};
pub use reduce::{ReduceTarget, ReducedChain, reduce_cubic_chain, reduce_spline_vias};
pub use simplify::simplify_polyline;
pub use solid::{
    Aabb3, Ray3, SignedDistance, Solid, SolidShape, TriMesh, rotation_angles, rotation_matrix,
};
pub use spiral::{archimedean_length, archimedean_spiral, archimedean_turns_for_length};
pub use spline::catmull_rom;
pub use tolerance::{ANGLE_TOLERANCE, LENGTH_TOLERANCE};
pub use transform::{reflection_across, rotation_about, scale_about};
pub use triangulate::{Triangulation, triangulate};
