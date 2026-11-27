// SPDX-License-Identifier: GPL-3.0-only
//! Archimedean spirals: closed-form length and a cubic Bezier chain.

use crate::cubic::CubicBez;
use crate::error::GeomError;
use glam::{DVec2, dvec2};
use std::f64::consts::{FRAC_PI_4, TAU};

/// Angle, in radians, covered by one cubic of a spiral: an eighth of a turn.
const STEP: f64 = FRAC_PI_4;

/// Slack, in radians, that keeps a turn count which is an exact multiple of the step from
/// producing one extra sliver of a cubic through rounding.
const STEP_SLACK: f64 = 1e-9;

/// Newton iteration cap of `archimedean_turns_for_length`.
const SOLVE_ITERATIONS: usize = 100;

/// Relative arc-length residual at which `archimedean_turns_for_length` stops.
const SOLVE_RELATIVE_TOLERANCE: f64 = 1e-14;

/// Arc length of the unit-speed-normalised spiral integrand: `(phi sqrt(1 + phi^2) + asinh phi) / 2`.
fn antiderivative(phi: f64) -> f64 {
    0.5 * (phi * phi.hypot(1.0) + phi.asinh())
}

/// Checks the finite and range rules shared by the spiral functions.
fn check_spiral(inner_radius: f64, pitch: f64) -> Result<(), GeomError> {
    if !(inner_radius.is_finite() && pitch.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    if pitch <= 0.0 {
        return Err(GeomError::InvalidParameter { what: "pitch" });
    }
    if inner_radius < 0.0 {
        return Err(GeomError::InvalidParameter { what: "distance" });
    }
    Ok(())
}

/// The arc length, in millimetres, of an Archimedean spiral with radius
/// `inner_radius + pitch * theta / 2 pi` over `turns` turns.
///
/// Algorithm: the closed form `F(phi1) - F(phi0)` with `b = pitch / 2 pi`, `phi = theta +
/// inner_radius / b` and `F(phi) = (b / 2)(phi sqrt(1 + phi^2) + asinh phi)`, the integral of
/// the speed `sqrt(r^2 + b^2)`. The arguments must be valid as for `archimedean_spiral`; an
/// invalid argument gives a meaningless number.
///
/// # Examples
///
/// ```
/// use seamwright_geom::archimedean_length;
///
/// let length = archimedean_length(20.0, 10.0, 3.0);
/// assert!((length - 660.4630900926562).abs() < 1e-9);
/// ```
pub fn archimedean_length(inner_radius: f64, pitch: f64, turns: f64) -> f64 {
    let b = pitch / TAU;
    let phi0 = inner_radius / b;
    let phi1 = phi0 + turns * TAU;
    b * (antiderivative(phi1) - antiderivative(phi0))
}

/// The number of turns of the spiral whose arc length is `length` millimetres.
///
/// Algorithm: Newton iteration on the closed form of `archimedean_length` in the angle
/// variable `phi`. The length is increasing and convex in `phi`, so a start above the root
/// converges monotonically; the start is one step along the initial slope.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite argument, `GeomError::InvalidParameter` with
/// `pitch` for `pitch <= 0` and with `distance` for `inner_radius < 0`,
/// `GeomError::OutOfRange { what: "length" }` for a negative `length`, and
/// `GeomError::NoConvergence` after 100 iterations.
///
/// # Examples
///
/// ```
/// use seamwright_geom::archimedean_turns_for_length;
///
/// let turns = archimedean_turns_for_length(20.0, 10.0, 660.4630900926562).unwrap();
/// assert!((turns - 3.0).abs() < 1e-9);
/// ```
pub fn archimedean_turns_for_length(
    inner_radius: f64,
    pitch: f64,
    length: f64,
) -> Result<f64, GeomError> {
    check_spiral(inner_radius, pitch)?;
    if !length.is_finite() {
        return Err(GeomError::NonFinite);
    }
    if length < 0.0 {
        return Err(GeomError::OutOfRange { what: "length" });
    }
    let b = pitch / TAU;
    let phi0 = inner_radius / b;
    let target = antiderivative(phi0) + length / b;
    let mut phi = phi0 + length / (b * phi0.hypot(1.0));
    for _ in 0..SOLVE_ITERATIONS {
        let residual = antiderivative(phi) - target;
        if residual.abs() <= SOLVE_RELATIVE_TOLERANCE * target.max(1.0) {
            return Ok((phi - phi0) / TAU);
        }
        phi -= residual / phi.hypot(1.0);
    }
    Err(GeomError::NoConvergence)
}

/// A chain of cubics approximating an Archimedean spiral, in millimetres.
///
/// The spiral starts at `centre + (inner_radius, 0)` and turns counter-clockwise unless
/// `clockwise`, with radius `inner_radius + pitch * theta / 2 pi`. There are 8 cubics per full
/// turn; the last one is shorter when the turn count is not a multiple of an eighth.
///
/// Algorithm: cubic Hermite interpolation per eighth turn. The end points and end derivatives
/// `dP/dtheta` are those of the exact spiral, giving controls `P0 + k P'(theta0)` and
/// `P3 - k P'(theta1)` (de Boor 1978, A Practical Guide to Splines, ch. 4). The factor is
/// `k = (4 / 3) tan(dtheta / 4)`, the control-length factor that puts the midpoint of a cubic
/// through the end points and end tangents of a circular arc of sweep `dtheta` on that arc
/// (Dokken et al. 1990, "Good approximation of circles by curvature-continuous Bezier curves",
/// Computer Aided Geometric Design 7). A cubic only approximates a circular arc, so the spiral
/// chain is an approximation too.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite argument, `GeomError::InvalidParameter` with
/// `pitch` for `pitch <= 0`, with `turns` for `turns <= 0` and with `distance` for
/// `inner_radius < 0`.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_geom::archimedean_spiral;
///
/// let spiral = archimedean_spiral(DVec2::ZERO, 20.0, 10.0, 3.0, false).unwrap();
/// assert_eq!(spiral.len(), 24);
/// ```
pub fn archimedean_spiral(
    centre: DVec2,
    inner_radius: f64,
    pitch: f64,
    turns: f64,
    clockwise: bool,
) -> Result<Vec<CubicBez>, GeomError> {
    if !(centre.is_finite() && turns.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    check_spiral(inner_radius, pitch)?;
    if turns <= 0.0 {
        return Err(GeomError::InvalidParameter { what: "turns" });
    }
    let b = pitch / TAU;
    let side = if clockwise { -1.0 } else { 1.0 };
    let total = turns * TAU;
    let count = (total / STEP - STEP_SLACK).ceil().max(1.0) as usize;
    let sample = |theta: f64| {
        let r = inner_radius + b * theta;
        let (s, c) = theta.sin_cos();
        let point = centre + dvec2(r * c, side * r * s);
        let derivative = dvec2(b * c - r * s, side * (b * s + r * c));
        (point, derivative)
    };
    (0..count)
        .map(|k| {
            let theta0 = k as f64 * STEP;
            let theta1 = (theta0 + STEP).min(total);
            let (p0, d0) = sample(theta0);
            let (p3, d3) = sample(theta1);
            let third = 4.0 / 3.0 * ((theta1 - theta0) / 4.0).tan();
            CubicBez::new(p0, p0 + third * d0, p3 - third * d3, p3)
        })
        .collect()
}

#[cfg(test)]
mod tests;
