// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the preferences window, driven the way a user drives it: pointer clicks on the
//! menus and the window, and key presses.

use std::sync::Arc;

use seamwright_cmd::{Action, CommandId, KeyChord, Platform};
use seamwright_doc::{ParamValues, QualifiedName, Value};
use seamwright_sim::{ClothSolverDef, MachineTest, SOLVER_PROCESSOR, Solver, SolverChoice};

use crate::fixtures::{ClashMod, LimitedMod, Shell, scratch_dir, value_of};
use crate::prefs::{PREFERENCES_FILE, PREFERENCES_TAG, from_json};
use crate::settings_file::{SETTINGS_VERSION, SettingsFile, SettingsLoad};
use crate::{AppDirs, LengthUnit, PointerButton, Preferences, StringTable, ThemeChoice};

/// Opens the preferences window from the Edit menu and shows its page `page`, by clicking.
fn open_page(shell: &mut Shell, page: &str) {
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click(page);
}

/// The preferences as the file `preferences.json` of the shell's config folder holds them.
fn stored_prefs(shell: &Shell) -> Preferences {
    let path = AppDirs::at(shell.root()).config.join(PREFERENCES_FILE);
    match SettingsFile::new(path, PREFERENCES_TAG, SETTINGS_VERSION).load(from_json) {
        SettingsLoad::Loaded(preferences) => preferences,
        other => panic!("the preferences file was not saved: {other:?}"),
    }
}

/// Filters the keyboard page to the Quit action and starts capturing a new shortcut for it. The
/// filter keeps the row on screen however many commands are registered.
fn start_quit_capture(shell: &mut Shell) {
    shell.enter_value("Filter", "Quit");
    shell.click("Add Shortcut for Quit");
}

/// The label of the chord written `text`, as this platform shows it.
fn chord_label(text: &str) -> String {
    KeyChord::parse(text).unwrap().label(Platform::current())
}

/// The Edit menu opens the window with its five pages, and Escape closes it.
#[test]
fn preferences_open_from_the_edit_menu_with_five_pages() {
    let mut shell = Shell::start();
    shell.click("Edit");
    shell.click("Preferences…");
    for page in ["Appearance", "Language", "Units", "Keyboard", "Navigation"] {
        assert!(shell.has(page), "{page}");
    }
    shell.press("Escape");
    assert!(!shell.app().preferences_open());
}

/// The shortcut of the command opens the window.
#[test]
fn the_preferences_shortcut_opens_the_window() {
    let mut shell = Shell::start();
    shell.press("Mod+Comma");
    assert!(shell.app().preferences_open());
}

/// A theme chosen in the window is applied at once, saved, and used when the shell starts again.
#[test]
fn choosing_a_theme_applies_it_and_persists() {
    let mut shell = Shell::start();
    let root = shell.root().to_path_buf();
    open_page(&mut shell, "Appearance");
    shell.click("Light");
    assert!(!shell.is_dark());
    assert_eq!(stored_prefs(&shell).theme, ThemeChoice::Light);
    let shell = Shell::start_at(&root, |c| c);
    assert_eq!(shell.app().preferences().theme, ThemeChoice::Light);
    assert!(!shell.is_dark());
}

/// A language chosen in the window changes the strings on the next frame, and is saved.
#[test]
fn switching_language_applies_without_restart() {
    let root = scratch_dir();
    let json = r#"{"language":"xx","name":"Test language","strings":{"menu.file":"Xfile"}}"#;
    let xx = StringTable::parse(json).unwrap();
    let mut shell = Shell::start_at(&root, |c| c.with_string_table(xx));
    open_page(&mut shell, "Language");
    shell.click("Test language");
    assert!(shell.has("Xfile"));
    assert!(!shell.has("File"));
    assert_eq!(stored_prefs(&shell).language, "xx");
}

/// A length unit chosen in the window is the unit the property panel takes values in.
#[test]
fn units_change_the_property_panel() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", ParamValues::new());
    let ids = shell.select_all();
    open_page(&mut shell, "Units");
    shell.choose("Length", "Centimetres");
    shell.press("Escape");
    shell.enter_value("Width", "2");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(20.0));
    assert_eq!(stored_prefs(&shell).units.length, LengthUnit::Centimetre);
}

/// A chord another action has is not taken until the user agrees to replace it.
#[test]
fn adding_a_shortcut_that_is_taken_asks_before_replacing() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click("Add Shortcut for New");
    shell.press("Mod+S");
    assert!(shell.has(&format!("{} is already used by Save", chord_label("Mod+S"))));
    shell.click("Replace");
    let new = Action::Command(CommandId::parse("seamwright.new").unwrap());
    let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    let mod_s = KeyChord::parse("Mod+S").unwrap();
    assert_eq!(
        shell.app().session().keymap().lookup(&mod_s, None),
        Some(&new)
    );
    assert!(shell.app().session().keymap().chords_for(&save).is_empty());
    assert_eq!(stored_prefs(&shell).keymap.bound, [(mod_s, new)]);
}

/// While a chord is captured, a shortcut starts nothing, and cancelling the question leaves the
/// keymap as it was.
#[test]
fn capturing_a_shortcut_suspends_the_keymap_and_cancel_keeps_it() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 1);
    assert!(shell.has(&format!("{} is already used by New", chord_label("Mod+N"))));
    shell.click("Cancel");
    let mod_n = KeyChord::parse("Mod+N").unwrap();
    let new = Action::Command(CommandId::parse("seamwright.new").unwrap());
    assert_eq!(
        shell.app().session().keymap().lookup(&mod_n, None),
        Some(&new)
    );
}

/// Escape during a capture cancels the capture and leaves the window open.
#[test]
fn escape_cancels_a_capture_and_keeps_the_window() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    assert!(shell.has("Press the new shortcut, or Escape to cancel"));
    shell.press("Escape");
    assert!(!shell.has("Press the new shortcut, or Escape to cancel"));
    assert!(shell.app().preferences_open());
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
}

/// A shortcut is removed by its button, and every shortcut returns by the reset button.
#[test]
fn removing_and_resetting_shortcuts() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click(&format!("Remove {} from New", chord_label("Mod+N")));
    let mod_n = KeyChord::parse("Mod+N").unwrap();
    assert_eq!(shell.app().session().keymap().lookup(&mod_n, None), None);
    let new = Action::Command(CommandId::parse("seamwright.new").unwrap());
    assert_eq!(stored_prefs(&shell).keymap.unbound, [(mod_n, new)]);
    shell.click("Reset All Shortcuts");
    assert!(
        shell
            .app()
            .session()
            .keymap()
            .lookup(&mod_n, None)
            .is_some()
    );
    assert!(stored_prefs(&shell).keymap.is_empty());
}

/// A default shortcut that lost its chord to an earlier one is listed on the keyboard page.
#[test]
fn registry_conflicts_are_listed() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root, |c| c.with_mod(Box::new(ClashMod)));
    open_page(&mut shell, "Keyboard");
    let line = format!(
        "{}: New keeps it; Again has no shortcut",
        chord_label("Mod+N")
    );
    assert!(shell.has(&line));
}

/// A navigation modifier and button are edited with the checkboxes and lists, and two actions
/// with one gesture are reported.
#[test]
fn navigation_gestures_are_editable_and_conflicts_are_shown() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Navigation");
    shell.choose("Button for Orbit", "Middle Button");
    assert!(shell.has("Pan and Orbit use the same gesture"));
    let stored = stored_prefs(&shell).navigation;
    assert_eq!(stored.orbit, stored.pan);
    shell.click("Shift for Orbit");
    assert!(
        stored_prefs(&shell)
            .navigation
            .orbit
            .unwrap()
            .modifiers
            .shift
    );
    shell.choose("Button for Zoom", "Primary Button");
    let zoom = stored_prefs(&shell).navigation.zoom;
    assert_eq!(
        zoom.map(|gesture| gesture.button),
        Some(PointerButton::Primary)
    );
}

/// The Navigation page's checkbox turns the side-camera orbit switch on and off.
#[test]
fn the_navigation_page_toggles_the_orbit_side_switch() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Navigation");
    let label = "Orbiting a side view switches to the Free camera";
    shell.click(label);
    assert!(stored_prefs(&shell).navigation.orbit_side_switches_free);
    shell.click(label);
    assert!(!stored_prefs(&shell).navigation.orbit_side_switches_free);
}

/// A frame rate cap typed on the Appearance page is saved, and a cap past the range is held to
/// the nearest end of it.
#[test]
fn the_frame_rate_cap_field_sets_the_preference() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Appearance");
    let label = "Frame rate limit (frames per second)";
    assert_eq!(shell.app().preferences().frame_rate_cap, 60);
    shell.enter_value(label, "120");
    assert_eq!(shell.app().preferences().frame_rate_cap, 120);
    assert_eq!(stored_prefs(&shell).frame_rate_cap, 120);
    shell.enter_value(label, "5");
    assert_eq!(stored_prefs(&shell).frame_rate_cap, 10);
}

/// A drag on the frame rate cap field shows the dragged value and changes the preference when
/// the button is let go, not while it is held.
#[test]
fn a_drag_on_the_frame_rate_cap_field_sets_the_preference_when_it_ends() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Appearance");
    let label = "Frame rate limit (frames per second)";
    let end = shell.hold_drag(label, 40.0, 4);
    assert_eq!(shell.app().preferences().frame_rate_cap, 60);
    let shown = shell.control_value(label);
    assert!(
        shown.as_deref().is_some_and(|text| text != "60"),
        "{shown:?}"
    );
    shell.let_go(end);
    let cap = shell.app().preferences().frame_rate_cap;
    assert!(cap > 60, "{cap}");
    assert_eq!(stored_prefs(&shell).frame_rate_cap, cap);
}

/// The Simulation page's check box turns the resume preference on and off.
#[test]
fn the_resume_simulation_box_sets_the_preference() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Simulation");
    let label = "Resume simulation after a 2D edit";
    assert!(!shell.app().preferences().resume_simulation);
    shell.click(label);
    assert!(stored_prefs(&shell).resume_simulation);
    shell.click(label);
    assert!(!stored_prefs(&shell).resume_simulation);
}

/// The solver every test entry starts: the processor's.
fn test_solver() -> ClothSolverDef {
    ClothSolverDef {
        id: QualifiedName::parse("test.solver").unwrap(),
        label: "Test solver".to_owned(),
        test: Arc::new(|| MachineTest::Usable),
        prefer_from: |_| None,
        start: Arc::new(|scene, settings| Box::new(Solver::with_settings(scene, settings))),
    }
}

/// The Simulation page's solver list holds Automatic and every registered solver, and the one
/// clicked is the running program's choice and is kept for the next start.
#[test]
fn the_cloth_solver_list_holds_automatic_and_the_registered_solvers() {
    let root = scratch_dir();
    let start = || Shell::start_at(&root, |c| c.with_cloth_solver(test_solver()));
    let mut shell = start();
    open_page(&mut shell, "Simulation");
    assert!(!shell.has("Automatic"), "the closed list shows no entry");
    shell.click("Cloth solver");
    for solver in ["Automatic", "Processor", "Test solver"] {
        assert!(shell.has(solver), "{solver}");
    }
    shell.click("Processor");
    let processor = SolverChoice::Solver(QualifiedName::parse(SOLVER_PROCESSOR).unwrap());
    assert_eq!(shell.app().sim().solver_choice(), processor);
    assert_eq!(shell.app().preferences().cloth_solver, processor);
    drop(shell);
    assert_eq!(start().app().sim().solver_choice(), processor);
}

/// The solver list says in its tooltip what Automatic does and when a change counts.
#[test]
fn the_cloth_solver_list_has_a_tooltip() {
    let tooltip = "Automatic uses a separate graphics card for large garments. \
                   A change counts from the next time you start Simulate.";
    let mut shell = Shell::start();
    open_page(&mut shell, "Simulation");
    assert_eq!(shell.texts_drawn(tooltip), 0);
    let list = shell.rect_of("Cloth solver").center();
    shell.hover(list);
    for _ in 0..8 {
        shell.step();
    }
    assert_eq!(shell.texts_drawn(tooltip), 1);
}

/// A preferences file that could not be read is not written after changes.
#[test]
fn an_unwritable_preferences_file_is_left_alone_after_changes() {
    let root = scratch_dir();
    let path = AppDirs::at(&root).config.join(PREFERENCES_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    let mut shell = Shell::start_at(&root, |c| c);
    open_page(&mut shell, "Appearance");
    shell.click("Light");
    assert!(!shell.is_dark());
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}

/// The label shown while a chord is being captured.
const PRESS_KEYS: &str = "Press the new shortcut, or Escape to cancel";

/// The line shown when a key that moves between or presses the controls is pressed during a capture.
const KEY_RESERVED: &str = "Enter and Tab cannot be shortcuts";

/// Changing the page ends a capture: the next key press binds nothing, and shortcuts work.
#[test]
fn changing_the_page_ends_a_capture() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    shell.click("Units");
    shell.press("J");
    let free = KeyChord::parse("J").unwrap();
    assert_eq!(shell.app().session().keymap().lookup(&free, None), None);
    shell.click("Keyboard");
    assert!(!shell.has(PRESS_KEYS));
    shell.press("Mod+N");
    assert_eq!(shell.app().session().documents().count(), 2);
}

/// Changing the page drops a pending question about a chord another action has.
#[test]
fn changing_the_page_drops_the_taken_question() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    shell.press("Mod+N");
    let line = format!("{} is already used by New", chord_label("Mod+N"));
    assert!(shell.has(&line));
    shell.click("Units");
    shell.click("Keyboard");
    assert!(!shell.has(&line));
    assert!(!shell.has("Replace"));
}

/// Enter and Tab move between and press the focused controls, so a capture ignores them, says so
/// and keeps waiting.
#[test]
fn a_capture_ignores_the_keys_that_activate_a_button() {
    for key in ["Enter", "Tab"] {
        let mut shell = Shell::start();
        open_page(&mut shell, "Keyboard");
        start_quit_capture(&mut shell);
        assert!(!shell.has(KEY_RESERVED), "{key}");
        shell.press(key);
        let chord = KeyChord::parse(key).unwrap();
        assert_eq!(
            shell.app().session().keymap().lookup(&chord, None),
            None,
            "{key}"
        );
        assert!(shell.has(KEY_RESERVED), "{key}");
        assert!(shell.has(PRESS_KEYS), "{key}");
        shell.press("J");
        let free = KeyChord::parse("J").unwrap();
        let quit = Action::Command(CommandId::parse("shell.quit").unwrap());
        assert_eq!(
            shell.app().session().keymap().lookup(&free, None),
            Some(&quit)
        );
        assert!(!shell.has(KEY_RESERVED), "{key}");
    }
}

/// Space is a chord like any other: capturing it for Quit asks about Simulate, which has it.
#[test]
fn a_capture_accepts_space() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    start_quit_capture(&mut shell);
    shell.press("Space");
    assert!(!shell.has(KEY_RESERVED));
    assert!(shell.has(&format!(
        "{} is already used by Simulate",
        chord_label("Space")
    )));
}

/// A limited shortcut shows its panel, and a chord is taken only by an action with the same limit.
#[test]
fn a_limited_shortcut_shows_its_panel_and_is_checked_by_its_limit() {
    let mut shell = Shell::start_owned(|c| c.with_mod(Box::new(LimitedMod::default())));
    open_page(&mut shell, "Keyboard");
    shell.enter_value("Filter", "Limited");
    let face = format!("{} in Limited View", chord_label("W"));
    assert_eq!(shell.texts_drawn(&face), 1);
    assert!(shell.has(&format!("Remove {} from Limited Act", chord_label("W"))));
    shell.click("Add Shortcut for Limited Other");
    shell.press("W");
    assert!(shell.has(&format!(
        "{} is already used by Limited Act",
        chord_label("W")
    )));
    shell.click("Cancel");
    shell.enter_value("Filter", "Quit");
    start_quit_capture(&mut shell);
    shell.press("W");
    assert!(shell.has(&format!(
        "{} is already used by Walk Pieces",
        chord_label("W")
    )));
}

/// Capturing a chord the action already has changes nothing and ends the capture.
#[test]
fn capturing_a_chord_the_action_has_changes_nothing() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Keyboard");
    shell.click("Add Shortcut for New");
    shell.press("Mod+N");
    let mod_n = KeyChord::parse("Mod+N").unwrap();
    let new = Action::Command(CommandId::parse("seamwright.new").unwrap());
    assert_eq!(
        shell.app().session().keymap().lookup(&mod_n, None),
        Some(&new)
    );
    assert!(!shell.has(PRESS_KEYS));
    assert!(!shell.has("Replace"));
    assert_eq!(shell.app().session().documents().count(), 1);
}

/// The window's close button closes it.
#[test]
fn the_close_button_closes_the_window() {
    let mut shell = Shell::start();
    open_page(&mut shell, "Appearance");
    assert!(shell.app().preferences_open());
    shell.click("Close window");
    assert!(!shell.app().preferences_open());
}
