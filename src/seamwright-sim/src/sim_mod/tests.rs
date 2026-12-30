// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the reset and add-pin commands, the pin delete rule and the piece delete.

use glam::{DVec2, DVec3};
use seamwright_cmd::CommandError;
use seamwright_doc::cloth::{DEFAULT_PIN_SPLIT_PERCENT, DEFAULT_PIN_STRENGTH_N_M, SECTION_VERSION};
use seamwright_doc::pattern::{PatternGeometry, SideGeom};
use seamwright_doc::{KindId, Namespace, ObjectId, Unit, Value};

use super::{MSG_NO_PIECE, MSG_NOT_A_PIECE};
use seamwright_cmd::{CheckKind, CommandId};

use super::{CMD_MODE_ANIMATION, CMD_MODE_FITTING, CMD_MODE_NORMAL};
use crate::SimMode;
use crate::fixtures::{
    add_pin, add_pin_to, add_rectangle, cloth_view, document, document_session, drape,
    draped_piece, draped_position, edge_side, pin_view, run, seam_view, select, sew, sim_session,
    snapshot, store_seam_run, try_run, undo, undo_len,
};
use crate::{FlatMeshes, SimControl, piece_cloths};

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
    assert!(document(&session).object(cloth).is_none());
    assert!(document(&session).object(piece).is_some());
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
        assert!(document(&session).object(piece).is_some());
        assert!(document(&session).object(cloth).is_none());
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
    assert!(document(&session).object(second_cloth).is_none());
    assert!(document(&session).object(first).is_some());
}

#[test]
fn reset_leaves_pins_where_they_are() {
    let (mut session, _piece, _cloth, pin) = draped_piece();
    let before = pin_view(&session, pin);
    run(&mut session, "sim.reset", &[]);
    assert_eq!(pin_view(&session, pin), before);
}

/// Adds a pin on `piece` pinned to `to`, stores a pull of `pull_n` newtons in it and returns
/// its id.
fn pulling_pin(
    session: &mut seamwright_cmd::Session,
    piece: ObjectId,
    to: Option<ObjectId>,
    pull_n: f64,
) -> ObjectId {
    let pin = add_pin_to(session, piece, DVec2::ZERO, to, DVec3::ZERO);
    let pull = Value::Number {
        value: pull_n,
        unit: Unit::Newton,
    };
    run(
        session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![pin])),
            ("param", Value::Text("pull".to_owned())),
            ("value", pull),
        ],
    );
    pin
}

#[test]
fn reset_drops_the_pull_of_every_pin_on_or_to_a_piece_it_resets() {
    let mut session = document_session();
    let [reset, other, third] = [(); 3].map(|()| add_rectangle(&mut session, 50.0, 50.0));
    drape(&mut session, reset);
    let holding = pulling_pin(&mut session, reset, None, 3.0);
    let pinned_to = pulling_pin(&mut session, other, Some(reset), 4.0);
    let apart = pulling_pin(&mut session, other, Some(third), 5.0);
    select(&mut session, &[reset]);
    let steps = undo_len(&session);
    run(&mut session, "sim.reset", &[]);
    let pulls = |session: &seamwright_cmd::Session| {
        [holding, pinned_to, apart].map(|pin| pin_view(session, pin).pull_n)
    };
    assert_eq!(pulls(&session), [0.0, 0.0, 5.0]);
    assert_eq!(undo_len(&session), steps + 1);
    undo(&mut session);
    assert_eq!(pulls(&session), [3.0, 4.0, 5.0]);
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
    assert_eq!(
        (view.split_percent, view.pull_n),
        (DEFAULT_PIN_SPLIT_PERCENT, 0.0)
    );
    undo(&mut session);
    assert_eq!(document(&session).content(), before.content());
}

#[test]
fn add_pin_with_a_target_inserts_it_at_the_default_strength_and_split_and_undo_removes_it() {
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
    assert_eq!(view.split_percent, DEFAULT_PIN_SPLIT_PERCENT);
    assert_eq!(view.pull_n, 0.0);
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
fn the_sim_section_is_version_three_with_a_migration() {
    let session = sim_session(&SimControl::new());
    let catalog = session.registry().catalog();
    let section = catalog.section(&Namespace::new("sim").unwrap()).unwrap();
    assert_eq!(section.version, SECTION_VERSION);
    assert_eq!(section.version, 3);
    assert!(section.migrate.is_some());
}

/// Whether the seam `id` holds no record of a run.
fn has_no_record(session: &seamwright_cmd::Session, id: ObjectId) -> bool {
    let seam = seam_view(session, id);
    !seam.sewn && seam.pulls_n.is_empty()
}

/// The longest distance along the 450 mm edge of `piece` between two vertices of its cloth on it,
/// millimetres.
fn widest_spacing_mm(session: &seamwright_cmd::Session, piece: ObjectId) -> f64 {
    let side = edge_side(session, piece, 450.0);
    let document = document(session);
    let geometry = PatternGeometry::build(document);
    let side = SideGeom::read(&geometry, &side).unwrap();
    let cloths = piece_cloths(document, &geometry, &mut FlatMeshes::new());
    let cloth = cloths.iter().find(|cloth| cloth.piece == piece).unwrap();
    let mut shares: Vec<f64> = cloth.mesh.vertices[..cloth.mesh.boundary]
        .iter()
        .map(|&vertex| side.closest(vertex))
        .filter(|&(_, distance_mm)| distance_mm < 0.01)
        .map(|(share, _)| share)
        .collect();
    shares.sort_by(f64::total_cmp);
    let widest = shares.windows(2).map(|pair| pair[1] - pair[0]);
    widest.fold(0.0, f64::max) * side.length_mm()
}

#[test]
fn reset_gives_a_piece_sewn_after_its_drape_the_finer_edge() {
    let mut session = document_session();
    let long = add_rectangle(&mut session, 450.0, 100.0);
    let short = add_rectangle(&mut session, 300.0, 100.0);
    let cloth = drape(&mut session, long);
    drape(&mut session, short);
    sew(&mut session, long, 450.0, short, 300.0);
    // The 20 mm of the piece, then a third of the 20 mm parts of the shorter side.
    assert!(widest_spacing_mm(&session, long) > 19.0);
    run(&mut session, "sim.reset", &[]);
    assert!(document(&session).object(cloth).is_none());
    let spacing = widest_spacing_mm(&session, long);
    assert!(spacing < 10.0 + 1e-6, "{spacing} mm between vertices");
}

#[test]
fn reset_and_a_changed_outline_clear_the_record() {
    let mut session = document_session();
    let [a, b, c, d] = [(); 4].map(|()| add_rectangle(&mut session, 100.0, 60.0));
    for piece in [a, b, c, d] {
        drape(&mut session, piece);
    }
    let first = sew(&mut session, a, 100.0, b, 100.0);
    let other = sew(&mut session, c, 100.0, d, 100.0);
    for seam in [first, other] {
        store_seam_run(&mut session, seam, &[1.0, 2.0]);
    }

    select(&mut session, &[b]);
    run(&mut session, "sim.reset", &[]);
    assert!(has_no_record(&session, first));
    assert!(!has_no_record(&session, other));

    let corner = PatternGeometry::build(document(&session))
        .piece(d)
        .unwrap()
        .outline
        .vertices()[0];
    select(&mut session, &[corner]);
    run(
        &mut session,
        "pattern.move",
        &[("delta", Value::Point(DVec2::new(-5.0, -3.0)))],
    );
    assert!(has_no_record(&session, other));
}
