// SPDX-License-Identifier: GPL-3.0-only
//! The interface registry: what mods contribute to the window.
//!
//! The engine registry holds what a mod contributes headless: commands, panels as data, tools.
//! This registry holds the parts that need the interface toolkit: the view that draws a panel,
//! and where a command sits in the menus. A built-in feature registers here as a mod does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use seamwright_cmd::{Action, CommandId, PanelId, Registry, ToolId};
use seamwright_doc::{NameError, Namespace};

use crate::{Icon, PanelContext, sections};

/// The namespace of the interface mod that registers the built-in menu tree. Its entries come
/// first in every section.
const SHELL_NAMESPACE: &str = "shell";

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
#[non_exhaustive]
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
    /// Pieces as a whole: creating, transforming and locking them.
    Piece,
    /// Points, curves and guides.
    Draft,
    /// The open documents and the window layout.
    Window,
    /// The command palette and help.
    Help,
}

/// A named group of entries inside a menu or a submenu.
///
/// The ids that a registration may name are the constants of [`crate::sections`].
///
/// # Examples
///
/// ```
/// use seamwright_ui::{MenuSection, sections};
///
/// assert_eq!(sections::FILE_SAVE, MenuSection::new("file.save"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MenuSection(&'static str);

impl MenuSection {
    /// The section with the id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::MenuSection;
    ///
    /// let section = MenuSection::new("edit.history");
    /// assert_eq!(section.id(), "edit.history");
    /// ```
    pub const fn new(id: &'static str) -> MenuSection {
        MenuSection(id)
    }

    /// The section's id.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::sections;
    ///
    /// assert_eq!(sections::EDIT_HISTORY.id(), "edit.history");
    /// ```
    pub fn id(self) -> &'static str {
        self.0
    }
}

/// Where an entry is placed: the closing section of a menu, or a named section.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{Menu, MenuPlace, sections};
///
/// assert_eq!(MenuPlace::from(Menu::Edit), MenuPlace::Menu(Menu::Edit));
/// assert_eq!(
///     MenuPlace::from(sections::EDIT_HISTORY),
///     MenuPlace::Section(sections::EDIT_HISTORY)
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPlace {
    /// The closing section of the menu: the entry lands after the entries placed before it.
    Menu(Menu),
    /// The section.
    Section(MenuSection),
}

impl From<Menu> for MenuPlace {
    fn from(menu: Menu) -> Self {
        MenuPlace::Menu(menu)
    }
}

impl From<MenuSection> for MenuPlace {
    fn from(section: MenuSection) -> Self {
        MenuPlace::Section(section)
    }
}

/// The edge of a panel's pane that its grid of tool buttons sits along.
///
/// # Examples
///
/// ```
/// use seamwright_ui::PanelEdge;
///
/// assert_ne!(PanelEdge::Left, PanelEdge::Right);
/// assert_eq!(PanelEdge::default(), PanelEdge::Left);
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelEdge {
    /// The left edge of the pane.
    #[default]
    Left,
    /// The right edge of the pane.
    Right,
}

/// Draws one panel.
///
/// The view gets the pane except the grid of tool buttons the panel registered, if any: its area is
/// `ui.max_rect()`, and pointer and key input arrive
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
    /// No mod registered the tool in the engine registry.
    #[error("the tool `{0}` is not registered")]
    UnknownTool(ToolId),
    /// The menu section is not one the menus have.
    #[error("the menu section `{0}` does not exist")]
    UnknownSection(String),
    /// The command or tool already sits in a menu, the command already has a toolbar button, or
    /// the button already has a dropdown. The payload is the id of the command or tool.
    #[error("`{0}` is placed twice")]
    DuplicatePlacement(String),
    /// A dropdown was registered for a command that has no toolbar button.
    #[error("the command `{0}` has no toolbar button to give a dropdown")]
    NoToolbarButton(CommandId),
}

/// A unit of interface features: a namespace and what it registers for the window.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Action, CommandId};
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
/// let new = Action::Command(CommandId::parse(CMD_NEW).unwrap());
/// assert_eq!(ui.menu_items(Menu::File), [new]);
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

    /// Places `command` at the end of `place`: the section named, or the closing section of the
    /// menu named.
    ///
    /// The section must be one the menus have (`UnknownSection`). The command must be registered
    /// in the engine registry (`UnknownCommand`), by this mod or by any other. A command sits in
    /// one section, once (`DuplicatePlacement`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Action, CommandId};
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
    /// let expected = [CMD_UNDO, CMD_REDO].map(|id| Action::Command(CommandId::parse(id).unwrap()));
    /// assert_eq!(ui.menu_items(Menu::Edit), expected);
    /// ```
    pub fn menu_item(
        &mut self,
        place: impl Into<MenuPlace>,
        command: &CommandId,
    ) -> Result<(), UiRegistryError> {
        let section = section_of(place.into())?;
        if self.registry.command(command).is_none() {
            return Err(UiRegistryError::UnknownCommand(command.clone()));
        }
        if !self.ui.placed.insert(command.clone()) {
            return Err(UiRegistryError::DuplicatePlacement(command.to_string()));
        }
        self.push_placement(section, Action::Command(command.clone()));
        Ok(())
    }

    /// Places `tool` at the end of `place`: the section named, or the closing section of the menu
    /// named.
    ///
    /// The section must be one the menus have (`UnknownSection`). The tool must be registered in
    /// the engine registry (`UnknownTool`). A tool sits in one section, once
    /// (`DuplicatePlacement`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::ToolId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{UiMod, UiRegistrar, UiRegistry, UiRegistryError, sections};
    ///
    /// struct Draw;
    ///
    /// impl UiMod for Draw {
    ///     fn namespace(&self) -> &str {
    ///         "seamwright"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         registrar.tool_item(sections::TOOLS_DRAW, &ToolId::parse("pattern.polygon").unwrap())
    ///     }
    /// }
    ///
    /// let registry = builtin_registry().unwrap();
    /// let ui = UiRegistry::build(&registry, &[&Draw as &dyn UiMod]).unwrap();
    /// assert_eq!(ui.menu_items(sections::TOOLS_DRAW).len(), 1);
    /// ```
    pub fn tool_item(
        &mut self,
        place: impl Into<MenuPlace>,
        tool: &ToolId,
    ) -> Result<(), UiRegistryError> {
        let section = section_of(place.into())?;
        if self.registry.tool(tool).is_none() {
            return Err(UiRegistryError::UnknownTool(tool.clone()));
        }
        if !self.ui.placed_tools.insert(tool.clone()) {
            return Err(UiRegistryError::DuplicatePlacement(tool.to_string()));
        }
        self.push_placement(section, Action::Tool(tool.clone()));
        Ok(())
    }

    /// Records the placement of `action` in `section` for this mod; `UiRegistry::build` orders
    /// the records once every mod has registered.
    fn push_placement(&mut self, section: MenuSection, action: Action) {
        self.ui.pending.push(Placement {
            namespace: self.namespace.clone(),
            section,
            action,
        });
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
        if self.ui.has_button(command) {
            return Err(UiRegistryError::DuplicatePlacement(command.to_string()));
        }
        self.ui.toolbar.push((command.clone(), icon));
        Ok(())
    }

    /// Adds a button for `command` to the grid of tool buttons of `panel`, after the buttons that
    /// grid already holds. The button shows `icon`. The shell draws the grid, two buttons wide,
    /// along an edge of the panel's pane (`panel_toolbar_edge`), beside its view, and only while
    /// that pane is drawn.
    ///
    /// The panel must be registered in the engine registry (`UnknownPanel`) and the command too
    /// (`UnknownCommand`). A command has one toolbar button, in the shared row or in one panel's
    /// grid (`DuplicatePlacement`); it may also sit in a menu. The panel may lie in any
    /// namespace.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::{CMD_NEW, builtin_registry};
    /// use seamwright_cmd::{CommandId, PanelId};
    /// use seamwright_ui::{Icon, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Row;
    ///
    /// impl UiMod for Row {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         let panel = PanelId::parse("notes.list").unwrap();
    ///         registrar.panel_toolbar_item(&panel, &CommandId::parse(CMD_NEW).unwrap(), Icon::NEW)
    ///     }
    /// }
    ///
    /// // The built-in registry has no panel `notes.list`, so the button is refused.
    /// let registry = builtin_registry().unwrap();
    /// let error = UiRegistry::build(&registry, &[&Row as &dyn UiMod]).err();
    /// assert!(matches!(error, Some(UiRegistryError::UnknownPanel(_))));
    /// ```
    pub fn panel_toolbar_item(
        &mut self,
        panel: &PanelId,
        command: &CommandId,
        icon: Icon,
    ) -> Result<(), UiRegistryError> {
        if self.registry.panel(panel).is_none() {
            return Err(UiRegistryError::UnknownPanel(panel.clone()));
        }
        if self.registry.command(command).is_none() {
            return Err(UiRegistryError::UnknownCommand(command.clone()));
        }
        if self.ui.has_button(command) {
            return Err(UiRegistryError::DuplicatePlacement(command.to_string()));
        }
        self.ui
            .panel_toolbars
            .entry(panel.clone())
            .or_default()
            .push((Action::Command(command.clone()), icon));
        Ok(())
    }

    /// Adds a button for `tool` to the grid of tool buttons of `panel`, after the buttons that
    /// grid already holds. The button shows `icon`. A click starts the tool, and the button shows
    /// as pressed while that tool runs.
    ///
    /// The panel must be registered in the engine registry (`UnknownPanel`) and the tool too
    /// (`UnknownTool`). A tool has one button in a panel's grid (`DuplicatePlacement`); it may
    /// also sit in a menu.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_cmd::{PanelId, ToolId};
    /// use seamwright_ui::{Icon, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Grid;
    ///
    /// impl UiMod for Grid {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         let panel = PanelId::parse("notes.list").unwrap();
    ///         let tool = ToolId::parse("pattern.polygon").unwrap();
    ///         registrar.panel_tool_item(&panel, &tool, Icon::DRAW_POLYGON)
    ///     }
    /// }
    ///
    /// // The built-in registry has no panel `notes.list`, so the button is refused.
    /// let registry = builtin_registry().unwrap();
    /// let error = UiRegistry::build(&registry, &[&Grid as &dyn UiMod]).err();
    /// assert!(matches!(error, Some(UiRegistryError::UnknownPanel(_))));
    /// ```
    pub fn panel_tool_item(
        &mut self,
        panel: &PanelId,
        tool: &ToolId,
        icon: Icon,
    ) -> Result<(), UiRegistryError> {
        if self.registry.panel(panel).is_none() {
            return Err(UiRegistryError::UnknownPanel(panel.clone()));
        }
        if self.registry.tool(tool).is_none() {
            return Err(UiRegistryError::UnknownTool(tool.clone()));
        }
        let action = Action::Tool(tool.clone());
        if self.ui.has_panel_button(&action) {
            return Err(UiRegistryError::DuplicatePlacement(tool.to_string()));
        }
        self.ui
            .panel_toolbars
            .entry(panel.clone())
            .or_default()
            .push((action, icon));
        Ok(())
    }

    /// Sets the edge of `panel`'s pane that its grid of tool buttons sits along. A panel that
    /// names no edge has its grid on the left.
    ///
    /// The panel must be registered in the engine registry (`UnknownPanel`). A panel names its
    /// edge once (`DuplicatePlacement`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PanelId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{PanelEdge, UiMod, UiRegistrar, UiRegistry, UiRegistryError};
    ///
    /// struct Edge;
    ///
    /// impl UiMod for Edge {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
    ///         let panel = PanelId::parse("notes.list").unwrap();
    ///         registrar.panel_toolbar_edge(&panel, PanelEdge::Right)
    ///     }
    /// }
    ///
    /// // The built-in registry has no panel `notes.list`, so the edge is refused.
    /// let registry = builtin_registry().unwrap();
    /// let error = UiRegistry::build(&registry, &[&Edge as &dyn UiMod]).err();
    /// assert!(matches!(error, Some(UiRegistryError::UnknownPanel(_))));
    /// ```
    pub fn panel_toolbar_edge(
        &mut self,
        panel: &PanelId,
        edge: PanelEdge,
    ) -> Result<(), UiRegistryError> {
        if self.registry.panel(panel).is_none() {
            return Err(UiRegistryError::UnknownPanel(panel.clone()));
        }
        if self.ui.panel_edges.insert(panel.clone(), edge).is_some() {
            return Err(UiRegistryError::DuplicatePlacement(panel.to_string()));
        }
        Ok(())
    }

    /// Gives the toolbar button of `command` a dropdown that lists `choices`, each drawn as a
    /// menu entry with its mark, shortcut and disabled state. A click on an entry runs its
    /// command.
    ///
    /// The command must already have a button, in the shared row or in a panel's row
    /// (`NoToolbarButton`), and every choice must be registered in the engine registry
    /// (`UnknownCommand`). A button has one dropdown (`DuplicatePlacement`).
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_NEW, CMD_OPEN, CMD_SAVE, builtin_registry};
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
    ///         let new = CommandId::parse(CMD_NEW).unwrap();
    ///         registrar.toolbar_item(&new, Icon::NEW)?;
    ///         let choices = [CMD_OPEN, CMD_SAVE].map(|id| CommandId::parse(id).unwrap());
    ///         registrar.toolbar_dropdown(&new, &choices)
    ///     }
    /// }
    ///
    /// let registry = builtin_registry().unwrap();
    /// let ui = UiRegistry::build(&registry, &[&Bar as &dyn UiMod]).unwrap();
    /// let new = CommandId::parse(CMD_NEW).unwrap();
    /// assert_eq!(ui.toolbar_choices(&new).len(), 2);
    /// ```
    pub fn toolbar_dropdown(
        &mut self,
        command: &CommandId,
        choices: &[CommandId],
    ) -> Result<(), UiRegistryError> {
        if !self.ui.has_button(command) {
            return Err(UiRegistryError::NoToolbarButton(command.clone()));
        }
        if let Some(unknown) = choices
            .iter()
            .find(|choice| self.registry.command(choice).is_none())
        {
            return Err(UiRegistryError::UnknownCommand(unknown.clone()));
        }
        if self.ui.dropdowns.contains_key(command) {
            return Err(UiRegistryError::DuplicatePlacement(command.to_string()));
        }
        self.ui.dropdowns.insert(command.clone(), choices.to_vec());
        Ok(())
    }
}

/// The section `place` names, if the menus have it.
fn section_of(place: MenuPlace) -> Result<MenuSection, UiRegistryError> {
    match place {
        MenuPlace::Menu(menu) => Ok(sections::closing_section(menu)),
        MenuPlace::Section(section) if sections::PLACEABLE.contains(&section) => Ok(section),
        MenuPlace::Section(section) => {
            Err(UiRegistryError::UnknownSection(section.id().to_owned()))
        }
    }
}

/// One entry a mod placed, kept until the build orders the entries of every mod.
struct Placement {
    /// The namespace of the mod that placed the entry.
    namespace: Namespace,
    /// The section the entry sits in.
    section: MenuSection,
    /// What a click on the entry starts.
    action: Action,
}

/// What the interface mods contribute: the view of each panel and the entries of each section.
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
    /// The entries each section holds, in the order `build` fixes. A section with no entry has
    /// no key.
    sections: BTreeMap<MenuSection, Vec<Action>>,
    /// The entries placed so far, in registration order; empty once `build` has ordered them.
    pending: Vec<Placement>,
    /// Every command that sits in a section.
    placed: BTreeSet<CommandId>,
    /// Every tool that sits in a section.
    placed_tools: BTreeSet<ToolId>,
    /// The buttons of the shared row, in registration order.
    toolbar: Vec<(CommandId, Icon)>,
    /// The buttons of each panel's grid, in registration order.
    panel_toolbars: BTreeMap<PanelId, Vec<(Action, Icon)>>,
    /// The edge each panel that named one puts its grid along.
    panel_edges: BTreeMap<PanelId, PanelEdge>,
    /// The commands each button's dropdown lists.
    dropdowns: BTreeMap<CommandId, Vec<CommandId>>,
}

impl UiRegistry {
    /// Whether `command` has a button in the shared row or in a panel's row.
    fn has_button(&self, command: &CommandId) -> bool {
        let action = Action::Command(command.clone());
        self.toolbar.iter().any(|(placed, _)| placed == command) || self.has_panel_button(&action)
    }

    /// Whether `action` has a button in a panel's grid.
    fn has_panel_button(&self, action: &Action) -> bool {
        self.panel_toolbars
            .values()
            .any(|grid| grid.iter().any(|(placed, _)| placed == action))
    }

    /// The interface registry of `mods`, registered in the order given and checked against
    /// `registry`.
    ///
    /// After every mod has registered, the entries of each section are ordered: first those the
    /// mod of the namespace `shell` placed, in its registration order, then those of every other
    /// mod by namespace ascending, each mod's in its registration order. The order in which
    /// `mods` are given does not change the result.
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
        let mut pending = std::mem::take(&mut ui.pending);
        // The sort is stable, so one mod's entries keep their registration order.
        pending.sort_by_key(|placement| {
            (
                placement.namespace.as_str() != SHELL_NAMESPACE,
                placement.namespace.clone(),
            )
        });
        for placement in pending {
            ui.sections
                .entry(placement.section)
                .or_default()
                .push(placement.action);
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

    /// The entries of `place`, in placement order: first those the interface mod of the namespace
    /// `shell` placed, in its registration order, then those of every other mod by namespace
    /// ascending, each mod's in its registration order. A menu stands for its closing section.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{Menu, UiRegistry, sections};
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.menu_items(Menu::Tools).is_empty());
    /// assert!(ui.menu_items(sections::TOOLS_DRAW).is_empty());
    /// ```
    pub fn menu_items(&self, place: impl Into<MenuPlace>) -> &[Action] {
        let section = match place.into() {
            MenuPlace::Menu(menu) => sections::closing_section(menu),
            MenuPlace::Section(section) => section,
        };
        self.sections.get(&section).map_or(&[], Vec::as_slice)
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

    /// The buttons of the grid of `panel`, each a command or a tool and its icon, in registration
    /// order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PanelId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.panel_toolbar_items(&PanelId::parse("notes.list").unwrap()).is_empty());
    /// ```
    pub fn panel_toolbar_items(&self, panel: &PanelId) -> &[(Action, Icon)] {
        self.panel_toolbars.get(panel).map_or(&[], Vec::as_slice)
    }

    /// The edge of `panel`'s pane that its grid of tool buttons sits along: the one the panel
    /// named, else the left edge.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PanelId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::{PanelEdge, UiRegistry};
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// let panel = PanelId::parse("notes.list").unwrap();
    /// assert_eq!(ui.panel_toolbar_edge(&panel), PanelEdge::Left);
    /// ```
    pub fn panel_toolbar_edge(&self, panel: &PanelId) -> PanelEdge {
        self.panel_edges.get(panel).copied().unwrap_or_default()
    }

    /// The commands in the dropdown of the toolbar button of `command`, in registration order;
    /// empty when the button has no dropdown.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(ui.toolbar_choices(&CommandId::parse("seamwright.new").unwrap()).is_empty());
    /// ```
    pub fn toolbar_choices(&self, command: &CommandId) -> &[CommandId] {
        self.dropdowns.get(command).map_or(&[], Vec::as_slice)
    }

    /// Whether a mod placed `command` in a section.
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

    /// Whether a mod placed `tool` in a section.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::ToolId;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_ui::UiRegistry;
    ///
    /// let ui = UiRegistry::build(&builtin_registry().unwrap(), &[]).unwrap();
    /// assert!(!ui.is_tool_placed(&ToolId::parse("pattern.polygon").unwrap()));
    /// ```
    pub fn is_tool_placed(&self, tool: &ToolId) -> bool {
        self.placed_tools.contains(tool)
    }
}
