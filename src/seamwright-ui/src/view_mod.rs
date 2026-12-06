// SPDX-License-Identifier: GPL-3.0-only
//! The mod of the namespace `view`: commands that act on the view under the pointer, whichever
//! kind of view it is.

use seamwright_cmd::{CommandDef, CommandId, KeyChord, Mod, Registrar, RegistryError};

use crate::shell_mod::{ShellBus, ShellRequest};

/// The id of the command that frames the selection, or everything when nothing is selected, in the
/// view under the pointer.
pub(crate) const CMD_FOCUS: &str = "view.focus";

/// The mod of the namespace `view`.
#[derive(Debug)]
pub(crate) struct ViewMod {
    /// Where the commands post their requests.
    bus: ShellBus,
}

impl ViewMod {
    /// The mod whose commands post to `bus`.
    pub(crate) fn new(bus: ShellBus) -> ViewMod {
        ViewMod { bus }
    }
}

impl Mod for ViewMod {
    fn namespace(&self) -> &str {
        "view"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let bus = self.bus.clone();
        let id = CommandId::parse(CMD_FOCUS).expect("the id constant is a qualified name");
        let chord = KeyChord::parse("F").expect("the shortcut is chord text");
        let focus = CommandDef::new(id, "Focus", move |_context, _params| {
            bus.push(ShellRequest::FocusView);
            Ok(())
        });
        registrar.command(focus.with_shortcut(chord))
    }
}
