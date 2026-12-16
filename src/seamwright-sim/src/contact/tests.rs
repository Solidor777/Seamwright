// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the penalty and friction energies against central finite differences.

use super::{
    Friction, MAX_PUSH_M, deepest_on_edge, deepest_on_triangle, gap, is_deepest_toward, penalty,
    targets,
};
use crate::COTTON;
use glam::{DMat3, DVec3, dvec3};
use seamwright_geom::{Solid, SolidShape};

/// The finite difference step, metres.
const H: f64 = 1.0e-7;

/// The vertex mass used throughout, kilograms.
const MASS: f64 = 1.0e-3;

/// A solid at the origin of its frame, unscaled and unrotated.
fn solid(shape: SolidShape, position: DVec3) -> Solid {
    Solid::new(shape, position, DVec3::ZERO, 1.0).unwrap()
}

/// Each primitive kind with a surface point (millimetres) and the outward normal there.
fn cases() -> Vec<(Solid, DVec3, DVec3)> {
    let cube = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    let sphere_normal = dvec3(1.0, 2.0, 2.0) / 3.0;
    vec![
        (solid(cube, DVec3::ZERO), dvec3(30.0, 200.0, 20.0), DVec3::Y),
        (
            solid(SolidShape::Sphere { radius: 150.0 }, dvec3(0.0, 150.0, 0.0)),
            dvec3(0.0, 150.0, 0.0) + sphere_normal * 150.0,
            sphere_normal,
        ),
        (
            solid(
                SolidShape::Capsule {
                    radius: 50.0,
                    height: 200.0,
                },
                DVec3::ZERO,
            ),
            dvec3(50.0, 30.0, 0.0),
            DVec3::X,
        ),
        (
            solid(
                SolidShape::Cone {
                    radius: 100.0,
                    height: 200.0,
                },
                DVec3::ZERO,
            ),
            dvec3(50.0, 100.0, 0.0),
            dvec3(2.0, 1.0, 0.0) / 5.0_f64.sqrt(),
        ),
    ]
}

/// The central difference of `f` along each axis at `x`.
fn numeric_gradient(f: impl Fn(DVec3) -> f64, x: DVec3) -> DVec3 {
    let mut g = DVec3::ZERO;
    for axis in 0..3 {
        let mut step = DVec3::ZERO;
        step[axis] = H;
        g[axis] = (f(x + step) - f(x - step)) / (2.0 * H);
    }
    g
}

/// The central difference of the vector function `f` as a matrix with the derivative along
/// axis `c` in column `c`.
fn numeric_jacobian(f: impl Fn(DVec3) -> DVec3, x: DVec3) -> DMat3 {
    let mut cols = [DVec3::ZERO; 3];
    for (axis, col) in cols.iter_mut().enumerate() {
        let mut step = DVec3::ZERO;
        step[axis] = H;
        *col = (f(x + step) - f(x - step)) / (2.0 * H);
    }
    DMat3::from_cols(cols[0], cols[1], cols[2])
}

/// The largest absolute entry of `m`.
fn max_entry(m: DMat3) -> f64 {
    m.to_cols_array()
        .iter()
        .fold(0.0, |a, b| f64::max(a, b.abs()))
}

#[test]
fn penalty_is_zero_beyond_the_thickness() {
    for (s, surface, normal) in cases() {
        let x = (surface + normal * 3.0) / 1000.0;
        let p = penalty(&[s], x, MASS, &[0.002]);
        assert_eq!(p.energy, 0.0);
        assert_eq!(p.gradient, DVec3::ZERO);
        assert_eq!(p.hessian, DMat3::ZERO);
    }
}

#[test]
fn penalty_gradient_matches_finite_differences_on_every_kind() {
    for (s, surface, normal) in cases() {
        for offset_mm in [1.0, -10.0] {
            let x = (surface + normal * offset_mm) / 1000.0;
            let p = penalty(&[s], x, MASS, &[0.002]);
            assert!(p.energy > 0.0);
            let numeric = numeric_gradient(|y| penalty(&[s], y, MASS, &[0.002]).energy, x);
            assert!(
                (numeric - p.gradient).length() < 1e-5 * (1.0 + p.gradient.length()),
                "{:?}: {numeric} vs {}",
                s.shape(),
                p.gradient
            );
        }
    }
}

#[test]
fn penalty_hessian_matches_finite_differences_on_a_flat_face() {
    let (s, surface, normal) = cases().remove(0);
    for offset_mm in [1.0, -10.0] {
        let x = (surface + normal * offset_mm) / 1000.0;
        let p = penalty(&[s], x, MASS, &[0.002]);
        let numeric = numeric_jacobian(|y| penalty(&[s], y, MASS, &[0.002]).gradient, x);
        assert!(max_entry(numeric - p.hessian) < 1e-4 * max_entry(p.hessian));
    }
}

/// A friction term against the cube top with the vertex resting 1 mm above it, and the start
/// position.
fn friction_on_the_cube() -> (Friction, DVec3) {
    let (s, surface, normal) = cases().remove(0);
    let start = (surface + normal) / 1000.0;
    let list = Friction::lagged(&[s], start, MASS, &COTTON, 1.0 / 240.0, &[0.002]);
    assert_eq!(list.len(), 1);
    (list.into_iter().next().unwrap(), start)
}

/// Slip vectors in the tangent plane of the cube top, metres: two below the smoothing length
/// (about 4.2e-6 m) and two above it.
fn slips() -> [DVec3; 4] {
    [
        dvec3(1.0e-6, 0.0, 0.5e-6),
        dvec3(-2.0e-6, 0.0, 1.5e-6),
        dvec3(3.0e-5, 0.0, -2.0e-5),
        dvec3(-1.0e-4, 0.0, 5.0e-5),
    ]
}

#[test]
fn friction_gradient_and_hessian_match_finite_differences() {
    let (f, start) = friction_on_the_cube();
    for slip in slips() {
        let x = start + slip;
        let g = f.gradient(x);
        // Central differences truncate at about h^2 f'''/6, a few parts in 1e4 below the smoothing
        // length.
        let numeric_g = numeric_gradient(|y| f.energy(y), x);
        assert!(
            (numeric_g - g).length() < 1e-3 * g.length(),
            "{slip}: {numeric_g} vs {g}"
        );
        let h = f.hessian(x);
        let numeric_h = numeric_jacobian(|y| f.gradient(y), x);
        assert!(max_entry(numeric_h - h) < 1e-3 * max_entry(h));
    }
}

#[test]
fn friction_hessian_is_positive_semi_definite() {
    let (f, start) = friction_on_the_cube();
    let probes = [
        dvec3(1.0, 0.0, 0.0),
        dvec3(0.0, 1.0, 0.0),
        dvec3(0.0, 0.0, 1.0),
        dvec3(1.0, 1.0, -1.0),
        dvec3(-0.3, 0.8, 0.5),
        dvec3(0.7, -0.2, 0.9),
    ];
    let mut slips = slips().to_vec();
    slips.push(DVec3::ZERO);
    for slip in slips {
        let h = f.hessian(start + slip);
        assert!(max_entry(h - h.transpose()) <= 1e-12 * max_entry(h));
        for v in probes {
            assert!(v.dot(h * v) >= -1e-9 * max_entry(h));
        }
    }
}

#[test]
fn friction_opposes_tangential_slip() {
    let (f, start) = friction_on_the_cube();
    for slip in slips() {
        assert!(f.gradient(start + slip).dot(slip) > 0.0);
    }
    assert_eq!(f.gradient(start), DVec3::ZERO);
}

#[test]
fn the_target_is_the_thickness_near_the_surface_and_one_push_out_when_deep() {
    let (s, surface, normal) = cases().remove(0);
    let near = (surface + normal * 1.5) / 1000.0;
    assert_eq!(targets(&[s], near, 0.002)[0], 0.002);
    let deep = (surface - normal * 50.0) / 1000.0;
    let target = targets(&[s], deep, 0.002)[0];
    assert!((target - (-0.050 + MAX_PUSH_M)).abs() < 1e-12, "{target}");
}

#[test]
fn friction_acts_only_on_a_vertex_outside_the_solid_within_the_thickness() {
    let (s, surface, normal) = cases().remove(0);
    for (offset_mm, count) in [(1.0, 1), (-1.0, 0), (-50.0, 0), (3.0, 0)] {
        let start = (surface + normal * offset_mm) / 1000.0;
        let list = Friction::lagged(
            &[s],
            start,
            MASS,
            &COTTON,
            1.0 / 240.0,
            &targets(&[s], start, 0.002),
        );
        assert_eq!(list.len(), count, "{offset_mm} mm from the surface");
    }
}

/// A vertex mass in kilograms and a world x, z that keep a floor test away from every solid.
const FLOOR_MASS: f64 = MASS;

#[test]
fn the_floor_pushes_a_vertex_inside_its_thickness_up() {
    let x = dvec3(0.0, 0.001, 0.0);
    let t = targets(&[], x, 0.002);
    let p = penalty(&[], x, FLOOR_MASS, &t);
    assert!(p.energy > 0.0);
    assert!(p.gradient.y < 0.0, "{}", p.gradient);
    assert_eq!(p.gradient.x, 0.0);
}

#[test]
fn the_floor_leaves_a_vertex_above_its_thickness_alone() {
    let x = dvec3(0.0, 0.005, 0.0);
    let t = targets(&[], x, 0.002);
    let p = penalty(&[], x, FLOOR_MASS, &t);
    assert_eq!(p.energy, 0.0);
    assert_eq!(p.gradient, DVec3::ZERO);
}

#[test]
fn friction_on_the_floor_opposes_slip() {
    let start = dvec3(0.0, 0.001, 0.0);
    let t = targets(&[], start, 0.002);
    let list = Friction::lagged(&[], start, MASS, &COTTON, 1.0 / 240.0, &t);
    assert_eq!(list.len(), 1);
    for slip in [dvec3(3.0e-5, 0.0, -2.0e-5), dvec3(-1.0e-6, 0.0, 0.5e-6)] {
        assert!(list[0].gradient(start + slip).dot(slip) > 0.0);
    }
}

#[test]
fn the_floor_is_an_obstacle_in_a_scene_without_primitives() {
    assert_eq!(targets(&[], dvec3(0.0, 0.5, 0.0), 0.002).len(), 1);
}

#[test]
fn the_floor_target_rises_one_push_at_a_time_from_below() {
    let t = targets(&[], dvec3(0.0, -0.020, 0.0), 0.002);
    assert!((t[0] - (-0.020 + MAX_PUSH_M)).abs() < 1e-12);
}

/// Each primitive kind with the point (millimetres) at which its most convex feature lies: a cube
/// corner, the cone tip and the poles of the capsule and the sphere.
fn feature_cases() -> Vec<(Solid, DVec3)> {
    let cube = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    vec![
        (solid(cube, DVec3::ZERO), dvec3(100.0, 200.0, 100.0)),
        (
            solid(
                SolidShape::Cone {
                    radius: 100.0,
                    height: 200.0,
                },
                DVec3::ZERO,
            ),
            dvec3(0.0, 200.0, 0.0),
        ),
        (
            solid(
                SolidShape::Capsule {
                    radius: 50.0,
                    height: 200.0,
                },
                DVec3::ZERO,
            ),
            dvec3(0.0, 100.0, 0.0),
        ),
        (
            solid(SolidShape::Sphere { radius: 150.0 }, dvec3(0.0, 150.0, 0.0)),
            dvec3(0.0, 300.0, 0.0),
        ),
    ]
}

/// Edges as offsets in millimetres from a feature: across it, through the solid, flat above it, far
/// from it, along the solid's side, and 5 mm above the top face of a cuboid (the face lies on the
/// plane of the feature).
const EDGE_OFFSETS: [([f64; 3], [f64; 3]); 6] = [
    ([-30.0, 10.0, 0.0], [30.0, 10.0, 0.0]),
    ([-20.0, -20.0, -20.0], [20.0, 20.0, 20.0]),
    ([10.0, 10.0, 10.0], [60.0, 10.0, 10.0]),
    ([0.0, 60.0, 0.0], [40.0, 80.0, 0.0]),
    ([-5.0, -40.0, 0.0], [-5.0, 15.0, 0.0]),
    ([-70.0, 5.0, -20.0], [-20.0, 5.0, -70.0]),
];

/// Triangles as offsets in millimetres from a feature: over it, dipping 3 mm into it, tilted across
/// it with a corner 5 mm below it, far from it, standing on its side, and flat on the top face of
/// a cuboid (the face lies on the plane of the feature).
const TRIANGLE_OFFSETS: [[[f64; 3]; 3]; 6] = [
    [[-30.0, 8.0, -30.0], [30.0, 8.0, -30.0], [0.0, 8.0, 40.0]],
    [[-30.0, -3.0, -30.0], [30.0, -3.0, -30.0], [0.0, -3.0, 40.0]],
    [[-40.0, -5.0, 0.0], [40.0, -5.0, 0.0], [0.0, 30.0, 0.0]],
    [[0.0, 80.0, 0.0], [30.0, 80.0, 0.0], [0.0, 80.0, 30.0]],
    [[-30.0, -6.0, 5.0], [30.0, -6.0, 5.0], [0.0, 20.0, 5.0]],
    [
        [-90.0, 0.0, -90.0],
        [-30.0, 0.0, -90.0],
        [-60.0, 0.0, -30.0],
    ],
];

/// The point at `offset` millimetres from `feature` (millimetres), in metres.
fn at(feature: DVec3, offset: [f64; 3]) -> DVec3 {
    (feature + DVec3::from_array(offset)) / 1000.0
}

/// The smallest signed distance on the segment from `a` to `b` (metres) over 2001 samples.
fn dense_edge(solid: &Solid, a: DVec3, b: DVec3) -> f64 {
    (0..=2000)
        .map(|i| gap(&[*solid], 0, a.lerp(b, i as f64 / 2000.0)).0)
        .fold(f64::INFINITY, f64::min)
}

/// The deepest distance of the triangle `c` (metres) as the solver finds it: the smaller of the
/// triangle's own search and the searches of its three edges, because the triangle search can stop
/// short of a deepest point that lies on an edge.
fn found_in_triangle(solid: &Solid, c: [DVec3; 3]) -> (f64, f64) {
    let (_, d) = deepest_on_triangle(&[*solid], 0, c);
    let edges = (0..3)
        .map(|i| deepest_on_edge(&[*solid], 0, c[i], c[(i + 1) % 3]).1)
        .fold(f64::INFINITY, f64::min);
    (d.min(edges), dense_triangle(solid, c))
}

/// The smallest signed distance in the triangle `c` (metres) over a grid of 300 divisions a side.
fn dense_triangle(solid: &Solid, c: [DVec3; 3]) -> f64 {
    let n = 300;
    let mut min = f64::INFINITY;
    for i in 0..=n {
        for j in 0..=n - i {
            let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
            min = min.min(gap(&[*solid], 0, c[0] * (1.0 - u - v) + c[1] * u + c[2] * v).0);
        }
    }
    min
}

#[test]
fn the_deepest_point_of_an_edge_agrees_with_dense_sampling_on_every_kind() {
    // Pass: on 6 edges at each of the 4 kinds (across a corner or tip, through the solid, flat
    // above it, far away, along its side, 5 mm above the top face of a cuboid) the distance at the point the search returns is within
    // 0.05 mm of the smallest of 2001 samples, and the point lies on the edge at that distance.
    // Measured: the largest difference is 0.025 mm.
    for (s, feature) in feature_cases() {
        for (a, b) in EDGE_OFFSETS {
            let (a, b) = (at(feature, a), at(feature, b));
            let (t, d) = deepest_on_edge(&[s], 0, a, b);
            let dense = dense_edge(&s, a, b);
            assert!((d - dense).abs() < 5e-5, "search {d} m, dense {dense} m");
            assert!((gap(&[s], 0, a.lerp(b, t)).0 - d).abs() < 1e-12);
        }
    }
}

#[test]
fn the_deepest_point_of_a_triangle_agrees_with_dense_sampling_on_every_kind() {
    // Pass: on 6 triangles at each of the 4 kinds (over a corner or tip, dipping 3 mm into it,
    // tilted across it, far away, on its side, flat on the top face of a cuboid) the smaller of the triangle's search and its three edges'
    // searches is within 0.2 mm of the smallest of 45,451 grid points, the weights add up to 1 and are not negative.
    // Measured: the largest difference is 0.117 mm.
    for (s, feature) in feature_cases() {
        for offsets in TRIANGLE_OFFSETS {
            let c = offsets.map(|o| at(feature, o));
            let (w, _) = deepest_on_triangle(&[s], 0, c);
            let (d, dense) = found_in_triangle(&s, c);
            assert!((d - dense).abs() < 2e-4, "search {d} m, dense {dense} m");
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(w.iter().all(|&v| v >= 0.0));
        }
    }
}

#[test]
fn the_shortcut_finds_the_point_the_search_finds() {
    // Pass: wherever the shortcut names an end of an edge, a corner of a triangle, or the deepest
    // point of an edge of a triangle as the element's deepest point, the search's distance is within
    // 0.05 mm (edges) or 0.2 mm (triangles) of the distance at that point. The cases are those of
    // the search tests. Measured: 51 cases name a deepest point; the largest difference is 0.025 mm.
    let mut named = 0;
    for (s, feature) in feature_cases() {
        let solids = [s];
        for (a, b) in EDGE_OFFSETS {
            let (pa, pb) = (at(feature, a), at(feature, b));
            let (da, na) = gap(&solids, 0, pa);
            let (db, nb) = gap(&solids, 0, pb);
            let (_, d) = deepest_on_edge(&solids, 0, pa, pb);
            if is_deepest_toward(pa, na, &[pb]) {
                named += 1;
                assert!((d - da).abs() < 5e-5, "search {d} m, end {da} m");
            }
            if is_deepest_toward(pb, nb, &[pa]) {
                named += 1;
                assert!((d - db).abs() < 5e-5, "search {d} m, end {db} m");
            }
        }
        for offsets in TRIANGLE_OFFSETS {
            let c = offsets.map(|o| at(feature, o));
            let (d, _) = found_in_triangle(&s, c);
            for i in 0..3 {
                let (di, ni) = gap(&solids, 0, c[i]);
                if is_deepest_toward(c[i], ni, &[c[(i + 1) % 3], c[(i + 2) % 3]]) {
                    named += 1;
                    assert!((d - di).abs() < 2e-4, "search {d} m, corner {di} m");
                }
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                let (t, de) = deepest_on_edge(&solids, 0, c[j], c[k]);
                let p = c[j].lerp(c[k], t);
                if is_deepest_toward(p, gap(&solids, 0, p).1, &[c[i]]) {
                    named += 1;
                    assert!((d - de).abs() < 2e-4, "search {d} m, edge point {de} m");
                }
            }
        }
    }
    assert!(named > 20, "only {named} cases named a deepest point");
}
