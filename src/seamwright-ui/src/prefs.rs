// SPDX-License-Identifier: GPL-3.0-only
//! Preferences: the user's choices that hold across documents and runs.

use std::collections::BTreeSet;

use seamwright_cmd::{Action, KeyChord, Keymap, Registry};
use seamwright_sim::SimMode;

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
    /// Each default chord the user removed, in chord order.
    pub unbound: Vec<KeyChord>,
}

impl KeymapOverrides {
    /// The changes that turn the keymap `defaults` into `current`.
    ///
    /// For every chord whose set of bound actions differs between the two keymaps, `unbound`
    /// lists the chord when `defaults` binds it, and `bound` lists every action `current` binds
    /// on it.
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
            if on(defaults, &chord) == now {
                continue;
            }
            if defaults.bindings().any(|(other, _)| *other == chord) {
                overrides.unbound.push(chord);
            }
            overrides
                .bound
                .extend(now.into_iter().map(|action| (chord, action)));
        }
        overrides
    }

    /// Applies the changes to `keymap`: removes every `unbound` chord, then binds every `bound`
    /// chord whose command or tool `registry` holds.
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
    /// let overrides = KeymapOverrides { bound: vec![(chord, save.clone())], unbound: Vec::new() };
    /// overrides.apply(&mut keymap, &registry);
    /// assert_eq!(keymap.lookup(&chord, None), Some(&save));
    /// ```
    pub fn apply(&self, keymap: &mut Keymap, registry: &Registry) {
        for chord in &self.unbound {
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
        self.bound.is_empty() && self.unbound.is_empty()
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
}

impl Default for Preferences {
    /// The system theme, English, millimetres and degrees, the default keymap and the default
    /// navigation, with the simulation stopping after a 2D edit and in Normal mode, remote
    /// control off, and at most 60 frames a second.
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
        }
    }
}
