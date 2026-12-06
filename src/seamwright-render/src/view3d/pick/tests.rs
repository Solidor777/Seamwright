// SPDX-License-Identifier: GPL-3.0-only
use glam::{DVec2, DVec3};
use seamwright_doc::ObjectId;
use seamwright_doc::view::ViewCamera;
use seamwright_geom::{Ray3, Solid, SolidShape};

use super::{first_hit, pick, selection_centre};
use crate::view3d::{Camera, side_camera};

/// A sphere of radius `radius` millimetres at `at`.
fn sphere(radius: f64, at: DVec3) -> Solid {
    Solid::new(SolidShape::Sphere { radius }, at, DVec3::ZERO, 1.0).unwrap()
}

/// The object id with raw value `raw`.
fn id(raw: u64) -> ObjectId {
    ObjectId::from_raw(raw).unwrap()
}

#[test]
fn the_nearest_of_two_solids_on_the_ray_is_picked() {
    let camera = Camera::fixed();
    let ray = camera.ray(DVec2::new(400.0, 300.0), DVec2::new(800.0, 600.0));
    let far = sphere(50.0, DVec3::ZERO);
    let along = (DVec3::new(0.0, 0.0, 500.0) - ray.origin).dot(ray.dir);
    let near = sphere(50.0, ray.at(along));
    assert_eq!(pick(&[(id(1), far), (id(2), near)], &ray), Some(id(2)));
}

#[test]
fn a_ray_that_misses_every_solid_picks_nothing() {
    let ray = Ray3::new(DVec3::new(0.0, 1000.0, 0.0), DVec3::X).unwrap();
    assert_eq!(pick(&[(id(1), sphere(50.0, DVec3::ZERO))], &ray), None);
}

#[test]
fn selection_centre_is_the_centre_of_the_joined_bounds() {
    let cube = Solid::new(
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    let ball = sphere(100.0, DVec3::new(1000.0, 100.0, 0.0));
    let centre = selection_centre(&[cube, ball]).unwrap();
    assert!((centre - DVec3::new(500.0, 100.0, 0.0)).length() < 1e-9);
}

#[test]
fn first_hit_is_the_nearest_hit_point() {
    let ray = Ray3::new(DVec3::new(0.0, 0.0, 500.0), DVec3::NEG_Z).unwrap();
    let near = sphere(50.0, DVec3::new(0.0, 0.0, 100.0));
    let far = sphere(50.0, DVec3::new(0.0, 0.0, -200.0));
    let hit = first_hit(&[far, near], &ray).unwrap();
    assert!((hit - DVec3::new(0.0, 0.0, 150.0)).length() < 1e-6);
    assert_eq!(first_hit(&[], &ray), None);
}

#[test]
fn picking_works_from_each_side_camera() {
    let viewport = DVec2::new(800.0, 600.0);
    let ball = sphere(150.0, DVec3::ZERO);
    for which in [
        ViewCamera::Top,
        ViewCamera::Bottom,
        ViewCamera::Front,
        ViewCamera::Back,
        ViewCamera::Left,
        ViewCamera::Right,
    ] {
        let camera = side_camera(which, DVec3::ZERO, 500.0, 4.0 / 3.0).unwrap();
        let ray = camera.ray(viewport / 2.0, viewport);
        assert_eq!(pick(&[(id(1), ball)], &ray), Some(id(1)), "{which:?}");
    }
}
