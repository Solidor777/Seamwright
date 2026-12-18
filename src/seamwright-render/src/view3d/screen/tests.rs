// SPDX-License-Identifier: GPL-3.0-only
use glam::{DVec2, DVec3, dvec3};
use seamwright_doc::view::Projection;
use seamwright_geom::{Solid, SolidShape};

use super::{ScreenRect, cloth_in_rect, screen_move, solid_in_rect};
use crate::view3d::{Camera, GizmoPointer, GizmoSnap};

/// The viewport of every test, in points.
const VIEWPORT: DVec2 = DVec2::new(800.0, 600.0);

/// The fixed camera under orthographic projection.
fn ortho() -> Camera {
    Camera {
        projection: Projection::Orthographic { height: 2000.0 },
        ..Camera::fixed()
    }
}

/// A cube 200 mm on each side at `position`.
fn cube_at(position: DVec3) -> Solid {
    Solid::new(
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        position,
        DVec3::ZERO,
        1.0,
    )
    .unwrap()
}

/// A rectangle over the whole viewport.
fn whole() -> ScreenRect {
    ScreenRect {
        min: DVec2::ZERO,
        max: VIEWPORT,
    }
}

#[test]
fn spanning_orders_the_corners() {
    assert_eq!(
        ScreenRect::spanning(DVec2::new(30.0, 20.0), DVec2::new(10.0, 50.0)),
        ScreenRect {
            min: DVec2::new(10.0, 20.0),
            max: DVec2::new(30.0, 50.0)
        }
    );
}

#[test]
fn a_rectangle_over_the_whole_view_holds_a_cube_in_front() {
    for camera in [Camera::fixed(), ortho()] {
        assert!(solid_in_rect(
            &cube_at(DVec3::ZERO),
            &camera,
            VIEWPORT,
            whole()
        ));
    }
}

#[test]
fn a_rectangle_beside_the_cube_holds_nothing() {
    let corner = ScreenRect {
        min: DVec2::ZERO,
        max: DVec2::new(40.0, 40.0),
    };
    for camera in [Camera::fixed(), ortho()] {
        assert!(!solid_in_rect(
            &cube_at(DVec3::ZERO),
            &camera,
            VIEWPORT,
            corner
        ));
    }
}

#[test]
fn a_rectangle_over_one_corner_holds_the_cube() {
    let camera = Camera::fixed();
    let corner = camera
        .project(dvec3(100.0, 200.0, 100.0), VIEWPORT)
        .unwrap();
    let rect = ScreenRect::spanning(
        corner + DVec2::new(-2.0, -2.0),
        corner + DVec2::new(40.0, -40.0),
    );
    assert!(solid_in_rect(
        &cube_at(DVec3::ZERO),
        &camera,
        VIEWPORT,
        rect
    ));
}

#[test]
fn a_thin_rectangle_across_the_cube_holds_it() {
    let camera = Camera::fixed();
    let y = camera.project(dvec3(0.0, 100.0, 0.0), VIEWPORT).unwrap().y;
    let band = ScreenRect {
        min: DVec2::new(0.0, y - 0.5),
        max: DVec2::new(800.0, y + 0.5),
    };
    assert!(solid_in_rect(
        &cube_at(DVec3::ZERO),
        &camera,
        VIEWPORT,
        band
    ));
}

#[test]
fn a_cube_behind_the_camera_is_not_held() {
    // The eye is at (0, 1000, 2000), looking at the origin; this cube is 1000 mm behind it.
    let behind = cube_at(dvec3(0.0, 1000.0, 3000.0));
    for camera in [Camera::fixed(), ortho()] {
        assert!(!solid_in_rect(&behind, &camera, VIEWPORT, whole()));
    }
}

#[test]
fn a_triangle_reaching_behind_the_camera_counts_its_front_part() {
    let camera = Camera::fixed();
    let back = camera.eye + (camera.eye - camera.target).normalize() * 500.0;
    let positions = [dvec3(-50.0, 0.0, 0.0), dvec3(50.0, 0.0, 0.0), back];
    let c = camera.project(DVec3::ZERO, VIEWPORT).unwrap();
    let rect = ScreenRect::spanning(c - DVec2::splat(5.0), c + DVec2::splat(5.0));
    assert!(cloth_in_rect(
        &positions,
        &[[0, 1, 2]],
        &camera,
        VIEWPORT,
        rect
    ));
}

#[test]
fn a_rectangle_in_the_empty_corner_beside_a_slanted_edge_is_not_a_hit() {
    let camera = ortho();
    let at = |x: f64, y: f64| camera.project(dvec3(x, y, 0.0), VIEWPORT).unwrap();
    let (a, b, c) = (at(-100.0, 0.0), at(100.0, 0.0), at(100.0, 200.0));
    let positions = [
        dvec3(-100.0, 0.0, 0.0),
        dvec3(100.0, 0.0, 0.0),
        dvec3(100.0, 200.0, 0.0),
    ];
    let around = |centre: DVec2| {
        ScreenRect::spanning(centre - DVec2::splat(5.0), centre + DVec2::splat(5.0))
    };
    // The corner of the triangle's screen bounding box that the triangle does not reach.
    let empty = DVec2::new(a.x, c.y);
    let inward = ((a.min(b).min(c) + a.max(b).max(c)) / 2.0 - empty).normalize();
    let beside = around(empty + inward * 10.0);
    let on_edge = around((a + c) / 2.0);
    assert!(!cloth_in_rect(
        &positions,
        &[[0, 1, 2]],
        &camera,
        VIEWPORT,
        beside
    ));
    assert!(cloth_in_rect(
        &positions,
        &[[0, 1, 2]],
        &camera,
        VIEWPORT,
        on_edge
    ));
}

#[test]
fn a_screen_move_keeps_the_pressed_point_under_the_pointer() {
    let anchor = dvec3(0.0, 100.0, 100.0);
    for camera in [Camera::fixed(), ortho()] {
        let from = camera.project(anchor, VIEWPORT).unwrap();
        let to = DVec2::new(500.0, 200.0);
        let moved = screen_move(
            &camera,
            VIEWPORT,
            anchor,
            GizmoPointer {
                from,
                to,
                ctrl: false,
            },
            GizmoSnap::default(),
        );
        assert!((camera.project(anchor + moved, VIEWPORT).unwrap() - to).length() < 1e-6);
        assert!(moved.dot((camera.target - camera.eye).normalize()).abs() < 1e-6);
    }
}

#[test]
fn ctrl_rounds_the_screen_right_and_up_parts_to_the_move_step() {
    let camera = Camera::fixed();
    let (_, right, up) = camera.axes();
    let anchor = dvec3(0.0, 100.0, 100.0);
    let from = camera.project(anchor, VIEWPORT).unwrap();
    let to = camera
        .project(anchor + right * 47.0 + up * 23.0, VIEWPORT)
        .unwrap();
    let pointer = |ctrl| GizmoPointer { from, to, ctrl };
    let held = screen_move(
        &camera,
        VIEWPORT,
        anchor,
        pointer(true),
        GizmoSnap::default(),
    );
    assert!((held - (right * 50.0 + up * 20.0)).length() < 1e-6);
    let toggled = GizmoSnap {
        move_on: true,
        ..GizmoSnap::default()
    };
    let on = screen_move(&camera, VIEWPORT, anchor, pointer(false), toggled);
    assert!((on - (right * 50.0 + up * 20.0)).length() < 1e-6);
    let free = screen_move(
        &camera,
        VIEWPORT,
        anchor,
        pointer(false),
        GizmoSnap::default(),
    );
    assert!((free - (right * 47.0 + up * 23.0)).length() < 1e-6);
}
