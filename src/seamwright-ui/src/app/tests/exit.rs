// SPDX-License-Identifier: GPL-3.0-only
//! The exit tests of the application shell: an empty document opens, saves and reloads, and
//! every command of the registry runs from the menu, from the command palette and from a
//! shortcut.
//!
//! The tests act only as a person does: positional pointer clicks on controls found in the
//! accessibility tree, typed text, and key presses. Each route runs in the default window and in
//! a small window. The shortcut route binds its spare chord for a command with no default chord
//! through the keymap API, not by a click or a key, so it does not show that a user can set a
//! chord. The routes touch menu entries, palette text, prompt fields and keys; they do
//! not check that a toolbar or panel control stays reachable in a small window. The one test of a
//! covered control is the probe at the end, which shows that a click on a toolbar button under a
//! dialog runs nothing, in both window sizes.

use std::collections::BTreeSet;
use std::path::PathBuf;

use seamwright_cmd::{Action, CommandId, DocumentHandle, KeyChord, PanelId};
use seamwright_doc::{Object, ParamName, Value};

use crate::fixtures::{FakeDialogs, Shell};
use crate::shell_mod::toggle_panel_command;

/// The window size, in logical pixels, of the small-window runs.
const SMALL_WINDOW: (f32, f32) = (800.0, 600.0);

/// What a case does to a fresh shell before the command runs.
type Setup = fn(&mut Shell, &FakeDialogs);

/// Whether the shell shows the command's effect, given the snapshot taken after the setup.
type Check = fn(&Shell, &Before) -> bool;

/// A snapshot of the parts of the shell a command can change.
struct Before {
    /// The number of open documents.
    documents: usize,
    /// The file of the active document, or `None` with no document or no file.
    path: Option<PathBuf>,
    /// The number of objects in the active document, or `None` with no document open.
    objects: Option<usize>,
    /// The number of steps the active document can undo, or `None` with no document open.
    undo_len: Option<usize>,
    /// Whether the active document has unsaved changes, or `None` with no document open.
    modified: Option<bool>,
    /// The panels that are shown.
    panels: Vec<PanelId>,
    /// The panel that has the panel focus.
    focused: Option<PanelId>,
    /// The names of the saved layouts.
    layouts: Vec<String>,
    /// Whether the command palette is open.
    palette: bool,
    /// Whether the preferences window is open.
    preferences: bool,
    /// Whether the close dialog is open.
    close_dialog: bool,
    /// Whether the quit dialog is open.
    quit_dialog: bool,
    /// Whether the window is to close.
    closing: bool,
}

impl Before {
    /// The snapshot of `shell` now.
    fn of(shell: &Shell) -> Before {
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
        }
    }
}

/// One command, how to get a fresh shell ready for it, and the sign that it ran.
struct Case {
    /// The id of the command.
    command: String,
    /// Gets a fresh shell ready for the command.
    setup: Setup,
    /// Whether the command ran, given the snapshot taken after the setup.
    check: Check,
    /// The value for each labelled parameter of the prompt the command opens, if it opens one.
    answers: &'static [(&'static str, &'static str)],
}

impl Case {
    /// A case of `command` that opens no prompt.
    fn new(command: &str, setup: Setup, check: Check) -> Case {
        Case {
            command: command.to_owned(),
            setup,
            check,
            answers: &[],
        }
    }

    /// The case, with `answers` for the prompt the command opens.
    fn answering(mut self, answers: &'static [(&'static str, &'static str)]) -> Case {
        self.answers = answers;
        self
    }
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
fn click_menu(shell: &mut Shell, command: &str) {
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
fn new_document(shell: &mut Shell) {
    click_menu(shell, "seamwright.new");
}

/// Adds a note to the active document from the Tools menu.
fn add_note(shell: &mut Shell) {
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

/// A case that needs no setup.
fn nothing(_shell: &mut Shell, _dialogs: &FakeDialogs) {}

/// One case for every command that is not internal, in registry order.
fn cases() -> Vec<Case> {
    vec![
        Case::new("seamwright.new", nothing, |s, b| {
            s.app().session().documents().count() == b.documents + 1
        }),
        Case::new(
            "seamwright.open",
            |s, d| {
                let path = answer_save(s, d, "open_me.seamwright");
                s.press("Mod+S");
                d.answer_open(Some(path));
            },
            |s, b| {
                let opened = s.root().join("open_me.seamwright");
                s.app().session().documents().count() == b.documents + 1
                    && Before::of(s).path == Some(opened)
            },
        ),
        Case::new(
            "seamwright.save",
            |s, d| {
                add_note(s);
                answer_save(s, d, "saved.seamwright");
            },
            |s, b| {
                let now = Before::of(s);
                b.modified == Some(true) && now.modified == Some(false) && now.path.is_some()
            },
        ),
        Case::new(
            "seamwright.save_as",
            |s, d| {
                answer_save(s, d, "saved_as.seamwright");
            },
            |s, b| b.path.is_none() && Before::of(s).path.is_some(),
        ),
        Case::new(
            "seamwright.close",
            |s, _| new_document(s),
            |s, b| {
                let documents = s.app().session().documents().count();
                documents + 1 == b.documents && !b.close_dialog && !s.app().close_asked()
            },
        ),
        Case::new(
            "seamwright.undo",
            |s, _| add_note(s),
            |s, b| {
                let undo_len = Before::of(s).undo_len;
                undo_len.map(|n| n + 1) == b.undo_len && objects(s).map(|n| n + 1) == b.objects
            },
        ),
        Case::new(
            "seamwright.redo",
            |s, _| {
                add_note(s);
                s.press("Mod+Z");
            },
            |s, b| {
                let undo_len = Before::of(s).undo_len;
                undo_len == b.undo_len.map(|n| n + 1) && objects(s) == b.objects.map(|n| n + 1)
            },
        ),
        Case::new("shell.command_palette", nothing, |s, b| {
            !b.palette && s.app().palette_labels().is_some()
        }),
        Case::new("shell.preferences", nothing, |s, b| {
            !b.preferences && s.app().preferences_open()
        }),
        Case::new("shell.quit", nothing, |s, b| {
            !b.closing && !b.quit_dialog && s.app().should_close() && !s.app().quit_asked()
        }),
        Case::new(
            "shell.next_document",
            |s, _| first_of_three_active(s),
            |s, _| middle_document_is_active(s),
        ),
        Case::new(
            "shell.previous_document",
            |s, _| {
                new_document(s);
                new_document(s);
            },
            |s, _| middle_document_is_active(s),
        ),
        Case::new(
            "shell.reset_layout",
            |s, _| hide_notes(s),
            |s, b| s.app().visible_panels().len() == b.panels.len() + 1,
        ),
        Case::new("shell.save_layout", nothing, |s, b| {
            b.layouts.is_empty() && s.app().layout_names() == ["mine"]
        })
        .answering(&[("Name", "mine")]),
        Case::new(
            "shell.use_layout",
            |s, _| {
                click_menu(s, "shell.save_layout");
                s.answer_prompt(&[("Name", "mine")]);
                hide_notes(s);
            },
            |s, b| s.app().visible_panels().len() == b.panels.len() + 1,
        )
        .answering(&[("Name", "mine")]),
        Case::new("shell.focus_next_panel", nothing, |s, b| {
            s.app().focused_panel() != b.focused
        }),
        Case::new(&notes_toggle(), nothing, |s, b| {
            only_panel_toggled(s, b, "pad.notes")
        }),
        Case::new(&properties_toggle(), nothing, |s, b| {
            only_panel_toggled(s, b, "shell.properties")
        }),
        Case::new("pad.add_note", nothing, |s, b| {
            added(s, b, "pad.note", None)
        }),
        Case::new("pad.add_pin", nothing, |s, b| added(s, b, "pad.pin", None)),
        Case::new("pad.fail", nothing, |s, _| {
            s.status().starts_with("Fail failed")
        }),
        Case::new("pad.label_file", nothing, |s, b| {
            let title = Some(("title", Value::Text("tag".into())));
            added(s, b, "pad.note", title)
        })
        .answering(&[("File", "note.txt"), ("Label", "tag")]),
        Case::new("pad.style_note", nothing, |s, b| {
            let style = Some(("style", Value::Choice("bold".into())));
            added(s, b, "pad.note", style)
        })
        .answering(&[("Style", "Bold")]),
    ]
}

/// A shell with file pickers, in a window of `size` logical pixels, or the default window.
fn start(size: Option<(f32, f32)>) -> (Shell, FakeDialogs) {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    if let Some((width, height)) = size {
        shell.resize(width, height);
    }
    (shell, dialogs)
}

/// Fills in the prompt the command opened, if one is open.
fn answer_if_prompted(shell: &mut Shell, case: &Case) {
    if shell.prompt_open() {
        shell.answer_prompt(case.answers);
    }
}

/// Runs the command of every case from its menu entry, reached by clicks.
fn commands_run_from_the_menu(size: Option<(f32, f32)>) {
    for case in cases() {
        let (mut shell, dialogs) = start(size);
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        click_menu(&mut shell, &case.command);
        answer_if_prompted(&mut shell, &case);
        assert!(
            (case.check)(&shell, &before),
            "{} from the menu in {size:?}",
            case.command
        );
    }
}

/// Runs the command of every case from the palette: open it with its shortcut, type the name,
/// press Enter.
fn commands_run_from_the_palette(size: Option<(f32, f32)>) {
    for case in cases() {
        let (mut shell, dialogs) = start(size);
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        let label = shell.palette_label(&case.command);
        shell.press("Mod+Shift+P");
        shell.type_text(&label);
        let top = shell.app().palette_labels().unwrap()[0].clone();
        assert_eq!(top, label, "{} in {size:?}", case.command);
        let typed = shell.app().palette_labels();
        shell.press("Enter");
        assert_ne!(
            shell.app().palette_labels(),
            typed,
            "Enter changed nothing for {} in {size:?}",
            case.command
        );
        answer_if_prompted(&mut shell, &case);
        assert!(
            (case.check)(&shell, &before),
            "{} from the palette in {size:?}",
            case.command
        );
    }
}

/// Runs the command of every case from its shortcut. A command with no shortcut gets a spare
/// one first.
fn commands_run_from_a_shortcut(size: Option<(f32, f32)>) {
    let spare: Vec<KeyChord> = ('A'..='Z')
        .map(|c| KeyChord::parse(&format!("Mod+Alt+Shift+{c}")).unwrap())
        .collect();
    for (i, case) in cases().into_iter().enumerate() {
        let (mut shell, dialogs) = start(size);
        let id = CommandId::parse(&case.command).unwrap();
        let action = Action::Command(id);
        let chord = match shell.app().session().keymap().chords_for(&action).first() {
            Some(chord) => *chord,
            None => {
                let keymap = shell.app_mut().session_mut().keymap_mut();
                keymap.bind(spare[i], action.clone());
                spare[i]
            }
        };
        (case.setup)(&mut shell, &dialogs);
        let before = Before::of(&shell);
        shell.press(&chord.to_string());
        answer_if_prompted(&mut shell, &case);
        assert!(
            (case.check)(&shell, &before),
            "{} from {chord} in {size:?}",
            case.command
        );
    }
}

/// An empty document is saved by its shortcut and opened again by the File menu; the copy is
/// empty, has no warnings and is not modified.
fn empty_document_round_trips(size: Option<(f32, f32)>) {
    let (mut shell, dialogs) = start(size);
    let path = shell.root().join("empty.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    dialogs.answer_open(Some(path.clone()));
    click_menu(&mut shell, "seamwright.open");
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 2);
    let reopened = s.active_document().unwrap();
    assert!(reopened.editor().document().is_empty());
    assert!(reopened.load_warnings().is_empty());
    assert!(!reopened.editor().is_modified());
    assert_eq!(reopened.path(), Some(path.as_path()));
}

/// An empty document opens, saves and reloads in the default window.
#[test]
fn an_empty_document_opens_saves_and_reloads() {
    empty_document_round_trips(None);
}

/// An empty document opens, saves and reloads in the small window.
#[test]
fn an_empty_document_opens_saves_and_reloads_in_a_small_window() {
    empty_document_round_trips(Some(SMALL_WINDOW));
}

/// Every command that is not internal has a case, and no case names another command.
#[test]
fn every_listed_command_has_an_exit_case() {
    let (shell, _) = Shell::start_with_dialogs();
    let registry = shell.app().session().registry();
    let listed: BTreeSet<String> = registry
        .commands()
        .filter(|c| !c.internal)
        .map(|c| c.id.to_string())
        .collect();
    let covered: BTreeSet<String> = cases().into_iter().map(|c| c.command).collect();
    assert_eq!(listed, covered);
}

/// Every command runs from the menu in the default window.
#[test]
fn every_command_runs_from_the_menu() {
    commands_run_from_the_menu(None);
}

/// Every command runs from the menu in the small window.
#[test]
fn every_command_runs_from_the_menu_in_a_small_window() {
    commands_run_from_the_menu(Some(SMALL_WINDOW));
}

/// Every command runs from the palette in the default window.
#[test]
fn every_command_runs_from_the_palette() {
    commands_run_from_the_palette(None);
}

/// Every command runs from the palette in the small window.
#[test]
fn every_command_runs_from_the_palette_in_a_small_window() {
    commands_run_from_the_palette(Some(SMALL_WINDOW));
}

/// Every command runs from a shortcut in the default window.
#[test]
fn every_command_runs_from_a_shortcut() {
    commands_run_from_a_shortcut(None);
}

/// Every command runs from a shortcut in the small window.
#[test]
fn every_command_runs_from_a_shortcut_in_a_small_window() {
    commands_run_from_a_shortcut(Some(SMALL_WINDOW));
}

/// The harness can fail: a click on the New toolbar button adds a document, and the same click
/// with the quit dialog open lands on the dialog's backdrop and adds none.
fn covered_click_runs_nothing(size: Option<(f32, f32)>) {
    let (mut shell, _) = start(size);
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
    add_note(&mut shell);
    click_menu(&mut shell, "shell.quit");
    assert!(shell.app().quit_asked());
    shell.click("New");
    assert_eq!(shell.app().session().documents().count(), 2);
    assert!(shell.app().quit_asked());
}

/// A click on a control behind a dialog runs nothing in the default window.
#[test]
fn a_click_on_a_control_behind_a_dialog_runs_nothing() {
    covered_click_runs_nothing(None);
}

/// A click on a control behind a dialog runs nothing in the small window.
#[test]
fn a_click_on_a_control_behind_a_dialog_runs_nothing_in_a_small_window() {
    covered_click_runs_nothing(Some(SMALL_WINDOW));
}
