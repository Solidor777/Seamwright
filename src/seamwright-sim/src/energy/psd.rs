// SPDX-License-Identifier: GPL-3.0-only
//! Projection of a symmetric matrix onto the positive semi-definite cone.
//!
//! Eigenvalues come from the cyclic Jacobi method (Golub and Van Loan 2013, "Matrix
//! Computations", 4th ed., section 8.5), chosen because it is short, needs no pivoting and is
//! accurate for the small matrices of one cloth element. Negative eigenvalues are clamped to zero
//! (Teran, Sifakis, Irving and Fedkiw 2005, "Robust quasistatic finite elements and flesh
//! simulation"), which keeps the Newton matrix solvable by conjugate gradients.

/// The largest number of Jacobi sweeps; quadratic convergence needs far fewer for N <= 12.
const MAX_SWEEPS: usize = 50;

/// Eigenvalues and eigenvectors of the symmetric matrix `m`. The eigenvector of `values[i]` is
/// column `i` of the returned matrix.
pub(crate) fn symmetric_eigen<const N: usize>(m: &[[f64; N]; N]) -> ([f64; N], [[f64; N]; N]) {
    let mut a = *m;
    let mut v = [[0.0; N]; N];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    let scale = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    for _ in 0..MAX_SWEEPS {
        let mut off = 0.0;
        for (p, row) in a.iter().enumerate() {
            for entry in &row[p + 1..] {
                off += entry * entry;
            }
        }
        if off.sqrt() <= 1e-15 * scale {
            break;
        }
        for p in 0..N {
            for q in p + 1..N {
                if a[p][q] == 0.0 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let (kp, kq) = (row[p], row[q]);
                    row[p] = c * kp - s * kq;
                    row[q] = s * kp + c * kq;
                }
                let (upper, lower) = a.split_at_mut(q);
                for (pk, qk) in upper[p].iter_mut().zip(lower[0].iter_mut()) {
                    let (x, y) = (*pk, *qk);
                    *pk = c * x - s * y;
                    *qk = s * x + c * y;
                }
                for row in v.iter_mut() {
                    let (kp, kq) = (row[p], row[q]);
                    row[p] = c * kp - s * kq;
                    row[q] = s * kp + c * kq;
                }
            }
        }
    }
    let mut values = [0.0; N];
    for (i, value) in values.iter_mut().enumerate() {
        *value = a[i][i];
    }
    (values, v)
}

/// Replaces the symmetric matrix `matrix` by its nearest positive semi-definite matrix: every
/// negative eigenvalue becomes zero. A matrix with no negative eigenvalue is left unchanged.
pub(crate) fn project_psd<const N: usize>(matrix: &mut [[f64; N]; N]) {
    let (values, vectors) = symmetric_eigen(matrix);
    if values.iter().all(|&value| value >= 0.0) {
        return;
    }
    for i in 0..N {
        for j in 0..N {
            matrix[i][j] = (0..N)
                .map(|k| vectors[i][k] * values[k].max(0.0) * vectors[j][k])
                .sum();
        }
    }
}

#[cfg(test)]
mod tests;
