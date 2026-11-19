// SPDX-License-Identifier: GPL-3.0-only
//! The application shell: the session, the registries and the user's settings behind one
//! window, and the frame that draws it.
//!
//! A frame draws while the session is borrowed read-only. What the user asked for during the
//! draw is collected and applied after it, in the order asked.

use std::collections::BTreeMap;
use std::sync::Arc;

use seamwright_cmd::builtin::{CMD_NEW, builtin_mods};
use seamwright_cmd::{
    Action, CommandId, DocumentHandle, Mod, PanelId, Registry, RegistryError, Session, ToolId,
};
use seamwright_doc::ParamValues;

use crate::menu::MenuBar;
use crate::panel_context::{PaneFocus, PanelEffect, PanelEnv};
use crate::prefs::{PREFERENCES_FILE, PREFERENCES_TAG};
use crate::settings_file::{SettingsFile, SettingsLoad};
use crate::shell_mod::{PANEL_DOCUMENT, ShellBus, ShellMod, ShellRequest};
use crate::shell_ui_mod::ShellUiMod;
use crate::{
    AppDirs, DirsError, PanelContext, PanelView, Preferences, StringTable, Strings, StringsError,
    Text, UiMod, UiRegistry, UiRegistryError, builtin_tables, labels, prefs, status,
};

#[cfg(test)]
mod tests;

/// The width and height a new window opens with, in logical pixels.
const WINDOW_SIZE: [f32; 2] = [1280.0, 800.0];

/// Why the shell could not start or its window could not run.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{DirsError, ShellError};
///
/// let error = ShellError::from(DirsError::Missing("HOME"));
/// assert!(matches!(error, ShellError::Dirs(_)));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    /// A mod's engine registration was refused.
    #[error(transparent)]
    Registry(#[from] RegistryError),
    /// A mod's interface registration was refused.
    #[error(transparent)]
    UiRegistry(#[from] UiRegistryError),
    /// The string tables could not be used.
    #[error(transparent)]
    Strings(#[from] StringsError),
    /// The per-user folders could not be found.
    #[error(transparent)]
    Dirs(#[from] DirsError),
    /// The window could not be opened, or its event loop failed. The text is the windowing
    /// library's own.
    #[error("the window could not run: {0}")]
    Window(String),
}

/// What a shell is started with: the per-user folders and the mods added to the built-in ones.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
///
/// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
/// assert!(ShellApp::new(config).is_ok());
/// ```
pub struct ShellConfig {
    /// The per-user folders.
    dirs: AppDirs,
    /// The engine mods added after the built-in ones, in the order added.
    mods: Vec<Box<dyn Mod>>,
    /// The interface mods added after the shell's own, in the order added.
    ui_mods: Vec<Box<dyn UiMod>>,
    /// The string tables added after the built-in ones.
    tables: Vec<StringTable>,
}

impl ShellConfig {
    /// A configuration with the per-user folders `dirs` and no added mods.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert_eq!(app.session().documents().count(), 1);
    /// ```
    pub fn new(dirs: AppDirs) -> ShellConfig {
        ShellConfig {
            dirs,
            mods: Vec::new(),
            ui_mods: Vec::new(),
            tables: Vec::new(),
        }
    }

    /// Adds an engine mod. It registers after the built-in mods and those added before it.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, RegistryError};
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// struct Bell;
    ///
    /// impl Mod for Bell {
    ///     fn namespace(&self) -> &str {
    ///         "bell"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let id = CommandId::parse("bell.ring").unwrap();
    ///         registrar.command(CommandDef::new(id, "Ring", |_context, _params| Ok(())))
    ///     }
    /// }
    ///
    /// let dirs = AppDirs::at(Path::new("seamwright-example"));
    /// let app = ShellApp::new(ShellConfig::new(dirs).with_mod(Box::new(Bell))).unwrap();
    /// let ring = CommandId::parse("bell.ring").unwrap();
    /// assert!(app.session().registry().command(&ring).is_some());
    /// ```
    #[must_use]
    pub fn with_mod(mut self, a_mod: Box<dyn Mod>) -> ShellConfig {
        self.mods.push(a_mod);
        self
    }

    /// Adds an interface mod. It registers after the shell's own and those added before it.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig, UiMod, UiRegistrar, UiRegistryError};
    ///
    /// struct Quiet;
    ///
    /// impl UiMod for Quiet {
    ///     fn namespace(&self) -> &str {
    ///         "quiet"
    ///     }
    ///
    ///     fn register_ui(&self, _registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let dirs = AppDirs::at(Path::new("seamwright-example"));
    /// assert!(ShellApp::new(ShellConfig::new(dirs).with_ui_mod(Box::new(Quiet))).is_ok());
    /// ```
    #[must_use]
    pub fn with_ui_mod(mut self, a_mod: Box<dyn UiMod>) -> ShellConfig {
        self.ui_mods.push(a_mod);
        self
    }

    /// Adds a string table after the built-in ones.
    #[cfg(test)]
    pub(crate) fn with_string_table(mut self, table: StringTable) -> ShellConfig {
        self.tables.push(table);
        self
    }
}

/// The application shell: one session, its registries, the user's settings and what the
/// window shows.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
///
/// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
/// let mut app = ShellApp::new(config).unwrap();
/// let ctx = egui::Context::default();
/// let output = ctx.run_ui(egui::RawInput::default(), |ui| app.frame(ui));
/// assert!(!output.shapes.is_empty());
/// output.drop_without_applying_deltas();
/// ```
pub struct ShellApp {
    /// The open documents, the keymap and the running tool.
    session: Session,
    /// The string catalogue.
    strings: Strings,
    /// The user's preferences.
    preferences: Preferences,
    /// The views and menu placements of every interface mod.
    ui_registry: UiRegistry,
    /// Where the shell's own commands post what they ask of the window.
    bus: ShellBus,
    /// The panel each show-or-hide command belongs to.
    toggles: BTreeMap<CommandId, PanelId>,
    /// The id of the panel in the middle of the window.
    document_panel: PanelId,
    /// The view of the panel in the middle of the window, when one is registered.
    document_view: Option<Box<dyn PanelView>>,
    /// The last thing the shell reported, shown in the status bar.
    status: Option<String>,
    /// Whether the window is to close.
    close: bool,
}

impl ShellApp {
    /// Starts a shell from `config`.
    ///
    /// The engine registry holds the built-in mods, the shell's own mod and then the mods of
    /// the configuration. The preferences are read from the preferences file of the config
    /// folder: a missing file gives the defaults, and a file that cannot be used gives the
    /// defaults, stays as it is, and is named in the status bar. One empty document is open.
    ///
    /// # Errors
    ///
    /// Fails when a mod's registration is refused or the string tables cannot be used.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, Preferences, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert_eq!(app.preferences(), &Preferences::default());
    /// ```
    pub fn new(config: ShellConfig) -> Result<ShellApp, ShellError> {
        let mut tables = builtin_tables()?;
        tables.extend(config.tables);
        let mut strings = Strings::new(tables, "en")?;

        let bus = ShellBus::default();
        let mut mods = builtin_mods();
        mods.push(Box::new(ShellMod::new(bus.clone())));
        mods.extend(config.mods);
        let registry = Arc::new(Registry::from_mods(
            mods.iter().map(|a_mod| a_mod.as_ref()),
        )?);
        let mut ui_mods: Vec<Box<dyn UiMod>> = vec![Box::new(ShellUiMod)];
        ui_mods.extend(config.ui_mods);
        let ui_refs: Vec<&dyn UiMod> = ui_mods.iter().map(|a_mod| a_mod.as_ref()).collect();
        let ui_registry = UiRegistry::build(&registry, &ui_refs)?;
        let mut session = Session::new(Arc::clone(&registry));

        let path = config.dirs.config.join(PREFERENCES_FILE);
        let mut file = SettingsFile::new(path, PREFERENCES_TAG);
        let (preferences, unusable) = match file.load(prefs::from_json) {
            SettingsLoad::Missing => (Preferences::default(), None),
            SettingsLoad::Loaded(preferences) => (preferences, None),
            SettingsLoad::Unusable { message } => (Preferences::default(), Some(message)),
        };
        strings.set_language(&preferences.language);
        preferences.keymap.apply(session.keymap_mut(), &registry);
        let status = unusable.map(|detail| {
            let file = file.path().display().to_string();
            let args = [("file", file.as_str()), ("detail", detail.as_str())];
            strings.format(Text::StatusSettingsUnusable, &args)
        });

        let document_panel = PanelId::parse(PANEL_DOCUMENT)
            .expect("the id constants of the shell are qualified names");
        let document_view = ui_registry.panel_view(&document_panel).map(|make| make());
        let mut app = ShellApp {
            session,
            strings,
            preferences,
            ui_registry,
            bus,
            toggles: BTreeMap::new(),
            document_panel,
            document_view,
            status,
            close: false,
        };
        let new = CommandId::parse(CMD_NEW).expect("the built-in command ids are qualified names");
        app.run_command(&new, &ParamValues::new(), None);
        Ok(app)
    }

    /// Draws one frame into `ui` and applies what the user asked for in it.
    ///
    /// The menu bar is at the top, the status bar at the bottom and the document area between
    /// them. A request to close the window is taken as the quit command.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let mut app = ShellApp::new(config).unwrap();
    /// let ctx = egui::Context::default();
    /// let output = ctx.run_ui(egui::RawInput::default(), |ui| app.frame(ui));
    /// assert!(!output.shapes.is_empty());
    /// output.drop_without_applying_deltas();
    /// assert!(!app.should_close());
    /// ```
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        self.read_close_request(ui.ctx());
        let mut effects = Vec::new();
        let chosen = self.draw(ui, &mut effects);
        for action in chosen {
            match action {
                Action::Command(command) => self.invoke(&command),
                Action::Tool(tool) => self.start_tool(&tool),
            }
        }
        for effect in effects {
            self.apply(effect);
        }
        for request in self.bus.drain() {
            self.handle(&request);
        }
    }

    /// The session: the open documents, the keymap and the running tool.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert!(app.session().active_document().is_some());
    /// ```
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The string catalogue, in the active language.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert_eq!(app.strings().language(), "en");
    /// ```
    pub fn strings(&self) -> &Strings {
        &self.strings
    }

    /// The user's preferences.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert_eq!(app.preferences().language, "en");
    /// ```
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// Whether the window is to close. It is true once the quit command has run.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let config = ShellConfig::new(AppDirs::at(Path::new("seamwright-example")));
    /// let app = ShellApp::new(config).unwrap();
    /// assert!(!app.should_close());
    /// ```
    pub fn should_close(&self) -> bool {
        self.close
    }

    /// The session, for changes a test makes directly.
    #[cfg(test)]
    pub(crate) fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The last thing the shell reported, or `None` when it has reported nothing.
    #[cfg(test)]
    pub(crate) fn status_message(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Takes a request to close the window as the quit command. The request itself is
    /// cancelled, so the window closes only once the shell says it may.
    fn read_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|input| input.viewport().close_requested());
        if requested && !self.close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.handle(&ShellRequest::Quit);
        }
    }

    /// Draws the window into `ui`. Returns the actions of the menu entries clicked, and adds
    /// what the document view asked for to `effects`.
    fn draw(&mut self, ui: &mut egui::Ui, effects: &mut Vec<PanelEffect>) -> Vec<Action> {
        let env = PanelEnv {
            session: &self.session,
            strings: &self.strings,
            units: &self.preferences.units,
            navigation: &self.preferences.navigation,
            toggles: &self.toggles,
            platform: self.session.keymap().platform(),
        };
        let bar = MenuBar {
            env,
            placements: &self.ui_registry,
        };
        let top = egui::Panel::top("menu_bar");
        let chosen = top.show(ui, |ui| bar.show(ui)).inner;
        let message = self.status.as_deref();
        egui::Panel::bottom("status_bar")
            .show(ui, |ui| status::show(ui, env.strings, env.session, message));
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(view) = &mut self.document_view {
                let focus = PaneFocus::default();
                let mut context = PanelContext::new(env, &self.document_panel, focus, effects);
                view.ui(ui, &mut context);
            }
        });
        chosen
    }

    /// Sets the status message to say that the thing named `name` failed with `detail`.
    fn report_failure(&mut self, name: &str, detail: &str) {
        let args = [("command", name), ("detail", detail)];
        self.status = Some(self.strings.format(Text::StatusFailed, &args));
    }

    /// The name of the command `command` as menus show it, or the id's text for a command no
    /// mod registered.
    fn command_name(&self, command: &CommandId) -> String {
        let registry = self.session.registry();
        match registry.command(command) {
            Some(def) => labels::command_text(&self.strings, registry, &self.toggles, def),
            None => command.to_string(),
        }
    }

    /// The name of the tool `tool`, or the id's text for a tool no mod registered.
    fn tool_name(&self, tool: &ToolId) -> String {
        match self.session.registry().tool(tool) {
            Some(def) => self.strings.tool_label(def),
            None => tool.to_string(),
        }
    }

    /// Runs `command` with `params`, and reports a failure in the status bar.
    fn run_command(
        &mut self,
        command: &CommandId,
        params: &ParamValues,
        gesture: Option<seamwright_doc::GestureId>,
    ) {
        if let Err(error) = self.session.run(command, params, gesture) {
            let registry = self.session.registry();
            let units = &self.preferences.units;
            let detail = labels::command_error_text(&self.strings, registry, units, &error);
            self.report_failure(&self.command_name(command), &detail);
        }
    }

    /// Runs `command` the way a menu does: a disabled command is reported as not available,
    /// and any other runs with its default parameters, with a failure reported in the status
    /// bar.
    pub(crate) fn invoke(&mut self, command: &CommandId) {
        if self.session.is_enabled(command) {
            self.run_command(command, &ParamValues::new(), None);
        } else {
            let name = self.command_name(command);
            let unavailable = self
                .strings
                .format(Text::StatusUnavailable, &[("command", &name)]);
            self.status = Some(unavailable);
        }
    }

    /// Reports the failure `error` of the tool named `name` in the status bar.
    fn report_tool_failure(&mut self, name: &str, error: &seamwright_cmd::ToolError) {
        let registry = self.session.registry();
        let units = &self.preferences.units;
        let detail = labels::tool_error_text(&self.strings, registry, units, error);
        self.report_failure(name, &detail);
    }

    /// Starts `tool` with its default options, and reports a failure in the status bar.
    fn start_tool(&mut self, tool: &ToolId) {
        if let Err(error) = self.session.start_tool(tool, &ParamValues::new()) {
            self.report_tool_failure(&self.tool_name(tool), &error);
        }
    }

    /// Does one thing a panel view asked for. A failure is reported in the status bar.
    fn apply(&mut self, effect: PanelEffect) {
        match effect {
            PanelEffect::Run {
                command,
                params,
                gesture,
            } => self.run_command(&command, &params, gesture),
            PanelEffect::Invoke(command) => self.invoke(&command),
            PanelEffect::SetSelection(selection) => {
                if let Some(active) = self.session.active() {
                    self.session.set_selection(active, selection);
                }
            }
            PanelEffect::ToolInput(input) => {
                let running = self.session.active_tool().cloned();
                if let Err(error) = self.session.tool_input(input) {
                    let name = running.map(|tool| self.tool_name(&tool));
                    self.report_tool_failure(&name.unwrap_or_default(), &error);
                }
            }
            PanelEffect::CancelTool => {
                self.session.cancel_tool();
            }
        }
    }

    /// Does what one of the shell's own commands asked of the window.
    fn handle(&mut self, request: &ShellRequest) {
        match request {
            ShellRequest::Quit => self.close = true,
            ShellRequest::NextDocument => self.step_document(1),
            ShellRequest::PreviousDocument => self.step_document(-1),
        }
    }

    /// Makes the document `step` places after the active one, in the order opened, the active
    /// one. The order wraps round at both ends.
    fn step_document(&mut self, step: isize) {
        let handles: Vec<DocumentHandle> =
            self.session.documents().map(|(handle, _)| handle).collect();
        let active = self.session.active();
        let Some(at) = handles.iter().position(|handle| Some(*handle) == active) else {
            return;
        };
        let count = handles.len();
        let to = (at + count).wrapping_add_signed(step) % count;
        if let Some(handle) = handles.get(to) {
            self.session.set_active(*handle);
        }
    }
}

/// The shell in a native window.
struct ShellWindow {
    /// The shell.
    app: ShellApp,
}

impl eframe::App for ShellWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.app.frame(ui);
        if self.app.should_close() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// Opens the window and runs the shell in it until the user quits.
///
/// The window is titled with the program's name and opens 1280 by 800 logical pixels large.
///
/// # Errors
///
/// Fails when the shell cannot start, the window cannot be opened, or its event loop fails.
///
/// # Examples
///
/// ```no_run
/// use seamwright_ui::{AppDirs, ShellConfig, ShellError, run};
///
/// fn main() -> Result<(), ShellError> {
///     run(ShellConfig::new(AppDirs::resolve()?))
/// }
/// ```
pub fn run(config: ShellConfig) -> Result<(), ShellError> {
    let app = ShellApp::new(config)?;
    let title = app.strings().text(Text::AppTitle).to_owned();
    let viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size(WINDOW_SIZE);
    let options = eframe::NativeOptions {
        viewport,
        ..eframe::NativeOptions::default()
    };
    let create: eframe::AppCreator<'_> =
        Box::new(move |_creation| Ok(Box::new(ShellWindow { app })));
    eframe::run_native(&title, options, create)
        .map_err(|error| ShellError::Window(error.to_string()))
}
