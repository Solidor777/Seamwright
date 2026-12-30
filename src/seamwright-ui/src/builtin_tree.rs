// SPDX-License-Identifier: GPL-3.0-only
//! The built-in menu tree: where every built-in command and tool sits.
//!
//! One table per menu, in menu order. Each row names a section and what it holds, top to
//! bottom. A section no built-in fills has no row.

use seamwright_cmd::builtin::pattern::{
    CMD_ADD_CURVE_POINT, CMD_ADD_GUIDE, CMD_ADD_GUIDE_ALONG_SEGMENT, CMD_ADD_GUIDE_THROUGH_POINTS,
    CMD_ADD_INTERNAL_CIRCLE, CMD_ADD_INTERNAL_ELLIPSE, CMD_ADD_INTERNAL_POLYGON,
    CMD_ADD_INTERNAL_RECTANGLE, CMD_ADD_PERPENDICULAR_LINE, CMD_ADD_POINT,
    CMD_ADD_POINT_AT_INTERSECTION, CMD_ALIGN, CMD_BEND_SEGMENT, CMD_CONVERT_POINT, CMD_COPY,
    CMD_CREATE_CIRCLE, CMD_CREATE_ELLIPSE, CMD_CREATE_FREEHAND, CMD_CREATE_POLYGON,
    CMD_CREATE_RECTANGLE, CMD_CREATE_SPIRAL, CMD_CURVE_TO_CURVE_POINTS, CMD_DELETE_ALL_GUIDES,
    CMD_DISTRIBUTE, CMD_FLIP, CMD_FLIP_GUIDE, CMD_INVERT_SELECTION, CMD_LOCK_ALL,
    CMD_LOCK_SELECTION, CMD_MIRROR_PASTE, CMD_MOVE, CMD_MOVE_GUIDE, CMD_OFFSET_GUIDES, CMD_PASTE,
    CMD_REDUCE_POINTS, CMD_ROTATE, CMD_SCALE, CMD_SCALE_CURVATURE, CMD_SELECT_ALL_PIECES,
    CMD_SELECT_SAME, CMD_SET_CONTOUR_ROLE, CMD_SET_HANDLE, CMD_SMOOTH_CORNER, CMD_SPLIT_SEGMENT,
    CMD_STRAIGHTEN_SEGMENT, CMD_UNLOCK_ALL, TOOL_ELLIPSE, TOOL_FREEHAND, TOOL_INTERNAL_ELLIPSE,
    TOOL_INTERNAL_POLYGON, TOOL_INTERNAL_RECTANGLE, TOOL_PASTE_HERE, TOOL_PERPENDICULAR_LINE,
    TOOL_POLYGON, TOOL_RECTANGLE, TOOL_ROUND_CORNER,
};
use seamwright_cmd::builtin::{
    CMD_ADD_CAPSULE, CMD_ADD_CONE, CMD_ADD_CUBE, CMD_ADD_SPHERE, CMD_CLOSE, CMD_DELETE,
    CMD_DELETE_VIEW, CMD_NEW, CMD_OPEN, CMD_REDO, CMD_RENAME_VIEW, CMD_REVERSE_SEAM, CMD_SAVE,
    CMD_SAVE_AS, CMD_SAVE_VIEW, CMD_UNDO, CMD_UPDATE_VIEW, TOOL_FREE_SEW, TOOL_SEW,
};
use seamwright_cmd::{CommandId, ToolId};

use crate::canvas::{
    CMD_CLEAR_SELECTION, CMD_MODE_CURVATURE, CMD_MODE_MEASURE, CMD_MODE_PIECES, CMD_MODE_POINTS,
    CMD_MODE_WALK, CMD_NUDGE_DOWN, CMD_NUDGE_DOWN_LARGE, CMD_NUDGE_LEFT, CMD_NUDGE_LEFT_LARGE,
    CMD_NUDGE_RIGHT, CMD_NUDGE_RIGHT_LARGE, CMD_NUDGE_UP, CMD_NUDGE_UP_LARGE, CMD_SELECT_NEXT,
    CMD_SELECT_PREVIOUS, CMD_SET_DISTANCE_DISPLAY, CMD_SET_GRID_SPACING, CMD_SET_NUDGE_STEPS,
    CMD_SET_PIECE_STYLE, CMD_SET_SEAM_DIFFERENCE, CMD_SET_SNAP_STEP, CMD_TOGGLE_AUTOPAN,
    CMD_TOGGLE_CHECK_SEAMS, CMD_TOGGLE_GRID, CMD_TOGGLE_GRID_AUTO, CMD_TOGGLE_GRID_SNAP,
    CMD_TOGGLE_GUIDE_SNAP, CMD_TOGGLE_GUIDES, CMD_TOGGLE_LASSO, CMD_TOGGLE_LENGTHS,
    CMD_TOGGLE_NAMES, CMD_TOGGLE_REFERENCE_OUTLINE, CMD_TOGGLE_RULERS, CMD_TOGGLE_SEAMS,
    CMD_TOGGLE_SMART_GUIDES, CMD_TOGGLE_SNAP, CMD_WALK_BACK, CMD_WALK_FORWARD, CMD_WALK_MIRROR,
    CMD_WALK_REVERSE, CMD_ZOOM_ACTUAL, CMD_ZOOM_FIT, CMD_ZOOM_IN, CMD_ZOOM_OUT, CMD_ZOOM_TO,
};
use crate::sections::*;
use crate::shell_mod::{
    CMD_COMMAND_PALETTE, CMD_FOCUS_NEXT_PANEL, CMD_NEXT_DOCUMENT, CMD_PREFERENCES,
    CMD_PREVIOUS_DOCUMENT, CMD_QUIT, CMD_RESET_LAYOUT, CMD_SAVE_LAYOUT,
};
use crate::view_mod::CMD_FOCUS;
use crate::view3d::{
    CMD_AXES_RELATIVE, CMD_AXES_WORLD, CMD_DISPLAY_LIT, CMD_DISPLAY_SHADED, CMD_DISPLAY_WIREFRAME,
    CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM, CMD_PIVOT_ORIGIN,
    CMD_PIVOT_SELECTION, CMD_PIVOT_SMART, CMD_PROJECTION_ORTHOGRAPHIC, CMD_PROJECTION_PERSPECTIVE,
    CMD_SELECT_TOOL, CMD_SET_MOVE_STEP, CMD_SET_SCALE_STEP, CMD_SET_TURN_STEP,
    CMD_TOGGLE_MOVE_SNAP, CMD_TOGGLE_SCALE_SNAP, CMD_TOGGLE_TURN_SNAP, camera_command,
};
use crate::{MenuSection, UiRegistrar, UiRegistryError};
use seamwright_doc::view::ViewCamera;

/// One entry of a section: the id of a command or a tool.
#[derive(Clone, Copy)]
enum Placement {
    /// A command.
    Command(&'static str),
    /// A tool.
    Tool(&'static str),
}

use Placement::{Command, Tool};

/// The rows of one menu: a section and what it holds, top to bottom.
type Rows = [(MenuSection, &'static [Placement])];

/// The File menu.
const FILE: &Rows = &[
    (FILE_DOCUMENT, &[Command(CMD_NEW), Command(CMD_OPEN)]),
    (FILE_SAVE, &[Command(CMD_SAVE), Command(CMD_SAVE_AS)]),
    (FILE_CLOSE, &[Command(CMD_CLOSE)]),
    (FILE_QUIT, &[Command(CMD_QUIT)]),
];

/// The Edit menu.
const EDIT: &Rows = &[
    (EDIT_HISTORY, &[Command(CMD_UNDO), Command(CMD_REDO)]),
    (
        EDIT_CLIPBOARD,
        &[
            Command(CMD_COPY),
            Tool(TOOL_PASTE_HERE),
            Command(CMD_PASTE),
            Command(CMD_MIRROR_PASTE),
        ],
    ),
    (EDIT_DELETE, &[Command(CMD_DELETE)]),
    (
        EDIT_SELECT,
        &[
            Command(CMD_SELECT_ALL_PIECES),
            Command(CMD_CLEAR_SELECTION),
            Command(CMD_INVERT_SELECTION),
            Command(CMD_SELECT_SAME),
            Command(CMD_SELECT_NEXT),
            Command(CMD_SELECT_PREVIOUS),
        ],
    ),
    (EDIT_PREFERENCES, &[Command(CMD_PREFERENCES)]),
];

/// The View menu.
const VIEW: &Rows = &[
    (
        VIEW_ZOOM,
        &[
            Command(CMD_ZOOM_IN),
            Command(CMD_ZOOM_OUT),
            Command(CMD_ZOOM_FIT),
            Command(CMD_FOCUS),
            Command(CMD_ZOOM_ACTUAL),
            Command(CMD_ZOOM_TO),
        ],
    ),
    (VIEW_NAVIGATION, &[Command(CMD_TOGGLE_AUTOPAN)]),
    (
        SHOW_LAYERS,
        &[
            Command(CMD_TOGGLE_GRID),
            Command(CMD_TOGGLE_GRID_AUTO),
            Command(CMD_TOGGLE_RULERS),
            Command(CMD_TOGGLE_GUIDES),
            Command(CMD_TOGGLE_NAMES),
            Command(CMD_TOGGLE_LENGTHS),
            Command(CMD_TOGGLE_REFERENCE_OUTLINE),
            Command(CMD_TOGGLE_SEAMS),
            Command(CMD_TOGGLE_CHECK_SEAMS),
        ],
    ),
    (
        SHOW_SETTINGS,
        &[
            Command(CMD_SET_GRID_SPACING),
            Command(CMD_SET_PIECE_STYLE),
            Command(CMD_SET_DISTANCE_DISPLAY),
            Command(CMD_SET_SEAM_DIFFERENCE),
        ],
    ),
    (
        SNAP_TARGETS,
        &[
            Command(CMD_TOGGLE_SNAP),
            Command(CMD_TOGGLE_GRID_SNAP),
            Command(CMD_TOGGLE_GUIDE_SNAP),
            Command(CMD_TOGGLE_SMART_GUIDES),
            Command(CMD_TOGGLE_MOVE_SNAP),
            Command(CMD_TOGGLE_TURN_SNAP),
            Command(CMD_TOGGLE_SCALE_SNAP),
        ],
    ),
    (
        SNAP_SETTINGS,
        &[
            Command(CMD_SET_SNAP_STEP),
            Command(CMD_SET_MOVE_STEP),
            Command(CMD_SET_TURN_STEP),
            Command(CMD_SET_SCALE_STEP),
        ],
    ),
    (
        CAMERA_CAMERAS,
        &[
            Command(camera_command(ViewCamera::Free)),
            Command(camera_command(ViewCamera::Top)),
            Command(camera_command(ViewCamera::Bottom)),
            Command(camera_command(ViewCamera::Front)),
            Command(camera_command(ViewCamera::Back)),
            Command(camera_command(ViewCamera::Left)),
            Command(camera_command(ViewCamera::Right)),
        ],
    ),
    (
        CAMERA_PROJECTION,
        &[
            Command(CMD_PROJECTION_PERSPECTIVE),
            Command(CMD_PROJECTION_ORTHOGRAPHIC),
        ],
    ),
    (
        CAMERA_PIVOT,
        &[
            Command(CMD_PIVOT_ORIGIN),
            Command(CMD_PIVOT_SELECTION),
            Command(CMD_PIVOT_SMART),
        ],
    ),
    (
        NAMED_VIEW_COMMANDS,
        &[
            Command(CMD_SAVE_VIEW),
            Command(CMD_UPDATE_VIEW),
            Command(CMD_RENAME_VIEW),
            Command(CMD_DELETE_VIEW),
        ],
    ),
    (
        DISPLAY_MODE_COMMANDS,
        &[
            Command(CMD_DISPLAY_WIREFRAME),
            Command(CMD_DISPLAY_SHADED),
            Command(CMD_DISPLAY_LIT),
        ],
    ),
];

/// The Tools menu.
const TOOLS: &Rows = &[
    (
        TOOLS_MODES,
        &[
            Command(CMD_MODE_PIECES),
            Command(CMD_MODE_POINTS),
            Command(CMD_MODE_CURVATURE),
            Command(CMD_MODE_MEASURE),
            Command(CMD_MODE_WALK),
        ],
    ),
    (
        TRANSFORM_COMMANDS,
        &[
            Command(CMD_SELECT_TOOL),
            Command(CMD_GIZMO_MOVE),
            Command(CMD_GIZMO_ROTATE),
            Command(CMD_GIZMO_SCALE),
            Command(CMD_GIZMO_TRANSFORM),
        ],
    ),
    (
        TRANSFORM_AXES,
        &[Command(CMD_AXES_WORLD), Command(CMD_AXES_RELATIVE)],
    ),
    (
        TOOLS_DRAW,
        &[
            Tool(TOOL_POLYGON),
            Tool(TOOL_RECTANGLE),
            Tool(TOOL_ELLIPSE),
            Tool(TOOL_FREEHAND),
        ],
    ),
    (
        TOOLS_INTERNAL,
        &[
            Tool(TOOL_INTERNAL_POLYGON),
            Tool(TOOL_INTERNAL_RECTANGLE),
            Tool(TOOL_INTERNAL_ELLIPSE),
            Tool(TOOL_PERPENDICULAR_LINE),
        ],
    ),
    (TOOLS_MODIFY, &[Tool(TOOL_ROUND_CORNER)]),
    (TOOLS_OPTIONS, &[Command(CMD_TOGGLE_LASSO)]),
    (
        WALK_COMMANDS,
        &[
            Command(CMD_WALK_FORWARD),
            Command(CMD_WALK_BACK),
            Command(CMD_WALK_REVERSE),
            Command(CMD_WALK_MIRROR),
        ],
    ),
];

/// The Piece menu.
const PIECE: &Rows = &[
    (
        NEW_PIECE_COMMANDS,
        &[
            Command(CMD_CREATE_RECTANGLE),
            Command(CMD_CREATE_ELLIPSE),
            Command(CMD_CREATE_CIRCLE),
            Command(CMD_CREATE_POLYGON),
            Command(CMD_CREATE_SPIRAL),
            Command(CMD_CREATE_FREEHAND),
        ],
    ),
    (
        INTERNAL_COMMANDS,
        &[
            Command(CMD_ADD_INTERNAL_RECTANGLE),
            Command(CMD_ADD_INTERNAL_ELLIPSE),
            Command(CMD_ADD_INTERNAL_CIRCLE),
            Command(CMD_ADD_INTERNAL_POLYGON),
            Command(CMD_ADD_PERPENDICULAR_LINE),
            Command(CMD_SET_CONTOUR_ROLE),
        ],
    ),
    (
        ADD_PRIMITIVE_COMMANDS,
        &[
            Command(CMD_ADD_CONE),
            Command(CMD_ADD_CUBE),
            Command(CMD_ADD_CAPSULE),
            Command(CMD_ADD_SPHERE),
        ],
    ),
    (
        PIECE_TRANSFORM,
        &[
            Command(CMD_MOVE),
            Command(CMD_ROTATE),
            Command(CMD_SCALE),
            Command(CMD_FLIP),
            Command(CMD_ALIGN),
            Command(CMD_DISTRIBUTE),
        ],
    ),
    (
        NUDGE_SMALL,
        &[
            Command(CMD_NUDGE_LEFT),
            Command(CMD_NUDGE_RIGHT),
            Command(CMD_NUDGE_UP),
            Command(CMD_NUDGE_DOWN),
        ],
    ),
    (
        NUDGE_LARGE,
        &[
            Command(CMD_NUDGE_LEFT_LARGE),
            Command(CMD_NUDGE_RIGHT_LARGE),
            Command(CMD_NUDGE_UP_LARGE),
            Command(CMD_NUDGE_DOWN_LARGE),
        ],
    ),
    (NUDGE_SETTINGS, &[Command(CMD_SET_NUDGE_STEPS)]),
    (
        PIECE_LOCK,
        &[
            Command(CMD_LOCK_SELECTION),
            Command(CMD_LOCK_ALL),
            Command(CMD_UNLOCK_ALL),
        ],
    ),
];

/// The Draft menu.
const DRAFT: &Rows = &[
    (
        DRAFT_POINTS,
        &[
            Command(CMD_ADD_POINT),
            Command(CMD_SPLIT_SEGMENT),
            Command(CMD_ADD_POINT_AT_INTERSECTION),
            Command(CMD_ADD_CURVE_POINT),
            Command(CMD_CONVERT_POINT),
            Command(CMD_SET_HANDLE),
        ],
    ),
    (
        DRAFT_CURVES,
        &[
            Command(CMD_BEND_SEGMENT),
            Command(CMD_SCALE_CURVATURE),
            Command(CMD_SMOOTH_CORNER),
            Command(CMD_REDUCE_POINTS),
            Command(CMD_STRAIGHTEN_SEGMENT),
            Command(CMD_CURVE_TO_CURVE_POINTS),
        ],
    ),
    (
        GUIDES_COMMANDS,
        &[
            Command(CMD_ADD_GUIDE),
            Command(CMD_ADD_GUIDE_ALONG_SEGMENT),
            Command(CMD_ADD_GUIDE_THROUGH_POINTS),
            Command(CMD_MOVE_GUIDE),
            Command(CMD_FLIP_GUIDE),
            Command(CMD_OFFSET_GUIDES),
            Command(CMD_DELETE_ALL_GUIDES),
        ],
    ),
];

/// The Sewing menu.
const SEWING: &Rows = &[(
    SEWING_SEAMS,
    &[
        Tool(TOOL_SEW),
        Tool(TOOL_FREE_SEW),
        Command(CMD_REVERSE_SEAM),
    ],
)];

/// The Window menu.
const WINDOW: &Rows = &[
    (
        WINDOW_DOCUMENTS,
        &[Command(CMD_NEXT_DOCUMENT), Command(CMD_PREVIOUS_DOCUMENT)],
    ),
    (
        LAYOUTS_COMMANDS,
        &[Command(CMD_SAVE_LAYOUT), Command(CMD_RESET_LAYOUT)],
    ),
    (WINDOW_LAYOUTS, &[Command(CMD_FOCUS_NEXT_PANEL)]),
];

/// The Help menu.
const HELP: &Rows = &[(HELP_PALETTE, &[Command(CMD_COMMAND_PALETTE)])];

/// Places every built-in command and tool into its section.
///
/// # Errors
///
/// Fails when the engine registry lacks a command or tool of the table.
pub(crate) fn register_builtin_tree(
    registrar: &mut UiRegistrar<'_>,
) -> Result<(), UiRegistryError> {
    for rows in [FILE, EDIT, VIEW, TOOLS, PIECE, DRAFT, SEWING, WINDOW, HELP] {
        for (section, placements) in rows {
            for placement in *placements {
                match placement {
                    Command(id) => {
                        let id = CommandId::parse(id)
                            .expect("the built-in command ids are qualified names");
                        registrar.menu_item(*section, &id)?;
                    }
                    Tool(id) => {
                        let id =
                            ToolId::parse(id).expect("the built-in tool ids are qualified names");
                        registrar.tool_item(*section, &id)?;
                    }
                }
            }
        }
    }
    Ok(())
}
