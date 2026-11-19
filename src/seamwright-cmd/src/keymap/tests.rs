// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the keymap: defaults from the registry, conflicts, edits and platform folding.

use super::*;
use crate::fixtures::{ClashMod, GeoMod, cmd};
use crate::{CommandDef, Mod, Registrar, RegistryError};

/// Registers a command whose default shortcut holds the Control key.
struct ControlMod;

impl Mod for ControlMod {
    fn namespace(&self) -> &str {
        "control"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(
            CommandDef::new(
                cmd("control.add"),
                "Control add",
                |_context, _params| Ok(()),
            )
            .with_shortcut(KeyChord::parse("Ctrl+Shift+N").unwrap()),
        )
    }
}

/// A command's default shortcut is bound in the keymap built from the registry.
#[test]
fn defaults_come_from_registered_shortcuts() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let (keymap, conflicts) = Keymap::from_registry(&registry, Platform::current());
    let chord = KeyChord::parse("Mod+Shift+N").unwrap();
    assert_eq!(
        keymap.lookup(&chord),
        Some(&Action::Command(cmd("geo.add_note")))
    );
    assert!(conflicts.is_empty());
    assert_eq!(keymap.platform(), Platform::current());
}

/// Of two defaults on one chord the first registered keeps it, and the other is reported.
#[test]
fn conflicting_defaults_keep_the_first_and_are_reported() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod, &ClashMod]).unwrap();
    let (keymap, conflicts) = Keymap::from_registry(&registry, Platform::current());
    let chord = KeyChord::parse("Mod+Shift+N").unwrap();
    assert_eq!(
        keymap.lookup(&chord),
        Some(&Action::Command(cmd("geo.add_note")))
    );
    assert_eq!(
        conflicts,
        vec![KeymapConflict {
            chord,
            kept: Action::Command(cmd("geo.add_note")),
            dropped: Action::Command(cmd("clash.add"))
        }]
    );
}

/// Binding replaces what a chord starts, and unbinding leaves the chord free.
#[test]
fn bind_and_unbind_override_defaults() {
    let mut keymap = Keymap::default();
    let chord = KeyChord::parse("Mod+K").unwrap();
    assert_eq!(
        keymap.bind(chord, Action::Command(cmd("geo.add_note"))),
        None
    );
    assert_eq!(
        keymap.bind(chord, Action::Command(cmd("geo.never"))),
        Some(Action::Command(cmd("geo.add_note")))
    );
    assert_eq!(
        keymap.chords_for(&Action::Command(cmd("geo.never"))),
        vec![chord]
    );
    assert_eq!(
        keymap.unbind(&chord),
        Some(Action::Command(cmd("geo.never")))
    );
    assert_eq!(keymap.lookup(&chord), None);
}

/// A Control chord and the same main-key chord are two bindings on macOS and one elsewhere.
#[test]
fn control_chords_are_one_binding_with_command_chords_on_windows_and_linux() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod, &ControlMod]).unwrap();
    let ctrl = KeyChord::parse("Ctrl+Shift+N").unwrap();
    let command = KeyChord::parse("Mod+Shift+N").unwrap();
    let (mac, mac_conflicts) = Keymap::from_registry(&registry, Platform::MacOs);
    assert!(mac_conflicts.is_empty());
    assert_eq!(
        mac.lookup(&ctrl),
        Some(&Action::Command(cmd("control.add")))
    );
    assert_eq!(
        mac.lookup(&command),
        Some(&Action::Command(cmd("geo.add_note")))
    );
    for platform in [Platform::Windows, Platform::Linux] {
        let (keymap, conflicts) = Keymap::from_registry(&registry, platform);
        assert_eq!(
            conflicts,
            vec![KeymapConflict {
                chord: command,
                kept: Action::Command(cmd("geo.add_note")),
                dropped: Action::Command(cmd("control.add"))
            }]
        );
        assert_eq!(
            keymap.lookup(&ctrl),
            Some(&Action::Command(cmd("geo.add_note")))
        );
        assert_eq!(
            keymap.chords_for(&Action::Command(cmd("geo.add_note"))),
            vec![command]
        );
        let mut edited = keymap.clone();
        assert_eq!(
            edited.unbind(&ctrl),
            Some(Action::Command(cmd("geo.add_note")))
        );
        assert_eq!(edited.lookup(&command), None);
    }
}

/// A chord bound with the Control key is stored as the main-key chord on Linux.
#[test]
fn stored_chords_are_normalized_for_the_platform() {
    let mut keymap = Keymap::new(Platform::Linux);
    let tool = Action::Tool(ToolId::parse("geo.segment").unwrap());
    let chord = KeyChord::parse("Ctrl+L").unwrap();
    assert_eq!(keymap.bind(chord, tool.clone()), None);
    let stored: Vec<_> = keymap.bindings().collect();
    assert_eq!(stored, [(&KeyChord::parse("Mod+L").unwrap(), &tool)]);
}
