// SPDX-License-Identifier: GPL-3.0-only
//! Piece meshing, sewing, the cloth solvers, collision and fit measures.
//!
//! The flat pattern is the rest state of the cloth. The solver works in SI units and converts at
//! its boundary. Among the workspace crates this crate may depend only on `seamwright-geom`,
//! `seamwright-doc` and `seamwright-cmd`.

mod carry;
mod cloth;
mod cloth_contact;
mod cloth_solver;
mod contact;
mod control;
mod energy;
mod fabric;
mod full_speed;
mod linear;
pub mod mesh;
mod place;
mod prof;
mod rigid;
mod rule;
mod scene;
mod seams;
mod settings;
mod sim_mod;
mod solver;
mod worker;

#[cfg(test)]
mod fixtures;

pub use cloth::{FlatMeshes, PieceCloth, flat_positions, piece_cloths};
pub use cloth_solver::{
    ClothSolver, ClothSolverDef, ClothSolverRegistry, MachineTest, PickedSolver,
    SOLVER_GRAPHICS_CARD, SOLVER_PROCESSOR, SolverChoice,
};
pub use control::{CMD_SIMULATE, SimControl};
pub use fabric::{COTTON, Fabric};
pub use place::{PlacedPin, cloth_point, locate, pin_places};
pub use rigid::{RIGID_TOLERANCE_MM, Rigid2d, rigid_motion};
pub use scene::sim_scene;
pub use seams::{ClothSpotOn, SeamPlaces, edge_samples, seam_places};
pub use settings::{SimMode, SolverSettings};
pub use sim_mod::{
    CMD_ADD_PIN, CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_MODE_NORMAL, CMD_RESET, MSG_NO_PIECE,
    MSG_NOT_A_PIECE, SimMod,
};
pub use solver::{
    DAMPING_PER_S, GRAB_STIFFNESS_N_M, GRAVITY_M_S2, Grab, PinGoal, SETTLE_J_PER_KG, SeamRun,
    SimPiece, SimPin, SimScene, SimSeam, SimTie, Solver, StepReport, TIME_STEP_S, TieEnd,
};
pub use worker::{MAX_BACKLOG_S, Snapshot, Worker};
