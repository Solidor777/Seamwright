// SPDX-License-Identifier: GPL-3.0-only
//! Canvas navigation maths: how a wheel turn and a pointer near an edge move a view.
//!
//! These are pure functions of input values. The view applies their results to its
//! `Viewport`.

pub(super) use egui::MouseWheelUnit as WheelUnit;
use egui::{Pos2, Rect, Vec2};

#[cfg(test)]
mod tests;

/// The zoom of a view that shows lengths at their true size on a display of 96 pixels per inch,
/// in points per millimetre: 96 / 25.4.
pub(crate) const ACTUAL_ZOOM: f64 = 96.0 / 25.4;

/// The factor one step of the zoom-in command multiplies the zoom by; the zoom-out command
/// divides by it.
pub(super) const ZOOM_STEP: f64 = 1.25;

/// The factor of one wheel notch (one line unit).
const WHEEL_NOTCH_FACTOR: f64 = 1.2;

/// The exponent rate of a smooth wheel, in factors of e per point scrolled.
const WHEEL_POINT_RATE: f64 = 0.0025;

/// How many notches a page unit counts for.
const WHEEL_PAGE_NOTCHES: f64 = 3.0;

/// How many points one line unit scrolls a panning wheel. This is the toolkit's own default
/// line speed, so a panning canvas scrolls as fast as any other scrolling area.
const WHEEL_LINE_POINTS: f32 = 40.0;

/// The width in points of the band along each canvas edge in which a drag pans the view.
pub(super) const AUTOPAN_BAND: f32 = 24.0;

/// The panning speed in points per frame for each point the pointer is inside the band.
const AUTOPAN_GAIN: f32 = 0.5;

/// The factor a wheel turn of `amount` units of `unit` multiplies the zoom by.
///
/// A line unit is a notch and gives `1.2^amount`; a point unit is a smooth scroll and gives
/// `exp(amount * 0.0025)`; a page unit counts as three notches. A positive amount zooms in.
pub(crate) fn wheel_factor(unit: WheelUnit, amount: f64) -> f64 {
    match unit {
        WheelUnit::Line => WHEEL_NOTCH_FACTOR.powf(amount),
        WheelUnit::Point => (amount * WHEEL_POINT_RATE).exp(),
        WheelUnit::Page => WHEEL_NOTCH_FACTOR.powf(amount * WHEEL_PAGE_NOTCHES),
    }
}

/// How far a wheel turn of `delta` units of `unit` moves the content when the wheel pans, in
/// points. A page unit is `page_height` points.
pub(super) fn wheel_pan(unit: WheelUnit, delta: Vec2, page_height: f32) -> Vec2 {
    match unit {
        WheelUnit::Point => delta,
        WheelUnit::Line => delta * WHEEL_LINE_POINTS,
        WheelUnit::Page => delta * page_height,
    }
}

/// How far the content moves this frame, in points, while a drag at `pos` is held in `rect`.
///
/// The content moves away from an edge the pointer is within `AUTOPAN_BAND` points of, so the
/// view travels toward that edge: `(24 - d) * 0.5` points for a pointer `d` points from the edge,
/// with `d` held between 0 and the band width. The result is the delta of
/// `Viewport::pan_pixels`: positive x moves the content right and positive y moves it down.
pub(super) fn autopan_delta(rect: Rect, pos: Pos2) -> Vec2 {
    let push = |distance: f32| (AUTOPAN_BAND - distance.clamp(0.0, AUTOPAN_BAND)) * AUTOPAN_GAIN;
    Vec2::new(
        push(pos.x - rect.min.x) - push(rect.max.x - pos.x),
        push(pos.y - rect.min.y) - push(rect.max.y - pos.y),
    )
}
