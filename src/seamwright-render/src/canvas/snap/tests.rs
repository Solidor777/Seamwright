// SPDX-License-Identifier: GPL-3.0-only
//! Tests of snapping and the angle constraint.

use std::collections::BTreeSet;

use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;

use super::{SnapKind, SnapSettings, constrain_angle, snap};
use crate::canvas::Viewport;
use crate::fixtures::{
    assert_close, assert_point_close, geometry_and, guide, owned_by, polygon_piece, rect_piece,
};

/// Settings with every source on, a 10 mm grid and a tolerance of 8 points.
fn settings() -> SnapSettings {
    SnapSettings {
        geometry: true,
        grid: true,
        grid_spacing: 10.0,
        grid_auto: true,
        smart_guides: true,
        guides: true,
        tolerance_px: 8.0,
    }
}

/// A view at 2 points per millimetre, so the tolerance is 4 mm.
fn view() -> Viewport {
    Viewport {
        centre: DVec2::ZERO,
        zoom: 2.0,
        size: dvec2(800.0, 800.0),
    }
}

/// The constrained point keeps its distance from the anchor and sits on a multiple of the step.
#[test]
fn constrain_angle_keeps_distance_and_snaps_direction() {
    let c = constrain_angle(
        glam::DVec2::ZERO,
        dvec2(10.0, 9.0),
        std::f64::consts::FRAC_PI_4,
    );
    assert_close(c.x, c.y, 1e-12);
    assert_close(c.length(), dvec2(10.0, 9.0).length(), 1e-12);
    assert_point_close(
        constrain_angle(dvec2(5.0, 5.0), dvec2(5.0, 5.0), 0.1),
        dvec2(5.0, 5.0),
        0.0,
    );
}

/// A vertex beats a midpoint, a midpoint beats a point on a line, and a point on a line beats the
/// grid.
#[test]
fn vertices_beat_midpoints_lines_and_grid() {
    let (g, _) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let o = snap(&g, dvec2(1.5, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(o.hit.map(|h| h.kind), Some(SnapKind::Vertex));
    assert_point_close(o.point, DVec2::ZERO, 0.0);
    let m = snap(&g, dvec2(51.0, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(m.hit.map(|h| h.kind), Some(SnapKind::Midpoint));
    let l = snap(&g, dvec2(30.0, 1.0), &view(), &settings(), &BTreeSet::new());
    assert_eq!(l.hit.map(|h| h.kind), Some(SnapKind::OnSegment));
    assert_point_close(l.point, dvec2(30.0, 0.0), 1e-9);
}

/// Excluded objects, and a cursor beyond the tolerance, do not snap.
#[test]
fn excluded_objects_and_far_cursors_do_not_snap() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let all: BTreeSet<ObjectId> = std::iter::once(piece).chain(owned_by(&g, piece)).collect();
    let s = SnapSettings {
        grid: false,
        smart_guides: false,
        ..settings()
    };
    assert_eq!(snap(&g, dvec2(1.0, 1.0), &view(), &s, &all).hit, None);
    assert_eq!(
        snap(&g, dvec2(30.0, 20.0), &view(), &s, &BTreeSet::new()).hit,
        None
    );
}

/// With no point winning, x aligns with a nearby vertex and a smart guide records it.
#[test]
fn smart_guides_align_with_nearby_vertices() {
    let (g, _) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let s = SnapSettings {
        grid: false,
        ..settings()
    };
    let o = snap(&g, dvec2(101.5, 200.0), &view(), &s, &BTreeSet::new());
    assert_eq!(o.hit, None);
    assert_close(o.point.x, 100.0, 0.0);
    assert_close(o.point.y, 200.0, 0.0);
    assert_eq!(o.guides.len(), 1);
}

/// With smart guides off the point stays where the cursor is.
#[test]
fn smart_guides_off_leave_the_cursor_alone() {
    let (g, _) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0)));
    let s = SnapSettings {
        grid: false,
        smart_guides: false,
        ..settings()
    };
    let o = snap(&g, dvec2(101.5, 200.0), &view(), &s, &BTreeSet::new());
    assert_point_close(o.point, dvec2(101.5, 200.0), 0.0);
    assert!(o.guides.is_empty());
}

/// The nearest grid node wins on an empty document.
#[test]
fn grid_snap_lands_on_the_nearest_node() {
    let (g, _) = geometry_and(|_tx| ());
    let o = snap(
        &g,
        dvec2(12.0, -18.5),
        &view(),
        &settings(),
        &BTreeSet::new(),
    );
    assert_eq!(o.hit.map(|h| h.kind), Some(SnapKind::Grid));
    assert_point_close(o.point, dvec2(10.0, -20.0), 0.0);
}

/// Two segments that cross give an intersection that beats the points on the lines.
#[test]
fn crossing_segments_give_an_intersection() {
    let (g, _) = geometry_and(|tx| {
        polygon_piece(
            tx,
            &[dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(100.0, 100.0)],
        );
        polygon_piece(
            tx,
            &[dvec2(30.0, -20.0), dvec2(40.0, -20.0), dvec2(40.0, 20.0)],
        );
    });
    let s = SnapSettings {
        grid: false,
        smart_guides: false,
        ..settings()
    };
    let o = snap(&g, dvec2(40.5, 0.5), &view(), &s, &BTreeSet::new());
    assert_eq!(o.hit.map(|h| h.kind), Some(SnapKind::Intersection));
    assert_point_close(o.point, dvec2(40.0, 0.0), 1e-9);
}

/// A guide attracts the cursor, two guides give a crossing, and the crossing wins.
#[test]
fn guides_and_their_crossings_snap() {
    let (g, _) = geometry_and(|tx| {
        guide(tx, dvec2(0.0, 10.0), 0.0);
        guide(tx, dvec2(20.0, 0.0), std::f64::consts::FRAC_PI_2);
    });
    let s = SnapSettings {
        grid: false,
        smart_guides: false,
        ..settings()
    };
    let on = snap(&g, dvec2(60.0, 11.0), &view(), &s, &BTreeSet::new());
    assert_eq!(on.hit.map(|h| h.kind), Some(SnapKind::Guide));
    assert_point_close(on.point, dvec2(60.0, 10.0), 1e-9);
    let at = snap(&g, dvec2(21.0, 11.0), &view(), &s, &BTreeSet::new());
    assert_eq!(at.hit.map(|h| h.kind), Some(SnapKind::GuideCrossing));
    assert_point_close(at.point, dvec2(20.0, 10.0), 1e-9);
    let off = SnapSettings { guides: false, ..s };
    assert_eq!(
        snap(&g, dvec2(60.0, 11.0), &view(), &off, &BTreeSet::new()).hit,
        None
    );
}

/// A view at 0.2 points per millimetre, where the drawn grid steps by 100 mm for a 10 mm spacing.
fn zoomed_out() -> Viewport {
    Viewport {
        centre: DVec2::ZERO,
        zoom: 0.2,
        size: dvec2(800.0, 800.0),
    }
}

/// Zoomed out with auto-adjust on, a grid snap lands on a node of the drawn 100 mm grid, not on
/// the finer 10 mm node that is also within the tolerance.
#[test]
fn grid_snap_uses_the_drawn_step_when_zoomed_out() {
    let geometry = seamwright_doc::pattern::PatternGeometry::default();
    let outcome = snap(
        &geometry,
        dvec2(80.0, 0.0),
        &zoomed_out(),
        &settings(),
        &BTreeSet::new(),
    );
    assert_eq!(outcome.hit.map(|h| h.kind), Some(SnapKind::Grid));
    assert_point_close(outcome.point, dvec2(100.0, 0.0), 0.0);
}

/// Where the drawn step equals the spacing, the grid snap is the spacing's nearest node.
#[test]
fn grid_snap_is_unchanged_where_the_drawn_step_is_the_spacing() {
    let geometry = seamwright_doc::pattern::PatternGeometry::default();
    let outcome = snap(
        &geometry,
        dvec2(11.0, 19.0),
        &view(),
        &settings(),
        &BTreeSet::new(),
    );
    assert_point_close(outcome.point, dvec2(10.0, 20.0), 0.0);
}

/// With auto-adjust off the grid is fixed; where its lines are too dense to draw, the grid snap
/// still lands on a node of the spacing.
#[test]
fn grid_snap_uses_the_spacing_where_the_fixed_grid_is_not_drawn() {
    let geometry = seamwright_doc::pattern::PatternGeometry::default();
    let fixed = SnapSettings {
        grid_auto: false,
        smart_guides: false,
        ..settings()
    };
    let outcome = snap(
        &geometry,
        dvec2(11.0, 19.0),
        &zoomed_out(),
        &fixed,
        &BTreeSet::new(),
    );
    assert_eq!(outcome.hit.map(|h| h.kind), Some(SnapKind::Grid));
    assert_point_close(outcome.point, dvec2(10.0, 20.0), 0.0);
}
