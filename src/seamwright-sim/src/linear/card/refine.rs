// SPDX-License-Identifier: GPL-3.0-only
//! Iterative refinement of the card's 32-bit solve (Higham 2002, "Accuracy and Stability of
//! Numerical Algorithms", chapter 12): the residual is taken in 64-bit, the card solves for the
//! correction, and the correction is added in 64-bit until the residual meets the request's
//! tolerance. An inner solve lowers the residual to a tenth, except the first one of a loose request
//! without a pin between cloths, which aims at the tolerance itself. Each residual also takes the
//! net force off every piece (`BodyMoves`), which the card's solve does not deflate. The matrix is
//! sent only when a residual does not meet the tolerance.

use std::sync::Arc;

use glam::DVec3;
use seamwright_doc::Message;

use super::CardRun;
use super::device::{CardDevice, CardError, CardSystem, InnerEnd};
use super::rows::Rows;
use crate::linear::{BodyMoves, PcgReport, norm};
use crate::prof::SIM;
use crate::solver::{LinearSolver, ProcessorCg, SolveRequest};

/// The most card iterations of one solve, over all its inner solves. The processor's limit of 400
/// is too low for the card's block Jacobi preconditioner: on a fast discrete card (Vulkan), a solve
/// of 24,543 vertices at a tolerance of 1e-6 needs up to 3,512 iterations to meet it. The limit is
/// twice that, rounded up to a multiple of 32.
const MAX_ITERATIONS: u32 = 7040;

/// The most inner solves of one solve. On a fast discrete card (Vulkan) a solve whose inner solves
/// each lower the residual about tenfold needs at most 8 of them to meet its tolerance, at 650 to
/// 24,543 vertices. The limit is twice that.
const MAX_INNER_SOLVES: u32 = 16;

/// The factor by which an inner solve lowers the residual it is given, the first one of a loose
/// request without a pin between cloths apart.
const REDUCTION: f32 = 0.1;

/// The tightest tolerance whose first inner solve aims at the tolerance itself, where no pin joins
/// two cloths. A 32-bit solve met 5e-3 in one go on every system tried, and at 1e-4 it missed the
/// tolerance on 9 of 20 systems of a stack of five.
const ONE_SOLVE_TOLERANCE: f64 = 5e-3;

/// The residual norm over the right-hand-side norm that the card's solve of `request` reaches: at
/// most 1e-5 where a pin joins two cloths, else the request's own. A 200 mm square pinned across
/// itself at 100,000 N/m, falling freely for 200 Normal steps from five heights on a fast discrete
/// card (Vulkan), drifts from the unpinned square by up to 39.6 mm at 1e-4 and 2.4 mm at 1e-5.
pub(crate) fn card_tolerance(request: &SolveRequest<'_>) -> f64 {
    if request.cloth_pins {
        request.tolerance.min(1e-5)
    } else {
        request.tolerance
    }
}

/// The buffers on the card for one row structure.
struct Kept {
    /// The device that holds `system`.
    device: Arc<CardDevice>,
    /// The structure.
    rows: Rows,
    /// Its buffers.
    system: CardSystem,
}

/// The conjugate gradient solve on the card, with the processor's solve where the card's does not
/// finish.
pub(crate) struct CardCg {
    /// The card as the run uses it.
    run: Arc<CardRun>,
    /// The rows of the last matrix, on the card.
    kept: Option<Kept>,
    /// The solve used where the card's does not finish.
    processor: ProcessorCg,
    /// The most card iterations of one solve.
    max_iterations: u32,
    /// The solves done again by the processor.
    #[cfg(test)]
    redone: usize,
    /// The row structures built.
    #[cfg(test)]
    rows_built: usize,
    /// The solves whose first residual did not meet the tolerance.
    #[cfg(test)]
    asked: usize,
    /// The inner solves the card ran.
    #[cfg(test)]
    inner_solves: usize,
}

impl CardCg {
    /// A solver on the card of `run`.
    pub(crate) fn new(run: Arc<CardRun>) -> CardCg {
        CardCg {
            run,
            kept: None,
            processor: ProcessorCg,
            max_iterations: MAX_ITERATIONS,
            #[cfg(test)]
            redone: 0,
            #[cfg(test)]
            rows_built: 0,
            #[cfg(test)]
            asked: 0,
            #[cfg(test)]
            inner_solves: 0,
        }
    }

    /// The solves done again by the processor.
    #[cfg(test)]
    pub(crate) fn redone(&self) -> usize {
        self.redone
    }

    /// The row structures built.
    #[cfg(test)]
    pub(crate) fn rows_built(&self) -> usize {
        self.rows_built
    }

    /// The solves whose first residual did not meet the tolerance.
    #[cfg(test)]
    pub(crate) fn asked(&self) -> usize {
        self.asked
    }

    /// The inner solves the card ran.
    #[cfg(test)]
    pub(crate) fn inner_solves(&self) -> usize {
        self.inner_solves
    }

    /// Limits the card iterations of one solve to `max_iterations`.
    #[cfg(test)]
    pub(crate) fn set_max_iterations(&mut self, max_iterations: u32) {
        self.max_iterations = max_iterations;
    }

    /// Sends the matrix of `request` to the card and gives the buffers that hold it, which are
    /// the kept ones when their row structure fits and new ones when it does not.
    fn send(&mut self, request: &SolveRequest<'_>) -> Result<Kept, CardError> {
        let kept = match self.kept.take() {
            Some(kept) if kept.rows.fits(request.matrix) => kept,
            _ => {
                seamwright_prof::scope!(SIM, "card.rows");
                let device = self.run.device()?;
                let rows = Rows::new(request.matrix);
                let system = device.system(&rows.starts, &rows.columns)?;
                #[cfg(test)]
                {
                    self.rows_built += 1;
                }
                Kept {
                    device,
                    rows,
                    system,
                }
            }
        };
        {
            seamwright_prof::scope!(SIM, "card.send");
            let values = kept.rows.values(request.matrix);
            kept.device.send_matrix(&kept.system, &values)?;
        }
        Ok(kept)
    }

    /// Solves the system of `request` on the card for `x` (metres). The iterations that ran when
    /// the residual met the tolerance; none when the card did not finish the solve.
    fn refine(
        &mut self,
        request: &SolveRequest<'_>,
        x: &mut [DVec3],
    ) -> Result<Option<usize>, CardError> {
        let max_iterations = self.max_iterations;
        let target = card_tolerance(request) * norm(request.rhs);
        let moves = BodyMoves::new(request.matrix, request.bodies);
        let mut r = vec![DVec3::ZERO; x.len()];
        // Leaves the residual of `x` in `r`, newtons, and gives its norm.
        let residual = |x: &mut [DVec3], r: &mut [DVec3]| {
            seamwright_prof::scope!(SIM, "card.check");
            request.matrix.multiply(x, r);
            for (r, b) in r.iter_mut().zip(request.rhs) {
                *r = *b - *r;
            }
            moves.correct(x, r);
            norm(r)
        };
        let mut size = residual(x, &mut r);
        if size <= target {
            return Ok(Some(0));
        }
        #[cfg(test)]
        {
            self.asked += 1;
        }
        let sent = self.send(request)?;
        let kept = self.kept.insert(sent);
        let mut previous = f64::INFINITY;
        let mut iterations = 0;
        let mut inner_solves = 0;
        loop {
            if !x.iter().all(|v| v.is_finite())
                || size >= previous
                || iterations >= max_iterations
                || inner_solves >= MAX_INNER_SOLVES
            {
                return Ok(None);
            }
            previous = size;
            // The card gets a residual of norm 1, so that 32-bit numbers hold it at any load.
            let unit: Vec<f32> = r
                .iter()
                .flat_map(|v| (*v / size).to_array())
                .map(|v| v as f32)
                .collect();
            let one_solve = inner_solves == 0
                && request.tolerance >= ONE_SOLVE_TOLERANCE
                && !request.cloth_pins;
            // `size` is above `target`, so the factor is below 1.
            let reduction = if one_solve {
                (target / size) as f32
            } else {
                REDUCTION
            };
            let inner = {
                seamwright_prof::scope!(SIM, "card.inner");
                kept.device
                    .solve(&kept.system, &unit, reduction, max_iterations - iterations)?
            };
            if matches!(inner.end, InnerEnd::Broke) {
                return Ok(None);
            }
            iterations += inner.iterations;
            inner_solves += 1;
            #[cfg(test)]
            {
                self.inner_solves += 1;
            }
            for (x, step) in x.iter_mut().zip(inner.x.as_chunks::<3>().0) {
                *x += size * DVec3::new(step[0].into(), step[1].into(), step[2].into());
            }
            size = residual(x, &mut r);
            if size <= target {
                return Ok(Some(iterations as usize));
            }
        }
    }
}

impl LinearSolver for CardCg {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        seamwright_prof::scope!(SIM, "card.solve");
        if self.run.failure().is_some() {
            // The failure may come from other work of the run; the buffers hold its device.
            self.kept = None;
        } else {
            match self.refine(request, x) {
                Ok(Some(iterations)) => {
                    return PcgReport {
                        iterations,
                        converged: true,
                    };
                }
                Ok(None) | Err(CardError::TooLarge) => {}
                Err(CardError::Failed(detail)) => {
                    // A card that gave no device has its reason already.
                    self.run.fail(detail);
                    self.kept = None;
                }
            }
        }
        #[cfg(test)]
        {
            self.redone += 1;
        }
        x.fill(DVec3::ZERO);
        self.processor.solve(request, x)
    }

    /// The reason the run's card failed, also when other work of the run met the failure.
    fn fallback(&self) -> Option<Message> {
        self.run.failure().cloned()
    }
}
