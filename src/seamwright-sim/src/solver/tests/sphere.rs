// SPDX-License-Identifier: GPL-3.0-only
//! A square of fabric dropped over a sphere on the ground comes to rest draped over it.

use glam::dvec3;
use seamwright_geom::{Solid, SolidShape};

use super::{horizontal_square_over, min_signed_distance, steps_to_settle};

#[test]
fn sheet_drapes_over_a_sphere_and_settles() {
    // Pass: settled within 2400 steps (10 s); every vertex has signed distance >= -0.5 mm; the
    // vertex nearest the sheet centre has y within 1.5 mm of 302 mm (sphere top plus the 2 mm
    // collision thickness); the drape is mirror-symmetric about each horizontal axis to within
    // |max x + min x| <= 20 mm and |max z + min z| <= 20 mm; the lowest vertex is below y = 150 mm.
    // Measured: the settled offset is about 15 mm. The mesh is not mirror-symmetric (about 104 of
    // 787 vertices have a mirror partner), so the limit is set from that measurement. The x and z
    // extents themselves differ, because the fabric is stiffer along the weft (pattern y, world z)
    // than along the warp (pattern x, world x).
    let ball = Solid::new(
        SolidShape::Sphere { radius: 150.0 },
        dvec3(0.0, 150.0, 0.0),
        dvec3(0.0, 0.0, 0.0),
        1.0,
    )
    .unwrap();
    let (mesh, mut solver) = horizontal_square_over(vec![ball], 500.0, 400.0);
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let now = &solver.positions_mm()[0];
    let min = min_signed_distance(&ball, now);
    assert!(min >= -0.5, "deepest vertex is {min} mm inside");
    let centre = (0..mesh.vertices.len())
        .min_by(|&a, &b| {
            let c = glam::dvec2(250.0, 250.0);
            mesh.vertices[a]
                .distance(c)
                .total_cmp(&mesh.vertices[b].distance(c))
        })
        .unwrap();
    assert!(
        (now[centre].y - 302.0).abs() <= 1.5,
        "centre vertex y {}",
        now[centre].y
    );
    let offset = |f: fn(&glam::DVec3) -> f64| {
        let hi = now.iter().map(f).fold(f64::MIN, f64::max);
        let lo = now.iter().map(f).fold(f64::MAX, f64::min);
        hi + lo
    };
    let (ox, oz) = (offset(|p| p.x), offset(|p| p.z));
    assert!(
        ox.abs() <= 20.0 && oz.abs() <= 20.0,
        "max plus min: x {ox} mm, z {oz} mm"
    );
    let lowest = now.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(lowest < 150.0, "lowest vertex y {lowest} mm");
}
