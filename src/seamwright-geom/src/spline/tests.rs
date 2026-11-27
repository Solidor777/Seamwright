// SPDX-License-Identifier: GPL-3.0-only
//! Tests of centripetal splines.

use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::fixtures::assert_point_close;
use crate::spline::catmull_rom;
use glam::{DVec2, dvec2};

/// The spline hits every point and its tangent is continuous at each joint.
#[test]
fn a_spline_passes_through_every_point_with_matching_tangents() {
    let pts = [
        dvec2(0.0, 0.0),
        dvec2(40.0, 30.0),
        dvec2(80.0, 10.0),
        dvec2(120.0, 60.0),
    ];
    let s = catmull_rom(&pts, None, None).unwrap();
    assert_eq!(s.len(), 3);
    for (i, c) in s.iter().enumerate() {
        assert_point_close(c.p0, pts[i], 0.0);
        assert_point_close(c.p3, pts[i + 1], 0.0);
    }
    for w in s.windows(2) {
        let a = w[0].tangent(1.0).unwrap();
        let b = w[1].tangent(0.0).unwrap();
        assert!(a.angle_to(b).abs() < 1e-9);
    }
}

/// End handles replace the automatic tangents, and bad point lists are refused.
#[test]
fn spline_end_handles_override_the_automatic_tangent() {
    let s = catmull_rom(
        &[dvec2(0.0, 0.0), dvec2(50.0, 0.0), dvec2(100.0, 0.0)],
        Some(dvec2(0.0, 20.0)),
        Some(dvec2(0.0, -20.0)),
    )
    .unwrap();
    assert_point_close(s[0].p1, dvec2(0.0, 20.0), 0.0);
    assert_point_close(s[1].p2, dvec2(100.0, -20.0), 0.0);
    assert_eq!(
        catmull_rom(&[dvec2(0.0, 0.0)], None, None),
        Err(GeomError::Degenerate {
            what: "too_few_points"
        })
    );
    assert_eq!(
        catmull_rom(&[DVec2::ZERO, DVec2::ZERO, DVec2::X], None, None),
        Err(GeomError::Degenerate {
            what: "coincident_points"
        })
    );
}
