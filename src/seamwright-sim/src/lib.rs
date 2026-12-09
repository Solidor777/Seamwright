// SPDX-License-Identifier: GPL-3.0-only
//! Piece meshing, sewing, the cloth solvers, collision and fit measures.
//!
//! The flat pattern is the rest state of the cloth. The solver works in SI units and converts at
//! its boundary. Among the workspace crates this crate may depend only on `seamwright-geom`,
//! `seamwright-doc` and `seamwright-cmd`.

mod contact;
mod energy;
mod fabric;
mod linear;
pub mod mesh;
mod solver;

pub use fabric::{COTTON, Fabric};
pub use solver::{
    DAMPING_PER_S, GRAB_STIFFNESS_N_M, GRAVITY_M_S2, Grab, SETTLE_J_PER_KG, SimPiece, SimScene,
    Solver, StepReport, TIME_STEP_S,
};
