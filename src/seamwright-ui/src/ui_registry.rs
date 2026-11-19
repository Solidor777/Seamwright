// SPDX-License-Identifier: GPL-3.0-only
//! The interface registry: what mods contribute to the window.
//!
//! The engine registry holds what a mod contributes headless: commands, panels as data, tools.
//! This registry holds the parts that need the interface toolkit: the view that draws a panel,
//! and where a command sits in the menus. A built-in feature registers here as a mod does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use seamwright_cmd::{CommandId, PanelId, Registry};
use seamwright_doc::{NameError, Namespace};

use crate::{Icon, PanelContext};

#[cfg(test)]
mod tests;

/// A menu of the menu bar.
///
/// # Examples
///
/// ```
/// use seamwright_ui::Menu;
///
/// assert_ne!(Menu::File, Menu::Edit);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Menu {
    /// Documents and the program: new, open, save, quit.
    File,
    /// Changes to the document: undo, redo.
    Edit,
    /// What the window shows: panels and layouts.
    View,
    /// Tools and the commands of mods.
    Tools,
    /// The open documents.
    Window,
}

/// Draws one panel.
///
/// The view gets the whole pane: its area is `ui.max_rect()`, and pointer and key input arrive
/// through `ui` as for any widget. One view lives per pane while the pane exists, so a view may
/// keep state between frames.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{PanelContext, PanelView};
///
/// struct Hello;
///
/// impl PanelView for Hello {
///     fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut PanelContext<'_>) {
///         ui.label("Hello");
///     }
/// }
///
/// let view: Box<dyn PanelView> = Box::new(Hello);
/// drop(view);
/// ```
pub trait PanelView {
    /// Draws the panel into `ui`. `cx` lends what the panel may read and queues what it asks
    /// the shell to do.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>);
}

/// Makes the view of one pane. The shell calls it once for each pane that shows the panel.
pub type PanelViewFactory = Arc<dyn Fn() -> Box<dyn PanelView> + Send + Sync>;

/// Why an interface registration was refused.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_ui::{UiMod, UiRegistrar, UiRegistry, UiRegistryError};
///
/// struct Unnamed;
///
/// impl UiMod for Unnamed {
///     fn namespace(&self) -> &str {
///         ""
///     }
///
///     fn register_ui(&self, _registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
///         Ok(())
///     }
/// }
///
/// let registry = builtin_registry().unwrap();
/// let error = UiRegistry::build(&registry, &[&Unnamed as &dyn UiMod]).err();
/// assert!(matches!(error, Some(UiRegistryError::InvalidNamespace { .. })));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UiRegistryError {
    /// A mod's namespace is not a valid namespace.
    #[error("`{namespace}` is not a valid mod namespace: {error}")]
    InvalidNamespace {
        /// The text the mod gave.
        namespace: String,
        /// Why it is not a namespace.
        error: NameError,
    },
    /// Two interface mods share a namespace.
    #[error("the interface mod `{0}` is added twice")]
    DuplicateMod(Namespace),
    /// A mod registered a view for a panel outside its own namespace.
    #[error("`{id}` is outside the namespace `{namespace}` of the mod registering it")]
    OutsideNamespace {
        /// The registering mod's namespace.
        namespace: Namespace,
        /// The id given.
        id: String,
    },
    /// No mod registered the panel in the engine registry.
    #[error("the panel `{0}` is not registered")]
    UnknownPanel(PanelId),
    /// No mod registered the command in the engine registry.
    #[error("the command `{0}` is not registered")]
    UnknownCommand(CommandId),
    /// The panel already has a view.
    #[error("the panel `{0}` has two views")]
    DuplicateView(PanelId),
    /// The command already sits in a menu, or already has a toolbar button.
    #[error("the command `{0}` is placed twice")]
    DuplicatePlacement(CommandId),
}

/// A unit of interface features: a namespace and what it registers for the window.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::CommandId;
/// use seamwright_cmd::builtin::{CMD_NEW, builtin_registry};
/// use seamwright_ui::{Menu, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
///
/// struct FileMenu;
///
/// impl UiMod for FileMenu {
///     fn namespace(&self) -> &str {
///         "seamwright"
///     }
///
///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
///         registrar.menu_item(Menu::File, &CommandId::parse(CMD_NEW).unwrap())
///     }
/// }
///
/// let registry = builtin_registry().unwrap();
/// let ui = UiRegistry::build(&registry, &[&FileMenu as &dyn UiMod]).unwrap();
/// assert_eq!(ui.menu_items(Menu::File).len(), 1);
/// ```
pub trait UiMod {
    /// The mod's namespace. A panel the mod gives a view lies in it.
    fn namespace(&self) -> &str;

    /// Registers the mod's views and menu entries.
    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError>;
}

/// What one interface mod registers through. It checks each registration against the engine
/// registry and the mod's namespace.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_ui::{UiMod, UiRegistrar, UiRegistry, UiRegistryError};
///
/// struct Quiet;
///
/// impl UiMod for Quiet {
///     fn namespace(&self) -> &str {
///         "quiet"
///     }
///
///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
///         assert_eq!(registrar.namespace().as_str(), "quiet");
///         Ok(())
///     }
/// }
///
/// let registry = builtin_registry().unwrap();
/// assert!(UiRegistry::build(&registry, &[&Quiet as &dyn UiMod]).is_ok());
/// ```
pub struct UiRegistrar<'a> {
    /// The registering mod's namespace.
    namespace: Namespace,
    /// The engine registry the registrations are checked against.
    registry: &'a Registry,
    /// The interface registry being built.
    ui: &'a mut UiRegistry,
}

impl UiRegistrar<'_> {
    /// The registering mod's namespace.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Notes;
    ///
    /// impl UiMod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         assert_eq!(registrar.namespace().as_str(), "notes");
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let registry = builtin_registry().unwrap();
    /// UiRegistry::build(&registry, &[&Notes as &dyn UiMod]).unwrap();
    /// ```
    pub fn namespace(&self) -> &Namespace {
        &self.namespace
    }

    /// Registers the view of `panel`: `factory` makes the view of each pane that shows it.
    ///
    /// The panel must be registered in the engine registry (`UnknownPanel`) and lie in this
    /// mod's namespace (`OutsideNamespace`). A panel takes one view (`DuplicateView`).
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::PanelId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{PanelContext, PanelView, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Blank;
    ///
    /// impl PanelView for Blank {
    ///     fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut PanelContext<'_>) {}
    /// }
    ///
    /// struct Notes;
    ///
    /// impl UiMod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         let list = PanelId::parse("notes.list").unwrap();
    ///         registrar.panel_view(&list, Arc::new(|| Box::new(Blank)))
    ///     }
    /// }
    ///
    /// // The built-in registry has no panel `notes.list`, so the view is refused.
    /// let registry = builtin_registry().unwrap();
    /// let error = UiRegistry::build(&registry, &[&Notes as &dyn UiMod]).err();
    /// assert!(matches!(error, Some(UiRegistryError::UnknownPanel(_))));
    /// ```
    pub fn panel_view(
        &mut self,
        panel: &PanelId,
        factory: PanelViewFactory,
    ) -> Result<(), UiRegistryError> {
        if self.registry.panel(panel).is_none() {
            return Err(UiRegistryError::UnknownPanel(panel.clone()));
        }
        if panel.namespace() != &self.namespace {
            return Err(UiRegistryError::OutsideNamespace {
                namespace: self.namespace.clone(),
                id: panel.to_string(),
            });
        }
        if self.ui.views.contains_key(panel) {
            return Err(UiRegistryError::DuplicateView(panel.clone()));
        }
        self.ui.views.insert(panel.clone(), factory);
        Ok(())
    }

    /// Places `command` at the end of `menu`.
    ///
    /// The command must be registered in the engine registry (`UnknownCommand`), by this mod or
    /// by any other. A command sits in one menu, once (`DuplicatePlacement`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_REDO, CMD_UNDO, builtin_registry};
    /// use seamwright_ui::{Menu, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct EditMenu;
    ///
    /// impl UiMod for EditMenu {
    ///     fn namespace(&self) -> &str {
    ///         "seamwright"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         registrar.menu_item(Menu::Edit, &CommandId::parse(CMD_UNDO).unwrap())?;
    ///         registrar.menu_item(Menu::Edit, &CommandId::parse(CMD_REDO).unwrap())
    ///     }
    /// }
    ///
    /// let registry = builtin_registry().unwrap();
    /// let ui = UiRegistry::build(&registry, &[&EditMenu as &dyn UiMod]).unwrap();
    /// let ids: Vec<String> = ui.menu_items(Menu::Edit).iter().map(|id| id.to_string()).collect();
    /// assert_eq!(ids, [CMD_UNDO, CMD_REDO]);
    /// ```
    pub fn menu_item(&mut self, menu: Menu, command: &CommandId) -> Result<(), UiRegistryError> {
        if self.registry.command(command).is_none() {
            return Err(UiRegistryError::UnknownCommand(command.clone()));
        }
        if !self.ui.placed.insert(command.clone()) {
            return Err(UiRegistryError::DuplicatePlacement(command.clone()));
        }
        self.ui.menus.entry(menu).or_default().push(command.clone());
        Ok(())
    }

    /// Adds a toolbar button for `command` after the buttons already registered. The button
    /// shows `icon`.
    ///
    /// The command must be registered in the engine registry (`UnknownCommand`). A command has
    /// one toolbar button (`DuplicatePlacement`); it may also sit in a menu.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_SAVE, builtin_registry};
    /// use seamwright_ui::{Icon, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Bar;
    ///
    /// impl UiMod for Bar {
    ///     fn namespace(&self) -> &str {
    ///         "seamwright"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         registrar.toolbar_item(&CommandId::parse(CMD_SAVE).unwrap(), Icon::SAVE)
    ///     }
    /// }
    ///
    /// let registry = builtin_registry().unwrap();
    /// let ui = UiRegistry::build(&registry, &[&Bar as &dyn UiMod]).unwrap();
    /// assert_eq!(ui.toolbar_items().len(), 1);
    /// ```
    pub fn toolbar_item(&mut self, command: &CommandId, icon: Icon) -> Result<(), UiRegistryError> {
        if self.registry.command(command).is_none() {
            return Err(UiRegistryError::UnknownCommand(command.clone()));
        }
        if self.ui.toolbar.iter().any(|(placed, _)| placed == command) {
            return Err(UiRegistryError::DuplicatePlacement(command.clone()));
        }
        self.ui.toolbar.push((command.clone(), icon));
        Ok(())
    }
}

/// What the interface mods contribute: the view of each panel and the entries of each menu.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_ui::{Menu, UiRegistry};
///
/// let registry = builtin_registry().unwrap();
/// let ui = UiRegistry::build(&registry, &[]).unwrap();
/// assert!(ui.menu_items(Menu::File).is_empty());
/// ```
#[derive(Default)]
pub struct UiRegistry {
    /// The view factory of each panel that has one.
    views: BTreeMap<PanelId, PanelViewFactory>,
    /// The commands of each menu, in registration order. A menu with no entry has no key.
    menus: BTreeMap<Menu, Vec<CommandId>>,
    /// Every command that sits in a menu.
    placed: BTreeSet<CommandId>,
    /// The toolbar buttons, in registration order.
    toolbar: Vec<(CommandId, Icon)>,
}

impl UiRegistry {
    /// The interface registry of `mods`, registered in the order given and checked against
    /// `registry`.
    ///
    /// Each mod's namespace must be a valid one (`InvalidNamespace`) that no earlier mod of
    /// `mods` has (`DuplicateMod`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::{CommandId, PanelId};
    /// use seamwright_ui::UiRegistry;
    ///
    /// let registry = builtin_registry().unwrap();
    /// let ui = UiRegistry::build(&registry, &[]).unwrap();
    /// assert!(ui.panel_view(&PanelId::parse("notes.list").unwrap()).is_none());
    /// assert!(!ui.is_placed(&CommandId::parse("seamwright.new").unwrap()));
    /// ```
    pub fn build(registry: &Registry, mods: &[&dyn UiMod]) -> Result<UiRegistry, UiRegistryError> {
        let mut ui = UiRegistry::default();
        let mut seen = BTreeSet::new();
        for a_mod in mods {
            let text = a_mod.namespace();
            let namespace =
                Namespace::new(text).map_err(|error| UiRegistryError::InvalidNamespace {
                    namespace: text.to_owned(),
                    error,
                })?;
            if !seen.insert(namespace.clone()) {
                return Err(UiRegistryError::DuplicateMod(namespace));
            }
            let mut registrar = UiRegistrar {
                namespace,
                registry,
                ui: &mut ui,
            };
            a_mod.register_ui(&mut registrar)?;
        }
        Ok(ui)
    }

    /// The factory of the view of `panel`, if a mod registered one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PanelId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.panel_view(&PanelId::parse("notes.list").unwrap()).is_none());
    /// ```
    pub fn panel_view(&self, panel: &PanelId) -> Option<&PanelViewFactory> {
        self.views.get(panel)
    }

    /// The commands of `menu`, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{Menu, UiRegistry};
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.menu_items(Menu::Tools).is_empty());
    /// ```
    pub fn menu_items(&self, menu: Menu) -> &[CommandId] {
        self.menus.get(&menu).map_or(&[], Vec::as_slice)
    }

    /// The toolbar buttons, each a command and its icon, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.toolbar_items().is_empty());
    /// ```
    pub fn toolbar_items(&self) -> &[(CommandId, Icon)] {
        &self.toolbar
    }

    /// Whether a mod placed `command` in a menu.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(!ui.is_placed(&CommandId::parse("seamwright.new").unwrap()));
    /// ```
    pub fn is_placed(&self, command: &CommandId) -> bool {
        self.placed.contains(command)
    }
}
