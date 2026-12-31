// SPDX-License-Identifier: GPL-3.0-only
//! The shell's own mod: the commands and panels that belong to the window, not to a document.
//!
//! A shell command cannot reach the window from its body, which gets only the session. It posts
//! a request to a bus instead, and the shell drains the bus after the command returns.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use seamwright_cmd::builtin::builtin_mods;
use seamwright_cmd::{
    CommandDef, CommandError, CommandId, DockSide, Key, KeyChord, MessageDef, Mod, Modifiers,
    PanelContent, PanelDef, PanelId, PanelItem, Registrar, Registry, RegistryError, Session,
};
use seamwright_doc::{
    Message, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, QualifiedName, SchemaError,
    Value,
};
use seamwright_sim::{SimControl, SimMod};

use crate::canvas::{CanvasMod, CanvasShared};
use crate::view_mod::ViewMod;
use crate::view3d::{View3dMod, View3dShared};

#[cfg(test)]
mod tests;

/// The id of the command that opens the command palette.
pub(crate) const CMD_COMMAND_PALETTE: &str = "shell.command_palette";

/// The id of the command that opens the preferences window.
pub(crate) const CMD_PREFERENCES: &str = "shell.preferences";

/// The id of the command that closes the program.
pub(crate) const CMD_QUIT: &str = "shell.quit";

/// The id of the command that makes the next open document the active one.
pub(crate) const CMD_NEXT_DOCUMENT: &str = "shell.next_document";

/// The id of the command that makes the previous open document the active one.
pub(crate) const CMD_PREVIOUS_DOCUMENT: &str = "shell.previous_document";

/// The id of the internal command that makes the open document at a position the active one.
pub(crate) const CMD_ACTIVATE_DOCUMENT: &str = "shell.activate_document";

/// The name of the one parameter of the activate-document command: the position, from 0, of the
/// document in the order the session lists them.
pub(crate) const PARAM_DOCUMENT_POSITION: &str = "position";

/// The id of the command that puts every panel back where it is by default.
pub(crate) const CMD_RESET_LAYOUT: &str = "shell.reset_layout";

/// The id of the command that keeps the current layout under a name.
pub(crate) const CMD_SAVE_LAYOUT: &str = "shell.save_layout";

/// The id of the command that makes a named layout the current one.
pub(crate) const CMD_USE_LAYOUT: &str = "shell.use_layout";

/// The id of the command that gives the panel focus to the next panel.
pub(crate) const CMD_FOCUS_NEXT_PANEL: &str = "shell.focus_next_panel";

/// What the id of every show-or-hide command starts with. Sixteen hex digits follow it.
pub(crate) const CMD_TOGGLE_PANEL_PREFIX: &str = "shell.toggle_panel_";

/// The name of the one parameter of the commands that save and use a named layout.
pub(crate) const PARAM_LAYOUT_NAME: &str = "name";

/// The key of the message a layout command fails with when its name is empty.
const MSG_LAYOUT_NEEDS_NAME: &str = "shell.layout_needs_name";

/// The key of the reason given while no other document is open.
const MSG_NO_OTHER_DOCUMENT: &str = "shell.no_other_document";

/// The most characters a layout name holds.
const MAX_LAYOUT_NAME_CHARS: usize = 64;

/// The id of the panel that stands for the active document in the middle of the window.
pub(crate) const PANEL_DOCUMENT: &str = "shell.document";

/// The id of the panel that shows the parameters of the selected objects.
pub(crate) const PANEL_PROPERTIES: &str = "shell.properties";

/// Something a shell command asks the window to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShellRequest {
    /// Open the command palette.
    OpenPalette,
    /// Open the preferences window.
    OpenPreferences,
    /// Close the program.
    Quit,
    /// Make the next open document the active one.
    NextDocument,
    /// Make the previous open document the active one.
    PreviousDocument,
    /// Make the open document at this position, from 0, in the session's order the active one.
    ActivateDocument(usize),
    /// Put every panel back where it is by default.
    ResetLayout,
    /// Keep the current layout under this name.
    SaveLayout(String),
    /// Make the layout of this name the current one.
    UseLayout(String),
    /// Hide this panel if it is shown, and show it if it is hidden.
    TogglePanel(PanelId),
    /// Give the panel focus to the next visible panel.
    FocusNextPanel,
    /// Ask the view under the pointer, else the focused pane, to frame the selection.
    FocusView,
}

/// The 64-bit hash of `bytes` by the algorithm of Fowler, Noll and Vo, variant 1a.
///
/// Source: Noll, Vo, Eastlake and Hansen, "The FNV Non-Cryptographic Hash Algorithm" (RFC 9923,
/// 2026). Chosen
/// because its result depends on the bytes alone, so an id derived from it is the same in every
/// run and on every platform, which the standard library's hasher does not promise.
pub(crate) fn fnv1a64(bytes: &[u8]) -> u64 {
    /// The value the hash starts from.
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    /// The multiplier of each step.
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

/// The id of the command that shows or hides `panel`: the prefix, then the hash of the panel's
/// id text as sixteen lower-case hex digits.
///
/// Hex digits make a valid command name whatever the panel is called. The same panel has the
/// same command in every run, so a shortcut the user gives it stays valid.
pub(crate) fn toggle_panel_command(panel: &PanelId) -> CommandId {
    let hash = fnv1a64(panel.to_string().as_bytes());
    CommandId::parse(&format!("{CMD_TOGGLE_PANEL_PREFIX}{hash:016x}"))
        .expect("the prefix and hex digits are a qualified name")
}

/// The registry the program runs on, and the panel each show-or-hide command belongs to.
///
/// The registry holds the built-in mods, the simulation mod, the shell mod, the canvas mod, the 3D view mod, the view mod and then `extra`. The shell mod can list
/// the panels of the mods after it only once they have registered, so the registry is built
/// twice: once to read the panels outside the centre, and again with one show-or-hide command
/// for each.
pub(crate) fn assemble_registry(
    extra: &[&dyn Mod],
    bus: &ShellBus,
    canvas: &CanvasShared,
    view3d: &View3dShared,
    sim: &SimControl,
) -> Result<(Registry, BTreeMap<CommandId, PanelId>), RegistryError> {
    let builtin = builtin_mods();
    let sim_mod = SimMod::new(sim.clone());
    let canvas_mod = CanvasMod::new(canvas.clone());
    let view3d_mod = View3dMod::new(view3d.clone(), canvas.clone());
    let view_mod = ViewMod::new(bus.clone());
    let build = |shell: &ShellMod| {
        let before = builtin.iter().map(|a_mod| a_mod.as_ref());
        let shell: &dyn Mod = shell;
        let sim_mod: &dyn Mod = &sim_mod;
        let canvas_mod: &dyn Mod = &canvas_mod;
        let view3d_mod: &dyn Mod = &view3d_mod;
        let view_mod: &dyn Mod = &view_mod;
        Registry::from_mods(
            before
                .chain([sim_mod, shell, canvas_mod, view3d_mod, view_mod])
                .chain(extra.iter().copied()),
        )
    };
    let first = build(&ShellMod::new(bus.clone(), Vec::new()))?;
    let side_panels = first
        .panels()
        .filter(|panel| panel.default_dock != DockSide::Center);
    let panels: Vec<(PanelId, String)> = side_panels
        .map(|panel| (panel.id.clone(), panel.label.clone()))
        .collect();
    let toggles = panels
        .iter()
        .map(|(panel, _)| (toggle_panel_command(panel), panel.clone()))
        .collect();
    let registry = build(&ShellMod::new(bus.clone(), panels))?;
    Ok((registry, toggles))
}

/// The queue of requests shell commands post and the shell drains. Copies share one queue.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShellBus(Arc<Mutex<Vec<ShellRequest>>>);

impl ShellBus {
    /// The queue. A lock poisoned by a panic elsewhere is still used: a list of requests has no
    /// state a panic can leave half changed.
    fn queue(&self) -> MutexGuard<'_, Vec<ShellRequest>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds `request` to the end of the queue.
    pub(crate) fn push(&self, request: ShellRequest) {
        self.queue().push(request);
    }

    /// Removes and returns every request, oldest first.
    pub(crate) fn drain(&self) -> Vec<ShellRequest> {
        std::mem::take(&mut *self.queue())
    }
}

/// The mod of the namespace `shell`.
#[derive(Debug)]
pub(crate) struct ShellMod {
    /// Where the commands post their requests.
    bus: ShellBus,
    /// The id and English label of each panel that gets a show-or-hide command, in order.
    panels: Vec<(PanelId, String)>,
}

/// The command id `id`, one of the id constants of this module.
fn command_id(id: &str) -> CommandId {
    CommandId::parse(id).expect("the id constants of this module are qualified names")
}

/// The chord written as `text`, one of the shortcuts of this module.
fn chord(text: &str) -> KeyChord {
    KeyChord::parse(text).expect("the shortcuts of this module are chord text")
}

/// The name of the layout-name parameter.
fn layout_name_param() -> ParamName {
    ParamName::new(PARAM_LAYOUT_NAME).expect("the parameter name constant is a parameter name")
}

/// The parameters of a command that takes a layout name: one required single-line text.
fn layout_name_schema() -> ParamSchema {
    let name = ParamDef {
        name: layout_name_param(),
        label: "Name".to_owned(),
        tip: String::new(),
        ty: ParamType::Text {
            multiline: false,
            max_chars: MAX_LAYOUT_NAME_CHARS,
        },
        default: None,
    };
    ParamSchema::new(vec![name])
        .expect("one parameter cannot repeat a name")
        .grouped_as_options()
}

/// The layout name in `params` with the white space at its ends removed. It fails with the
/// needs-a-name message when nothing is left.
fn layout_name(params: &ParamValues) -> Result<String, CommandError> {
    let text = match params.get(&layout_name_param()) {
        Some(Value::Text(text)) => text.trim(),
        _ => "",
    };
    if text.is_empty() {
        let message = Message::parse(MSG_LAYOUT_NEEDS_NAME)
            .expect("the message key constant is a qualified name");
        return Err(CommandError::Failed(message));
    }
    Ok(text.to_owned())
}

impl ShellMod {
    /// The shell mod whose commands post to `bus`, with one show-or-hide command for each
    /// panel of `panels`: the id and English label of every panel outside the centre.
    pub(crate) fn new(bus: ShellBus, panels: Vec<(PanelId, String)>) -> ShellMod {
        ShellMod { bus, panels }
    }

    /// The command `id` labelled `label`, which posts `request`.
    fn command(&self, id: CommandId, label: &str, request: ShellRequest) -> CommandDef {
        let bus = self.bus.clone();
        CommandDef::new(id, label, move |_context, _params| {
            bus.push(request.clone());
            Ok(())
        })
    }

    /// The command `id` labelled `label` that takes a layout name and posts the request
    /// `request` makes of it.
    fn layout_command(
        &self,
        id: &str,
        label: &str,
        request: fn(String) -> ShellRequest,
    ) -> CommandDef {
        let bus = self.bus.clone();
        let def = CommandDef::new(command_id(id), label, move |_context, params| {
            bus.push(request(layout_name(params)?));
            Ok(())
        });
        def.with_params(layout_name_schema())
    }

    /// The internal command that posts the request to activate the document at its `position`
    /// parameter.
    fn activate_document_command(&self) -> CommandDef {
        let bus = self.bus.clone();
        let position = ParamName::new(PARAM_DOCUMENT_POSITION)
            .expect("the parameter name constant is a parameter name");
        let param = ParamDef {
            name: position.clone(),
            label: "Position".to_owned(),
            tip: String::new(),
            ty: ParamType::Int {
                min: 0,
                max: i64::from(u32::MAX),
            },
            default: None,
        };
        let schema = ParamSchema::new(vec![param])
            .expect("one parameter cannot repeat a name")
            .grouped_as_options();
        let def = CommandDef::new(
            command_id(CMD_ACTIVATE_DOCUMENT),
            "Activate Document",
            move |_context, params| {
                let Some(Value::Int(at)) = params.get(&position) else {
                    return Err(CommandError::Params(SchemaError::MissingParam {
                        name: position.clone(),
                    }));
                };
                let at = usize::try_from(*at).expect("the schema range fits a position");
                bus.push(ShellRequest::ActivateDocument(at));
                Ok(())
            },
        );
        def.with_params(schema).internal()
    }

    /// The layout and focus commands, then one show-or-hide command for each listed panel.
    fn layout_commands(&self) -> Vec<CommandDef> {
        let reset = self.command(
            command_id(CMD_RESET_LAYOUT),
            "Reset Layout",
            ShellRequest::ResetLayout,
        );
        let focus = self.command(
            command_id(CMD_FOCUS_NEXT_PANEL),
            "Focus Next Panel",
            ShellRequest::FocusNextPanel,
        );
        let sixth_function_key = KeyChord::new(Key::Function(6), Modifiers::default())
            .expect("the sixth function key is a key");
        let mut commands = vec![
            reset.with_shortcut(chord("Mod+Alt+0")),
            self.layout_command(CMD_SAVE_LAYOUT, "Save Layout…", ShellRequest::SaveLayout),
            self.layout_command(CMD_USE_LAYOUT, "Use Layout…", ShellRequest::UseLayout),
            focus.with_shortcut(sixth_function_key),
        ];
        for (panel, label) in &self.panels {
            let toggle = self.command(
                toggle_panel_command(panel),
                &format!("Show or Hide {label}"),
                ShellRequest::TogglePanel(panel.clone()),
            );
            let is_properties = panel.to_string() == PANEL_PROPERTIES;
            commands.push(if is_properties {
                toggle.with_shortcut(chord("Mod+Alt+1"))
            } else {
                toggle
            });
        }
        commands
    }
}

/// Whether two or more documents are open, so that there is another one to go to.
fn has_other_document(session: &Session) -> bool {
    session.documents().nth(1).is_some()
}

/// The key of the reason next and previous document give while they are disabled.
fn no_other_document() -> QualifiedName {
    QualifiedName::parse(MSG_NO_OTHER_DOCUMENT)
        .expect("the message key constant is a qualified name")
}

/// One `Properties` item for each selected object of the active document.
fn properties_content(session: &Session) -> PanelContent {
    let selected = session
        .active_document()
        .map_or(&[][..], |document| document.selection().ids());
    let item = |object: &_| PanelItem::Properties { object: *object };
    PanelContent {
        items: selected.iter().map(item).collect(),
    }
}

impl Mod for ShellMod {
    fn namespace(&self) -> &str {
        "shell"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let palette = self.command(
            command_id(CMD_COMMAND_PALETTE),
            "Command Palette…",
            ShellRequest::OpenPalette,
        );
        registrar.command(palette.with_shortcut(chord("Mod+Shift+P")))?;
        let preferences = self.command(
            command_id(CMD_PREFERENCES),
            "Preferences…",
            ShellRequest::OpenPreferences,
        );
        registrar.command(preferences.with_shortcut(chord("Mod+Comma")))?;
        let quit = self.command(command_id(CMD_QUIT), "Quit", ShellRequest::Quit);
        registrar.command(quit.with_shortcut(chord("Mod+Q")))?;
        let next = self.command(
            command_id(CMD_NEXT_DOCUMENT),
            "Next Document",
            ShellRequest::NextDocument,
        );
        let next = next.with_shortcut(chord("Mod+PageDown"));
        registrar.command(next.with_enabled_because(has_other_document, no_other_document()))?;
        let previous = self.command(
            command_id(CMD_PREVIOUS_DOCUMENT),
            "Previous Document",
            ShellRequest::PreviousDocument,
        );
        let previous = previous.with_shortcut(chord("Mod+PageUp"));
        registrar
            .command(previous.with_enabled_because(has_other_document, no_other_document()))?;
        registrar.command(self.activate_document_command())?;
        for command in self.layout_commands() {
            registrar.command(command)?;
        }
        let needs_name = QualifiedName::parse(MSG_LAYOUT_NEEDS_NAME)
            .expect("the message key constant is a qualified name");
        registrar.message(MessageDef::new(needs_name, "A layout needs a name"))?;
        registrar.message(MessageDef::new(
            no_other_document(),
            "No other document is open.",
        ))?;
        let panel_id =
            |id| PanelId::parse(id).expect("the id constants of this module are qualified names");
        registrar.panel(PanelDef {
            id: panel_id(PANEL_DOCUMENT),
            label: "Document".to_owned(),
            tip: String::new(),
            default_dock: DockSide::Center,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })?;
        registrar.panel(PanelDef {
            id: panel_id(PANEL_PROPERTIES),
            label: "Properties".to_owned(),
            tip: String::new(),
            default_dock: DockSide::Right,
            build: Arc::new(properties_content),
        })
    }
}
