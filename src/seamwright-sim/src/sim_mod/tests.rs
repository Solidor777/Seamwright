// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the reset and add-pin commands, the pin delete rule and the piece delete.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandError;
use seamwright_doc::cloth::{DEFAULT_PIN_STRENGTH_N_M, SECTION_VERSION};
use seamwright_doc::pattern::PieceView;
use seamwright_doc::{KindId, Namespace, ObjectId, Unit, Value};

use super::{CMD_FLIP_PIN, MSG_FLIP_NEEDS_CLOTH_PINS, MSG_NO_PIECE, MSG_NOT_A_PIECE};
use seamwright_cmd::{CheckKind, CommandId};

use super::{CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_MODE_NORMAL};
use crate::SimControl;
use crate::SimMode;
use crate::fixtures::{
    add_pin, add_pin_to, add_rectangle, cloth_view, document, document_session, drape,
    draped_piece, draped_position, pin_view, run, select, sim_session, snapshot, try_run, undo,
    undo_len,
};

fn failed_with(error: &CommandError, key: &str) -> bool {
    matches!(error, CommandError::Failed(message) if message.key().to_string() == key)
}

#[test]
fn reset_puts_the_selected_piece_flat_and_undo_restores_the_drape() {
    let (mut session, piece, cloth, _pin) = draped_piece();
    let before = snapshot(&session);
    let steps = undo_len(&session);
    run(&mut session, "sim.reset", &[]);
    assert_eq!(undo_len(&session), steps + 1);
    let placement = PieceView::read(document(&session).object(piece).unwrap())
        .unwrap()
        .placement;
    let view = cloth_view(&session, cloth);
    for (vertex, position) in view.vertices.iter().zip(&view.positions) {
        assert_eq!(*position, placement.to_world(*vertex));
    }
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
    let kept = cloth_view(&session, cloth);
    assert_eq!(kept.positions[0], draped_position(kept.vertices[0]));
}

#[test]
fn reset_with_no_selection_resets_every_piece() {
    let (mut session, first, first_cloth, _pin) = draped_piece();
    let second = add_rectangle(&mut session, 50.0, 50.0);
    let second_cloth = drape(&mut session, second);
    select(&mut session, &[]);
    run(&mut session, "sim.reset", &[]);
    for (piece, cloth) in [(first, first_cloth), (second, second_cloth)] {
        let placement = PieceView::read(document(&session).object(piece).unwrap())
            .unwrap()
            .placement;
        let view = cloth_view(&session, cloth);
        assert_eq!(view.positions[0], placement.to_world(view.vertices[0]));
    }
}

#[test]
fn reset_with_a_selected_piece_leaves_the_others_draped() {
    let (mut session, first, first_cloth, _pin) = draped_piece();
    let second = add_rectangle(&mut session, 50.0, 50.0);
    let second_cloth = drape(&mut session, second);
    select(&mut session, &[second]);
    run(&mut session, "sim.reset", &[]);
    let kept = cloth_view(&session, first_cloth);
    assert_eq!(kept.positions[0], draped_position(kept.vertices[0]));
    let placement = PieceView::read(document(&session).object(second).unwrap())
        .unwrap()
        .placement;
    let flat = cloth_view(&session, second_cloth);
    assert_eq!(flat.positions[0], placement.to_world(flat.vertices[0]));
    assert!(document(&session).object(first).is_some());
}

#[test]
fn reset_leaves_pins_where_they_are() {
    let (mut session, _piece, _cloth, pin) = draped_piece();
    let before = pin_view(&session, pin);
    run(&mut session, "sim.reset", &[]);
    assert_eq!(pin_view(&session, pin), before);
}

#[test]
fn reset_is_disabled_without_a_piece() {
    let mut session = document_session();
    let id = seamwright_cmd::CommandId::parse("sim.reset").unwrap();
    assert!(!session.is_enabled(&id));
    assert_eq!(
        session.disabled_reason(&id).unwrap().key().to_string(),
        MSG_NO_PIECE
    );
    let error = session.run(&id, &Default::default(), None).unwrap_err();
    assert_eq!(error, CommandError::Disabled(id));
    add_rectangle(&mut session, 10.0, 10.0);
    assert!(session.is_enabled(&seamwright_cmd::CommandId::parse("sim.reset").unwrap()));
}

#[test]
fn add_pin_inserts_a_pin_and_undo_removes_it() {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let before = snapshot(&session);
    let pin = add_pin(
        &mut session,
        piece,
        DVec2::new(1.0, 2.0),
        DVec3::new(3.0, 4.0, 5.0),
    );
    let view = pin_view(&session, pin);
    assert_eq!(
        (view.piece, view.anchor, view.to, view.at, view.strength_n_m),
        (
            piece,
            DVec2::new(1.0, 2.0),
            None,
            DVec3::new(3.0, 4.0, 5.0),
            DEFAULT_PIN_STRENGTH_N_M
        )
    );
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn add_pin_with_a_target_inserts_it_at_default_strength_and_undo_removes_it() {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let target = add_rectangle(&mut session, 50.0, 50.0);
    let before = snapshot(&session);
    let pin = add_pin_to(
        &mut session,
        piece,
        DVec2::new(1.0, 2.0),
        Some(target),
        DVec3::new(3.0, 4.0, 0.0),
    );
    let view = pin_view(&session, pin);
    assert_eq!(view.to, Some(target));
    assert_eq!(view.at, DVec3::new(3.0, 4.0, 0.0));
    assert_eq!(view.strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn add_pin_refuses_a_primitive() {
    let mut session = document_session();
    run(&mut session, "scene.add_cube", &[]);
    let cube = document(&session)
        .objects_of_kind(&KindId::parse("scene.cube").unwrap())
        .next()
        .unwrap()
        .id();
    let before = snapshot(&session);
    let error = try_run(
        &mut session,
        "sim.add_pin",
        &[
            ("piece", Value::Ref(Some(cube))),
            ("anchor", Value::Point(DVec2::ZERO)),
            ("at", Value::Point3(DVec3::ZERO)),
        ],
    )
    .unwrap_err();
    assert!(failed_with(&error, MSG_NOT_A_PIECE), "{error:?}");
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn deleting_a_pin_removes_it_and_undo_restores_it() {
    let (mut session, _piece, _cloth, pin) = draped_piece();
    let before = snapshot(&session);
    run(
        &mut session,
        "seamwright.delete",
        &[("objects", Value::RefList(vec![pin]))],
    );
    assert!(document(&session).object(pin).is_none());
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn deleting_a_draped_pinned_piece_removes_its_cloth_and_pins_and_undo_restores_them() {
    let (mut session, piece, cloth, pin) = draped_piece();
    let before = snapshot(&session);
    let steps = undo_len(&session);
    run(
        &mut session,
        "seamwright.delete",
        &[("objects", Value::RefList(vec![piece]))],
    );
    assert_eq!(undo_len(&session), steps + 1);
    for id in [piece, cloth, pin] {
        assert!(document(&session).object(id).is_none());
    }
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

/// The check state of the mode command `id`.
fn mode_check(session: &seamwright_cmd::Session, id: &str) -> Option<(CheckKind, bool)> {
    session.check_state(&CommandId::parse(id).unwrap())
}

#[test]
fn the_mode_commands_are_choices_with_normal_checked_first() {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    assert_eq!(
        mode_check(&session, CMD_MODE_NORMAL),
        Some((CheckKind::Choice, true))
    );
    assert_eq!(
        mode_check(&session, CMD_MODE_FITTING),
        Some((CheckKind::Choice, false))
    );
    assert_eq!(
        mode_check(&session, CMD_MODE_ANIMATION),
        Some((CheckKind::Choice, false))
    );
    run(&mut session, CMD_MODE_FITTING, &[]);
    assert_eq!(control.mode(), SimMode::Fitting);
    assert_eq!(
        mode_check(&session, CMD_MODE_NORMAL),
        Some((CheckKind::Choice, false))
    );
    assert_eq!(
        mode_check(&session, CMD_MODE_FITTING),
        Some((CheckKind::Choice, true))
    );
    assert_eq!(
        mode_check(&session, CMD_MODE_ANIMATION),
        Some((CheckKind::Choice, false))
    );
}

#[test]
fn picking_a_mode_records_no_undo_step_and_leaves_the_document_unmodified() {
    let control = SimControl::new();
    let mut session = sim_session(&control);
    add_rectangle(&mut session, 10.0, 10.0);
    let before = snapshot(&session);
    let steps = undo_len(&session);
    for id in [CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_MODE_NORMAL] {
        run(&mut session, id, &[]);
    }
    assert_eq!(undo_len(&session), steps);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn the_sim_section_is_version_two_with_a_migration() {
    let session = sim_session(&SimControl::new());
    let catalog = session.registry().catalog();
    let section = catalog.section(&Namespace::new("sim").unwrap()).unwrap();
    assert_eq!(section.version, SECTION_VERSION);
    assert_eq!(section.version, 2);
    assert!(section.migrate.is_some());
}

/// Two pieces and a pin held on the first at (1, 2), pinned to the second at (3, 4), with strength
/// 300 newtons per metre. Returns the session, the pieces and the pin.
fn cloth_pin() -> (seamwright_cmd::Session, ObjectId, ObjectId, ObjectId) {
    let mut session = document_session();
    let held = add_rectangle(&mut session, 100.0, 60.0);
    let target = add_rectangle(&mut session, 50.0, 50.0);
    let pin = add_pin_to(
        &mut session,
        held,
        DVec2::new(1.0, 2.0),
        Some(target),
        DVec3::new(3.0, 4.0, 0.0),
    );
    run(
        &mut session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![pin])),
            ("param", Value::Text("strength".into())),
            (
                "value",
                Value::Number {
                    value: 300.0,
                    unit: Unit::NewtonPerMetre,
                },
            ),
        ],
    );
    (session, held, target, pin)
}

#[test]
fn flip_swaps_the_two_sides_of_a_cloth_pin_and_keeps_its_strength() {
    let (mut session, held, target, pin) = cloth_pin();
    select(&mut session, &[pin]);
    let before = snapshot(&session);
    let steps = undo_len(&session);
    run(&mut session, CMD_FLIP_PIN, &[]);
    assert_eq!(undo_len(&session), steps + 1);
    let view = pin_view(&session, pin);
    assert_eq!(view.piece, target);
    assert_eq!(view.to, Some(held));
    assert_eq!(view.anchor, DVec2::new(3.0, 4.0));
    assert_eq!(view.at, DVec3::new(1.0, 2.0, 0.0));
    assert_eq!(view.strength_n_m, 300.0);
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn flipping_a_self_pin_swaps_its_two_spots_and_undo_restores_it() {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    let pin = add_pin_to(
        &mut session,
        piece,
        DVec2::new(1.0, 2.0),
        Some(piece),
        DVec3::new(3.0, 4.0, 0.0),
    );
    select(&mut session, &[pin]);
    let before = snapshot(&session);
    run(&mut session, CMD_FLIP_PIN, &[]);
    let view = pin_view(&session, pin);
    assert_eq!((view.piece, view.to), (piece, Some(piece)));
    assert_eq!(view.anchor, DVec2::new(3.0, 4.0));
    assert_eq!(view.at, DVec3::new(1.0, 2.0, 0.0));
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn flip_is_disabled_when_one_selected_pin_is_pinned_to_a_primitive() {
    let (mut session, held, _target, cloth) = cloth_pin();
    run(&mut session, "scene.add_cube", &[]);
    let cube = document(&session)
        .objects_of_kind(&KindId::parse("scene.cube").unwrap())
        .next()
        .unwrap()
        .id();
    let primitive_pin = add_pin_to(&mut session, held, DVec2::ZERO, Some(cube), DVec3::ZERO);
    select(&mut session, &[cloth, primitive_pin]);
    let id = CommandId::parse(CMD_FLIP_PIN).unwrap();
    assert!(!session.is_enabled(&id));
    assert_eq!(
        session.disabled_reason(&id).unwrap().key().to_string(),
        MSG_FLIP_NEEDS_CLOTH_PINS
    );
    select(&mut session, &[cloth]);
    assert!(session.is_enabled(&id));
}

#[test]
fn flip_is_disabled_with_no_pin_selected() {
    let (mut session, _held, _target, _pin) = cloth_pin();
    select(&mut session, &[]);
    let id = CommandId::parse(CMD_FLIP_PIN).unwrap();
    assert!(!session.is_enabled(&id));
    assert_eq!(
        session.disabled_reason(&id).unwrap().key().to_string(),
        MSG_FLIP_NEEDS_CLOTH_PINS
    );
}
