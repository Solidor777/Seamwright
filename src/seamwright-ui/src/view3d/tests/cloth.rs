// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the cloth layer in the 3D view: what is drawn for a piece and a pin, what a click
//! picks and what a running cloth shows.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::Pos2;
use glam::{DVec2, DVec3, dvec2, dvec3};
use seamwright_cmd::Selection;
use seamwright_cmd::control::{
    ControlAnswer, ControlReply, ControlRequest, FindPlace, FoundPlace, FoundState,
};
use seamwright_doc::view::ViewCamera;
use seamwright_doc::{KindId, ObjectId, ParamValues, QualifiedName, Value};
use seamwright_render::canvas::{CanvasPalette, seam_colour};
use seamwright_render::view3d::{Camera, SELECTED_COLOUR, SceneCloth, SceneLine};
use seamwright_sim::{CMD_ADD_PIN, CMD_SIMULATE, SOLVER_PROCESSOR, Snapshot};

use super::picking::{add, selected, shell_with_view};
use crate::canvas::CanvasSettings;
use crate::fixtures::{Shell, shell_first_edge, shell_rect, shell_sew};
use crate::view3d::cloth::ClothLayer;
use crate::view3d::{CMD_SELECT_TOOL, SeamLook, camera_command};

/// The longest a test waits for the worker, in seconds.
const WAIT_BOUND_S: u64 = 10;

/// The longest a test waits for the worker when that is only set-up, in seconds.
const SET_UP_BOUND_S: u64 = 60;

/// A shell whose 3D view shows one 600 mm square piece at its default placement, seen from
/// the front camera.
pub(super) fn shell_with_piece() -> Shell {
    let mut shell = shell_with_view();
    let size = [("width", Value::mm(600.0)), ("height", Value::mm(600.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command(camera_command(ViewCamera::Front));
    shell
}

/// The only piece of the active document.
pub(super) fn the_piece(shell: &Shell) -> ObjectId {
    let kind = KindId::parse("pattern.piece").unwrap();
    let open = shell.app().session().active_document().unwrap();
    let id = open.editor().document().objects_of_kind(&kind).next();
    id.unwrap().id()
}

/// The cloths of the last scene the view built.
pub(super) fn drawn_cloths(shell: &Shell) -> Vec<SceneCloth> {
    shell.app().view3d_drawn().unwrap().0.cloths.clone()
}

/// The middle of the bounds of the vertices of `cloth`, in millimetres.
pub(super) fn centre_of(cloth: &SceneCloth) -> DVec3 {
    let low = cloth.positions().iter().fold(DVec3::MAX, |a, b| a.min(*b));
    let high = cloth.positions().iter().fold(DVec3::MIN, |a, b| a.max(*b));
    (low + high) / 2.0
}

/// Whether `point` lies inside or on the triangle `a`, `b`, `c`, all in screen points.
fn inside(point: Pos2, [a, b, c]: [Pos2; 3]) -> bool {
    let side = |p: Pos2, q: Pos2| (q.x - p.x) * (point.y - p.y) - (q.y - p.y) * (point.x - p.x);
    let signs = [side(a, b), side(b, c), side(c, a)];
    signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0)
}

/// Whether a triangle of the drawn cloth covers the screen position `at`.
fn covered(shell: &Shell, at: Pos2) -> bool {
    drawn_cloths(shell).iter().any(|cloth| {
        cloth.triangles().iter().any(|triangle| {
            inside(
                at,
                triangle.map(|i| shell.view3d_point(cloth.positions()[i as usize])),
            )
        })
    })
}

/// A piece is drawn as one cloth flat at its placement, and the screen position of its middle is
/// covered by it under the front camera.
#[test]
fn a_new_piece_shows_as_flat_cloth_facing_the_front_camera() {
    let shell = shell_with_piece();
    let cloths = drawn_cloths(&shell);
    assert_eq!(cloths.len(), 1);
    assert!(
        cloths[0]
            .positions()
            .iter()
            .all(|p| (p.z - 300.0).abs() < 1e-9)
    );
    assert!(covered(&shell, shell.view3d_point(centre_of(&cloths[0]))));
}

/// The same piece is covered from the back camera, and a ray from behind hits it: the cloth is
/// drawn and picked from both sides.
#[test]
fn the_back_of_a_piece_is_drawn() {
    let mut shell = shell_with_piece();
    shell.run_command(camera_command(ViewCamera::Back));
    let middle = centre_of(&drawn_cloths(&shell)[0]);
    let at = shell.view3d_point(middle);
    assert!(covered(&shell, at));
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![the_piece(&shell)]);
}

/// A click on the cloth selects its piece.
#[test]
fn clicking_a_piece_selects_it() {
    let mut shell = shell_with_piece();
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![the_piece(&shell)]);
}

/// A pin in front of the cloth is picked before it, and a click on it selects the pin.
#[test]
fn clicking_a_pin_selects_it() {
    let mut shell = shell_with_piece();
    shell.run_command(CMD_SELECT_TOOL);
    let piece = the_piece(&shell);
    let middle = centre_of(&drawn_cloths(&shell)[0]);
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("at", Value::Point3(middle + DVec3::Z * 20.0)),
    ];
    shell.run_pattern("sim.add_pin", &params);
    let pin = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document()
        .objects()
        .last()
        .unwrap()
        .id();
    assert_eq!(shell.app().view3d_drawn().unwrap().0.pins.len(), 1);
    let at = shell.view3d_point(middle + DVec3::Z * 20.0);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![pin]);
}

/// A cube between the camera and the piece is the nearest hit, and a click on the piece where no
/// cube covers it selects the piece.
#[test]
fn a_cube_in_front_of_a_piece_is_picked_first() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    let middle = centre_of(&drawn_cloths(&shell)[0]);
    let moved = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(dvec3(
                -middle.x,
                100.0 - middle.y,
                -300.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &moved);
    shell.select(&[]);
    let behind = shell.view3d_point(dvec3(0.0, 100.0, 100.0));
    assert!(covered(&shell, behind));
    shell.click_view3d(behind, false);
    assert_eq!(selected(&shell), vec![cube]);
    let bare = shell.view3d_point(dvec3(0.0, 280.0, 0.0));
    assert!(covered(&shell, bare));
    shell.click_view3d(bare, false);
    assert_eq!(selected(&shell), vec![piece]);
}

/// With Simulate on, the cloth is drawn from the positions of the snapshot the view read
/// themselves, not from a copy of them, and those positions are not the flat ones.
#[test]
fn timed_a_running_piece_is_drawn_from_the_snapshots_positions() {
    let mut shell = shell_with_piece();
    let flat = drawn_cloths(&shell)[0].positions().to_vec();
    shell.run(CMD_SIMULATE, ParamValues::new());
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    let (drawn, snapshot) = loop {
        shell.step();
        let (scene, snapshot) = shell.app().view3d_drawn().unwrap();
        if let Some(snapshot) = snapshot
            && snapshot.steps > 0
        {
            break (scene.cloths[0].clone(), snapshot);
        }
        assert!(Instant::now() < bound, "no step was drawn within the bound");
        std::thread::sleep(Duration::from_millis(1));
    };
    shell.run(CMD_SIMULATE, ParamValues::new());
    assert_eq!(drawn.positions().as_ptr(), snapshot.pieces[0].1.as_ptr());
    assert_ne!(drawn.positions(), flat.as_slice());
}

/// A camera change rebuilds the scene and keeps the numbers of the solids and of the cloth.
#[test]
fn a_camera_change_keeps_the_numbers_of_the_solids_and_the_cloth() {
    let mut shell = shell_with_piece();
    add(&mut shell, "cube", dvec3(400.0, 0.0, 0.0), None);
    let before = shell.app().view3d_drawn().unwrap().0;
    let middle = shell.app().view3d_rect().unwrap().center();
    shell.wheel_view3d(middle, 100.0);
    let after = shell.app().view3d_drawn().unwrap().0;
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(after.solids_change, before.solids_change);
    assert_eq!(
        after.cloths[0].positions_change,
        before.cloths[0].positions_change
    );
    assert_eq!(after.cloths[0].mesh_change, before.cloths[0].mesh_change);
}

/// The point `distance` millimetres from `target` toward the camera along the pointer ray
/// through `target`: a point that hides `target` from the camera.
pub(super) fn in_front_of(shell: &Shell, target: DVec3, distance: f64) -> DVec3 {
    let open = shell.app().session().active_document().unwrap();
    let camera = Camera::from_pose(open.view_state().active_pose());
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let at = shell.view3d_point(target) - rect.min;
    let ray = camera.ray(dvec2(f64::from(at.x), f64::from(at.y)), viewport);
    target - ray.dir * distance
}

/// Locks the piece `piece`.
pub(super) fn lock_piece(shell: &mut Shell, piece: ObjectId) {
    shell.run_pattern("pattern.lock", &[("objects", Value::RefList(vec![piece]))]);
}

/// A click on a locked piece selects nothing, and a click where a cube lies behind a locked
/// piece selects the cube.
#[test]
fn a_primary_click_skips_a_locked_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    let cube = add(&mut shell, "cube", dvec3(300.0, 0.0, 0.0), None);
    shell.select(&[]);
    let front = dvec3(300.0, 100.0, 100.0);
    let at = shell.view3d_point(front);
    shell.click_view3d(at, false);
    assert_eq!(
        selected(&shell),
        vec![piece],
        "the unlocked piece is nearer"
    );
    lock_piece(&mut shell, piece);
    shell.select(&[]);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cube]);
    let bare = shell.view3d_point(dvec3(500.0, 500.0, 300.0));
    shell.click_view3d(bare, false);
    assert!(selected(&shell).is_empty());
}

/// The right-click menu still reaches a locked piece: it selects the piece and offers Reset Cloth.
#[test]
fn the_right_click_menu_reaches_a_locked_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    lock_piece(&mut shell, piece);
    shell.select(&[]);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.right_click_view3d(at);
    assert!(shell.has_in_menu("Reset Cloth"));
    assert_eq!(selected(&shell), vec![piece]);
}

/// A run's snapshot whose vertex count differs from the piece's mesh is not drawn, so a
/// triangle index never reaches past the positions; a snapshot of the same count is drawn.
#[test]
fn a_snapshot_of_another_mesh_is_not_drawn() {
    let shell = shell_with_piece();
    let piece = the_piece(&shell);
    let flat = drawn_cloths(&shell)[0].clone();
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let nobody = Selection::from_ids(Vec::<ObjectId>::new());
    let snapshot = |positions: Vec<DVec3>| Snapshot {
        pieces: vec![(piece, positions)],
        settled: false,
        time_s: 0.0,
        steps: 1,
        pin_sides: vec![],
        pin_pulls_n: vec![],
        seams: vec![],
        solver: QualifiedName::parse(SOLVER_PROCESSOR).unwrap(),
        fallback: None,
    };
    let mut layer = ClothLayer::new();
    let shorter = flat.positions()[..flat.positions().len() - 1].to_vec();
    let (cloths, ..) = layer.build(
        (1, document),
        &nobody,
        Some(&Arc::new(snapshot(shorter))),
        look(),
    );
    assert_eq!(cloths[0].positions(), flat.positions());
    let mut longer = flat.positions().to_vec();
    longer.push(DVec3::ZERO);
    let (cloths, ..) = layer.build(
        (1, document),
        &nobody,
        Some(&Arc::new(snapshot(longer))),
        look(),
    );
    assert_eq!(cloths[0].positions(), flat.positions());
    let lifted: Vec<DVec3> = flat.positions().iter().map(|p| *p + DVec3::Y).collect();
    let (cloths, ..) = layer.build(
        (1, document),
        &nobody,
        Some(&Arc::new(snapshot(lifted.clone()))),
        look(),
    );
    assert_eq!(cloths[0].positions(), lifted);
}

/// A new snapshot gives the drawn cloth a new positions number and keeps its mesh number; the
/// same snapshot again keeps both.
#[test]
fn a_new_snapshot_changes_only_the_positions_number() {
    let shell = shell_with_piece();
    let piece = the_piece(&shell);
    let flat = drawn_cloths(&shell)[0].clone();
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let nobody = Selection::from_ids(Vec::<ObjectId>::new());
    let snapshot = |positions: Vec<DVec3>| Snapshot {
        pieces: vec![(piece, positions)],
        settled: false,
        time_s: 0.0,
        steps: 1,
        pin_sides: vec![],
        pin_pulls_n: vec![],
        seams: vec![],
        solver: QualifiedName::parse(SOLVER_PROCESSOR).unwrap(),
        fallback: None,
    };
    let lifted: Vec<DVec3> = flat.positions().iter().map(|p| *p + DVec3::Y).collect();
    let mut layer = ClothLayer::new();
    let first = Arc::new(snapshot(lifted.clone()));
    let (a, ..) = layer.build((1, document), &nobody, Some(&first), look());
    let (b, ..) = layer.build((1, document), &nobody, Some(&first), look());
    let (c, ..) = layer.build(
        (1, document),
        &nobody,
        Some(&Arc::new(snapshot(lifted))),
        look(),
    );
    assert_eq!(
        (b[0].positions_change, b[0].mesh_change),
        (a[0].positions_change, a[0].mesh_change)
    );
    assert_ne!(c[0].positions_change, a[0].positions_change);
    assert_eq!(c[0].mesh_change, a[0].mesh_change);
}

/// The layer builds afresh for another document handle at the same revision.
#[test]
fn another_document_at_the_same_revision_is_built_afresh() {
    let shell = shell_with_piece();
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let nobody = Selection::from_ids(Vec::<ObjectId>::new());
    let mut layer = ClothLayer::new();
    let (a, ..) = layer.build((1, document), &nobody, None, look());
    let (b, ..) = layer.build((2, document), &nobody, None, look());
    assert_ne!(b[0].positions_change, a[0].positions_change);
}

/// A frame that rebuilds the scene of a piece after an edit records the parts of the cloth build
/// one level below the cloth build, which sits one level below the scene scope. Adding a cube
/// changes the document's revision, which is what makes the layer build the pattern geometry
/// again. Only the lines of the thread that marks the frame are read: tests that run beside this
/// one draw shells of their own.
#[cfg(feature = "profile")]
#[test]
fn a_scene_build_records_the_parts_of_the_cloth_build() {
    let mut shell = shell_with_piece();
    let session = seamwright_prof::start(seamwright_prof::SessionConfig {
        groups: Some(vec!["ui".to_owned()]),
        ..seamwright_prof::SessionConfig::default()
    });
    seamwright_prof::frame!();
    add(&mut shell, "cube", dvec3(400.0, 0.0, 0.0), None);
    let text = session.finish().unwrap();
    let depth = |name: &str| {
        let head = format!("{name} ui ");
        let line = text
            .lines()
            .skip_while(|line| !line.starts_with("# summary"))
            .skip(1)
            .take_while(|line| !line.is_empty() && !line.starts_with("  ["))
            .find(|line| line.trim_start().starts_with(&head))
            .unwrap_or_else(|| panic!("no summary line for {name}"));
        line.len() - line.trim_start().len()
    };
    let scene = depth("view3d.scene");
    assert_eq!(depth("view3d.cloth_build"), scene + 2);
    for part in ["view3d.geometry", "view3d.cloth_lists", "view3d.pin_places"] {
        assert_eq!(depth(part), scene + 4, "{part}");
    }
}

/// The scene of the view names the document it shows: another one after a change of document, so
/// the shapes prepared for the first are not drawn in the second.
#[test]
fn the_scene_names_the_document_it_shows() {
    let mut shell = shell_with_piece();
    let first = shell.app().view3d_drawn().unwrap().0;
    shell.run_command("seamwright.new");
    shell.frame();
    let second = shell.app().view3d_drawn().unwrap().0;
    assert!(second.cloths.is_empty());
    assert_ne!(first.document, second.document);
}

/// A shell whose 3D view shows two 200 mm high pieces side by side from the front camera, the
/// first 200 mm wide and the second 150 mm, sewn along their first edges, with nothing selected.
/// Returns the pieces and the seam.
fn sewn_shell() -> (Shell, [ObjectId; 2], ObjectId) {
    let mut shell = shell_with_view();
    let pieces = [(0.0, 200.0), (250.0, 150.0)]
        .map(|(x, width)| shell_rect(&mut shell, dvec2(x, 200.0), dvec2(width, 200.0)));
    let sides = pieces.map(|piece| shell_first_edge(&shell, piece));
    let seam = shell_sew(&mut shell, sides);
    shell.run_command(camera_command(ViewCamera::Front));
    shell.select(&[]);
    (shell, pieces, seam)
}

/// The lines of the last scene the view built.
fn drawn_lines(shell: &Shell) -> Vec<SceneLine> {
    shell.app().view3d_drawn().unwrap().0.lines.clone()
}

/// The look of the seam lines in the light theme with the settings a new window has.
fn look() -> SeamLook {
    SeamLook::of(&CanvasSettings::default(), false)
}

/// The distance from `point` to the nearest edge of the drawn cloths that one triangle alone has,
/// millimetres.
fn to_edge_mm(cloths: &[SceneCloth], point: DVec3) -> f64 {
    let mut least = f64::INFINITY;
    for cloth in cloths {
        let mut edges: BTreeMap<(u32, u32), usize> = BTreeMap::new();
        for [a, b, c] in cloth.triangles() {
            for (p, q) in [(*a, *b), (*b, *c), (*c, *a)] {
                *edges.entry((p.min(q), p.max(q))).or_default() += 1;
            }
        }
        for ((p, q), _) in edges.iter().filter(|(_, count)| **count == 1) {
            let (a, b) = (
                cloth.positions()[*p as usize],
                cloth.positions()[*q as usize],
            );
            let t = ((point - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            least = least.min(point.distance(a.lerp(b, t)));
        }
    }
    least
}

/// Runs Simulate until the worker has taken some steps, then stops it, so the document stores a
/// drape.
fn store_a_drape(shell: &mut Shell) {
    shell.run(CMD_SIMULATE, ParamValues::new());
    let handle = shell.app().session().active().unwrap();
    let bound = Instant::now() + Duration::from_secs(SET_UP_BOUND_S);
    while !shell
        .app()
        .sim()
        .snapshot(handle)
        .is_some_and(|snapshot| snapshot.steps >= 30)
    {
        assert!(Instant::now() < bound, "no steps within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.run(CMD_SIMULATE, ParamValues::new());
    shell.frame();
}

/// Each side of a seam has a line along its draped edge in the seam's colour, within 1 mm of the
/// edge. No line shows with Show Seams off, and a seam whose sides differ too much takes the
/// warning colour while Check Seams is on.
#[test]
fn a_seam_is_drawn_along_both_sides_on_the_cloth() {
    let (mut shell, pieces, seam) = sewn_shell();
    let flat = drawn_cloths(&shell)[0].positions().to_vec();
    store_a_drape(&mut shell);
    shell.select(&[]);
    shell.frame();
    let cloths = drawn_cloths(&shell);
    assert_ne!(cloths[0].positions(), flat.as_slice());
    let lines = drawn_lines(&shell);
    let palette = if shell.is_dark() {
        CanvasPalette::dark()
    } else {
        CanvasPalette::light()
    };
    let ends: Vec<DVec3> = lines.iter().flat_map(|line| [line.from, line.to]).collect();
    for end in &ends {
        assert!(to_edge_mm(&cloths, *end) <= 1.0, "{end} is off the edges");
    }
    for index in 0..pieces.len() {
        let near = |end: &&DVec3| to_edge_mm(&cloths[index..=index], **end) <= 1.0;
        assert!(ends.iter().filter(near).count() > 2, "no line on {index}");
    }
    let colour = seam_colour(seam, &palette);
    assert!(lines.iter().all(|line| line.colour == colour));

    shell.run_command("canvas.toggle_seams");
    shell.frame();
    assert!(drawn_lines(&shell).is_empty());

    shell.run_command("canvas.toggle_seams");
    shell.run_command("canvas.toggle_check_seams");
    shell.frame();
    let warning = palette.warning.0.map(|c| f32::from(c) / 255.0);
    let lines = drawn_lines(&shell);
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|line| line.colour == warning));
}

/// A right-click where a left click would select a seam selects that seam and offers Reverse Seam
/// and Delete, not the entries of the piece behind it.
#[test]
fn the_right_click_menu_reaches_a_seam() {
    let (mut shell, _, seam) = sewn_shell();
    shell.run_command(CMD_SELECT_TOOL);
    let [x, y] = find_seam(&mut shell, seam).at.unwrap();
    shell.right_click_view3d(egui::pos2(x as f32, y as f32 + 4.0));
    assert_eq!(selected(&shell), vec![seam]);
    assert!(shell.has_in_menu("Reverse Seam") && shell.has_in_menu("Delete"));
    assert!(!shell.has_in_menu("Reset Cloth"));
}

/// Where the middle of the first side of `seam` shows, through a Find point call.
fn find_seam(shell: &mut Shell, seam: ObjectId) -> FoundPlace {
    let slot: Arc<Mutex<Option<ControlReply>>> = Arc::default();
    let put = Arc::clone(&slot);
    let place = FindPlace::ClothSeam {
        seam,
        side: 0,
        at: 0.5,
    };
    shell
        .app()
        .control()
        .send(ControlRequest::FindPoint(place), move |reply| {
            *put.lock().unwrap() = Some(reply);
        });
    for _ in 0..100 {
        shell.frame();
        if let Some(reply) = slot.lock().unwrap().take() {
            match reply.expect("the call is answered") {
                ControlAnswer::Found(found) => return found,
                other => panic!("{other:?}"),
            }
        }
    }
    panic!("the call was not answered");
}

/// A click where Find point puts a seam selects the seam, which takes the selection colour. A
/// hidden seam is not hit, a pin there wins, and a seam behind another cloth is not hit.
#[test]
fn a_click_on_a_seam_in_3d_selects_it() {
    let (mut shell, pieces, seam) = sewn_shell();
    shell.run_command(CMD_SELECT_TOOL);
    let found = find_seam(&mut shell, seam);
    assert_eq!(found.state, FoundState::Visible);
    let [x, y] = found.at.unwrap();
    let at = egui::pos2(x as f32, y as f32);
    // Below the bottom edge of the piece, where the ray meets no cloth, but within reach.
    let beside = at + egui::vec2(0.0, 4.0);
    assert!(!covered(&shell, beside));
    shell.click_view3d(beside, false);
    assert_eq!(selected(&shell), vec![seam]);
    shell.frame();
    let [r, g, b] = SELECTED_COLOUR;
    assert!(
        drawn_lines(&shell)
            .iter()
            .all(|l| l.colour == [r, g, b, 1.0])
    );

    shell.run_command("canvas.toggle_seams");
    shell.select(&[]);
    assert_eq!(find_seam(&mut shell, seam).state, FoundState::Hidden);
    shell.click_view3d(at - egui::vec2(0.0, 2.0), false);
    assert_eq!(selected(&shell), vec![pieces[0]]);
    shell.run_command("canvas.toggle_seams");

    // The first side of the seam is the bottom edge of the first piece, at its default placement.
    // Its marker, 6 mm in radius, is set 5.5 mm along the seam from the middle, so the ray through
    // the middle only grazes it, less than 5 mm in front of the line.
    let pin = [
        ("piece", Value::Ref(Some(pieces[0]))),
        ("anchor", Value::Point(dvec2(105.5, 200.0))),
        ("at", Value::Point3(dvec3(105.5, 200.0, 300.0))),
    ];
    shell.run_pattern(CMD_ADD_PIN, &pin);
    shell.select(&[]);
    shell.click_view3d(at, false);
    let kind = KindId::parse("sim.pin").unwrap();
    let open = shell.app().session().active_document().unwrap();
    let mut pins = open.editor().document().objects_of_kind(&kind);
    let pin = pins.next().unwrap().id();
    drop(pins);
    assert_eq!(selected(&shell), vec![pin]);
    shell.run_command("seamwright.delete");

    let cover = shell_rect(&mut shell, dvec2(600.0, 600.0), dvec2(400.0, 400.0));
    let place = [
        ("objects", Value::RefList(vec![cover])),
        (
            "position",
            Value::List(vec![Value::Point3(dvec3(-700.0, -600.0, 500.0))]),
        ),
    ];
    shell.run_pattern("scene.transform", &place);
    shell.select(&[]);
    assert_eq!(find_seam(&mut shell, seam).state, FoundState::Covered);
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cover]);
}
