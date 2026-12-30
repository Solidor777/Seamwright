// SPDX-License-Identifier: GPL-3.0-only
//! The cases of the exit tests: one row per command that is not internal, split by the mod that
//! registers the command, with the snapshot and helpers the rows share.
//!
//! A new listed command adds one row to the table of its mod, with a setup when the command
//! needs state, a check that names the command's effect, and values when it opens a prompt.

use std::path::PathBuf;

use seamwright_cmd::{DocumentHandle, PanelId};
use seamwright_doc::{Object, ParamName, Value};

use crate::canvas::{CanvasSettings, CanvasStatus};
use crate::fixtures::{FakeDialogs, Shell};
use crate::shell_mod::toggle_panel_command;

mod canvas;
mod pattern;
mod scene;
mod sewing;
mod shell;
mod sim;
mod view;
mod view3d;

/// What a case does to a fresh shell before the command runs.
type Setup = fn(&mut Shell, &FakeDialogs);

/// Whether the shell shows the command's effect, given the snapshot taken after the setup.
type Check = fn(&Shell, &Before) -> bool;

/// The label and typed text of each parameter of a prompt.
type Values = &'static [(&'static str, &'static str)];

/// A snapshot of the parts of the shell a command can change.
pub(super) struct Before {
    /// The number of open documents.
    pub(super) documents: usize,
    /// The file of the active document, or `None` with no document or no file.
    pub(super) path: Option<PathBuf>,
    /// The number of objects in the active document, or `None` with no document open.
    pub(super) objects: Option<usize>,
    /// The number of steps the active document can undo, or `None` with no document open.
    pub(super) undo_len: Option<usize>,
    /// Whether the active document has unsaved changes, or `None` with no document open.
    pub(super) modified: Option<bool>,
    /// The panels that are shown.
    pub(super) panels: Vec<PanelId>,
    /// The panel that has the panel focus.
    pub(super) focused: Option<PanelId>,
    /// The names of the saved layouts.
    pub(super) layouts: Vec<String>,
    /// Whether the command palette is open.
    pub(super) palette: bool,
    /// Whether the preferences window is open.
    pub(super) preferences: bool,
    /// Whether the close dialog is open.
    pub(super) close_dialog: bool,
    /// Whether the quit dialog is open.
    pub(super) quit_dialog: bool,
    /// Whether the window is to close.
    pub(super) closing: bool,
    /// What the canvas last drew, or `None` before its first frame.
    pub(super) canvas: Option<CanvasStatus>,
    /// The canvas settings.
    pub(super) settings: CanvasSettings,
}

impl Before {
    /// The snapshot of `shell` now.
    pub(super) fn of(shell: &Shell) -> Before {
        let app = shell.app();
        let session = app.session();
        let open = session.active_document();
        Before {
            documents: session.documents().count(),
            path: open.and_then(|open| open.path()).map(PathBuf::from),
            objects: objects(shell),
            undo_len: open.map(|open| open.editor().history().undo_len()),
            modified: open.map(|open| open.editor().is_modified()),
            panels: app.visible_panels(),
            focused: app.focused_panel(),
            layouts: app.layout_names(),
            palette: app.palette_labels().is_some(),
            preferences: app.preferences_open(),
            close_dialog: app.close_asked(),
            quit_dialog: app.quit_asked(),
            closing: app.should_close(),
            canvas: app.canvas_status(),
            settings: app.canvas_settings(),
        }
    }
}

/// One command, how to get a fresh shell ready for it, and the sign that it ran.
pub(super) struct Case {
    /// The id of the command.
    pub(super) command: String,
    /// Gets a fresh shell ready for the command.
    pub(super) setup: Setup,
    /// Whether the command ran, given the snapshot taken after the setup. `None` until a row sets
    /// one.
    check: Option<Check>,
    /// The typed text for each labelled parameter of the prompt the command opens, if it opens
    /// one.
    pub(super) values: Values,
    /// Whether the command has no menu entry and is reached by its button in a panel's grid.
    pub(super) grid_only: bool,
    /// The command whose grid button, pressed and held, opens a pop-up that has this command's
    /// entry, when the case is reached that way.
    pub(super) grid_hold: Option<String>,
}

impl Case {
    /// A case of `command` with no setup, no prompt values and no check. A row sets the check.
    pub(super) fn new(command: &str) -> Case {
        Case {
            command: command.to_owned(),
            setup: |_, _| {},
            check: None,
            values: &[],
            grid_only: false,
            grid_hold: None,
        }
    }

    /// The case, with `setup` run on a fresh shell before the command.
    pub(super) fn setup(mut self, setup: Setup) -> Case {
        self.setup = setup;
        self
    }

    /// The case, with `values` typed into the prompt the command opens.
    pub(super) fn values(mut self, values: Values) -> Case {
        self.values = values;
        self
    }

    /// The case, marked as a command that only a panel's grid button reaches.
    pub(super) fn grid_only(mut self) -> Case {
        self.grid_only = true;
        self
    }

    /// The case, marked as a command reached by holding the grid button of `button` and clicking
    /// the entry in the pop-up that opens.
    pub(super) fn grid_hold(mut self, button: &str) -> Case {
        self.grid_only = true;
        self.grid_hold = Some(button.to_owned());
        self
    }

    /// The case, with `check` as the sign that the command ran.
    pub(super) fn check(mut self, check: Check) -> Case {
        self.check = Some(check);
        self
    }

    /// Whether the case has a check.
    pub(super) fn has_check(&self) -> bool {
        self.check.is_some()
    }

    /// Whether the command ran, per the check. A case with no check never passes.
    pub(super) fn passes(&self, shell: &Shell, before: &Before) -> bool {
        self.check.is_some_and(|check| check(shell, before))
    }
}

/// One case for every command that is not internal: the shell's rows, then the pattern rows,
/// the sewing rows, the scene rows, the simulation rows, the 3D view rows, the view rows and the canvas rows.
pub(super) fn cases() -> Vec<Case> {
    let mut all = shell::cases();
    all.extend(pattern::cases());
    all.extend(sewing::cases());
    all.extend(scene::cases());
    all.extend(sim::cases());
    all.extend(view3d::cases());
    all.extend(view::cases());
    all.extend(canvas::cases());
    all
}

/// The number of objects in the active document, or `None` with no document open.
fn objects(shell: &Shell) -> Option<usize> {
    let open = shell.app().session().active_document()?;
    Some(open.editor().document().len())
}

/// Clicks the menu entry of `command`, opening each menu and submenu by a click.
///
/// Every label after the menu title must be in an open menu before it is clicked, so a toolbar
/// button that shares the entry's label is never clicked in its place.
pub(super) fn click_menu(shell: &mut Shell, command: &str) {
    shell.close_menus();
    for (at, label) in shell.menu_path(command).iter().enumerate() {
        if at > 0 {
            assert!(
                shell.has_in_menu(label),
                "`{label}` is not in an open menu on the way to {command}"
            );
        }
        shell.click(label);
    }
}

/// The handles of the open documents, in the order the session lists them.
fn handles(shell: &Shell) -> Vec<DocumentHandle> {
    let documents = shell.app().session().documents();
    documents.map(|(handle, _)| handle).collect()
}

/// Opens two more documents, so three are open with the last active, then steps back twice so
/// the first is active.
fn first_of_three_active(shell: &mut Shell) {
    new_document(shell);
    new_document(shell);
    click_menu(shell, "shell.previous_document");
    click_menu(shell, "shell.previous_document");
}

/// Whether the second of the open documents is the active one.
fn middle_document_is_active(shell: &Shell) -> bool {
    let middle = handles(shell).get(1).copied();
    middle.is_some() && shell.app().session().active() == middle
}

/// The object the command added: the newest object, when the active document has one more
/// object than in `before`.
fn added_object<'a>(shell: &'a Shell, before: &Before) -> Option<&'a Object> {
    if objects(shell) != before.objects.map(|n| n + 1) {
        return None;
    }
    let open = shell.app().session().active_document()?;
    open.editor().document().objects().last()
}

/// Whether the command added an object of the kind `kind` whose parameter `name` is `value`,
/// when a parameter is given.
fn added(shell: &Shell, before: &Before, kind: &str, param: Option<(&str, Value)>) -> bool {
    let Some(object) = added_object(shell, before) else {
        return false;
    };
    let named = param.map(|(name, value)| (ParamName::new(name).unwrap(), value));
    object.kind().to_string() == kind
        && named.is_none_or(|(name, value)| object.value(&name) == Some(&value))
}

/// Whether the panel `panel` is shown now and was hidden in `before`, or the reverse, and no
/// other panel changed.
fn only_panel_toggled(shell: &Shell, before: &Before, panel: &str) -> bool {
    let panel = PanelId::parse(panel).unwrap();
    let now = shell.app().visible_panels();
    let others = |panels: &[PanelId]| -> Vec<PanelId> {
        panels.iter().filter(|p| **p != panel).cloned().collect()
    };
    now.contains(&panel) != before.panels.contains(&panel) && others(&now) == others(&before.panels)
}

/// Opens a second, unmodified document from the File menu.
pub(super) fn new_document(shell: &mut Shell) {
    click_menu(shell, "seamwright.new");
}

/// Adds a note to the active document from the Tools menu.
pub(super) fn add_note(shell: &mut Shell) {
    click_menu(shell, "pad.add_note");
}

/// Hides the notes panel from the View menu.
fn hide_notes(shell: &mut Shell) {
    click_menu(shell, &notes_toggle());
}

/// The id of the command that shows or hides the notes panel.
fn notes_toggle() -> String {
    toggle_panel_command(&PanelId::parse("pad.notes").unwrap()).to_string()
}

/// The id of the command that shows or hides the transform panel.
fn transform_toggle() -> String {
    toggle_panel_command(&PanelId::parse("canvas.transform").unwrap()).to_string()
}

/// The id of the command that shows or hides the objects panel.
fn objects_toggle() -> String {
    toggle_panel_command(&PanelId::parse("scene.objects").unwrap()).to_string()
}

/// The id of the command that shows or hides the properties panel.
fn properties_toggle() -> String {
    toggle_panel_command(&PanelId::parse("shell.properties").unwrap()).to_string()
}

/// Answers the next save picker with a file in the shell's folder named `name`, and returns it.
fn answer_save(shell: &Shell, dialogs: &FakeDialogs, name: &str) -> PathBuf {
    let path = shell.root().join(name);
    dialogs.answer_save(Some(path.clone()));
    path
}
