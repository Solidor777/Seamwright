// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window check of sewing: two level squares over a cube are sewn with clicks on the
//! pattern, hang over the cube when Simulate is started with its shortcut, and the seam is
//! deleted from the 3D view.

use std::f64::consts::FRAC_PI_2;

use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_cmd::control::{ControlAnswer, ControlRequest, FindPlace, FoundState};
use seamwright_doc::cloth::ClothView;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{ObjectId, Value};
use seamwright_sim::{FlatMeshes, SeamPlaces, cloth_point, piece_cloths, seam_places};

use super::drape::{simulate_on, stop, stored_cloths};
use super::drape_exit::settle;
use super::exit_cases::click_menu;
use crate::fixtures::{Shell, shell_rect};

/// The side of each square, in millimetres.
const SIDE_MM: f64 = 300.0;

/// The distance between the two squares, on the pattern and in the world, in millimetres.
const GAP_MM: f64 = 100.0;

/// The height of the squares above the ground, in millimetres.
const HEIGHT_MM: f64 = 300.0;

/// The pattern height of the two clicks, near the upper end of each edge, in millimetres.
const CLICK_Y_MM: f64 = 250.0;

/// A shell with a 200 mm cube and two level squares 300 mm above the ground, the middle of the
/// gap between them over the middle of the cube, and the 2D view in front showing both pieces.
/// Returns the shell and the squares, the one on the left first.
fn exit_scene() -> (Shell, [ObjectId; 2]) {
    let (mut shell, _dialogs) = Shell::start_with_dialogs();
    shell.show_panel("view3d.main");
    click_menu(&mut shell, "scene.add_cube");
    let pieces = [0.0, SIDE_MM + GAP_MM]
        .map(|x| shell_rect(&mut shell, dvec2(x, 0.0), dvec2(SIDE_MM, SIDE_MM)));
    // Turned level, a pattern point (x, y) is at (x, 0, -y) from the position, so one position
    // keeps the pattern's gap between the pieces.
    let position = dvec3(-(SIDE_MM + GAP_MM / 2.0), HEIGHT_MM, SIDE_MM / 2.0);
    let level = dvec3(-FRAC_PI_2, 0.0, 0.0);
    let params = [
        ("objects", Value::RefList(pieces.to_vec())),
        ("position", Value::List(vec![Value::Point3(position); 2])),
        ("rotation", Value::List(vec![Value::Rotation(level); 2])),
    ];
    shell.run_pattern("scene.transform", &params);
    shell.show_panel("canvas.pattern");
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    (shell, pieces)
}

/// The screen position Find point gives for `place`, which must be visible.
fn find(shell: &mut Shell, place: FindPlace) -> egui::Pos2 {
    let ControlAnswer::Found(found) = shell.control(ControlRequest::FindPoint(place)) else {
        panic!("Find point gave another answer");
    };
    assert_eq!(found.state, FoundState::Visible);
    let [x, y] = found.at.unwrap();
    egui::pos2(x as f32, y as f32)
}

/// Clicks the pattern point `at`, in millimetres, where Find point puts it.
pub(super) fn click_pattern(shell: &mut Shell, at: DVec2) {
    let at = find(shell, FindPlace::Pattern(at.to_array()));
    shell.click_view3d(at, false);
}

/// The id and values of the one seam of the active document.
fn the_only_seam(shell: &Shell) -> (ObjectId, SeamView) {
    let open = shell.app().session().active_document().unwrap();
    let kind = SewingKinds::new().seam;
    let mut seams = open.editor().document().objects_of_kind(&kind);
    let seam = seams.next().expect("the document holds a seam");
    assert!(seams.next().is_none());
    (seam.id(), SeamView::read(seam).unwrap())
}

/// The places of the one seam on the stored cloths.
fn places(shell: &Shell) -> SeamPlaces {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let geometry = PatternGeometry::build(document);
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let mut places = seam_places(document, &geometry, &cloths);
    assert_eq!(places.len(), 1);
    places.remove(0)
}

/// The world positions, in millimetres, of the places of each side of the one seam, in walking
/// order, on the stored cloths.
fn seam_side_points(shell: &Shell) -> [Vec<DVec3>; 2] {
    let cloths = stored_cloths(shell);
    places(shell).sides.map(|side| {
        side.iter()
            .map(|spot| {
                let cloth = cloths.iter().find(|c| c.piece == spot.piece).unwrap();
                let corners = spot.corners.map(|i| cloth.positions[i as usize]);
                cloth_point(corners, spot.weights, 0.0)
            })
            .collect()
    })
}

/// The widest distance between the two places of a tie, in millimetres.
fn widest_gap_mm(shell: &Shell) -> f64 {
    let [a, b] = seam_side_points(shell);
    assert!(!a.is_empty());
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(&b)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max)
}

/// The height of the middle place of the first side of the seam, in millimetres.
fn seam_middle_height_mm(shell: &Shell) -> f64 {
    let [a, _] = seam_side_points(shell);
    a[a.len() / 2].y
}

/// The height of the lowest vertex of the stored cloth of `piece`, in millimetres.
fn lowest_mm(shell: &Shell, piece: ObjectId) -> f64 {
    let cloths = stored_cloths(shell);
    let cloth = cloths.iter().find(|c| c.piece == piece).unwrap();
    cloth
        .positions
        .iter()
        .map(|p| p.y)
        .fold(f64::INFINITY, f64::min)
}

/// The vertex positions of every stored cloth.
fn positions(shell: &Shell) -> Vec<(ObjectId, Vec<DVec3>)> {
    let cloths: Vec<ClothView> = stored_cloths(shell);
    cloths.into_iter().map(|c| (c.piece, c.positions)).collect()
}

/// The selection of the active document.
fn selection(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// Two 300 mm squares level above a cube, sewn at their facing edges with the Sew button and two
/// clicks, close the seam, rest it on the cube top and hang down on both sides. A click on the
/// seam in the 3D view and Delete remove it and leave the cloth as it is.
#[test]
fn two_squares_sewn_with_clicks_hang_over_a_cube() {
    let (mut shell, [left, right]) = exit_scene();

    shell.click("Sew");
    click_pattern(&mut shell, dvec2(SIDE_MM, CLICK_Y_MM));
    click_pattern(&mut shell, dvec2(SIDE_MM + GAP_MM, CLICK_Y_MM));

    shell.show_panel("view3d.main");
    shell.press("Space");
    assert!(simulate_on(&shell));
    settle(&mut shell, false);
    shell.press("Space");
    assert!(!simulate_on(&shell));
    stop(&mut shell);

    let (id, seam) = the_only_seam(&shell);
    assert!(seam.sewn);
    let gap = widest_gap_mm(&shell);
    assert!(gap < 0.5, "the seam is {gap} mm open");
    let height = seam_middle_height_mm(&shell);
    assert!(height > 195.0, "the middle of the seam is {height} mm up");
    for piece in [left, right] {
        let lowest = lowest_mm(&shell, piece);
        assert!(lowest < 100.0, "a square hangs only to {lowest} mm");
    }

    // A click on nothing clears the selection, so the next click is what selects the seam.
    let rect = shell.app().view3d_rect().unwrap();
    shell.click_view3d(rect.right_top() + egui::vec2(-20.0, 60.0), false);
    assert!(selection(&shell).is_empty());
    let cloth_before = positions(&shell);
    let place = FindPlace::ClothSeam {
        seam: id,
        side: 0,
        at: 0.5,
    };
    let at = find(&mut shell, place);
    shell.click_view3d(at, false);
    assert_eq!(selection(&shell), vec![id]);
    shell.press("Delete");
    let open = shell.app().session().active_document().unwrap();
    let kind = SewingKinds::new().seam;
    assert_eq!(open.editor().document().objects_of_kind(&kind).count(), 0);
    assert_eq!(positions(&shell), cloth_before);
}
