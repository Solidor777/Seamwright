// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 2D rigid motion fit.

use glam::DVec2;

use super::{Rigid2d, rigid_motion};

/// Eight non-symmetric points, millimetres.
fn points() -> Vec<DVec2> {
    vec![
        DVec2::new(0.0, 0.0),
        DVec2::new(100.0, 0.0),
        DVec2::new(130.0, 40.0),
        DVec2::new(90.0, 90.0),
        DVec2::new(40.0, 120.0),
        DVec2::new(-10.0, 70.0),
        DVec2::new(20.0, 30.0),
        DVec2::new(60.0, 55.0),
    ]
}

#[test]
fn rigid_motion_recovers_a_rotation_and_offset() {
    let from = points();
    let truth = Rigid2d {
        angle: 0.4,
        offset: DVec2::new(12.0, -7.0),
    };
    let to: Vec<DVec2> = from.iter().map(|&p| truth.apply(p)).collect();
    let found = rigid_motion(&from, &to).unwrap();
    assert!((found.angle - 0.4).abs() < 1e-9);
    assert!((found.offset - truth.offset).length() < 1e-9);
}

#[test]
fn rigid_motion_refuses_a_reflection() {
    let from = points();
    let to: Vec<DVec2> = from.iter().map(|p| DVec2::new(-p.x, p.y)).collect();
    assert_eq!(rigid_motion(&from, &to), None);
}

#[test]
fn rigid_motion_refuses_a_scale() {
    let from = points();
    let to: Vec<DVec2> = from.iter().map(|&p| p * 1.001).collect();
    assert_eq!(rigid_motion(&from, &to), None);
}

#[test]
fn rigid_motion_refuses_a_partial_move() {
    let from = points();
    let mut to = from.clone();
    to[3] += DVec2::new(1.0, 0.0);
    assert_eq!(rigid_motion(&from, &to), None);
}
