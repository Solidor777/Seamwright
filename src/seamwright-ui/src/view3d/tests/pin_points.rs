// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the points a second pin click resolves to: the point in space and the point in a
//! primitive's own frame.

use glam::DVec3;
use seamwright_geom::{Ray3, Solid, SolidShape};

use crate::view3d::pins::{local_point, space_point};

/// The point in space lies on the ray and on the plane through the spot that faces the camera.
#[test]
fn space_point_lies_on_the_plane_through_the_spot_facing_the_camera() {
    let ray = Ray3::new(DVec3::new(10.0, 200.0, 900.0), DVec3::new(0.1, -0.2, -1.0)).unwrap();
    let spot = DVec3::new(-30.0, 40.0, 5.0);
    let view_direction = DVec3::new(0.3, -0.4, -1.0).normalize();
    let point = space_point(&ray, spot, view_direction);
    assert!((point - spot).dot(view_direction).abs() < 1e-9);
    let along = (point - ray.origin).dot(ray.dir);
    assert!((ray.origin + ray.dir * along).distance(point) < 1e-9);
}

/// A hit on a turned and scaled sphere maps to the sphere's own frame: placing the local point
/// again gives the hit.
#[test]
fn local_point_maps_a_hit_on_a_turned_scaled_sphere_to_its_own_frame() {
    let shape = SolidShape::Sphere { radius: 100.0 };
    let solid = Solid::new(
        shape,
        DVec3::new(50.0, 120.0, -70.0),
        DVec3::new(0.3, -0.8, 1.1),
        2.5,
    )
    .unwrap();
    let ray = Ray3::new(DVec3::new(60.0, 130.0, 900.0), DVec3::new(0.0, 0.0, -1.0)).unwrap();
    let hit = ray.origin + ray.dir * solid.ray_hit(&ray).unwrap();
    let local = local_point(&solid, hit);
    assert!(solid.to_world().transform_point3(local).distance(hit) < 1e-9);
}
