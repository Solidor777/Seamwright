// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window check of the cube drape: a square piece is placed above a cube with typed
//! fields, drapes when Simulate is clicked and settles on the cube, read from the stored cloth,
//! the snapshots and the drawn scene.

use std::time::{Duration, Instant};

use glam::{DVec3, dvec2};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{PatternGeometry, PieceView};
use seamwright_doc::scene::solid_of;
use seamwright_geom::{Ray3, Solid};
use seamwright_render::view3d::Camera;
use seamwright_sim::TIME_STEP_S;
use seamwright_sim::mesh::{mesh_rings, piece_rings};

use super::camera_controls::choose_camera_entry;
use super::drape::{click_simulate, hold_simulate, simulate_on, snapshot, stop, stored_cloths};
use super::exit_cases::click_menu;
use crate::fixtures::{Shell, shell_rect, undo_len};

/// The longest the wait for the cloth to settle lasts, in seconds of wall time.
const SETTLE_WALL_BOUND_S: u64 = 120;

/// The longest simulated time the cloth may take to settle, in seconds.
const SETTLE_SIM_BOUND_S: f64 = 10.0;

/// The side of the square piece, in millimetres.
const SIDE_MM: f64 = 500.0;

/// The height of the piece centre above the ground, in millimetres.
const CENTRE_HEIGHT_MM: f64 = 300.0;

/// The height of the cube top, in millimetres.
const CUBE_TOP_MM: f64 = 200.0;

/// The distance the cloth rests above the cube top, in millimetres: the collision thickness.
const REST_ABOVE_MM: f64 = 2.0;

/// The deepest a cloth vertex may be inside the cube, in millimetres.
const MAX_DEPTH_MM: f64 = 0.5;

/// The half side of the square over the cube top whose cloth must rest level, in millimetres.
const FLAT_HALF_MM: f64 = 80.0;

/// How far the cloth over the cube top may sit below its resting height, in millimetres.
const FLAT_BELOW_MM: f64 = 1.5;

/// How far the cloth over the cube top may rise above its resting height, as a fraction of the
/// piece's particle distance: 8 mm at 20 mm and 12 mm at 30 mm. Measured tops above the resting
/// height: 5.2 mm in Normal mode at 20 mm and 8.9 mm in Fitting mode at 30 mm.
const FLAT_ABOVE_PER_PARTICLE: f64 = 0.4;

/// A shell with the 3D view in front, a cube added from the Piece menu and a square piece whose
/// 3D rotation and position are typed in the property panel so that it lies level with its
/// centre at (0, 300, 0) millimetres above the cube. Returns the shell and the piece.
fn exit_scene() -> (Shell, ObjectId) {
    let (mut shell, _dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(SIDE_MM, SIDE_MM));
    shell.enter_value("3D rotation X", "-90");
    shell.enter_value("3D position X", &(-SIDE_MM / 2.0).to_string());
    shell.enter_value("3D position Y", &CENTRE_HEIGHT_MM.to_string());
    shell.enter_value("3D position Z", &(SIDE_MM / 2.0).to_string());
    shell.step();
    (shell, piece)
}

/// The piece's particle distance as stored in the document, in millimetres.
fn particle_distance_mm(shell: &Shell, piece: ObjectId) -> f64 {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(piece).unwrap();
    PieceView::read(object).unwrap().particle_distance_mm
}

/// The cube of the active document as a placed solid.
fn cube(shell: &Shell) -> Solid {
    let open = shell.app().session().active_document().unwrap();
    let mut solids = open.editor().document().objects().filter_map(solid_of);
    let cube = solids.next().expect("the document holds the cube");
    assert!(solids.next().is_none());
    cube
}

/// Runs frames until the run's snapshot reports the cloth settled, failing at the wall bound,
/// and returns the simulated time at settling in seconds. With `full_steps` every snapshot read
/// has its time equal to its step count times `TIME_STEP_S`.
fn settle(shell: &mut Shell, full_steps: bool) -> f64 {
    let bound = Instant::now() + Duration::from_secs(SETTLE_WALL_BOUND_S);
    loop {
        shell.step();
        if let Some(snapshot) = snapshot(shell) {
            if full_steps {
                let expected = snapshot.steps as f64 * TIME_STEP_S;
                assert!(
                    (snapshot.time_s - expected).abs() < 1e-9,
                    "{} against {expected}",
                    snapshot.time_s
                );
            }
            if snapshot.steps > 0 && snapshot.settled {
                return snapshot.time_s;
            }
        }
        assert!(
            Instant::now() < bound,
            "the cloth did not settle within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The distance along `ray` to the nearest of the triangles that the ray crosses, in the units
/// of the ray direction. Source: Moller and Trumbore 1997, "Fast, minimum storage ray-triangle
/// intersection".
fn nearest_triangle(ray: &Ray3, positions: &[DVec3], triangles: &[[u32; 3]]) -> Option<f64> {
    triangles
        .iter()
        .filter_map(|triangle| {
            let [a, b, c] = triangle.map(|i| positions[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let p = ray.dir.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-12 {
                return None;
            }
            let t_vec = ray.origin - a;
            let u = t_vec.dot(p) / det;
            let q = t_vec.cross(e1);
            let v = ray.dir.dot(q) / det;
            let t = e2.dot(q) / det;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
        })
        .min_by(f64::total_cmp)
}

/// Whether the surface drawn at the pixel above the cube's top centre is the cloth: the pixel's
/// ray crosses a drawn cloth triangle before the cube. The cloth is the only thing drawn with
/// the cloth colour, so this is the surface that decides the pixel's colour.
fn cloth_covers_the_cube_top(shell: &Shell) -> bool {
    let at = shell.view3d_point(DVec3::new(0.0, CUBE_TOP_MM, 0.0));
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let pixel = dvec2(f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y));
    let open = shell.app().session().active_document().unwrap();
    let camera = Camera::from_pose(open.view_state().active_pose());
    let ray = camera.ray(pixel, viewport);
    let (scene, _) = shell.app().view3d_drawn().unwrap();
    let cloth = &scene.cloths[0];
    let cloth_hit = nearest_triangle(&ray, &cloth.positions, &cloth.triangles);
    let solid_hit = scene
        .solids
        .iter()
        .filter_map(|drawn| drawn.solid.ray_hit(&ray))
        .min_by(f64::total_cmp);
    match (cloth_hit, solid_hit) {
        (Some(cloth), Some(solid)) => cloth < solid,
        (Some(_), None) => true,
        _ => false,
    }
}

/// Clicks Simulate, waits for the cloth to settle, clicks Simulate again and checks the drape
/// against the cube: one undo step, no vertex deeper than 0.5 mm inside the cube, the cloth over
/// the cube top level at its resting height, settling within 10 s of simulated time, and the
/// cloth drawn over the cube top in the Top camera. Returns the vertex count of the stored cloth.
fn drape_and_check(shell: &mut Shell, piece: ObjectId, full_steps: bool) -> usize {
    let steps = undo_len(shell);
    click_simulate(shell);
    assert!(simulate_on(shell));
    let time_s = settle(shell, full_steps);
    assert!(time_s <= SETTLE_SIM_BOUND_S, "settled at {time_s} s");
    click_simulate(shell);
    stop(shell);
    assert_eq!(undo_len(shell), steps + 1, "one undo step for the drape");

    let cloths = stored_cloths(shell);
    assert_eq!(cloths.len(), 1);
    assert_eq!(cloths[0].piece, piece);
    let cube = cube(shell);
    let above_mm = FLAT_ABOVE_PER_PARTICLE * particle_distance_mm(shell, piece);
    for p in &cloths[0].positions {
        let depth = cube.signed_distance(*p).distance;
        assert!(depth >= -MAX_DEPTH_MM, "{p} is {depth} mm inside the cube");
        if p.x.abs() <= FLAT_HALF_MM && p.z.abs() <= FLAT_HALF_MM {
            let level = p.y - (CUBE_TOP_MM + REST_ABOVE_MM);
            assert!(
                (-FLAT_BELOW_MM..=above_mm).contains(&level),
                "{p} is {level} mm from the resting height"
            );
        }
    }

    choose_camera_entry(shell, "Top");
    shell.step();
    assert!(cloth_covers_the_cube_top(shell));
    cloths[0].vertices.len()
}

/// A square piece of 500 mm placed above a 200 mm cube with typed fields drapes over it when
/// Simulate is clicked and settles within 10 s of simulated time, in Normal mode at the default
/// particle distance of 20 mm.
#[test]
fn a_square_piece_drapes_over_a_cube_and_settles_through_the_window() {
    let (mut shell, piece) = exit_scene();
    assert!((particle_distance_mm(&shell, piece) - 20.0).abs() < 1e-9);
    drape_and_check(&mut shell, piece, true);
}

/// The same scene at a particle distance of 30 mm typed in the property panel and the Fitting
/// mode picked from the Simulate pop-up meshes the piece at 30 mm and settles over the cube.
#[test]
fn a_square_piece_at_30_mm_drapes_over_a_cube_in_fitting_mode_through_the_window() {
    let (mut shell, piece) = exit_scene();
    shell.enter_value("Particle distance", "30");
    assert!((particle_distance_mm(&shell, piece) - 30.0).abs() < 1e-9);
    hold_simulate(&mut shell);
    shell.click("Fitting");
    let count = drape_and_check(&mut shell, piece, false);
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let rings = piece_rings(geometry.piece(piece).unwrap(), 30.0);
    let expected = mesh_rings(&rings, 30.0).unwrap().vertices.len();
    assert_eq!(count, expected);
}
