// SPDX-License-Identifier: GPL-3.0-only
//! The keymap: which key chord starts which command or tool.
//!
//! A keymap is built for one platform, and every chord in it is normalized for that platform.
//! On Windows and Linux the Control key is the main shortcut key, so `Ctrl+S` and `Mod+S` are
//! one binding there; on macOS they are two.

use std::collections::BTreeMap;

use crate::{CommandId, KeyChord, PanelId, Platform, Registry, ToolId};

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

/// Two default shortcuts that are the same chord with the same panel limit on the keymap's
/// platform.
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
/// assert_eq!(keymap.lookup(&KeyChord::parse("Mod+S").unwrap(), None), Some(&save));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    /// The platform every chord is normalized for.
    platform: Platform,
    /// The action of each bound chord and panel limit. Every chord is normalized for
    /// `platform`; the limit is `None` for an action that acts in every panel.
    bindings: BTreeMap<(KeyChord, Option<PanelId>), Action>,
    /// The panel each limited command's shortcuts are limited to. A tool has no limit.
    limits: BTreeMap<CommandId, PanelId>,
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
            limits: BTreeMap::new(),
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
    /// A chord that is already bound with the same panel limit keeps its first action, and the
    /// later one is reported as a conflict.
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
        for command in registry.commands() {
            if let Some(panel) = &command.shortcut_panel {
                keymap.limits.insert(command.id.clone(), panel.clone());
            }
        }
        let mut conflicts = Vec::new();
        for (chord, action) in commands.chain(tools) {
            let chord = chord.normalized(platform);
            let key = (chord, keymap.limit_of(&action).cloned());
            match keymap.bindings.get(&key) {
                Some(kept) => conflicts.push(KeymapConflict {
                    chord,
                    kept: kept.clone(),
                    dropped: action,
                }),
                None => {
                    keymap.bindings.insert(key, action);
                }
            }
        }
        (keymap, conflicts)
    }

    /// The action `chord` starts while `key_panel` is the key panel: the action bound to the chord
    /// with that panel as its limit, else the action bound to it with no limit.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{KeyChord, Keymap, Platform};
    ///
    /// let keymap = Keymap::new(Platform::Linux);
    /// assert!(keymap.lookup(&KeyChord::parse("Mod+S").unwrap(), None).is_none());
    /// ```
    pub fn lookup(&self, chord: &KeyChord, key_panel: Option<&PanelId>) -> Option<&Action> {
        let chord = chord.normalized(self.platform);
        let limited = key_panel.and_then(|panel| {
            let key = (chord, Some(panel.clone()));
            self.bindings.get(&key)
        });
        limited.or_else(|| self.bindings.get(&(chord, None)))
    }

    /// The panel `action`'s shortcuts are limited to, or `None` when they act in every panel.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, Keymap, Platform};
    ///
    /// let keymap = Keymap::new(Platform::Linux);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// assert!(keymap.limit_of(&save).is_none());
    /// ```
    pub fn limit_of(&self, action: &Action) -> Option<&PanelId> {
        match action {
            Action::Command(id) => self.limits.get(id),
            Action::Tool(_) => None,
        }
    }

    /// The other action bound to `chord` with the same panel limit as `action`: the one a new
    /// binding of `chord` to `action` would replace.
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
    /// keymap.bind(chord, save.clone());
    /// assert_eq!(keymap.clash(&chord, &close), Some(&save));
    /// assert_eq!(keymap.clash(&chord, &save), None);
    /// ```
    pub fn clash(&self, chord: &KeyChord, action: &Action) -> Option<&Action> {
        let key = (
            chord.normalized(self.platform),
            self.limit_of(action).cloned(),
        );
        self.bindings.get(&key).filter(|bound| *bound != action)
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
        bound.map(|((chord, _), _)| *chord).collect()
    }

    /// Binds `chord` to `action` and returns the action the chord started before with the same
    /// panel limit as `action`.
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
        let key = (
            chord.normalized(self.platform),
            self.limit_of(&action).cloned(),
        );
        self.bindings.insert(key, action)
    }

    /// Removes the binding of `chord` to `action` and returns whether it existed.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId, KeyChord, Keymap, Platform};
    ///
    /// let mut keymap = Keymap::new(Platform::Windows);
    /// let save = Action::Command(CommandId::parse("seamwright.save").unwrap());
    /// keymap.bind(KeyChord::parse("Mod+S").unwrap(), save.clone());
    /// assert!(keymap.unbind(&KeyChord::parse("Ctrl+S").unwrap(), &save));
    /// assert!(!keymap.unbind(&KeyChord::parse("Ctrl+S").unwrap(), &save));
    /// ```
    pub fn unbind(&mut self, chord: &KeyChord, action: &Action) -> bool {
        let key = (
            chord.normalized(self.platform),
            self.limit_of(action).cloned(),
        );
        if self.bindings.get(&key) != Some(action) {
            return false;
        }
        self.bindings.remove(&key).is_some()
    }

    /// Every binding, in ascending chord order; a chord appears once for each action bound on it.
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
        self.bindings
            .iter()
            .map(|((chord, _), action)| (chord, action))
    }
}
