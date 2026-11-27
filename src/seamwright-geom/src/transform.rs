// SPDX-License-Identifier: GPL-3.0-only
//! Affine transforms about a chosen pivot or axis.

use crate::error::GeomError;
use glam::{DAffine2, DMat2, DVec2};

/// Smallest direction length that still defines an axis.
const MIN_DIRECTION: f64 = 1e-12;

/// Conjugates `linear` by a translation so that `pivot` stays fixed.
fn about(pivot: DVec2, linear: DMat2) -> DAffine2 {
    DAffine2::from_translation(pivot)
        * DAffine2::from_mat2(linear)
        * DAffine2::from_translation(-pivot)
}

/// A counter-clockwise rotation of `angle` radians about `pivot`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::rotation_about;
///
/// let r = rotation_about(dvec2(1.0, 0.0), std::f64::consts::FRAC_PI_2);
/// let p = r.transform_point2(dvec2(2.0, 0.0));
/// assert!((p - dvec2(1.0, 1.0)).length() < 1e-12);
/// ```
pub fn rotation_about(pivot: DVec2, angle: f64) -> DAffine2 {
    about(pivot, DMat2::from_angle(angle))
}

/// A scaling by `sx` along x and `sy` along y, leaving `pivot` fixed.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::scale_about;
///
/// let s = scale_about(dvec2(1.0, 1.0), 2.0, 2.0);
/// assert_eq!(s.transform_point2(dvec2(2.0, 2.0)), dvec2(3.0, 3.0));
/// ```
pub fn scale_about(pivot: DVec2, sx: f64, sy: f64) -> DAffine2 {
    about(pivot, DMat2::from_diagonal(DVec2::new(sx, sy)))
}

/// The reflection across the line through `origin` along `direction`.
///
/// Algorithm: the linear part is the Householder reflection `2 d d^T - I` for the unit
/// direction `d`, conjugated by a translation so that the line stays fixed.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite input, and
/// `GeomError::Degenerate { what: "zero_length" }` for a direction shorter than 1e-12.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::reflection_across;
///
/// let m = reflection_across(dvec2(0.0, 0.0), dvec2(0.0, 1.0)).unwrap();
/// assert_eq!(m.transform_point2(dvec2(5.0, 7.0)), dvec2(-5.0, 7.0));
/// ```
pub fn reflection_across(origin: DVec2, direction: DVec2) -> Result<DAffine2, GeomError> {
    if !(origin.is_finite() && direction.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    let len = direction.length();
    if len < MIN_DIRECTION {
        return Err(GeomError::Degenerate {
            what: "zero_length",
        });
    }
    let d = direction / len;
    let linear = DMat2::from_cols(
        DVec2::new(2.0 * d.x * d.x - 1.0, 2.0 * d.x * d.y),
        DVec2::new(2.0 * d.x * d.y, 2.0 * d.y * d.y - 1.0),
    );
    Ok(about(origin, linear))
}

#[cfg(test)]
mod tests;
