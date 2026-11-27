// SPDX-License-Identifier: GPL-3.0-only
//! Tests of spline and chain reduction.

use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::fit::fit_cubics;
use crate::fixtures::circle_samples;
use crate::path::Path;
use crate::reduce::{ReduceTarget, reduce_cubic_chain, reduce_spline_vias};
use glam::{DVec2, dvec2};

/// Vias on a straight line all go within a small tolerance.
#[test]
fn collinear_vias_reduce_to_none_within_tolerance() {
    let pts: Vec<DVec2> = (0..=6).map(|i| dvec2(i as f64 * 20.0, 0.0)).collect();
    assert!(
        reduce_spline_vias(&pts, None, None, ReduceTarget::Tolerance(0.01))
            .unwrap()
            .is_empty()
    );
}

/// A ratio keeps that share of the vias, and a ratio above 1 is refused.
#[test]
fn ratio_keeps_the_requested_share_of_vias() {
    let arc: Vec<DVec2> = (0..=11)
        .map(|i| {
            let a = i as f64 * 0.25;
            dvec2(100.0 * a.cos(), 100.0 * a.sin())
        })
        .collect();
    assert_eq!(
        reduce_spline_vias(&arc, None, None, ReduceTarget::Ratio(0.5))
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        reduce_spline_vias(&arc, None, None, ReduceTarget::Ratio(1.5)),
        Err(GeomError::InvalidParameter { what: "ratio" })
    );
}

/// A reduced chain keeps its pinned joint and stays within the tolerance of the original.
#[test]
fn reducing_a_fitted_chain_keeps_shape_and_pinned_joints() {
    let fit = fit_cubics(&circle_samples(50.0, 400), 0.005, false).unwrap();
    let mut pinned = vec![false; fit.len() - 1];
    pinned[0] = true;
    let r = reduce_cubic_chain(&fit, &pinned, ReduceTarget::Tolerance(0.2)).unwrap();
    assert!(r.kept_joints.contains(&0));
    assert!(r.cubics.len() < fit.len());
    let reduced = Path::new(r.cubics.iter().copied().map(Curve::Cubic).collect(), false).unwrap();
    for c in &fit {
        for i in 0..=8 {
            assert!(reduced.closest(c.eval(i as f64 / 8.0)).distance <= 0.2 + 1e-6);
        }
    }
}

/// A pin list of the wrong length and an empty chain are refused.
#[test]
fn a_chain_with_the_wrong_pin_count_is_refused() {
    let fit = fit_cubics(&circle_samples(50.0, 100), 0.1, false).unwrap();
    assert_eq!(
        reduce_cubic_chain(&fit, &[], ReduceTarget::Ratio(0.5)).unwrap_err(),
        GeomError::OutOfRange { what: "parameter" }
    );
    assert_eq!(
        reduce_cubic_chain(&[], &[], ReduceTarget::Ratio(0.5)).unwrap_err(),
        GeomError::Degenerate {
            what: "too_few_points"
        }
    );
}
