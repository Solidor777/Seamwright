// SPDX-License-Identifier: GPL-3.0-only
//! The curve kinds a path is made of, with exact length and closest-point queries.

use crate::aabb::Aabb;
use crate::conic::Conic;
use crate::cubic::CubicBez;
use crate::curve_trait::{ParamCurve, clamp_param};
use crate::error::GeomError;
use crate::line::LineSeg;
use crate::quadrature::integrate;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::{DAffine2, DVec2};

/// Absolute tolerance of the speed integral behind every length, in millimetres.
const LENGTH_INTEGRAL_TOLERANCE: f64 = 1e-9;

/// Residual, in millimetres, at which `Curve::t_at_length` stops.
const LENGTH_SOLVE_TOLERANCE: f64 = 1e-9;

/// Iteration cap of `Curve::t_at_length`.
const LENGTH_SOLVE_ITERATIONS: usize = 100;

/// Number of equal parameter intervals whose end points seed the closest-point search.
const CLOSEST_SEEDS: usize = 16;

/// Newton iterations per seed in the closest-point search.
const CLOSEST_ITERATIONS: usize = 20;

/// Parameter half-width of the finite difference that approximates the second derivative in the
/// closest-point search.
const SECOND_DERIVATIVE_STEP: f64 = 1e-5;

/// The point of a curve nearest to a query point.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg};
///
/// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
/// let n = line.closest(dvec2(4.0, 3.0));
/// assert_eq!(n.point, dvec2(4.0, 0.0));
/// assert_eq!(n.distance, 3.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// Parameter of the nearest point, in `[0, 1]`.
    pub t: f64,
    /// The nearest point, in millimetres.
    pub point: DVec2,
    /// Distance from the query point to `point`, in millimetres.
    pub distance: f64,
}

/// One piece of a path: a line, a conic or a cubic.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg};
///
/// let c = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(3.0, 4.0)).unwrap());
/// assert_eq!(c.length(), 5.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// A straight segment.
    Line(LineSeg),
    /// A rational quadratic Bezier curve.
    Conic(Conic),
    /// A cubic Bezier curve.
    Cubic(CubicBez),
}

impl Curve {
    /// The arc length of the whole curve, in millimetres.
    ///
    /// Algorithm: adaptive Gauss-Legendre quadrature of the speed `|B'(t)|` to 1e-9 mm; a line
    /// is exact.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{CubicBez, Curve};
    ///
    /// let c = Curve::Cubic(
    ///     CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0))
    ///         .unwrap(),
    /// );
    /// assert!((c.length() - 200.0).abs() < 1e-6);
    /// ```
    pub fn length(&self) -> f64 {
        self.length_between(0.0, 1.0)
    }

    /// The arc length between parameters `t0` and `t1` (both clamped to `[0, 1]`, in either
    /// order), in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg};
    ///
    /// let c = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// assert!((c.length_between(0.25, 0.75) - 5.0).abs() < 1e-12);
    /// ```
    pub fn length_between(&self, t0: f64, t1: f64) -> f64 {
        let (lo, hi) = (clamp_param(t0.min(t1)), clamp_param(t0.max(t1)));
        if let Curve::Line(line) = self {
            return line.length() * (hi - lo);
        }
        integrate(
            |t| self.deriv(t).length(),
            lo,
            hi,
            LENGTH_INTEGRAL_TOLERANCE,
        )
    }

    /// The parameter at arc length `s` from the start.
    ///
    /// Algorithm: safeguarded Newton iteration (`rtsafe`, Press et al. 1992, Numerical Recipes)
    /// on `f(t) = length_between(0, t) - s` with `f'(t) = |B'(t)|`, bracketed by `[0, 1]`; a
    /// step that leaves the bracket or meets a vanishing speed is replaced by bisection. It stops
    /// when `|f|` is below 1e-9 mm or the bracket is as narrow as machine precision.
    ///
    /// # Errors
    ///
    /// `GeomError::OutOfRange { what: "length" }` when `s` is negative, not a number, or more
    /// than the length plus `LENGTH_TOLERANCE`, and `GeomError::NoConvergence` after 100
    /// iterations.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, ParamCurve};
    ///
    /// let c = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let t = c.t_at_length(2.5).unwrap();
    /// assert!((c.eval(t).x - 2.5).abs() < 1e-9);
    /// ```
    pub fn t_at_length(&self, s: f64) -> Result<f64, GeomError> {
        let total = self.length();
        if s.is_nan() || s < 0.0 || s > total + LENGTH_TOLERANCE {
            return Err(GeomError::OutOfRange { what: "length" });
        }
        let s = s.min(total);
        if s == 0.0 {
            return Ok(0.0);
        }
        if s == total {
            return Ok(1.0);
        }
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        let mut t = s / total;
        for _ in 0..LENGTH_SOLVE_ITERATIONS {
            let f = self.length_between(0.0, t) - s;
            if f.abs() < LENGTH_SOLVE_TOLERANCE {
                return Ok(t);
            }
            if f < 0.0 {
                lo = t;
            } else {
                hi = t;
            }
            if hi - lo <= f64::EPSILON {
                return Ok(t);
            }
            let speed = self.deriv(t).length();
            let newton = t - f / speed;
            t = if speed > 0.0 && newton > lo && newton < hi {
                newton
            } else {
                0.5 * (lo + hi)
            };
        }
        Err(GeomError::NoConvergence)
    }

    /// The point of the curve nearest to `p`.
    ///
    /// Algorithm: a line uses the exact projection. Other curves seed at `t = k/16` for
    /// `k = 0..=16`, run Newton iteration on `(B(t) - p)·B'(t) = 0` from each seed, clamped to
    /// `[0, 1]`, and keep the nearest result. The second derivative comes from a central
    /// difference of `B'`; where it is not positive the step uses `|B'|^2` (Gauss-Newton).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{CubicBez, Curve};
    ///
    /// let c = Curve::Cubic(
    ///     CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0))
    ///         .unwrap(),
    /// );
    /// let n = c.closest(dvec2(50.0, 100.0));
    /// assert!((n.distance - 25.0).abs() < 1e-9);
    /// ```
    pub fn closest(&self, p: DVec2) -> Nearest {
        let nearest_at = |t: f64| {
            let point = self.eval(t);
            Nearest {
                t,
                point,
                distance: point.distance(p),
            }
        };
        if let Curve::Line(line) = self {
            let d = line.p1 - line.p0;
            return nearest_at(clamp_param((p - line.p0).dot(d) / d.length_squared()));
        }
        let mut best = nearest_at(0.0);
        for k in 0..=CLOSEST_SEEDS {
            let mut t = k as f64 / CLOSEST_SEEDS as f64;
            for _ in 0..CLOSEST_ITERATIONS {
                let d1 = self.deriv(t);
                let off = self.eval(t) - p;
                let lo = (t - SECOND_DERIVATIVE_STEP).max(0.0);
                let hi = (t + SECOND_DERIVATIVE_STEP).min(1.0);
                let d2 = (self.deriv(hi) - self.deriv(lo)) / (hi - lo);
                let slope = d1.length_squared() + off.dot(d2);
                let slope = if slope > 0.0 {
                    slope
                } else {
                    d1.length_squared()
                };
                if slope <= 0.0 {
                    break;
                }
                let next = clamp_param(t - off.dot(d1) / slope);
                if next == t {
                    break;
                }
                t = next;
            }
            let candidate = nearest_at(t);
            if candidate.distance < best.distance {
                best = candidate;
            }
        }
        best
    }

    /// The curve with every control point mapped by `m`. An affine map keeps a conic's weight
    /// and exactness. The result is not revalidated, so a singular map can collapse it.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DAffine2, dvec2};
    /// use seamwright_geom::{Curve, LineSeg, ParamCurve};
    ///
    /// let c = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(1.0, 1.0)).unwrap());
    /// let moved = c.transformed(&DAffine2::from_translation(dvec2(5.0, 0.0)));
    /// assert_eq!(moved.start(), dvec2(5.0, 0.0));
    /// ```
    pub fn transformed(&self, m: &DAffine2) -> Curve {
        match self {
            Curve::Line(c) => Curve::Line(LineSeg {
                p0: m.transform_point2(c.p0),
                p1: m.transform_point2(c.p1),
            }),
            Curve::Conic(c) => Curve::Conic(Conic {
                p0: m.transform_point2(c.p0),
                p1: m.transform_point2(c.p1),
                p2: m.transform_point2(c.p2),
                w: c.w,
            }),
            Curve::Cubic(c) => Curve::Cubic(CubicBez {
                p0: m.transform_point2(c.p0),
                p1: m.transform_point2(c.p1),
                p2: m.transform_point2(c.p2),
                p3: m.transform_point2(c.p3),
            }),
        }
    }
}

impl ParamCurve for Curve {
    fn eval(&self, t: f64) -> DVec2 {
        match self {
            Curve::Line(c) => c.eval(t),
            Curve::Conic(c) => c.eval(t),
            Curve::Cubic(c) => c.eval(t),
        }
    }

    fn deriv(&self, t: f64) -> DVec2 {
        match self {
            Curve::Line(c) => c.deriv(t),
            Curve::Conic(c) => c.deriv(t),
            Curve::Cubic(c) => c.deriv(t),
        }
    }

    fn tangent(&self, t: f64) -> Option<DVec2> {
        match self {
            Curve::Line(c) => c.tangent(t),
            Curve::Conic(c) => c.tangent(t),
            Curve::Cubic(c) => c.tangent(t),
        }
    }

    fn split(&self, t: f64) -> (Self, Self) {
        match self {
            Curve::Line(c) => {
                let (a, b) = c.split(t);
                (Curve::Line(a), Curve::Line(b))
            }
            Curve::Conic(c) => {
                let (a, b) = c.split(t);
                (Curve::Conic(a), Curve::Conic(b))
            }
            Curve::Cubic(c) => {
                let (a, b) = c.split(t);
                (Curve::Cubic(a), Curve::Cubic(b))
            }
        }
    }

    fn reversed(&self) -> Self {
        match self {
            Curve::Line(c) => Curve::Line(c.reversed()),
            Curve::Conic(c) => Curve::Conic(c.reversed()),
            Curve::Cubic(c) => Curve::Cubic(c.reversed()),
        }
    }

    fn bounds(&self) -> Aabb {
        match self {
            Curve::Line(c) => c.bounds(),
            Curve::Conic(c) => c.bounds(),
            Curve::Cubic(c) => c.bounds(),
        }
    }
}

#[cfg(test)]
mod tests;
