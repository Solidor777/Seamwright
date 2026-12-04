// SPDX-License-Identifier: GPL-3.0-only
use glam::{DVec2, DVec3};

use super::Camera;

/// The viewport of every test, in points.
const VIEWPORT: DVec2 = DVec2::new(800.0, 600.0);

#[test]
fn the_fixed_camera_sees_the_origin_at_the_viewport_centre() {
    let at = Camera::fixed().project(DVec3::ZERO, VIEWPORT).unwrap();
    assert!((at - DVec2::new(400.0, 300.0)).length() < 1e-9);
}

#[test]
fn a_ray_through_a_projected_point_passes_through_it() {
    let camera = Camera::fixed();
    let p = DVec3::new(100.0, 50.0, -200.0);
    let ray = camera.ray(camera.project(p, VIEWPORT).unwrap(), VIEWPORT);
    let along = (p - ray.origin).dot(ray.dir);
    assert!((ray.at(along) - p).length() < 1e-6);
}

#[test]
fn a_point_behind_the_camera_does_not_project() {
    let behind = DVec3::new(0.0, 1000.0, 3000.0);
    assert_eq!(Camera::fixed().project(behind, VIEWPORT), None);
}

#[test]
fn pixel_size_grows_with_distance() {
    let camera = Camera::fixed();
    let view_direction = (camera.target - camera.eye).normalize();
    let near = camera.pixel_size_at(DVec3::ZERO, VIEWPORT);
    let far = camera.pixel_size_at(view_direction * 1000.0, VIEWPORT);
    assert!(far > near);
}
