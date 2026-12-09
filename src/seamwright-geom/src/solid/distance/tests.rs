// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the signed distance of each solid kind.

use crate::{Ray3, Solid, SolidShape};
use glam::DVec3;

/// A solid with no rotation and unit scale.
fn plain(shape: SolidShape, position: DVec3) -> Solid {
    Solid::new(shape, position, DVec3::ZERO, 1.0).unwrap()
}

/// Asserts a distance and a normal within `tol`.
fn check(solid: &Solid, p: DVec3, distance: f64, normal: DVec3, tol: f64) {
    let d = solid.signed_distance(p);
    assert!(
        (d.distance - distance).abs() < tol,
        "{p:?}: {} vs {distance}",
        d.distance
    );
    assert!(
        (d.normal - normal).length() < tol,
        "{p:?}: {:?} vs {normal:?}",
        d.normal
    );
}

/// One solid of each kind, placed and turned, for the generic tests.
fn all_kinds() -> Vec<Solid> {
    let turn = DVec3::new(0.3, -0.5, 0.8);
    let at = DVec3::new(20.0, 50.0, -30.0);
    [
        SolidShape::Sphere { radius: 150.0 },
        SolidShape::Cuboid {
            width: 200.0,
            height: 240.0,
            depth: 160.0,
        },
        SolidShape::Capsule {
            radius: 100.0,
            height: 400.0,
        },
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
    ]
    .into_iter()
    .flat_map(|s| [plain(s, DVec3::ZERO), Solid::new(s, at, turn, 1.5).unwrap()])
    .collect()
}

#[test]
fn sphere_distance_is_exact() {
    let ball = plain(
        SolidShape::Sphere { radius: 150.0 },
        DVec3::new(0.0, 150.0, 0.0),
    );
    check(&ball, DVec3::new(0.0, 400.0, 0.0), 100.0, DVec3::Y, 1e-9);
    check(&ball, DVec3::new(50.0, 150.0, 0.0), -100.0, DVec3::X, 1e-9);
    check(&ball, DVec3::new(0.0, 150.0, 0.0), -150.0, DVec3::Y, 1e-9);
}

#[test]
fn cuboid_distance_is_exact_outside_inside_and_at_an_edge() {
    let cube = plain(
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        DVec3::ZERO,
    );
    check(&cube, DVec3::new(0.0, 250.0, 0.0), 50.0, DVec3::Y, 1e-9);
    check(&cube, DVec3::new(0.0, 190.0, 0.0), -10.0, DVec3::Y, 1e-9);
    let edge = 50.0_f64.hypot(50.0);
    let n = DVec3::new(1.0, 1.0, 0.0).normalize();
    check(&cube, DVec3::new(150.0, 250.0, 0.0), edge, n, 1e-9);
}

#[test]
fn capsule_distance_is_exact_on_the_side_and_beyond_the_cap() {
    let capsule = plain(
        SolidShape::Capsule {
            radius: 100.0,
            height: 400.0,
        },
        DVec3::ZERO,
    );
    check(
        &capsule,
        DVec3::new(300.0, 50.0, 0.0),
        200.0,
        DVec3::X,
        1e-9,
    );
    check(&capsule, DVec3::new(0.0, 300.0, 0.0), 100.0, DVec3::Y, 1e-9);
    check(
        &capsule,
        DVec3::new(0.0, -250.0, 0.0),
        50.0,
        DVec3::NEG_Y,
        1e-9,
    );
    check(&capsule, DVec3::new(50.0, 0.0, 0.0), -50.0, DVec3::X, 1e-9);
}

#[test]
fn short_capsule_is_a_sphere() {
    let capsule = plain(
        SolidShape::Capsule {
            radius: 100.0,
            height: 100.0,
        },
        DVec3::ZERO,
    );
    let ball = plain(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO);
    for p in [DVec3::new(30.0, 220.0, -40.0), DVec3::new(-10.0, 5.0, 20.0)] {
        assert_eq!(capsule.signed_distance(p), ball.signed_distance(p));
    }
}

#[test]
fn cone_distance_is_exact_beside_the_slant_and_below_the_base() {
    let cone = plain(
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
        DVec3::ZERO,
    );
    check(&cone, DVec3::new(0.0, -20.0, 0.0), 20.0, DVec3::NEG_Y, 1e-9);
    // Slant outward normal in the (radius, height) plane is (300, 150) / |.|.
    let n2 = (300.0_f64, 150.0_f64);
    let len = n2.0.hypot(n2.1);
    let n = DVec3::new(n2.0 / len, n2.1 / len, 0.0);
    let on_slant = DVec3::new(75.0, 150.0, 0.0);
    check(&cone, on_slant + 30.0 * n, 30.0, n, 1e-9);
    check(&cone, on_slant - 10.0 * n, -10.0, n, 1e-9);
}

#[test]
fn rotation_and_scale_map_the_distance() {
    let cube = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    let solid = Solid::new(
        cube,
        DVec3::ZERO,
        DVec3::new(0.0, 0.0, std::f64::consts::FRAC_PI_2),
        2.0,
    )
    .unwrap();
    // The local +y axis points along world -x, so the cube spans world x in [-400, 0].
    check(&solid, DVec3::new(100.0, 0.0, 0.0), 100.0, DVec3::X, 1e-9);
    check(
        &solid,
        DVec3::new(-300.0, 0.0, 0.0),
        -100.0,
        DVec3::NEG_X,
        1e-9,
    );
}

#[test]
fn normal_matches_the_finite_difference_gradient() {
    let step = 1e-4;
    let probes = [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ];
    for solid in all_kinds() {
        let mut checked = 0;
        for i in 0..4000_u64 {
            let p = DVec3::new(
                ((i * 7919) % 613) as f64 - 306.5,
                ((i * 104_729) % 577) as f64 - 250.5,
                ((i * 1_299_709) % 541) as f64 - 270.5,
            ) * 1.01;
            let n = solid.signed_distance(p).normal;
            // A crease lies within 5 mm when the normal changes sharply nearby.
            let smooth = probes
                .iter()
                .all(|o| solid.signed_distance(p + 5.0 * *o).normal.dot(n) > 0.95);
            if !smooth {
                continue;
            }
            let mut gradient = DVec3::ZERO;
            for (axis, o) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().enumerate() {
                let hi = solid.signed_distance(p + step * o).distance;
                let lo = solid.signed_distance(p - step * o).distance;
                gradient[axis] = (hi - lo) / (2.0 * step);
            }
            assert!((gradient - n).length() < 1e-5, "{solid:?} {p:?}");
            assert!((n.length() - 1.0).abs() < 1e-12);
            checked += 1;
            if checked == 20 {
                break;
            }
        }
        assert_eq!(checked, 20, "{solid:?}");
    }
}

#[test]
fn surface_points_have_zero_distance() {
    for solid in all_kinds() {
        let target = solid.bounds().centre();
        for dir in [
            DVec3::new(1.0, 0.3, 0.2),
            DVec3::new(-0.4, 1.0, 0.1),
            DVec3::new(0.2, -0.7, 1.0),
            DVec3::new(-1.0, -0.5, -0.8),
        ] {
            let ray = Ray3::new(target + 2000.0 * dir.normalize(), -dir).unwrap();
            let t = solid.ray_hit(&ray).expect("ray toward the centre hits");
            let d = solid.signed_distance(ray.at(t));
            assert!(d.distance.abs() < 1e-9, "{solid:?}: {}", d.distance);
        }
    }
}

/// The centre of a 100 x 200 x 200 mm box is nearest the two x faces, so the normal is +X.
#[test]
fn box_centre_normal_is_the_nearest_face() {
    let solid = plain(
        SolidShape::Cuboid {
            width: 100.0,
            height: 200.0,
            depth: 200.0,
        },
        DVec3::ZERO,
    );
    check(&solid, DVec3::new(0.0, 100.0, 0.0), -50.0, DVec3::X, 1e-9);
}

/// On a cone axis the normal is the base normal when the base is nearest and +Y when the slant
/// is strictly nearer.
#[test]
fn cone_axis_normal_follows_the_nearest_edge() {
    let solid = plain(
        SolidShape::Cone {
            radius: 100.0,
            height: 200.0,
        },
        DVec3::ZERO,
    );
    check(&solid, DVec3::new(0.0, 10.0, 0.0), -10.0, -DVec3::Y, 1e-9);
    let slant = 100.0 * 50.0 / 100.0_f64.hypot(200.0);
    check(&solid, DVec3::new(0.0, 150.0, 0.0), -slant, DVec3::Y, 1e-9);
}
