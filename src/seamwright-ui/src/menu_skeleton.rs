// SPDX-License-Identifier: GPL-3.0-only
//! The fixed skeleton of the menu bar: the menus in bar order, the sections of each, the
//! submenus and the lists the shell fills itself.
//!
//! The skeleton holds no command. A command or tool sits in a section because a mod placed it
//! there; a section a mod never filled is not drawn.

use crate::sections::*;
use crate::{Menu, MenuSection, Text};

#[cfg(test)]
mod tests;

/// One menu of the bar.
#[derive(Debug)]
pub(crate) struct MenuSpec {
    /// The menu.
    pub(crate) menu: Menu,
    /// The text of the menu's title.
    pub(crate) title: Text,
    /// The sections of the menu, top to bottom.
    pub(crate) sections: &'static [SectionSpec],
    /// Whether the menu stays open after a click on a marked entry, so several settings can be
    /// changed in one visit. A click outside the menu, Escape and a click on an unmarked entry
    /// still close it.
    pub(crate) keep_open: bool,
}

/// One section of a menu or a submenu.
#[derive(Debug)]
pub(crate) struct SectionSpec {
    /// The id a mod places entries under. `None` for a section only the shell fills.
    pub(crate) id: Option<MenuSection>,
    /// What the section holds, top to bottom.
    pub(crate) slots: &'static [Slot],
}

/// One place within a section.
#[derive(Debug)]
pub(crate) enum Slot {
    /// The commands and tools mods placed in the section, in placement order.
    Placed,
    /// A submenu.
    Submenu(SubmenuSpec),
    /// A list the shell builds from its own state.
    Dynamic(DynamicList),
}

/// A submenu: its title and its sections. A submenu holds no submenu.
#[derive(Debug)]
pub(crate) struct SubmenuSpec {
    /// The text of the submenu's title.
    pub(crate) title: Text,
    /// The sections of the submenu, top to bottom.
    pub(crate) sections: &'static [SectionSpec],
}

/// A list of entries the shell builds from its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DynamicList {
    /// The recent files.
    Recent,
    /// The show-or-hide commands of the panels that can be hidden.
    Panels,
    /// The saved layouts.
    Layouts,
    /// The open documents.
    Documents,
}

/// A section that mods place entries into.
const fn named(id: MenuSection, slots: &'static [Slot]) -> SectionSpec {
    SectionSpec {
        id: Some(id),
        slots,
    }
}

/// A section only the shell fills.
const fn shell_only(slots: &'static [Slot]) -> SectionSpec {
    SectionSpec { id: None, slots }
}

/// A slot that holds a submenu.
const fn submenu(title: Text, sections: &'static [SectionSpec]) -> Slot {
    Slot::Submenu(SubmenuSpec { title, sections })
}

/// The menus of the bar, left to right.
pub(crate) const MENUS: [MenuSpec; 9] = [
    MenuSpec {
        menu: Menu::File,
        title: Text::MenuFile,
        sections: &[
            named(
                FILE_DOCUMENT,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuOpenRecent,
                        &[shell_only(&[Slot::Dynamic(DynamicList::Recent)])],
                    ),
                ],
            ),
            named(FILE_SAVE, &[Slot::Placed]),
            named(FILE_EXCHANGE, &[Slot::Placed]),
            named(FILE_MORE, &[Slot::Placed]),
            named(FILE_CLOSE, &[Slot::Placed]),
            named(FILE_QUIT, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Edit,
        title: Text::MenuEdit,
        sections: &[
            named(EDIT_HISTORY, &[Slot::Placed]),
            named(EDIT_CLIPBOARD, &[Slot::Placed]),
            named(EDIT_DELETE, &[Slot::Placed]),
            named(EDIT_SELECT, &[Slot::Placed]),
            named(EDIT_MORE, &[Slot::Placed]),
            named(EDIT_PREFERENCES, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::View,
        title: Text::MenuView,
        sections: &[
            named(VIEW_ZOOM, &[Slot::Placed]),
            named(VIEW_NAVIGATION, &[Slot::Placed]),
            named(
                VIEW_DISPLAY,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuShow,
                        &[
                            named(SHOW_LAYERS, &[Slot::Placed]),
                            named(SHOW_SETTINGS, &[Slot::Placed]),
                        ],
                    ),
                    submenu(
                        Text::MenuSnapping,
                        &[
                            named(SNAP_TARGETS, &[Slot::Placed]),
                            named(SNAP_SETTINGS, &[Slot::Placed]),
                        ],
                    ),
                ],
            ),
            named(
                VIEW_3D,
                &[
                    submenu(
                        Text::MenuCamera,
                        &[
                            named(CAMERA_CAMERAS, &[Slot::Placed]),
                            named(CAMERA_PROJECTION, &[Slot::Placed]),
                            named(CAMERA_PIVOT, &[Slot::Placed]),
                        ],
                    ),
                    submenu(
                        Text::MenuNamedViews,
                        &[named(NAMED_VIEW_COMMANDS, &[Slot::Placed])],
                    ),
                    submenu(
                        Text::MenuDisplayMode,
                        &[named(DISPLAY_MODE_COMMANDS, &[Slot::Placed])],
                    ),
                ],
            ),
            named(
                VIEW_PANELS,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuPanels,
                        &[shell_only(&[Slot::Dynamic(DynamicList::Panels)])],
                    ),
                ],
            ),
            named(VIEW_MORE, &[Slot::Placed]),
        ],
        keep_open: true,
    },
    MenuSpec {
        menu: Menu::Tools,
        title: Text::MenuTools,
        sections: &[
            named(
                TOOLS_MODES,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuTransform,
                        &[
                            named(TRANSFORM_COMMANDS, &[Slot::Placed]),
                            named(TRANSFORM_AXES, &[Slot::Placed]),
                        ],
                    ),
                ],
            ),
            named(TOOLS_DRAW, &[Slot::Placed]),
            named(TOOLS_INTERNAL, &[Slot::Placed]),
            named(TOOLS_MODIFY, &[Slot::Placed]),
            named(TOOLS_OPTIONS, &[Slot::Placed]),
            named(
                TOOLS_WALK,
                &[
                    Slot::Placed,
                    submenu(Text::MenuWalk, &[named(WALK_COMMANDS, &[Slot::Placed])]),
                ],
            ),
            named(TOOLS_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Piece,
        title: Text::MenuPiece,
        sections: &[
            named(
                PIECE_CREATE,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuNewPiece,
                        &[named(NEW_PIECE_COMMANDS, &[Slot::Placed])],
                    ),
                    submenu(
                        Text::MenuInternal,
                        &[named(INTERNAL_COMMANDS, &[Slot::Placed])],
                    ),
                ],
            ),
            named(
                PIECE_PRIMITIVES,
                &[submenu(
                    Text::MenuAddPrimitive,
                    &[named(ADD_PRIMITIVE_COMMANDS, &[Slot::Placed])],
                )],
            ),
            named(
                PIECE_TRANSFORM,
                &[
                    Slot::Placed,
                    submenu(
                        Text::MenuNudge,
                        &[
                            named(NUDGE_SMALL, &[Slot::Placed]),
                            named(NUDGE_LARGE, &[Slot::Placed]),
                            named(NUDGE_SETTINGS, &[Slot::Placed]),
                        ],
                    ),
                ],
            ),
            named(PIECE_LOCK, &[Slot::Placed]),
            named(PIECE_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Draft,
        title: Text::MenuDraft,
        sections: &[
            named(DRAFT_POINTS, &[Slot::Placed]),
            named(DRAFT_CURVES, &[Slot::Placed]),
            named(
                DRAFT_GUIDES,
                &[
                    Slot::Placed,
                    submenu(Text::MenuGuides, &[named(GUIDES_COMMANDS, &[Slot::Placed])]),
                ],
            ),
            named(DRAFT_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Sewing,
        title: Text::MenuSewing,
        sections: &[
            named(SEWING_SEAMS, &[Slot::Placed]),
            named(SEWING_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Window,
        title: Text::MenuWindow,
        sections: &[
            named(
                WINDOW_DOCUMENTS,
                &[Slot::Placed, Slot::Dynamic(DynamicList::Documents)],
            ),
            named(
                WINDOW_LAYOUTS,
                &[
                    submenu(
                        Text::MenuLayouts,
                        &[
                            shell_only(&[Slot::Dynamic(DynamicList::Layouts)]),
                            named(LAYOUTS_COMMANDS, &[Slot::Placed]),
                        ],
                    ),
                    Slot::Placed,
                ],
            ),
            named(WINDOW_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
    MenuSpec {
        menu: Menu::Help,
        title: Text::MenuHelp,
        sections: &[
            named(HELP_PALETTE, &[Slot::Placed]),
            named(HELP_MORE, &[Slot::Placed]),
        ],
        keep_open: false,
    },
];
