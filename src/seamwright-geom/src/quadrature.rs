// SPDX-License-Identifier: GPL-3.0-only
//! Adaptive Gauss-Legendre quadrature.

/// Abscissae of the 8-point Gauss-Legendre rule on `[-1, 1]`, positive half; the rule is
/// symmetric. Source: Abramowitz and Stegun (1964), Handbook of Mathematical Functions, table
/// 25.4.
const NODES: [f64; 4] = [
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];

/// Weights matching `NODES`. Source: Abramowitz and Stegun (1964), table 25.4.
const WEIGHTS: [f64; 4] = [
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_5,
    0.101_228_536_290_376_3,
];

/// Deepest bisection level, which bounds the work for integrands with endpoint singularities.
const MAX_DEPTH: u32 = 30;

/// The 8-point rule applied to `f` on `[a, b]`.
fn gauss_legendre_8(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let mid = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let sum: f64 = NODES
        .iter()
        .zip(WEIGHTS.iter())
        .map(|(x, w)| w * (f(mid + half * x) + f(mid - half * x)))
        .sum();
    sum * half
}

/// Bisects `[a, b]` while the whole-interval estimate and the two-halves estimate differ by
/// more than `tolerance`. `whole` is the rule applied to `[a, b]`.
fn refine(f: &impl Fn(f64) -> f64, a: f64, b: f64, whole: f64, tolerance: f64, depth: u32) -> f64 {
    let mid = 0.5 * (a + b);
    let left = gauss_legendre_8(f, a, mid);
    let right = gauss_legendre_8(f, mid, b);
    if (whole - (left + right)).abs() <= tolerance || depth == 0 {
        return left + right;
    }
    refine(f, a, mid, left, 0.5 * tolerance, depth - 1)
        + refine(f, mid, b, right, 0.5 * tolerance, depth - 1)
}

/// The integral of `f` over `[a, b]`.
///
/// Algorithm: adaptive Gauss-Legendre. The 8-point rule on the interval is compared with the sum
/// of the rule on both halves; the interval is accepted when they differ by at most
/// `tolerance`, otherwise each half is refined with `tolerance / 2`, to depth 30. Chosen over a
/// fixed-order rule because curve speed is smooth but not uniformly so.
pub(crate) fn integrate(f: impl Fn(f64) -> f64, a: f64, b: f64, tolerance: f64) -> f64 {
    let whole = gauss_legendre_8(&f, a, b);
    refine(&f, a, b, whole, tolerance, MAX_DEPTH)
}

#[cfg(test)]
mod tests;
