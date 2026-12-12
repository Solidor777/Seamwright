// SPDX-License-Identifier: GPL-3.0-only
//! The document half of the simulation mod: the cloth and pin kinds, the rule that keeps them in
//! step with edits, the pin delete rule, and the commands that reset the cloth and add a pin.
//!
//! Every command goes through `CommandContext::edit_active`, so one run is one undo step. The pin
//! command is internal: its references come from a click in the 3D view.

use std::sync::Arc;

use seamwright_cmd::{
    CheckKind, CommandContext, CommandDef, CommandError, CommandId, DeleteRule, MessageDef, Mod,
    Registrar, RegistryError,
};
use seamwright_doc::cloth::{
    ClothKinds, DEFAULT_PIN_STRENGTH_N_M, NAMESPACE, PinView, SECTION_VERSION, kind_schemas,
    migrate_section,
};
use seamwright_doc::pattern::{KIND_PIECE, PatternGeometry};
use seamwright_doc::{
    KindId, Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues,
    QualifiedName, Unit, Value,
};

use crate::SimMode;
use crate::control::{SimControl, simulate_def};
use crate::flat_positions;
use crate::mesh::PieceMesh;
use crate::rule::{cloths_of, keep_cloth_in_step, placement_of};

#[cfg(test)]
mod tests;

/// The id of the command that puts the cloth back to flat at the placements.
pub const CMD_RESET: &str = "sim.reset";

/// The id of the internal command that adds a pin.
pub const CMD_ADD_PIN: &str = "sim.add_pin";

/// The id of the command that swaps the two sides of the selected pins.
pub const CMD_FLIP_PIN: &str = "sim.flip_pin";

/// The id of the command that picks the Normal mode.
pub const CMD_MODE_NORMAL: &str = "sim.mode_normal";

/// The id of the command that picks the Fitting mode.
pub const CMD_MODE_FITTING: &str = "sim.mode_fitting";

/// The id of the command that picks the Animation mode.
pub const CMD_MODE_ANIMATION: &str = "sim.mode_animation";

/// The key of the message that says why Reset is off.
pub const MSG_NO_PIECE: &str = "sim.no_piece";

/// The key of the message that says why Flip Pin is off.
pub const MSG_FLIP_NEEDS_CLOTH_PINS: &str = "sim.flip_needs_cloth_pins";

/// The key of the message for a pin whose piece reference is not a piece.
pub const MSG_NOT_A_PIECE: &str = "sim.not_a_piece";

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter names of this module are valid")
}

/// The qualified name `text`, one of the constants of this module.
pub(crate) fn qn(text: &str) -> QualifiedName {
    QualifiedName::parse(text).expect("the key constants of this module are qualified names")
}

/// The command id `text`, one of the constants of this module.
pub(crate) fn command_id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the command id constants are qualified names")
}

/// Whether the active document has a piece.
pub(crate) fn has_piece(session: &seamwright_cmd::Session) -> bool {
    let piece = KindId::parse(KIND_PIECE).expect("the piece kind id is a qualified name");
    session.active_document().is_some_and(|open| {
        open.editor()
            .document()
            .objects_of_kind(&piece)
            .next()
            .is_some()
    })
}

/// Puts the cloth of the selected pieces, or of every piece when none is selected, back to flat
/// at its placement: the stored mesh is kept and its positions return to the flat positions. Pins
/// stay where they are.
fn reset(context: &mut CommandContext<'_>, _params: &ParamValues) -> Result<(), CommandError> {
    let selected: Vec<ObjectId> = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?
        .selection()
        .ids()
        .to_vec();
    context.edit_active(|tx| {
        let all: Vec<ObjectId> = PatternGeometry::build(tx.document())
            .pieces()
            .iter()
            .map(|piece| piece.id)
            .collect();
        let chosen: Vec<ObjectId> = all
            .iter()
            .copied()
            .filter(|id| selected.contains(id))
            .collect();
        let targets = if chosen.is_empty() { all } else { chosen };
        for piece in targets {
            let Some(placement) = placement_of(tx.document(), piece) else {
                continue;
            };
            for (id, view) in cloths_of(tx.document(), piece) {
                let mesh = PieceMesh {
                    vertices: view.vertices,
                    triangles: view.triangles,
                    boundary: view.boundary,
                };
                let positions = flat_positions(&mesh, &placement)
                    .into_iter()
                    .map(Value::Point3)
                    .collect();
                tx.set(id, &pn("positions"), Value::List(positions))?;
            }
        }
        Ok(())
    })
}

/// Whether the selection of the active document is not empty and every selected object is a pin
/// pinned to a piece.
fn flip_enabled(session: &seamwright_cmd::Session) -> bool {
    let Some(open) = session.active_document() else {
        return false;
    };
    let document = open.editor().document();
    let ids = open.selection().ids();
    !ids.is_empty()
        && ids.iter().all(|id| {
            document
                .object(*id)
                .and_then(|object| PinView::read(object).ok())
                .and_then(|view| view.to)
                .and_then(|target| document.object(target))
                .is_some_and(|target| target.kind().to_string() == KIND_PIECE)
        })
}

/// Swaps the two sides of each selected pin: the held piece and the target piece trade places and
/// so do the anchor in the held piece's pattern plane and the pinned point in the target's. The
/// strength stays.
fn flip_pin(context: &mut CommandContext<'_>, _params: &ParamValues) -> Result<(), CommandError> {
    let selected: Vec<ObjectId> = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?
        .selection()
        .ids()
        .to_vec();
    context.edit_active(|tx| {
        for id in selected {
            let Some(view) = tx
                .document()
                .object(id)
                .and_then(|object| PinView::read(object).ok())
            else {
                continue;
            };
            let Some(target) = view.to else {
                continue;
            };
            tx.set(id, &pn("piece"), Value::Ref(Some(target)))?;
            tx.set(id, &pn("to"), Value::Ref(Some(view.piece)))?;
            tx.set(id, &pn("anchor"), Value::Point(view.at.truncate()))?;
            tx.set(id, &pn("at"), Value::Point3(view.anchor.extend(0.0)))?;
        }
        Ok(())
    })
}

/// The command that picks `mode`: a radio choice, checked while the control is in that mode,
/// always enabled. It edits no document.
fn mode_def(control: &SimControl, id: &str, label: &str, mode: SimMode) -> CommandDef {
    let (run_control, check_control) = (control.clone(), control.clone());
    CommandDef::new(command_id(id), label, move |_context, _params| {
        run_control.set_mode(mode);
        Ok(())
    })
    .with_checked(CheckKind::Choice, move |_session| {
        check_control.mode() == mode
    })
}

/// Inserts one pin on the piece the `piece` parameter names, pinned to `to` (or to space) at
/// `at`, at the default strength, or refuses a reference to anything else than a piece. The pin's
/// kind refuses a `to` that is not a primitive or a piece.
fn add_pin(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::Ref(Some(piece))) = params.get(&pn("piece")) else {
        return Err(CommandError::Failed(Message::new(qn(MSG_NOT_A_PIECE))));
    };
    let pin = ClothKinds::new().pin;
    context.edit_active(|tx| {
        let is_piece = tx
            .document()
            .object(*piece)
            .is_some_and(|object| object.kind().to_string() == KIND_PIECE);
        if !is_piece {
            return Err(CommandError::Failed(Message::new(qn(MSG_NOT_A_PIECE))));
        }
        let values = ParamValues::from([
            (pn("piece"), Value::Ref(Some(*piece))),
            (pn("anchor"), params[&pn("anchor")].clone()),
            (pn("to"), params[&pn("to")].clone()),
            (pn("at"), params[&pn("at")].clone()),
            (
                pn("strength"),
                Value::Number {
                    value: DEFAULT_PIN_STRENGTH_N_M,
                    unit: Unit::NewtonPerMetre,
                },
            ),
        ]);
        tx.insert(&pin, values)?;
        Ok(())
    })
}

/// The parameter table of the add-pin command. The piece reference accepts any object so that the
/// command, not the schema, refuses a non-piece with its own message.
fn add_pin_params() -> ParamSchema {
    let def = |name: &str, label: &str, ty: ParamType, default: Option<Value>| ParamDef {
        name: pn(name),
        label: label.to_owned(),
        ty,
        default,
    };
    ParamSchema::new(vec![
        def(
            "piece",
            "Piece",
            ParamType::Ref {
                kinds: Vec::new(),
                optional: false,
            },
            None,
        ),
        def("anchor", "Anchor", ParamType::Point, None),
        def(
            "to",
            "Pinned to",
            ParamType::Ref {
                kinds: Vec::new(),
                optional: true,
            },
            Some(Value::Ref(None)),
        ),
        def("at", "Pinned at", ParamType::Point3, None),
    ])
    .expect("the add-pin parameters have distinct names")
    .grouped_as_options()
}

/// Registers the cloth and pin kinds, the after-edit rule, the pin delete rule, the reset and
/// add-pin commands and their messages. The caller registers the simulation section first.
///
/// # Errors
///
/// The registry's refusal of a duplicate or malformed definition.
pub(crate) fn register_document(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    for kind in kind_schemas() {
        registrar.kind(kind)?;
    }
    registrar.after_edit(Arc::new(keep_cloth_in_step));
    registrar.delete_rule(DeleteRule::new(
        vec![ClothKinds::new().pin],
        |tx, objects, _params| {
            for id in objects {
                tx.remove(*id)?;
            }
            Ok(())
        },
    ))?;
    registrar.command(
        CommandDef::new(command_id(CMD_RESET), "Reset Cloth", reset)
            .with_enabled_because(has_piece, qn(MSG_NO_PIECE)),
    )?;
    registrar.command(
        CommandDef::new(command_id(CMD_ADD_PIN), "Add Pin", add_pin)
            .with_params(add_pin_params())
            .internal(),
    )?;
    registrar.command(
        CommandDef::new(command_id(CMD_FLIP_PIN), "Flip Pin", flip_pin)
            .with_enabled_because(flip_enabled, qn(MSG_FLIP_NEEDS_CLOTH_PINS)),
    )?;
    registrar.message(MessageDef::new(
        qn(MSG_FLIP_NEEDS_CLOTH_PINS),
        "Select pins that pin cloth to cloth.",
    ))?;
    registrar.message(MessageDef::new(
        qn(MSG_NO_PIECE),
        "The document has no pieces.",
    ))?;
    registrar.message(MessageDef::new(
        qn(MSG_NOT_A_PIECE),
        "The pin must be on a piece.",
    ))
}

/// The simulation mod: the cloth and pin kinds, the commands that reset the cloth and add a pin,
/// the Simulate command that runs the cloth beside the interface and the commands that pick its
/// mode.
pub struct SimMod {
    /// The runs the Simulate command starts and the interface reads.
    control: SimControl,
}

impl SimMod {
    /// The simulation mod over `control`, which the interface keeps to read the runs.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::{SimControl, SimMod};
    ///
    /// let _mod = SimMod::new(SimControl::new());
    /// ```
    pub fn new(control: SimControl) -> SimMod {
        SimMod { control }
    }
}

impl Mod for SimMod {
    /// The namespace `sim`.
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    /// Registers the simulation section, the document half and `sim.simulate`.
    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, Some(Arc::new(migrate_section)))?;
        register_document(registrar)?;
        registrar.command(simulate_def(&self.control))?;
        for (id, label, mode) in [
            (CMD_MODE_NORMAL, "Normal", SimMode::Normal),
            (CMD_MODE_FITTING, "Fitting", SimMode::Fitting),
            (CMD_MODE_ANIMATION, "Animation", SimMode::Animation),
        ] {
            registrar.command(mode_def(&self.control, id, label, mode))?;
        }
        Ok(())
    }
}
