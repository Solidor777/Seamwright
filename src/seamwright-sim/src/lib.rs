// SPDX-License-Identifier: GPL-3.0-only
//! Piece meshing, sewing, the cloth solvers, collision and fit measures.
//!
//! The flat pattern is the rest state of the cloth. The solver works in SI units and converts at
//! its boundary. Among the workspace crates this crate may depend only on `seamwright-geom`,
//! `seamwright-doc` and `seamwright-cmd`.

#[cfg(test)]
mod contact;
#[cfg(test)]
mod energy;
mod fabric;
#[cfg(test)]
mod linear;
pub mod mesh;

pub use fabric::{COTTON, Fabric};
