// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window check of a tube skirt: two rectangles are sewn at both sides with clicks, draped
//! on a cone, and the hem of the front is dragged down in the 2D view.

use std::f64::consts::PI;

use egui::Modifiers;
use glam::{DVec3, dvec2, dvec3};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{ObjectId, Value};
use seamwright_sim::{FlatMeshes, cloth_point, piece_cloths, seam_places};

use super::drape::{simulate_on, stop, stored_cloths};
use super::drape_exit::settle;
use super::exit_cases::click_menu;
use super::sewing_exit::click_pattern;
use crate::fixtures::{Shell, piece_bounds, shell_rect};

/// The width of each rectangle, in millimetres.
const WIDTH_MM: f64 = 450.0;

/// The height of each rectangle, in millimetres.
const HEIGHT_MM: f64 = 400.0;

/// The pattern x of the lower left corner of the back rectangle, in millimetres.
const BACK_X_MM: f64 = 550.0;

/// The height of the lower edge of each panel above the ground before the drape, in millimetres.
const LIFT_MM: f64 = 480.0;

/// The distance of each panel from the axis of the cone before the drape, in millimetres.
const DEPTH_MM: f64 = 140.0;

/// The radius of the cone, in millimetres.
const CONE_RADIUS_MM: f64 = 250.0;

/// The height of the cone, in millimetres.
const CONE_HEIGHT_MM: f64 = 1000.0;

/// The pattern height of the clicks that sew the sides, in millimetres.
const CLICK_Y_MM: f64 = 350.0;

/// How far the hem of the front is dragged down on the pattern, in millimetres.
const DRAG_MM: f64 = 100.0;

/// The half width of the middle of the hem whose height is measured, in millimetres.
const HEM_HALF_MM: f64 = 30.0;

/// A shell with a cone, a front rectangle before it and a back rectangle behind it, turned to
/// face the front one, and the 2D view in front showing both pieces. Returns the shell and the
/// front piece.
fn exit_scene() -> (Shell, ObjectId) {
    let (mut shell, _dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    let size = dvec2(WIDTH_MM, HEIGHT_MM);
    let pieces = [0.0, BACK_X_MM].map(|x| shell_rect(&mut shell, dvec2(x, 0.0), size));
    // The back panel is turned half a turn about the vertical axis, so its pattern x runs from
    // its position towards negative world x.
    let positions = [
        dvec3(-WIDTH_MM / 2.0, LIFT_MM, DEPTH_MM),
        dvec3(BACK_X_MM + WIDTH_MM / 2.0, LIFT_MM, -DEPTH_MM),
    ];
    let rotations = [DVec3::ZERO, dvec3(0.0, PI, 0.0)];
    let params = [
        ("objects", Value::RefList(pieces.to_vec())),
        (
            "position",
            Value::List(positions.map(Value::Point3).to_vec()),
        ),
        (
            "rotation",
            Value::List(rotations.map(Value::Rotation).to_vec()),
        ),
    ];
    shell.run_pattern("scene.transform", &params);
    click_menu(&mut shell, "scene.add_cone");
    let cone = the_cone(&shell);
    let params = [
        ("objects", Value::RefList(vec![cone])),
        ("radius", Value::List(vec![Value::mm(CONE_RADIUS_MM)])),
        ("height", Value::List(vec![Value::mm(CONE_HEIGHT_MM)])),
    ];
    shell.run_pattern("scene.transform", &params);
    shell.show_panel("canvas.pattern");
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    (shell, pieces[0])
}

/// The id of the one solid of the active document, the cone.
fn the_cone(shell: &Shell) -> ObjectId {
    let open = shell.app().session().active_document().unwrap();
    let mut objects = open.editor().document().objects();
    let cone = objects.find(|object| solid_of(object).is_some());
    cone.expect("the document holds the cone").id()
}

/// Shows the 3D view, turns Simulate on with its shortcut, waits for the cloth to settle and
/// turns Simulate off again.
fn drape(shell: &mut Shell) {
    shell.show_panel("view3d.main");
    shell.press("Space");
    assert!(simulate_on(shell));
    settle(shell, false);
    shell.press("Space");
    assert!(!simulate_on(shell));
    stop(shell);
}

/// The world positions, in millimetres, of the vertices of every stored cloth.
fn world_positions(shell: &Shell) -> Vec<(ObjectId, Vec<DVec3>)> {
    let cloths = stored_cloths(shell).into_iter();
    cloths.map(|c| (c.piece, c.positions)).collect()
}

/// The values of every seam of the active document.
fn seams(shell: &Shell) -> Vec<SeamView> {
    let open = shell.app().session().active_document().unwrap();
    let kind = SewingKinds::new().seam;
    let seams = open.editor().document().objects_of_kind(&kind);
    seams.map(|seam| SeamView::read(seam).unwrap()).collect()
}

/// The mean height, in millimetres, of the vertices of the stored cloth of `piece` that lie on
/// its hem, the lower edge of its pattern, within 30 mm of the middle.
fn hem_middle_mm(shell: &Shell, piece: ObjectId) -> f64 {
    let cloths = stored_cloths(shell);
    let cloth = cloths.iter().find(|c| c.piece == piece).unwrap();
    let outline = &cloth.vertices[..cloth.boundary];
    let hem = outline.iter().map(|v| v.y).fold(f64::INFINITY, f64::min);
    let heights: Vec<f64> = outline
        .iter()
        .zip(&cloth.positions)
        .filter(|(v, _)| (v.y - hem).abs() < 0.01 && (v.x - WIDTH_MM / 2.0).abs() <= HEM_HALF_MM)
        .map(|(_, p)| p.y)
        .collect();
    assert!(!heights.is_empty());
    heights.iter().sum::<f64>() / heights.len() as f64
}

/// The widest distance between the two places of a tie of each seam, in millimetres.
fn widest_gaps_mm(shell: &Shell) -> Vec<f64> {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let geometry = PatternGeometry::build(document);
    let flat = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let cloths = stored_cloths(shell);
    let places = seam_places(document, &geometry, &flat);
    places
        .into_iter()
        .map(|seam| {
            let [a, b] = seam.sides.map(|side| {
                side.iter()
                    .map(|spot| {
                        let cloth = cloths.iter().find(|c| c.piece == spot.piece).unwrap();
                        let corners = spot.corners.map(|i| cloth.positions[i as usize]);
                        cloth_point(corners, spot.weights, 0.0)
                    })
                    .collect::<Vec<DVec3>>()
            });
            assert!(!a.is_empty());
            assert_eq!(a.len(), b.len());
            a.iter()
                .zip(&b)
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f64::max)
        })
        .collect()
}

/// The least signed distance of a stored cloth vertex to the cone, in millimetres, negative
/// inside.
fn deepest_mm(shell: &Shell) -> f64 {
    let open = shell.app().session().active_document().unwrap();
    let mut solids = open.editor().document().objects().filter_map(solid_of);
    let cone = solids.next().expect("the document holds the cone");
    let cloths = stored_cloths(shell);
    cloths
        .iter()
        .flat_map(|cloth| &cloth.positions)
        .map(|p| cone.signed_distance(*p).distance)
        .fold(f64::INFINITY, f64::min)
}

/// Two 450 by 400 mm rectangles sewn at both sides with the Sew button drape on a cone as a
/// tube. Dragging the hem of the front 100 mm down in the 2D view leaves the drape where it is
/// with both seams sewn, and the next run hangs the hem lower.
///
/// The hem does not go down by the whole 100 mm: the tube slides down the cone until its hem
/// fits, so added length mostly raises its top. Sides of 500 and 400 mm sewn together stretch
/// the shorter one, which holds the ties apart.
#[test]
fn a_skirt_on_a_cone_follows_a_hem_drag() {
    let (mut shell, front) = exit_scene();

    shell.click("Sew");
    for x in [WIDTH_MM, BACK_X_MM, 0.0, BACK_X_MM + WIDTH_MM] {
        click_pattern(&mut shell, dvec2(x, CLICK_Y_MM));
    }
    drape(&mut shell);
    let draped = world_positions(&shell);
    let hem_before = hem_middle_mm(&shell, front);

    shell.show_panel("canvas.pattern");
    shell.press("D");
    let grabbed = dvec2(WIDTH_MM / 2.0, 0.0);
    shell.canvas_drag(grabbed, grabbed - dvec2(0.0, DRAG_MM), Modifiers::default());
    assert!(
        world_positions(&shell) == draped,
        "the edit moved the cloth in 3D"
    );
    let after = seams(&shell);
    assert_eq!(after.len(), 2);
    assert!(after.iter().all(|seam| seam.sewn));
    // Snapping may shift the end of the drag.
    let drag = -piece_bounds(&shell, front).min.y;
    assert!((drag - DRAG_MM).abs() < 5.0, "the hem went {drag} mm down");

    drape(&mut shell);
    let drop = hem_before - hem_middle_mm(&shell, front);
    assert!(drop > 8.5, "the hem ends only {drop} mm lower");
    for gap in widest_gaps_mm(&shell) {
        assert!(gap < 3.0, "a seam is {gap} mm open");
    }
    let deepest = deepest_mm(&shell);
    assert!(deepest > -1.0, "a vertex is {deepest} mm from the cone");
    assert!(seams(&shell).iter().all(|seam| seam.sewn));
}
