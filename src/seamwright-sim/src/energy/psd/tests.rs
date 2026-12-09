// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the positive semi-definite projection.

use super::{project_psd, symmetric_eigen};

/// A rotation of the 3-space by 0.7 radians about the axis (1, 2, 3) normalised, as columns.
fn rotation() -> [[f64; 3]; 3] {
    let glam_rotation = glam::DMat3::from_axis_angle(glam::dvec3(1.0, 2.0, 3.0).normalize(), 0.7);
    let mut m = [[0.0; 3]; 3];
    for (r, row) in m.iter_mut().enumerate() {
        for (c, entry) in row.iter_mut().enumerate() {
            *entry = glam_rotation.col(c)[r];
        }
    }
    m
}

/// R diag(d) R^T for the rotation above.
fn rotated(d: [f64; 3]) -> [[f64; 3]; 3] {
    let r = rotation();
    let mut m = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = (0..3).map(|k| r[i][k] * d[k] * r[j][k]).sum();
        }
    }
    m
}

/// The eigenvalues of `m` in ascending order.
fn sorted_eigenvalues(m: &[[f64; 3]; 3]) -> [f64; 3] {
    let mut values = symmetric_eigen(m).0;
    values.sort_by(f64::total_cmp);
    values
}

#[test]
fn project_psd_keeps_a_positive_matrix() {
    let original = rotated([2.0, 0.5, 3.0]);
    let mut projected = original;
    project_psd(&mut projected);
    assert_eq!(projected, original);
}

#[test]
fn project_psd_clamps_negative_eigenvalues() {
    let mut matrix = rotated([2.0, -1.0, 3.0]);
    project_psd(&mut matrix);
    let values = sorted_eigenvalues(&matrix);
    for (value, expected) in values.iter().zip([0.0, 2.0, 3.0]) {
        assert!((value - expected).abs() < 1e-12, "{values:?}");
    }
}
