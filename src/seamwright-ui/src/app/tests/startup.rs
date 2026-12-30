// SPDX-License-Identifier: GPL-3.0-only
//! Tests for what the shell holds and shows when it starts.

use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};

use crate::app::window_icon;
use crate::fixtures::{Shell, scratch_dir};
use crate::prefs::{self, PREFERENCES_FILE, PREFERENCES_TAG};
use crate::settings_file::{SETTINGS_VERSION, SettingsFile};
use crate::{AppDirs, KeymapOverrides, Preferences, StringTable};

/// The chord `text`.
fn chord(text: &str) -> KeyChord {
    KeyChord::parse(text).unwrap()
}

/// Writes `preferences` as the preferences file of the per-user folders under `root`.
fn save_preferences(root: &std::path::Path, preferences: &Preferences) {
    let path = AppDirs::at(root).config.join(PREFERENCES_FILE);
    let file = SettingsFile::new(path, PREFERENCES_TAG, SETTINGS_VERSION);
    file.save(prefs::to_json(preferences)).unwrap();
}

/// The committed window icon is a square bitmap 256 pixels on a side.
#[test]
fn the_window_icon_is_a_square_of_256_pixels() {
    let icon = window_icon();
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}

/// A new shell has one empty document with no file, and says so in its status bar.
#[test]
fn the_shell_starts_with_one_empty_untitled_document() {
    let shell = Shell::start();
    let s = shell.app().session();
    assert_eq!(s.documents().count(), 1);
    assert!(s.active_document().unwrap().editor().document().is_empty());
    assert!(shell.has("Untitled"));
    assert!(shell.has("Ready"));
    assert!(!shell.app().should_close());
}

/// The built-in commands, tools and test mods give no two actions one chord and one limit, on
/// any of the three systems.
#[test]
fn the_default_keymap_has_no_clash_on_any_system() {
    let shell = Shell::start();
    let registry = shell.app().session().registry();
    for platform in [Platform::Windows, Platform::MacOs, Platform::Linux] {
        let (_, conflicts) = Keymap::from_registry(registry, platform);
        assert!(conflicts.is_empty(), "{platform:?}: {conflicts:?}");
    }
}

/// The keymap changes saved in the preferences file are in force from the start.
#[test]
fn preferences_on_disk_set_the_keymap_at_start() {
    let root = scratch_dir();
    let prefs = Preferences {
        keymap: KeymapOverrides {
            unbound: vec![(
                chord("Mod+N"),
                Action::Command(CommandId::parse("seamwright.new").unwrap()),
            )],
            ..KeymapOverrides::default()
        },
        ..Preferences::default()
    };
    save_preferences(&root, &prefs);
    let shell = Shell::start_at(&root, |c| c);
    assert_eq!(
        shell.app().session().keymap().lookup(&chord("Mod+N"), None),
        None
    );
    assert_eq!(shell.app().preferences(), &prefs);
}

/// A preferences file that cannot be read is named in the status bar, the defaults are used,
/// and the file stays as it is.
#[test]
fn an_unreadable_preferences_file_is_named_and_kept() {
    let root = scratch_dir();
    let path = AppDirs::at(&root).config.join(PREFERENCES_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{broken").unwrap();
    let shell = Shell::start_at(&root, |c| c);
    assert!(
        shell.status().contains(PREFERENCES_FILE),
        "{}",
        shell.status()
    );
    assert!(shell.has(&shell.status()));
    assert_eq!(shell.app().preferences(), &Preferences::default());
    assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
}

/// A saved language that has a table becomes the active one, and its text is what is drawn.
#[test]
fn a_saved_language_with_a_table_is_shown_from_the_start() {
    let root = scratch_dir();
    let prefs = Preferences {
        language: "xx".into(),
        ..Preferences::default()
    };
    save_preferences(&root, &prefs);
    let table = r#"{"language": "xx", "name": "Test", "strings": {"status.ready": "Bereit"}}"#;
    let table = StringTable::parse(table).unwrap();
    let shell = Shell::start_at(&root, |c| c.with_string_table(table));
    assert_eq!(shell.app().strings().language(), "xx");
    assert!(shell.has("Bereit"));
    assert!(!shell.has("Ready"));
}

/// A saved language with no table leaves English active and keeps the saved choice.
#[test]
fn a_saved_language_with_no_table_falls_back_to_english() {
    let root = scratch_dir();
    let prefs = Preferences {
        language: "zz".into(),
        ..Preferences::default()
    };
    save_preferences(&root, &prefs);
    let shell = Shell::start_at(&root, |c| c);
    assert_eq!(shell.app().strings().language(), "en");
    assert_eq!(shell.app().preferences(), &prefs);
}
