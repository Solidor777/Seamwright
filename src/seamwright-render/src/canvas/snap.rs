// SPDX-License-Identifier: GPL-3.0-only
//! Snapping and angle constraint for pointer positions on the canvas.

use glam::DVec2;

#[cfg(test)]
mod tests;

/// The point at the distance of `point` from `anchor` on the nearest direction that is a multiple
/// of `step` radians, all in millimetres. The result is `anchor` itself when `point` equals
/// `anchor`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::snap::constrain_angle;
///
/// let snapped = constrain_angle(dvec2(0.0, 0.0), dvec2(10.0, 1.0), std::f64::consts::FRAC_PI_4);
/// assert!((snapped.y).abs() < 1e-9);
/// ```
pub fn constrain_angle(anchor: DVec2, point: DVec2, step: f64) -> DVec2 {
    let offset = point - anchor;
    let length = offset.length();
    if length == 0.0 {
        return anchor;
    }
    let angle = (offset.y.atan2(offset.x) / step).round() * step;
    anchor + DVec2::from_angle(angle) * length
}
