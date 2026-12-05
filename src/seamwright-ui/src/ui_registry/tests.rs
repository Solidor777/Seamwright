// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the interface registry: what a mod may register, and what is refused.

use seamwright_cmd::builtin::{CMD_CLOSE, CMD_NEW, CMD_OPEN, CMD_SAVE, builtin_registry};
use seamwright_cmd::{
    CommandDef, DockSide, Mod, PanelContent, PanelDef, Registrar, Registry, RegistryError,
};

use super::*;

/// The panel `view.list`.
fn list() -> PanelId {
    PanelId::parse("view.list").unwrap()
}

/// The command `view.wave`.
fn wave() -> CommandId {
    CommandId::parse("view.wave").unwrap()
}

/// An engine mod with one panel and one command.
struct ViewMod;

impl Mod for ViewMod {
    fn namespace(&self) -> &str {
        "view"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.panel(PanelDef {
            id: list(),
            label: "List".into(),
            default_dock: DockSide::Left,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })?;
        registrar.command(CommandDef::new(wave(), "Wave", |_context, _params| Ok(())))
    }
}

/// A view that draws nothing.
struct BlankView;

impl PanelView for BlankView {
    fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut PanelContext<'_>) {}
}

/// A factory of blank views.
fn blank() -> PanelViewFactory {
    Arc::new(|| Box::new(BlankView))
}

/// An interface mod with the namespace `namespace` that registers through `register`.
struct Ui {
    /// The namespace the mod gives.
    namespace: &'static str,
    /// What the mod registers.
    register: fn(&mut UiRegistrar<'_>) -> Result<(), UiRegistryError>,
}

impl UiMod for Ui {
    fn namespace(&self) -> &str {
        self.namespace
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        (self.register)(registrar)
    }
}

/// A view for the mod's own panel and its command in the Tools menu.
const GOOD_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.panel_view(&list(), blank())?;
        registrar.menu_item(Menu::Tools, &wave())
    },
};

/// A view for a panel of another mod's namespace.
const FOREIGN_UI: Ui = Ui {
    namespace: "other",
    register: |registrar| registrar.panel_view(&list(), blank()),
};

/// A view for a panel no mod registered.
const GHOST_PANEL_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| registrar.panel_view(&PanelId::parse("view.ghost").unwrap(), blank()),
};

/// A menu entry for a command no mod registered.
const GHOST_COMMAND_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| registrar.menu_item(Menu::File, &CommandId::parse("view.ghost").unwrap()),
};

/// One command placed in two menus.
const TWICE_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.menu_item(Menu::File, &wave())?;
        registrar.menu_item(Menu::Tools, &wave())
    },
};

/// Two views for one panel.
const TWO_VIEWS_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.panel_view(&list(), blank())?;
        registrar.panel_view(&list(), blank())
    },
};

/// A namespace that is not a valid one.
const BAD_NAME_UI: Ui = Ui {
    namespace: "Bad-Name",
    register: |_registrar| Ok(()),
};

/// A mod of another namespace that places the `view` mod's command.
const PLACER_UI: Ui = Ui {
    namespace: "placer",
    register: |registrar| {
        assert_eq!(registrar.namespace().as_str(), "placer");
        registrar.menu_item(Menu::Edit, &wave())
    },
};

/// A view and a menu entry are found after the build, and menus keep registration order.
#[test]
fn views_and_menu_items_register_in_order() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&GOOD_UI as &dyn UiMod]).unwrap();
    assert!(ui.panel_view(&list()).is_some());
    assert!(
        ui.panel_view(&PanelId::parse("view.ghost").unwrap())
            .is_none()
    );
    assert_eq!(ui.menu_items(Menu::Tools), [Action::Command(wave())]);
    assert!(ui.menu_items(Menu::File).is_empty());
    assert!(ui.is_placed(&wave()));
    assert!(!ui.is_placed(&CommandId::parse("view.ghost").unwrap()));
}

/// Each registration the rules forbid is refused with its own error.
#[test]
fn bad_registrations_are_refused() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let build = |m: &dyn UiMod| UiRegistry::build(&registry, &[m]).err();
    assert!(matches!(
        build(&FOREIGN_UI),
        Some(UiRegistryError::OutsideNamespace { .. })
    ));
    assert!(matches!(
        build(&GHOST_PANEL_UI),
        Some(UiRegistryError::UnknownPanel(_))
    ));
    assert!(matches!(
        build(&GHOST_COMMAND_UI),
        Some(UiRegistryError::UnknownCommand(_))
    ));
    assert!(matches!(
        build(&TWICE_UI),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
    assert!(matches!(
        build(&TWO_VIEWS_UI),
        Some(UiRegistryError::DuplicateView(_))
    ));
    assert!(matches!(
        build(&BAD_NAME_UI),
        Some(UiRegistryError::InvalidNamespace { .. })
    ));
    let twice = UiRegistry::build(&registry, &[&GOOD_UI as &dyn UiMod, &GOOD_UI]);
    assert!(matches!(
        twice.err(),
        Some(UiRegistryError::DuplicateMod(_))
    ));
}

/// A toolbar button for a command no mod registered.
const GHOST_BUTTON_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.toolbar_item(&CommandId::parse("view.ghost").unwrap(), Icon::NEW)
    },
};

/// Two toolbar buttons for one command.
const TWICE_BUTTON_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.toolbar_item(&wave(), Icon::NEW)?;
        registrar.toolbar_item(&wave(), Icon::OPEN)
    },
};

/// Toolbar buttons for two commands, and a menu entry for one of them.
const BUTTONS_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.menu_item(Menu::Tools, &wave())?;
        registrar.toolbar_item(&wave(), Icon::SAVE)?;
        registrar.toolbar_item(&CommandId::parse("view.second").unwrap(), Icon::OPEN)
    },
};

/// An engine mod with the commands `view.wave` and `view.second`.
struct TwoCommandsMod;

impl Mod for TwoCommandsMod {
    fn namespace(&self) -> &str {
        "view"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        for id in [wave(), CommandId::parse("view.second").unwrap()] {
            registrar.command(CommandDef::new(id, "Command", |_context, _params| Ok(())))?;
        }
        Ok(())
    }
}

/// A toolbar button needs a registered command, a command has one button, and the buttons keep
/// the order they were registered in.
#[test]
fn toolbar_items_are_checked_and_keep_order() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let unknown = UiRegistry::build(&registry, &[&GHOST_BUTTON_UI as &dyn UiMod]).err();
    assert!(matches!(unknown, Some(UiRegistryError::UnknownCommand(_))));
    let twice = UiRegistry::build(&registry, &[&TWICE_BUTTON_UI as &dyn UiMod]).err();
    assert!(matches!(
        twice,
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
    let registry = Registry::from_mods([&TwoCommandsMod as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&BUTTONS_UI as &dyn UiMod]).unwrap();
    let second = CommandId::parse("view.second").unwrap();
    assert_eq!(
        ui.toolbar_items(),
        [(wave(), Icon::SAVE), (second, Icon::OPEN)]
    );
}

/// A mod may place a command of another mod, and a command two mods place is refused.
#[test]
fn any_mod_may_place_any_command_once() {
    let registry = Registry::from_mods([&ViewMod as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&PLACER_UI as &dyn UiMod]).unwrap();
    assert_eq!(ui.menu_items(Menu::Edit), [Action::Command(wave())]);
    let both = UiRegistry::build(&registry, &[&GOOD_UI as &dyn UiMod, &PLACER_UI]);
    assert!(matches!(
        both.err(),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
}

/// An interface mod that places each of `commands` at `place`.
struct Placer {
    /// The namespace the mod gives.
    namespace: &'static str,
    /// Where the mod places its commands.
    place: MenuPlace,
    /// The ids of the commands placed, in order.
    commands: &'static [&'static str],
}

impl Placer {
    /// A mod of `namespace` that places `commands` at `place`.
    fn new(namespace: &'static str, place: MenuPlace, commands: &'static [&'static str]) -> Self {
        Placer {
            namespace,
            place,
            commands,
        }
    }
}

impl UiMod for Placer {
    fn namespace(&self) -> &str {
        self.namespace
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        for id in self.commands {
            registrar.menu_item(self.place, &CommandId::parse(id).unwrap())?;
        }
        Ok(())
    }
}

/// The command actions of `ids`.
fn actions(ids: &[&str]) -> Vec<Action> {
    ids.iter()
        .map(|id| Action::Command(CommandId::parse(id).unwrap()))
        .collect()
}

/// The tool `pattern.polygon`.
fn polygon() -> ToolId {
    ToolId::parse("pattern.polygon").unwrap()
}

/// A section lists the entries of the `shell` mod first, then each other mod by namespace, each
/// in its own registration order, whatever order the mods are handed to the build.
#[test]
fn a_section_lists_the_shell_entries_first_then_each_mod_by_namespace() {
    let registry = builtin_registry().unwrap();
    let shell = Placer::new("shell", sections::EDIT_MORE.into(), &[CMD_SAVE]);
    let alpha = Placer::new("alpha", sections::EDIT_MORE.into(), &[CMD_NEW, CMD_OPEN]);
    let beta = Placer::new("beta", sections::EDIT_MORE.into(), &[CMD_CLOSE]);
    let expected = actions(&[CMD_SAVE, CMD_NEW, CMD_OPEN, CMD_CLOSE]);
    for order in [
        [&beta, &alpha, &shell],
        [&shell, &alpha, &beta],
        [&alpha, &shell, &beta],
    ] {
        let mods: Vec<&dyn UiMod> = order.iter().map(|m| *m as &dyn UiMod).collect();
        let ui = UiRegistry::build(&registry, &mods).unwrap();
        assert_eq!(ui.menu_items(sections::EDIT_MORE), expected.as_slice());
    }
}

/// Placing in a menu places in the closing section of that menu.
#[test]
fn placing_in_a_menu_places_in_its_closing_section() {
    let registry = builtin_registry().unwrap();
    let menus = [
        (Menu::File, sections::FILE_MORE),
        (Menu::Edit, sections::EDIT_MORE),
        (Menu::View, sections::VIEW_MORE),
        (Menu::Tools, sections::TOOLS_MORE),
        (Menu::Piece, sections::PIECE_MORE),
        (Menu::Draft, sections::DRAFT_MORE),
        (Menu::Window, sections::WINDOW_MORE),
        (Menu::Help, sections::HELP_MORE),
    ];
    for (menu, closing) in menus {
        let placer = Placer::new("placer", menu.into(), &[CMD_NEW]);
        let ui = UiRegistry::build(&registry, &[&placer as &dyn UiMod]).unwrap();
        assert_eq!(ui.menu_items(menu), ui.menu_items(closing));
        assert_eq!(ui.menu_items(closing), actions(&[CMD_NEW]).as_slice());
    }
}

/// A section the skeleton lacks is refused.
#[test]
fn a_section_the_skeleton_lacks_is_refused() {
    const NOWHERE_UI: Ui = Ui {
        namespace: "view",
        register: |registrar| {
            let new = CommandId::parse(CMD_NEW).unwrap();
            registrar.menu_item(MenuSection::new("nowhere.at_all"), &new)
        },
    };
    let registry = builtin_registry().unwrap();
    let error = UiRegistry::build(&registry, &[&NOWHERE_UI as &dyn UiMod]).err();
    assert_eq!(
        error,
        Some(UiRegistryError::UnknownSection("nowhere.at_all".into()))
    );
}

/// A tool placed in two sections is refused.
#[test]
fn a_tool_placed_twice_is_refused() {
    const TWICE_TOOL_UI: Ui = Ui {
        namespace: "view",
        register: |registrar| {
            registrar.tool_item(sections::TOOLS_DRAW, &polygon())?;
            registrar.tool_item(sections::TOOLS_MORE, &polygon())
        },
    };
    let registry = builtin_registry().unwrap();
    let error = UiRegistry::build(&registry, &[&TWICE_TOOL_UI as &dyn UiMod]).err();
    assert_eq!(
        error,
        Some(UiRegistryError::DuplicatePlacement(
            "pattern.polygon".into()
        ))
    );
}

/// A tool no mod registered is refused.
#[test]
fn an_unknown_tool_is_refused() {
    const GHOST_TOOL_UI: Ui = Ui {
        namespace: "view",
        register: |registrar| {
            registrar.tool_item(
                sections::TOOLS_DRAW,
                &ToolId::parse("nowhere.tool").unwrap(),
            )
        },
    };
    let registry = builtin_registry().unwrap();
    let error = UiRegistry::build(&registry, &[&GHOST_TOOL_UI as &dyn UiMod]).err();
    assert!(matches!(error, Some(UiRegistryError::UnknownTool(_))));
}

/// A placed tool is listed in its section and known as placed.
#[test]
fn a_placed_tool_is_listed_and_known_as_placed() {
    const TOOL_UI: Ui = Ui {
        namespace: "view",
        register: |registrar| registrar.tool_item(sections::TOOLS_DRAW, &polygon()),
    };
    let registry = builtin_registry().unwrap();
    let ui = UiRegistry::build(&registry, &[&TOOL_UI as &dyn UiMod]).unwrap();
    assert_eq!(
        ui.menu_items(sections::TOOLS_DRAW),
        [Action::Tool(polygon())].as_slice()
    );
    assert!(ui.is_tool_placed(&polygon()));
}

/// A button in a panel's row and a dropdown for it.
const PANEL_ROW_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        let second = CommandId::parse("view.second").unwrap();
        registrar.panel_toolbar_item(&list(), &wave(), Icon::SAVE)?;
        registrar.toolbar_dropdown(&wave(), &[second])
    },
};

/// A button for a panel no mod registered.
const GHOST_ROW_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        let ghost = PanelId::parse("view.ghost").unwrap();
        registrar.panel_toolbar_item(&ghost, &wave(), Icon::SAVE)
    },
};

/// A command with a button in the shared row and in a panel's row.
const BOTH_ROWS_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.toolbar_item(&wave(), Icon::SAVE)?;
        registrar.panel_toolbar_item(&list(), &wave(), Icon::OPEN)
    },
};

/// A dropdown for a command with no button.
const NO_BUTTON_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| registrar.toolbar_dropdown(&wave(), &[]),
};

/// A dropdown that lists a command no mod registered.
const GHOST_CHOICE_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.toolbar_item(&wave(), Icon::SAVE)?;
        registrar.toolbar_dropdown(&wave(), &[CommandId::parse("view.ghost").unwrap()])
    },
};

/// Two dropdowns for one button.
const TWO_DROPDOWNS_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.toolbar_item(&wave(), Icon::SAVE)?;
        registrar.toolbar_dropdown(&wave(), &[])?;
        registrar.toolbar_dropdown(&wave(), &[])
    },
};

/// A panel's row keeps its buttons apart from the shared row, a button's dropdown is read back,
/// and the registrations that name something unregistered or twice are refused.
#[test]
fn panel_rows_and_dropdowns_are_checked() {
    let registry = Registry::from_mods([&PanelAndCommandsMod as &dyn Mod]).unwrap();
    let ui = UiRegistry::build(&registry, &[&PANEL_ROW_UI as &dyn UiMod]).unwrap();
    let second = CommandId::parse("view.second").unwrap();
    assert_eq!(
        ui.panel_toolbar_items(&list()),
        [(Action::Command(wave()), Icon::SAVE)]
    );
    assert!(ui.toolbar_items().is_empty());
    assert_eq!(ui.toolbar_choices(&wave()), [second]);
    assert!(
        ui.toolbar_choices(&CommandId::parse("view.second").unwrap())
            .is_empty()
    );
    let refused = |a_mod: &Ui| UiRegistry::build(&registry, &[a_mod as &dyn UiMod]).err();
    assert!(matches!(
        refused(&GHOST_ROW_UI),
        Some(UiRegistryError::UnknownPanel(_))
    ));
    assert!(matches!(
        refused(&BOTH_ROWS_UI),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
    assert!(matches!(
        refused(&NO_BUTTON_UI),
        Some(UiRegistryError::NoToolbarButton(_))
    ));
    assert!(matches!(
        refused(&GHOST_CHOICE_UI),
        Some(UiRegistryError::UnknownCommand(_))
    ));
    assert!(matches!(
        refused(&TWO_DROPDOWNS_UI),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
}

/// A panel with its grid on the right edge.
const RIGHT_EDGE_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| registrar.panel_toolbar_edge(&list(), PanelEdge::Right),
};

/// A panel given an edge twice.
const TWO_EDGES_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        registrar.panel_toolbar_edge(&list(), PanelEdge::Right)?;
        registrar.panel_toolbar_edge(&list(), PanelEdge::Left)
    },
};

/// An edge for a panel no mod registered.
const GHOST_EDGE_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        let ghost = PanelId::parse("view.ghost").unwrap();
        registrar.panel_toolbar_edge(&ghost, PanelEdge::Right)
    },
};

/// A tool button for a tool no mod registered.
const GHOST_TOOL_UI: Ui = Ui {
    namespace: "view",
    register: |registrar| {
        let ghost = ToolId::parse("view.ghost").unwrap();
        registrar.panel_tool_item(&list(), &ghost, Icon::SAVE)
    },
};

/// A panel's grid sits on the left edge unless a mod chooses the right, and an edge is refused
/// for an unregistered panel or a second time; a tool button is refused for an unregistered tool.
#[test]
fn a_panel_grid_edge_defaults_to_the_left_and_is_checked() {
    let registry = Registry::from_mods([&PanelAndCommandsMod as &dyn Mod]).unwrap();
    let plain = UiRegistry::build(&registry, &[]).unwrap();
    assert_eq!(plain.panel_toolbar_edge(&list()), PanelEdge::Left);
    let right = UiRegistry::build(&registry, &[&RIGHT_EDGE_UI as &dyn UiMod]).unwrap();
    assert_eq!(right.panel_toolbar_edge(&list()), PanelEdge::Right);
    let refused = |a_mod: &Ui| UiRegistry::build(&registry, &[a_mod as &dyn UiMod]).err();
    assert!(matches!(
        refused(&TWO_EDGES_UI),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
    assert!(matches!(
        refused(&GHOST_EDGE_UI),
        Some(UiRegistryError::UnknownPanel(_))
    ));
    assert!(matches!(
        refused(&GHOST_TOOL_UI),
        Some(UiRegistryError::UnknownTool(_))
    ));
}

/// An engine mod with the panel `view.list` and the commands `view.wave` and `view.second`.
struct PanelAndCommandsMod;

impl Mod for PanelAndCommandsMod {
    fn namespace(&self) -> &str {
        "view"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        ViewMod.register(registrar)?;
        registrar.command(CommandDef::new(
            CommandId::parse("view.second").unwrap(),
            "Second",
            |_context, _params| Ok(()),
        ))
    }
}
