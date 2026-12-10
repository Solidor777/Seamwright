// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin tool of the 3D view: clicks on cloth and on pins, a pin added during a run,
//! the exclusion with the Transform tool, and deleting a selected pin.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandId;
use seamwright_doc::cloth::{ClothKinds, PinView};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{ParamValues, Value};
use seamwright_sim::{CMD_SIMULATE, FlatMeshes, PieceCloth, Snapshot, piece_cloths};

use super::cloth::{centre_of, drawn_cloths, in_front_of, lock_piece, shell_with_piece, the_piece};
use super::picking::{add, selected};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::{CMD_PIN_TOOL, CMD_TRANSFORM_TOOL};

/// The longest a test waits for the worker, in seconds.
const WAIT_BOUND_S: u64 = 10;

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

/// The flat cloth of the only piece: its pattern mesh and positions.
fn the_cloth(shell: &Shell) -> PieceCloth {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let geometry = PatternGeometry::build(document);
    piece_cloths(document, &geometry, &mut FlatMeshes::new())
        .pop()
        .unwrap()
}

/// Whether `command` is marked as on.
fn is_on(shell: &Shell, command: &str) -> bool {
    let id = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&id).unwrap().1
}

/// Adds a pin on the piece at its flat vertex 0, held at `held`.
fn add_pin_at(shell: &mut Shell, held: DVec3) {
    let piece = the_piece(shell);
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("held", Value::Point3(held)),
    ];
    shell.run_pattern("sim.add_pin", &params);
}

/// With the pin tool on, a click on a vertex of the cloth adds one pin whose anchor is that mesh
/// vertex in the pattern plane and whose held point is the vertex's drawn position.
#[test]
fn clicking_cloth_with_the_pin_tool_adds_a_pin_at_the_nearest_vertex() {
    let mut shell = shell_with_piece();
    shell.run_command(CMD_PIN_TOOL);
    let cloth = the_cloth(&shell);
    let middle = centre_of(&drawn_cloths(&shell)[0]);
    let vertex = (0..cloth.positions.len())
        .min_by(|a, b| {
            let (a, b) = (cloth.positions[*a], cloth.positions[*b]);
            a.distance(middle).total_cmp(&b.distance(middle))
        })
        .unwrap();
    let steps = undo_len(&shell);
    let at = shell.view3d_point(cloth.positions[vertex]);
    shell.click_view3d(at, false);
    let pins = pins_of(&shell);
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].piece, cloth.piece);
    assert_eq!(pins[0].anchor, cloth.mesh.vertices[vertex]);
    assert_eq!(pins[0].held, cloth.positions[vertex]);
    assert_eq!(undo_len(&shell), steps + 1);
}

/// With the pin tool on, a click on a pin marker removes the pin in one undo step.
#[test]
fn clicking_a_pin_with_the_pin_tool_removes_it() {
    let mut shell = shell_with_piece();
    let held = centre_of(&drawn_cloths(&shell)[0]) + DVec3::Z * 20.0;
    add_pin_at(&mut shell, held);
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    shell.click_view3d(shell.view3d_point(held), false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps + 1);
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

/// With the pin tool on, a click where a sphere hides the cloth adds no pin, and a click on cloth
/// nothing hides still adds one.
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
    assert_eq!(pins_of(&shell).len(), 1);
}

/// The latest snapshot the view read, once it holds a step; waits at most the bound.
fn snapshot_with_steps(shell: &mut Shell) -> Arc<Snapshot> {
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        if let Some(snapshot) = shell.app().view3d_drawn().unwrap().1
            && snapshot.steps > 0
        {
            return snapshot;
        }
        assert!(Instant::now() < bound, "no step was drawn within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A pin added by a click while Simulate is on holds its vertex: within the bound the vertex's
/// position in the run's snapshot equals the pin's held point to 1e-9 mm.
#[test]
fn a_pin_added_while_simulating_holds_its_vertex() {
    let mut shell = shell_with_piece();
    let cloth = the_cloth(&shell);
    shell.run_command(CMD_PIN_TOOL);
    shell.run(CMD_SIMULATE, ParamValues::new());
    let snapshot = snapshot_with_steps(&mut shell);
    let vertex = (0..cloth.positions.len())
        .find(|index| cloth.mesh.vertices[*index] == DVec2::new(300.0, 300.0))
        .unwrap_or(cloth.positions.len() / 2);
    let at = shell.view3d_point(snapshot.pieces[0].1[vertex]);
    shell.click_view3d(at, false);
    let pins = pins_of(&shell);
    assert_eq!(pins.len(), 1);
    let held = pins[0].held;
    let pinned = cloth
        .mesh
        .vertices
        .iter()
        .position(|point| *point == pins[0].anchor)
        .unwrap();
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        let drawn = shell.app().view3d_drawn().unwrap().1;
        if let Some(snapshot) = drawn
            && snapshot.steps > 0
            && snapshot.pieces[0].1[pinned].distance(held) < 1e-9
        {
            break;
        }
        assert!(
            Instant::now() < bound,
            "the pinned vertex did not hold within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.run(CMD_SIMULATE, ParamValues::new());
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
