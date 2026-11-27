// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `Aabb`.

use super::*;
use crate::fixtures::assert_point_close;
use crate::transform::rotation_about;
use glam::{DVec2, dvec2};

/// Union, containment, emptiness and transformation of boxes.
#[test]
fn boxes_union_contain_and_transform() {
    let a = Aabb::from_points([dvec2(0.0, 0.0), dvec2(10.0, 5.0)]).unwrap();
    let b = Aabb::from_points([dvec2(8.0, -2.0)]).unwrap();
    let u = a.union(b);
    assert_point_close(u.min, dvec2(0.0, -2.0), 0.0);
    assert!(u.contains(dvec2(10.0, 5.0)));
    assert!(u.contains_box(a) && !a.contains_box(u));
    assert!(Aabb::from_points(std::iter::empty()).is_none());
    let t = a.transformed(&rotation_about(DVec2::ZERO, std::f64::consts::FRAC_PI_2));
    assert_point_close(t.min, dvec2(-5.0, 0.0), 1e-12);
    assert_point_close(t.max, dvec2(0.0, 10.0), 1e-12);
}

/// Size, centre, intersection and expansion.
#[test]
fn box_measures_and_overlap() {
    let a = Aabb {
        min: dvec2(0.0, 0.0),
        max: dvec2(4.0, 2.0),
    };
    assert_point_close(a.size(), dvec2(4.0, 2.0), 0.0);
    assert_point_close(a.centre(), dvec2(2.0, 1.0), 0.0);
    let touching = Aabb {
        min: dvec2(4.0, 2.0),
        max: dvec2(5.0, 3.0),
    };
    let apart = Aabb {
        min: dvec2(4.5, 0.0),
        max: dvec2(5.0, 1.0),
    };
    assert!(a.intersects(touching) && !a.intersects(apart));
    assert_point_close(a.expanded(1.0).min, dvec2(-1.0, -1.0), 0.0);
}
