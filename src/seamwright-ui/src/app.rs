// SPDX-License-Identifier: GPL-3.0-only
//! The application shell: the session, the registries and the user's settings behind one
//! window, and the frame that draws it.
//!
//! A frame draws while the session is borrowed read-only. What the user asked for during the
//! draw is collected and applied after it, in the order asked.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use seamwright_cmd::builtin::{
    CMD_CLOSE, CMD_NEW, CMD_OPEN, CMD_OPEN_RECOVERED, CMD_SAVE, CMD_SAVE_AS,
};
use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
use seamwright_cmd::control::{ControlHandle, control_channel};
use seamwright_cmd::recovery::{CrashedRun, RecoveryStore};
use seamwright_cmd::{
    Action, CommandDef, CommandError, CommandId, DocumentHandle, InterfaceSettings, Key, Keymap,
    Mod, OpenDocument, PanelId, PickKind, Platform, RegistryError, Session, ToolError, ToolId,
    ToolInput, ToolProgress,
};
use seamwright_doc::{KindId, ParamName, ParamType, ParamValues, QualifiedName, Value};
use seamwright_render::view3d::RenderThread;
use seamwright_sim::{ClothSolverDef, ClothSolverRegistry, SOLVER_PROCESSOR, SimControl};

use crate::button_row;
use crate::canvas::{
    CANVAS_FILE, CANVAS_TAG, CanvasRequest, CanvasSettings, CanvasShared, CanvasUiMod,
    interface_settings, status_text,
};
use crate::clipboard::SystemClipboard;
use crate::control::{Driver, Service, wake};
use crate::dock::{Dock, LAYOUTS_FILE, LayoutProblem};
use crate::frame_pacer::{FramePacer, cap_in_force, frame_interval};
use crate::gpu::{self, GpuHealth};
use crate::icons::install_fonts;
use crate::invoke::{
    PICK_POLL, ParamPrompt, PickInFlight, PromptAnswer, PromptEnv, add_save_extensions, start_pick,
};
use crate::menu::{MenuBar, open_recent_effect, use_layout_effect};
use crate::palette::{self, Palette, PaletteAction, PaletteAnswer, PaletteEntry};
use crate::panel_context::{PanelEffect, PanelEnv};
use crate::prefs::{PREFERENCES_FILE, PREFERENCES_TAG};
use crate::prefs_window::{PrefsAnswer, PrefsChange, PrefsWindow, RemoteView};
use crate::prof::UI;
use crate::recovery_ui::{
    AfterSave, DialogAnswer, PendingSave, RECENT_FILE, RECENT_TAG, RECOVERY_FOLDER, RecentFiles,
    RecoveryDialog, SESSION_FILE, SESSION_TAG, SessionList, recent_from_json, recent_to_json,
    resolve_all, session_from_json, session_to_json, show_dialog,
};
use crate::scene_ui_mod::SceneUiMod;
use crate::settings_file::{SETTINGS_VERSION, SettingsFile, SettingsLoad};
use crate::shell_mod::{
    CMD_COMMAND_PALETTE, CMD_SAVE_LAYOUT, ShellBus, ShellRequest, assemble_registry,
};
use crate::shell_ui_mod::ShellUiMod;
use crate::shortcuts::{plain, press_of, take_escape_claim};
use crate::slots::SlotState;
use crate::status::file_title;
use crate::tool_bar::ToolBar;
use crate::unit_overrides::UnitOverrides;
use crate::units::DisplayUnits;
use crate::view3d::{View3dShared, View3dUiMod};
use crate::{
    AppDirs, DirsError, FileDialogs, KeymapOverrides, KindDetails, Preferences, StringTable,
    Strings, StringsError, Text, ThemeChoice, UiMod, UiRegistry, UiRegistryError, builtin_tables,
    labels, prefs, status, theme,
};

#[cfg(test)]
mod tests;

/// The width and height a new window opens with, in logical pixels.
const WINDOW_SIZE: [f32; 2] = [1280.0, 800.0];

/// The time between two autosaves, unless the configuration sets another.
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(120);

/// How long the status bar says a program called after its last call, in seconds of wall time.
const CALLER_SHOWN: Duration = Duration::from_secs(30);

/// The remote server and what the preferences page shows about it.
struct Remote {
    /// The server that carries calls from other programs.
    server: Box<dyn RemoteServer>,
    /// The address the server listens on, while it runs.
    address: Option<SocketAddr>,
    /// Why the last start failed, until a start succeeds.
    error: Option<RemoteServerError>,
}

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
    /// A mod's engine or cloth solver registration was refused.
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
/// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
    /// The time between two autosaves.
    autosave_interval: Duration,
    /// The server that carries calls from other programs, when the program has one.
    remote_server: Option<Box<dyn RemoteServer>>,
    /// The cloth solvers added after the built-in ones, in the order added.
    cloth_solvers: Vec<ClothSolverDef>,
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
            autosave_interval: AUTOSAVE_INTERVAL,
            remote_server: None,
            cloth_solvers: Vec::new(),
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
    /// let dirs = AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path());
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
    /// let dirs = AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path());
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
    /// use std::path::Path;
    ///
    /// use seamwright_ui::{AppDirs, FileDialogs, PendingPick, ShellApp, ShellConfig};
    ///
    /// struct Declining;
    ///
    /// impl FileDialogs for Declining {
    ///     fn pick_open(&self, _title: &str, _extensions: &[String]) -> PendingPick {
    ///         PendingPick::answered(None)
    ///     }
    ///
    ///     fn pick_save(
    ///         &self,
    ///         _title: &str,
    ///         _extensions: &[String],
    ///         _suggested_name: &str,
    ///     ) -> PendingPick {
    ///         PendingPick::answered(None)
    ///     }
    /// }
    ///
    /// let dirs = AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path());
    /// let config = ShellConfig::new(dirs).with_file_dialogs(Box::new(Declining));
    /// assert!(ShellApp::new(config).is_ok());
    /// ```
    #[must_use]
    pub fn with_file_dialogs(mut self, dialogs: Box<dyn FileDialogs>) -> ShellConfig {
        self.file_dialogs = Some(dialogs);
        self
    }

    /// Gives the program a server for remote control. The preferences window then has a
    /// remote-control page, and the server runs while the user has remote control on.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::path::Path;
    /// use std::time::Instant;
    ///
    /// use seamwright_cmd::control::ControlHandle;
    /// use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// struct Idle;
    ///
    /// impl RemoteServer for Idle {
    ///     fn new_key(&self) -> Result<String, RemoteServerError> {
    ///         Ok("key".to_owned())
    ///     }
    ///
    ///     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
    ///         Ok("127.0.0.1:4000".parse().unwrap())
    ///     }
    ///
    ///     fn stop(&mut self) {}
    ///
    ///     fn last_call(&self) -> Option<Instant> {
    ///         None
    ///     }
    /// }
    ///
    /// let dirs = AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path());
    /// let config = ShellConfig::new(dirs).with_remote_server(Box::new(Idle));
    /// assert!(ShellApp::new(config).is_ok());
    /// ```
    #[must_use]
    pub fn with_remote_server(mut self, server: Box<dyn RemoteServer>) -> ShellConfig {
        self.remote_server = Some(server);
        self
    }

    /// Adds a cloth solver. It registers after the built-in solvers and those added before it;
    /// [`ShellApp::new`] refuses an id that is already registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use std::sync::Arc;
    ///
    /// use seamwright_doc::QualifiedName;
    /// use seamwright_sim::{ClothSolverDef, MachineTest, Solver};
    /// use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
    ///
    /// let added = ClothSolverDef {
    ///     id: QualifiedName::parse("geo.solver").unwrap(),
    ///     label: "Added".to_owned(),
    ///     test: Arc::new(|| MachineTest::Usable),
    ///     prefer_from: |_| None,
    ///     start: Arc::new(|scene, settings| Box::new(Solver::with_settings(scene, settings))),
    /// };
    /// let dirs = AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path());
    /// assert!(ShellApp::new(ShellConfig::new(dirs).with_cloth_solver(added)).is_ok());
    /// ```
    #[must_use]
    pub fn with_cloth_solver(mut self, def: ClothSolverDef) -> ShellConfig {
        self.cloth_solvers.push(def);
        self
    }

    /// Sets the time between two autosaves.
    #[cfg(test)]
    pub(crate) fn with_autosave_interval(mut self, interval: Duration) -> ShellConfig {
        self.autosave_interval = interval;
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
/// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
    /// The active member of each tool slot.
    slots: SlotState,
    /// Where the shell's own commands post what they ask of the window.
    bus: ShellBus,
    /// What the canvas commands, the canvas views and the shell share.
    canvas: CanvasShared,
    /// What the 3D view reported in its last frame.
    view3d: View3dShared,
    /// The cloth runs of the open documents.
    sim: SimControl,
    /// The sending side of the control channel, given to the remote server when it starts.
    control: ControlHandle,
    /// The remote server, when the program has one.
    remote: Option<Remote>,
    /// Carries out the control requests that simulate input and read the controls.
    driver: Driver,
    /// Carries out the control requests that read and change the project.
    service: Service,
    /// The file the canvas settings are saved to. It stays untouched when it could not be read.
    canvas_file: SettingsFile,
    /// The panel each show-or-hide command belongs to.
    toggles: BTreeMap<CommandId, PanelId>,
    /// The panes between the menu bar and the status bar, and their layouts.
    dock: Dock,
    /// The last thing the shell reported, shown in the status bar.
    status: Option<String>,
    /// A status line that has more to say, and what its tooltip says while that line is the one
    /// shown.
    status_detail: Option<(String, String)>,
    /// Which session clipboard change the system clipboard holds.
    clipboard: SystemClipboard,
    /// Whether the action now starting was started by a shortcut.
    shortcut_start: bool,
    /// Whether a text field had the keyboard focus at the end of the last frame. Escape takes
    /// the focus away before the frame's own code runs, so this is what tells that the press
    /// belonged to the field.
    text_was_focused: bool,
    /// Whether a widget that cancels its drag on Escape was being dragged at the end of the last
    /// frame; an Escape press then belongs to that drag and does not reach the running tool.
    escape_claimed: bool,
    /// The latest pointer position, in screen points, or `None` while the pointer is outside the
    /// window.
    pointer: Option<egui::Pos2>,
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
    /// The grid tool that the latest paste tool replaced, to start again when that paste ends.
    resume: Option<ToolId>,
    /// This run's slot of the recovery store, or `None` when the store could not be opened and
    /// after the run has ended.
    recovery: Option<RecoveryStore>,
    /// The open dialog that offers the documents crashed runs left, if any. The session is not
    /// restored while it is open.
    recovery_dialog: Option<RecoveryDialog>,
    /// The files that the documents the user recovered were saved in.
    recovered_originals: Vec<PathBuf>,
    /// The files opened or saved last.
    recent: RecentFiles,
    /// The file the recent files are saved to.
    recent_file: SettingsFile,
    /// The file the open documents are saved to.
    session_file: SettingsFile,
    /// The time between two autosaves.
    autosave_interval: Duration,
    /// The input-clock time of the next autosave, or `None` before the first frame.
    next_autosave: Option<f64>,
    /// Whether the last autosave failed, so that a run of failures reports once.
    autosave_failing: bool,
    /// Whether the dialog that asks what to do with unsaved documents on quitting is open.
    quit_dialog: bool,
    /// The documents this quit has saved. A saved document whose run goes on keeps a pending
    /// write, so the quit counts it as unsaved only until it is in this list.
    quit_saved: Vec<DocumentHandle>,
    /// The document the open close dialog asks about, if any.
    close_dialog: Option<DocumentHandle>,
    /// The save the shell waits on before it closes a document or goes on quitting.
    pending_save: Option<PendingSave>,
    /// The file picker a command waits on, if any. Only one is open at a time.
    picking: Option<PickInFlight>,
    /// Whether panels may draw on the GPU. Off until a window with a GPU turns it on.
    gpu: GpuHealth,
}

/// Draws the shared row of icon buttons of `placements` into `ui` and returns the actions of
/// the buttons clicked this frame.
fn show_toolbar(ui: &mut egui::Ui, env: PanelEnv<'_>, placements: &UiRegistry) -> Vec<Action> {
    let items: Vec<(Action, crate::Icon)> = placements
        .toolbar_items()
        .iter()
        .map(|(command, icon)| (Action::Command(command.clone()), *icon))
        .collect();
    button_row::show(ui, env, &items, placements)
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
    /// What the user decided in the recovery dialog.
    recovery: DialogAnswer,
    /// What the user decided in the quit dialog.
    quit: DialogAnswer,
    /// What the user decided in the close dialog.
    close: DialogAnswer,
}

impl ShellApp {
    /// Starts a shell from `config`.
    ///
    /// The engine registry holds the built-in mods, the shell's own mod and then the mods of
    /// the configuration. The preferences are read from the preferences file of the config
    /// folder: a missing file gives the defaults, and a file that cannot be used gives the
    /// defaults, stays as it is, and is named in the status bar. The recovery store of the data
    /// folder is opened: documents that a crashed run left are offered in a dialog, and the
    /// documents of the last session are opened once it is answered, or at once when nothing is
    /// offered. One empty document is open when none was restored.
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
    /// let app = ShellApp::new(config).unwrap();
    /// assert_eq!(app.preferences(), &Preferences::default());
    /// ```
    pub fn new(config: ShellConfig) -> Result<ShellApp, ShellError> {
        let mut tables = builtin_tables()?;
        tables.extend(config.tables);
        let mut strings = Strings::new(tables, "en")?;

        let bus = ShellBus::default();
        let canvas = CanvasShared::default();
        let view3d = View3dShared::default();
        let extra: Vec<&dyn Mod> = config.mods.iter().map(|a_mod| a_mod.as_ref()).collect();
        let mut solvers = ClothSolverRegistry::builtin();
        for def in config.cloth_solvers {
            solvers.register(def)?;
        }
        let sim = SimControl::with_solvers(solvers);
        let (control, queue) = control_channel();
        let (registry, toggles) = assemble_registry(&extra, &bus, &canvas, &view3d, &sim)?;
        let registry = Arc::new(registry);
        let mut ui_mods: Vec<Box<dyn UiMod>> = vec![
            Box::new(ShellUiMod),
            Box::new(CanvasUiMod::new(canvas.clone())),
            Box::new(View3dUiMod::new(
                view3d.clone(),
                canvas.clone(),
                sim.clone(),
            )),
            Box::new(SceneUiMod),
        ];
        ui_mods.extend(config.ui_mods);
        let ui_refs: Vec<&dyn UiMod> = ui_mods.iter().map(|a_mod| a_mod.as_ref()).collect();
        let ui_registry = UiRegistry::build_with_control(&registry, &ui_refs, control.clone())?;
        let mut session = Session::new(Arc::clone(&registry));

        let path = config.dirs.config.join(PREFERENCES_FILE);
        let mut file = SettingsFile::new(path, PREFERENCES_TAG, SETTINGS_VERSION);
        let (preferences, unusable) = match file.load(prefs::from_json) {
            SettingsLoad::Missing => (Preferences::default(), None),
            SettingsLoad::Loaded(preferences) => (preferences, None),
            SettingsLoad::Unusable { message } => (Preferences::default(), Some(message)),
        };
        strings.set_language(&preferences.language);
        preferences.keymap.apply(session.keymap_mut(), &registry);
        sim.set_mode(preferences.simulation_mode);
        sim.set_solver_choice(preferences.cloth_solver.clone());
        // What the lines about the files leave unsaid, for the tooltip of the status line.
        let mut tips = Vec::new();
        let status = unusable.map(|detail| {
            let line = Self::unusable_text(&strings, file.path());
            tips.push(detail);
            line
        });

        let mut canvas_file = SettingsFile::new(
            config.dirs.config.join(CANVAS_FILE),
            CANVAS_TAG,
            SETTINGS_VERSION,
        );
        let canvas_unusable = match canvas_file.load(CanvasSettings::from_json) {
            SettingsLoad::Loaded(settings) => {
                canvas.load_settings(settings);
                None
            }
            SettingsLoad::Missing => None,
            SettingsLoad::Unusable { message } => Some(message),
        };
        let canvas_unusable = canvas_unusable.map(|detail| {
            tips.push(detail);
            Self::unusable_text(&strings, canvas_file.path())
        });

        let layouts_path = config.dirs.config.join(LAYOUTS_FILE);
        let (dock, layout_messages) = Dock::load(layouts_path, &registry, &strings);

        let data = &config.dirs.data;
        let mut recent_file =
            SettingsFile::new(data.join(RECENT_FILE), RECENT_TAG, SETTINGS_VERSION);
        let (recent, recent_unusable) = match recent_file.load(recent_from_json) {
            SettingsLoad::Loaded(recent) => (recent, None),
            SettingsLoad::Missing => (RecentFiles::default(), None),
            SettingsLoad::Unusable { message } => (RecentFiles::default(), Some(message)),
        };
        if !dock.load_tip().is_empty() {
            tips.push(dock.load_tip().to_owned());
        }
        let recent_unusable = recent_unusable.map(|detail| {
            tips.push(detail);
            Self::unusable_text(&strings, recent_file.path())
        });
        let session_file =
            SettingsFile::new(data.join(SESSION_FILE), SESSION_TAG, SETTINGS_VERSION);
        let (recovery, crashed, recovery_off) =
            match RecoveryStore::open(&data.join(RECOVERY_FOLDER)) {
                Ok((store, crashed)) => (Some(store), crashed, None),
                Err(error) => {
                    let detail = error.to_string();
                    let args = [("detail", detail.as_str())];
                    let off = strings.format(Text::StatusRecoveryOff, &args);
                    (None, Vec::new(), Some(off))
                }
            };

        let status = status
            .into_iter()
            .chain(canvas_unusable)
            .chain(layout_messages)
            .chain(recent_unusable)
            .chain(recovery_off)
            .reduce(|all, next| all + " " + &next);
        let status_detail = status.clone().filter(|_| !tips.is_empty());
        let status_detail = status_detail.map(|line| (line, tips.join("\n")));
        let mut app = ShellApp {
            session,
            strings,
            preferences,
            preferences_file: file,
            applied_theme: None,
            ui_registry,
            slots: SlotState::default(),
            bus,
            canvas,
            view3d,
            sim,
            control,
            remote: config.remote_server.map(|server| Remote {
                server,
                address: None,
                error: None,
            }),
            driver: Driver::new(queue),
            service: Service::default(),
            canvas_file,
            toggles,
            dock,
            status,
            status_detail,
            close: false,
            file_dialogs: config.file_dialogs,
            prompt: None,
            palette: None,
            preferences_window: None,
            tool_bar: ToolBar::default(),
            resume: None,
            clipboard: SystemClipboard::default(),
            shortcut_start: false,
            text_was_focused: false,
            escape_claimed: false,
            pointer: None,
            recovery,
            recovery_dialog: (!crashed.is_empty()).then(|| RecoveryDialog::new(crashed)),
            recovered_originals: Vec::new(),
            recent,
            recent_file,
            session_file,
            autosave_interval: config.autosave_interval,
            next_autosave: None,
            autosave_failing: false,
            quit_dialog: false,
            quit_saved: Vec::new(),
            close_dialog: None,
            pending_save: None,
            picking: None,
            gpu: GpuHealth::unavailable(),
        };
        app.start_remote_at_launch();
        if app.recovery_dialog.is_none() {
            app.restore_session();
        }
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
    /// let mut app = ShellApp::new(config).unwrap();
    /// let ctx = egui::Context::default();
    /// let output = ctx.run_ui(egui::RawInput::default(), |ui| app.frame(ui));
    /// assert!(!output.shapes.is_empty());
    /// output.drop_without_applying_deltas();
    /// assert!(!app.should_close());
    /// ```
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        seamwright_prof::scope!(UI, "interface");
        let dialog_was_open = self.dialog_open();
        self.read_close_request(ui.ctx());
        let ctx = ui.ctx();
        let layer = ui.layer_id();
        self.pointer = ctx
            .input(|input| input.pointer.latest_pos())
            .filter(|at| ctx.layer_id_at(*at) == Some(layer));
        self.sync_theme(ui.ctx());
        // Runs before any command of this frame so that a command sees the run as the last
        // frame's edits left it; a command's own pending edit stops the worker first.
        {
            seamwright_prof::scope!(UI, "sim.sync");
            self.sim
                .sync(&mut self.session, self.preferences.resume_simulation);
        }
        self.report_fallback();
        {
            seamwright_prof::scope!(UI, "control");
            self.serve_control(ui.ctx());
        }
        {
            seamwright_prof::scope!(UI, "shortcuts");
            self.dispatch_shortcuts(ui.ctx());
        }
        let mut effects = Vec::new();
        let drawn = {
            seamwright_prof::scope!(UI, "draw");
            self.draw(ui, &mut effects)
        };
        {
            seamwright_prof::scope!(UI, "answers");
            self.answer_prompt(drawn.prompt);
            self.answer_palette(drawn.palette);
            self.answer_preferences(drawn.preferences, ui.ctx());
            self.answer_recovery(drawn.recovery);
            self.answer_quit(drawn.quit);
            self.answer_close(drawn.close);
        }
        if !drawn.chosen.is_empty() {
            ui.ctx().request_repaint();
        }
        {
            seamwright_prof::scope!(UI, "actions");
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
            self.keep_simulation_mode_preference();
        }
        if self.dock.frame_pending() {
            ui.ctx().request_repaint();
        }
        {
            seamwright_prof::scope!(UI, "settle");
            self.settle_canvas(ui.ctx());
            if self.poll_pick() {
                ui.ctx().request_repaint_after(PICK_POLL);
            }
            self.settle_save();
        }
        if self.dialog_open() && !dialog_was_open {
            ui.ctx().request_repaint();
        }
        {
            seamwright_prof::scope!(UI, "clipboard");
            self.clipboard.publish(&self.session, ui.ctx());
            self.clipboard.request(ui.ctx());
        }
        {
            seamwright_prof::scope!(UI, "autosave");
            self.autosave_tick(ui.ctx());
        }
        self.text_was_focused = ui.ctx().text_edit_focused();
        self.escape_claimed = take_escape_claim(ui.ctx());
    }

    /// Puts the reason of the active document's run into the status bar when its solver has
    /// fallen back to the processor's; the run control gives each reason once. A `detail` argument
    /// of the reason is the line's tooltip.
    fn report_fallback(&mut self) {
        let Some(active) = self.session.active() else {
            return;
        };
        let Some(reason) = self.sim.take_fallback(active) else {
            return;
        };
        let units = &self.preferences.units;
        let detail = ParamName::new("detail").expect("detail is a parameter name");
        let detail = reason.args().get(&detail);
        let detail = detail.map(|value| self.strings.argument(value, units));
        let reason = self
            .strings
            .message(self.session.registry(), &reason, units);
        let processor = QualifiedName::parse(SOLVER_PROCESSOR)
            .expect("the processor solver's id is a qualified name");
        let solver = self.solver_name(&processor);
        let args = [("reason", reason.as_str()), ("solver", solver.as_str())];
        let line = self.strings.format(Text::StatusClothSolverFallback, &args);
        self.status_detail = detail.map(|detail| (line.clone(), detail));
        self.status = Some(line);
    }

    /// The name of the cloth solver `id`, or the id itself when no solver has it.
    fn solver_name(&self, id: &QualifiedName) -> String {
        let solvers = self.sim.solvers();
        solvers.solvers().find(|def| def.id == *id).map_or_else(
            || id.to_string(),
            |def| self.strings.cloth_solver_label(def).to_owned(),
        )
    }

    /// The status bar's naming of the solver that steps the active document's cloth, or `None`
    /// while no run steps it.
    fn solver_status(&self) -> Option<String> {
        let snapshot = self.sim.snapshot(self.session.active()?)?;
        let solver = self.solver_name(&snapshot.solver);
        Some(
            self.strings
                .format(Text::StatusClothSolver, &[("solver", &solver)]),
        )
    }

    /// Records the run control's mode in the preferences and saves the preferences file when a
    /// command changed it.
    fn keep_simulation_mode_preference(&mut self) {
        let mode = self.sim.mode();
        if mode == self.preferences.simulation_mode {
            return;
        }
        self.preferences.simulation_mode = mode;
        if let Err(error) = self
            .preferences_file
            .save(prefs::to_json(&self.preferences))
        {
            tracing::warn!(%error, "the preferences could not be saved");
        }
    }

    /// Writes the canvas settings when a command changed them, and asks for a frame when a
    /// canvas command waits for the canvas to apply it.
    fn settle_canvas(&self, ctx: &egui::Context) {
        if let Some(settings) = self.canvas.take_changed_settings()
            && let Err(error) = self.canvas_file.save(settings.to_json())
        {
            tracing::warn!(%error, "the canvas settings could not be saved");
        }
        if self.canvas.has_requests() {
            ctx.request_repaint();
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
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
    /// let config = ShellConfig::new(AppDirs::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").as_path()));
    /// let app = ShellApp::new(config).unwrap();
    /// assert!(!app.should_close());
    /// ```
    pub fn should_close(&self) -> bool {
        self.close
    }

    /// The sending side of the control channel.
    #[cfg(test)]
    pub(crate) fn control(&self) -> ControlHandle {
        self.control.clone()
    }

    /// Takes the control calls that arrived and carries out the ones that simulate input or read
    /// the controls. It runs while the frame is drawn, after the frame's input was read, so the
    /// events a step submits here are applied at the start of the next frame.
    pub(crate) fn serve_control(&mut self, ctx: &egui::Context) {
        self.driver.serve(
            ctx,
            &self.strings,
            self.service.busy(),
            self.view3d.scene_ready(),
        );
        let ready = self.driver.take_app_calls(self.clipboard.is_waiting());
        let mut service = std::mem::take(&mut self.service);
        service.serve(ctx, self, ready);
        self.service = service;
    }

    /// Whether a control call is in progress, or a button or key one of them pressed is held.
    fn control_busy(&self) -> bool {
        self.driver.busy() || self.service.busy()
    }

    /// Keeps the window drawing while a control call waits, which a hidden window does only
    /// when asked each time, and lets a send from another thread wake it.
    fn keep_control_awake(&mut self, ctx: &egui::Context) {
        self.driver.attach(ctx);
        if self.control_busy() {
            wake(ctx);
        }
    }

    /// The most frames a second the window draws now.
    pub(crate) fn frame_rate_cap(&self, ctx: &egui::Context) -> u32 {
        // A program that drives the window does so without giving it the focus, and its calls take
        // one or more frames each.
        let in_background = !ctx.input(|input| input.focused) && !self.control_busy();
        cap_in_force(self.preferences.frame_rate_cap, in_background)
    }

    /// The session, for changes a control call or a test makes directly.
    pub(crate) fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The length units the user shows values in.
    pub(crate) fn units(&self) -> &DisplayUnits {
        &self.preferences.units
    }

    /// The panes between the menu bar and the status bar.
    pub(crate) fn dock(&self) -> &Dock {
        &self.dock
    }

    /// Whether running `command` must first read the system clipboard, as a person's start of it
    /// does.
    pub(crate) fn reads_system_clipboard(&self, command: &CommandId) -> bool {
        let registry = self.session.registry();
        registry
            .command(command)
            .is_some_and(|def| self.clipboard.must_read(def))
    }

    /// The tool named `tool` when turning it on must first read the system clipboard, as a
    /// person's start of it does; a name that is no tool, or a tool that reads nothing, gives
    /// `None`.
    pub(crate) fn tool_reading_system_clipboard(&self, tool: &str) -> Option<ToolId> {
        let registry = self.session.registry();
        let id = ToolId::parse(tool).ok()?;
        let command = registry.command(&registry.tool(&id)?.command)?;
        self.clipboard.must_read(command).then_some(id)
    }

    /// Asks the toolkit for the system clipboard's text on behalf of a control call that runs
    /// `action`, as a person's start of it does. The call takes the text from the frame's input
    /// itself (`take_pasted`), so the shell does not start the action. A frame in which a text
    /// field, a prompt, the palette or a dialog takes the keys leaves the request in place.
    pub(crate) fn wait_for_paste(&mut self, action: Action) {
        self.clipboard.wait_for_control(action);
    }

    /// Whether the toolkit has not yet answered the request `wait_for_paste` made.
    pub(crate) fn is_waiting_for_paste(&self) -> bool {
        self.clipboard.is_waiting()
    }

    /// Ends the wait for the system clipboard's text with `text`, which arrived as a paste event.
    /// A pattern fragment becomes the session clipboard; any other text changes nothing, shows the
    /// not-a-pattern message in the status bar as a person's paste does, and is returned as the
    /// error.
    pub(crate) fn take_pasted(&mut self, text: &str) -> Result<(), String> {
        self.clipboard.take_waiting();
        if self.clipboard.accept(&mut self.session, text) {
            return Ok(());
        }
        let shown = self.not_pattern_text();
        self.status = Some(shown.clone());
        Err(shown)
    }

    /// The message a paste of text that is no pattern fragment gives.
    pub(crate) fn not_pattern_text(&self) -> String {
        self.strings
            .text(Text::StatusClipboardNotPattern)
            .to_owned()
    }

    /// Takes the shell's last report, leaving none.
    pub(crate) fn take_status(&mut self) -> Option<String> {
        self.status.take()
    }

    /// The title of the recovery, quit or close dialog, the parameter prompt or the command
    /// palette that is open, or `None` when none is. The prompt is titled with the name of its
    /// command and the palette, which has no title bar, with the name of the command that opens it.
    pub(crate) fn dialog_title(&self) -> Option<String> {
        let strings = &self.strings;
        if self.recovery_dialog.is_some() {
            return Some(strings.text(Text::RecoveryTitle).to_owned());
        }
        if self.quit_dialog {
            return Some(strings.text(Text::QuitTitle).to_owned());
        }
        if let Some(handle) = self.close_dialog {
            let path = self.session.document(handle).and_then(|open| open.path());
            let name = file_title(strings, path);
            return Some(strings.format(Text::CloseTitle, &[("title", name.as_str())]));
        }
        if let Some(prompt) = &self.prompt {
            return Some(prompt.title().to_owned());
        }
        self.palette.as_ref()?;
        let palette = CommandId::parse(CMD_COMMAND_PALETTE)
            .expect("the id constants of the shell are qualified names");
        Some(self.command_name(&palette))
    }

    /// Whether the quit command would open the dialog that asks about unsaved work.
    pub(crate) fn quit_asks(&self) -> bool {
        self.session
            .documents()
            .any(|(handle, open)| self.unsaved_for_quit(handle, open))
    }

    /// Makes `options` the options the tool bar shows for `tool`, and forgets the values typed
    /// for the running tool's picks.
    pub(crate) fn remember_tool_options(&mut self, tool: &ToolId, options: ParamValues) {
        self.tool_bar.set_options(tool, options);
    }

    /// The user's preferences, for changes a test makes directly.
    #[cfg(test)]
    pub(crate) fn preferences_mut(&mut self) -> &mut Preferences {
        &mut self.preferences
    }

    /// The last thing the shell reported, or `None` when it has reported nothing.
    pub(crate) fn status_message(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Takes a request to close the window as the quit command, unless the close dialog is
    /// open or a save is waiting on its prompt; that dialog or prompt stays as the only
    /// modal. The request itself is always cancelled, so the window closes only once the
    /// shell says it may.
    fn read_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|input| input.viewport().close_requested());
        if requested && !self.close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            let answering = self.close_dialog.is_some() || self.pending_save.is_some();
            if !answering {
                self.handle(&ShellRequest::Quit);
            }
        }
    }

    /// What every pane reads in one frame, from the parts of the shell it comes from.
    /// `action_begun` is what `action_begun` reports.
    /// `keys_blocked` is what `shortcuts_blocked` reports, or a text field having had the focus at the
    /// end of the last frame.
    fn env_of<'a>(
        session: &'a Session,
        strings: &'a Strings,
        preferences: &'a Preferences,
        toggles: &'a BTreeMap<CommandId, PanelId>,
        gpu: &GpuHealth,
        frame: (
            &'a UnitOverrides,
            &'a InterfaceSettings,
            &'a SlotState,
            &'a BTreeMap<KindId, KindDetails>,
        ),
        (keys_blocked, action_begun): (bool, bool),
    ) -> PanelEnv<'a> {
        PanelEnv {
            session,
            strings,
            units: &preferences.units,
            overrides: frame.0,
            navigation: &preferences.navigation,
            toggles,
            platform: session.keymap().platform(),
            gpu_available: gpu.is_available(),
            keys_blocked,
            action_begun,
            interface: frame.1,
            slots: frame.2,
            kind_details: frame.3,
        }
    }

    /// Draws the window into `ui`. Returns the actions of the menu entries clicked and what the
    /// user decided in the parameter prompt and the command palette, and adds what the document
    /// view asked for to `effects`.
    fn draw(&mut self, ui: &mut egui::Ui, effects: &mut Vec<PanelEffect>) -> Drawn {
        // The dock is borrowed mutably to draw, so the panes read a copy of its overrides.
        let overrides = self.dock.unit_overrides().clone();
        let interface = self.interface_settings();
        let action_begun = self.action_begun();
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
            &self.gpu,
            (
                &overrides,
                &interface,
                &self.slots,
                self.ui_registry.details_by_kind(),
            ),
            (
                self.shortcuts_blocked(ui.ctx()) || self.text_was_focused,
                action_begun,
            ),
        );
        let layouts = self.dock.names();
        let visible = self.dock.visible_panels();
        let bar = MenuBar {
            env,
            placements: &self.ui_registry,
            layouts: &layouts,
            recent: self.recent.paths(),
            visible: &visible,
        };
        let mut chosen = {
            seamwright_prof::scope!(UI, "menu_bar");
            let top = egui::Panel::top("menu_bar");
            top.show(ui, |ui| bar.show(ui, effects)).inner
        };
        {
            seamwright_prof::scope!(UI, "toolbar");
            let toolbar = egui::Panel::top("toolbar");
            let buttons = toolbar.show(ui, |ui| show_toolbar(ui, env, &self.ui_registry));
            chosen.extend(buttons.inner);
        }
        if self.session.active_tool().is_some() {
            seamwright_prof::scope!(UI, "tool_options");
            let tools = egui::Panel::top("tool_bar");
            tools.show(ui, |ui| self.tool_bar.show_options(ui, env, effects));
        }
        let solver_text = self.solver_status();
        let message = self.status.as_deref().map(|line| {
            let detail = self.status_detail.as_ref();
            let detail = detail.filter(|(of, _)| of == line);
            (line, detail.map(|(_, detail)| detail.as_str()))
        });
        let canvas_text = status_text(env.strings, env.units, &self.canvas);
        let remote_text = Self::remote_status(self.remote.as_ref(), env.strings, ui.ctx());
        let hidden_handles = self.view3d.hidden_handles(ui.ctx().cumulative_pass_nr());
        let view3d_text = hidden_handles.map(|line| {
            let tip = line.tip().map(|tip| env.strings.text(tip));
            (env.strings.text(line.text()), tip)
        });
        {
            seamwright_prof::scope!(UI, "status_bar");
            let refused = self
                .canvas
                .status()
                .and_then(|status| status.refused)
                .map(|message| {
                    env.strings
                        .message(env.session.registry(), &message, env.units)
                });
            egui::Panel::bottom("status_bar").show(ui, |ui| {
                let prompt = |ui: &mut egui::Ui| {
                    self.tool_bar
                        .show_prompt(ui, env, refused.as_deref(), effects)
                };
                let texts = (
                    canvas_text.as_deref(),
                    view3d_text,
                    remote_text.as_deref(),
                    solver_text.as_deref(),
                );
                status::show(ui, env.strings, env.session, message, texts, prompt);
            });
        }
        {
            seamwright_prof::scope!(UI, "dock");
            egui::CentralPanel::default().show(ui, |ui| {
                self.dock.ui(ui, env, &self.ui_registry, effects);
            });
        }
        seamwright_prof::scope!(UI, "dialogs");
        let prompt = match self.prompt.as_mut() {
            Some(prompt) => {
                let prompt_env = PromptEnv {
                    strings: env.strings,
                    units: env.units,
                    overrides: env.overrides,
                    dialogs: self.file_dialogs.as_deref(),
                    session: env.session,
                };
                prompt.show(ui.ctx(), &prompt_env, effects)
            }
            None => PromptAnswer::Open,
        };
        let palette = match self.palette.as_mut() {
            Some(palette) => {
                let entries = palette::entries(env, &layouts, self.recent.paths());
                palette.show(ui.ctx(), &entries, env.strings)
            }
            None => PaletteAnswer::Open,
        };
        let dialog_open = self.dialog_open();
        let on_top = self.prompt.is_none() && self.palette.is_none() && !dialog_open;
        let preferences = match self.preferences_window.as_mut() {
            Some(window) => {
                let remote = self.remote.as_ref().map(|remote| RemoteView {
                    preferences: &self.preferences.remote,
                    address: remote.address,
                    error: remote.error.as_ref(),
                });
                let solvers = self.sim.solvers();
                window.show(ui.ctx(), env, &self.preferences, &solvers, remote, on_top)
            }
            None => PrefsAnswer::default(),
        };
        let strings = env.strings;
        let recovery = match &self.recovery_dialog {
            Some(dialog) => dialog.show(ui.ctx(), strings),
            None => DialogAnswer::Open,
        };
        let quit = if self.quit_dialog {
            let buttons = [Text::QuitSaveAll, Text::QuitDiscard, Text::PromptCancel];
            let buttons = buttons.map(|text| strings.text(text));
            let title = strings.text(Text::QuitTitle);
            show_dialog(ui.ctx(), "quit_dialog", title, &[], buttons, "")
        } else {
            DialogAnswer::Open
        };
        let close = match self.close_dialog {
            Some(handle) => {
                let path = env.session.document(handle).and_then(|open| open.path());
                let name = file_title(strings, path);
                let title = strings.format(Text::CloseTitle, &[("title", name.as_str())]);
                let buttons = [Text::CloseSave, Text::CloseDiscard, Text::PromptCancel];
                let buttons = buttons.map(|text| strings.text(text));
                show_dialog(ui.ctx(), "close_dialog", &title, &[], buttons, "")
            }
            None => DialogAnswer::Open,
        };
        Drawn {
            chosen,
            prompt,
            palette,
            preferences,
            recovery,
            quit,
            close,
        }
    }

    /// Whether the recovery, quit or close dialog is open.
    fn dialog_open(&self) -> bool {
        self.recovery_dialog.is_some() || self.quit_dialog || self.close_dialog.is_some()
    }

    /// Installs the icon font on the first frame, and puts the theme of the preferences into
    /// effect when it is not in effect yet.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let theme = self.preferences.theme;
        if self.applied_theme.is_none() {
            install_fonts(ctx);
        }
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
            self.change_preference(change, ctx);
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
    fn change_preference(&mut self, change: PrefsChange, ctx: &egui::Context) {
        match change {
            PrefsChange::Theme(theme) => self.preferences.theme = theme,
            PrefsChange::FrameRateCap(cap) => self.preferences.frame_rate_cap = cap,
            PrefsChange::Language(code) => {
                if self.strings.set_language(&code) {
                    self.preferences.language = code;
                }
            }
            PrefsChange::Length(unit) => self.preferences.units.length = unit,
            PrefsChange::Angle(unit) => self.preferences.units.angle = unit,
            PrefsChange::Navigation(map) => self.preferences.navigation = map,
            PrefsChange::ResumeSimulation(resume) => self.preferences.resume_simulation = resume,
            PrefsChange::ClothSolver(choice) => {
                self.sim.set_solver_choice(choice.clone());
                self.preferences.cloth_solver = choice;
            }
            PrefsChange::RemoteOn(true) => self.start_remote(),
            PrefsChange::RemoteOn(false) => self.stop_remote(ctx),
            PrefsChange::RemoteKeepOn(keep_on) => self.preferences.remote.keep_on = keep_on,
            PrefsChange::CopyKey => {
                if let Some(key) = &self.preferences.remote.key {
                    ctx.copy_text(key.clone());
                }
            }
            PrefsChange::RenewKey => self.renew_remote_key(ctx),
            PrefsChange::Bind { chord, action } => {
                self.session.keymap_mut().bind(chord, action);
                self.record_keymap();
            }
            PrefsChange::Unbind { chord, action } => {
                self.session.keymap_mut().unbind(&chord, &action);
                self.record_keymap();
            }
            PrefsChange::ResetKeymap => {
                *self.session.keymap_mut() = self.default_keymap();
                self.record_keymap();
            }
        }
    }

    /// Starts the remote server at launch when the user chose to keep it on, and otherwise leaves
    /// remote control off.
    fn start_remote_at_launch(&mut self) {
        let keep = self.preferences.remote.on && self.preferences.remote.keep_on;
        self.preferences.remote.on = false;
        if keep {
            self.start_remote();
        }
    }

    /// Turns remote control on: makes the access key when there is none, then starts the server
    /// with it. A failure leaves remote control off and the reason on the preferences page.
    fn start_remote(&mut self) {
        let Some(remote) = self.remote.as_mut() else {
            return;
        };
        let remote_prefs = &mut self.preferences.remote;
        remote_prefs.on = false;
        let key = match &remote_prefs.key {
            Some(key) => key.clone(),
            None => match remote.server.new_key() {
                Ok(key) => {
                    remote_prefs.key = Some(key.clone());
                    key
                }
                Err(error) => {
                    remote.error = Some(error);
                    return;
                }
            },
        };
        match remote.server.start(&key, self.control.clone()) {
            Ok(address) => {
                remote.address = Some(address);
                remote.error = None;
                remote_prefs.on = true;
            }
            Err(error) => {
                remote.address = None;
                remote.error = Some(error);
            }
        }
    }

    /// Turns remote control off: stops the server, and ends every run command, set tool, select,
    /// mouse and key call that is queued or running, releasing what callers hold. A command that
    /// has run stays done. A step of a call that was already handed to the toolkit still lands in
    /// the next frame, and what it pressed is released after it.
    fn stop_remote(&mut self, ctx: &egui::Context) {
        let Some(remote) = self.remote.as_mut() else {
            return;
        };
        remote.server.stop();
        remote.address = None;
        self.preferences.remote.on = false;
        self.driver.end_input_calls(ctx, &self.strings);
    }

    /// Replaces the access key. While remote control is on, the server restarts with the new key,
    /// so the old key stops working at once.
    fn renew_remote_key(&mut self, ctx: &egui::Context) {
        let Some(remote) = self.remote.as_mut() else {
            return;
        };
        match remote.server.new_key() {
            Ok(key) => self.preferences.remote.key = Some(key),
            Err(error) => {
                remote.error = Some(error);
                return;
            }
        }
        if self.preferences.remote.on {
            self.stop_remote(ctx);
            self.start_remote();
        }
    }

    /// The status bar text for remote control: its address while the server runs, with a note that
    /// a program called when the last call is less than `CALLER_SHOWN` old. Asks for a repaint for
    /// when the note ends.
    fn remote_status(
        remote: Option<&Remote>,
        strings: &Strings,
        ctx: &egui::Context,
    ) -> Option<String> {
        let remote = remote?;
        let address = remote.address?.to_string();
        let args = [("address", address.as_str())];
        let age = remote.server.last_call().map(|at| at.elapsed());
        match age.filter(|age| *age < CALLER_SHOWN) {
            Some(age) => {
                ctx.request_repaint_after(CALLER_SHOWN - age);
                Some(strings.format(Text::StatusRemoteCaller, &args))
            }
            None => Some(strings.format(Text::StatusRemoteOn, &args)),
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
    pub(crate) fn command_name(&self, command: &CommandId) -> String {
        let registry = self.session.registry();
        labels::command_name(&self.strings, registry, &self.toggles, command)
    }

    /// The tooltip of the command `def` as menus show it, empty for none.
    pub(crate) fn command_tip(&self, def: &CommandDef) -> String {
        let registry = self.session.registry();
        labels::command_tip(&self.strings, registry, &self.toggles, def).to_owned()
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

    /// Runs `command` with `params`, and reports a failure in the status bar. A failure to open
    /// a recent file that is gone drops the file from the recent files and says so instead.
    fn run_command(
        &mut self,
        command: &CommandId,
        params: &ParamValues,
        gesture: Option<seamwright_doc::GestureId>,
    ) {
        if let Err(error) = self.run_noting_recent(command, params, gesture)
            && !self.drop_missing_recent(command, &error)
        {
            self.report_command_failure(command, &error);
        }
    }

    /// Runs `command` with `params`. When the command opens or saves a file and succeeds, the
    /// file is noted as a recent file. A successful save, save-as or close rewrites the recovery
    /// copies at once: a copy written before the save is older than the file, and a crash before
    /// the next timer would otherwise offer it in place of the saved file.
    pub(crate) fn run_noting_recent(
        &mut self,
        command: &CommandId,
        params: &ParamValues,
        gesture: Option<seamwright_doc::GestureId>,
    ) -> Result<(), CommandError> {
        self.session.run(command, params, gesture)?;
        self.slots
            .ran(&Action::Command(command.clone()), &self.ui_registry);
        let name = command.to_string();
        if [CMD_OPEN, CMD_SAVE, CMD_SAVE_AS].contains(&name.as_str()) {
            let path = self.session.active_document().and_then(|open| open.path());
            if let Some(path) = path.map(Path::to_path_buf) {
                self.recent.add(path);
                self.save_recent();
            }
        }
        if [CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE].contains(&name.as_str()) {
            // The user has not seen a failure of this write, so the latch of an earlier failure
            // must not silence it.
            self.autosave_failing = false;
            self.write_copies();
        }
        Ok(())
    }

    /// Takes the file of a failed open out of the recent files when it is listed there, and says
    /// so in the status bar. Returns whether it did.
    fn drop_missing_recent(&mut self, command: &CommandId, error: &CommandError) -> bool {
        let CommandError::Io { path, .. } = error else {
            return false;
        };
        if command.to_string() != CMD_OPEN || !self.recent.paths().contains(path) {
            return false;
        }
        self.recent.remove(path);
        self.save_recent();
        let shown = path.display().to_string();
        let args = [("path", shown.as_str())];
        self.status = Some(self.strings.format(Text::StatusRecentMissing, &args));
        true
    }

    /// Writes the recent files to their file.
    fn save_recent(&self) {
        if let Err(error) = self.recent_file.save(recent_to_json(&self.recent)) {
            tracing::warn!(%error, "the recent files could not be saved");
        }
    }

    /// Starts `action` as `start` does, for a paste event whose text was just read from the
    /// system clipboard, so a command that reads the system clipboard runs at once.
    fn start_after_paste(&mut self, action: &Action) {
        self.clipboard.set_checked(true);
        self.start(action);
        self.clipboard.set_checked(false);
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
    /// An unknown or disabled command is reported as not available. A command with a prompt
    /// function (`CommandDef::prompt`) leaves the decision to it: no layout runs the command with
    /// its defaults, and a layout opens a prompt with only the fields and choices it lists.
    /// Otherwise the parameters that lack a default are the missing ones. With none missing and no
    /// suggestion function the command runs; a command with a suggestion function always asks,
    /// since the suggestion is offered in the prompt. When the only one is a
    /// file path and the program has file pickers, a picker opens without blocking the window and
    /// its answer, when it comes, is the path; cancelling it runs nothing. Otherwise a prompt asks
    /// for the missing values.
    pub(crate) fn invoke(&mut self, command: &CommandId) {
        let registry = self.session.registry();
        let Some(def) = registry
            .command(command)
            .filter(|_| self.session.is_enabled(command))
        else {
            let name = self.command_name(command);
            self.status = Some(self.unavailable_text(command, &name));
            return;
        };
        if self.clipboard.must_read(def) {
            let held = Action::Command(command.clone());
            self.clipboard.wait_for(held, self.shortcut_start);
            return;
        }
        if let Some(decide) = def.prompt {
            match decide(&self.session) {
                Some(layout) => {
                    let title = self.command_name(command);
                    let mut prompt = ParamPrompt::laid_out(def, title, &layout);
                    self.apply_start(def, &mut prompt);
                    self.prompt = Some(prompt);
                }
                None => self.run_invoked(command, &ParamValues::new()),
            }
            return;
        }
        let missing: Vec<_> = def
            .params
            .defs()
            .iter()
            .filter(|param| param.default.is_none())
            .collect();
        if missing.is_empty() && def.suggest.is_none() {
            self.run_invoked(command, &ParamValues::new());
            return;
        }
        let title = self.command_name(command);
        if let [only] = missing.as_slice()
            && matches!(only.ty, ParamType::FilePath { .. })
            && let Some(dialogs) = &self.file_dialogs
        {
            if self.picking.is_some() {
                self.status = Some(self.strings.text(Text::StatusPickerOpen).to_owned());
                return;
            }
            let pick = start_pick(
                dialogs.as_ref(),
                &title,
                &only.ty,
                &self.strings,
                &self.session,
            );
            self.picking = pick.map(|pick| PickInFlight {
                pick,
                command: command.clone(),
                param: only.name.clone(),
                document: self.session.active(),
            });
            self.poll_pick();
            return;
        }
        let mut prompt = ParamPrompt::new(def, title);
        self.apply_start(def, &mut prompt);
        self.prompt = Some(prompt);
    }

    /// The interface settings every pane and every start function reads this frame: the canvas
    /// settings and the display length unit.
    fn interface_settings(&self) -> InterfaceSettings {
        interface_settings(&self.canvas.settings(), &self.preferences.units)
    }

    /// Makes the fields of `prompt` open with the values the command's start function
    /// (`CommandDef::start`) proposes from the canvas settings and the display units.
    fn apply_start(&self, def: &CommandDef, prompt: &mut ParamPrompt) {
        let Some(start) = def.start else {
            return;
        };
        let interface = self.interface_settings();
        for (name, value) in start(&self.session, &interface) {
            prompt.start_with(&name, value);
        }
    }

    /// Looks at the open file picker. An answer runs the command it was opened for, on the
    /// document that was active when it opened, and a cancelled picker runs nothing. Returns
    /// whether a picker is still waiting for the user.
    fn poll_pick(&mut self) -> bool {
        let Some(flight) = self.picking.take() else {
            return false;
        };
        let path = match flight.pick.poll() {
            Poll::Pending => {
                self.picking = Some(flight);
                return true;
            }
            Poll::Ready(None) => return false,
            Poll::Ready(Some(path)) => path,
        };
        if let Some(handle) = flight.document {
            if self.session.document(handle).is_none() {
                return false;
            }
            self.session.set_active(handle);
        }
        let Some(def) = self.session.registry().command(&flight.command) else {
            return false;
        };
        let mut params = ParamValues::from([(flight.param, Value::Path(path))]);
        add_save_extensions(&def.params, &mut params);
        self.run_invoked(&flight.command, &params);
        false
    }

    /// Runs the invoked `command` with `params`. The status message is cleared before the command
    /// runs, so a message the command sets (a failed recovery copy write) stays. A save with no
    /// file continues as save-as, a close of a document with unsaved changes opens the close
    /// dialog, and any other failure is reported in the status bar. The two continuing cases
    /// keep the message that was showing.
    fn run_invoked(&mut self, command: &CommandId, params: &ParamValues) {
        let previous = self.status.take();
        match self.run_noting_recent(command, params, None) {
            Ok(()) => {}
            Err(CommandError::NoPath) if command.to_string() == CMD_SAVE => {
                self.status = previous;
                let save_as = CommandId::parse(CMD_SAVE_AS)
                    .expect("the built-in command ids are qualified names");
                self.invoke(&save_as);
            }
            Err(CommandError::UnsavedChanges) if command.to_string() == CMD_CLOSE => {
                self.status = previous;
                self.close_dialog = self.session.active();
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

    /// The status text for a disabled command named `name`: it carries the command's reason
    /// when the command declares one.
    pub(crate) fn unavailable_text(&self, command: &CommandId, name: &str) -> String {
        let Some(reason) = self.session.disabled_reason(command) else {
            let args = [("command", name)];
            return self.strings.format(Text::StatusUnavailable, &args);
        };
        let registry = self.session.registry();
        let reason = self
            .strings
            .message(registry, &reason, &self.preferences.units);
        let args = [("command", name), ("reason", reason.as_str())];
        self.strings.format(Text::StatusUnavailableBecause, &args)
    }

    /// Does what the palette entry `entry` stands for.
    fn choose(&mut self, entry: PaletteEntry) {
        if !entry.enabled {
            self.status = Some(match &entry.action {
                PaletteAction::Command(command) => self.unavailable_text(command, &entry.label),
                _ => {
                    let args = [("command", entry.label.as_str())];
                    self.strings.format(Text::StatusUnavailable, &args)
                }
            });
            return;
        }
        match entry.action {
            PaletteAction::Command(command) => self.invoke(&command),
            PaletteAction::Tool(tool) => self.start_tool(&tool),
            PaletteAction::Layout(name) => self.apply(use_layout_effect(&name)),
            PaletteAction::Recent(path) => self.apply(open_recent_effect(&path)),
        }
    }

    /// Whether a key press goes to something other than a shortcut: a text field has the focus, the
    /// parameter prompt, the command palette or the recovery, quit or close dialog is open, or the
    /// preferences window waits for a key press to give a shortcut to an action.
    fn shortcuts_blocked(&self, ctx: &egui::Context) -> bool {
        let capturing = self
            .preferences_window
            .as_ref()
            .is_some_and(PrefsWindow::is_capturing);
        self.prompt.is_some()
            || self.palette.is_some()
            || self.dialog_open()
            || capturing
            || ctx.text_edit_focused()
    }

    /// Starts the actions of the keys pressed this frame.
    ///
    /// Nothing starts while a text field has the focus, while the parameter prompt, the command
    /// palette or the recovery, quit or close dialog is open, or while the preferences window
    /// waits for a key press to give a shortcut to an action. A focused button or other
    /// non-text widget does not stop a shortcut, except that a plain Space goes to a widget that
    /// has the keyboard focus and starts nothing, and a plain arrow key starts nothing while a
    /// pop-up menu is open.
    /// While a tool runs, Escape acts on it (`escape_tool`), unless a drag that Escape cancels is
    /// running (a number field, a ruler strip or the 3D view's drag), which then keeps the press;
    /// and Enter confirms it when its prompt takes a confirmation, and Backspace sends the
    /// take-back input when its prompt takes one, even when a non-text widget has the focus; that
    /// widget then does not see the press. Every
    /// other press is looked up in the keymap, with the panel the pointer is over, or the focused
    /// panel when the pointer is over no pane, so a shortcut limited to a panel starts only there.
    /// A press that starts something is removed from
    /// the frame's events. A held key's repeat starts nothing and stays in the events.
    /// A paste event whose text is a pattern fragment becomes the session clipboard before the
    /// keymap runs its chord, or before the command that waits for the text runs (a command that
    /// reads the system clipboard, started any other way, asks the toolkit for the text first, see
    /// `invoke`). Any other paste text is refused with a status message and starts nothing.
    fn dispatch_shortcuts(&mut self, ctx: &egui::Context) {
        if self.shortcuts_blocked(ctx) {
            self.clipboard.drop_person_wait();
            return;
        }
        let platform = self.session.keymap().platform();
        let events = ctx.input(|input| input.events.clone());
        let mut used = Vec::new();
        for (index, event) in events.iter().enumerate() {
            let Some(chord) = press_of(event, platform) else {
                continue;
            };
            let pasted = matches!(event, egui::Event::Paste(_));
            if let egui::Event::Paste(text) = event {
                let waiting = self.clipboard.take_waiting();
                if !self.clipboard.accept(&mut self.session, text) {
                    self.status = Some(
                        self.strings
                            .text(Text::StatusClipboardNotPattern)
                            .to_owned(),
                    );
                    used.push(index);
                    continue;
                }
                if let Some((action, by_shortcut)) = waiting {
                    self.shortcut_start = by_shortcut;
                    self.start_after_paste(&action);
                    self.shortcut_start = false;
                    used.push(index);
                    continue;
                }
            }
            if let Some(active) = self.session.active_tool().cloned() {
                let accepts = |pick: &PickKind| {
                    let prompt = self.session.tool_prompt();
                    prompt.is_some_and(|prompt| prompt.accepts.contains(pick))
                };
                let (confirm, back) = (accepts(&PickKind::Confirm), accepts(&PickKind::Back));
                if chord == plain(Key::Escape) {
                    if !self.escape_claimed && self.escape_tool(&active, back) {
                        used.push(index);
                    }
                    continue;
                }
                if chord == plain(Key::Enter) && confirm {
                    self.apply(PanelEffect::ToolInput(ToolInput::Confirm));
                    used.push(index);
                    continue;
                }
                if chord == plain(Key::Backspace) && back {
                    self.apply(PanelEffect::ToolInput(ToolInput::Back));
                    used.push(index);
                    continue;
                }
            }
            // A plain Space goes to a widget that has the keyboard focus, so a button reached with
            // Tab is pressed with Space.
            if chord == plain(Key::Space) && ctx.memory(|memory| memory.focused().is_some()) {
                continue;
            }
            // A plain arrow key moves the focus inside an open pop-up menu and starts nothing.
            let arrows = [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
            ];
            if arrows.iter().any(|arrow| chord == plain(*arrow)) && egui::Popup::is_any_open(ctx) {
                continue;
            }
            let key_panel = self.dock.key_panel(self.pointer);
            let found = self.session.keymap().lookup(&chord, key_panel.as_ref());
            if let Some(action) = found.cloned() {
                self.shortcut_start = true;
                if pasted {
                    self.start_after_paste(&action);
                } else {
                    self.start(&action);
                }
                self.shortcut_start = false;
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
    fn report_tool_failure(&mut self, name: &str, error: &ToolError) {
        let registry = self.session.registry();
        let units = &self.preferences.units;
        let detail = labels::tool_error_text(&self.strings, registry, units, error);
        self.report_failure(name, &detail);
    }

    /// Starts `tool` with the options the user last gave it, or its defaults, and reports a
    /// failure in the status bar.
    ///
    /// A tool whose command reads the system clipboard (the paste tool) waits for the clipboard's
    /// text first, as the command does. A shortcut that starts a tool whose definition sets
    /// `ToolDef::places_at_pointer` also asks the canvas to click at the pointer, which it does
    /// when the pointer is over the canvas. A tool whose `ToolDef::finishes_without_click` holds
    /// for the session runs its command at once instead of starting.
    pub(crate) fn start_tool(&mut self, tool: &ToolId) {
        let registry = self.session.registry();
        let def = registry.tool(tool);
        let reads = def
            .and_then(|def| registry.command(&def.command))
            .is_some_and(|command| self.clipboard.must_read(command));
        let at_pointer = self.shortcut_start && def.is_some_and(|def| def.places_at_pointer);
        if reads {
            self.clipboard
                .wait_for(Action::Tool(tool.clone()), self.shortcut_start);
            return;
        }
        if let Some(command) = def
            .filter(|def| (def.finishes_without_click)(&self.session))
            .map(|def| def.command.clone())
        {
            self.slots
                .ran(&Action::Tool(tool.clone()), &self.ui_registry);
            self.invoke(&command);
            return;
        }
        let options = match def {
            Some(def) => self.tool_bar.options_for(def),
            None => ParamValues::new(),
        };
        self.tool_bar.clear_pending();
        if let Err(error) = self.launch_tool(tool, &options) {
            self.report_tool_failure(&self.tool_name(tool), &error);
            return;
        }
        if at_pointer {
            self.canvas.post(CanvasRequest::PlaceAtPointer);
        }
    }

    /// Starts `tool` with `options` in the session and makes it the face of its tool slot. Every
    /// way of starting a tool goes through here.
    ///
    /// Pasting is no switch to another tool: a tool whose command reads the system clipboard
    /// keeps the grid tool it replaces, which is on again once the paste ends.
    pub(crate) fn launch_tool(
        &mut self,
        tool: &ToolId,
        options: &ParamValues,
    ) -> Result<(), ToolError> {
        let before = self.session.active_tool().cloned();
        self.session.start_tool(tool, options)?;
        // A paste started over itself keeps what the first start of it kept.
        if before.as_ref() != Some(tool) {
            let registry = self.session.registry();
            let command = registry
                .tool(tool)
                .and_then(|def| registry.command(&def.command));
            let pastes = command.is_some_and(|command| command.reads_system_clipboard);
            self.resume = before.filter(|before| pastes && self.ui_registry.is_grid_tool(before));
        }
        self.slots
            .ran(&Action::Tool(tool.clone()), &self.ui_registry);
        Ok(())
    }

    /// Gives the running tool `input` and reports a failure in the status bar. A tool of a panel's
    /// grid that finishes, whether or not its command succeeds, starts again, and a paste that
    /// finishes gives back the tool it replaced.
    fn tool_input(&mut self, input: ToolInput) {
        let Some(running) = self.session.active_tool().cloned() else {
            return;
        };
        let result = self.session.tool_input(input);
        let finished = matches!(
            result,
            Ok(ToolProgress::Finished) | Err(ToolError::Command(_))
        );
        if let Err(error) = result {
            self.report_tool_failure(&self.tool_name(&running), &error);
        }
        if !finished {
            return;
        }
        if self.ui_registry.is_grid_tool(&running) {
            self.restart_tool(&running);
        } else {
            self.resume_tool();
        }
    }

    /// Starts again the tool that the paste that just ended replaced, if it replaced one.
    fn resume_tool(&mut self) {
        if let Some(tool) = self.resume.take() {
            self.restart_tool(&tool);
        }
    }

    /// Whether the running tool holds something that Escape and the Cancel button drop. For a
    /// tool of a panel's grid that is a begun action, which shows as a prompt that differs from
    /// the one a fresh start shows. Any other tool is itself what is dropped. False while no tool
    /// runs.
    fn action_begun(&self) -> bool {
        let Some(tool) = self.session.active_tool() else {
            return false;
        };
        if !self.ui_registry.is_grid_tool(tool) {
            return true;
        }
        self.session.registry().tool(tool).is_some_and(|def| {
            let options = def.options.resolve(&self.tool_bar.options_for(def));
            options.is_ok_and(|options| {
                Some((def.create)(&options).prompt()) != self.session.tool_prompt()
            })
        })
    }

    /// Starts `tool` at its first prompt with the options the user last gave it, and reports a
    /// failure in the status bar.
    fn restart_tool(&mut self, tool: &ToolId) {
        let Some(def) = self.session.registry().tool(tool) else {
            return;
        };
        let options = self.tool_bar.options_for(def);
        self.tool_bar.clear_pending();
        if let Err(error) = self.launch_tool(tool, &options) {
            self.report_tool_failure(&self.tool_name(tool), &error);
        }
    }

    /// Does what Escape asks of the running tool `tool`, whose prompt takes a step back when
    /// `back` holds, and returns whether the key is used up. A tool of a panel's grid stays on: it
    /// drops what was begun, and with nothing begun the key is left for the views. Any other tool
    /// ends, and a paste that ends this way gives back the tool it replaced.
    fn escape_tool(&mut self, tool: &ToolId, back: bool) -> bool {
        let def = self.session.registry().tool(tool);
        if back && def.is_some_and(|def| def.escape_steps_back) {
            self.apply(PanelEffect::ToolInput(ToolInput::Back));
            return true;
        }
        // A press the canvas holds for the tool is part of the action that Escape drops.
        self.canvas.post(CanvasRequest::DropToolGesture);
        if !self.ui_registry.is_grid_tool(tool) {
            self.apply(PanelEffect::CancelTool);
            self.resume_tool();
            return true;
        }
        let begun = self.action_begun();
        if begun {
            self.restart_tool(tool);
        }
        begun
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
            PanelEffect::ToolInput(input) => self.tool_input(input),
            PanelEffect::DoubleClick => {
                let prompt = self.session.tool_prompt();
                if prompt.is_some_and(|prompt| prompt.accepts.contains(&PickKind::Confirm)) {
                    self.tool_input(ToolInput::Confirm);
                }
            }
            PanelEffect::CancelTool => {
                self.session.cancel_tool();
            }
            PanelEffect::EscapeTool => {
                if let Some(tool) = self.session.active_tool().cloned() {
                    let prompt = self.session.tool_prompt();
                    let back =
                        prompt.is_some_and(|prompt| prompt.accepts.contains(&PickKind::Back));
                    self.escape_tool(&tool, back);
                }
            }
            PanelEffect::CancelGesture(gesture) => {
                self.session.cancel_gesture(gesture);
            }
            PanelEffect::SetViewState(state) => {
                if let Some(active) = self.session.active() {
                    self.session.set_view_state(active, state);
                }
            }
            PanelEffect::SetUnitOverride {
                scope,
                property,
                unit,
            } => self.dock.set_unit_override(&scope, &property, unit),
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
                self.quit_saved.clear();
                if self.quit_asks() {
                    self.quit_dialog = true;
                } else {
                    self.finish_quit();
                }
            }
            ShellRequest::NextDocument => self.step_document(1),
            ShellRequest::PreviousDocument => self.step_document(-1),
            ShellRequest::ActivateDocument(position) => {
                let handle = self
                    .session
                    .documents()
                    .nth(*position)
                    .map(|(handle, _)| handle);
                if let Some(handle) = handle {
                    self.session.set_active(handle);
                }
            }
            ShellRequest::ResetLayout => self.dock.reset(self.session.registry()),
            ShellRequest::SaveLayout(name) => self.save_layout(name),
            ShellRequest::UseLayout(name) => self.use_layout(name),
            ShellRequest::TogglePanel(panel) => {
                self.dock.toggle(panel);
            }
            ShellRequest::FocusNextPanel => self.dock.focus_next(),
            ShellRequest::FocusView => self.dock.request_frame(self.pointer),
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
                let tip = self.dock.load_tip().to_owned();
                self.status_detail = self.status.clone().map(|line| (line, tip));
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

    /// Writes the layouts file.
    fn save_layouts(&self) {
        if let Err(error) = self.dock.save() {
            tracing::warn!(%error, "the layouts could not be saved");
        }
    }

    /// Writes the session file: the files of the open documents and which one is active. It
    /// writes nothing while the recovery dialog is open, because the session is not restored
    /// yet and the file still holds the last run's.
    fn write_session(&self) {
        if self.recovery_dialog.is_some() {
            return;
        }
        let list = SessionList::of(&self.session);
        if let Err(error) = self.session_file.save(session_to_json(&list)) {
            tracing::warn!(%error, "the session could not be saved");
        }
    }

    /// Ends the run in order: writes the session and the layouts, tells the recovery store the
    /// run ended, and sets the close flag.
    fn finish_quit(&mut self) {
        self.write_session();
        self.save_layouts();
        if let Some(store) = self.recovery.take()
            && let Err(error) = store.close()
        {
            tracing::warn!(%error, "the recovery store could not be closed");
        }
        self.close = true;
    }

    /// Writes the recovery copies, the session and the layouts when the autosave interval has
    /// passed on the input clock, and asks for a repaint when the next one is due, so that an
    /// idle window still autosaves.
    fn autosave_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let seconds = self.autosave_interval.as_secs_f64();
        let mut next = *self.next_autosave.get_or_insert(now + seconds);
        if now >= next {
            self.autosave();
            next = now + seconds;
            self.next_autosave = Some(next);
        }
        ctx.request_repaint_after(Duration::from_secs_f64(next - now));
    }

    /// One autosave: the recovery copies, the session and the layouts.
    fn autosave(&mut self) {
        self.write_copies();
        self.write_session();
        self.save_layouts();
    }

    /// Writes the recovery copies of the modified documents. A failure is reported once, until a
    /// write succeeds again, and the next write tries again.
    fn write_copies(&mut self) {
        if let Some(store) = self.recovery.as_mut() {
            match store.write_modified(&self.session) {
                Ok(_) => self.autosave_failing = false,
                Err(error) => {
                    if !self.autosave_failing {
                        let detail = error.to_string();
                        let args = [("detail", detail.as_str())];
                        self.status = Some(self.strings.format(Text::StatusRecoveryOff, &args));
                    }
                    self.autosave_failing = true;
                }
            }
        }
    }

    /// The status text that names the settings file at `path` as unusable.
    fn unusable_text(strings: &Strings, path: &Path) -> String {
        let file = path.display().to_string();
        strings.format(Text::StatusSettingsUnusable, &[("file", &file)])
    }

    /// Adds `message` after the status the shell already shows, so an earlier message stays
    /// visible, and `tip`, when there is one, to the tooltip of the line.
    fn append_status(&mut self, message: String, tip: Option<String>) {
        let earlier = self.status_detail.take();
        let earlier = earlier.filter(|(of, _)| self.status.as_ref() == Some(of));
        let earlier = earlier.map(|(_, detail)| detail);
        let line = match self.status.take() {
            Some(shown) => shown + " " + &message,
            None => message,
        };
        let tips = earlier
            .into_iter()
            .chain(tip)
            .reduce(|all, next| all + "\n" + &next);
        self.status_detail = tips.map(|tips| (line.clone(), tips));
        self.status = Some(line);
    }

    /// Opens the documents of the last session in order, except those a recovered document
    /// stands in for, and makes the one that was active active. With no document open
    /// afterwards, opens an empty one. A session list that cannot be read, or a file that
    /// cannot be reopened, is added to the status bar.
    fn restore_session(&mut self) {
        let saved = match self.session_file.load(session_from_json) {
            SettingsLoad::Loaded(saved) => saved,
            SettingsLoad::Missing => SessionList::default(),
            SettingsLoad::Unusable { message } => {
                let text = Self::unusable_text(&self.strings, self.session_file.path());
                self.append_status(text, Some(message));
                SessionList::default()
            }
        };
        let open =
            CommandId::parse(CMD_OPEN).expect("the built-in command ids are qualified names");
        let param = ParamName::new("path").expect("the parameter name is valid");
        for path in &saved.documents {
            if self.recovered_originals.contains(path) {
                continue;
            }
            let params = ParamValues::from([(param.clone(), Value::Path(path.clone()))]);
            if self.session.run(&open, &params, None).is_err() {
                let shown = path.display().to_string();
                let args = [("path", shown.as_str())];
                let text = self.strings.format(Text::StatusReopenFailed, &args);
                self.append_status(text, None);
            }
        }
        let active = saved.active.and_then(|at| saved.documents.get(at));
        let active = active.and_then(|path| {
            let mut documents = self.session.documents();
            documents.find(|(_, open)| open.path() == Some(path.as_path()))
        });
        if let Some((handle, _)) = active {
            self.session.set_active(handle);
        }
        if self.session.documents().next().is_none() {
            let new =
                CommandId::parse(CMD_NEW).expect("the built-in command ids are qualified names");
            self.run_command(&new, &ParamValues::new(), None);
        }
    }

    /// Does what the user chose in the recovery dialog, then restores the session.
    fn answer_recovery(&mut self, answer: DialogAnswer) {
        let DialogAnswer::Button(choice) = answer else {
            return;
        };
        let Some(dialog) = self.recovery_dialog.take() else {
            return;
        };
        let runs = dialog.into_runs();
        match choice {
            0 => self.recover(runs),
            1 => resolve_all(runs),
            _ => {}
        }
        self.restore_session();
    }

    /// Opens every document of `runs` as a modified document, writes the new run's copies of
    /// them, and only then answers the runs whose documents all opened. A run with a document
    /// that cannot be opened stays unanswered, so the next start offers it again and no copy of
    /// it is lost; the runs that opened are answered, so nothing is offered twice. When the
    /// copies cannot be written no run is answered.
    fn recover(&mut self, runs: Vec<CrashedRun>) {
        let open = CommandId::parse(CMD_OPEN_RECOVERED)
            .expect("the built-in command ids are qualified names");
        let file = ParamName::new("path").expect("the parameter name is valid");
        let original = ParamName::new("original").expect("the parameter name is valid");
        let mut opened = Vec::new();
        for run in runs {
            let mut all_opened = true;
            for document in run.documents() {
                let saved_in = document.original.clone().unwrap_or_default();
                let params = ParamValues::from([
                    (file.clone(), Value::Path(document.file.clone())),
                    (original.clone(), Value::Path(saved_in)),
                ]);
                match self.session.run(&open, &params, None) {
                    Ok(()) => self.recovered_originals.extend(document.original.clone()),
                    Err(error) => {
                        self.report_command_failure(&open, &error);
                        all_opened = false;
                    }
                }
            }
            if all_opened {
                opened.push(run);
            }
        }
        let written = self
            .recovery
            .as_mut()
            .map(|store| store.write_modified(&self.session));
        if let Some(Err(error)) = written {
            let name = self.strings.text(Text::RecoveryRecover).to_owned();
            self.report_failure(&name, &error.to_string());
            return;
        }
        resolve_all(opened);
    }

    /// Does what the user chose in the quit dialog.
    fn answer_quit(&mut self, answer: DialogAnswer) {
        let DialogAnswer::Button(choice) = answer else {
            return;
        };
        self.quit_dialog = false;
        match choice {
            0 => self.save_next_for_quit(),
            1 => self.finish_quit(),
            _ => {}
        }
    }

    /// Does what the user chose in the close dialog.
    fn answer_close(&mut self, answer: DialogAnswer) {
        let DialogAnswer::Button(choice) = answer else {
            return;
        };
        let Some(handle) = self.close_dialog.take() else {
            return;
        };
        match choice {
            0 => self.begin_save(handle, AfterSave::CloseDocument),
            1 => {
                if !self.session.set_active(handle) {
                    return;
                }
                let close = CommandId::parse(CMD_CLOSE)
                    .expect("the built-in command ids are qualified names");
                let discard = ParamName::new("discard").expect("the parameter name is valid");
                let params = ParamValues::from([(discard, Value::Bool(true))]);
                self.run_invoked(&close, &params);
            }
            _ => {}
        }
    }

    /// Whether quitting must ask about the document `handle`: it has unsaved changes, or it has
    /// a run whose result no edit has written yet and this quit has not saved it. A save writes
    /// the run's result first.
    fn unsaved_for_quit(&self, handle: DocumentHandle, open: &OpenDocument) -> bool {
        open.editor().is_modified()
            || (open.has_pending_edit() && !self.quit_saved.contains(&handle))
    }

    /// Saves the first document that quitting must ask about, or finishes the quit when none is
    /// left.
    fn save_next_for_quit(&mut self) {
        let modified = self
            .session
            .documents()
            .find(|(handle, open)| self.unsaved_for_quit(*handle, open));
        match modified {
            Some((handle, _)) => self.begin_save(handle, AfterSave::NextDocument),
            None => self.finish_quit(),
        }
    }

    /// Makes `handle` the active document and invokes save for it, then goes on as `then` says
    /// once the save has happened.
    fn begin_save(&mut self, handle: DocumentHandle, then: AfterSave) {
        if self.picking.is_some() {
            self.status = Some(self.strings.text(Text::StatusPickerOpen).to_owned());
            return;
        }
        self.session.set_active(handle);
        self.pending_save = Some(PendingSave { handle, then });
        let save =
            CommandId::parse(CMD_SAVE).expect("the built-in command ids are qualified names");
        self.invoke(&save);
        self.settle_save();
    }

    /// Goes on with the pending save once no prompt and no picker is open. The save succeeded when its
    /// document is no longer modified: the next step follows. Otherwise the close or the quit
    /// stops and the status bar says so.
    fn settle_save(&mut self) {
        if self.prompt.is_some() || self.picking.is_some() {
            return;
        }
        let Some(pending) = self.pending_save.take() else {
            return;
        };
        let document = self.session.document(pending.handle);
        let saved = document.is_some_and(|open| !open.editor().is_modified());
        match (saved, pending.then) {
            (true, AfterSave::CloseDocument) => {
                let close = CommandId::parse(CMD_CLOSE)
                    .expect("the built-in command ids are qualified names");
                self.session.set_active(pending.handle);
                self.invoke(&close);
            }
            (true, AfterSave::NextDocument) => {
                self.quit_saved.push(pending.handle);
                self.save_next_for_quit();
            }
            (false, AfterSave::CloseDocument) => {
                self.status = Some(self.strings.text(Text::StatusCloseCancelled).to_owned());
            }
            (false, AfterSave::NextDocument) => {
                self.status = Some(self.strings.text(Text::StatusQuitCancelled).to_owned());
            }
        }
    }

    /// Whether the recovery dialog is open.
    #[cfg(test)]
    pub(crate) fn recovery_offered(&self) -> bool {
        self.recovery_dialog.is_some()
    }

    /// Whether the quit dialog is open.
    #[cfg(test)]
    pub(crate) fn quit_asked(&self) -> bool {
        self.quit_dialog
    }

    /// Whether the close dialog is open.
    #[cfg(test)]
    pub(crate) fn close_asked(&self) -> bool {
        self.close_dialog.is_some()
    }

    /// The recent files, newest first.
    #[cfg(test)]
    pub(crate) fn recent_paths(&self) -> Vec<PathBuf> {
        self.recent.paths().to_vec()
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
        let interface = self.interface_settings();
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
            &self.gpu,
            (
                self.dock.unit_overrides(),
                &interface,
                &self.slots,
                self.ui_registry.details_by_kind(),
            ),
            (false, self.action_begun()),
        );
        let entries = palette::entries(env, &self.dock.names(), self.recent.paths());
        let shown = palette.shown(&entries);
        Some(shown.iter().map(|at| entries[*at].label.clone()).collect())
    }

    /// The position of the chosen entry in the open palette, or `None` when it is closed.
    #[cfg(test)]
    pub(crate) fn palette_choice(&self) -> Option<usize> {
        self.palette.as_ref().map(Palette::choice)
    }

    /// Whether the parameter prompt is open.
    #[cfg(test)]
    pub(crate) fn prompt_open(&self) -> bool {
        self.prompt.is_some()
    }

    /// The length units the user picked in the current layout.
    #[cfg(test)]
    pub(crate) fn unit_overrides(&self) -> &UnitOverrides {
        self.dock.unit_overrides()
    }

    /// The names of the saved layouts, sorted.
    #[cfg(test)]
    pub(crate) fn layout_names(&self) -> Vec<String> {
        self.dock.names()
    }

    /// The labels to click, from the menu bar down, to reach the entry of `command` as the menu
    /// bar draws it. Fails the test when no menu holds the command.
    #[cfg(test)]
    pub(crate) fn menu_path(&self, command: &CommandId) -> Vec<String> {
        let interface = self.interface_settings();
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
            &self.gpu,
            (
                self.dock.unit_overrides(),
                &interface,
                &self.slots,
                self.ui_registry.details_by_kind(),
            ),
            (false, self.action_begun()),
        );
        let layouts = self.dock.names();
        let visible = self.dock.visible_panels();
        let bar = MenuBar {
            env,
            placements: &self.ui_registry,
            layouts: &layouts,
            recent: self.recent.paths(),
            visible: &visible,
        };
        let action = Action::Command(command.clone());
        bar.path_to(&action)
            .unwrap_or_else(|| panic!("no menu holds {command}"))
    }

    /// The entries of `menu` as the menu bar draws them.
    #[cfg(test)]
    pub(crate) fn menu_entries(&self, menu: crate::Menu) -> Vec<crate::menu::MenuEntry> {
        let interface = self.interface_settings();
        let env = Self::env_of(
            &self.session,
            &self.strings,
            &self.preferences,
            &self.toggles,
            &self.gpu,
            (
                self.dock.unit_overrides(),
                &interface,
                &self.slots,
                self.ui_registry.details_by_kind(),
            ),
            (false, self.action_begun()),
        );
        let layouts = self.dock.names();
        let visible = self.dock.visible_panels();
        let bar = MenuBar {
            env,
            placements: &self.ui_registry,
            layouts: &layouts,
            recent: self.recent.paths(),
            visible: &visible,
        };
        bar.entries(menu)
    }

    /// The interface registry: where the mods placed their entries.
    #[cfg(test)]
    pub(crate) fn ui_registry(&self) -> &UiRegistry {
        &self.ui_registry
    }

    /// What the canvas drew in its last frame, or `None` before the first frame.
    pub(crate) fn canvas_status(&self) -> Option<crate::canvas::CanvasStatus> {
        self.canvas.status()
    }

    /// The cloth runs of the open documents.
    pub(crate) fn sim(&self) -> &SimControl {
        &self.sim
    }

    /// The last scene the 3D view built and the snapshot it drew running cloth from.
    #[cfg(test)]
    pub(crate) fn view3d_drawn(
        &self,
    ) -> Option<(
        Arc<seamwright_render::view3d::View3dScene>,
        Option<Arc<seamwright_sim::Snapshot>>,
    )> {
        self.view3d.drawn()
    }

    /// Whether the 3D view held a cloth grab in its last frame.
    #[cfg(test)]
    pub(crate) fn view3d_grab_held(&self) -> bool {
        self.view3d.grab_held()
    }

    /// What the 3D view shares with its commands.
    pub(crate) fn view3d(&self) -> &View3dShared {
        &self.view3d
    }

    /// The screen rectangle the 3D view drew in last frame, or `None` before its first frame.
    #[cfg(test)]
    pub(crate) fn view3d_rect(&self) -> Option<egui::Rect> {
        self.view3d.rect()
    }

    /// The canvas settings now.
    pub(crate) fn canvas_settings(&self) -> CanvasSettings {
        self.canvas.settings()
    }

    /// The rectangle the dock drew the pane of `panel` in during the last frame.
    #[cfg(test)]
    pub(crate) fn pane_rect(&self, panel: &PanelId) -> Option<egui::Rect> {
        self.dock.panel_rect(panel)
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
    /// The toolkit's number of the last frame that was started.
    started_frame: Option<u64>,
    /// The frame rate cap's schedule.
    pacer: FramePacer,
    /// The render thread, or `None` in a window without a GPU and once the window exits, which
    /// ends and joins it.
    render: Option<RenderThread>,
}

impl ShellWindow {
    /// Starts a frame: waits until the frame rate cap allows it, then marks it for the scope
    /// timers. The wait comes before the mark, so a profile counts it as time between frames.
    fn start_frame(&mut self, ctx: &egui::Context) {
        let interval = frame_interval(self.app.frame_rate_cap(ctx));
        let wait = self.pacer.wait(Instant::now(), interval);
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
        seamwright_prof::frame!();
        #[cfg(feature = "profile")]
        crate::toolkit_timers::begin_frame();
        // A render thread that ended while the window runs has panicked. Dropping it resumes the
        // panic here, so the program does not go on with a 3D view that no longer changes.
        if self.render.as_ref().is_some_and(RenderThread::has_ended) {
            drop(self.render.take());
        }
    }
}

impl eframe::App for ShellWindow {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.keep_control_awake(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The toolkit runs this once for every pass of a frame it draws; the frame starts at the
        // first. A window that is not shown runs `logic` alone, which starts no frame.
        let frame = ui.ctx().cumulative_frame_nr();
        if self.started_frame != Some(frame) {
            self.started_frame = Some(frame);
            self.start_frame(ui.ctx());
        }
        self.app.frame(ui);
        if self.app.should_close() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn on_exit(&mut self) {
        // The render thread ends and is joined here, while the window's GPU device exists.
        drop(self.render.take());
    }
}

/// The window's icon: the 256 pixel bitmap of `assets/app-icon/app-icon.svg`.
fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon/app-icon-256.png"))
        .expect("the built-in window icon is a PNG")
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
    let mut app = ShellApp::new(config)?;
    let title = app.strings().text(Text::AppTitle).to_owned();
    let viewport = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size(WINDOW_SIZE)
        .with_icon(window_icon());
    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 32,
        wgpu_options: gpu::wgpu_options(),
        ..eframe::NativeOptions::default()
    };
    let create: eframe::AppCreator<'_> = Box::new(move |creation| {
        app.gpu = gpu::attach(creation.wgpu_render_state.as_ref());
        // The graphics card's solver takes its adapters from the window: a second enumeration
        // beside the window's device can fault inside a graphics driver.
        if let Some(state) = &creation.wgpu_render_state {
            app.sim.solvers().offer_adapters(&state.available_adapters);
        }
        let render = creation.wgpu_render_state.as_ref().map(|state| {
            let ctx = creation.egui_ctx.clone();
            let repaint = Arc::new(move || ctx.request_repaint());
            RenderThread::start(state.device.clone(), state.queue.clone(), repaint)
        });
        app.view3d
            .set_render(render.as_ref().map(RenderThread::link));
        Ok(Box::new(ShellWindow {
            app,
            started_frame: None,
            pacer: FramePacer::new(),
            render,
        }))
    });
    eframe::run_native(&title, options, create)
        .map_err(|error| ShellError::Window(error.to_string()))
}
