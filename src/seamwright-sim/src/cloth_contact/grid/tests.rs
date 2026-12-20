// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the box grid.

use glam::{DVec3, dvec3};

use super::{Aabb, BoxGrid};

/// A pseudo-random number in 0 to 1 from two integers; fixed, so every run builds the same boxes.
fn unit(k: u64, m: u64) -> f64 {
    let h = (k
        .wrapping_mul(2_654_435_761)
        .wrapping_add(m.wrapping_mul(40_503)))
        % 1000;
    h as f64 / 1000.0
}

/// A box of side 1 to 60 mm whose corner lies in a cube of side 1 m, metres.
fn box_at(k: u64) -> Aabb {
    let min = dvec3(unit(k, 1), unit(k, 2), unit(k, 3));
    let size = dvec3(unit(k, 4), unit(k, 5), unit(k, 6)) * 0.059 + DVec3::splat(0.001);
    Aabb {
        min,
        max: min + size,
    }
}

/// The ascending indices of the finite boxes of `boxes` that overlap `query`, by testing each.
fn by_loop(query: &Aabb, boxes: &[Aabb]) -> Vec<u32> {
    (0..boxes.len())
        .filter(|&i| boxes[i].is_finite() && boxes[i].overlaps(query))
        .map(|i| i as u32)
        .collect()
}

#[test]
fn the_grid_returns_exactly_the_boxes_that_overlap() {
    // Pass: for 300 boxes of side 1 to 60 mm spread over 1 m and 50 query boxes, each result equals
    // the ascending list that a loop over every box gives, and the results are not all empty.
    let boxes: Vec<Aabb> = (0..300).map(box_at).collect();
    let grid = BoxGrid::new(&boxes);
    let mut out = Vec::new();
    let mut total = 0;
    for q in 1000..1050 {
        let query = Aabb::around(&[box_at(q).min, box_at(q).max], 0.01);
        grid.overlapping(&query, &boxes, &mut out);
        assert_eq!(out, by_loop(&query, &boxes), "query {q}");
        total += out.len();
    }
    assert!(total > 50, "only {total} overlaps found");
}

#[test]
fn a_query_larger_than_the_grid_scans_every_entry() {
    // Pass: a query box 1000 times the largest box, which touches far more cells than the grid
    // holds entries, gives the same list as a loop over every box, and that list holds every box.
    let boxes: Vec<Aabb> = (0..300).map(box_at).collect();
    let grid = BoxGrid::new(&boxes);
    let query = Aabb::around(&[dvec3(0.5, 0.5, 0.5)], 30.0);
    let mut out = vec![7];
    grid.overlapping(&query, &boxes, &mut out);
    assert_eq!(out, by_loop(&query, &boxes));
    assert_eq!(out.len(), 300);
}

#[test]
fn boxes_with_non_finite_corners_are_never_returned() {
    // Pass: boxes with a NaN or an infinite corner are in no result and building the grid does not
    // panic; a non-finite query gives an empty result.
    let mut boxes: Vec<Aabb> = (0..20).map(box_at).collect();
    boxes[3].min.x = f64::NAN;
    boxes[7].max.y = f64::INFINITY;
    boxes[11] = Aabb::around(&[dvec3(f64::NAN, 0.0, 0.0)], 0.0);
    let grid = BoxGrid::new(&boxes);
    let mut out = Vec::new();
    let query = Aabb::around(&[dvec3(0.5, 0.5, 0.5)], 30.0);
    grid.overlapping(&query, &boxes, &mut out);
    assert!(!out.is_empty());
    for bad in [3, 7, 11] {
        assert!(!out.contains(&bad), "box {bad} returned");
    }
    let nan_query = Aabb::around(&[dvec3(f64::NAN, 0.0, 0.0)], 0.0);
    grid.overlapping(&nan_query, &boxes, &mut out);
    assert!(out.is_empty());
}
