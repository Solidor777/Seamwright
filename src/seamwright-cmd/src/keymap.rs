// SPDX-License-Identifier: GPL-3.0-only
//! The keymap: which key chord starts which command or tool.
//!
//! A keymap is built for one platform, and every chord in it is normalized for that platform.
//! On Windows and Linux the Control key is the main shortcut key, so `Ctrl+S` and `Mod+S` are
//! one binding there; on macOS they are two.

use std::collections::BTreeMap;

use crate::{CommandId, KeyChord, Platform, Registry, ToolId};

#[cfg(test)]
mod tests;

/// What a key chord starts.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Action, CommandId, ToolId};
///
/// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
/// let line = Action::Tool(ToolId::parse("geo.line").unwrap());
/// assert!(save < line);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// Runs a command with its default parameters.
    Command(CommandId),
    /// Starts a tool with its default options.
    Tool(ToolId),
}

/// Two default shortcuts that are the same chord on the keymap's platform.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Action, CommandId, KeyChord, KeymapConflict};
///
/// let conflict = KeymapConflict {
///     chord: KeyChord::parse("Mod+N").unwrap(),
///     kept: Action::Command(CommandId::parse("seamwright.new").unwrap()),
///     dropped: Action::Command(CommandId::parse("notes.new").unwrap()),
/// };
/// assert_ne!(conflict.kept, conflict.dropped);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapConflict {
    /// The chord, normalized for the keymap's platform.
    pub chord: KeyChord,
    /// The action registered first, which keeps the chord.
    pub kept: Action,
    /// The action registered later, which is left without this chord.
    pub dropped: Action,
}

/// The bindings from key chords to actions, for one platform.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
///
/// let mut keymap = Keymap::new(Platform::Windows);
/// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
/// keymap.bind(KeyChord::parse("Ctrl+S").unwrap(), save.clone());
/// assert_eq!(keymap.lookup(&KeyChord::parse("Mod+S").unwrap()), Some(&save));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    /// The platform every chord is normalized for.
    platform: Platform,
    /// The action of each bound chord. Every key is normalized for `platform`.
    bindings: BTreeMap<KeyChord, Action>,
}

impl Default for Keymap {
    /// An empty keymap for the platform the program runs on.
    fn default() -> Keymap {
        Keymap::new(Platform::current())
    }
}

impl Keymap {
    /// An empty keymap for `platform`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Keymap, Platform};
    ///
    /// assert_eq!(Keymap::new(Platform::Linux).bindings().count(), 0);
    /// ```
    pub fn new(platform: Platform) -> Keymap {
        Keymap {
            platform,
            bindings: BTreeMap::new(),
        }
    }

    /// The platform the keymap is built for.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Keymap, Platform};
    ///
    /// assert_eq!(Keymap::new(Platform::MacOs).platform(), Platform::MacOs);
    /// ```
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// The default shortcuts of `registry` on `platform`: every command's, in registration
    /// order, then every tool's.
    ///
    /// A chord that is already bound keeps its first action, and the later one is reported as a
    /// conflict.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Keymap, Platform, RegistryBuilder};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// let (keymap, conflicts) = Keymap::from_registry(&registry, Platform::Linux);
    /// assert_eq!(keymap.bindings().count(), 0);
    /// assert!(conflicts.is_empty());
    /// ```
    pub fn from_registry(registry: &Registry, platform: Platform) -> (Keymap, Vec<KeymapConflict>) {
        let commands = registry.commands().filter_map(|command| {
            let action = Action::Command(command.id.clone());
            Some((command.default_shortcut?, action))
        });
        let tools = registry.tools().filter_map(|tool| {
            let action = Action::Tool(tool.id.clone());
            Some((tool.default_shortcut?, action))
        });
        let mut keymap = Keymap::new(platform);
        let mut conflicts = Vec::new();
        for (chord, action) in commands.chain(tools) {
            let chord = chord.normalized(platform);
            match keymap.bindings.get(&chord) {
                Some(kept) => conflicts.push(KeymapConflict {
                    chord,
                    kept: kept.clone(),
                    dropped: action,
                }),
                None => {
                    keymap.bindings.insert(chord, action);
                }
            }
        }
        (keymap, conflicts)
    }

    /// The action `chord` starts.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{KeyChord, Keymap, Platform};
    ///
    /// let keymap = Keymap::new(Platform::Linux);
    /// assert!(keymap.lookup(&KeyChord::parse("Mod+S").unwrap()).is_none());
    /// ```
    pub fn lookup(&self, chord: &KeyChord) -> Option<&Action> {
        self.bindings.get(&chord.normalized(self.platform))
    }

    /// The chords that start `action`, in ascending order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    ///
    /// let mut keymap = Keymap::new(Platform::MacOs);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// let chord = KeyChord::parse("Mod+S").unwrap();
    /// keymap.bind(chord, save.clone());
    /// assert_eq!(keymap.chords_for(&save), [chord]);
    /// ```
    pub fn chords_for(&self, action: &Action) -> Vec<KeyChord> {
        let bound = self.bindings.iter().filter(|(_, bound)| *bound == action);
        bound.map(|(chord, _)| *chord).collect()
    }

    /// Binds `chord` to `action` and returns the action the chord started before.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    ///
    /// let mut keymap = Keymap::new(Platform::Linux);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// let close = Action::Command(CommandId::parse("seamwright.close").unwrap());
    /// let chord = KeyChord::parse("Mod+W").unwrap();
    /// assert_eq!(keymap.bind(chord, save.clone()), None);
    /// assert_eq!(keymap.bind(chord, close), Some(save));
    /// ```
    pub fn bind(&mut self, chord: KeyChord, action: Action) -> Option<Action> {
        self.bindings
            .insert(chord.normalized(self.platform), action)
    }

    /// Removes the binding of `chord` and returns the action it started.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    ///
    /// let mut keymap = Keymap::new(Platform::Windows);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// keymap.bind(KeyChord::parse("Mod+S").unwrap(), save.clone());
    /// assert_eq!(keymap.unbind(&KeyChord::parse("Ctrl+S").unwrap()), Some(save));
    /// ```
    pub fn unbind(&mut self, chord: &KeyChord) -> Option<Action> {
        self.bindings.remove(&chord.normalized(self.platform))
    }

    /// Every binding, in ascending chord order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    ///
    /// let mut keymap = Keymap::new(Platform::Linux);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// keymap.bind(KeyChord::parse("Mod+S").unwrap(), save);
    /// assert_eq!(keymap.bindings().count(), 1);
    /// ```
    pub fn bindings(&self) -> impl Iterator<Item = (&KeyChord, &Action)> {
        self.bindings.iter()
    }
}
