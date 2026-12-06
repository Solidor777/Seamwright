// SPDX-License-Identifier: GPL-3.0-only
use std::f64::consts::FRAC_PI_8;

use glam::{DVec2, DVec3};
use seamwright_doc::view::{Projection, ViewCamera};
use seamwright_geom::{Solid, SolidShape};

use super::{
    PivotMode, TILT_LIMIT, bounding_sphere, frame, orbit, orbit_pivot, pan, side_camera, zoom,
};
use crate::view3d::Camera;

/// The viewport of every test, in points.
const VIEWPORT: DVec2 = DVec2::new(800.0, 600.0);

/// Millimetre tolerance for positions.
const MM: f64 = 1e-9;

/// The unit view direction of `camera`.
fn forward(camera: &Camera) -> DVec3 {
    (camera.target - camera.eye).normalize()
}

/// A sphere of radius `radius` millimetres at `at`.
fn sphere(radius: f64, at: DVec3) -> Solid {
    Solid::new(SolidShape::Sphere { radius }, at, DVec3::ZERO, 1.0).unwrap()
}

/// The fixed camera made orthographic with the given view height in millimetres.
fn ortho(height: f64) -> Camera {
    Camera {
        projection: Projection::Orthographic { height },
        ..Camera::fixed()
    }
}

/// The view height of an orthographic camera, in millimetres.
fn height_of(camera: &Camera) -> f64 {
    match camera.projection {
        Projection::Orthographic { height } => height,
        Projection::Perspective { .. } => panic!("not orthographic"),
    }
}

#[test]
fn orbit_keeps_the_distances_to_the_pivot() {
    let start = Camera::fixed();
    let pivot = DVec3::new(100.0, 0.0, 0.0);
    let result = orbit(&start, pivot, DVec2::new(120.0, -40.0));
    assert!(((result.eye - pivot).length() - (start.eye - pivot).length()).abs() < MM);
    assert!(((result.target - pivot).length() - (start.target - pivot).length()).abs() < MM);
}

#[test]
fn orbit_right_turns_the_eye_toward_minus_x_from_the_front() {
    let result = orbit(&Camera::fixed(), DVec3::ZERO, DVec2::new(50.0, 0.0));
    assert!(result.eye.x < 0.0);
}

#[test]
fn orbit_down_raises_the_eye() {
    let start = Camera::fixed();
    let result = orbit(&start, DVec3::ZERO, DVec2::new(0.0, 30.0));
    assert!(result.eye.y > start.eye.y);
}

#[test]
fn orbit_tilt_stops_one_degree_short_of_straight_down() {
    let result = orbit(&Camera::fixed(), DVec3::ZERO, DVec2::new(0.0, 100_000.0));
    assert!((forward(&result).y + TILT_LIMIT.sin()).abs() < 1e-9);
}

#[test]
fn orbit_tilt_stops_one_degree_short_of_straight_up() {
    let result = orbit(&Camera::fixed(), DVec3::ZERO, DVec2::new(0.0, -100_000.0));
    assert!((forward(&result).y - TILT_LIMIT.sin()).abs() < 1e-9);
}

#[test]
fn orbit_keeps_world_y_as_up() {
    let result = orbit(&Camera::fixed(), DVec3::ZERO, DVec2::new(20.0, 20.0));
    assert_eq!(result.up, DVec3::Y);
}

/// Pans `camera` from the viewport centre to (460, 250) and checks that the point at the
/// target's depth under the centre now projects there.
fn assert_pan_keeps_the_point(camera: Camera) {
    let from = DVec2::new(400.0, 300.0);
    let to = DVec2::new(460.0, 250.0);
    let point = camera.ray(from, VIEWPORT);
    let depth =
        (camera.target - point.origin).dot(forward(&camera)) / point.dir.dot(forward(&camera));
    let pressed = point.at(depth);
    let panned = pan(&camera, from, to, VIEWPORT);
    let at = panned.project(pressed, VIEWPORT).unwrap();
    assert!((at - to).length() < 1e-6, "{at:?}");
}

#[test]
fn pan_keeps_the_pressed_point_under_the_pointer_in_perspective() {
    assert_pan_keeps_the_point(Camera::fixed());
}

#[test]
fn pan_keeps_the_pressed_point_under_the_pointer_in_orthographic() {
    assert_pan_keeps_the_point(ortho(2000.0));
}

#[test]
fn zoom_in_perspective_keeps_the_point_under_the_pointer() {
    let camera = Camera::fixed();
    let hit = DVec3::ZERO;
    let pixel = camera.project(hit, VIEWPORT).unwrap();
    let zoomed = zoom(&camera, pixel, VIEWPORT, 1.2, Some(hit));
    let at = zoomed.project(hit, VIEWPORT).unwrap();
    assert!((at - pixel).length() < 1e-6);
}

#[test]
fn zoom_never_passes_the_near_plane() {
    let camera = Camera::fixed();
    let hit = DVec3::ZERO;
    let pixel = camera.project(hit, VIEWPORT).unwrap();
    let zoomed = zoom(&camera, pixel, VIEWPORT, 1e6, Some(hit));
    let depth = (hit - zoomed.eye).dot(forward(&zoomed));
    assert!(depth >= camera.near - MM, "{depth}");
}

#[test]
fn zoom_in_orthographic_scales_the_height_and_keeps_the_point() {
    let camera = ortho(2000.0);
    let pixel = DVec2::new(600.0, 150.0);
    let before = camera.ray(pixel, VIEWPORT).at(500.0);
    let zoomed = zoom(&camera, pixel, VIEWPORT, 1.2, None);
    assert!((height_of(&zoomed) - 2000.0 / 1.2).abs() < MM);
    let at = zoomed.project(before, VIEWPORT).unwrap();
    assert!((at - pixel).length() < 1e-6);
}

#[test]
fn frame_fits_a_known_sphere_in_perspective() {
    let start = Camera::fixed();
    let centre = DVec3::new(100.0, 200.0, -50.0);
    let framed = frame(&start, centre, 300.0, 1.0);
    assert_eq!(framed.target, centre);
    let ratio = 300.0 / (framed.eye - centre).length();
    assert!((ratio - FRAC_PI_8.sin()).abs() < 1e-12);
    assert!((forward(&framed) - forward(&start)).length() < 1e-12);
}

#[test]
fn frame_fits_a_known_sphere_in_orthographic() {
    let centre = DVec3::new(100.0, 200.0, -50.0);
    let framed = frame(&ortho(1000.0), centre, 300.0, 0.5);
    assert!((height_of(&framed) - 2.0 * 300.0 * 2.0).abs() < MM);
    assert_eq!(framed.target, centre);
}

#[test]
fn each_side_camera_looks_along_its_table_direction() {
    let table = [
        (ViewCamera::Front, DVec3::NEG_Z, DVec3::Y),
        (ViewCamera::Back, DVec3::Z, DVec3::Y),
        (ViewCamera::Left, DVec3::X, DVec3::Y),
        (ViewCamera::Right, DVec3::NEG_X, DVec3::Y),
        (ViewCamera::Top, DVec3::NEG_Y, DVec3::NEG_Z),
        (ViewCamera::Bottom, DVec3::Y, DVec3::Z),
    ];
    for (which, direction, up) in table {
        let camera = side_camera(which, DVec3::ZERO, 500.0, 4.0 / 3.0).unwrap();
        assert!((forward(&camera) - direction).length() < 1e-12, "{which:?}");
        assert!((camera.up - up).length() < 1e-12, "{which:?}");
        assert!(matches!(camera.projection, Projection::Orthographic { .. }));
    }
}

#[test]
fn side_camera_of_free_is_none() {
    assert!(side_camera(ViewCamera::Free, DVec3::ZERO, 500.0, 1.0).is_none());
}

#[test]
fn bounding_sphere_of_no_solids_is_a_500_mm_sphere_at_the_origin() {
    assert_eq!(bounding_sphere(&[]), (DVec3::ZERO, 500.0));
}

#[test]
fn origin_pivot_is_the_origin() {
    let ball = sphere(150.0, DVec3::new(300.0, 150.0, 0.0));
    let pivot = orbit_pivot(
        PivotMode::Origin,
        &Camera::fixed(),
        VIEWPORT,
        &[ball],
        &[ball],
    );
    assert_eq!(pivot, DVec3::ZERO);
}

#[test]
fn selection_pivot_is_the_selection_centre() {
    let ball = sphere(150.0, DVec3::new(300.0, 150.0, 0.0));
    let pivot = orbit_pivot(
        PivotMode::Selection,
        &Camera::fixed(),
        VIEWPORT,
        &[ball],
        &[ball],
    );
    assert!((pivot - DVec3::new(300.0, 150.0, 0.0)).length() < MM);
}

#[test]
fn selection_pivot_with_nothing_selected_is_the_origin() {
    let ball = sphere(150.0, DVec3::new(300.0, 150.0, 0.0));
    let pivot = orbit_pivot(
        PivotMode::Selection,
        &Camera::fixed(),
        VIEWPORT,
        &[ball],
        &[],
    );
    assert_eq!(pivot, DVec3::ZERO);
}

#[test]
fn smart_pivot_is_the_hit_under_the_view_centre() {
    let camera = Camera::fixed();
    let ball = sphere(150.0, DVec3::ZERO);
    let pivot = orbit_pivot(PivotMode::Smart, &camera, VIEWPORT, &[ball], &[]);
    assert!((pivot.length() - 150.0).abs() < 1e-6);
    let ray = camera.ray(VIEWPORT / 2.0, VIEWPORT);
    let along = (pivot - ray.origin).dot(ray.dir);
    assert!((ray.at(along) - pivot).length() < 1e-6);
}

#[test]
fn smart_pivot_with_no_hit_is_the_origin() {
    let ball = sphere(150.0, DVec3::new(5000.0, 0.0, 0.0));
    let pivot = orbit_pivot(PivotMode::Smart, &Camera::fixed(), VIEWPORT, &[ball], &[]);
    assert_eq!(pivot, DVec3::ZERO);
}

#[test]
fn pivot_and_axes_ids_round_trip() {
    for mode in PivotMode::ALL {
        assert_eq!(PivotMode::from_id(mode.id()), Some(mode));
    }
    for axes in super::GizmoAxes::ALL {
        assert_eq!(super::GizmoAxes::from_id(axes.id()), Some(axes));
    }
    assert_eq!(PivotMode::from_id("smart"), Some(PivotMode::Smart));
    assert_eq!(
        super::GizmoAxes::from_id("relative"),
        Some(super::GizmoAxes::Relative)
    );
}
