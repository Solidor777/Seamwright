// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the viewport maths.

use glam::{DVec2, dvec2};
use seamwright_geom::Aabb;

use super::{MAX_ZOOM, MIN_ZOOM, Viewport};
use crate::fixtures::{assert_close, assert_point_close};

/// Mapping to the screen and back returns the same point, and y flips.
#[test]
fn screen_and_world_round_trip() {
    let v = Viewport {
        centre: dvec2(10.0, 20.0),
        zoom: 2.0,
        size: dvec2(800.0, 600.0),
    };
    assert_point_close(v.to_screen(dvec2(10.0, 20.0)), dvec2(400.0, 300.0), 1e-12);
    assert_point_close(v.to_screen(dvec2(11.0, 21.0)), dvec2(402.0, 298.0), 1e-12);
    assert_point_close(
        v.to_world(v.to_screen(dvec2(-3.0, 7.0))),
        dvec2(-3.0, 7.0),
        1e-12,
    );
}

/// Zoom clamps at both limits and the point under the cursor stays put.
#[test]
fn zoom_is_clamped_and_keeps_the_cursor_point() {
    let mut v = Viewport::new(dvec2(800.0, 600.0));
    let cursor = dvec2(100.0, 100.0);
    let under = v.to_world(cursor);
    v.zoom_about(cursor, 2.0);
    assert_point_close(v.to_world(cursor), under, 1e-9);
    v.zoom_about(cursor, 1e12);
    assert_eq!(v.zoom, MAX_ZOOM);
    assert_point_close(v.to_world(cursor), under, 1e-6);
    v.zoom_about(cursor, 1e-12);
    assert_eq!(v.zoom, MIN_ZOOM);
    let z = v.zoom;
    v.zoom_about(cursor, f64::NAN);
    assert_eq!(v.zoom, z);
    v.zoom_about(cursor, -2.0);
    assert_eq!(v.zoom, z);
}

/// Fitting centres the bounds and leaves the margin.
#[test]
fn fit_frames_bounds_with_a_margin() {
    let mut v = Viewport::new(dvec2(1000.0, 500.0));
    v.fit(
        Aabb::from_points([dvec2(0.0, 0.0), dvec2(200.0, 100.0)]),
        0.05,
    );
    assert_point_close(v.centre, dvec2(100.0, 50.0), 1e-12);
    assert_close(v.zoom, 4.545454545454545, 1e-12);
    v.fit(None, 0.05);
    assert_eq!((v.centre, v.zoom), (DVec2::ZERO, 1.0));
}

/// A box with one zero axis fits on the other; a point keeps the zoom.
#[test]
fn fit_ignores_a_zero_size_axis() {
    let mut v = Viewport::new(dvec2(1000.0, 500.0));
    v.fit(Aabb::from_points([dvec2(0.0, 0.0), dvec2(100.0, 0.0)]), 0.0);
    assert_close(v.zoom, 10.0, 1e-12);
    v.fit(Aabb::from_points([dvec2(5.0, 5.0)]), 0.0);
    assert_close(v.zoom, 10.0, 1e-12);
    assert_point_close(v.centre, dvec2(5.0, 5.0), 1e-12);
}

/// Panning by pixels moves the content with the pointer.
#[test]
fn pan_moves_the_content_with_the_pointer() {
    let mut v = Viewport::new(dvec2(800.0, 600.0));
    v.zoom = 4.0;
    let p = dvec2(3.0, 2.0);
    let before = v.to_screen(p);
    v.pan_pixels(dvec2(12.0, -8.0));
    assert_point_close(v.to_screen(p), before + dvec2(12.0, -8.0), 1e-12);
}

/// The visible box, the pixel size and the band follow the zoom.
#[test]
fn visible_box_and_band_follow_the_zoom() {
    let mut v = Viewport::new(dvec2(800.0, 600.0));
    v.zoom = 2.0;
    let seen = v.visible();
    assert_point_close(seen.min, dvec2(-200.0, -150.0), 1e-12);
    assert_point_close(seen.max, dvec2(200.0, 150.0), 1e-12);
    assert_close(v.mm_per_pixel(), 0.5, 1e-15);
    assert_eq!(v.zoom_band(), 2);
    v.zoom = 1.9;
    assert_eq!(v.zoom_band(), 1);
    v.zoom = 0.5;
    assert_eq!(v.zoom_band(), -2);
}
