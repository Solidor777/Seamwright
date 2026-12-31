// SPDX-License-Identifier: GPL-3.0-only
//! The panel context: what a panel view may read, and how it asks the shell to act.
//!
//! A view draws while the session is borrowed read-only, so it cannot change a document
//! itself. Each thing it asks for is queued as an effect, and the shell applies the queue in
//! order after the frame.

use std::collections::BTreeMap;

use seamwright_cmd::{
    Action, CheckKind, CommandId, InterfaceSettings, PanelId, Platform, Selection, Session, ToolId,
    ToolInput,
};
use seamwright_doc::view::ViewState;
use seamwright_doc::{GestureId, KindId, ParamValues};

use crate::slots::SlotState;
use crate::unit_overrides::UnitOverrides;
use crate::{DisplayUnits, Icon, KindDetails, LengthUnit, NavigationMap, Strings, labels, menu};

#[cfg(test)]
mod tests;

/// One thing a panel view asked the shell to do.
#[derive(Debug, PartialEq)]
pub(crate) enum PanelEffect {
    /// Run a command exactly as given.
    Run {
        /// The command.
        command: CommandId,
        /// The parameters of the run.
        params: ParamValues,
        /// The gesture the run belongs to, so that the steps of one drag are one undo step.
        gesture: Option<GestureId>,
    },
    /// Run a command the way a menu does: check that it is enabled, ask for the parameters it
    /// lacks, and show a failure in the status line.
    Invoke(CommandId),
    /// Start a tool, or start it again, with the options the user last gave it.
    StartTool(ToolId),
    /// Make this the selection of the active document.
    SetSelection(Selection),
    /// Give this input to the running tool.
    ToolInput(ToolInput),
    /// Cancel the running tool.
    CancelTool,
    /// Do to the running tool what Escape does to it.
    EscapeTool,
    /// Confirm the running tool, when its prompt takes a confirmation.
    DoubleClick,
    /// Cancel a gesture: restore the document as it was before the gesture's first run.
    CancelGesture(GestureId),
    /// Make this the view state of the active document. It is no document edit: no undo step and
    /// no modified mark.
    SetViewState(ViewState),
    /// Keep `unit` as the length unit of `property` in `scope`, or remove the choice for `None`.
    SetUnitOverride {
        /// The panel, command prompt or tool that shows the property.
        scope: String,
        /// The id text of the property.
        property: String,
        /// The unit the user picked, or `None` for the Units preference.
        unit: Option<LengthUnit>,
    },
}

/// What every pane of one frame reads: the session and the user's settings.
#[derive(Clone, Copy)]
pub(crate) struct PanelEnv<'a> {
    /// The session, read-only.
    pub(crate) session: &'a Session,
    /// The string catalogue.
    pub(crate) strings: &'a Strings,
    /// The units values are shown in.
    pub(crate) units: &'a DisplayUnits,
    /// The length unit the user picked for each property.
    pub(crate) overrides: &'a UnitOverrides,
    /// The gestures that move a view.
    pub(crate) navigation: &'a NavigationMap,
    /// The panel each show-or-hide command belongs to.
    pub(crate) toggles: &'a BTreeMap<CommandId, PanelId>,
    /// The platform the program runs on.
    pub(crate) platform: Platform,
    /// Whether panels may draw on the GPU.
    pub(crate) gpu_available: bool,
    /// Whether a key press goes to something other than a shortcut: a text field has the focus, or
    /// the parameter prompt, the command palette or a dialog is open.
    pub(crate) keys_blocked: bool,
    /// The interface settings a command's start function reads.
    pub(crate) interface: &'a InterfaceSettings,
    /// The active member of each tool slot.
    pub(crate) slots: &'a SlotState,
    /// What the properties show beside the values of an object, for each kind that has it.
    pub(crate) kind_details: &'a BTreeMap<KindId, KindDetails>,
    /// Whether the running tool holds something that Escape drops; false while no tool runs.
    pub(crate) action_begun: bool,
}

/// Draws the rows of a panel with `add` inside the scroll area that every panel of rows shares, so
/// all of them behave the same when the pane is too small. The rows are laid out for the pane's
/// width first; a bar shows only along a side that they still do not fit. The minimum size is zero
/// because the toolkit otherwise lays out at least 64 points a side, and a smaller pane would cut
/// rows off with no bar to reach them.
pub(crate) fn scrolled_rows<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .min_scrolled_width(0.0)
        .min_scrolled_height(0.0)
        .show(ui, add)
        .inner
}

/// Scrolls to the widget of `response` in the frame it takes the keyboard focus. A scroll area
/// does not follow the focus by itself, so without this a widget that Tab reaches outside the
/// visible part stays out of sight.
pub(crate) fn follow_focus(response: &egui::Response) {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// Draws the menu entry of `command` and returns whether it was clicked. A command no mod
/// registered draws nothing and is never clicked.
pub(crate) fn command_entry(ui: &mut egui::Ui, env: PanelEnv<'_>, command: &CommandId) -> bool {
    command_row(ui, env, command).is_some_and(|row| row.clicked())
}

/// Draws the menu entry of `command` as `command_entry` does and returns its response; `None`
/// when no mod registered the command.
pub(crate) fn command_row(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    command: &CommandId,
) -> Option<egui::Response> {
    let check = env.session.check_state(command);
    entry_of(ui, env, command, check, None)
}

/// Draws the row of the slot member `member` showing `icon` and returns its response. The row has
/// the member's text and shortcut and a choice mark that is on when `active`; a command's row is
/// greyed out as `command_row`'s is, and a tool's while no document is open. `None` when no mod
/// registered the command or tool.
pub(crate) fn slot_row(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    member: &Action,
    icon: Icon,
    active: bool,
) -> Option<egui::Response> {
    let check = Some((CheckKind::Choice, active));
    let tool = match member {
        Action::Command(command) => return entry_of(ui, env, command, check, Some(icon)),
        Action::Tool(tool) => tool,
    };
    let registry = env.session.registry();
    registry.tool(tool)?;
    let text = labels::tool_name(env.strings, registry, tool);
    let shortcut = labels::shortcut_text(env.session, member, env.platform);
    let look = menu::EntryLook {
        text: &text,
        shortcut: shortcut.as_deref(),
        enabled: env.session.active().is_some(),
        check,
        reason: None,
        gutter: false,
        icon: Some(icon),
    };
    let response = menu::entry_response(ui, &look);
    let tip = registry.tool(tool).map(|def| env.strings.tool_tip(def));
    Some(match tip.filter(|tip| !tip.is_empty()) {
        Some(tip) => response.on_hover_text(tip).on_disabled_hover_text(tip),
        None => response,
    })
}

/// Draws the menu row of `command` with the given `check` and `icon`: the command's text,
/// shortcut, enabled state and the reason it is disabled. Returns the row's response; a command
/// no mod registered draws nothing and gives `None`.
fn entry_of(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    command: &CommandId,
    check: Option<(CheckKind, bool)>,
    icon: Option<Icon>,
) -> Option<egui::Response> {
    let registry = env.session.registry();
    let def = registry.command(command)?;
    let text = labels::command_text(env.strings, registry, env.toggles, def);
    let action = Action::Command(command.clone());
    let shortcut = labels::shortcut_text(env.session, &action, env.platform);
    let reason = env
        .session
        .disabled_reason(command)
        .map(|message| env.strings.message(registry, &message, env.units));
    let look = menu::EntryLook {
        text: &text,
        shortcut: shortcut.as_deref(),
        enabled: env.session.is_enabled(command),
        check,
        reason: reason.as_deref(),
        gutter: false,
        icon,
    };
    Some(menu::entry_response(ui, &look))
}

/// The focus state of one pane in one frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PaneFocus {
    /// Whether the pane is the one the keyboard chose or the pointer last clicked.
    pub(crate) focused: bool,
    /// Whether the pane received the focus by keyboard since the frame before.
    pub(crate) requested: bool,
    /// Whether the pane is asked to frame its content in this frame.
    pub(crate) frame: bool,
}

/// What a panel view can read and do while it draws.
///
/// The shell lends one to `PanelView::ui`. Reading goes through the session and the settings
/// it holds. Everything the view asks for is applied after the frame, in the order asked.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{PanelContext, PanelView};
///
/// struct Count;
///
/// impl PanelView for Count {
///     fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
///         let selected = cx.session().active_document().map_or(0, |d| d.selection().len());
///         ui.label(selected.to_string());
///     }
/// }
/// ```
pub struct PanelContext<'a> {
    /// The panel the pane shows.
    panel: &'a PanelId,
    /// The session, read-only.
    session: &'a Session,
    /// The string catalogue.
    strings: &'a Strings,
    /// The units values are shown in.
    units: &'a DisplayUnits,
    /// The length unit the user picked for each property.
    overrides: &'a UnitOverrides,
    /// The gestures that move a view.
    navigation: &'a NavigationMap,
    /// The panel each show-or-hide command belongs to.
    toggles: &'a BTreeMap<CommandId, PanelId>,
    /// The platform the program runs on.
    platform: Platform,
    /// Whether panels may draw on the GPU.
    gpu_available: bool,
    /// Whether a key press goes to something other than a shortcut.
    keys_blocked: bool,
    /// The interface settings a command's start function reads.
    interface: &'a InterfaceSettings,
    /// The active member of each tool slot.
    slots: &'a SlotState,
    /// What the properties show beside the values of an object, for each kind that has it.
    kind_details: &'a BTreeMap<KindId, KindDetails>,
    /// Whether the running tool holds something that Escape drops.
    action_begun: bool,
    /// Whether the pane is the one the keyboard chose or the pointer last clicked.
    focused: bool,
    /// Whether the pane received the focus by keyboard and the view has not yet been told.
    focus_requested: bool,
    /// Whether the pane is asked to frame its content in this frame and the view has not yet been
    /// told.
    frame_request: bool,
    /// Where the view's requests are queued.
    effects: &'a mut Vec<PanelEffect>,
}

impl<'a> PanelContext<'a> {
    /// The context of the pane that shows `panel`, queueing into `effects`.
    pub(crate) fn new(
        env: PanelEnv<'a>,
        panel: &'a PanelId,
        focus: PaneFocus,
        effects: &'a mut Vec<PanelEffect>,
    ) -> PanelContext<'a> {
        PanelContext {
            panel,
            session: env.session,
            strings: env.strings,
            units: env.units,
            overrides: env.overrides,
            navigation: env.navigation,
            toggles: env.toggles,
            platform: env.platform,
            gpu_available: env.gpu_available,
            keys_blocked: env.keys_blocked,
            interface: env.interface,
            slots: env.slots,
            kind_details: env.kind_details,
            action_begun: env.action_begun,
            focused: focus.focused,
            focus_requested: focus.requested,
            frame_request: focus.frame,
            effects,
        }
    }

    /// The panel this pane shows.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn title(cx: &PanelContext<'_>) -> String {
    ///     cx.panel().to_string()
    /// }
    /// ```
    pub fn panel(&self) -> &PanelId {
        self.panel
    }

    /// The session, read-only: the open documents, the selection, the running tool.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn has_document(cx: &PanelContext<'_>) -> bool {
    ///     cx.session().active_document().is_some()
    /// }
    /// ```
    pub fn session(&self) -> &Session {
        self.session
    }

    /// The string catalogue, in the active language.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{PanelContext, Text};
    ///
    /// fn untitled(cx: &PanelContext<'_>) -> String {
    ///     cx.strings().text(Text::DocumentUntitled).to_owned()
    /// }
    /// ```
    pub fn strings(&self) -> &Strings {
        self.strings
    }

    /// The units values are shown in.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn shown(cx: &PanelContext<'_>, length_mm: f64) -> f64 {
    ///     cx.units().to_display(Unit::Millimetre, length_mm)
    /// }
    /// ```
    pub fn units(&self) -> &DisplayUnits {
        self.units
    }

    /// The units this panel shows the property `property` in: the Units preference with the
    /// length unit the user picked for the property in this panel, if any.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn shown(cx: &PanelContext<'_>, length_mm: f64) -> f64 {
    ///     cx.property_units("canvas.transform").to_display(Unit::Millimetre, length_mm)
    /// }
    /// ```
    pub fn property_units(&self, property: &str) -> DisplayUnits {
        let scope = self.panel.to_string();
        self.overrides.units(&scope, property, self.units)
    }

    /// The length unit the user picked for the property `property` in this panel, or `None`
    /// when it follows the Units preference.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{LengthUnit, PanelContext};
    ///
    /// fn picked_inches(cx: &PanelContext<'_>) -> bool {
    ///     cx.unit_override("canvas.transform") == Some(LengthUnit::Inch)
    /// }
    /// ```
    pub fn unit_override(&self, property: &str) -> Option<LengthUnit> {
        self.overrides.get(&self.panel.to_string(), property)
    }

    /// Asks the shell to make `state` the view state of the active document, after the frame. A
    /// camera move is not a command: it adds no undo step and does not mark the document modified.
    pub(crate) fn set_view_state(&mut self, state: ViewState) {
        self.effects.push(PanelEffect::SetViewState(state));
    }

    /// Asks the shell to keep `unit` as the length unit of the property `property` in this
    /// panel, after the frame. `None` removes the choice, so the property follows the Units
    /// preference again. The layout keeps the choice.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{LengthUnit, PanelContext};
    ///
    /// fn use_inches(cx: &mut PanelContext<'_>) {
    ///     cx.set_unit_override("canvas.transform", Some(LengthUnit::Inch));
    /// }
    /// ```
    pub fn set_unit_override(&mut self, property: &str, unit: Option<LengthUnit>) {
        self.effects.push(PanelEffect::SetUnitOverride {
            scope: self.panel.to_string(),
            property: property.to_owned(),
            unit,
        });
    }

    /// The gestures that pan, zoom and orbit a view.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{NavAction, PanelContext};
    ///
    /// fn can_drag_to_pan(cx: &PanelContext<'_>) -> bool {
    ///     cx.navigation().gesture(NavAction::Pan).is_some()
    /// }
    /// ```
    pub fn navigation(&self) -> &NavigationMap {
        self.navigation
    }

    /// The platform the program runs on, for showing a shortcut the way that platform does.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::KeyChord;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn shown(cx: &PanelContext<'_>, chord: &KeyChord) -> String {
    ///     chord.label(cx.platform())
    /// }
    /// ```
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Whether panels may draw with GPU paint callbacks. It is false in a headless run, when
    /// the window has no GPU, and after a device error; the view then draws on the CPU.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn draws_on_gpu(cx: &PanelContext<'_>) -> bool {
    ///     cx.gpu_available()
    /// }
    /// ```
    pub fn gpu_available(&self) -> bool {
        self.gpu_available
    }

    /// Whether a key press goes to something other than a shortcut: a text field has the focus,
    /// or the parameter prompt, the command palette or a dialog is open. A view acts on a key
    /// press only while this is false.
    pub(crate) fn keys_blocked(&self) -> bool {
        self.keys_blocked
    }

    /// Asks the shell to start `tool`, or start it again, with the options the user last gave
    /// it, after the frame. It is the path the Tools menu takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::ToolId;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn start(cx: &mut PanelContext<'_>) {
    ///     cx.start_tool(ToolId::parse("pattern.polygon").unwrap());
    /// }
    /// ```
    pub fn start_tool(&mut self, tool: ToolId) {
        self.effects.push(PanelEffect::StartTool(tool));
    }

    /// Asks the shell to make `selection` the selection of the active document, after the
    /// frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Selection;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn clear(cx: &mut PanelContext<'_>) {
    ///     cx.set_selection(Selection::new());
    /// }
    /// ```
    pub fn set_selection(&mut self, selection: Selection) {
        self.effects.push(PanelEffect::SetSelection(selection));
    }

    /// Asks the shell to run `command` with exactly `params`, after the frame. Runs that share
    /// a `gesture`, such as the steps of one drag, are one undo step.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::CMD_UNDO;
    /// use seamwright_doc::ParamValues;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn undo(cx: &mut PanelContext<'_>) {
    ///     cx.run_command(CommandId::parse(CMD_UNDO).unwrap(), ParamValues::new(), None);
    /// }
    /// ```
    pub fn run_command(
        &mut self,
        command: CommandId,
        params: ParamValues,
        gesture: Option<GestureId>,
    ) {
        self.effects.push(PanelEffect::Run {
            command,
            params,
            gesture,
        });
    }

    /// Asks the shell to run `command` the way a menu does, after the frame: it checks that
    /// the command is enabled, asks the user for the parameters it lacks, and shows a failure
    /// in the status line.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::CMD_OPEN;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn open(cx: &mut PanelContext<'_>) {
    ///     cx.invoke(CommandId::parse(CMD_OPEN).unwrap());
    /// }
    /// ```
    pub fn invoke(&mut self, command: CommandId) {
        self.effects.push(PanelEffect::Invoke(command));
    }

    /// Asks the shell to give `input` to the running tool, after the frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_cmd::ToolInput;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn click(cx: &mut PanelContext<'_>, at_mm: DVec2) {
    ///     cx.tool_input(ToolInput::Point(at_mm));
    /// }
    /// ```
    pub fn tool_input(&mut self, input: ToolInput) {
        self.effects.push(PanelEffect::ToolInput(input));
    }

    /// Asks the shell to cancel the running tool, after the frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn escape(cx: &mut PanelContext<'_>) {
    ///     cx.cancel_tool();
    /// }
    /// ```
    pub fn cancel_tool(&mut self) {
        self.effects.push(PanelEffect::CancelTool);
    }

    /// Asks the shell to confirm the running tool, when its prompt takes a confirmation by then:
    /// the second click of a double-click, which may follow the first click in the same frame.
    pub(crate) fn double_click(&mut self) {
        self.effects.push(PanelEffect::DoubleClick);
    }

    /// Asks the shell to cancel `gesture` after the frame, restoring the document as it was
    /// before the gesture's first run and leaving no redo step.
    pub(crate) fn cancel_gesture(&mut self, gesture: GestureId) {
        self.effects.push(PanelEffect::CancelGesture(gesture));
    }

    /// Draws the menu entry of `command`: its name, with its first shortcut at the right edge.
    ///
    /// The entry is greyed out while the command is disabled. A click asks the shell to run the
    /// command the way a menu does, after the frame. A command no mod registered draws nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::CMD_UNDO;
    /// use seamwright_ui::PanelContext;
    ///
    /// fn undo_entry(ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
    ///     cx.command_menu_item(ui, &CommandId::parse(CMD_UNDO).unwrap());
    /// }
    /// ```
    pub fn command_menu_item(&mut self, ui: &mut egui::Ui, command: &CommandId) {
        if command_entry(ui, self.env(), command) {
            self.invoke(command.clone());
        }
    }

    /// What every pane of this frame reads, as the context holds it.
    pub(crate) fn env(&self) -> PanelEnv<'a> {
        PanelEnv {
            session: self.session,
            strings: self.strings,
            units: self.units,
            overrides: self.overrides,
            navigation: self.navigation,
            toggles: self.toggles,
            platform: self.platform,
            gpu_available: self.gpu_available,
            keys_blocked: self.keys_blocked,
            interface: self.interface,
            slots: self.slots,
            kind_details: self.kind_details,
            action_begun: self.action_begun,
        }
    }

    /// The interface settings a command's start function reads, such as the canvas snap step.
    pub(crate) fn interface(&self) -> &InterfaceSettings {
        self.interface
    }

    /// What the properties show beside the values of an object of `kind`, if a mod registered it.
    pub(crate) fn kind_details(&self, kind: &KindId) -> Option<&'a KindDetails> {
        self.kind_details.get(kind)
    }

    /// The name of `command` as menus show it, or `None` for a command no mod registered.
    pub(crate) fn command_name(&self, command: &CommandId) -> Option<String> {
        let registry = self.session.registry();
        let def = registry.command(command)?;
        Some(labels::command_text(
            self.strings,
            registry,
            self.toggles,
            def,
        ))
    }

    /// Whether this pane has the panel focus: it is the pane the keyboard chose or the pointer
    /// last clicked.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn takes_keys(cx: &PanelContext<'_>) -> bool {
    ///     cx.has_panel_focus()
    /// }
    /// ```
    pub fn has_panel_focus(&self) -> bool {
        self.focused
    }

    /// Whether the pane received the focus by keyboard since the frame before. It is true
    /// once: the view that reads it moves the keyboard focus to its first control.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::PanelContext;
    ///
    /// fn first_field(ui: &mut egui::Ui, cx: &mut PanelContext<'_>, text: &mut String) {
    ///     let field = ui.text_edit_singleline(text);
    ///     if cx.take_focus_request() {
    ///         field.request_focus();
    ///     }
    /// }
    /// ```
    pub fn take_focus_request(&mut self) -> bool {
        std::mem::take(&mut self.focus_requested)
    }

    /// Whether the pane is asked to frame its content, the selection or else everything, in this
    /// frame. It is true once: the view that reads it moves its camera.
    pub(crate) fn take_frame_request(&mut self) -> bool {
        std::mem::take(&mut self.frame_request)
    }
}
