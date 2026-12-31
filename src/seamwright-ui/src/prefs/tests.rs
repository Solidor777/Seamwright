// SPDX-License-Identifier: GPL-3.0-only
//! Tests for preferences: the JSON body, refused fields and keymap overrides.

use std::sync::Arc;

use seamwright_cmd::builtin::builtin_registry;
use seamwright_cmd::{CommandId, Key, Modifiers, PanelId, Platform};
use seamwright_doc::QualifiedName;
use seamwright_sim::{SOLVER_PROCESSOR, SolverChoice};

use super::json::{PREFERENCES_FILE, PREFERENCES_TAG, from_json, to_json};
use super::*;
use crate::fixtures::{LimitedMod, Shell, scratch_dir};
use crate::settings_file::{SETTINGS_VERSION, SettingsFile, SettingsLoad};
use crate::{AngleUnit, DragGesture, LengthUnit, PointerButton, WheelAction};

/// The chord `text`.
fn chord(text: &str) -> KeyChord {
    KeyChord::parse(text).unwrap()
}

/// The action that runs the command `id`.
fn command(id: &str) -> Action {
    Action::Command(CommandId::parse(id).unwrap())
}

/// Preferences with every field away from its default read back the same from their body.
#[test]
fn preferences_round_trip_through_json() {
    let zoom = DragGesture {
        button: PointerButton::Primary,
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
        held_key: Some(Key::Space),
    };
    let p = Preferences {
        theme: ThemeChoice::Dark,
        language: "xx".into(),
        units: DisplayUnits {
            length: LengthUnit::Inch,
            angle: AngleUnit::Radian,
        },
        keymap: KeymapOverrides {
            bound: vec![(chord("Mod+K"), command("seamwright.new"))],
            unbound: vec![(chord("Mod+S"), command("seamwright.save"))],
            unbound_chords: vec![chord("Mod+Q")],
        },
        navigation: NavigationMap {
            zoom: Some(zoom),
            wheel: WheelAction::Pan,
            ..NavigationMap::default()
        },
        resume_simulation: true,
        simulation_mode: SimMode::Animation,
        remote: RemotePreferences {
            on: true,
            keep_on: true,
            key: Some("k1".into()),
        },
        frame_rate_cap: 144,
        cloth_solver: SolverChoice::Solver(QualifiedName::parse(SOLVER_PROCESSOR).unwrap()),
        autosave_minutes: 1440,
        autosave_to: AutosaveTarget::ProjectFile,
        autosave_keep: Some(7),
        crash_copy_minutes: 1,
    };
    assert_eq!(from_json(&to_json(&p)), Ok(p));
}

/// A file without the remote-control choices reads them as off with no key, written choices read
/// back, and a malformed object is refused by name.
#[test]
fn remote_choices_default_to_off_and_round_trip() {
    let mut body = to_json(&Preferences::default());
    body.remove("remote");
    assert_eq!(
        from_json(&body).unwrap().remote,
        RemotePreferences::default()
    );
    let on = Preferences {
        remote: RemotePreferences {
            on: true,
            keep_on: false,
            key: Some("k1".into()),
        },
        ..Preferences::default()
    };
    let written = to_json(&on);
    assert_eq!(written["remote"]["key"], "k1");
    assert_eq!(from_json(&written), Ok(on));
    body.insert("remote".to_owned(), "yes".into());
    assert!(from_json(&body).unwrap_err().contains("remote"));
}

/// The side-camera orbit switch is written to the navigation object and read back.
#[test]
fn the_orbit_side_switch_round_trips() {
    let mut p = Preferences::default();
    p.navigation.orbit_side_switches_free = true;
    let body = to_json(&p);
    assert_eq!(body["navigation"]["orbit_side_switches_free"], true);
    assert_eq!(from_json(&body), Ok(p));
}

/// A file whose navigation object lacks the switch reads it as off and keeps its other values.
#[test]
fn a_preferences_file_without_the_orbit_side_switch_reads_it_as_off() {
    let mut p = Preferences::default();
    p.navigation.wheel = WheelAction::Pan;
    let mut body = to_json(&p);
    body.get_mut("navigation")
        .and_then(|navigation| navigation.as_object_mut())
        .unwrap()
        .remove("orbit_side_switches_free");
    let read = from_json(&body).unwrap();
    assert!(!read.navigation.orbit_side_switches_free);
    assert_eq!(read, p);
}

/// A file without the resume-simulation value reads it as off, a written value reads back, and
/// a value that is not a boolean is refused by name.
#[test]
fn resume_simulation_defaults_to_off_and_round_trips() {
    let mut body = to_json(&Preferences::default());
    body.remove("resume_simulation");
    assert!(!from_json(&body).unwrap().resume_simulation);
    let on = Preferences {
        resume_simulation: true,
        ..Preferences::default()
    };
    let written = to_json(&on);
    assert_eq!(written["resume_simulation"], true);
    assert_eq!(from_json(&written), Ok(on));
    body.insert("resume_simulation".to_owned(), "yes".into());
    assert!(from_json(&body).unwrap_err().contains("resume_simulation"));
}

/// A written solver choice reads back, a file without it reads as Automatic, and a value that is
/// not a text is refused by name.
#[test]
fn the_cloth_solver_is_kept_and_may_be_absent() {
    let processor = SolverChoice::Solver(QualifiedName::parse(SOLVER_PROCESSOR).unwrap());
    let chosen = Preferences {
        cloth_solver: processor.clone(),
        ..Preferences::default()
    };
    let written = to_json(&chosen);
    assert_eq!(written["cloth_solver"], SOLVER_PROCESSOR);
    assert_eq!(from_json(&written), Ok(chosen));
    let mut body = to_json(&Preferences::default());
    assert_eq!(body["cloth_solver"], "automatic");
    body.remove("cloth_solver");
    assert_eq!(
        from_json(&body).unwrap().cloth_solver,
        SolverChoice::Automatic
    );
    body.insert("cloth_solver".to_owned(), 7.into());
    assert!(from_json(&body).unwrap_err().contains("cloth_solver"));
}

/// A file without the frame rate cap reads it as 60, a written cap reads back, and a cap that is
/// not a whole number from 10 to 1000 is refused by name.
#[test]
fn the_frame_rate_cap_defaults_to_sixty_and_round_trips() {
    let mut body = to_json(&Preferences::default());
    body.remove("frame_rate_cap");
    assert_eq!(from_json(&body).unwrap().frame_rate_cap, 60);
    let fast = Preferences {
        frame_rate_cap: 240,
        ..Preferences::default()
    };
    let written = to_json(&fast);
    assert_eq!(written["frame_rate_cap"], 240);
    assert_eq!(from_json(&written), Ok(fast));
    for refused in [
        serde_json::json!(9),
        serde_json::json!(1001),
        serde_json::json!(59.5),
        serde_json::json!("60"),
    ] {
        body.insert("frame_rate_cap".to_owned(), refused);
        assert!(from_json(&body).unwrap_err().contains("frame_rate_cap"));
    }
}

/// A file without the saving choices reads them as their defaults, and a value one of them does
/// not allow is refused by name.
#[test]
fn the_saving_choices_default_when_absent_and_are_refused_by_name() {
    let mut body = to_json(&Preferences::default());
    for field in [
        "autosave_minutes",
        "autosave_to",
        "autosave_keep",
        "crash_copy_minutes",
    ] {
        body.remove(field);
    }
    assert_eq!(from_json(&body), Ok(Preferences::default()));
    for (field, refused) in [
        ("autosave_minutes", serde_json::json!(0)),
        ("autosave_to", serde_json::json!("elsewhere")),
        ("autosave_keep", serde_json::json!(0)),
        ("crash_copy_minutes", serde_json::json!(1441)),
    ] {
        let mut body = to_json(&Preferences::default());
        body.insert(field.to_owned(), refused);
        assert!(from_json(&body).unwrap_err().contains(field), "{field}");
    }
}

/// Preferences saved to their settings file load back the same.
#[test]
fn preferences_save_to_their_file_and_load_back() {
    let p = Preferences {
        theme: ThemeChoice::Light,
        ..Preferences::default()
    };
    let scratch = scratch_dir();
    let mut file = SettingsFile::new(
        scratch.join(PREFERENCES_FILE),
        PREFERENCES_TAG,
        SETTINGS_VERSION,
    );
    assert!(file.save(to_json(&p)).unwrap());
    assert!(matches!(file.load(from_json), SettingsLoad::Loaded(ref loaded) if *loaded == p));
}

/// A held key written with a modifier, or as something that is not a key, is refused.
#[test]
fn a_held_key_must_be_one_key_with_no_modifiers() {
    for held_key in ["Shift+Space", "Nope"] {
        let mut body = to_json(&Preferences::default());
        body["navigation"]["pan"]["held_key"] = held_key.into();
        assert!(from_json(&body).unwrap_err().contains("navigation"));
    }
    let mut body = to_json(&Preferences::default());
    body["navigation"]["pan"]["held_key"] = "space".into();
    let pan = from_json(&body).unwrap().navigation.pan.unwrap();
    assert_eq!(pan.held_key, Some(Key::Space));
}

/// The body of the default preferences has the documented fields and values.
#[test]
fn the_default_body_has_the_documented_shape() {
    let expected = serde_json::json!({
        "theme": "system", "language": "en",
        "units": { "length": "mm", "angle": "deg" },
        "keymap": { "bound": [], "unbound": [] },
        "navigation": {
            "pan": { "button": "middle", "command": false, "control": false, "alt": false, "shift": false, "held_key": null },
            "zoom": null,
            "orbit": { "button": "secondary", "command": false, "control": false, "alt": false, "shift": false, "held_key": null },
            "wheel": "zoom",
            "orbit_side_switches_free": false
        },
        "resume_simulation": false,
        "simulation_mode": "normal",
        "remote": { "on": false, "keep_on": false, "key": null },
        "frame_rate_cap": 60,
        "cloth_solver": "automatic",
        "autosave_minutes": 15,
        "autosave_to": "numbered",
        "autosave_keep": null,
        "crash_copy_minutes": 2
    });
    assert_eq!(
        serde_json::Value::Object(to_json(&Preferences::default())),
        expected
    );
}

/// A field with a value outside its set is refused with an error that names the field.
#[test]
fn bad_fields_are_refused_by_name() {
    let mut body = to_json(&Preferences::default());
    body.insert("theme".into(), "purple".into());
    assert!(from_json(&body).unwrap_err().contains("theme"));
    let mut body = to_json(&Preferences::default());
    body.insert(
        "keymap".into(),
        serde_json::json!({ "bound": [{ "chord": "Mod+Nope", "action": "command:seamwright.new" }], "unbound": [] }),
    );
    assert!(from_json(&body).unwrap_err().contains("keymap"));
    let mut body = to_json(&Preferences::default());
    body.insert(
        "keymap".into(),
        serde_json::json!({ "bound": [{ "chord": "Mod+K", "action": "verb:seamwright.new" }], "unbound": [] }),
    );
    assert!(from_json(&body).unwrap_err().contains("keymap"));
    let mut body = to_json(&Preferences::default());
    body.remove("navigation");
    assert!(from_json(&body).unwrap_err().contains("navigation"));
    let mut body = to_json(&Preferences::default());
    body.insert(
        "units".into(),
        serde_json::json!({ "length": "furlong", "angle": "deg" }),
    );
    assert!(from_json(&body).unwrap_err().contains("units"));
}

/// The overrides hold only what differs from the defaults, and applying them to the defaults
/// gives the changed keymap back.
#[test]
fn keymap_overrides_record_only_differences_and_reapply_them() {
    let registry = builtin_registry().unwrap();
    let defaults = Keymap::from_registry(&registry, Platform::current()).0;
    let mut current = Keymap::from_registry(&registry, Platform::current()).0;
    current.unbind(&chord("Mod+S"), &command("seamwright.save"));
    current.bind(chord("Mod+K"), command("seamwright.save"));
    let overrides = KeymapOverrides::diff(&defaults, &current);
    assert_eq!(
        overrides.unbound,
        [(chord("Mod+S"), command("seamwright.save"))]
    );
    assert_eq!(
        overrides.bound,
        [(chord("Mod+K"), command("seamwright.save"))]
    );
    let mut rebuilt = Keymap::from_registry(&registry, Platform::current()).0;
    overrides.apply(&mut rebuilt, &registry);
    assert_eq!(
        rebuilt.bindings().collect::<Vec<_>>(),
        current.bindings().collect::<Vec<_>>()
    );
    assert!(KeymapOverrides::diff(&defaults, &defaults).is_empty());
}

/// An override that names a command no mod registered binds nothing.
#[test]
fn overrides_for_unregistered_actions_are_skipped() {
    let registry = builtin_registry().unwrap();
    let mut keymap = Keymap::from_registry(&registry, Platform::current()).0;
    let overrides = KeymapOverrides {
        bound: vec![(chord("Mod+K"), command("ghost.wave"))],
        ..KeymapOverrides::default()
    };
    overrides.apply(&mut keymap, &registry);
    assert_eq!(keymap.lookup(&chord("Mod+K"), None), None);
}

/// A missing mode reads Normal, each mode is written and read back, and any other text is refused
/// by name.
#[test]
fn simulation_mode_defaults_to_normal_and_round_trips() {
    let mut body = to_json(&Preferences::default());
    body.remove("simulation_mode");
    assert_eq!(from_json(&body).unwrap().simulation_mode, SimMode::Normal);
    for mode in SimMode::ALL {
        let preferences = Preferences {
            simulation_mode: mode,
            ..Preferences::default()
        };
        assert_eq!(from_json(&to_json(&preferences)), Ok(preferences));
    }
    let fitting = Preferences {
        simulation_mode: SimMode::Fitting,
        ..Preferences::default()
    };
    assert_eq!(to_json(&fitting)["simulation_mode"], "fitting");
    body.insert("simulation_mode".to_owned(), "fast".into());
    assert!(from_json(&body).unwrap_err().contains("simulation_mode"));
}

/// A registry of the built-in mods and the mod whose shortcut W is limited to one panel.
fn registry() -> Arc<Registry> {
    let shell = Shell::start_owned(|c| c.with_mod(Box::new(LimitedMod::default())));
    shell.app().session().registry().clone()
}

/// The default keymap of `registry`.
fn defaults(registry: &Registry) -> Keymap {
    Keymap::from_registry(registry, Platform::current()).0
}

/// A preferences body whose keymap is written the way earlier versions wrote it keeps its binding
/// and its removal.
#[test]
fn a_keymap_written_before_panel_limits_loads_the_same() {
    let mut body = to_json(&Preferences::default());
    body.insert(
        "keymap".to_owned(),
        serde_json::json!({
            "bound": [{ "chord": chord("Mod+J").to_string(), "action": "command:shell.quit" }],
            "unbound": [chord("Mod+N").to_string()],
        }),
    );
    let prefs = from_json(&body).unwrap();
    let registry = registry();
    let mut keymap = defaults(&registry);
    prefs.keymap.apply(&mut keymap, &registry);
    assert_eq!(
        keymap.lookup(&chord("Mod+J"), None),
        Some(&command("shell.quit"))
    );
    assert_eq!(keymap.lookup(&chord("Mod+N"), None), None);
}

/// Overrides keep a limited and an unlimited action on one chord apart.
#[test]
fn overrides_keep_a_limited_and_an_unlimited_action_on_one_chord() {
    let registry = registry();
    let defaults = defaults(&registry);
    let mut current = defaults.clone();
    current.unbind(&chord("W"), &command("canvas.mode_walk"));
    current.bind(chord("W"), command("shell.quit"));
    let overrides = KeymapOverrides::diff(&defaults, &current);
    let mut again = defaults.clone();
    overrides.apply(&mut again, &registry);
    let view = PanelId::parse("limited.view").unwrap();
    assert_eq!(
        again.lookup(&chord("W"), Some(&view)),
        Some(&command("limited.act"))
    );
    assert_eq!(
        again.lookup(&chord("W"), None),
        Some(&command("shell.quit"))
    );
}

/// The bindings of `keymap`, in the order the keymap lists them.
fn listed(keymap: &Keymap) -> Vec<(KeyChord, Action)> {
    keymap
        .bindings()
        .map(|(chord, action)| (*chord, action.clone()))
        .collect()
}

/// Applying the changes from `defaults` to `current` to a copy of `defaults` gives `current`.
fn assert_changes_rebuild(registry: &Registry, change: impl FnOnce(&mut Keymap)) {
    let defaults = defaults(registry);
    let mut current = defaults.clone();
    change(&mut current);
    assert_ne!(listed(&current), listed(&defaults));
    let overrides = KeymapOverrides::diff(&defaults, &current);
    let mut rebuilt = defaults.clone();
    overrides.apply(&mut rebuilt, registry);
    assert_eq!(listed(&rebuilt), listed(&current));
}

/// Changes computed against defaults without a second action on W, applied to defaults that bind
/// a panel-limited action on W too, leave that action bound.
#[test]
fn a_removal_leaves_an_action_the_saved_defaults_did_not_have() {
    let saved_against = Shell::start_owned(|c| c).app().session().registry().clone();
    let before = defaults(&saved_against);
    let mut after = before.clone();
    assert!(after.unbind(&chord("W"), &command("canvas.mode_walk")));
    let overrides = KeymapOverrides::diff(&before, &after);
    let registry = registry();
    let mut keymap = defaults(&registry);
    overrides.apply(&mut keymap, &registry);
    let view = PanelId::parse("limited.view").unwrap();
    assert_eq!(
        keymap.lookup(&chord("W"), Some(&view)),
        Some(&command("limited.act"))
    );
    assert_eq!(keymap.lookup(&chord("W"), None), None);
}

/// Removing one of the two actions on a chord is rebuilt from the changes.
#[test]
fn changes_rebuild_the_removal_of_one_of_two_actions_on_a_chord() {
    assert_changes_rebuild(&registry(), |keymap| {
        assert!(keymap.unbind(&chord("W"), &command("limited.act")));
    });
}

/// Removing both actions on a chord is rebuilt from the changes.
#[test]
fn changes_rebuild_the_removal_of_both_actions_on_a_chord() {
    assert_changes_rebuild(&registry(), |keymap| {
        assert!(keymap.unbind(&chord("W"), &command("limited.act")));
        assert!(keymap.unbind(&chord("W"), &command("canvas.mode_walk")));
    });
}

/// Moving a chord from one action to another is rebuilt from the changes.
#[test]
fn changes_rebuild_a_chord_moved_to_another_action() {
    assert_changes_rebuild(&registry(), |keymap| {
        assert!(keymap.unbind(&chord("Mod+S"), &command("seamwright.save")));
        keymap.bind(chord("Mod+S"), command("shell.quit"));
    });
}

/// Adding a chord is rebuilt from the changes.
#[test]
fn changes_rebuild_an_added_chord() {
    assert_changes_rebuild(&registry(), |keymap| {
        keymap.bind(chord("Mod+K"), command("seamwright.save"));
    });
}

/// A removal is written as a chord and an action, and the changes read back the same.
#[test]
fn a_removal_is_written_with_its_action_and_reads_back() {
    let registry = registry();
    let defaults = defaults(&registry);
    let mut current = defaults.clone();
    assert!(current.unbind(&chord("W"), &command("limited.act")));
    let prefs = Preferences {
        keymap: KeymapOverrides::diff(&defaults, &current),
        ..Preferences::default()
    };
    let body = to_json(&prefs);
    assert_eq!(
        body["keymap"]["unbound"],
        serde_json::json!([{ "chord": chord("W").to_string(), "action": "command:limited.act" }])
    );
    assert_eq!(from_json(&body), Ok(prefs));
}

/// A removal that names a chord alone loads as the removal of every action on the chord.
#[test]
fn a_removal_naming_a_chord_alone_removes_every_action_on_it() {
    let mut body = to_json(&Preferences::default());
    body.insert(
        "keymap".to_owned(),
        serde_json::json!({ "bound": [], "unbound": [chord("W").to_string()] }),
    );
    let prefs = from_json(&body).unwrap();
    assert_eq!(prefs.keymap.unbound_chords, [chord("W")]);
    assert_eq!(
        to_json(&prefs)["keymap"]["unbound"],
        body["keymap"]["unbound"]
    );
    let registry = registry();
    let mut keymap = defaults(&registry);
    assert!(keymap.bindings().filter(|(c, _)| **c == chord("W")).count() > 1);
    prefs.keymap.apply(&mut keymap, &registry);
    assert_eq!(
        keymap.bindings().filter(|(c, _)| **c == chord("W")).count(),
        0
    );
}
