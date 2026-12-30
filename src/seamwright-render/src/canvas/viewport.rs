// SPDX-License-Identifier: GPL-3.0-only
//! The mapping between pattern space (millimetres, y up) and the canvas (points, y down).

use glam::{DVec2, dvec2};
use seamwright_geom::Aabb;

#[cfg(test)]
mod tests;

/// The smallest zoom, in points per millimetre.
pub const MIN_ZOOM: f64 = 0.01;

/// The largest zoom, in points per millimetre.
pub const MAX_ZOOM: f64 = 1000.0;

/// The part of the pattern plane the canvas shows.
///
/// Screen positions are points measured from the canvas top-left corner with y down; pattern
/// positions are millimetres with y up.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::Viewport;
///
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// assert_eq!(view.to_screen(dvec2(0.0, 0.0)), dvec2(400.0, 300.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// The pattern point at the canvas centre, in millimetres.
    pub centre: DVec2,
    /// The scale in points per millimetre, within [`MIN_ZOOM`] and [`MAX_ZOOM`].
    pub zoom: f64,
    /// The canvas size in points.
    pub size: DVec2,
}

impl Viewport {
    /// A viewport of `size` points that shows the origin at its centre at a zoom of 1 point per
    /// millimetre.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, dvec2};
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let view = Viewport::new(dvec2(100.0, 50.0));
    /// assert_eq!((view.centre, view.zoom), (DVec2::ZERO, 1.0));
    /// ```
    pub fn new(size: DVec2) -> Viewport {
        Viewport {
            centre: DVec2::ZERO,
            zoom: 1.0,
            size,
        }
    }

    /// The canvas position in points of the pattern point `p` in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let view = Viewport::new(dvec2(800.0, 600.0));
    /// assert_eq!(view.to_screen(dvec2(10.0, 10.0)), dvec2(410.0, 290.0));
    /// ```
    pub fn to_screen(&self, p: DVec2) -> DVec2 {
        dvec2(
            (p.x - self.centre.x) * self.zoom + self.size.x / 2.0,
            self.size.y / 2.0 - (p.y - self.centre.y) * self.zoom,
        )
    }

    /// The pattern point in millimetres under the canvas position `screen` in points.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let view = Viewport::new(dvec2(800.0, 600.0));
    /// assert_eq!(view.to_world(dvec2(410.0, 290.0)), dvec2(10.0, 10.0));
    /// ```
    pub fn to_world(&self, screen: DVec2) -> DVec2 {
        dvec2(
            (screen.x - self.size.x / 2.0) / self.zoom + self.centre.x,
            self.centre.y - (screen.y - self.size.y / 2.0) / self.zoom,
        )
    }

    /// Multiplies the zoom by `factor`, clamped to [`MIN_ZOOM`] and [`MAX_ZOOM`], keeping the
    /// pattern point under the canvas position `screen` fixed. A factor that is not finite or not
    /// positive changes nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let mut view = Viewport::new(dvec2(800.0, 600.0));
    /// view.zoom_about(dvec2(400.0, 300.0), 2.0);
    /// assert_eq!(view.zoom, 2.0);
    /// ```
    pub fn zoom_about(&mut self, screen: DVec2, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let under = self.to_world(screen);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.centre = dvec2(
            under.x - (screen.x - self.size.x / 2.0) / self.zoom,
            under.y + (screen.y - self.size.y / 2.0) / self.zoom,
        );
    }

    /// Moves the content by `delta` points on the canvas: the pattern follows the pointer.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let mut view = Viewport::new(dvec2(800.0, 600.0));
    /// view.pan_pixels(dvec2(10.0, 0.0));
    /// assert_eq!(view.to_screen(dvec2(0.0, 0.0)), dvec2(410.0, 300.0));
    /// ```
    pub fn pan_pixels(&mut self, delta: DVec2) {
        self.centre = dvec2(
            self.centre.x - delta.x / self.zoom,
            self.centre.y + delta.y / self.zoom,
        );
    }

    /// Centres the view on `bounds` and zooms so the box fills the canvas with a margin of
    /// `margin` (a fraction of the box size) on each side. A box with a zero-size axis is fitted
    /// on the other axis; a box with both axes zero keeps the zoom. `None` centres the origin at a
    /// zoom of 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let mut view = Viewport::new(dvec2(1000.0, 500.0));
    /// view.fit(Aabb::from_points([dvec2(0.0, 0.0), dvec2(200.0, 100.0)]), 0.05);
    /// assert_eq!(view.centre, dvec2(100.0, 50.0));
    /// ```
    pub fn fit(&mut self, bounds: Option<Aabb>, margin: f64) {
        let Some(bounds) = bounds else {
            self.centre = DVec2::ZERO;
            self.zoom = 1.0;
            return;
        };
        let extent = bounds.size();
        let scale = 1.0 + 2.0 * margin;
        let fit_x = (extent.x > 0.0).then_some(self.size.x / (extent.x * scale));
        let fit_y = (extent.y > 0.0).then_some(self.size.y / (extent.y * scale));
        let zoom = match (fit_x, fit_y) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (Some(z), None) | (None, Some(z)) => Some(z),
            (None, None) => None,
        };
        self.centre = bounds.centre();
        if let Some(zoom) = zoom {
            self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

    /// The pattern box in millimetres that the canvas shows.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// let view = Viewport::new(dvec2(800.0, 600.0));
    /// assert_eq!(view.visible().max, dvec2(400.0, 300.0));
    /// ```
    pub fn visible(&self) -> Aabb {
        let half = self.size / (2.0 * self.zoom);
        Aabb {
            min: self.centre - half,
            max: self.centre + half,
        }
    }

    /// The millimetres that one point of the canvas spans.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// assert_eq!(Viewport::new(dvec2(800.0, 600.0)).mm_per_pixel(), 1.0);
    /// ```
    pub fn mm_per_pixel(&self) -> f64 {
        1.0 / self.zoom
    }

    /// The zoom band, `floor(2 * log2(zoom))`. Bands are half an octave wide; a scene is rebuilt
    /// when the band changes.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_render::canvas::Viewport;
    ///
    /// assert_eq!(Viewport::new(dvec2(800.0, 600.0)).zoom_band(), 0);
    /// ```
    pub fn zoom_band(&self) -> i32 {
        (2.0 * self.zoom.log2()).floor() as i32
    }
}
