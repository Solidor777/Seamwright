// SPDX-License-Identifier: GPL-3.0-only
//! The application shell: the session, the registries and the user's settings behind one
//! window, and the frame that draws it.
//!
//! A frame draws while the session is borrowed read-only. What the user asked for during the
//! draw is collected and applied after it, in the order asked.

use std::collections::BTreeMap;
use std::sync::Arc;

use seamwright_cmd::builtin::{CMD_NEW, CMD_SAVE, CMD_SAVE_AS};
use seamwright_cmd::{
    Action, CommandError, CommandId, DocumentHandle, Key, Keymap, Mod, PanelId, PickKind, Platform,
    RegistryError, Session, ToolId, ToolInput,
};
use seamwright_doc::{ParamType, ParamValues, Value};

use crate::dock::{Dock, LAYOUTS_FILE, LayoutProblem};
use crate::invoke::{ParamPrompt, PromptAnswer, PromptEnv, add_save_extensions, suggested_name};
use crate::menu::{MenuBar, use_layout_effect};
use crate::palette::{self, Palette, PaletteAction, PaletteAnswer, PaletteEntry};
use crate::panel_context::{PanelEffect, PanelEnv};
use crate::prefs::{PREFERENCES_FILE, PREFERENCES_TAG};
use crate::prefs_window::{PrefsAnswer, PrefsChange, PrefsWindow};
use crate::settings_file::{SettingsFile, SettingsLoad};
use crate::shell_mod::{CMD_SAVE_LAYOUT, ShellBus, ShellRequest, assemble_registry};
use crate::shell_ui_mod::ShellUiMod;
use crate::shortcuts::{plain, press_of};
use crate::tool_bar::ToolBar;
use crate::{
    AppDirs, DirsError, FileDialogs, KeymapOverrides, Preferences, StringTable, Strings,
    StringsError, Text, ThemeChoice, UiMod, UiRegistry, UiRegistryError, builtin_tables, labels,
    prefs, status, theme,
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
    /// The system file pickers, when the program has them.
    file_dialogs: Option<Box<dyn FileDialogs>>,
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
            file_dialogs: None,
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

    /// Sets the system file pickers. A command whose only missing parameter is a file path then
    /// opens a picker, and the path rows of a parameter prompt get a browse button. Without
    /// pickers the prompt's path field is the only way to give a path.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// use seamwright_ui::{AppDirs, FileDialogs, ShellApp, ShellConfig};
    ///
    /// struct Declining;
    ///
    /// impl FileDialogs for Declining {
    ///     fn pick_open(&self, _title: &str, _extensions: &[String]) -> Option<PathBuf> {
    ///         None
    ///     }
    ///
    ///     fn pick_save(
    ///         &self,
    ///         _title: &str,
    ///         _extensions: &[String],
    ///         _suggested_name: &str,
    ///     ) -> Option<PathBuf> {
    ///         None
    ///     }
    /// }
    ///
    /// let dirs = AppDirs::at(Path::new("seamwright-example"));
    /// let config = ShellConfig::new(dirs).with_file_dialogs(Box::new(Declining));
    /// assert!(ShellApp::new(config).is_ok());
    /// ```
    #[must_use]
    pub fn with_file_dialogs(mut self, dialogs: Box<dyn FileDialogs>) -> ShellConfig {
        self.file_dialogs = Some(dialogs);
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
    /// The file the preferences are saved to. It stays untouched when it could not be read.
    preferences_file: SettingsFile,
    /// The theme last put into effect, or `None` before the first frame.
    applied_theme: Option<ThemeChoice>,
    /// The views and menu placements of every interface mod.
    ui_registry: UiRegistry,
    /// Where the shell's own commands post what they ask of the window.
    bus: ShellBus,
    /// The panel each show-or-hide command belongs to.
    toggles: BTreeMap<CommandId, PanelId>,
    /// The panes between the menu bar and the status bar, and their layouts.
    dock: Dock,
    /// The last thing the shell reported, shown in the status bar.
    status: Option<String>,
    /// Whether the window is to close.
    close: bool,
    /// The system file pickers, when the program has them.
    file_dialogs: Option<Box<dyn FileDialogs>>,
    /// The open prompt for the parameters of a command, if any.
    prompt: Option<ParamPrompt>,
    /// The open command palette, if any.
    palette: Option<Palette>,
    /// The open preferences window, if any.
    preferences_window: Option<PrefsWindow>,
    /// The options of the tools and the values typed for the running tool.
    tool_bar: ToolBar,
}

/// What one frame's drawing asked for.
struct Drawn {
    /// The actions of the menu entries clicked.
    chosen: Vec<Action>,
    /// What the user decided in the parameter prompt.
    prompt: PromptAnswer,
    /// What the user decided in the command palette.
    palette: PaletteAnswer,
    /// What the user decided in the preferences window.
    preferences: PrefsAnswer,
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
        let extra: Vec<&dyn Mod> = config.mods.iter().map(|a_mod| a_mod.as_ref()).collect();
        let (registry, toggles) = assemble_registry(&extra, &bus)?;
        let registry = Arc::new(registry);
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

        let layouts_path = config.dirs.config.join(LAYOUTS_FILE);
        let (dock, layout_messages) = Dock::load(layouts_path, &registry, &strings);
        let status = status
            .into_iter()
            .chain(layout_messages)
            .reduce(|all, next| all + " " + &next);
        let mut app = ShellApp {
            session,
            strings,
            preferences,
            preferences_file: file,
            applied_theme: None,
            ui_registry,
            bus,
            toggles,
            dock,
            status,
            close: false,
            file_dialogs: config.file_dialogs,
            prompt: None,
            palette: None,
            preferences_window: None,
            tool_bar: ToolBar::default(),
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
        self.sync_theme(ui.ctx());
        self.dispatch_shortcuts(ui.ctx());
        let mut effects = Vec::new();
        let drawn = self.draw(ui, &mut effects);
        self.answer_prompt(drawn.prompt);
        self.answer_palette(drawn.palette);
        self.answer_preferences(drawn.preferences, ui.ctx());
        for action in drawn.chosen {
            self.start(&action);
        }
        for effect in effects {
            self.apply(effect);
        }
        if self.session.active_tool().is_none() {
            self.tool_bar.clear_pending();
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

    /// The user's preferences, for changes a test makes directly.
    #[cfg(test)]
    pub(crate) fn preferences_mut(&mut self) -> &mut Preferences {
        &mut self.preferences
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

    /// What every pane reads in one frame, from the parts of the shell it comes from.
    fn env_of<'a>(
        session: &'a Session,
        strings: &'a Strings,
        preferences: &'a Preferences,
        toggles: &'a BTreeMap<CommandId, PanelId>,
    ) -> PanelEnv<'a> {
        PanelEnv {
            session,
            strings,
            units: &preferences.units,
            navigation: &preferences.navigation,
            toggles,
            platform: session.keymap().platform(),
        }
    }

    /// Draws the window into `ui`. Returns the actions of the menu entries clicked and what the
    /// user decided in the parameter prompt and the command palette, and adds what the document
    /// view asked for to `effects`.
    fn draw(&mut self, ui: &mut egui::Ui, effects: &mut Vec<PanelEffect>) -> Drawn {
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
        );
        let layouts = self.dock.names();
        let bar = MenuBar {
            env,
            placements: &self.ui_registry,
            layouts: &layouts,
        };
        let top = egui::Panel::top("menu_bar");
        let chosen = top.show(ui, |ui| bar.show(ui, effects)).inner;
        if self.session.active_tool().is_some() {
            let tools = egui::Panel::top("tool_bar");
            tools.show(ui, |ui| self.tool_bar.show_options(ui, env, effects));
        }
        let message = self.status.as_deref();
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            let prompt = |ui: &mut egui::Ui| self.tool_bar.show_prompt(ui, env, effects);
            status::show(ui, env.strings, env.session, message, prompt);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            self.dock.ui(ui, env, &self.ui_registry, effects);
        });
        let prompt = match self.prompt.as_mut() {
            Some(prompt) => {
                let prompt_env = PromptEnv {
                    strings: env.strings,
                    units: env.units,
                    dialogs: self.file_dialogs.as_deref(),
                    session: env.session,
                };
                prompt.show(ui.ctx(), &prompt_env)
            }
            None => PromptAnswer::Open,
        };
        let palette = match self.palette.as_mut() {
            Some(palette) => {
                let entries = palette::entries(env, &layouts);
                palette.show(ui.ctx(), &entries, env.strings)
            }
            None => PaletteAnswer::Open,
        };
        let on_top = self.prompt.is_none() && self.palette.is_none();
        let theme = self.preferences.theme;
        let preferences = match self.preferences_window.as_mut() {
            Some(window) => window.show(ui.ctx(), env, theme, on_top),
            None => PrefsAnswer::default(),
        };
        Drawn {
            chosen,
            prompt,
            palette,
            preferences,
        }
    }

    /// Puts the theme of the preferences into effect when it is not in effect yet.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let theme = self.preferences.theme;
        if self.applied_theme != Some(theme) {
            theme::apply_theme(ctx, theme);
            self.applied_theme = Some(theme);
        }
    }

    /// The shortcuts every registered command and tool has by default, on the platform the
    /// program runs on.
    fn default_keymap(&self) -> Keymap {
        Keymap::from_registry(self.session.registry(), Platform::current()).0
    }

    /// Closes the preferences window when the user closed it, then applies the changes made in
    /// it, in order. The preferences are saved once if there were any.
    fn answer_preferences(&mut self, answer: PrefsAnswer, ctx: &egui::Context) {
        if answer.close {
            self.preferences_window = None;
        }
        if answer.changes.is_empty() {
            return;
        }
        for change in answer.changes {
            self.change_preference(change);
        }
        self.sync_theme(ctx);
        if let Err(error) = self
            .preferences_file
            .save(prefs::to_json(&self.preferences))
        {
            tracing::warn!(%error, "the preferences could not be saved");
        }
        ctx.request_repaint();
    }

    /// Applies one change made in the preferences window to the preferences and, for the
    /// language and the keymap, to the part of the shell they govern.
    fn change_preference(&mut self, change: PrefsChange) {
        match change {
            PrefsChange::Theme(theme) => self.preferences.theme = theme,
            PrefsChange::Language(code) => {
                if self.strings.set_language(&code) {
                    self.preferences.language = code;
                }
            }
            PrefsChange::Length(unit) => self.preferences.units.length = unit,
            PrefsChange::Angle(unit) => self.preferences.units.angle = unit,
            PrefsChange::Navigation(map) => self.preferences.navigation = map,
            PrefsChange::Bind { chord, action } => {
                self.session.keymap_mut().bind(chord, action);
                self.record_keymap();
            }
            PrefsChange::Unbind(chord) => {
                self.session.keymap_mut().unbind(&chord);
                self.record_keymap();
            }
            PrefsChange::ResetKeymap => {
                *self.session.keymap_mut() = self.default_keymap();
                self.record_keymap();
            }
        }
    }

    /// Records in the preferences how the keymap differs from the defaults.
    fn record_keymap(&mut self) {
        let defaults = self.default_keymap();
        self.preferences.keymap = KeymapOverrides::diff(&defaults, self.session.keymap());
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
        labels::command_name(&self.strings, registry, &self.toggles, command)
    }

    /// The name of the tool `tool`, or the id's text for a tool no mod registered.
    fn tool_name(&self, tool: &ToolId) -> String {
        labels::tool_name(&self.strings, self.session.registry(), tool)
    }

    /// Reports the failure `error` of `command` in the status bar.
    fn report_command_failure(&mut self, command: &CommandId, error: &CommandError) {
        let registry = self.session.registry();
        let units = &self.preferences.units;
        let detail = labels::command_error_text(&self.strings, registry, units, error);
        self.report_failure(&self.command_name(command), &detail);
    }

    /// Runs `command` with `params`, and reports a failure in the status bar.
    fn run_command(
        &mut self,
        command: &CommandId,
        params: &ParamValues,
        gesture: Option<seamwright_doc::GestureId>,
    ) {
        if let Err(error) = self.session.run(command, params, gesture) {
            self.report_command_failure(command, &error);
        }
    }

    /// Starts an action: runs a command through `invoke` or starts a tool.
    fn start(&mut self, action: &Action) {
        match action {
            Action::Command(command) => self.invoke(command),
            Action::Tool(tool) => self.start_tool(tool),
        }
    }

    /// Runs `command` the way a menu, a shortcut and a toolbar do, asking for the parameters it
    /// lacks.
    ///
    /// An unknown or disabled command is reported as not available. The parameters that lack a
    /// default are the missing ones. With none missing the command runs. When the only one is a
    /// file path and the program has file pickers, a picker opens and its answer is the path,
    /// and cancelling it runs nothing. Otherwise a prompt asks for the missing values.
    pub(crate) fn invoke(&mut self, command: &CommandId) {
        let registry = self.session.registry();
        let Some(def) = registry
            .command(command)
            .filter(|_| self.session.is_enabled(command))
        else {
            let name = self.command_name(command);
            let args = [("command", name.as_str())];
            self.status = Some(self.strings.format(Text::StatusUnavailable, &args));
            return;
        };
        let missing: Vec<_> = def
            .params
            .defs()
            .iter()
            .filter(|param| param.default.is_none())
            .collect();
        if missing.is_empty() {
            self.run_invoked(command, &ParamValues::new());
            return;
        }
        let title = self.command_name(command);
        if let [only] = missing.as_slice()
            && let ParamType::FilePath { save, extensions } = &only.ty
            && let Some(dialogs) = &self.file_dialogs
        {
            let picked = if *save {
                let suggested = suggested_name(&self.strings, &self.session, extensions);
                dialogs.pick_save(&title, extensions, &suggested)
            } else {
                dialogs.pick_open(&title, extensions)
            };
            let Some(path) = picked else {
                return;
            };
            let mut params = ParamValues::from([(only.name.clone(), Value::Path(path))]);
            add_save_extensions(&def.params, &mut params);
            self.run_invoked(command, &params);
            return;
        }
        self.prompt = Some(ParamPrompt::new(def, title));
    }

    /// Runs the invoked `command` with `params`. Success clears the status message. A save with
    /// no file continues as save-as, and any other failure is reported in the status bar.
    fn run_invoked(&mut self, command: &CommandId, params: &ParamValues) {
        match self.session.run(command, params, None) {
            Ok(()) => self.status = None,
            Err(CommandError::NoPath) if command.to_string() == CMD_SAVE => {
                let save_as = CommandId::parse(CMD_SAVE_AS)
                    .expect("the built-in command ids are qualified names");
                self.invoke(&save_as);
            }
            Err(error) => self.report_command_failure(command, &error),
        }
    }

    /// Closes the prompt when the user cancelled it, and runs its command when the user asked
    /// to.
    fn answer_prompt(&mut self, answer: PromptAnswer) {
        match answer {
            PromptAnswer::Open => {}
            PromptAnswer::Cancel => self.prompt = None,
            PromptAnswer::Run(params) => {
                if let Some(prompt) = self.prompt.take() {
                    self.run_invoked(prompt.command(), &params);
                }
            }
        }
    }

    /// Closes the palette when the user closed it or chose an entry, and does what the entry
    /// says. A disabled entry only reports that it is not available.
    fn answer_palette(&mut self, answer: PaletteAnswer) {
        let entry = match answer {
            PaletteAnswer::Open => return,
            PaletteAnswer::Close => {
                self.palette = None;
                return;
            }
            PaletteAnswer::Choose(entry) => entry,
        };
        self.palette = None;
        self.choose(entry);
    }

    /// Does what the palette entry `entry` stands for.
    fn choose(&mut self, entry: PaletteEntry) {
        if !entry.enabled {
            let args = [("command", entry.label.as_str())];
            self.status = Some(self.strings.format(Text::StatusUnavailable, &args));
            return;
        }
        match entry.action {
            PaletteAction::Command(command) => self.invoke(&command),
            PaletteAction::Tool(tool) => self.start_tool(&tool),
            PaletteAction::Layout(name) => self.apply(use_layout_effect(&name)),
        }
    }

    /// Starts the actions of the keys pressed this frame.
    ///
    /// Nothing starts while a text field has the focus, while the parameter prompt or the
    /// command palette is open, or while the preferences window waits for a key press to give
    /// a shortcut to an action. A focused button or other non-text widget does not stop it.
    /// While a tool runs, Escape cancels it and Enter confirms it when its prompt takes a
    /// confirmation, even when a non-text widget has the focus; that widget then does not see
    /// the press. Every other press is looked up in the keymap. A press that starts something is removed from the frame's
    /// events. A held key's repeat starts nothing and stays in the events.
    fn dispatch_shortcuts(&mut self, ctx: &egui::Context) {
        let capturing = self
            .preferences_window
            .as_ref()
            .is_some_and(PrefsWindow::is_capturing);
        if self.prompt.is_some() || self.palette.is_some() || capturing || ctx.text_edit_focused() {
            return;
        }
        let platform = self.session.keymap().platform();
        let events = ctx.input(|input| input.events.clone());
        let mut used = Vec::new();
        for (index, event) in events.iter().enumerate() {
            let Some(chord) = press_of(event, platform) else {
                continue;
            };
            if self.session.active_tool().is_some() {
                let confirm = self
                    .session
                    .tool_prompt()
                    .is_some_and(|prompt| prompt.accepts.contains(&PickKind::Confirm));
                if chord == plain(Key::Escape) {
                    self.apply(PanelEffect::CancelTool);
                    used.push(index);
                    continue;
                }
                if chord == plain(Key::Enter) && confirm {
                    self.apply(PanelEffect::ToolInput(ToolInput::Confirm));
                    used.push(index);
                    continue;
                }
            }
            if let Some(action) = self.session.keymap().lookup(&chord).cloned() {
                self.start(&action);
                used.push(index);
            }
        }
        if !used.is_empty() {
            ctx.input_mut(|input| {
                let mut at = 0;
                input.events.retain(|_| {
                    at += 1;
                    !used.contains(&(at - 1))
                });
            });
        }
    }

    /// Reports the failure `error` of the tool named `name` in the status bar.
    fn report_tool_failure(&mut self, name: &str, error: &seamwright_cmd::ToolError) {
        let registry = self.session.registry();
        let units = &self.preferences.units;
        let detail = labels::tool_error_text(&self.strings, registry, units, error);
        self.report_failure(name, &detail);
    }

    /// Starts `tool` with the options the user last gave it, or its defaults, and reports a
    /// failure in the status bar.
    pub(crate) fn start_tool(&mut self, tool: &ToolId) {
        let options = match self.session.registry().tool(tool) {
            Some(def) => self.tool_bar.options_for(def),
            None => ParamValues::new(),
        };
        self.tool_bar.clear_pending();
        if let Err(error) = self.session.start_tool(tool, &options) {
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
            PanelEffect::StartTool(tool) => self.start_tool(&tool),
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
            ShellRequest::OpenPalette => self.palette = Some(Palette::new()),
            ShellRequest::OpenPreferences => {
                self.preferences_window.get_or_insert_with(PrefsWindow::new);
            }
            ShellRequest::Quit => {
                if let Err(error) = self.dock.save() {
                    tracing::warn!(%error, "the layouts could not be saved");
                }
                self.close = true;
            }
            ShellRequest::NextDocument => self.step_document(1),
            ShellRequest::PreviousDocument => self.step_document(-1),
            ShellRequest::ResetLayout => self.dock.reset(self.session.registry()),
            ShellRequest::SaveLayout(name) => self.save_layout(name),
            ShellRequest::UseLayout(name) => self.use_layout(name),
            ShellRequest::TogglePanel(panel) => {
                self.dock.toggle(panel);
            }
            ShellRequest::FocusNextPanel => self.dock.focus_next(),
        }
    }

    /// Keeps the current layout under `name`, writes the layouts file, and reports the result
    /// in the status bar.
    fn save_layout(&mut self, name: &str) {
        self.dock.save_named(name);
        match self.dock.save() {
            Ok(false) => {
                let unusable = self.dock.unusable_message();
                self.status = unusable.map(str::to_owned);
            }
            Ok(true) => {
                let saved = self
                    .strings
                    .format(Text::StatusLayoutSaved, &[("name", name)]);
                self.status = Some(saved);
            }
            Err(error) => {
                let command = CommandId::parse(CMD_SAVE_LAYOUT)
                    .expect("the id constants of the shell are qualified names");
                self.report_failure(&self.command_name(&command), &error.to_string());
            }
        }
    }

    /// Makes the layout named `name` the current one, or reports in the status bar why it
    /// cannot be.
    fn use_layout(&mut self, name: &str) {
        let used = self.dock.use_named(name, self.session.registry());
        let text = match used {
            Ok(()) => return,
            Err(LayoutProblem::Unknown) => Text::StatusLayoutUnknown,
            Err(LayoutProblem::Mismatch) => Text::StatusLayoutMismatch,
        };
        self.status = Some(self.strings.format(text, &[("name", name)]));
    }

    /// Whether the preferences window is open.
    #[cfg(test)]
    pub(crate) fn preferences_open(&self) -> bool {
        self.preferences_window.is_some()
    }

    /// The labels the open palette shows, best match first, or `None` when it is closed.
    #[cfg(test)]
    pub(crate) fn palette_labels(&self) -> Option<Vec<String>> {
        let palette = self.palette.as_ref()?;
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
        );
        let entries = palette::entries(env, &self.dock.names());
        let shown = palette.shown(&entries);
        Some(shown.iter().map(|at| entries[*at].label.clone()).collect())
    }

    /// The position of the chosen entry in the open palette, or `None` when it is closed.
    #[cfg(test)]
    pub(crate) fn palette_choice(&self) -> Option<usize> {
        self.palette.as_ref().map(Palette::choice)
    }

    /// The panels that are not hidden, in layout order.
    #[cfg(test)]
    pub(crate) fn visible_panels(&self) -> Vec<PanelId> {
        self.dock.visible_panels()
    }

    /// The panel that has the panel focus.
    #[cfg(test)]
    pub(crate) fn focused_panel(&self) -> Option<PanelId> {
        self.dock.focused().cloned()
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
