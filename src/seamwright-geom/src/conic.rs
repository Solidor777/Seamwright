// SPDX-License-Identifier: GPL-3.0-only
//! Rational quadratic Bezier curves (conics) and ellipses.

use crate::aabb::Aabb;
use crate::cubic::roots_in_open_unit;
use crate::curve_trait::{ParamCurve, clamp_param};
use crate::error::GeomError;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec2;
use std::f64::consts::FRAC_1_SQRT_2;

/// A rational quadratic Bezier curve: control points `p0`, `p1`, `p2` in millimetres, weight 1
/// at both ends and weight `w` at `p1`. With `w < 1` the curve is an ellipse arc, with `w = 1` a
/// parabola and with `w > 1` a hyperbola arc; a circular arc of sweep `2a` has `w = cos a`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Conic, ParamCurve};
///
/// let w = std::f64::consts::FRAC_1_SQRT_2;
/// let quarter = Conic::new(dvec2(1.0, 0.0), dvec2(1.0, 1.0), dvec2(0.0, 1.0), w).unwrap();
/// assert!((quarter.eval(0.5).length() - 1.0).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conic {
    /// Start point, in millimetres.
    pub p0: DVec2,
    /// Middle control point, in millimetres.
    pub p1: DVec2,
    /// End point, in millimetres.
    pub p2: DVec2,
    /// Weight of the middle control point; the end weights are 1. Positive and finite.
    pub w: f64,
}

impl Conic {
    /// Builds a conic.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite point, and
    /// `GeomError::InvalidParameter { what: "weight" }` when `w` is not positive or not finite.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_geom::{Conic, GeomError};
    ///
    /// assert!(Conic::new(DVec2::ZERO, DVec2::X, DVec2::Y, 0.5).is_ok());
    /// assert_eq!(
    ///     Conic::new(DVec2::ZERO, DVec2::X, DVec2::Y, 0.0),
    ///     Err(GeomError::InvalidParameter { what: "weight" })
    /// );
    /// ```
    pub fn new(p0: DVec2, p1: DVec2, p2: DVec2, w: f64) -> Result<Conic, GeomError> {
        if !(p0.is_finite() && p1.is_finite() && p2.is_finite()) {
            return Err(GeomError::NonFinite);
        }
        if !(w.is_finite() && w > 0.0) {
            return Err(GeomError::InvalidParameter { what: "weight" });
        }
        Ok(Conic { p0, p1, p2, w })
    }

    /// The numerator `N(t)` (millimetres) and denominator `D(t)` (unitless) of the rational
    /// form at `t`, which the caller has already clamped.
    fn numerator_denominator(&self, t: f64) -> (DVec2, f64) {
        let u = 1.0 - t;
        let b0 = u * u;
        let b1 = 2.0 * u * t * self.w;
        let b2 = t * t;
        (b0 * self.p0 + b1 * self.p1 + b2 * self.p2, b0 + b1 + b2)
    }
}

impl ParamCurve for Conic {
    fn eval(&self, t: f64) -> DVec2 {
        let (n, d) = self.numerator_denominator(clamp_param(t));
        n / d
    }

    /// Quotient rule on the rational form: `(N' D - N D') / D^2`.
    fn deriv(&self, t: f64) -> DVec2 {
        let t = clamp_param(t);
        let u = 1.0 - t;
        let (n, d) = self.numerator_denominator(t);
        let dn = -2.0 * u * self.p0 + 2.0 * self.w * (1.0 - 2.0 * t) * self.p1 + 2.0 * t * self.p2;
        let dd = -2.0 * u + 2.0 * self.w * (1.0 - 2.0 * t) + 2.0 * t;
        (dn * d - n * dd) / (d * d)
    }

    /// Algorithm: rational de Casteljau in homogeneous coordinates (Farin 2002, Curves and
    /// Surfaces for CAGD). Each half is then reparametrised so its end weights are 1: a conic
    /// with weights `(a, b, c)` has the same shape as one with weights `(1, b / sqrt(a c), 1)`.
    /// The halves keep the original shape but not its parametrisation.
    fn split(&self, t: f64) -> (Self, Self) {
        let t = clamp_param(t);
        let h0 = (self.p0, 1.0);
        let h1 = (self.w * self.p1, self.w);
        let h2 = (self.p2, 1.0);
        let lerp = |a: (DVec2, f64), b: (DVec2, f64)| (a.0.lerp(b.0, t), a.1 + (b.1 - a.1) * t);
        let q0 = lerp(h0, h1);
        let q1 = lerp(h1, h2);
        let r = lerp(q0, q1);
        let first = Conic {
            p0: self.p0,
            p1: q0.0 / q0.1,
            p2: r.0 / r.1,
            w: q0.1 / r.1.sqrt(),
        };
        let second = Conic {
            p0: r.0 / r.1,
            p1: q1.0 / q1.1,
            p2: self.p2,
            w: q1.1 / r.1.sqrt(),
        };
        (first, second)
    }

    fn reversed(&self) -> Self {
        Conic {
            p0: self.p2,
            p2: self.p0,
            ..*self
        }
    }

    /// Algorithm: the box of the end points extended by the curve at every root in `(0, 1)` of
    /// each component of `N' D - N D'`, the numerator of the derivative of the rational form.
    /// In the power basis `N = a0 + a1 t + a2 t^2` and `D = d0 + d1 t + d2 t^2` the cubic terms
    /// cancel, leaving `(a1 d0 - a0 d1) + 2 (a2 d0 - a0 d2) t + (a2 d1 - a1 d2) t^2`.
    fn bounds(&self) -> Aabb {
        let mut bx = Aabb {
            min: self.p0.min(self.p2),
            max: self.p0.max(self.p2),
        };
        let a0 = self.p0;
        let a1 = -2.0 * self.p0 + 2.0 * self.w * self.p1;
        let a2 = self.p0 - 2.0 * self.w * self.p1 + self.p2;
        let (d0, d1, d2) = (1.0, 2.0 * self.w - 2.0, 2.0 - 2.0 * self.w);
        let c0 = a1 * d0 - a0 * d1;
        let c1 = 2.0 * (a2 * d0 - a0 * d2);
        let c2 = a2 * d1 - a1 * d2;
        let roots = roots_in_open_unit(c0.x, c1.x, c2.x)
            .into_iter()
            .chain(roots_in_open_unit(c0.y, c1.y, c2.y));
        for t in roots {
            bx = bx.include(self.eval(t));
        }
        bx
    }
}

/// The four conics of an ellipse, counter-clockwise, starting at
/// `centre + R(rotation)·(rx, 0)`. Each is a quarter with weight `√2/2`.
///
/// Algorithm: the unit circle's four quarter conics (Piegl and Tiller 1997, The NURBS Book)
/// mapped by the scale `(rx, ry)`, then the rotation, then the translation; an affine map keeps
/// the weights and the exactness.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite input, and
/// `GeomError::Degenerate { what: "zero_size" }` when `rx` or `ry` is below
/// `LENGTH_TOLERANCE`.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_geom::{ParamCurve, ellipse};
///
/// let quarters = ellipse(DVec2::ZERO, 100.0, 50.0, 0.0).unwrap();
/// assert!((quarters[0].p0 - dvec2(100.0, 0.0)).length() < 1e-12);
/// assert!((quarters[0].p2 - dvec2(0.0, 50.0)).length() < 1e-12);
/// assert_eq!(quarters[1].start(), quarters[0].end());
/// ```
pub fn ellipse(centre: DVec2, rx: f64, ry: f64, rotation: f64) -> Result<[Conic; 4], GeomError> {
    if !(centre.is_finite() && rx.is_finite() && ry.is_finite() && rotation.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    if rx < LENGTH_TOLERANCE || ry < LENGTH_TOLERANCE {
        return Err(GeomError::Degenerate { what: "zero_size" });
    }
    let map = glam::DAffine2::from_scale_angle_translation(DVec2::new(rx, ry), rotation, centre);
    let quarter = |p0: DVec2, p1: DVec2, p2: DVec2| Conic {
        p0: map.transform_point2(p0),
        p1: map.transform_point2(p1),
        p2: map.transform_point2(p2),
        w: FRAC_1_SQRT_2,
    };
    Ok([
        quarter(DVec2::X, DVec2::new(1.0, 1.0), DVec2::Y),
        quarter(DVec2::Y, DVec2::new(-1.0, 1.0), DVec2::NEG_X),
        quarter(DVec2::NEG_X, DVec2::new(-1.0, -1.0), DVec2::NEG_Y),
        quarter(DVec2::NEG_Y, DVec2::new(1.0, -1.0), DVec2::X),
    ])
}

#[cfg(test)]
mod tests;
