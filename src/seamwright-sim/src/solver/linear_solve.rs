// SPDX-License-Identifier: GPL-3.0-only
//! The interface the solver asks for each Newton step's linear solve, and the processor's answer.

use std::ops::Range;

use glam::DVec3;

use crate::linear::{BlockMatrix, PcgReport, pcg};

/// One linear system of a Newton step, and where its solve stops.
pub(crate) struct SolveRequest<'a> {
    /// The Newton matrix, newtons per metre.
    pub(crate) matrix: &'a BlockMatrix,
    /// The right-hand side, newtons.
    pub(crate) rhs: &'a [DVec3],
    /// The range of vertices of each piece.
    pub(crate) bodies: &'a [Range<usize>],
    /// The residual norm over the right-hand-side norm at which the solve may stop.
    pub(crate) tolerance: f64,
    /// The most conjugate gradient iterations of the processor's solve.
    pub(crate) max_iterations: usize,
}

/// A solver of the linear systems of the Newton steps.
pub(crate) trait LinearSolver: Send {
    /// Solves the system of `request` for `x` (metres), starting from the values in `x`.
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport;
}

/// The conjugate gradient of `linear` on the processor.
pub(crate) struct ProcessorCg;

impl LinearSolver for ProcessorCg {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        pcg(
            request.matrix,
            request.rhs,
            x,
            request.bodies,
            request.tolerance,
            request.max_iterations,
        )
    }
}
