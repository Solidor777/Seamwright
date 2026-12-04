// SPDX-License-Identifier: GPL-3.0-only
use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::{Solid, SolidShape, rotation_matrix};

use super::{Axis, Gizmo, GizmoMode, GizmoPointer, Handle};
use crate::view3d::{Camera, selection_centre};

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
fn between(from: DVec3, to: DVec3, step: bool) -> GizmoPointer {
    GizmoPointer {
        from: screen(from),
        to: screen(to),
        step,
    }
}

/// A gizmo of `mode` at the centre of the selection `solids`.
fn gizmo_at(mode: GizmoMode, solids: &[Solid]) -> Gizmo {
    Gizmo {
        mode,
        centre: selection_centre(solids).unwrap(),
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
        };
        let pointer = screen(offset * unit);
        assert_eq!(
            gizmo.hit(&camera, VIEWPORT, pointer),
            Some(handle),
            "{handle:?}"
        );
    }
}

#[test]
fn a_pointer_far_from_the_gizmo_hits_nothing() {
    let camera = Camera::fixed();
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        let gizmo = Gizmo {
            mode,
            centre: DVec3::ZERO,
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
        step: false,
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
        step: true,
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
