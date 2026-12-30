// SPDX-License-Identifier: GPL-3.0-only
//! The named sections of the menus.
//!
//! Each menu is a fixed list of sections, drawn top to bottom with a separator between sections
//! that hold entries. A feature places a command or a tool into a section by naming the
//! constant here. A section the list lacks is refused at registration.

use crate::{Menu, MenuSection};

/// The document group of the File menu: creating and opening documents.
pub const FILE_DOCUMENT: MenuSection = MenuSection::new("file.document");

/// The save group of the File menu: saving the active document.
pub const FILE_SAVE: MenuSection = MenuSection::new("file.save");

/// The exchange group of the File menu: importing, exporting and printing.
pub const FILE_EXCHANGE: MenuSection = MenuSection::new("file.exchange");

/// The File menu group that takes entries placed in the File menu without naming a group.
pub const FILE_MORE: MenuSection = MenuSection::new("file.more");

/// The close group of the File menu: closing the active document.
pub const FILE_CLOSE: MenuSection = MenuSection::new("file.close");

/// The quit group of the File menu: leaving the program.
pub const FILE_QUIT: MenuSection = MenuSection::new("file.quit");

/// The history group of the Edit menu: undo and redo.
pub const EDIT_HISTORY: MenuSection = MenuSection::new("edit.history");

/// The clipboard group of the Edit menu: copying, pasting and the paste tools.
pub const EDIT_CLIPBOARD: MenuSection = MenuSection::new("edit.clipboard");

/// The delete group of the Edit menu: deleting the selection.
pub const EDIT_DELETE: MenuSection = MenuSection::new("edit.delete");

/// The selection group of the Edit menu: selecting and clearing the selection.
pub const EDIT_SELECT: MenuSection = MenuSection::new("edit.select");

/// The Edit menu group that takes entries placed in the Edit menu without naming a group.
pub const EDIT_MORE: MenuSection = MenuSection::new("edit.more");

/// The preferences group of the Edit menu: opening the preferences.
pub const EDIT_PREFERENCES: MenuSection = MenuSection::new("edit.preferences");

/// The zoom group of the View menu: zoom commands.
pub const VIEW_ZOOM: MenuSection = MenuSection::new("view.zoom");

/// The navigation group of the View menu: how the canvas moves while the user works.
pub const VIEW_NAVIGATION: MenuSection = MenuSection::new("view.navigation");

/// The display group of the View menu, which holds the Show and Snapping submenus.
pub const VIEW_DISPLAY: MenuSection = MenuSection::new("view.display");

/// The group of the Show submenu of View that switches drawn layers and annotations on and off.
pub const SHOW_LAYERS: MenuSection = MenuSection::new("show.layers");

/// The group of the Show submenu of View that sets how the canvas is drawn.
pub const SHOW_SETTINGS: MenuSection = MenuSection::new("show.settings");

/// The group of the Snapping submenu of View that switches snap targets on and off.
pub const SNAP_TARGETS: MenuSection = MenuSection::new("snap.targets");

/// The group of the Snapping submenu of View that sets snapping distances.
pub const SNAP_SETTINGS: MenuSection = MenuSection::new("snap.settings");

/// The 3D group of the View menu, which holds the Camera, Named Views and Display Mode submenus.
pub const VIEW_3D: MenuSection = MenuSection::new("view.view3d");

/// The group of the Camera submenu of View that makes a camera active.
pub const CAMERA_CAMERAS: MenuSection = MenuSection::new("camera.cameras");

/// The group of the Camera submenu of View that sets the projection of the Free camera.
pub const CAMERA_PROJECTION: MenuSection = MenuSection::new("camera.projection");

/// The group of the Camera submenu of View that sets the pivot mode.
pub const CAMERA_PIVOT: MenuSection = MenuSection::new("camera.pivot");

/// The commands of the Named Views submenu of View.
pub const NAMED_VIEW_COMMANDS: MenuSection = MenuSection::new("named_views.commands");

/// The commands of the Display Mode submenu of View.
pub const DISPLAY_MODE_COMMANDS: MenuSection = MenuSection::new("display_mode.commands");

/// The panels group of the View menu, which holds the Panels submenu.
pub const VIEW_PANELS: MenuSection = MenuSection::new("view.panels");

/// The View menu group that takes entries placed in the View menu without naming a group.
pub const VIEW_MORE: MenuSection = MenuSection::new("view.more");

/// The modes group of the Tools menu: the canvas modes.
pub const TOOLS_MODES: MenuSection = MenuSection::new("tools.modes");

/// The group of the Transform submenu of Tools that chooses a 3D tool: Select, Move, Rotate, Scale or Transform.
pub const TRANSFORM_COMMANDS: MenuSection = MenuSection::new("transform.commands");

/// The group of the Transform submenu of Tools that chooses the axes of the transform gizmo.
pub const TRANSFORM_AXES: MenuSection = MenuSection::new("transform.axes");

/// The drawing group of the Tools menu: tools that draw new pieces.
pub const TOOLS_DRAW: MenuSection = MenuSection::new("tools.draw");

/// The internal-shapes group of the Tools menu: tools that draw inside a piece.
pub const TOOLS_INTERNAL: MenuSection = MenuSection::new("tools.internal");

/// The modify group of the Tools menu: tools that change an existing outline.
pub const TOOLS_MODIFY: MenuSection = MenuSection::new("tools.modify");

/// The options group of the Tools menu: switches that change how selecting and tools behave.
pub const TOOLS_OPTIONS: MenuSection = MenuSection::new("tools.options");

/// The walk group of the Tools menu, which holds the Walk submenu.
pub const TOOLS_WALK: MenuSection = MenuSection::new("tools.walk");

/// The commands of the Walk submenu of Tools.
pub const WALK_COMMANDS: MenuSection = MenuSection::new("walk.commands");

/// The Tools menu group that takes entries placed in the Tools menu without naming a group.
pub const TOOLS_MORE: MenuSection = MenuSection::new("tools.more");

/// The creation group of the Piece menu, which holds the New Piece and Internal submenus.
pub const PIECE_CREATE: MenuSection = MenuSection::new("piece.create");

/// The commands of the New Piece submenu of Piece: commands that create a piece from typed values.
pub const NEW_PIECE_COMMANDS: MenuSection = MenuSection::new("new_piece.commands");

/// The commands of the Internal submenu of Piece: commands that add a shape inside a piece.
pub const INTERNAL_COMMANDS: MenuSection = MenuSection::new("internal.commands");

/// The Piece menu group that holds the Add Primitive submenu.
pub const PIECE_PRIMITIVES: MenuSection = MenuSection::new("piece.primitives");

/// The commands of the Add Primitive submenu of Piece: commands that add a primitive to the scene.
pub const ADD_PRIMITIVE_COMMANDS: MenuSection = MenuSection::new("add_primitive.commands");

/// The transform group of the Piece menu: moving, turning, scaling and aligning pieces, and the Nudge submenu.
pub const PIECE_TRANSFORM: MenuSection = MenuSection::new("piece.transform");

/// The group of the Nudge submenu of Piece that moves the selection by the small step.
pub const NUDGE_SMALL: MenuSection = MenuSection::new("nudge.small");

/// The group of the Nudge submenu of Piece that moves the selection by the large step.
pub const NUDGE_LARGE: MenuSection = MenuSection::new("nudge.large");

/// The group of the Nudge submenu of Piece that sets the nudge steps.
pub const NUDGE_SETTINGS: MenuSection = MenuSection::new("nudge.settings");

/// The lock group of the Piece menu: locking and unlocking pieces.
pub const PIECE_LOCK: MenuSection = MenuSection::new("piece.lock");

/// The Piece menu group that takes entries placed in the Piece menu without naming a group.
pub const PIECE_MORE: MenuSection = MenuSection::new("piece.more");

/// The points group of the Draft menu: adding and changing points.
pub const DRAFT_POINTS: MenuSection = MenuSection::new("draft.points");

/// The curves group of the Draft menu: shaping segments and curves.
pub const DRAFT_CURVES: MenuSection = MenuSection::new("draft.curves");

/// The guides group of the Draft menu, which holds the Guides submenu.
pub const DRAFT_GUIDES: MenuSection = MenuSection::new("draft.guides");

/// The commands of the Guides submenu of Draft.
pub const GUIDES_COMMANDS: MenuSection = MenuSection::new("guides.commands");

/// The Draft menu group that takes entries placed in the Draft menu without naming a group.
pub const DRAFT_MORE: MenuSection = MenuSection::new("draft.more");

/// The seams group of the Sewing menu: tools and commands that change seams.
pub const SEWING_SEAMS: MenuSection = MenuSection::new("sewing.seams");

/// The Sewing menu group that takes entries placed in the Sewing menu without naming a group.
pub const SEWING_MORE: MenuSection = MenuSection::new("sewing.more");

/// The documents group of the Window menu: switching between open documents.
pub const WINDOW_DOCUMENTS: MenuSection = MenuSection::new("window.documents");

/// The layouts group of the Window menu, which holds the Layouts submenu and the panel focus command.
pub const WINDOW_LAYOUTS: MenuSection = MenuSection::new("window.layouts");

/// The commands of the Layouts submenu of Window.
pub const LAYOUTS_COMMANDS: MenuSection = MenuSection::new("layouts.commands");

/// The Window menu group that takes entries placed in the Window menu without naming a group.
pub const WINDOW_MORE: MenuSection = MenuSection::new("window.more");

/// The palette group of the Help menu: opening the command palette.
pub const HELP_PALETTE: MenuSection = MenuSection::new("help.palette");

/// The Help menu group that takes entries placed in the Help menu without naming a group.
pub const HELP_MORE: MenuSection = MenuSection::new("help.more");

/// Every section a registration may name, in menu order.
pub(crate) const PLACEABLE: [MenuSection; 61] = [
    FILE_DOCUMENT,
    FILE_SAVE,
    FILE_EXCHANGE,
    FILE_MORE,
    FILE_CLOSE,
    FILE_QUIT,
    EDIT_HISTORY,
    EDIT_CLIPBOARD,
    EDIT_DELETE,
    EDIT_SELECT,
    EDIT_MORE,
    EDIT_PREFERENCES,
    VIEW_ZOOM,
    VIEW_NAVIGATION,
    VIEW_DISPLAY,
    SHOW_LAYERS,
    SHOW_SETTINGS,
    SNAP_TARGETS,
    SNAP_SETTINGS,
    VIEW_3D,
    CAMERA_CAMERAS,
    CAMERA_PROJECTION,
    CAMERA_PIVOT,
    NAMED_VIEW_COMMANDS,
    DISPLAY_MODE_COMMANDS,
    VIEW_PANELS,
    VIEW_MORE,
    TOOLS_MODES,
    TRANSFORM_COMMANDS,
    TRANSFORM_AXES,
    TOOLS_DRAW,
    TOOLS_INTERNAL,
    TOOLS_MODIFY,
    TOOLS_OPTIONS,
    TOOLS_WALK,
    WALK_COMMANDS,
    TOOLS_MORE,
    PIECE_CREATE,
    NEW_PIECE_COMMANDS,
    INTERNAL_COMMANDS,
    PIECE_PRIMITIVES,
    ADD_PRIMITIVE_COMMANDS,
    PIECE_TRANSFORM,
    NUDGE_SMALL,
    NUDGE_LARGE,
    NUDGE_SETTINGS,
    PIECE_LOCK,
    PIECE_MORE,
    DRAFT_POINTS,
    DRAFT_CURVES,
    DRAFT_GUIDES,
    GUIDES_COMMANDS,
    DRAFT_MORE,
    SEWING_SEAMS,
    SEWING_MORE,
    WINDOW_DOCUMENTS,
    WINDOW_LAYOUTS,
    LAYOUTS_COMMANDS,
    WINDOW_MORE,
    HELP_PALETTE,
    HELP_MORE,
];

/// The section that receives an entry placed in `menu` without naming a section: the last group
/// the menu keeps for entries a feature adds.
pub(crate) fn closing_section(menu: Menu) -> MenuSection {
    match menu {
        Menu::File => FILE_MORE,
        Menu::Edit => EDIT_MORE,
        Menu::View => VIEW_MORE,
        Menu::Tools => TOOLS_MORE,
        Menu::Piece => PIECE_MORE,
        Menu::Draft => DRAFT_MORE,
        Menu::Sewing => SEWING_MORE,
        Menu::Window => WINDOW_MORE,
        Menu::Help => HELP_MORE,
    }
}
