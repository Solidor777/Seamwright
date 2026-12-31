// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the active member of a slot.

use std::sync::Arc;

use seamwright_cmd::{
    CommandDef, CommandId, DockSide, Mod, PanelContent, PanelDef, PanelId, Registrar, Registry,
    RegistryError,
};

use super::*;
use crate::{Icon, UiMod, UiRegistrar, UiRegistryError};

/// The command `id`.
fn cmd(id: &str) -> CommandId {
    CommandId::parse(id).unwrap()
}

/// The action that runs the command `id`.
fn act(id: &str) -> Action {
    Action::Command(cmd(id))
}

/// An engine mod with the panel `slot.grid` and the commands `slot.first`, `slot.second` and
/// `slot.alone`.
struct Commands;

impl Mod for Commands {
    fn namespace(&self) -> &str {
        "slot"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.panel(PanelDef {
            id: PanelId::parse("slot.grid").unwrap(),
            label: "Grid".into(),
            tip: String::new(),
            default_dock: DockSide::Left,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })?;
        for (id, label) in [
            ("slot.first", "First"),
            ("slot.second", "Second"),
            ("slot.alone", "Alone"),
        ] {
            registrar.command(CommandDef::new(cmd(id), label, |_context, _params| Ok(())))?;
        }
        Ok(())
    }
}

/// An interface mod that puts the first two commands in one slot.
struct SlotMod;

impl UiMod for SlotMod {
    fn namespace(&self) -> &str {
        "slot"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let panel = PanelId::parse("slot.grid").unwrap();
        registrar.panel_toolbar_slot(
            &panel,
            &[
                (act("slot.first"), Icon::CUBE),
                (act("slot.second"), Icon::SPHERE),
            ],
        )
    }
}

/// The first member is active until another member runs, and a command outside every slot
/// changes nothing.
#[test]
fn the_first_member_is_active_until_another_member_runs() {
    let registry = Registry::from_mods([&Commands as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&SlotMod as &dyn UiMod]).unwrap();
    let (a, b) = (act("slot.first"), act("slot.second"));
    let members = ui.toolbar_slot(&a);
    let mut state = SlotState::default();
    assert_eq!(state.active(&a, members).0, a);
    state.ran(&b, &ui);
    assert_eq!(state.active(&a, members).0, b);
    state.ran(&act("slot.alone"), &ui);
    assert_eq!(state.active(&a, members).0, b);
}
