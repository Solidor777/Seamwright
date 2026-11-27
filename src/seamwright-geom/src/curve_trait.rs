// SPDX-License-Identifier: GPL-3.0-only
//! The parametric curve interface shared by every curve type.

use crate::aabb::Aabb;
use glam::DVec2;

/// Smallest derivative length, in millimetres per unit of parameter, that still gives a direction.
const MIN_DERIVATIVE: f64 = 1e-12;

/// Clamps a curve parameter to `[0, 1]`.
pub(crate) fn clamp_param(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

/// A curve in the pattern plane parameterised by `t` in `[0, 1]`. Every method clamps `t` to that
/// range. Points are in millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{LineSeg, ParamCurve};
///
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
/// assert_eq!(line.eval(0.5), dvec2(5.0, 0.0));
/// ```
pub trait ParamCurve {
    /// The point at parameter `t`, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    /// assert_eq!(line.eval(1.0), dvec2(10.0, 0.0));
    /// ```
    fn eval(&self, t: f64) -> DVec2;

    /// The first derivative with respect to `t`, in millimetres per unit of parameter.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    /// assert_eq!(line.deriv(0.3), dvec2(10.0, 0.0));
    /// ```
    fn deriv(&self, t: f64) -> DVec2;

    /// The unit tangent at `t`, or `None` when the derivative is shorter than 1e-12.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(0.0, 7.0)).unwrap();
    /// assert_eq!(line.tangent(0.5), Some(dvec2(0.0, 1.0)));
    /// ```
    fn tangent(&self, t: f64) -> Option<DVec2> {
        let d = self.deriv(t);
        let len = d.length();
        (len.is_finite() && len >= MIN_DERIVATIVE).then(|| d / len)
    }

    /// The point at `t = 0`, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(1.0, 2.0), dvec2(3.0, 4.0)).unwrap();
    /// assert_eq!(line.start(), dvec2(1.0, 2.0));
    /// ```
    fn start(&self) -> DVec2 {
        self.eval(0.0)
    }

    /// The point at `t = 1`, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(1.0, 2.0), dvec2(3.0, 4.0)).unwrap();
    /// assert_eq!(line.end(), dvec2(3.0, 4.0));
    /// ```
    fn end(&self) -> DVec2 {
        self.eval(1.0)
    }

    /// Splits at `t` into the part before and the part after. The first part ends where the
    /// second starts.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    /// let (a, b) = line.split(0.5);
    /// assert_eq!(a.end(), b.start());
    /// ```
    fn split(&self, t: f64) -> (Self, Self)
    where
        Self: Sized;

    /// The same curve traversed from end to start.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    /// assert_eq!(line.reversed().start(), dvec2(10.0, 0.0));
    /// ```
    fn reversed(&self) -> Self
    where
        Self: Sized;

    /// The exact axis-aligned box of the curve.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{LineSeg, ParamCurve};
    ///
    /// let line = LineSeg::new(dvec2(0.0, 5.0), dvec2(10.0, 0.0)).unwrap();
    /// assert_eq!(line.bounds().max, dvec2(10.0, 5.0));
    /// ```
    fn bounds(&self) -> Aabb;
}
