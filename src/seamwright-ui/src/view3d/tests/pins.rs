// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin tool of the 3D view: clicks on cloth and on pins, the exclusion with the
//! Transform tool, and deleting a selected pin.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandId;
use seamwright_cmd::Selection;
use seamwright_doc::Value;
use seamwright_doc::cloth::{ClothKinds, PinView};

use super::cloth::{centre_of, drawn_cloths, in_front_of, lock_piece, shell_with_piece, the_piece};
use super::picking::{add, selected};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::cloth::ClothLayer;
use crate::view3d::pins::{second_click, space_point};
use crate::view3d::{CMD_PIN_TOOL, CMD_TRANSFORM_TOOL};
use seamwright_doc::view::ViewCamera;
use seamwright_geom::Ray3;
use seamwright_sim::Snapshot;

/// The pins of the active document.
fn pins_of(shell: &Shell) -> Vec<PinView> {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let kinds = ClothKinds::new();
    let objects = document.objects_of_kind(&kinds.pin);
    objects
        .filter_map(|object| PinView::read(object).ok())
        .collect()
}

/// Whether `command` is marked as on.
fn is_on(shell: &Shell, command: &str) -> bool {
    let id = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&id).unwrap().1
}

/// Adds a pin on the piece at its flat vertex 0, pinned at `at`.
fn add_pin_at(shell: &mut Shell, at: DVec3) {
    let piece = the_piece(shell);
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("at", Value::Point3(at)),
    ];
    shell.run_pattern("sim.add_pin", &params);
}

/// With the pin tool on, a click on a locked piece adds no pin.
#[test]
fn the_pin_tool_skips_a_locked_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    lock_piece(&mut shell, piece);
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
}

/// With the pin tool on, a click where a sphere hides the cloth starts no pin, and two clicks on
/// cloth nothing hides add one.
#[test]
fn a_primitive_in_front_of_the_cloth_blocks_the_pin_click() {
    let mut shell = shell_with_piece();
    let hidden = DVec3::new(300.0, 300.0, 300.0);
    let blocker = in_front_of(&shell, hidden, 200.0);
    add(&mut shell, "sphere", blocker, Some(50.0));
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    shell.click_view3d(shell.view3d_point(hidden), false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
    shell.click_view3d(shell.view3d_point(DVec3::new(500.0, 100.0, 300.0)), false);
    assert!(pins_of(&shell).is_empty());
    shell.click_view3d(shell.view3d_point(DVec3::new(100.0, 100.0, 300.0)), false);
    assert_eq!(pins_of(&shell).len(), 1);
}

/// Turning one of the pin tool and the Transform tool on turns the other off.
#[test]
fn the_pin_tool_and_the_transform_tool_are_exclusive() {
    let mut shell = shell_with_piece();
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
    shell.run_command(CMD_PIN_TOOL);
    assert!(is_on(&shell, CMD_PIN_TOOL) && !is_on(&shell, CMD_TRANSFORM_TOOL));
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
}

/// A click with the Transform tool selects a pin, and Delete removes it in one undo step.
#[test]
fn delete_removes_a_selected_pin() {
    let mut shell = shell_with_piece();
    let held = centre_of(&drawn_cloths(&shell)[0]) + DVec3::Z * 20.0;
    add_pin_at(&mut shell, held);
    shell.run_command(CMD_TRANSFORM_TOOL);
    shell.click_view3d(shell.view3d_point(held), false);
    assert_eq!(selected(&shell).len(), 1);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps + 1);
}

/// A pin started in one document is not finished by a click in another document that has a piece
/// of the same id.
#[test]
fn a_started_pin_is_dropped_when_another_document_is_active() {
    let mut shell = shell_with_piece();
    let first = shell.app().session().active().unwrap();
    let first_piece = the_piece(&shell);
    shell.run_command("seamwright.new");
    let size = [("width", Value::mm(600.0)), ("height", Value::mm(600.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command(crate::view3d::camera_command(ViewCamera::Front));
    let second = shell.app().session().active().unwrap();
    assert_eq!(the_piece(&shell), first_piece);
    assert!(shell.app_mut().session_mut().set_active(first));
    shell.run_command(CMD_PIN_TOOL);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert!(shell.app_mut().session_mut().set_active(second));
    shell.click_view3d(at, false);
    assert!(pins_of(&shell).is_empty());
    assert!(shell.app_mut().session_mut().set_active(first));
    assert!(pins_of(&shell).is_empty());
}

/// A started pin whose piece is deleted draws no line and the next click adds no pin.
#[test]
fn a_started_pin_is_dropped_when_its_piece_is_gone() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.run_command(CMD_PIN_TOOL);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    shell.select(&[piece]);
    shell.run_command("seamwright.delete");
    assert!(is_on(&shell, CMD_PIN_TOOL), "tool on after delete");
    shell.move_view3d(at);
    shell.step();
    let lines = shell.app().view3d_drawn().unwrap().0.lines.clone();
    assert!(lines.is_empty());
    shell.click_view3d(at, false);
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(
        open.editor()
            .document()
            .objects_of_kind(&ClothKinds::new().pin)
            .count(),
        0
    );
}

/// The spot of a started pin is where its vertex is drawn now, and a point in space lies on the
/// plane through that spot.
#[test]
fn a_started_pin_follows_the_moved_cloth() {
    let shell = shell_with_piece();
    let piece = the_piece(&shell);
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let nobody = Selection::from_ids(Vec::<seamwright_doc::ObjectId>::new());
    let mut layer = ClothLayer::new();
    layer.build(document, &nobody, None);
    let flat_spot = layer.spot(piece, DVec2::ZERO).unwrap();
    let lift = DVec3::new(0.0, 40.0, 0.0);
    let (flat, ..) = layer.build(document, &nobody, None);
    let moved: Vec<DVec3> = flat[0].positions.iter().map(|p| *p + lift).collect();
    let snapshot = Snapshot {
        pieces: vec![(piece, moved)],
        settled: false,
        time_s: 0.0,
        steps: 1,
    };
    layer.build(document, &nobody, Some(&snapshot));
    let spot = layer.spot(piece, DVec2::ZERO).unwrap();
    assert_eq!(spot, flat_spot + lift);
    let view_direction = DVec3::Z;
    let ray = Ray3 {
        origin: DVec3::new(3000.0, 700.0, 3000.0),
        dir: DVec3::new(-0.1, -0.05, -1.0).normalize(),
    };
    let end = second_click(&layer, &[], spot, view_direction, &ray);
    assert!(end.to.is_none());
    assert!((end.world - spot).dot(view_direction).abs() < 1e-6);
    assert_eq!(end.world, space_point(&ray, spot, view_direction));
}
