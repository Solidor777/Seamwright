// SPDX-License-Identifier: GPL-3.0-only
//! Cubic Bezier curves.

use crate::aabb::Aabb;
use crate::curve_trait::{ParamCurve, clamp_param};
use crate::error::GeomError;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec2;

/// Smallest derivative length, in millimetres per unit of parameter, that still gives a
/// direction.
const MIN_DERIVATIVE: f64 = 1e-12;

/// The roots strictly inside `(0, 1)` of `c0 + c1 t + c2 t^2`.
///
/// Algorithm: the numerically stable quadratic formula (Press et al. 1992, Numerical Recipes,
/// the quadratic-formula discussion) that avoids cancellation between `c1` and the square root.
/// A leading coefficient that is negligible against the others is treated as zero, which gives
/// the linear root.
pub(crate) fn roots_in_open_unit(c0: f64, c1: f64, c2: f64) -> Vec<f64> {
    let scale = c0.abs().max(c1.abs()).max(c2.abs());
    if scale == 0.0 || !scale.is_finite() {
        return Vec::new();
    }
    let eps = 1e-12 * scale;
    let mut roots = Vec::new();
    if c2.abs() <= eps {
        if c1.abs() > eps {
            roots.push(-c0 / c1);
        }
    } else {
        let disc = c1 * c1 - 4.0 * c2 * c0;
        if disc >= 0.0 {
            let q = -0.5 * (c1 + c1.signum() * disc.sqrt());
            roots.push(q / c2);
            if q != 0.0 {
                roots.push(c0 / q);
            }
        }
    }
    roots.retain(|r| *r > 0.0 && *r < 1.0);
    roots
}

/// A cubic Bezier curve with four control points, in millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{CubicBez, ParamCurve};
///
/// let c = CubicBez::new(dvec2(0.0, 0.0), dvec2(0.0, 100.0), dvec2(100.0, 100.0), dvec2(100.0, 0.0))
///     .unwrap();
/// assert_eq!(c.eval(0.5), dvec2(50.0, 75.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBez {
    /// Start point, in millimetres.
    pub p0: DVec2,
    /// First control point, in millimetres.
    pub p1: DVec2,
    /// Second control point, in millimetres.
    pub p2: DVec2,
    /// End point, in millimetres.
    pub p3: DVec2,
}

impl CubicBez {
    /// Builds a cubic.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite coordinate, and
    /// `GeomError::Degenerate { what: "coincident_points" }` when all four points lie within
    /// `LENGTH_TOLERANCE` of each other.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, dvec2};
    /// use seamwright_geom::{CubicBez, GeomError};
    ///
    /// assert!(CubicBez::new(DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::ONE).is_ok());
    /// assert_eq!(
    ///     CubicBez::new(DVec2::ONE, DVec2::ONE, DVec2::ONE, DVec2::ONE),
    ///     Err(GeomError::Degenerate { what: "coincident_points" })
    /// );
    /// assert_eq!(
    ///     CubicBez::new(DVec2::ZERO, DVec2::X, dvec2(f64::NAN, 0.0), DVec2::Y),
    ///     Err(GeomError::NonFinite)
    /// );
    /// ```
    pub fn new(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2) -> Result<CubicBez, GeomError> {
        if !(p0.is_finite() && p1.is_finite() && p2.is_finite() && p3.is_finite()) {
            return Err(GeomError::NonFinite);
        }
        let spread = p0.distance(p1).max(p0.distance(p2)).max(p0.distance(p3));
        if spread < LENGTH_TOLERANCE {
            return Err(GeomError::Degenerate {
                what: "coincident_points",
            });
        }
        Ok(CubicBez { p0, p1, p2, p3 })
    }

    /// The coefficients `[q0, q1, q2]` of the derivative divided by 3 in the power basis,
    /// `q0 + q1 t + q2 t^2`, in millimetres.
    fn derivative_power_coefficients(&self) -> [DVec2; 3] {
        let a = self.p1 - self.p0;
        let b = self.p2 - self.p1;
        let c = self.p3 - self.p2;
        [a, 2.0 * (b - a), a - 2.0 * b + c]
    }
}

impl ParamCurve for CubicBez {
    fn eval(&self, t: f64) -> DVec2 {
        let t = clamp_param(t);
        let u = 1.0 - t;
        u * u * u * self.p0
            + 3.0 * u * u * t * self.p1
            + 3.0 * u * t * t * self.p2
            + t * t * t * self.p3
    }

    fn deriv(&self, t: f64) -> DVec2 {
        let t = clamp_param(t);
        let u = 1.0 - t;
        3.0 * (u * u * (self.p1 - self.p0)
            + 2.0 * u * t * (self.p2 - self.p1)
            + t * t * (self.p3 - self.p2))
    }

    /// At `t = 0` or `t = 1` with a control point collapsed onto the end point, the direction
    /// is taken towards the next control point that is distinct from that end.
    fn tangent(&self, t: f64) -> Option<DVec2> {
        let t = clamp_param(t);
        let d = self.deriv(t);
        let len = d.length();
        if len.is_finite() && len >= MIN_DERIVATIVE {
            return Some(d / len);
        }
        let candidates = if t == 0.0 {
            [self.p1 - self.p0, self.p2 - self.p0, self.p3 - self.p0]
        } else if t == 1.0 {
            [self.p3 - self.p2, self.p3 - self.p1, self.p3 - self.p0]
        } else {
            return None;
        };
        candidates
            .into_iter()
            .find(|v| v.length() >= LENGTH_TOLERANCE)
            .map(|v| v.normalize())
    }

    /// De Casteljau subdivision (Farin 2002, Curves and Surfaces for CAGD).
    fn split(&self, t: f64) -> (Self, Self) {
        let t = clamp_param(t);
        let a = self.p0.lerp(self.p1, t);
        let b = self.p1.lerp(self.p2, t);
        let c = self.p2.lerp(self.p3, t);
        let d = a.lerp(b, t);
        let e = b.lerp(c, t);
        let f = d.lerp(e, t);
        (
            CubicBez {
                p0: self.p0,
                p1: a,
                p2: d,
                p3: f,
            },
            CubicBez {
                p0: f,
                p1: e,
                p2: c,
                p3: self.p3,
            },
        )
    }

    fn reversed(&self) -> Self {
        CubicBez {
            p0: self.p3,
            p1: self.p2,
            p2: self.p1,
            p3: self.p0,
        }
    }

    /// Algorithm: the box of the end points extended by the curve at every root in `(0, 1)` of
    /// each derivative component, which is quadratic in `t`.
    fn bounds(&self) -> Aabb {
        let mut bx = Aabb {
            min: self.p0.min(self.p3),
            max: self.p0.max(self.p3),
        };
        let [q0, q1, q2] = self.derivative_power_coefficients();
        let roots = roots_in_open_unit(q0.x, q1.x, q2.x)
            .into_iter()
            .chain(roots_in_open_unit(q0.y, q1.y, q2.y));
        for t in roots {
            bx = bx.include(self.eval(t));
        }
        bx
    }
}

#[cfg(test)]
mod tests;
