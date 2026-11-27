// SPDX-License-Identifier: GPL-3.0-only
//! Straight line segments.

use crate::aabb::Aabb;
use crate::curve_trait::{ParamCurve, clamp_param};
use crate::error::GeomError;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec2;

/// A straight segment between two points, in millimetres. The ends are at least
/// `LENGTH_TOLERANCE` apart when built through `LineSeg::new`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::LineSeg;
///
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(3.0, 4.0)).unwrap();
/// assert_eq!(line.length(), 5.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSeg {
    /// Start point, in millimetres.
    pub p0: DVec2,
    /// End point, in millimetres.
    pub p1: DVec2,
}

impl LineSeg {
    /// Builds a segment.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite coordinate, and
    /// `GeomError::Degenerate { what: "zero_length" }` when the ends are closer than
    /// `LENGTH_TOLERANCE`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{GeomError, LineSeg};
    ///
    /// assert!(LineSeg::new(dvec2(0.0, 0.0), dvec2(1.0, 0.0)).is_ok());
    /// assert_eq!(
    ///     LineSeg::new(dvec2(f64::NAN, 0.0), dvec2(1.0, 0.0)),
    ///     Err(GeomError::NonFinite)
    /// );
    /// ```
    pub fn new(p0: DVec2, p1: DVec2) -> Result<LineSeg, GeomError> {
        if !(p0.is_finite() && p1.is_finite()) {
            return Err(GeomError::NonFinite);
        }
        if p0.distance(p1) < LENGTH_TOLERANCE {
            return Err(GeomError::Degenerate {
                what: "zero_length",
            });
        }
        Ok(LineSeg { p0, p1 })
    }

    /// The distance between the ends, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::LineSeg;
    ///
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(0.0, 12.0)).unwrap();
    /// assert_eq!(line.length(), 12.0);
    /// ```
    pub fn length(&self) -> f64 {
        self.p0.distance(self.p1)
    }
}

impl ParamCurve for LineSeg {
    fn eval(&self, t: f64) -> DVec2 {
        self.p0.lerp(self.p1, clamp_param(t))
    }

    fn deriv(&self, _t: f64) -> DVec2 {
        self.p1 - self.p0
    }

    fn split(&self, t: f64) -> (Self, Self) {
        let mid = self.eval(t);
        (
            LineSeg {
                p0: self.p0,
                p1: mid,
            },
            LineSeg {
                p0: mid,
                p1: self.p1,
            },
        )
    }

    fn reversed(&self) -> Self {
        LineSeg {
            p0: self.p1,
            p1: self.p0,
        }
    }

    fn bounds(&self) -> Aabb {
        Aabb {
            min: self.p0.min(self.p1),
            max: self.p0.max(self.p1),
        }
    }
}

#[cfg(test)]
mod tests;
