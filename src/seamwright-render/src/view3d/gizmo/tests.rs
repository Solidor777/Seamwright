// SPDX-License-Identifier: GPL-3.0-only
use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::{Solid, SolidShape, rotation_matrix};

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use seamwright_doc::view::{Projection, ViewCamera};

use super::{Axis, Gizmo, GizmoMode, GizmoPointer, GizmoSnap, Handle};
use crate::view3d::{Camera, selection_centre, side_camera};

/// The viewport of every test, in points.
const VIEWPORT: DVec2 = DVec2::new(800.0, 600.0);

/// A cone of radius 150 mm and height 300 mm at the origin.
fn cone() -> Solid {
    Solid::new(
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
        DVec3::ZERO,
        DVec3::ZERO,
        1.0,
    )
    .unwrap()
}

/// A sphere of radius `radius` millimetres at `at`.
fn sphere(radius: f64, at: DVec3) -> Solid {
    Solid::new(SolidShape::Sphere { radius }, at, DVec3::ZERO, 1.0).unwrap()
}

/// The screen position, in points, of a world point.
fn screen(p: DVec3) -> DVec2 {
    Camera::fixed().project(p, VIEWPORT).unwrap()
}

/// A pointer movement between the screen positions of two world points.
fn between(from: DVec3, to: DVec3, ctrl: bool) -> GizmoPointer {
    GizmoPointer {
        from: screen(from),
        to: screen(to),
        ctrl,
    }
}

/// A gizmo of `mode` at the centre of the selection `solids`.
fn gizmo_at(mode: GizmoMode, solids: &[Solid]) -> Gizmo {
    Gizmo {
        mode,
        centre: selection_centre(solids).unwrap(),
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    }
}

/// Drags `handle` over `solids` with the fixed camera.
fn drag(gizmo: &Gizmo, handle: Handle, solids: &[Solid], pointer: GizmoPointer) -> Vec<Solid> {
    gizmo.drag(handle, solids, pointer, &Camera::fixed(), VIEWPORT)
}

/// Asserts that two vectors are within 1e-6 of each other.
fn assert_vec(actual: DVec3, expected: DVec3) {
    assert!(
        (actual - expected).length() < 1e-6,
        "{actual} != {expected}"
    );
}

/// Asserts that two numbers are within 1e-6 of each other.
fn assert_num(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

/// The radius and height of a cone.
fn cone_sizes(solid: &Solid) -> (f64, f64) {
    match solid.shape() {
        SolidShape::Cone { radius, height } => (radius, height),
        other => panic!("not a cone: {other:?}"),
    }
}

/// The radius and height of a capsule.
fn capsule_sizes(solid: &Solid) -> (f64, f64) {
    match solid.shape() {
        SolidShape::Capsule { radius, height } => (radius, height),
        other => panic!("not a capsule: {other:?}"),
    }
}

/// The radius of a sphere.
fn sphere_radius(solid: &Solid) -> f64 {
    match solid.shape() {
        SolidShape::Sphere { radius } => radius,
        other => panic!("not a sphere: {other:?}"),
    }
}

#[test]
fn each_handle_is_hit_where_it_is_drawn() {
    let camera = Camera::fixed();
    let unit = camera.pixel_size_at(DVec3::ZERO, VIEWPORT);
    let ring_x = DVec3::new(0.0, 35.777_087_639_996_63, 71.554_175_279_993_27);
    let ring_diagonal = 80.0 * std::f64::consts::FRAC_1_SQRT_2;
    let cases = [
        (GizmoMode::Move, Handle::Arrow(Axis::X), DVec3::X * 60.0),
        (GizmoMode::Move, Handle::Arrow(Axis::Y), DVec3::Y * 60.0),
        (GizmoMode::Move, Handle::Arrow(Axis::Z), DVec3::Z * 60.0),
        (
            GizmoMode::Move,
            Handle::Plane(Axis::Y),
            DVec3::new(35.0, 0.0, 35.0),
        ),
        (
            GizmoMode::Move,
            Handle::Plane(Axis::Z),
            DVec3::new(35.0, 35.0, 0.0),
        ),
        (GizmoMode::Rotate, Handle::Ring(Axis::X), ring_x),
        (
            GizmoMode::Rotate,
            Handle::Ring(Axis::Y),
            DVec3::new(ring_diagonal, 0.0, ring_diagonal),
        ),
        (
            GizmoMode::Rotate,
            Handle::Ring(Axis::Z),
            DVec3::new(ring_diagonal, ring_diagonal, 0.0),
        ),
        (GizmoMode::Scale, Handle::ScaleBox(Axis::X), DVec3::X * 90.0),
        (GizmoMode::Scale, Handle::ScaleBox(Axis::Y), DVec3::Y * 90.0),
        (GizmoMode::Scale, Handle::ScaleBox(Axis::Z), DVec3::Z * 90.0),
        (GizmoMode::Scale, Handle::ScaleCentre, DVec3::ZERO),
    ];
    for (mode, handle, offset) in cases {
        let gizmo = Gizmo {
            mode,
            centre: DVec3::ZERO,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let pointer = screen(offset * unit);
        assert_eq!(
            gizmo.hit(&camera, VIEWPORT, pointer),
            Some(handle),
            "{handle:?}"
        );
    }
}

/// A press within 12 points of the X arrow takes it; 13 points away it does not.
#[test]
fn a_press_within_twelve_points_of_a_handle_takes_it() {
    let camera = Camera::fixed();
    let gizmo = world_gizmo(GizmoMode::Move, DVec3::ZERO);
    let unit = camera.pixel_size_at(DVec3::ZERO, VIEWPORT);
    let middle = screen(DVec3::X * 60.0 * unit);
    let along = (screen(DVec3::X * 90.0 * unit) - screen(DVec3::ZERO)).normalize();
    let away = DVec2::new(along.y, -along.x);
    let eleven_away = middle + away * 11.0;
    let thirteen_away = middle + away * 13.0;
    assert_eq!(
        gizmo.hit(&camera, VIEWPORT, eleven_away),
        Some(Handle::Arrow(Axis::X))
    );
    assert_eq!(gizmo.hit(&camera, VIEWPORT, thirteen_away), None);
}

#[test]
fn a_pointer_far_from_the_gizmo_hits_nothing() {
    let camera = Camera::fixed();
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        let gizmo = Gizmo {
            mode,
            centre: DVec3::ZERO,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let pointer = screen(DVec3::ZERO) + DVec2::new(300.0, 0.0);
        assert_eq!(gizmo.hit(&camera, VIEWPORT, pointer), None);
    }
}

#[test]
fn the_gizmo_keeps_its_screen_size_at_any_distance() {
    let camera = Camera::fixed();
    for z in [0.0, -3000.0] {
        let gizmo = Gizmo {
            mode: GizmoMode::Move,
            centre: DVec3::new(0.0, 0.0, z),
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let drawing = gizmo.drawing(&camera, VIEWPORT, None);
        let arrow = drawing
            .lines
            .iter()
            .find(|line| line.colour == Axis::X.colour())
            .unwrap();
        let from = camera.project(arrow.from, VIEWPORT).unwrap();
        let to = camera.project(arrow.to, VIEWPORT).unwrap();
        assert!(((to - from).length() - 90.0).abs() < 0.5, "z = {z}");
    }
}

#[test]
fn the_highlighted_handle_is_drawn_in_the_highlight_colour() {
    let gizmo = Gizmo {
        mode: GizmoMode::Move,
        centre: DVec3::ZERO,
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    };
    let drawing = gizmo.drawing(&Camera::fixed(), VIEWPORT, Some(Handle::Arrow(Axis::Y)));
    assert!(
        drawing
            .lines
            .iter()
            .any(|l| l.colour == super::highlight_colour())
    );
    assert!(drawing.lines.iter().any(|l| l.colour == Axis::X.colour()));
}

#[test]
fn dragging_the_x_arrow_moves_along_x_only() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Move, &start);
    let c = gizmo.centre;
    let pointer = between(c + DVec3::X * 100.0, c + DVec3::X * 150.0, false);
    let result = drag(&gizmo, Handle::Arrow(Axis::X), &start, pointer);
    assert_vec(result[0].position(), DVec3::new(50.0, 0.0, 0.0));
}

#[test]
fn a_stepped_move_goes_in_ten_millimetre_steps() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Move, &start);
    let c = gizmo.centre;
    let pointer = between(c + DVec3::X * 100.0, c + DVec3::X * 147.0, true);
    let result = drag(&gizmo, Handle::Arrow(Axis::X), &start, pointer);
    assert_vec(result[0].position(), DVec3::new(50.0, 0.0, 0.0));
}

#[test]
fn the_ground_square_moves_in_the_ground_plane() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Move, &start);
    let c = gizmo.centre;
    let pointer = between(
        c + DVec3::new(30.0, 0.0, 30.0),
        c + DVec3::new(80.0, 0.0, -20.0),
        false,
    );
    let result = drag(&gizmo, Handle::Plane(Axis::Y), &start, pointer);
    assert_vec(result[0].position(), DVec3::new(50.0, 0.0, -50.0));
}

#[test]
fn dragging_the_y_ring_turns_rotation_about_world_y() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Rotate, &start);
    let c = gizmo.centre;
    let turn = DMat3::from_rotation_y(30.0_f64.to_radians());
    let pointer = between(c + DVec3::X * 100.0, c + turn * (DVec3::X * 100.0), false);
    let result = drag(&gizmo, Handle::Ring(Axis::Y), &start, pointer);
    let got = rotation_matrix(result[0].rotation());
    assert!((got - turn).abs().to_cols_array().iter().all(|d| *d < 1e-9));
}

#[test]
fn a_stepped_rotation_goes_in_fifteen_degree_steps() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Rotate, &start);
    let c = gizmo.centre;
    let turn = DMat3::from_rotation_y(37.0_f64.to_radians());
    let pointer = between(c + DVec3::X * 100.0, c + turn * (DVec3::X * 100.0), true);
    let result = drag(&gizmo, Handle::Ring(Axis::Y), &start, pointer);
    let want = DMat3::from_rotation_y(30.0_f64.to_radians());
    let got = rotation_matrix(result[0].rotation());
    assert!((got - want).abs().to_cols_array().iter().all(|d| *d < 1e-9));
}

#[test]
fn rotating_two_primitives_turns_their_positions_about_the_selection_centre() {
    let start = [
        sphere(100.0, DVec3::new(-300.0, 100.0, 0.0)),
        sphere(100.0, DVec3::new(300.0, 100.0, 0.0)),
    ];
    let gizmo = gizmo_at(GizmoMode::Rotate, &start);
    assert_vec(gizmo.centre, DVec3::new(0.0, 100.0, 0.0));
    let c = gizmo.centre;
    let turn = DMat3::from_rotation_y(90.0_f64.to_radians());
    let pointer = between(c + DVec3::X * 100.0, c + turn * (DVec3::X * 100.0), false);
    let result = drag(&gizmo, Handle::Ring(Axis::Y), &start, pointer);
    assert_vec(result[0].position(), DVec3::new(0.0, 100.0, 300.0));
    assert_vec(result[1].position(), DVec3::new(0.0, 100.0, -300.0));
    for solid in &result {
        let got = rotation_matrix(solid.rotation());
        assert!((got - turn).abs().to_cols_array().iter().all(|d| *d < 1e-9));
    }
}

#[test]
fn the_cone_y_box_changes_height_and_the_x_box_changes_radius() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Scale, &start);
    let c = gizmo.centre;
    let up = between(c + DVec3::Y * 100.0, c + DVec3::Y * 200.0, false);
    let taller = drag(&gizmo, Handle::ScaleBox(Axis::Y), &start, up);
    let (radius, height) = cone_sizes(&taller[0]);
    assert_num(radius, 150.0);
    assert_num(height, 600.0);
    assert_num(taller[0].scale(), 1.0);
    let out = between(c + DVec3::X * 100.0, c + DVec3::X * 200.0, false);
    let wider = drag(&gizmo, Handle::ScaleBox(Axis::X), &start, out);
    let (radius, height) = cone_sizes(&wider[0]);
    assert_num(radius, 300.0);
    assert_num(height, 300.0);
}

#[test]
fn every_box_of_a_sphere_changes_its_radius() {
    let start = [sphere(150.0, DVec3::new(0.0, 150.0, 0.0))];
    let gizmo = gizmo_at(GizmoMode::Scale, &start);
    let c = gizmo.centre;
    for axis in [Axis::X, Axis::Y, Axis::Z] {
        let a = match axis {
            Axis::X => DVec3::X,
            Axis::Y => DVec3::Y,
            Axis::Z => DVec3::Z,
        };
        let pointer = between(c + a * 100.0, c + a * 200.0, false);
        let result = drag(&gizmo, Handle::ScaleBox(axis), &start, pointer);
        assert_num(sphere_radius(&result[0]), 300.0);
    }
}

#[test]
fn the_centre_box_changes_scale_only() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Scale, &start);
    let at = screen(gizmo.centre);
    let pointer = GizmoPointer {
        from: at + DVec2::new(50.0, 0.0),
        to: at + DVec2::new(100.0, 0.0),
        ctrl: false,
    };
    let result = drag(&gizmo, Handle::ScaleCentre, &start, pointer);
    assert_num(result[0].scale(), 2.0);
    assert_eq!(result[0].shape(), start[0].shape());
}

#[test]
fn a_stepped_scale_goes_in_tenths() {
    let start = [cone()];
    let gizmo = gizmo_at(GizmoMode::Scale, &start);
    let at = screen(gizmo.centre);
    let pointer = GizmoPointer {
        from: at + DVec2::new(100.0, 0.0),
        to: at + DVec2::new(137.0, 0.0),
        ctrl: true,
    };
    let result = drag(&gizmo, Handle::ScaleCentre, &start, pointer);
    assert_num(result[0].scale(), 1.4);
}

#[test]
fn scaling_a_capsule_radius_keeps_its_height_at_least_twice_the_radius() {
    let capsule = Solid::new(
        SolidShape::Capsule {
            radius: 100.0,
            height: 400.0,
        },
        DVec3::new(0.0, 200.0, 0.0),
        DVec3::ZERO,
        1.0,
    )
    .unwrap();
    let gizmo = gizmo_at(GizmoMode::Scale, &[capsule]);
    let c = gizmo.centre;
    let wider = between(c + DVec3::X * 100.0, c + DVec3::X * 300.0, false);
    let first = drag(&gizmo, Handle::ScaleBox(Axis::X), &[capsule], wider);
    let (radius, height) = capsule_sizes(&first[0]);
    assert_num(radius, 300.0);
    assert_num(height, 600.0);
    let shorter = between(c + DVec3::Y * 200.0, c + DVec3::Y * 100.0, false);
    let second = drag(&gizmo, Handle::ScaleBox(Axis::Y), &first, shorter);
    let (radius, height) = capsule_sizes(&second[0]);
    assert_num(radius, 300.0);
    assert_num(height, 600.0);
}

/// The gizmo centres of the edge-on tests: on the camera plane x = 0, slightly off it, and well
/// off it.
const EDGE_CENTRES: [DVec3; 3] = [
    DVec3::new(0.0, 150.0, 0.0),
    DVec3::new(100.0, 150.0, 0.0),
    DVec3::new(600.0, 150.0, 300.0),
];

/// The point at angle `angle` on the ring about X of radius `radius` around `c`, measured from
/// the in-plane direction towards the camera.
fn x_ring_point(c: DVec3, radius: f64, angle: f64) -> DVec3 {
    let eye = Camera::fixed().eye - c;
    let toward = DVec3::new(0.0, eye.y, eye.z).normalize();
    let side = DVec3::X.cross(toward);
    c + (toward * angle.cos() + side * angle.sin()) * radius
}

#[test]
fn the_x_ring_turns_by_the_pointer_movement_at_any_centre() {
    let camera = Camera::fixed();
    for c in EDGE_CENTRES {
        let start = [sphere(100.0, c)];
        let gizmo = Gizmo {
            mode: GizmoMode::Rotate,
            centre: c,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let radius = 80.0 * camera.pixel_size_at(c, VIEWPORT);
        let delta = 20.0_f64.to_radians();
        let pointer = between(
            x_ring_point(c, radius, 0.0),
            x_ring_point(c, radius, delta),
            false,
        );
        let result = drag(&gizmo, Handle::Ring(Axis::X), &start, pointer);
        let got = rotation_matrix(result[0].rotation());
        let want = DMat3::from_rotation_x(delta);
        let error = (got - want)
            .abs()
            .to_cols_array()
            .iter()
            .fold(0.0, |m, d| d.max(m));
        assert!(error < 0.03, "centre {c}: error {error}");
        assert!(got.y_axis.z > 0.0, "centre {c}: wrong direction");
    }
}

#[test]
fn an_edge_on_ring_turns_more_for_a_longer_pointer_movement() {
    let c = EDGE_CENTRES[0];
    let start = [sphere(100.0, c)];
    let gizmo = Gizmo {
        mode: GizmoMode::Rotate,
        centre: c,
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    };
    let radius = 80.0 * Camera::fixed().pixel_size_at(c, VIEWPORT);
    let turned = |degrees: f64| {
        let pointer = between(
            x_ring_point(c, radius, 0.0),
            x_ring_point(c, radius, degrees.to_radians()),
            false,
        );
        let result = drag(&gizmo, Handle::Ring(Axis::X), &start, pointer);
        rotation_matrix(result[0].rotation()).y_axis.z.asin()
    };
    assert!(turned(10.0) > 0.0 && turned(30.0) > turned(10.0));
    assert!(turned(-10.0) < 0.0);
}

#[test]
fn a_plane_square_seen_edge_on_takes_no_press() {
    let camera = Camera::fixed();
    let c = EDGE_CENTRES[0];
    let gizmo = Gizmo {
        mode: GizmoMode::Move,
        centre: c,
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    };
    let unit = camera.pixel_size_at(c, VIEWPORT);
    let corners = [
        c + DVec3::new(0.0, 25.0, 25.0) * unit,
        c + DVec3::new(0.0, 45.0, 45.0) * unit,
        c + DVec3::new(0.0, 35.0, 35.0) * unit,
    ];
    for p in corners {
        let hit = gizmo.hit(&camera, VIEWPORT, screen(p));
        assert_ne!(hit, Some(Handle::Plane(Axis::X)), "{p}");
    }
}

#[test]
fn a_plane_square_that_takes_a_press_moves_in_its_plane() {
    let camera = Camera::fixed();
    for c in EDGE_CENTRES {
        let gizmo = Gizmo {
            mode: GizmoMode::Move,
            centre: c,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let unit = camera.pixel_size_at(c, VIEWPORT);
        let inside = c + DVec3::new(0.0, 35.0, 35.0) * unit;
        let hit = gizmo.hit(&camera, VIEWPORT, screen(inside));
        if c.x < 500.0 {
            assert_ne!(hit, Some(Handle::Plane(Axis::X)), "centre {c}");
            continue;
        }
        assert_eq!(hit, Some(Handle::Plane(Axis::X)), "centre {c}");
        let start = [sphere(100.0, c)];
        let pointer = between(inside, inside + DVec3::new(0.0, 40.0, 20.0), false);
        let result = drag(&gizmo, Handle::Plane(Axis::X), &start, pointer);
        let moved = result[0].position() - c;
        assert!(moved.length() > 1.0, "centre {c}");
        assert!(moved.x.abs() < 1e-6, "centre {c}");
    }
}

#[test]
fn a_press_on_the_visible_part_of_the_y_arrow_drags_along_y() {
    let camera = Camera::fixed();
    for c in EDGE_CENTRES {
        let gizmo = Gizmo {
            mode: GizmoMode::Move,
            centre: c,
            axes: DMat3::IDENTITY,
            snap: GizmoSnap::default(),
        };
        let unit = camera.pixel_size_at(c, VIEWPORT);
        let start = [sphere(100.0, c)];
        for fraction in [0.2, 0.4, 0.6, 0.8] {
            let on_arrow = c + DVec3::Y * 90.0 * unit * fraction;
            let handle = gizmo.hit(&camera, VIEWPORT, screen(on_arrow));
            assert_eq!(handle, Some(Handle::Arrow(Axis::Y)), "{c} {fraction}");
            let pointer = between(on_arrow, on_arrow + DVec3::Y * 50.0, false);
            let result = drag(&gizmo, Handle::Arrow(Axis::Y), &start, pointer);
            assert_vec(result[0].position(), c + DVec3::Y * 50.0);
        }
    }
}

/// A gizmo of `mode` at `centre` with world axes and the default snap settings.
fn world_gizmo(mode: GizmoMode, centre: DVec3) -> Gizmo {
    Gizmo {
        mode,
        centre,
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    }
}

/// A gizmo of `mode` at the origin with the given axes and snap settings.
fn configured_gizmo(mode: GizmoMode, axes: DMat3, snap: GizmoSnap) -> Gizmo {
    Gizmo {
        mode,
        centre: DVec3::ZERO,
        axes,
        snap,
    }
}

/// A sphere of radius 150 mm at the origin.
fn ball() -> Solid {
    sphere(150.0, DVec3::ZERO)
}

#[test]
fn relative_axes_follow_a_rotated_primitive() {
    let camera = Camera::fixed();
    let axes = rotation_matrix(DVec3::new(0.0, FRAC_PI_4, 0.0));
    let start = [ball()];
    let gizmo = configured_gizmo(GizmoMode::Move, axes, GizmoSnap::default());
    let unit = camera.pixel_size_at(DVec3::ZERO, VIEWPORT);
    let drawing = gizmo.drawing(&camera, VIEWPORT, None);
    let arrow = drawing
        .lines
        .iter()
        .find(|line| line.colour == Axis::X.colour())
        .unwrap();
    assert_vec(arrow.to, axes.x_axis * 90.0 * unit);
    let tip = screen(axes.x_axis * 60.0 * unit);
    assert_eq!(
        gizmo.hit(&camera, VIEWPORT, tip),
        Some(Handle::Arrow(Axis::X))
    );
    let pointer = between(axes.x_axis * 100.0, axes.x_axis * 200.0, false);
    let result = drag(&gizmo, Handle::Arrow(Axis::X), &start, pointer);
    assert_vec(result[0].position(), axes.x_axis * 100.0);
}

#[test]
fn relative_turn_turns_about_the_rotated_axis() {
    let axes = rotation_matrix(DVec3::new(0.4, 0.0, 0.0));
    let start = [ball()];
    let gizmo = configured_gizmo(GizmoMode::Rotate, axes, GizmoSnap::default());
    let turn = DMat3::from_axis_angle(axes.y_axis, 30.0_f64.to_radians());
    let from = axes.z_axis * 100.0;
    let pointer = between(from, turn * from, false);
    let result = drag(&gizmo, Handle::Ring(Axis::Y), &start, pointer);
    let got = rotation_matrix(result[0].rotation());
    assert!((got - turn).abs().to_cols_array().iter().all(|d| *d < 1e-9));
}

#[test]
fn relative_scale_box_is_drawn_along_the_shapes_own_axis() {
    let camera = Camera::fixed();
    let rotation = DVec3::new(0.0, FRAC_PI_4, 0.0);
    let axes = rotation_matrix(rotation);
    let cuboid = Solid::new(
        SolidShape::Cuboid {
            width: 200.0,
            height: 300.0,
            depth: 400.0,
        },
        DVec3::ZERO,
        rotation,
        1.0,
    )
    .unwrap();
    let gizmo = configured_gizmo(GizmoMode::Scale, axes, GizmoSnap::default());
    let unit = camera.pixel_size_at(DVec3::ZERO, VIEWPORT);
    let drawing = gizmo.drawing(&camera, VIEWPORT, None);
    for (axis, column) in [
        (Axis::X, axes.x_axis),
        (Axis::Y, axes.y_axis),
        (Axis::Z, axes.z_axis),
    ] {
        let line = drawing
            .lines
            .iter()
            .find(|line| line.colour == axis.colour())
            .unwrap();
        assert_vec(line.to, column * 90.0 * unit);
    }
    let pointer = between(axes.x_axis * 100.0, axes.x_axis * 200.0, false);
    let result = drag(&gizmo, Handle::ScaleBox(Axis::X), &[cuboid], pointer);
    match result[0].shape() {
        SolidShape::Cuboid {
            width,
            height,
            depth,
        } => {
            assert_num(width, 400.0);
            assert_num(height, 300.0);
            assert_num(depth, 400.0);
        }
        other => panic!("not a cuboid: {other:?}"),
    }
}

#[test]
fn move_snaps_to_the_step_with_the_toggle_on() {
    let snap = GizmoSnap {
        move_on: true,
        move_step: 25.0,
        ..GizmoSnap::default()
    };
    let gizmo = configured_gizmo(GizmoMode::Move, DMat3::IDENTITY, snap);
    let pointer = between(DVec3::X * 100.0, DVec3::X * 163.0, false);
    let result = drag(&gizmo, Handle::Arrow(Axis::X), &[ball()], pointer);
    assert_vec(result[0].position(), DVec3::new(75.0, 0.0, 0.0));
}

#[test]
fn move_snaps_with_ctrl_and_the_toggle_off() {
    let gizmo = world_gizmo(GizmoMode::Move, DVec3::ZERO);
    let pointer = between(DVec3::X * 100.0, DVec3::X * 147.0, true);
    let result = drag(&gizmo, Handle::Arrow(Axis::X), &[ball()], pointer);
    assert_vec(result[0].position(), DVec3::new(50.0, 0.0, 0.0));
}

#[test]
fn turn_snaps_to_a_set_step() {
    let snap = GizmoSnap {
        turn_on: true,
        turn_step: PI / 6.0,
        ..GizmoSnap::default()
    };
    let gizmo = configured_gizmo(GizmoMode::Rotate, DMat3::IDENTITY, snap);
    let turn = DMat3::from_rotation_y(37.0_f64.to_radians());
    let pointer = between(DVec3::X * 100.0, turn * (DVec3::X * 100.0), false);
    let result = drag(&gizmo, Handle::Ring(Axis::Y), &[ball()], pointer);
    let want = DMat3::from_rotation_y(30.0_f64.to_radians());
    let got = rotation_matrix(result[0].rotation());
    assert!((got - want).abs().to_cols_array().iter().all(|d| *d < 1e-9));
}

#[test]
fn scale_snaps_to_a_set_step() {
    let snap = GizmoSnap {
        scale_on: true,
        scale_step: 0.25,
        ..GizmoSnap::default()
    };
    let gizmo = configured_gizmo(GizmoMode::Scale, DMat3::IDENTITY, snap);
    let at = screen(DVec3::ZERO);
    let pointer = GizmoPointer {
        from: at + DVec2::new(100.0, 0.0),
        to: at + DVec2::new(137.0, 0.0),
        ctrl: false,
    };
    let result = drag(&gizmo, Handle::ScaleCentre, &[ball()], pointer);
    assert_num(result[0].scale(), 1.25);
}

#[test]
fn scale_snap_counts_whole_steps_from_one_for_a_step_that_does_not_divide_one() {
    let snap = GizmoSnap {
        scale_on: true,
        scale_step: 0.3,
        ..GizmoSnap::default()
    };
    let gizmo = configured_gizmo(GizmoMode::Scale, DMat3::IDENTITY, snap);
    let at = screen(DVec3::ZERO);
    let scaled = |pixels: f64| {
        let pointer = GizmoPointer {
            from: at + DVec2::new(100.0, 0.0),
            to: at + DVec2::new(100.0 + pixels, 0.0),
            ctrl: false,
        };
        drag(&gizmo, Handle::ScaleCentre, &[ball()], pointer)[0].scale()
    };
    assert_num(scaled(37.0), 1.3);
    assert_num(scaled(10.0), 1.0);
    assert_num(scaled(-20.0), 1.0 - 0.3);
}

/// Hits and drags every handle that `camera` sees face on, with the gizmo at `centre`. Handles
/// seen edge on or along the view direction are skipped, as the gizmo itself skips them.
fn check_handles(camera: &Camera, centre: DVec3, label: &str) {
    let forward = (camera.target - camera.eye).normalize();
    let unit = camera.pixel_size_at(centre, VIEWPORT);
    let at = |p: DVec3| camera.project(p, VIEWPORT).unwrap();
    let pointer = |from: DVec3, to: DVec3| GizmoPointer {
        from: at(from),
        to: at(to),
        ctrl: false,
    };
    let start = [sphere(150.0, centre)];
    let run = |gizmo: &Gizmo, handle: Handle, p: GizmoPointer| {
        gizmo.drag(handle, &start, p, camera, VIEWPORT)
    };
    let mut checked = 0;
    for (axis, d, u, v) in [
        (Axis::X, DVec3::X, DVec3::Y, DVec3::Z),
        (Axis::Y, DVec3::Y, DVec3::Z, DVec3::X),
        (Axis::Z, DVec3::Z, DVec3::X, DVec3::Y),
    ] {
        let along = d.dot(forward).abs();
        let moving = world_gizmo(GizmoMode::Move, centre);
        let turning = world_gizmo(GizmoMode::Rotate, centre);
        let scaling = world_gizmo(GizmoMode::Scale, centre);
        if along < 0.95 {
            let hit = moving.hit(camera, VIEWPORT, at(centre + d * 60.0 * unit));
            assert_eq!(hit, Some(Handle::Arrow(axis)), "{label} arrow {axis:?}");
            let moved = run(
                &moving,
                Handle::Arrow(axis),
                pointer(centre + d * 100.0, centre + d * 150.0),
            );
            assert_vec(moved[0].position() - centre, d * 50.0);
            let hit = scaling.hit(camera, VIEWPORT, at(centre + d * 90.0 * unit));
            assert_eq!(hit, Some(Handle::ScaleBox(axis)), "{label} box {axis:?}");
            let grown = run(
                &scaling,
                Handle::ScaleBox(axis),
                pointer(centre + d * 100.0, centre + d * 200.0),
            );
            assert_num(sphere_radius(&grown[0]), 300.0);
            checked += 2;
        }
        if along > 0.3 {
            let inside = centre + (u + v) * 35.0 * unit;
            let hit = moving.hit(camera, VIEWPORT, at(inside));
            assert_eq!(hit, Some(Handle::Plane(axis)), "{label} plane {axis:?}");
            let by = u * 40.0 + v * 20.0;
            let moved = run(&moving, Handle::Plane(axis), pointer(inside, inside + by));
            assert_vec(moved[0].position() - centre, by);
            let on_ring = centre + (u + v).normalize() * 80.0 * unit;
            let hit = turning.hit(camera, VIEWPORT, at(on_ring));
            assert_eq!(hit, Some(Handle::Ring(axis)), "{label} ring {axis:?}");
            let turn = DMat3::from_axis_angle(d, 30.0_f64.to_radians());
            let from = centre + u * 100.0;
            let to = centre + turn * (u * 100.0);
            let turned = run(&turning, Handle::Ring(axis), pointer(from, to));
            let got = rotation_matrix(turned[0].rotation());
            assert!(
                (got - turn).abs().to_cols_array().iter().all(|e| *e < 1e-6),
                "{label} ring {axis:?}"
            );
            checked += 2;
        }
    }
    let scaling = world_gizmo(GizmoMode::Scale, centre);
    let middle = at(centre);
    assert_eq!(
        scaling.hit(camera, VIEWPORT, middle),
        Some(Handle::ScaleCentre),
        "{label} centre"
    );
    let grow = GizmoPointer {
        from: middle + DVec2::new(50.0, 0.0),
        to: middle + DVec2::new(100.0, 0.0),
        ctrl: false,
    };
    let result = run(&scaling, Handle::ScaleCentre, grow);
    assert_num(result[0].scale(), 2.0);
    assert!(checked > 0, "{label}: no handle was checked");
}

#[test]
fn hit_and_drag_under_an_orthographic_camera() {
    let camera = Camera {
        projection: Projection::Orthographic { height: 2000.0 },
        ..Camera::fixed()
    };
    check_handles(&camera, DVec3::ZERO, "orthographic");
}

#[test]
fn hit_and_drag_from_each_side_camera() {
    let centre = DVec3::new(100.0, 150.0, -50.0);
    for side in [
        ViewCamera::Front,
        ViewCamera::Back,
        ViewCamera::Left,
        ViewCamera::Right,
        ViewCamera::Top,
        ViewCamera::Bottom,
    ] {
        let camera = side_camera(side, centre, 400.0, 4.0 / 3.0).unwrap();
        check_handles(&camera, centre, &format!("{side:?}"));
    }
}

#[test]
fn drag_placements_moves_along_an_arrow_like_drag() {
    let gizmo = gizmo_at(GizmoMode::Move, &[sphere(50.0, DVec3::ZERO)]);
    let pointer = between(
        DVec3::new(100.0, 0.0, 0.0),
        DVec3::new(150.0, 0.0, 0.0),
        false,
    );
    let start = [(DVec3::new(10.0, 20.0, 30.0), DVec3::new(0.1, 0.2, 0.3))];
    let result = gizmo.drag_placements(
        Handle::Arrow(Axis::X),
        &start,
        pointer,
        &Camera::fixed(),
        VIEWPORT,
    );
    assert_vec(result[0].0, DVec3::new(60.0, 20.0, 30.0));
    assert_vec(result[0].1, start[0].1);
}

#[test]
fn drag_placements_turns_about_the_gizmo_centre() {
    let position = DVec3::new(120.0, 10.0, -40.0);
    let rotation = DVec3::new(0.2, 0.4, -0.3);
    let ball = Solid::new(SolidShape::Sphere { radius: 50.0 }, position, rotation, 1.0).unwrap();
    let gizmo = Gizmo {
        mode: GizmoMode::Rotate,
        centre: DVec3::new(-30.0, 0.0, 20.0),
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    };
    let c = gizmo.centre;
    let turn = DMat3::from_rotation_y(FRAC_PI_2);
    let pointer = between(c + DVec3::X * 100.0, c + turn * (DVec3::X * 100.0), false);
    let by_solid = drag(&gizmo, Handle::Ring(Axis::Y), &[ball], pointer);
    let by_pair = gizmo.drag_placements(
        Handle::Ring(Axis::Y),
        &[(position, rotation)],
        pointer,
        &Camera::fixed(),
        VIEWPORT,
    );
    assert_vec(by_pair[0].0, by_solid[0].position());
    assert_vec(by_pair[0].1, by_solid[0].rotation());
    assert!((by_pair[0].0 - position).length() > 1.0);
}

#[test]
fn drag_placements_ignores_the_scale_handles() {
    let gizmo = gizmo_at(GizmoMode::Scale, &[sphere(50.0, DVec3::ZERO)]);
    let start = [(DVec3::new(10.0, 20.0, 30.0), DVec3::new(0.1, 0.2, 0.3))];
    let pointer = between(DVec3::X * 90.0, DVec3::X * 180.0, false);
    for handle in [Handle::ScaleBox(Axis::X), Handle::ScaleCentre] {
        let result = gizmo.drag_placements(handle, &start, pointer, &Camera::fixed(), VIEWPORT);
        assert_eq!(result, start.to_vec());
    }
}
