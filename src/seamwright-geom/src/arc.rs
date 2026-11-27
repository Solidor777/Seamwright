// SPDX-License-Identifier: GPL-3.0-only
//! Circular arcs.

use crate::aabb::Aabb;
use crate::conic::Conic;
use crate::curve_trait::{ParamCurve, clamp_param};
use crate::error::GeomError;
use crate::tolerance::{ANGLE_TOLERANCE, LENGTH_TOLERANCE};
use glam::DVec2;
use std::f64::consts::{FRAC_PI_2, TAU};

/// A circular arc. A positive `sweep` runs counter-clockwise from `start_angle`.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_geom::CircleArc;
///
/// let arc = CircleArc::new(DVec2::ZERO, 10.0, 0.0, std::f64::consts::PI).unwrap();
/// assert!((arc.length() - 10.0 * std::f64::consts::PI).abs() < 1e-9);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleArc {
    /// Centre of the circle, in millimetres.
    pub centre: DVec2,
    /// Radius, in millimetres.
    pub radius: f64,
    /// Angle of the start point, in radians counter-clockwise from the +x axis.
    pub start_angle: f64,
    /// Signed angle swept from the start, in radians; positive is counter-clockwise.
    pub sweep: f64,
}

impl CircleArc {
    /// Builds an arc.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite input,
    /// `GeomError::Degenerate { what: "zero_size" }` for a radius below `LENGTH_TOLERANCE`, and
    /// `GeomError::Degenerate { what: "zero_length" }` when `|sweep|` is below
    /// `ANGLE_TOLERANCE`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_geom::{CircleArc, GeomError};
    ///
    /// assert!(CircleArc::new(DVec2::ZERO, 5.0, 0.0, 1.0).is_ok());
    /// assert_eq!(
    ///     CircleArc::new(DVec2::ZERO, 0.0, 0.0, 1.0),
    ///     Err(GeomError::Degenerate { what: "zero_size" })
    /// );
    /// ```
    pub fn new(
        centre: DVec2,
        radius: f64,
        start_angle: f64,
        sweep: f64,
    ) -> Result<CircleArc, GeomError> {
        if !(centre.is_finite()
            && radius.is_finite()
            && start_angle.is_finite()
            && sweep.is_finite())
        {
            return Err(GeomError::NonFinite);
        }
        if radius < LENGTH_TOLERANCE {
            return Err(GeomError::Degenerate { what: "zero_size" });
        }
        if sweep.abs() < ANGLE_TOLERANCE {
            return Err(GeomError::Degenerate {
                what: "zero_length",
            });
        }
        Ok(CircleArc {
            centre,
            radius,
            start_angle,
            sweep,
        })
    }

    /// The arc that runs from `a` through `b` to `c`.
    ///
    /// Algorithm: the centre is the intersection of the perpendicular bisectors of `ab` and
    /// `ac`, solved with Cramer's rule relative to `a` so the result stays precise far from the
    /// origin. The sweep is counter-clockwise when `(b - a) x (c - b)` is positive.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite point,
    /// `GeomError::Degenerate { what: "coincident_points" }` when two points are closer than
    /// `LENGTH_TOLERANCE`, and `GeomError::Degenerate { what: "collinear_points" }` when `b`
    /// is within `LENGTH_TOLERANCE` of the line through `a` and `c`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::CircleArc;
    ///
    /// let arc =
    ///     CircleArc::from_three_points(dvec2(10.0, 0.0), dvec2(0.0, 10.0), dvec2(-10.0, 0.0))
    ///         .unwrap();
    /// assert!((arc.radius - 10.0).abs() < 1e-9);
    /// assert!(arc.sweep > 0.0);
    /// ```
    pub fn from_three_points(a: DVec2, b: DVec2, c: DVec2) -> Result<CircleArc, GeomError> {
        if !(a.is_finite() && b.is_finite() && c.is_finite()) {
            return Err(GeomError::NonFinite);
        }
        if a.distance(b) < LENGTH_TOLERANCE
            || b.distance(c) < LENGTH_TOLERANCE
            || a.distance(c) < LENGTH_TOLERANCE
        {
            return Err(GeomError::Degenerate {
                what: "coincident_points",
            });
        }
        let u = b - a;
        let v = c - a;
        let cross_uv = u.perp_dot(v);
        // Distance from b to the line ac is |u x v| / |v|.
        if cross_uv.abs() / v.length() < LENGTH_TOLERANCE {
            return Err(GeomError::Degenerate {
                what: "collinear_points",
            });
        }
        let d = 2.0 * cross_uv;
        let (uu, vv) = (u.length_squared(), v.length_squared());
        let offset = DVec2::new((v.y * uu - u.y * vv) / d, (u.x * vv - v.x * uu) / d);
        let centre = a + offset;
        let radius = offset.length();
        let start_angle = (a - centre).to_angle();
        let end_angle = (c - centre).to_angle();
        let counter_clockwise = u.perp_dot(c - b) > 0.0;
        let sweep = if counter_clockwise {
            (end_angle - start_angle).rem_euclid(TAU)
        } else {
            -(start_angle - end_angle).rem_euclid(TAU)
        };
        CircleArc::new(centre, radius, start_angle, sweep)
    }

    /// The arc length, `radius × |sweep|`, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_geom::CircleArc;
    ///
    /// let arc = CircleArc::new(DVec2::ZERO, 2.0, 0.0, -1.5).unwrap();
    /// assert_eq!(arc.length(), 3.0);
    /// ```
    pub fn length(&self) -> f64 {
        self.radius * self.sweep.abs()
    }

    /// The arc as conics, one per quarter turn or less, in millimetres.
    ///
    /// Algorithm: the sweep is divided into `n = ceil(|sweep| / (π/2))` equal pieces; each is a
    /// conic with weight `cos(piece / 2)` whose middle control point is the intersection of the
    /// end tangents (Piegl and Tiller 1997, The NURBS Book). A conic reproduces a circular arc
    /// exactly, which a cubic cannot.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_geom::CircleArc;
    ///
    /// let arc = CircleArc::new(DVec2::ZERO, 10.0, 0.0, std::f64::consts::PI).unwrap();
    /// assert_eq!(arc.to_conics().len(), 2);
    /// ```
    pub fn to_conics(&self) -> Vec<Conic> {
        let pieces = (self.sweep.abs() / FRAC_PI_2).ceil().max(1.0);
        let piece_sweep = self.sweep / pieces;
        let half = 0.5 * piece_sweep;
        (0..pieces as usize)
            .map(|i| {
                let a0 = self.start_angle + piece_sweep * i as f64;
                Conic {
                    p0: self.point_at_angle(a0),
                    p1: self.centre + self.radius / half.cos() * DVec2::from_angle(a0 + half),
                    p2: self.point_at_angle(a0 + piece_sweep),
                    w: half.cos(),
                }
            })
            .collect()
    }

    /// The point on the circle at `angle`, in millimetres.
    fn point_at_angle(&self, angle: f64) -> DVec2 {
        self.centre + self.radius * DVec2::from_angle(angle)
    }
}

impl ParamCurve for CircleArc {
    fn eval(&self, t: f64) -> DVec2 {
        self.point_at_angle(self.start_angle + self.sweep * clamp_param(t))
    }

    fn deriv(&self, t: f64) -> DVec2 {
        let angle = self.start_angle + self.sweep * clamp_param(t);
        self.radius * self.sweep * DVec2::from_angle(angle).perp()
    }

    fn split(&self, t: f64) -> (Self, Self) {
        let t = clamp_param(t);
        let first = CircleArc {
            sweep: self.sweep * t,
            ..*self
        };
        let second = CircleArc {
            start_angle: self.start_angle + self.sweep * t,
            sweep: self.sweep * (1.0 - t),
            ..*self
        };
        (first, second)
    }

    fn reversed(&self) -> Self {
        CircleArc {
            start_angle: self.start_angle + self.sweep,
            sweep: -self.sweep,
            ..*self
        }
    }

    /// Algorithm: the box of the two end points extended by every axis extreme (angle k·π/2)
    /// inside the swept angle range; a sweep of a full turn or more includes all four.
    fn bounds(&self) -> Aabb {
        let first = self.start();
        let mut bx = Aabb {
            min: first.min(self.end()),
            max: first.max(self.end()),
        };
        let lo = self.start_angle.min(self.start_angle + self.sweep);
        let hi = self.start_angle.max(self.start_angle + self.sweep);
        let (k_lo, k_hi) = if hi - lo >= TAU {
            (0, 3)
        } else {
            (
                (lo / FRAC_PI_2).ceil() as i64,
                (hi / FRAC_PI_2).floor() as i64,
            )
        };
        for k in k_lo..=k_hi {
            bx = bx.include(self.point_at_angle(k as f64 * FRAC_PI_2));
        }
        bx
    }
}

#[cfg(test)]
mod tests;
