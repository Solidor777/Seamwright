// SPDX-License-Identifier: GPL-3.0-only
//! The error type returned by every fallible geometry operation.

use thiserror::Error;

/// Why a geometry constructor or query refused its input.
///
/// The `what` fields name the offending quantity with a fixed identifier.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{GeomError, LineSeg};
///
/// let p = dvec2(1.0, 1.0);
/// assert_eq!(LineSeg::new(p, p), Err(GeomError::Degenerate { what: "zero_length" }));
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum GeomError {
    /// An input number is NaN or infinite.
    #[error("an input number is not finite")]
    NonFinite,
    /// The input collapses to a point, a line or an empty set.
    ///
    /// `what` is one of `zero_length`, `coincident_points`, `collinear_points`, `zero_size`
    /// and `too_few_points`.
    #[error("degenerate input: {what}")]
    Degenerate {
        /// Fixed identifier of the collapsed quantity.
        what: &'static str,
    },
    /// A parameter lies outside its legal set.
    ///
    /// `what` is one of `weight`, `tolerance`, `ratio`, `distance`, `pitch`, `turns`,
    /// `width`, `size`, `scale` and `direction`.
    #[error("invalid parameter: {what}")]
    InvalidParameter {
        /// Fixed identifier of the offending parameter.
        what: &'static str,
    },
    /// A value lies outside the range the operation covers.
    ///
    /// `what` is one of `length` and `parameter`.
    #[error("out of range: {what}")]
    OutOfRange {
        /// Fixed identifier of the out-of-range quantity.
        what: &'static str,
    },
    /// Consecutive curves of a path do not meet end to start.
    #[error("the curves are discontinuous at index {index}")]
    Discontinuous {
        /// Index of the curve whose start does not meet the previous end.
        index: usize,
    },
    /// An iterative solver did not reach its tolerance.
    #[error("the solver did not converge")]
    NoConvergence,
    /// An outline cannot be triangulated.
    ///
    /// `reason` is one of `self_intersecting`, `too_few_points` and `hole_outside`.
    #[error("triangulation failed: {reason}")]
    Triangulation {
        /// Fixed identifier of the failure.
        reason: &'static str,
    },
}
