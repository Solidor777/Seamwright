// SPDX-License-Identifier: GPL-3.0-only
//! Closed-form ray hits on the exact solids.

use super::{Ray3, Solid, SolidShape, capsule_half_axis, rotation_matrix};
use glam::DVec3;

/// The roots of `a t^2 + 2 b t + c = 0`, using the cancellation-free form `q = -(b + sign(b)
/// sqrt(disc))`, `t = q / a` and `t = c / q`. Non-finite roots (a vanishing `a` or `q`) are
/// dropped.
fn quadratic_roots(a: f64, b: f64, c: f64) -> impl Iterator<Item = f64> {
    let disc = b * b - a * c;
    let roots = if disc < 0.0 {
        [f64::NAN, f64::NAN]
    } else {
        let q = -(b + disc.sqrt().copysign(b));
        [q / a, c / q]
    };
    roots.into_iter().filter(|t| t.is_finite())
}

/// The smallest non-negative value, if any.
fn nearest(ts: impl IntoIterator<Item = f64>) -> Option<f64> {
    ts.into_iter().filter(|t| *t >= 0.0).reduce(f64::min)
}

/// The nearest hit of the ray with the sphere of `radius` centred on `centre`, restricted to the
/// points whose local y satisfies `keep`.
fn sphere_roots(
    o: DVec3,
    d: DVec3,
    centre: DVec3,
    radius: f64,
    keep: impl Fn(f64) -> bool,
) -> Vec<f64> {
    let m = o - centre;
    quadratic_roots(d.dot(d), m.dot(d), m.dot(m) - radius * radius)
        .filter(|t| keep(o.y + t * d.y))
        .collect()
}

/// The entry or exit parameter of the ray against the box `min`..`max` (slab test).
fn cuboid(o: DVec3, d: DVec3, min: DVec3, max: DVec3) -> Option<f64> {
    let (mut t_near, mut t_far) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in 0..3 {
        if d[i] == 0.0 {
            if o[i] < min[i] || o[i] > max[i] {
                return None;
            }
            continue;
        }
        let (t1, t2) = ((min[i] - o[i]) / d[i], (max[i] - o[i]) / d[i]);
        t_near = t_near.max(t1.min(t2));
        t_far = t_far.min(t1.max(t2));
    }
    if t_far < 0.0 || t_near > t_far {
        None
    } else if t_near >= 0.0 {
        Some(t_near)
    } else {
        Some(t_far)
    }
}

/// The nearest hit with a capsule of cylinder half length `half` and radius `radius`.
fn capsule(o: DVec3, d: DVec3, half: f64, radius: f64) -> Option<f64> {
    let side = quadratic_roots(
        d.x * d.x + d.z * d.z,
        o.x * d.x + o.z * d.z,
        o.x * o.x + o.z * o.z - radius * radius,
    )
    .filter(|t| (o.y + t * d.y).abs() <= half);
    let top = sphere_roots(o, d, DVec3::new(0.0, half, 0.0), radius, |y| y >= half);
    let bottom = sphere_roots(o, d, DVec3::new(0.0, -half, 0.0), radius, |y| y <= -half);
    nearest(side.chain(top).chain(bottom))
}

/// The nearest hit with a cone of base `radius` and `height`: the side quadric limited to
/// 0 <= y <= height, and the base disc.
fn cone(o: DVec3, d: DVec3, radius: f64, height: f64) -> Option<f64> {
    let k2 = (radius / height).powi(2);
    let (ow, dw) = (height - o.y, -d.y);
    let side = quadratic_roots(
        d.x * d.x + d.z * d.z - k2 * dw * dw,
        o.x * d.x + o.z * d.z - k2 * ow * dw,
        o.x * o.x + o.z * o.z - k2 * ow * ow,
    )
    .filter(|t| (0.0..=height).contains(&(o.y + t * d.y)));
    let base = (d.y != 0.0)
        .then_some(-o.y / d.y)
        .filter(|t| {
            let (x, z) = (o.x + t * d.x, o.z + t * d.z);
            x * x + z * z <= radius * radius
        })
        .into_iter();
    nearest(side.chain(base))
}

/// See `Solid::ray_hit`.
pub(super) fn ray_hit(solid: &Solid, ray: &Ray3) -> Option<f64> {
    // The scale is uniform, so dividing the direction by it keeps `t` in world units.
    let inverse = rotation_matrix(solid.rotation).transpose();
    let o = inverse * (ray.origin - solid.position) / solid.scale;
    let d = inverse * ray.dir / solid.scale;
    match solid.shape {
        SolidShape::Sphere { radius } => nearest(sphere_roots(o, d, DVec3::ZERO, radius, |_| true)),
        SolidShape::Cuboid {
            width,
            height,
            depth,
        } => cuboid(
            o,
            d,
            DVec3::new(-width / 2.0, 0.0, -depth / 2.0),
            DVec3::new(width / 2.0, height, depth / 2.0),
        ),
        SolidShape::Capsule { radius, height } => {
            capsule(o, d, capsule_half_axis(radius, height), radius)
        }
        SolidShape::Cone { radius, height } => cone(o, d, radius, height),
    }
}
