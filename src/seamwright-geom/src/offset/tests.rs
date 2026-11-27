// SPDX-License-Identifier: GPL-3.0-only
//! Tests of curve and path offsets.

use crate::arc::CircleArc;
use crate::curve::Curve;
use crate::error::GeomError;
use crate::fixtures::{assert_close, square};
use crate::line::LineSeg;
use crate::offset::{Join, offset_curve, offset_path};
use crate::path::Path;
use glam::DVec2;

/// Offsetting a circle gives a circle of the changed radius, outside and inside.
#[test]
fn the_offset_of_a_circle_is_a_circle() {
    let circle = Path::new(
        CircleArc::new(DVec2::ZERO, 100.0, 0.0, std::f64::consts::TAU)
            .unwrap()
            .to_conics()
            .into_iter()
            .map(Curve::Conic)
            .collect(),
        true,
    )
    .unwrap();
    let outer = offset_path(&circle, -10.0, Join::Round, 0.01).unwrap();
    assert!(outer.is_closed());
    for p in outer.flatten(0.01) {
        assert_close(p.length(), 110.0, 0.02);
    }
    assert_close(outer.length(), std::f64::consts::TAU * 110.0, 0.05);
    let inner = offset_path(&circle, 10.0, Join::Round, 0.01).unwrap();
    assert_close(inner.length(), std::f64::consts::TAU * 90.0, 0.05);
}

/// Each join of a square corner has its known area, and a low miter limit falls back to a bevel.
#[test]
fn square_offsets_use_each_join() {
    let sq = square(100.0);
    let area = |join| {
        offset_path(&sq, -10.0, join, 0.01)
            .unwrap()
            .signed_area()
            .unwrap()
    };
    assert_close(area(Join::Miter { limit: 4.0 }), 14400.0, 1e-6);
    assert_close(area(Join::Bevel), 14200.0, 1e-6);
    assert_close(area(Join::Round), 14_314.159_265_358_98, 1e-3);
    assert_close(area(Join::Miter { limit: 1.0 }), 14200.0, 1e-6);
}

/// An inward offset trims at each corner, and a zero tolerance is refused.
#[test]
fn an_inner_offset_trims_at_corners() {
    let inner = offset_path(&square(100.0), 10.0, Join::Miter { limit: 4.0 }, 0.01).unwrap();
    assert_eq!(inner.curves().len(), 4);
    assert_close(inner.signed_area().unwrap(), 6400.0, 1e-6);
    assert_eq!(
        offset_curve(
            &Curve::Line(LineSeg::new(DVec2::ZERO, DVec2::X).unwrap()),
            1.0,
            0.0
        ),
        Err(GeomError::InvalidParameter { what: "tolerance" })
    );
}
