// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the interface registry: what a mod may register, and what is refused.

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
    assert_eq!(ui.menu_items(Menu::Tools), [wave()]);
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
    assert_eq!(ui.menu_items(Menu::Edit), [wave()]);
    let both = UiRegistry::build(&registry, &[&GOOD_UI as &dyn UiMod, &PLACER_UI]);
    assert!(matches!(
        both.err(),
        Some(UiRegistryError::DuplicatePlacement(_))
    ));
}
