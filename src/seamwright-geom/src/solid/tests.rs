// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the solids through their public items.

use super::*;
use crate::fixtures::assert_close;
use glam::DVec2;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};

/// The distance from `p` to the segment `a`..`b` in the plane.
fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    p.distance(a + t * ab)
}

/// The exact distance, in world millimetres, from `point` to the surface of `solid`, from the
/// closed-form distance of each shape in its local frame.
fn surface_distance(solid: &Solid, point: DVec3) -> f64 {
    let scale = solid.scale();
    let p = rotation_matrix(solid.rotation()).transpose() * (point - solid.position()) / scale;
    let local = match solid.shape() {
        SolidShape::Sphere { radius } => (p.length() - radius).abs(),
        SolidShape::Cuboid {
            width,
            height,
            depth,
        } => {
            let q = (p - DVec3::new(0.0, height / 2.0, 0.0)).abs()
                - DVec3::new(width / 2.0, height / 2.0, depth / 2.0);
            let outside = q.max(DVec3::ZERO).length();
            let inside = q.max_element().min(0.0);
            (outside + inside).abs()
        }
        SolidShape::Capsule { radius, height } => {
            let half = height.max(2.0 * radius) / 2.0 - radius;
            let on_axis = DVec3::new(0.0, p.y.clamp(-half, half), 0.0);
            ((p - on_axis).length() - radius).abs()
        }
        SolidShape::Cone { radius, height } => {
            let q = DVec2::new(p.x.hypot(p.z), p.y);
            let side = segment_distance(q, DVec2::new(radius, 0.0), DVec2::new(0.0, height));
            let base = segment_distance(q, DVec2::ZERO, DVec2::new(radius, 0.0));
            side.min(base)
        }
    };
    local * scale
}

/// One solid of each shape, placed at (10, 20, 30) mm, rotated and scaled by 1.5.
fn placed_solids() -> Vec<Solid> {
    [
        SolidShape::Cone {
            radius: 40.0,
            height: 90.0,
        },
        SolidShape::Cuboid {
            width: 60.0,
            height: 80.0,
            depth: 40.0,
        },
        SolidShape::Capsule {
            radius: 30.0,
            height: 120.0,
        },
        SolidShape::Sphere { radius: 50.0 },
    ]
    .into_iter()
    .map(|shape| {
        Solid::new(
            shape,
            DVec3::new(10.0, 20.0, 30.0),
            DVec3::new(0.3, -0.5, 1.1),
            1.5,
        )
        .unwrap()
    })
    .collect()
}

#[test]
fn rotation_applies_x_then_y_then_z_about_world_axes() {
    // Rx(90 degrees) takes +Y to +Z; Ry(90 degrees) then takes +Z to +X.
    let m = rotation_matrix(DVec3::new(FRAC_PI_2, FRAC_PI_2, 0.0));
    let turned = m * DVec3::Y;
    assert!((turned - DVec3::X).length() < 1e-12);
}

#[test]
fn rotation_angles_invert_rotation_matrix() {
    for x in [-3.0, -1.0, 0.0, 0.5, 2.5] {
        for y in [-1.5, -0.7, 0.0, 0.3, 1.5] {
            for z in [-2.0, 0.0, 1.0, 3.0] {
                let angles = DVec3::new(x, y, z);
                let back = rotation_angles(rotation_matrix(angles));
                assert!((back - angles).length() < 1e-9, "{angles} gave {back}");
            }
        }
    }
}

#[test]
fn rotation_angles_at_gimbal_lock_rebuild_the_same_matrix() {
    let m = rotation_matrix(DVec3::new(0.4, FRAC_PI_2, 0.9));
    let rebuilt = rotation_matrix(rotation_angles(m));
    assert!(
        (rebuilt - m)
            .abs()
            .to_cols_array()
            .iter()
            .all(|d| *d < 1e-9)
    );
}

#[test]
fn a_solid_refuses_non_positive_sizes_and_non_finite_input() {
    let cube = SolidShape::Cuboid {
        width: 0.0,
        height: 1.0,
        depth: 1.0,
    };
    assert!(Solid::new(cube, DVec3::ZERO, DVec3::ZERO, 1.0).is_err());
    let sphere = SolidShape::Sphere { radius: 1.0 };
    assert!(Solid::new(sphere, DVec3::ZERO, DVec3::ZERO, 0.0).is_err());
    assert!(Solid::new(sphere, DVec3::new(f64::NAN, 0.0, 0.0), DVec3::ZERO, 1.0).is_err());
}

#[test]
fn ray_hits_match_closed_form_distances() {
    let toward = |y: f64| Ray3::new(DVec3::new(0.0, y, 1000.0), DVec3::NEG_Z).unwrap();
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        DVec3::new(0.0, 150.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert_close(sphere.ray_hit(&toward(150.0)).unwrap(), 850.0, 1e-9);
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
    assert_close(cube.ray_hit(&toward(100.0)).unwrap(), 900.0, 1e-9);
    let cone = Solid::new(
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert_close(cone.ray_hit(&toward(150.0)).unwrap(), 925.0, 1e-9);
    let capsule = Solid::new(
        SolidShape::Capsule {
            radius: 100.0,
            height: 400.0,
        },
        DVec3::new(0.0, 200.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert_close(capsule.ray_hit(&toward(200.0)).unwrap(), 900.0, 1e-9);
    let down = Ray3::new(DVec3::new(0.0, 1000.0, 0.0), DVec3::NEG_Y).unwrap();
    assert_close(capsule.ray_hit(&down).unwrap(), 600.0, 1e-9);
    assert_eq!(sphere.ray_hit(&toward(1000.0)), None);
}

#[test]
fn ray_hits_follow_rotation_and_scale() {
    let toward = Ray3::new(DVec3::new(0.0, 100.0, 1000.0), DVec3::NEG_Z).unwrap();
    let turned = Solid::new(
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        DVec3::ZERO,
        DVec3::new(0.0, FRAC_PI_4, 0.0),
        1.0,
    )
    .unwrap();
    assert_close(
        turned.ray_hit(&toward).unwrap(),
        1000.0 - 100.0 * SQRT_2,
        1e-9,
    );
    let doubled = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        DVec3::ZERO,
        DVec3::ZERO,
        2.0,
    )
    .unwrap();
    let level = Ray3::new(DVec3::new(0.0, 0.0, 1000.0), DVec3::NEG_Z).unwrap();
    assert_close(doubled.ray_hit(&level).unwrap(), 700.0, 1e-9);
}

#[test]
fn each_mesh_lies_on_its_surface_within_the_tolerance() {
    let tolerance = 0.5;
    for solid in placed_solids() {
        let mesh = solid.mesh(tolerance);
        let centre = solid.bounds().centre();
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
            assert!(
                surface_distance(&solid, *p) < 1e-9,
                "{:?} vertex {p} off the surface",
                solid.shape()
            );
            assert_close(n.length(), 1.0, 1e-9);
            assert!(
                n.dot(*p - centre) > 0.0,
                "{:?} normal inward",
                solid.shape()
            );
        }
        for tri in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[tri[k] as usize]);
            let centroid = (a + b + c) / 3.0;
            assert!(
                surface_distance(&solid, centroid) <= tolerance,
                "{:?} triangle centroid too far",
                solid.shape()
            );
            let mean_normal: DVec3 = tri.iter().map(|i| mesh.normals[*i as usize]).sum();
            assert!(
                (b - a).cross(c - a).dot(mean_normal) > 0.0,
                "{:?} triangle not counter-clockwise from outside",
                solid.shape()
            );
        }
    }
}

#[test]
fn a_finer_tolerance_gives_more_triangles() {
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 100.0 },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert!(sphere.mesh(0.1).indices.len() > sphere.mesh(1.0).indices.len());
}

#[test]
fn bounds_are_exact_and_hold_the_mesh() {
    let sphere = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        DVec3::new(0.0, 150.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert_eq!(
        sphere.bounds(),
        Aabb3 {
            min: DVec3::new(-150.0, 0.0, -150.0),
            max: DVec3::new(150.0, 300.0, 150.0)
        }
    );
    let cone = Solid::new(
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
        DVec3::ZERO,
        DVec3::new(FRAC_PI_2, 0.0, 0.0),
        1.0,
    )
    .unwrap();
    let b = cone.bounds();
    assert!((b.min - DVec3::new(-150.0, -150.0, 0.0)).length() < 1e-9);
    assert!((b.max - DVec3::new(150.0, 150.0, 300.0)).length() < 1e-9);
    for solid in placed_solids() {
        let bounds = solid.bounds();
        for p in &solid.mesh(0.5).positions {
            assert!(
                bounds.contains(*p, 1e-9),
                "{:?} vertex {p} outside",
                solid.shape()
            );
        }
    }
}

#[test]
fn a_short_capsule_is_a_sphere_of_its_radius() {
    let short = Solid::new(
        SolidShape::Capsule {
            radius: 100.0,
            height: 50.0,
        },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    assert_eq!(
        short.bounds(),
        Aabb3 {
            min: DVec3::splat(-100.0),
            max: DVec3::splat(100.0)
        }
    );
}
