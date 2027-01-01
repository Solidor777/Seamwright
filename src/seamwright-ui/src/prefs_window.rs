// SPDX-License-Identifier: GPL-3.0-only
//! The preferences window: pages for the theme and the frame rate cap, the language, the display
//! units, the keyboard shortcuts, the navigation gestures, the simulation, autosave and crash
//! copies and, when the program has a remote server, remote control.
//!
//! A frame draws the window while the session is borrowed read-only. What the user changed is
//! returned as data, and the shell applies and saves it after the frame.

use std::net::SocketAddr;

use seamwright_cmd::control::server::{RemoteServerError, endpoint_url};
use seamwright_cmd::{Action, Key, KeyChord, Modifiers, Platform};
use seamwright_sim::{ClothSolverRegistry, SolverChoice};

use crate::navigation::{DragGesture, NavAction, NavigationMap, PointerButton, WheelAction};
use crate::panel_context::PanelEnv;
use crate::prefs::{FRAME_RATE_CAP_RANGE, INTERVAL_MINUTES_RANGE};
use crate::shortcuts::{plain, press_of};
use crate::{
    AngleUnit, AutosaveTarget, LengthUnit, Preferences, RemotePreferences, Strings, Text,
    ThemeChoice, labels,
};

#[cfg(test)]
mod tests;

/// The source of the interface id of the preferences window.
const WINDOW_ID: &str = "preferences_window";

/// The width of the list of pages, in logical pixels.
const PAGE_LIST_WIDTH: f32 = 140.0;

/// The width and height of the area of one page, in logical pixels.
const PAGE_SIZE: [f32; 2] = [520.0, 440.0];

/// A page of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// The colour theme and the frame rate cap.
    Appearance,
    /// The interface language.
    Language,
    /// The display units.
    Units,
    /// The keyboard shortcuts.
    Keyboard,
    /// The navigation gestures.
    Navigation,
    /// The cloth simulation.
    Simulation,
    /// Autosave and crash copies.
    Saving,
    /// Remote control by other programs; listed only when the program has a remote server.
    RemoteControl,
}

/// The pages in the order the list shows them, each with the text of its entry.
const PAGES: [(Page, Text); 8] = [
    (Page::Appearance, Text::PrefsAppearance),
    (Page::Language, Text::PrefsLanguage),
    (Page::Units, Text::PrefsUnits),
    (Page::Keyboard, Text::PrefsKeyboard),
    (Page::Navigation, Text::PrefsNavigation),
    (Page::Simulation, Text::PrefsSimulation),
    (Page::Saving, Text::PrefsSaving),
    (Page::RemoteControl, Text::PrefsRemoteControl),
];

/// One change the user made in the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PrefsChange {
    /// Use this theme.
    Theme(ThemeChoice),
    /// Draw at most this many frames a second.
    FrameRateCap(u32),
    /// Autosave this many minutes apart.
    AutosaveMinutes(u32),
    /// Write this when autosaving.
    AutosaveTo(AutosaveTarget),
    /// Keep at most this many numbered autosaves of a project, or all of them.
    AutosaveKeep(Option<u32>),
    /// Write the crash copies this many minutes apart.
    CrashCopyMinutes(u32),
    /// Use the language with this code.
    Language(String),
    /// Show lengths in this unit.
    Length(LengthUnit),
    /// Show angles in this unit.
    Angle(AngleUnit),
    /// Use this navigation mapping.
    Navigation(NavigationMap),
    /// Carry a simulation run on after a 2D edit that changes a flat shape, or stop it.
    ResumeSimulation(bool),
    /// Ask this cloth solver for new simulation runs.
    ClothSolver(SolverChoice),
    /// Bind the chord to the action, taking the chord from any other action that has it.
    Bind {
        /// The chord.
        chord: KeyChord,
        /// The action the chord is to start.
        action: Action,
    },
    /// Remove the binding of the chord to the action.
    Unbind {
        /// The chord to free.
        chord: KeyChord,
        /// The action that has the chord.
        action: Action,
    },
    /// Put every shortcut back to its default.
    ResetKeymap,
    /// Turn remote control on or off.
    RemoteOn(bool),
    /// Start remote control again, or not, when the application starts.
    RemoteKeepOn(bool),
    /// Put the access key on the system clipboard.
    CopyKey,
    /// Replace the access key with a new one.
    RenewKey,
}

/// What the remote-control page shows: the stored choices and the state of the server.
pub(crate) struct RemoteView<'a> {
    /// The stored choices and key.
    pub(crate) preferences: &'a RemotePreferences,
    /// The address the server listens on, while it runs.
    pub(crate) address: Option<SocketAddr>,
    /// Why the last start failed, when it did.
    pub(crate) error: Option<&'a RemoteServerError>,
}

/// What the user decided in one frame of the window.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct PrefsAnswer {
    /// The changes to apply and save, in the order made.
    pub(crate) changes: Vec<PrefsChange>,
    /// Whether the window is to close.
    pub(crate) close: bool,
}

/// A chord the user pressed that another action already has, waiting for the user to decide.
#[derive(Clone, Debug, PartialEq)]
struct Taken {
    /// The chord pressed.
    chord: KeyChord,
    /// The action it was to be given to.
    action: Action,
    /// The action that has it.
    other: Action,
}

/// The open preferences window: the page shown and the state of the keyboard page.
pub(crate) struct PrefsWindow {
    /// The page shown.
    page: Page,
    /// The text the list of shortcuts is narrowed by.
    filter: String,
    /// The action whose new chord the next key press gives, while a chord is being captured.
    capture: Option<Action>,
    /// A chord pressed that another action has, until the user replaces or cancels.
    taken: Option<Taken>,
    /// Whether the last key pressed during the capture was one that activates a focused button
    /// and cannot be a shortcut.
    reserved: bool,
    /// The frame rate cap a drag on its field has reached, while the drag lasts.
    cap_drag: Option<u32>,
    /// What the saving page's fields hold while they are being changed.
    saving: SavingEdit,
}

/// What the fields of the saving page hold while they are being changed.
#[derive(Default)]
struct SavingEdit {
    /// The autosave interval a drag on its field has reached, while the drag lasts.
    autosave_drag: Option<u32>,
    /// The crash copy interval a drag on its field has reached, while the drag lasts.
    crash_drag: Option<u32>,
    /// The text of the field of the cap, while it has the focus.
    keep_text: Option<String>,
}

impl PrefsWindow {
    /// A window on the first page, with an empty filter and no capture.
    pub(crate) fn new() -> PrefsWindow {
        PrefsWindow {
            page: Page::Appearance,
            filter: String::new(),
            capture: None,
            taken: None,
            reserved: false,
            cap_drag: None,
            saving: SavingEdit::default(),
        }
    }

    /// Ends any capture and drops any pending question about a taken chord.
    fn end_capture(&mut self) {
        self.capture = None;
        self.taken = None;
        self.reserved = false;
    }

    /// Whether the next key press is taken as a new chord. While it is, no shortcut starts
    /// anything.
    pub(crate) fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// Draws the window over `ctx` and returns what the user decided.
    ///
    /// `preferences` are the stored preferences and `solvers` the registered cloth solvers.
    /// `remote` is `None` when the program has no remote server, and then the window has no
    /// remote-control page. While a chord is being captured, the first key press that
    /// makes a chord is taken from the frame's input: Escape cancels the capture, Enter and
    /// Tab are refused, a chord nothing has is bound at once (Space included), and a chord another
    /// action has waits for the user's answer. Otherwise Escape closes the window when `escape_closes` is true.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        env: PanelEnv<'_>,
        preferences: &Preferences,
        solvers: &ClothSolverRegistry,
        remote: Option<RemoteView<'_>>,
        escape_closes: bool,
    ) -> PrefsAnswer {
        let mut answer = PrefsAnswer::default();
        if self.capture.is_some() {
            self.read_capture(ctx, env, &mut answer);
        } else if escape_closes
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            answer.close = true;
            return answer;
        }
        let mut open = true;
        let page_before = self.page;
        egui::Window::new(env.strings.text(Text::PrefsTitle))
            .id(egui::Id::unique(WINDOW_ID))
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(PAGE_LIST_WIDTH);
                        for (page, text) in PAGES {
                            if page == Page::RemoteControl && remote.is_none() {
                                continue;
                            }
                            let text = env.strings.text(text);
                            ui.selectable_value(&mut self.page, page, text);
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_min_size(egui::vec2(PAGE_SIZE[0], PAGE_SIZE[1]));
                        match self.page {
                            Page::Appearance => {
                                let drag = &mut self.cap_drag;
                                appearance(ui, env.strings, preferences, drag, &mut answer);
                            }
                            Page::Language => language(ui, env.strings, &mut answer),
                            Page::Units => units(ui, env, &mut answer),
                            Page::Keyboard => self.keyboard(ui, env, &mut answer),
                            Page::Navigation => navigation(ui, env, &mut answer),
                            Page::Saving => {
                                let edit = &mut self.saving;
                                saving(ui, env.strings, preferences, edit, &mut answer);
                            }
                            Page::Simulation => {
                                simulation(ui, env.strings, preferences, solvers, &mut answer);
                            }
                            Page::RemoteControl => {
                                if let Some(view) = &remote {
                                    remote_control(ui, env.strings, view, &mut answer);
                                }
                            }
                        }
                    });
                });
            });
        // A capture lives on the keyboard page only: elsewhere it would suspend the shortcuts
        // and bind a key with nothing on screen saying so.
        if self.page != page_before {
            self.end_capture();
        }
        answer.close |= !open;
        answer
    }

    /// Takes the first key press of the frame that makes a chord, and acts on it.
    fn read_capture(&mut self, ctx: &egui::Context, env: PanelEnv<'_>, answer: &mut PrefsAnswer) {
        let platform = env.platform;
        let pressed = ctx.input_mut(|input| {
            let at = input
                .events
                .iter()
                .position(|event| press_of(event, platform).is_some())?;
            press_of(&input.events.remove(at), platform)
        });
        let Some(chord) = pressed else {
            return;
        };
        if chord == plain(Key::Escape) {
            self.end_capture();
            return;
        }
        // Enter and Tab move between and press the focused controls, so binding them would break
        // keyboard use of every control; the capture refuses them and keeps waiting. Space is a
        // chord like any other: the shortcut dispatch leaves a plain Space to a focused widget.
        let reserved = [Key::Enter, Key::Tab];
        if reserved.into_iter().any(|key| chord == plain(key)) {
            self.reserved = true;
            return;
        }
        let Some(action) = self.capture.take() else {
            return;
        };
        self.reserved = false;
        let keymap = env.session.keymap();
        match keymap.clash(&chord, &action) {
            None if keymap.chords_for(&action).contains(&chord) => {}
            None => answer.changes.push(PrefsChange::Bind { chord, action }),
            Some(other) => {
                self.taken = Some(Taken {
                    chord,
                    action,
                    other: other.clone(),
                });
            }
        }
    }

    /// The keyboard page: the filter, the conflicts of the default shortcuts, the state of a
    /// capture, and one row for each command and tool.
    fn keyboard(&mut self, ui: &mut egui::Ui, env: PanelEnv<'_>, answer: &mut PrefsAnswer) {
        let strings = env.strings;
        let registry = env.session.registry();
        let name = |action: &Action| labels::action_text(strings, registry, env.toggles, action);
        ui.horizontal(|ui| {
            let filter_name = strings.text(Text::PrefsFilter);
            let field = egui::TextEdit::singleline(&mut self.filter)
                .hint_text(filter_name)
                .desired_width(200.0);
            ui.add(field).accessible_name(filter_name);
            if ui.button(strings.text(Text::PrefsResetShortcuts)).clicked() {
                self.end_capture();
                answer.changes.push(PrefsChange::ResetKeymap);
            }
        });
        for conflict in env.session.keymap_conflicts() {
            let chord = conflict.chord.label(env.platform);
            let (kept, dropped) = (name(&conflict.kept), name(&conflict.dropped));
            let args = [
                ("chord", chord.as_str()),
                ("kept", kept.as_str()),
                ("dropped", dropped.as_str()),
            ];
            ui.label(strings.format(Text::PrefsRegistryConflict, &args));
        }
        if self.capture.is_some() {
            ui.label(strings.text(Text::PrefsPressKeys));
            if self.reserved {
                ui.label(strings.text(Text::PrefsKeyReserved));
            }
        }
        if let Some(taken) = self.taken.clone() {
            self.show_taken(ui, env, &taken, &name(&taken.other), answer);
        }
        let commands = registry.commands().filter(|def| !def.internal);
        let commands = commands.map(|def| Action::Command(def.id.clone()));
        let tools = registry.tools().map(|def| Action::Tool(def.id.clone()));
        let wanted = self.filter.to_lowercase();
        let rows: Vec<(Action, String)> = commands
            .chain(tools)
            .map(|action| {
                let label = name(&action);
                (action, label)
            })
            .filter(|(_, label)| label.to_lowercase().contains(&wanted))
            .collect();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("shortcut_rows")
                    .num_columns(3)
                    .show(ui, |ui| {
                        for (action, label) in &rows {
                            self.shortcut_row(ui, env, action, label, answer);
                            ui.end_row();
                        }
                    });
            });
    }

    /// The question about a chord another action has: the line that says so, and the buttons
    /// that replace the binding or leave it.
    fn show_taken(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        taken: &Taken,
        other_name: &str,
        answer: &mut PrefsAnswer,
    ) {
        let strings = env.strings;
        let chord = taken.chord.label(env.platform);
        let args = [("chord", chord.as_str()), ("action", other_name)];
        ui.horizontal(|ui| {
            ui.label(strings.format(Text::PrefsAlreadyUsed, &args));
            if ui.button(strings.text(Text::PrefsReplace)).clicked() {
                answer.changes.push(PrefsChange::Bind {
                    chord: taken.chord,
                    action: taken.action.clone(),
                });
                self.taken = None;
            }
            if ui.button(strings.text(Text::PromptCancel)).clicked() {
                self.taken = None;
            }
        });
    }

    /// The row of `action`, named `label`: its name, with the command's or tool's tip, a button for each chord that removes the
    /// chord, and a button that starts the capture of a new chord.
    fn shortcut_row(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        action: &Action,
        label: &str,
        answer: &mut PrefsAnswer,
    ) {
        let strings = env.strings;
        let registry = env.session.registry();
        let tip = match action {
            Action::Command(command) => registry.command(command).map_or("", |def| {
                labels::command_tip(strings, registry, env.toggles, def)
            }),
            Action::Tool(tool) => registry.tool(tool).map_or("", |def| strings.tool_tip(def)),
        };
        labels::tipped(ui.label(label), tip);
        let limit = env.session.keymap().limit_of(action);
        let panel = limit.map(|id| match env.session.registry().panel(id) {
            Some(def) => strings.panel_label(def),
            None => id.to_string(),
        });
        ui.horizontal(|ui| {
            for chord in env.session.keymap().chords_for(action) {
                let shown = chord.label(env.platform);
                let args = [("chord", shown.as_str()), ("action", label)];
                let remove = strings.format(Text::PrefsRemoveShortcut, &args);
                // A limited chord shows its panel on its face; every chord is named by its removal.
                let face = match &panel {
                    Some(panel) => {
                        let args = [("chord", shown.as_str()), ("panel", panel.as_str())];
                        strings.format(Text::PrefsShortcutInPanel, &args)
                    }
                    None => shown.clone(),
                };
                let button = ui.button(face).accessible_name(&remove);
                if button.on_hover_text(&remove).clicked() {
                    answer.changes.push(PrefsChange::Unbind {
                        chord,
                        action: action.clone(),
                    });
                }
            }
        });
        let add = strings.format(Text::PrefsAddShortcut, &[("action", label)]);
        let face = strings.text(Text::PrefsAddShortcutFace);
        let button = ui.button(face).accessible_name(&add);
        if button.on_hover_text(&add).clicked() {
            self.end_capture();
            self.capture = Some(action.clone());
        }
    }
}

/// The appearance page: one radio button for each theme, and the field of the frame rate cap.
/// `cap_drag` holds the cap a drag on the field has reached, between the frames of the drag.
fn appearance(
    ui: &mut egui::Ui,
    strings: &Strings,
    preferences: &Preferences,
    cap_drag: &mut Option<u32>,
    answer: &mut PrefsAnswer,
) {
    let theme = preferences.theme;
    let choices = [
        (ThemeChoice::System, Text::PrefsThemeSystem),
        (ThemeChoice::Light, Text::PrefsThemeLight),
        (ThemeChoice::Dark, Text::PrefsThemeDark),
    ];
    for (choice, text) in choices {
        let mut current = theme;
        let radio = ui.radio_value(&mut current, choice, strings.text(text));
        let radio = match choice {
            ThemeChoice::System => labels::tipped(radio, strings.text(Text::PrefsThemeSystemTip)),
            ThemeChoice::Light | ThemeChoice::Dark => radio,
        };
        if radio.changed() {
            answer.changes.push(PrefsChange::Theme(current));
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsFrameRateCap);
        let tip = strings.text(Text::PrefsFrameRateCapTip);
        let field = NumberField {
            name,
            tip,
            range: FRAME_RATE_CAP_RANGE,
            suffix: "",
        };
        if let Some(cap) = field.show(ui, preferences.frame_rate_cap, cap_drag) {
            answer.changes.push(PrefsChange::FrameRateCap(cap));
        }
    });
}

/// A labelled number field of a page.
struct NumberField<'a> {
    /// The label and the accessible name.
    name: &'a str,
    /// The tooltip.
    tip: &'a str,
    /// The values the field allows.
    range: std::ops::RangeInclusive<u32>,
    /// The unit shown after the number, or nothing.
    suffix: &'a str,
}

impl NumberField<'_> {
    /// Draws the label and the field showing `current`, and returns the value the user gave.
    /// A value typed digit by digit, or dragged, passes through values the user does not mean,
    /// so the field gives its value only when the edit or the drag ends; `drag` holds the value
    /// a drag has reached between the frames of the drag.
    fn show(self, ui: &mut egui::Ui, current: u32, drag: &mut Option<u32>) -> Option<u32> {
        labels::tipped(ui.label(self.name), self.tip);
        let mut value = drag.unwrap_or(current);
        let field = egui::DragValue::new(&mut value)
            .range(self.range)
            .suffix(self.suffix)
            .update_while_editing(false);
        let response = labels::tipped(ui.add(field), self.tip);
        let dragged = response.dragged();
        response.accessible_name(self.name);
        if dragged {
            *drag = Some(value);
            return None;
        }
        *drag = None;
        (value != current).then_some(value)
    }
}

/// The saving page: how often and where autosaves go, how many numbered files a project keeps,
/// and how often the crash copies are written.
fn saving(
    ui: &mut egui::Ui,
    strings: &Strings,
    preferences: &Preferences,
    edit: &mut SavingEdit,
    answer: &mut PrefsAnswer,
) {
    let minutes = format!(" {}", strings.text(Text::PrefsMinutes));
    let interval = |name, tip| NumberField {
        name: strings.text(name),
        tip: strings.text(tip),
        range: INTERVAL_MINUTES_RANGE,
        suffix: &minutes,
    };
    ui.horizontal(|ui| {
        let field = interval(Text::PrefsAutosaveEvery, Text::PrefsAutosaveEveryTip);
        let value = preferences.autosave_minutes;
        if let Some(value) = field.show(ui, value, &mut edit.autosave_drag) {
            answer.changes.push(PrefsChange::AutosaveMinutes(value));
        }
    });
    let targets = [
        (
            AutosaveTarget::NumberedFiles,
            strings.text(Text::PrefsNumberedFiles).to_owned(),
        ),
        (
            AutosaveTarget::ProjectFile,
            strings.text(Text::PrefsProjectFile).to_owned(),
        ),
    ];
    let row = ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsAutosaveTo);
        ui.label(name);
        let current = preferences.autosave_to;
        if let Some(target) = choice_combo(ui, ("autosave_to", 0), name, current, &targets) {
            answer.changes.push(PrefsChange::AutosaveTo(target));
        }
    });
    row.response
        .on_hover_text(strings.text(Text::PrefsAutosaveToTip));
    ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsAutosaveKeep);
        let tip = strings.text(Text::PrefsAutosaveKeepTip);
        labels::tipped(ui.label(name), tip);
        let stored = preferences
            .autosave_keep
            .map_or(String::new(), |keep| keep.to_string());
        let mut text = edit.keep_text.clone().unwrap_or_else(|| stored.clone());
        let numbered = preferences.autosave_to == AutosaveTarget::NumberedFiles;
        let field = egui::TextEdit::singleline(&mut text).desired_width(60.0);
        let response = labels::tipped(ui.add_enabled(numbered, field), tip);
        let response = response.accessible_name(name);
        if response.has_focus() {
            edit.keep_text = Some(text);
            return;
        }
        edit.keep_text = None;
        if !response.lost_focus() {
            return;
        }
        // Text that is no count leaves the stored cap as it is, and the field shows it again.
        let keep = match text.trim() {
            "" => Some(None),
            typed => typed.parse().ok().filter(|keep| *keep > 0).map(Some),
        };
        if let Some(keep) = keep.filter(|keep| *keep != preferences.autosave_keep) {
            answer.changes.push(PrefsChange::AutosaveKeep(keep));
        }
    });
    ui.horizontal(|ui| {
        let field = interval(Text::PrefsCrashCopyEvery, Text::PrefsCrashCopyEveryTip);
        let value = preferences.crash_copy_minutes;
        if let Some(value) = field.show(ui, value, &mut edit.crash_drag) {
            answer.changes.push(PrefsChange::CrashCopyMinutes(value));
        }
    });
}

/// The language page: one radio button for each language the string tables hold, named by the
/// language's own name.
fn language(ui: &mut egui::Ui, strings: &Strings, answer: &mut PrefsAnswer) {
    for (code, name) in strings.languages() {
        let mut current = strings.language().to_owned();
        let radio = ui.radio_value(&mut current, code, name);
        if radio.changed() {
            answer.changes.push(PrefsChange::Language(current));
        }
    }
}

/// The units page: the length unit and the angle unit.
fn units(ui: &mut egui::Ui, env: PanelEnv<'_>, answer: &mut PrefsAnswer) {
    let strings = env.strings;
    /// The option `value` of a list, shown as `text`.
    fn option<T>(strings: &Strings, value: T, text: Text) -> (T, String) {
        (value, strings.text(text).to_owned())
    }
    let lengths = [
        option(strings, LengthUnit::Millimetre, Text::UnitMillimetres),
        option(strings, LengthUnit::Centimetre, Text::UnitCentimetres),
        option(strings, LengthUnit::Inch, Text::UnitInches),
    ];
    let angles = [
        option(strings, AngleUnit::Degree, Text::UnitDegrees),
        option(strings, AngleUnit::Radian, Text::UnitRadians),
    ];
    ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsLength);
        ui.label(name);
        if let Some(unit) = choice_combo(ui, ("length", 0), name, env.units.length, &lengths) {
            answer.changes.push(PrefsChange::Length(unit));
        }
    });
    ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsAngle);
        ui.label(name);
        if let Some(unit) = choice_combo(ui, ("angle", 0), name, env.units.angle, &angles) {
            answer.changes.push(PrefsChange::Angle(unit));
        }
    });
}

/// A drop-down list named `name` over `options`, each a value and its text, with `current`
/// chosen. Returns the value the user chose this frame, if it differs from `current`.
fn choice_combo<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    salt: (&'static str, usize),
    name: &str,
    current: T,
    options: &[(T, String)],
) -> Option<T> {
    let found = options.iter().find(|(value, _)| *value == current);
    let shown = found.map_or("", |(_, text)| text.as_str());
    let mut chosen = None;
    let combo = egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (value, text) in options {
                let selected = *value == current;
                if ui.selectable_label(selected, text).clicked() && !selected {
                    chosen = Some(value.clone());
                }
            }
        });
    combo.response.accessible_name(name);
    chosen
}

/// The text of the navigation action `action`.
fn nav_action_text(strings: &Strings, action: NavAction) -> &str {
    strings.text(match action {
        NavAction::Pan => Text::NavPan,
        NavAction::Zoom => Text::NavZoom,
        NavAction::Orbit => Text::NavOrbit,
    })
}

/// A modifier key the page offers a checkbox for. Control is not one of them.
#[derive(Clone, Copy)]
enum ModifierKey {
    /// The command key: Control on Windows and Linux, Cmd on macOS.
    Command,
    /// Alt on Windows and Linux, Option on macOS.
    Alt,
    /// Shift.
    Shift,
}

impl ModifierKey {
    /// Every modifier key the page offers, in the order of the checkboxes.
    const ALL: [ModifierKey; 3] = [ModifierKey::Command, ModifierKey::Alt, ModifierKey::Shift];

    /// The flag of this key in `modifiers`.
    fn flag(self, modifiers: &mut Modifiers) -> &mut bool {
        match self {
            ModifierKey::Command => &mut modifiers.command,
            ModifierKey::Alt => &mut modifiers.alt,
            ModifierKey::Shift => &mut modifiers.shift,
        }
    }

    /// The text of the key's name on `platform`.
    fn text(self, platform: Platform) -> Text {
        let mac = platform == Platform::MacOs;
        match self {
            ModifierKey::Command if mac => Text::ModifierCmd,
            ModifierKey::Command => Text::ModifierCtrl,
            ModifierKey::Alt if mac => Text::ModifierOption,
            ModifierKey::Alt => Text::ModifierAlt,
            ModifierKey::Shift => Text::ModifierShift,
        }
    }
}

/// The simulation page: the check box that carries a run on after a 2D edit, and the list of
/// cloth solvers, with its tooltip.
fn simulation(
    ui: &mut egui::Ui,
    strings: &Strings,
    preferences: &Preferences,
    solvers: &ClothSolverRegistry,
    answer: &mut PrefsAnswer,
) {
    let resume_simulation = preferences.resume_simulation;
    let mut resume = resume_simulation;
    let carry_on = ui.checkbox(&mut resume, strings.text(Text::PrefsResumeSimulation));
    labels::tipped(carry_on, strings.text(Text::PrefsResumeSimulationTip));
    if resume != resume_simulation {
        answer.changes.push(PrefsChange::ResumeSimulation(resume));
    }
    let automatic = strings.text(Text::PrefsClothSolverAutomatic);
    let mut options = vec![(SolverChoice::Automatic, automatic.to_owned())];
    options.extend(solvers.solvers().map(|def| {
        let label = strings.cloth_solver_label(def).to_owned();
        (SolverChoice::Solver(def.id.clone()), label)
    }));
    let row = ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsClothSolver);
        ui.label(name);
        let current = preferences.cloth_solver.clone();
        if let Some(choice) = choice_combo(ui, ("cloth_solver", 0), name, current, &options) {
            answer.changes.push(PrefsChange::ClothSolver(choice));
        }
    });
    row.response
        .on_hover_text(strings.text(Text::PrefsClothSolverTooltip));
}

/// The remote-control page: the two choices, the reason the last start failed, the full address
/// a caller connects to with its copy button while the server runs, the access key with its buttons, and what the key allows.
fn remote_control(
    ui: &mut egui::Ui,
    strings: &Strings,
    view: &RemoteView<'_>,
    answer: &mut PrefsAnswer,
) {
    let stored = view.preferences;
    let mut on = stored.on;
    ui.checkbox(&mut on, strings.text(Text::PrefsRemoteAllow));
    if on != stored.on {
        answer.changes.push(PrefsChange::RemoteOn(on));
    }
    let mut keep_on = stored.keep_on;
    ui.checkbox(&mut keep_on, strings.text(Text::PrefsRemoteKeepOn));
    if keep_on != stored.keep_on {
        answer.changes.push(PrefsChange::RemoteKeepOn(keep_on));
    }
    if let Some(error) = view.error {
        let text = match error {
            RemoteServerError::NoFreePort { first, last } => {
                let (first, last) = (first.to_string(), last.to_string());
                let args = [("first", first.as_str()), ("last", last.as_str())];
                strings.format(Text::PrefsRemoteNoPort, &args)
            }
            RemoteServerError::Failed(reason) => {
                strings.format(Text::PrefsRemoteFailed, &[("reason", reason.as_str())])
            }
        };
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    if let Some(address) = view.address {
        let url = endpoint_url(address);
        ui.horizontal_wrapped(|ui| {
            ui.label(strings.text(Text::PrefsRemoteAddress));
            ui.add(egui::Label::new(egui::RichText::new(&url).monospace()).selectable(true));
        });
        // The shell takes the copy shortcut for the selected objects, so text selected here is
        // copied with a button.
        if ui
            .button(strings.text(Text::PrefsRemoteCopyAddress))
            .clicked()
        {
            ui.ctx().copy_text(url);
        }
    }
    if let Some(key) = &stored.key {
        ui.horizontal_wrapped(|ui| {
            ui.label(strings.text(Text::PrefsRemoteKey));
            ui.add(egui::Label::new(egui::RichText::new(key).monospace()).selectable(true));
        });
        ui.horizontal(|ui| {
            if ui.button(strings.text(Text::PrefsRemoteCopy)).clicked() {
                answer.changes.push(PrefsChange::CopyKey);
            }
            if ui.button(strings.text(Text::PrefsRemoteRenew)).clicked() {
                answer.changes.push(PrefsChange::RenewKey);
            }
        });
    }
    ui.label(strings.text(Text::PrefsRemoteNote));
}

/// The navigation page: the drag of each action, the wheel, and the pairs of actions that share
/// a drag.
///
/// A gesture keeps the `control` modifier it was loaded with: the page offers no checkbox for
/// it, because on Windows and Linux Control is the command key, and on macOS a Control-click is
/// the system's secondary click.
fn navigation(ui: &mut egui::Ui, env: PanelEnv<'_>, answer: &mut PrefsAnswer) {
    let strings = env.strings;
    let platform = env.platform;
    let mut map = *env.navigation;
    for (index, action) in NavAction::ALL.into_iter().enumerate() {
        let action_name = nav_action_text(strings, action);
        ui.separator();
        ui.label(action_name);
        let current = map.gesture(action).copied();
        ui.horizontal(|ui| {
            let buttons = [
                (None, Text::PrefsButtonNone),
                (Some(PointerButton::Primary), Text::PrefsButtonPrimary),
                (Some(PointerButton::Middle), Text::PrefsButtonMiddle),
                (Some(PointerButton::Secondary), Text::PrefsButtonSecondary),
            ];
            let buttons = buttons.map(|(value, text)| (value, strings.text(text).to_owned()));
            let name = strings.format(Text::PrefsNavButton, &[("action", action_name)]);
            let selected = current.map(|gesture| gesture.button);
            if let Some(button) = choice_combo(ui, ("nav_button", index), &name, selected, &buttons)
            {
                let bare = |button| DragGesture {
                    button,
                    modifiers: Modifiers::default(),
                    held_key: None,
                };
                let gesture = button.map(|button| DragGesture {
                    button,
                    ..current.unwrap_or_else(|| bare(button))
                });
                map.set_gesture(action, gesture);
            }
        });
        ui.horizontal(|ui| {
            for key in ModifierKey::ALL {
                let modifier = strings.text(key.text(platform));
                let args = [("modifier", modifier), ("action", action_name)];
                let name = strings.format(Text::PrefsNavModifier, &args);
                let mut held = current.map(|gesture| gesture.modifiers);
                let mut on = held.as_mut().is_some_and(|held| *key.flag(held));
                let checkbox = egui::Checkbox::new(&mut on, modifier);
                let response = ui.add_enabled(current.is_some(), checkbox);
                if response.accessible_name(&name).changed()
                    && let Some(mut gesture) = current
                {
                    *key.flag(&mut gesture.modifiers) = on;
                    map.set_gesture(action, Some(gesture));
                }
            }
        });
        ui.horizontal(|ui| {
            let space = plain(Key::Space).label(platform);
            let keys = [
                (None, strings.text(Text::PrefsButtonNone).to_owned()),
                (Some(Key::Space), space),
            ];
            let name = strings.format(Text::PrefsNavHeldKey, &[("action", action_name)]);
            let held = current.and_then(|gesture| gesture.held_key);
            let combo = ui.add_enabled_ui(current.is_some(), |ui| {
                choice_combo(ui, ("nav_held_key", index), &name, held, &keys)
            });
            if let (Some(key), Some(mut gesture)) = (combo.inner, current) {
                gesture.held_key = key;
                map.set_gesture(action, Some(gesture));
            }
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        let name = strings.text(Text::PrefsNavWheel);
        ui.label(name);
        let wheel = [
            (WheelAction::Zoom, strings.text(Text::NavZoom).to_owned()),
            (WheelAction::Pan, strings.text(Text::NavPan).to_owned()),
        ];
        if let Some(wheel) = choice_combo(ui, ("nav_wheel", 0), name, map.wheel, &wheel) {
            map.wheel = wheel;
        }
    });
    let orbit = ui.checkbox(
        &mut map.orbit_side_switches_free,
        strings.text(Text::PrefsOrbitSideSwitchesFree),
    );
    labels::tipped(orbit, strings.text(Text::PrefsOrbitSideSwitchesFreeTip));
    for (first, second) in map.conflicts() {
        let args = [
            ("first", nav_action_text(strings, first)),
            ("second", nav_action_text(strings, second)),
        ];
        ui.label(strings.format(Text::PrefsNavConflict, &args));
    }
    if map != *env.navigation {
        answer.changes.push(PrefsChange::Navigation(map));
    }
}
