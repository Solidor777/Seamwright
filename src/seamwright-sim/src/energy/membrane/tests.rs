// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the membrane energy against finite differences and closed forms.

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};

use super::Membrane;
use crate::COTTON;
use crate::Fabric;
use crate::energy::psd::symmetric_eigen;

/// The central finite-difference step, metres.
const STEP_M: f64 = 1e-7;

/// A deterministic value in [-0.5, 0.5) for the index `i`.
fn noise(i: usize) -> f64 {
    ((i * i * 37 + i * 101 + 13) % 997) as f64 / 997.0 - 0.5
}

/// The rest triangle, metres.
fn rest() -> [DVec2; 3] {
    [dvec2(0.0, 0.0), dvec2(0.10, 0.0), dvec2(0.03, 0.08)]
}

/// The rest triangle in the plane z = 0, metres.
fn flat() -> [DVec3; 3] {
    rest().map(|p| p.extend(0.0))
}

/// The membrane of `rest()` of `fabric`.
fn membrane(fabric: &Fabric) -> Membrane {
    Membrane::new(rest(), fabric).unwrap()
}

/// A deformed state: the flat triangle moved by a deterministic offset of up to 10 mm per axis.
fn deformed(seed: usize) -> [DVec3; 3] {
    let mut x = flat();
    for (k, p) in x.iter_mut().enumerate() {
        let i = seed * 9 + k * 3;
        *p += 0.02 * dvec3(noise(i), noise(i + 1), noise(i + 2));
    }
    x
}

/// The largest absolute entry of a gradient.
fn norm(g: &[DVec3; 3]) -> f64 {
    g.iter().map(|v| v.abs().max_element()).fold(0.0, f64::max)
}

#[test]
fn membrane_energy_is_zero_at_rest_and_under_rigid_motion() {
    let m = membrane(&COTTON);
    assert!(m.energy(flat()).abs() < 1e-18);
    let rotation = DMat3::from_axis_angle(dvec3(1.0, 2.0, 3.0).normalize(), 1.1);
    let moved = flat().map(|p| rotation * p + dvec3(0.3, -0.2, 0.5));
    assert!(m.energy(moved).abs() < 1e-18, "{}", m.energy(moved));
}

#[test]
fn membrane_gradient_matches_finite_differences() {
    let m = membrane(&COTTON);
    for seed in 0..10 {
        let x = deformed(seed);
        let g = m.gradient(x);
        let mut error: f64 = 0.0;
        for k in 0..3 {
            for axis in 0..3 {
                let (mut plus, mut minus) = (x, x);
                plus[k][axis] += STEP_M;
                minus[k][axis] -= STEP_M;
                let numeric = (m.energy(plus) - m.energy(minus)) / (2.0 * STEP_M);
                error = error.max((numeric - g[k][axis]).abs());
            }
        }
        assert!(
            error <= 1e-6 * norm(&g),
            "seed {seed}: {error} vs {}",
            norm(&g)
        );
    }
}

#[test]
fn membrane_hessian_matches_finite_differences_of_the_gradient() {
    let m = membrane(&COTTON);
    for seed in 0..10 {
        let x = deformed(seed);
        let h = m.hessian(x);
        let scale = h.iter().flatten().fold(0.0_f64, |a, b| a.max(b.abs()));
        let mut error: f64 = 0.0;
        for l in 0..3 {
            for axis in 0..3 {
                let (mut plus, mut minus) = (x, x);
                plus[l][axis] += STEP_M;
                minus[l][axis] -= STEP_M;
                let (gp, gm) = (m.gradient(plus), m.gradient(minus));
                for k in 0..3 {
                    for r in 0..3 {
                        let numeric = (gp[k][r] - gm[k][r]) / (2.0 * STEP_M);
                        error = error.max((numeric - h[3 * k + r][3 * l + axis]).abs());
                    }
                }
            }
        }
        assert!(error <= 1e-5 * scale, "seed {seed}: {error} vs {scale}");
    }
}

#[test]
fn warp_weft_and_shear_each_scale_their_own_strain() {
    let area = rest_area();
    let only = |warp_n_m, weft_n_m, shear_n_m| Fabric {
        warp_n_m,
        weft_n_m,
        shear_n_m,
        ..COTTON
    };
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs();
    // Stretch x by 1 percent: only E11 = (1.01^2 - 1) / 2 is non-zero.
    let stretched_x = flat().map(|p| dvec3(p.x * 1.01, p.y, 0.0));
    let e11 = 0.5 * (1.01_f64 * 1.01 - 1.0);
    let expected = area * 0.5 * COTTON.warp_n_m * e11 * e11;
    assert!(close(
        membrane(&only(COTTON.warp_n_m, 0.0, 0.0)).energy(stretched_x),
        expected
    ));
    assert!(
        membrane(&only(0.0, COTTON.weft_n_m, COTTON.shear_n_m))
            .energy(stretched_x)
            .abs()
            < 1e-18
    );
    // Stretch y by 1 percent: only E22.
    let stretched_y = flat().map(|p| dvec3(p.x, p.y * 1.01, 0.0));
    let expected = area * 0.5 * COTTON.weft_n_m * e11 * e11;
    assert!(close(
        membrane(&only(0.0, COTTON.weft_n_m, 0.0)).energy(stretched_y),
        expected
    ));
    // Shear x += s y: E11 = 0, E22 = s^2 / 2, E12 = s / 2; the shear term alone is 2 k E12^2.
    let s = 0.05;
    let sheared = flat().map(|p| dvec3(p.x + s * p.y, p.y, 0.0));
    let expected = area * 2.0 * COTTON.shear_n_m * (s / 2.0) * (s / 2.0);
    assert!(close(
        membrane(&only(0.0, 0.0, COTTON.shear_n_m)).energy(sheared),
        expected
    ));
}

/// The rest area of `rest()`, square metres.
fn rest_area() -> f64 {
    0.5 * (rest()[1] - rest()[0])
        .perp_dot(rest()[2] - rest()[0])
        .abs()
}

/// The eigenvalues of a 9x9 matrix, ascending.
fn eigenvalues(m: &[[f64; 9]; 9]) -> Vec<f64> {
    let mut values = symmetric_eigen(m).0.to_vec();
    values.sort_by(f64::total_cmp);
    values
}

#[test]
fn projected_hessian_is_positive_semi_definite_and_exact_when_stretched() {
    let m = membrane(&COTTON);
    let compressed = flat().map(|p| dvec3(0.8 * p.x, 0.8 * p.y, 0.0));
    let exact = eigenvalues(&m.hessian(compressed));
    assert!(
        exact[0] < -1e-3 * exact[8],
        "the compressed Hessian is indefinite: {exact:?}"
    );
    let projected = eigenvalues(&m.projected_hessian(compressed));
    assert!(projected[0] >= -1e-9 * projected[8], "{projected:?}");
    let stretched = flat().map(|p| dvec3(1.2 * p.x, 1.1 * p.y, 0.0));
    let (h, p) = (m.hessian(stretched), m.projected_hessian(stretched));
    let scale = h.iter().flatten().fold(0.0_f64, |a, b| a.max(b.abs()));
    for i in 0..9 {
        for j in 0..9 {
            assert!((h[i][j] - p[i][j]).abs() <= 1e-9 * scale, "{i} {j}");
        }
    }
}
