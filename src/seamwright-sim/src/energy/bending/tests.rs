// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the hinge bending energy.

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};

use super::{Hinge, hinges};
use crate::mesh::{PieceRings, mesh_rings};

/// The central finite-difference step, metres.
const STEP_M: f64 = 1e-7;

/// A deterministic value in [-0.5, 0.5) for the index `i`.
fn noise(i: usize) -> f64 {
    ((i * i * 37 + i * 101 + 13) % 997) as f64 / 997.0 - 0.5
}

/// Vertices of a 3 by 3 grid with 50 mm spacing, metres.
fn grid() -> Vec<DVec2> {
    (0..9)
        .map(|i| dvec2((i % 3) as f64 * 0.05, (i / 3) as f64 * 0.05))
        .collect()
}

/// Two triangles per grid cell, eight in all.
fn grid_triangles() -> Vec<[u32; 3]> {
    let mut triangles = Vec::new();
    for row in 0..2 {
        for col in 0..2 {
            let a = row * 3 + col;
            triangles.push([a, a + 1, a + 4]);
            triangles.push([a, a + 4, a + 3]);
        }
    }
    triangles
}

/// The grid hinges at a bending stiffness of `bending_n_m`.
fn grid_hinges(bending_n_m: f64) -> Vec<Hinge> {
    hinges(&grid_triangles(), &grid(), bending_n_m)
}

/// The total bending energy of `x`.
fn total(hinges: &[Hinge], x: &[DVec3]) -> f64 {
    hinges.iter().map(|h| h.energy(x)).sum()
}

/// The grid lifted into 3D with the out-of-plane offsets `lift`, metres.
fn lifted(lift: f64) -> Vec<DVec3> {
    grid()
        .iter()
        .enumerate()
        .map(|(i, p)| p.extend(lift * noise(i)))
        .collect()
}

#[test]
fn bending_energy_is_zero_for_any_flat_configuration() {
    let hinges = grid_hinges(4.5e-6);
    assert_eq!(hinges.len(), 8);
    // The quadratic form cancels terms of size q |x|^2, so its rounding error is about 1e-16 of the
    // energy of a bent state of similar size; the tolerance is 1e-12 of that energy.
    let tolerance = 1e-12 * total(&hinges, &lifted(0.02));
    let rest: Vec<DVec3> = grid().iter().map(|p| p.extend(0.0)).collect();
    assert!(
        total(&hinges, &rest).abs() <= tolerance,
        "{}",
        total(&hinges, &rest)
    );
    let turn = DMat3::from_rotation_z(0.9);
    let moved: Vec<DVec3> = rest
        .iter()
        .map(|p| turn * *p + dvec3(0.4, -0.1, 0.0))
        .collect();
    assert!(
        total(&hinges, &moved).abs() <= tolerance,
        "{}",
        total(&hinges, &moved)
    );
    let tilted = DMat3::from_axis_angle(dvec3(1.0, 2.0, 3.0).normalize(), 1.1);
    let moved: Vec<DVec3> = rest
        .iter()
        .map(|p| tilted * *p + dvec3(0.4, -0.1, 0.2))
        .collect();
    assert!(
        total(&hinges, &moved).abs() <= tolerance,
        "{}",
        total(&hinges, &moved)
    );
}

/// A 3 by 3 vertex mesh with irregular spacing, so every triangle is scalene, metres.
fn scalene_vertices() -> Vec<DVec2> {
    vec![
        dvec2(0.000, 0.000),
        dvec2(0.061, 0.007),
        dvec2(0.127, -0.011),
        dvec2(-0.013, 0.052),
        dvec2(0.058, 0.071),
        dvec2(0.119, 0.044),
        dvec2(0.009, 0.109),
        dvec2(0.067, 0.133),
        dvec2(0.131, 0.098),
    ]
}

#[test]
fn bending_energy_is_zero_for_a_scalene_mesh_at_rest_and_under_rigid_motion() {
    let rest2 = scalene_vertices();
    let hinges = hinges(&grid_triangles(), &rest2, 4.5e-6);
    assert_eq!(hinges.len(), 8);
    let bent: Vec<DVec3> = rest2
        .iter()
        .enumerate()
        .map(|(i, p)| p.extend(0.02 * noise(i)))
        .collect();
    let tolerance = 1e-11 * total(&hinges, &bent);
    assert!(tolerance > 0.0);
    let rest: Vec<DVec3> = rest2.iter().map(|p| p.extend(0.0)).collect();
    assert!(
        total(&hinges, &rest).abs() <= tolerance,
        "{}",
        total(&hinges, &rest)
    );
    let tilted = DMat3::from_axis_angle(dvec3(1.0, 2.0, 3.0).normalize(), 1.1);
    let moved: Vec<DVec3> = rest
        .iter()
        .map(|p| tilted * *p + dvec3(0.4, -0.1, 0.2))
        .collect();
    assert!(
        total(&hinges, &moved).abs() <= tolerance,
        "{}",
        total(&hinges, &moved)
    );
}

#[test]
fn bending_gradient_and_hessian_match_finite_differences() {
    let hinges = grid_hinges(4.5e-6);
    let x = lifted(0.02);
    for hinge in &hinges {
        let g = hinge.gradient(&x);
        let h = hinge.hessian();
        for (i, &v) in hinge.vertices.iter().enumerate() {
            for axis in 0..3 {
                let (mut plus, mut minus) = (x.clone(), x.clone());
                plus[v as usize][axis] += STEP_M;
                minus[v as usize][axis] -= STEP_M;
                let numeric = (hinge.energy(&plus) - hinge.energy(&minus)) / (2.0 * STEP_M);
                let scale = g.iter().map(|w| w.abs().max_element()).fold(0.0, f64::max);
                assert!(
                    (numeric - g[i][axis]).abs() <= 1e-6 * scale,
                    "gradient {numeric} {} {scale}",
                    g[i][axis]
                );
                let (gp, gm) = (hinge.gradient(&plus), hinge.gradient(&minus));
                let top = h.iter().flatten().fold(0.0_f64, |a, b| a.max(b.abs()));
                for (k, (p, m)) in gp.iter().zip(&gm).enumerate() {
                    let numeric = (p[axis] - m[axis]) / (2.0 * STEP_M);
                    assert!((numeric - h[k][i]).abs() <= 1e-5 * top, "hessian");
                }
            }
        }
    }
}

#[test]
fn a_sheet_bent_onto_a_cylinder_costs_the_continuous_energy() {
    // Energy per area of a cylinder of curvature kappa is B kappa^2 / 2 (continuous plate bending).
    let kappa_per_m = 5.0;
    let bending_n_m = 4.5e-6;
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(100.0, 0.0),
            dvec2(100.0, 80.0),
            dvec2(0.0, 80.0),
        ],
        holes: vec![],
        lines: vec![],
    };
    let mesh = mesh_rings(&rings, 20.0).unwrap();
    let rest: Vec<DVec2> = mesh.vertices.iter().map(|p| *p * 1e-3).collect();
    let radius_m = 1.0 / kappa_per_m;
    let bent: Vec<DVec3> = rest
        .iter()
        .map(|p| {
            let angle = p.x / radius_m;
            dvec3(radius_m * angle.sin(), p.y, radius_m * (1.0 - angle.cos()))
        })
        .collect();
    let hinges = hinges(&mesh.triangles, &rest, bending_n_m);
    let area_m2 = 0.1 * 0.08;
    let expected = 0.5 * bending_n_m * kappa_per_m * kappa_per_m * area_m2;
    let measured = total(&hinges, &bent);
    assert!(
        (measured - expected).abs() <= 0.05 * expected,
        "measured {measured} J, expected {expected} J"
    );
}

#[test]
fn bending_energy_scales_with_the_stiffness() {
    let x = lifted(0.02);
    let single = total(&grid_hinges(1.0e-6), &x);
    let triple = total(&grid_hinges(3.0e-6), &x);
    assert!(single > 0.0);
    assert!((triple - 3.0 * single).abs() <= 1e-9 * triple);
}

#[test]
fn a_boundary_edge_is_no_hinge() {
    let rest = vec![
        dvec2(0.0, 0.0),
        dvec2(0.1, 0.0),
        dvec2(0.0, 0.1),
        dvec2(0.1, 0.1),
    ];
    assert_eq!(hinges(&[[0, 1, 2]], &rest, 1.0).len(), 0);
    let two = hinges(&[[0, 1, 2], [1, 3, 2]], &rest, 1.0);
    assert_eq!(two.len(), 1);
    assert_eq!(two[0].vertices[..2], [1, 2]);
}
