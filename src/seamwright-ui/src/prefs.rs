// SPDX-License-Identifier: GPL-3.0-only
//! Preferences: the user's choices that hold across documents and runs.

use std::collections::BTreeSet;

use seamwright_cmd::{Action, KeyChord, Keymap, Registry};
use seamwright_sim::{SimMode, SolverChoice};

use crate::{DisplayUnits, NavigationMap};

mod json;
#[cfg(test)]
mod tests;

pub(crate) use json::{PREFERENCES_FILE, PREFERENCES_TAG, from_json, to_json};

/// The frame rate cap of new preferences, in frames per second.
pub(crate) const DEFAULT_FRAME_RATE_CAP: u32 = 60;

/// The lowest and the highest frame rate cap, in frames per second.
pub(crate) const FRAME_RATE_CAP_RANGE: std::ops::RangeInclusive<u32> = 10..=1000;

/// Which colours the interface uses.
///
/// # Examples
///
/// ```
/// use seamwright_ui::ThemeChoice;
///
/// assert_eq!(ThemeChoice::default(), ThemeChoice::System);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeChoice {
    /// Light or dark, as the operating system is set.
    #[default]
    System,
    /// Dark text on light surfaces.
    Light,
    /// Light text on dark surfaces.
    Dark,
}

/// The minutes between two autosaves, unless the user sets another.
pub(crate) const DEFAULT_AUTOSAVE_MINUTES: u32 = 15;

/// The minutes between two crash copies, unless the user sets another.
pub(crate) const DEFAULT_CRASH_COPY_MINUTES: u32 = 2;

/// The values the two intervals allow, in minutes: one minute to one day.
pub(crate) const INTERVAL_MINUTES_RANGE: std::ops::RangeInclusive<u32> = 1..=1440;

/// What an autosave writes.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{AutosaveTarget, Preferences};
///
/// assert_eq!(Preferences::default().autosave_to, AutosaveTarget::NumberedFiles);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutosaveTarget {
    /// A new numbered file beside the project's.
    #[default]
    NumberedFiles,
    /// The project's own file, as Save writes it.
    ProjectFile,
}

/// The user's changes to the default keymap.
///
/// The chords are as a keymap stores them: normalized for the keymap's platform.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::{Keymap, Platform};
/// use seamwright_ui::KeymapOverrides;
///
/// let registry = builtin_registry().unwrap();
/// let defaults = Keymap::from_registry(&registry, Platform::Linux).0;
/// assert_eq!(KeymapOverrides::diff(&defaults, &defaults), KeymapOverrides::default());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapOverrides {
    /// Each chord the user bound, with its action, in chord order.
    pub bound: Vec<(KeyChord, Action)>,
    /// Each default binding the user removed, as a chord and the one action taken off it, in
    /// chord order.
    pub unbound: Vec<(KeyChord, Action)>,
    /// Chords whose every action is removed. Only a file whose removals name a chord alone holds
    /// any: such an entry does not say which action was meant, so it removes them all.
    pub unbound_chords: Vec<KeyChord>,
}

impl KeymapOverrides {
    /// The changes that turn the keymap `defaults` into `current`.
    ///
    /// For every chord, `unbound` lists each action `defaults` binds on it that `current` does
    /// not, and `bound` lists each action `current` binds on it that `defaults` does not. An
    /// action both keymaps bind on the chord is in neither list. `unbound_chords` is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    /// use seamwright_ui::KeymapOverrides;
    ///
    /// let defaults = Keymap::new(Platform::Linux);
    /// let mut current = defaults.clone();
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// let chord = KeyChord::parse("Mod+K").unwrap();
    /// current.bind(chord, save.clone());
    /// let overrides = KeymapOverrides::diff(&defaults, &current);
    /// assert_eq!(overrides.bound, [(chord, save)]);
    /// assert!(overrides.unbound.is_empty());
    /// ```
    pub fn diff(defaults: &Keymap, current: &Keymap) -> KeymapOverrides {
        let on = |keymap: &Keymap, chord: &KeyChord| -> BTreeSet<Action> {
            let bound = keymap.bindings().filter(|(other, _)| *other == chord);
            bound.map(|(_, action)| action.clone()).collect()
        };
        let chords: BTreeSet<KeyChord> = defaults
            .bindings()
            .chain(current.bindings())
            .map(|(chord, _)| *chord)
            .collect();
        let mut overrides = KeymapOverrides::default();
        for chord in chords {
            let now = on(current, &chord);
            let before = on(defaults, &chord);
            let removed = before.difference(&now).cloned();
            overrides
                .unbound
                .extend(removed.map(|action| (chord, action)));
            let added = now.difference(&before).cloned();
            overrides.bound.extend(added.map(|action| (chord, action)));
        }
        overrides
    }

    /// Applies the changes to `keymap`: removes each `unbound` action from its chord and every
    /// action from each `unbound_chords` chord, then binds every `bound` chord whose command or
    /// tool `registry` holds.
    ///
    /// A chord bound to an action no mod registered is skipped and logged, so the preferences
    /// of a mod that is not loaded do no harm.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    /// use seamwright_ui::KeymapOverrides;
    ///
    /// let registry = builtin_registry().unwrap();
    /// let mut keymap = Keymap::from_registry(&registry, Platform::Linux).0;
    /// let chord = KeyChord::parse("Mod+K").unwrap();
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// let overrides = KeymapOverrides { bound: vec![(chord, save.clone())], unbound: Vec::new(), unbound_chords: Vec::new() };
    /// overrides.apply(&mut keymap, &registry);
    /// assert_eq!(keymap.lookup(&chord, None), Some(&save));
    /// ```
    pub fn apply(&self, keymap: &mut Keymap, registry: &Registry) {
        for (chord, action) in &self.unbound {
            keymap.unbind(chord, action);
        }
        for chord in &self.unbound_chords {
            let on: Vec<Action> = keymap
                .bindings()
                .filter(|(other, _)| *other == chord)
                .map(|(_, action)| action.clone())
                .collect();
            for action in on {
                keymap.unbind(chord, &action);
            }
        }
        for (chord, action) in &self.bound {
            let registered = match action {
                Action::Command(id) => registry.command(id).is_some(),
                Action::Tool(id) => registry.tool(id).is_some(),
            };
            if registered {
                keymap.bind(*chord, action.clone());
            } else {
                tracing::warn!(%chord, ?action, "a key binding names an action no mod registered");
            }
        }
    }

    /// Whether there are no changes.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::KeymapOverrides;
    ///
    /// assert!(KeymapOverrides::default().is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.bound.is_empty() && self.unbound.is_empty() && self.unbound_chords.is_empty()
    }
}

/// The user's choices about remote control: whether other programs may drive the application, and
/// the access key they must give.
///
/// The key is kept so that a program that was given it works again after a restart. It is a
/// secret: it is written to the preferences file and shown on the preferences page, and nowhere
/// else.
///
/// # Examples
///
/// ```
/// use seamwright_ui::RemotePreferences;
///
/// let remote = RemotePreferences::default();
/// assert!(!remote.on && !remote.keep_on && remote.key.is_none());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemotePreferences {
    /// Whether remote control is on now.
    pub on: bool,
    /// Whether remote control starts again when the application starts.
    pub keep_on: bool,
    /// The access key, once remote control has been turned on.
    pub key: Option<String>,
}

/// The user's preferences.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{Preferences, ThemeChoice};
///
/// let preferences = Preferences::default();
/// assert_eq!(preferences.theme, ThemeChoice::System);
/// assert_eq!(preferences.language, "en");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    /// Which colours the interface uses.
    pub theme: ThemeChoice,
    /// The code of the interface language, such as `en`.
    pub language: String,
    /// The units values are shown in.
    pub units: DisplayUnits,
    /// The changes to the default keymap.
    pub keymap: KeymapOverrides,
    /// The gestures that move a view.
    pub navigation: NavigationMap,
    /// Whether a run of the cloth simulation carries on after a 2D edit that changes a flat shape.
    pub resume_simulation: bool,
    /// The solver mode of the Simulate tool.
    pub simulation_mode: SimMode,
    /// The choices about remote control.
    pub remote: RemotePreferences,
    /// The most frames the window draws in a second, from 10 to 1000. The window reads a value
    /// outside that range as the nearest end of it; a preferences file that holds one is refused.
    pub frame_rate_cap: u32,
    /// The cloth solver new simulation runs are asked for.
    pub cloth_solver: SolverChoice,
    /// The minutes between two autosaves of the projects that have a file, 1 to 1440.
    pub autosave_minutes: u32,
    /// What an autosave writes.
    pub autosave_to: AutosaveTarget,
    /// The most numbered autosaves a project keeps, or `None` to keep all.
    pub autosave_keep: Option<u32>,
    /// The minutes between two crash copies, 1 to 1440.
    pub crash_copy_minutes: u32,
}

impl Default for Preferences {
    /// The system theme, English, millimetres and degrees, the default keymap and the default
    /// navigation, with the simulation stopping after a 2D edit and in Normal mode, remote
    /// control off, at most 60 frames a second, and the cloth solver picked automatically.
    fn default() -> Preferences {
        Preferences {
            theme: ThemeChoice::default(),
            language: "en".to_owned(),
            units: DisplayUnits::default(),
            keymap: KeymapOverrides::default(),
            navigation: NavigationMap::default(),
            resume_simulation: false,
            simulation_mode: SimMode::Normal,
            remote: RemotePreferences::default(),
            frame_rate_cap: DEFAULT_FRAME_RATE_CAP,
            cloth_solver: SolverChoice::Automatic,
            autosave_minutes: DEFAULT_AUTOSAVE_MINUTES,
            autosave_to: AutosaveTarget::default(),
            autosave_keep: None,
            crash_copy_minutes: DEFAULT_CRASH_COPY_MINUTES,
        }
    }
}
