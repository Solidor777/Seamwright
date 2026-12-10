// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the simulation commands.

use std::time::{Duration, Instant};

use glam::DVec3;
use seamwright_cmd::CheckKind;
use seamwright_cmd::CommandId;
use seamwright_doc::cloth::{ClothKinds, ClothView};
use seamwright_doc::pattern::{PatternGeometry, PieceView};
use seamwright_doc::{KindId, ObjectId, Value};
use seamwright_sim::{CMD_RESET, CMD_SIMULATE, FlatMeshes, flat_positions, piece_cloths};

use super::{Before, Case};
use crate::fixtures::{FakeDialogs, Shell};

/// The longest a setup waits for the worker, seconds.
const WAIT_BOUND_S: u64 = 10;

/// The number of steps a run takes before a setup stops it, so the cloth has moved.
const WAIT_STEPS: u64 = 24;

/// The only piece of the active document.
fn the_piece(shell: &Shell) -> ObjectId {
    let kind = KindId::parse("pattern.piece").unwrap();
    let open = shell.app().session().active_document().unwrap();
    let id = open.editor().document().objects_of_kind(&kind).next();
    id.unwrap().id()
}

/// Puts a 500 mm square piece level, 400 mm above a cube.
fn square_over_a_cube(shell: &mut Shell, _dialogs: &FakeDialogs) {
    let size = [("width", Value::mm(500.0)), ("height", Value::mm(500.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command("scene.add_cube");
    let piece = the_piece(shell);
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(-250.0, 400.0, 250.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(
                -std::f64::consts::FRAC_PI_2,
                0.0,
                0.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &placement);
}

/// Runs Simulate on the scene, waits until the run has taken enough steps, then turns Simulate
/// off, which stores the drape.
fn stored_drape(shell: &mut Shell, dialogs: &FakeDialogs) {
    square_over_a_cube(shell, dialogs);
    shell.run_command(CMD_SIMULATE);
    let handle = shell.app().session().active().unwrap();
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    while !shell
        .app()
        .sim()
        .snapshot(handle)
        .is_some_and(|snapshot| snapshot.steps >= WAIT_STEPS)
    {
        assert!(
            Instant::now() < bound,
            "no {WAIT_STEPS} steps within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    shell.run_command(CMD_SIMULATE);
}

/// Runs Simulate on the scene, so the run is on.
fn running(shell: &mut Shell, dialogs: &FakeDialogs) {
    square_over_a_cube(shell, dialogs);
    shell.run_command(CMD_SIMULATE);
}

/// Whether Simulate is checked and the active document has a run.
fn simulating(shell: &Shell, _before: &Before) -> bool {
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    let handle = shell.app().session().active().unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, true))
        && shell.app().sim().is_running(handle)
}

/// Whether Simulate is off, no run is going and the run added one undo step.
fn stopped_with_one_step(shell: &Shell, before: &Before) -> bool {
    let command = CommandId::parse(CMD_SIMULATE).unwrap();
    let handle = shell.app().session().active().unwrap();
    shell.app().session().check_state(&command) == Some((CheckKind::Toggle, false))
        && !shell.app().sim().is_running(handle)
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// Whether the one stored cloth equals the flat positions of its piece at its placement.
fn cloth_is_flat(shell: &Shell, _before: &Before) -> bool {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let piece = the_piece(shell);
    let geometry = PatternGeometry::build(document);
    let placement = PieceView::read(document.object(piece).unwrap())
        .unwrap()
        .placement;
    let flat = piece_cloths(document, &geometry, &mut FlatMeshes::new())
        .into_iter()
        .find(|cloth| cloth.piece == piece)
        .map(|cloth| flat_positions(&cloth.mesh, &placement));
    let kinds = ClothKinds::new();
    let mut stored = document.objects_of_kind(&kinds.cloth);
    let cloth = stored.next().map(|object| ClothView::read(object).unwrap());
    stored.next().is_none() && cloth.map(|cloth| cloth.positions) == flat
}

/// The rows of the simulation commands that are not internal.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new(CMD_SIMULATE)
            .grid_only()
            .setup(square_over_a_cube)
            .check(simulating),
        Case::new(CMD_SIMULATE)
            .grid_only()
            .setup(running)
            .check(stopped_with_one_step),
        Case::new(CMD_RESET)
            .grid_only()
            .setup(stored_drape)
            .check(cloth_is_flat),
    ]
}
