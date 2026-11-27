// SPDX-License-Identifier: GPL-3.0-only
//! Tests of polyline simplification.

use crate::simplify::simplify_polyline;
use glam::{DVec2, dvec2};

/// Points within the tolerance of the chord are dropped, and a tighter tolerance keeps them.
#[test]
fn simplification_drops_points_within_tolerance() {
    let zig: Vec<DVec2> = (0..=10)
        .map(|i| dvec2(i as f64 * 10.0, if i % 2 == 0 { 0.0 } else { 0.05 }))
        .collect();
    assert_eq!(
        simplify_polyline(&zig, 0.1, false),
        vec![dvec2(0.0, 0.0), dvec2(100.0, 0.0)]
    );
    assert_eq!(simplify_polyline(&zig, 0.01, false).len(), 11);
}
