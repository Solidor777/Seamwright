// SPDX-License-Identifier: GPL-3.0-only
//! The pattern canvas: the central panel that draws the active document's pieces, the commands
//! that move and configure its view, and the settings they keep.
//!
//! The canvas commands post requests to a `CanvasShared`; the canvas view applies them in its
//! next frame. The view builds its drawing from the pattern geometry of the active document
//! and shows it with a GPU paint callback, or with toolkit shapes when no GPU is usable.

use std::sync::Arc;

use glam::DVec2;
use seamwright_cmd::Action;
use seamwright_cmd::builtin::pattern::{
    CMD_ADD_CURVE_POINT, CMD_ADD_POINT, CMD_ADD_POINT_AT_INTERSECTION, CMD_CREATE_CIRCLE,
    CMD_CREATE_SPIRAL, CMD_SPLIT_SEGMENT, TOOL_ELLIPSE, TOOL_FREEHAND, TOOL_INTERNAL_ELLIPSE,
    TOOL_INTERNAL_POLYGON, TOOL_INTERNAL_RECTANGLE, TOOL_PERPENDICULAR_LINE, TOOL_POLYGON,
    TOOL_RECTANGLE, TOOL_ROUND_CORNER,
};
use seamwright_cmd::builtin::{CMD_REVERSE_SEAM, TOOL_FREE_SEW, TOOL_SEW};
use seamwright_cmd::{
    CheckKind, CommandContext, CommandDef, CommandError, CommandId, DockSide, InterfaceSettings,
    KeyChord, MessageDef, Mod, PanelContent, PanelDef, PanelId, Registrar, RegistryError,
    Selection, Session, ToolId,
};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::pattern::measure::DistanceMode;
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{
    ChoiceOption, Document, Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, SchemaError, Unit, Value,
};

use crate::units::display_number;
use crate::view_mod::CMD_FOCUS;
use crate::{
    BarGroup, DisplayUnits, Icon, KindDetails, PanelEdge, Strings, Text, UiMod, UiRegistrar,
    UiRegistryError,
};

/// The pick-mode buttons at the top of the canvas's grid. Each shows as pressed while its mode is
/// on and no tool runs, through the mode command's check mark.
const GRID_MODES: [(&str, Icon); 2] = [
    (CMD_MODE_PIECES, Icon::ARROW_POINTER),
    (CMD_MODE_POINTS, Icon::BEZIER_CURVE),
];

/// The tool buttons of the canvas's grid, top to bottom.
const GRID_TOOLS: [(&str, Icon); 9] = [
    (TOOL_POLYGON, Icon::DRAW_POLYGON),
    (TOOL_RECTANGLE, Icon::SQUARE_FULL),
    (TOOL_ELLIPSE, Icon::CIRCLE),
    (TOOL_FREEHAND, Icon::SIGNATURE),
    (TOOL_INTERNAL_POLYGON, Icon::PEN_NIB),
    (TOOL_INTERNAL_RECTANGLE, Icon::SQUARE_PLUS),
    (TOOL_INTERNAL_ELLIPSE, Icon::CIRCLE_PLUS),
    (TOOL_PERPENDICULAR_LINE, Icon::RULER_COMBINED),
    (TOOL_ROUND_CORNER, Icon::CIRCLE_HALF_STROKE),
];

/// The command buttons of the canvas's grid, after the tool buttons: the circle and spiral
/// pieces, which ask for their parameters, then the point commands.
const GRID_COMMANDS: [(&str, Icon); 6] = [
    (CMD_CREATE_CIRCLE, Icon::CIRCLE_DOT),
    (CMD_CREATE_SPIRAL, Icon::HURRICANE),
    (CMD_ADD_POINT, Icon::LOCATION_DOT),
    (CMD_ADD_CURVE_POINT, Icon::ROUTE),
    (CMD_SPLIT_SEGMENT, Icon::SCISSORS),
    (CMD_ADD_POINT_AT_INTERSECTION, Icon::CROSSHAIRS),
];

/// The messages of the lines the properties show for a seam, each with its English text: the
/// length of side A, the length of side B and the difference of the two, in that order. The
/// argument `length` of each is a length in millimetres.
const SEAM_LINES: [(&str, &str); 3] = [
    ("canvas.seam_length_a", "Length A: {length}"),
    ("canvas.seam_length_b", "Length B: {length}"),
    ("canvas.seam_length_difference", "Difference: {length}"),
];

/// The name of a message key of `SEAM_LINES`.
fn seam_line_key(key: &str) -> QualifiedName {
    QualifiedName::parse(key).expect("the seam message keys are qualified names")
}

/// The lines the properties show for the seam `id`: the lengths of its two sides and their
/// difference. None for a seam of which a side cannot be read.
fn seam_lines_of(document: &Document, id: ObjectId) -> Vec<Message> {
    let lengths = document
        .object(id)
        .and_then(|object| SeamView::read(object).ok())
        .and_then(|seam| seam.lengths_mm(&PatternGeometry::build(document)));
    let Some([a, b]) = lengths else {
        return Vec::new();
    };
    let length = ParamName::new("length").expect("the argument name is a valid name");
    SEAM_LINES
        .iter()
        .zip([a, b, (a - b).abs()])
        .map(|(&(key, _), mm)| {
            Message::new(seam_line_key(key)).with_arg(length.clone(), Value::mm(mm))
        })
        .collect()
}

mod drag;
mod guides;
mod hold;
mod measure;
mod navigation;
mod overlap;
mod paint;
mod rulers;
mod select;
mod settings;
mod shared;
mod snapping;
mod tool_input;
mod transform_frame;
mod transform_panel;
mod view;
mod walk;

#[cfg(test)]
mod tests;

pub(crate) use navigation::{ACTUAL_ZOOM, wheel_factor};
pub(crate) use select::{CLICK_SLOP_POINTS, DOUBLE_CLICK_SECONDS};
pub(crate) use settings::{CANVAS_FILE, CANVAS_TAG, CanvasSettings};
#[cfg(test)]
pub(crate) use shared::Backend;
pub(crate) use shared::CanvasStatus;
pub(crate) use shared::{CanvasMode, CanvasRequest, CanvasShared};
#[cfg(test)]
pub(crate) use transform_frame::rotate_handle;
pub(crate) use view::palette_of;

use settings::{PIECE_STYLES, distance_from, distance_id, style_from, style_id};
use transform_panel::TransformPanelView;
use view::CanvasView;

/// The id of the canvas panel.
pub(crate) const PANEL_CANVAS: &str = "canvas.pattern";

/// The id of the command that zooms in one step.
pub(crate) const CMD_ZOOM_IN: &str = "canvas.zoom_in";

/// The id of the command that zooms out one step.
pub(crate) const CMD_ZOOM_OUT: &str = "canvas.zoom_out";

/// The id of the command that fits every piece in the canvas.
pub(crate) const CMD_ZOOM_FIT: &str = "canvas.zoom_fit";

/// The id of the command that shows lengths at their true size.
pub(crate) const CMD_ZOOM_ACTUAL: &str = "canvas.zoom_actual";

/// The id of the command that sets the zoom to a percentage.
pub(crate) const CMD_ZOOM_TO: &str = "canvas.zoom_to";

/// The id of the command that makes a click pick whole pieces.
pub(crate) const CMD_MODE_PIECES: &str = "canvas.mode_pieces";

/// The id of the command that makes a click pick points and handles.
pub(crate) const CMD_MODE_POINTS: &str = "canvas.mode_points";

/// The id of the command that makes a drag on a segment bend it.
pub(crate) const CMD_MODE_CURVATURE: &str = "canvas.mode_curvature";

/// The id of the command that makes two clicks measure the distance between two points.
pub(crate) const CMD_MODE_MEASURE: &str = "canvas.mode_measure";

/// The id of the command that makes clicks on two outlines start a walk of one piece along the
/// other.
pub(crate) const CMD_MODE_WALK: &str = "canvas.mode_walk";

/// The id of the command that advances the walk by one nudge step.
pub(crate) const CMD_WALK_FORWARD: &str = "canvas.walk_forward";

/// The id of the command that steps the walk back by one nudge step.
pub(crate) const CMD_WALK_BACK: &str = "canvas.walk_back";

/// The id of the command that walks the moving piece against its path direction, or with it
/// again.
pub(crate) const CMD_WALK_REVERSE: &str = "canvas.walk_reverse";

/// The id of the command that reflects the walking piece, or stops reflecting it.
pub(crate) const CMD_WALK_MIRROR: &str = "canvas.walk_mirror";

/// The id of the command that sets which internal distances the canvas shows.
pub(crate) const CMD_SET_DISTANCE_DISPLAY: &str = "canvas.set_distance_display";

/// The id of the command that selects the next pickable object.
pub(crate) const CMD_SELECT_NEXT: &str = "canvas.select_next";

/// The id of the command that selects the previous pickable object.
pub(crate) const CMD_SELECT_PREVIOUS: &str = "canvas.select_previous";

/// The id of the command that empties the selection.
pub(crate) const CMD_CLEAR_SELECTION: &str = "canvas.clear_selection";

/// The id of the command that shows or hides the grid.
pub(crate) const CMD_TOGGLE_GRID: &str = "canvas.toggle_grid";

/// The id of the command that makes the grid spacing follow the zoom, or stop doing so.
pub(crate) const CMD_TOGGLE_GRID_AUTO: &str = "canvas.toggle_grid_auto";

/// The id of the command that shows or hides the rulers.
pub(crate) const CMD_TOGGLE_RULERS: &str = "canvas.toggle_rulers";

/// The id of the command that shows or hides the guide lines.
pub(crate) const CMD_TOGGLE_GUIDES: &str = "canvas.toggle_guides";

/// The id of the command that shows or hides the piece names.
pub(crate) const CMD_TOGGLE_NAMES: &str = "canvas.toggle_names";

/// The id of the command that shows or hides the segment lengths.
pub(crate) const CMD_TOGGLE_LENGTHS: &str = "canvas.toggle_lengths";

/// The id of the command that shows or hides the seams.
pub(crate) const CMD_TOGGLE_SEAMS: &str = "canvas.toggle_seams";

/// The id of the command that turns the check of the lengths of a seam's sides on or off.
pub(crate) const CMD_TOGGLE_CHECK_SEAMS: &str = "canvas.toggle_check_seams";

/// The id of the command that sets the difference of side lengths the seam check warns above.
pub(crate) const CMD_SET_SEAM_DIFFERENCE: &str = "canvas.set_seam_difference";

/// The id of the command that shows or hides the original outline during a point drag.
pub(crate) const CMD_TOGGLE_REFERENCE_OUTLINE: &str = "canvas.toggle_reference_outline";

/// The id of the command that turns panning at the edges while dragging on or off.
pub(crate) const CMD_TOGGLE_AUTOPAN: &str = "canvas.toggle_autopan";

/// The id of the command that turns lasso selection on or off.
pub(crate) const CMD_TOGGLE_LASSO: &str = "canvas.toggle_lasso";

/// The id of the command that turns snapping to the pattern's points and lines on or off.
pub(crate) const CMD_TOGGLE_SNAP: &str = "canvas.toggle_snap";

/// The id of the command that turns snapping to the grid on or off.
pub(crate) const CMD_TOGGLE_GRID_SNAP: &str = "canvas.toggle_grid_snap";

/// The id of the command that turns the alignment guides on or off.
pub(crate) const CMD_TOGGLE_SMART_GUIDES: &str = "canvas.toggle_smart_guides";

/// The id of the command that turns snapping to guides on or off.
pub(crate) const CMD_TOGGLE_GUIDE_SNAP: &str = "canvas.toggle_guide_snap";

/// The id of the command that sets how pieces are filled.
pub(crate) const CMD_SET_PIECE_STYLE: &str = "canvas.set_piece_style";

/// The id of the command that sets the distance between grid lines.
pub(crate) const CMD_SET_GRID_SPACING: &str = "canvas.set_grid_spacing";

/// The id of the command that sets the distance between the points grid snapping lands on.
pub(crate) const CMD_SET_SNAP_STEP: &str = "canvas.set_snap_step";

/// The id of the command that nudges the selection left.
pub(crate) const CMD_NUDGE_LEFT: &str = "canvas.nudge_left";

/// The id of the command that nudges the selection right.
pub(crate) const CMD_NUDGE_RIGHT: &str = "canvas.nudge_right";

/// The id of the command that nudges the selection up.
pub(crate) const CMD_NUDGE_UP: &str = "canvas.nudge_up";

/// The id of the command that nudges the selection down.
pub(crate) const CMD_NUDGE_DOWN: &str = "canvas.nudge_down";

/// The id of the command that nudges the selection left by the large step.
pub(crate) const CMD_NUDGE_LEFT_LARGE: &str = "canvas.nudge_left_large";

/// The id of the command that nudges the selection right by the large step.
pub(crate) const CMD_NUDGE_RIGHT_LARGE: &str = "canvas.nudge_right_large";

/// The id of the command that nudges the selection up by the large step.
pub(crate) const CMD_NUDGE_UP_LARGE: &str = "canvas.nudge_up_large";

/// The id of the command that nudges the selection down by the large step.
pub(crate) const CMD_NUDGE_DOWN_LARGE: &str = "canvas.nudge_down_large";

/// The id of the command that sets the nudge steps.
pub(crate) const CMD_SET_NUDGE_STEPS: &str = "canvas.set_nudge_steps";

/// The id of the panel that shows and edits the position and size of the selection.
pub(crate) const PANEL_TRANSFORM: &str = "canvas.transform";

/// The name of the distance display mode parameter.
const PARAM_MODE: &str = "mode";

/// The name of the zoom percentage parameter.
const PARAM_PERCENT: &str = "percent";

/// The name of the piece style parameter.
const PARAM_STYLE: &str = "style";

/// The name of the grid spacing parameter.
const PARAM_SPACING: &str = "spacing";

/// The name of the seam difference parameter.
const PARAM_DIFFERENCE: &str = "difference";

/// The name of the snap step parameter.
const PARAM_SNAP_STEP: &str = "step";

/// The name of the small nudge step parameter.
const PARAM_STEP: &str = "step";

/// The name of the large nudge step parameter.
const PARAM_LARGE_STEP: &str = "large_step";

/// The smallest step the nudge steps command and the snap step command take, in millimetres.
const MIN_STEP_MM: f64 = 0.001;

/// The largest step the nudge steps command and the snap step command take, in millimetres.
const MAX_STEP_MM: f64 = 1000.0;

/// The smallest zoom percentage the zoom command takes.
const MIN_PERCENT: f64 = 1.0;

/// The largest zoom percentage the zoom command takes.
const MAX_PERCENT: f64 = 100_000.0;

/// The smallest grid spacing the spacing command takes, in millimetres.
const MIN_SPACING_MM: f64 = 0.1;

/// The largest grid spacing the spacing command takes, in millimetres.
const MAX_SPACING_MM: f64 = 1000.0;

/// The smallest difference of side lengths the seam difference command takes, in millimetres.
const MIN_SEAM_DIFFERENCE_MM: f64 = 0.1;

/// The largest difference of side lengths the seam difference command takes, in millimetres.
const MAX_SEAM_DIFFERENCE_MM: f64 = 1000.0;

/// One canvas command that takes no parameter: its id, English label, default shortcut and the
/// request a run posts.
type SimpleCommand = (
    &'static str,
    &'static str,
    Option<&'static str>,
    CanvasRequest,
);

/// The tooltip of the command `id`; empty for a command whose name says all it does.
fn tip_of(id: &str) -> &'static str {
    match id {
        CMD_TOGGLE_REFERENCE_OUTLINE => "Show the piece's original outline while you edit it.",
        CMD_TOGGLE_AUTOPAN => "Pan the view when a drag reaches its edge.",
        CMD_TOGGLE_GRID_AUTO => "Grid spacing follows the zoom.",
        CMD_WALK_REVERSE => "Walk the other way round.",
        _ => "",
    }
}

/// The field of the settings that the toggle command `id` switches, or `None` for any other
/// command.
fn toggle_setting(id: &str) -> Option<fn(&CanvasSettings) -> bool> {
    Some(match id {
        CMD_TOGGLE_GRID => |settings| settings.show_grid,
        CMD_TOGGLE_GRID_AUTO => |settings| settings.grid_auto,
        CMD_TOGGLE_RULERS => |settings| settings.show_rulers,
        CMD_TOGGLE_GUIDES => |settings| settings.show_guides,
        CMD_TOGGLE_SEAMS => |settings| settings.show_seams,
        CMD_TOGGLE_CHECK_SEAMS => |settings| settings.check_seams,
        CMD_TOGGLE_NAMES => |settings| settings.show_names,
        CMD_TOGGLE_LENGTHS => |settings| settings.show_lengths,
        CMD_TOGGLE_REFERENCE_OUTLINE => |settings| settings.show_reference_outline,
        CMD_TOGGLE_AUTOPAN => |settings| settings.autopan,
        CMD_TOGGLE_LASSO => |settings| settings.lasso,
        CMD_TOGGLE_SNAP => |settings| settings.snap_geometry,
        CMD_TOGGLE_GRID_SNAP => |settings| settings.snap_grid,
        CMD_TOGGLE_SMART_GUIDES => |settings| settings.smart_guides,
        CMD_TOGGLE_GUIDE_SNAP => |settings| settings.snap_guides,
        _ => return None,
    })
}

/// The canvas mode that the mode command `id` sets, or `None` for any other command.
fn mode_of(id: &str) -> Option<CanvasMode> {
    Some(match id {
        CMD_MODE_PIECES => CanvasMode::Pieces,
        CMD_MODE_POINTS => CanvasMode::Points,
        CMD_MODE_CURVATURE => CanvasMode::Curvature,
        CMD_MODE_MEASURE => CanvasMode::Measure,
        CMD_MODE_WALK => CanvasMode::Walk,
        _ => return None,
    })
}

/// The commands that take no parameter. The commands that take a parameter are registered
/// separately.
const SIMPLE_COMMANDS: [SimpleCommand; 38] = [
    (
        CMD_ZOOM_IN,
        "Zoom In",
        Some("Mod+Equals"),
        CanvasRequest::ZoomIn,
    ),
    (
        CMD_ZOOM_OUT,
        "Zoom Out",
        Some("Mod+Minus"),
        CanvasRequest::ZoomOut,
    ),
    (
        CMD_ZOOM_FIT,
        "Zoom to Fit",
        Some("Mod+0"),
        CanvasRequest::ZoomFit,
    ),
    (
        CMD_ZOOM_ACTUAL,
        "Actual Size",
        Some("Mod+1"),
        CanvasRequest::ZoomActual,
    ),
    (
        CMD_MODE_PIECES,
        "Select Pieces",
        Some("V"),
        CanvasRequest::SetMode(CanvasMode::Pieces),
    ),
    (
        CMD_MODE_POINTS,
        "Edit Points",
        Some("D"),
        CanvasRequest::SetMode(CanvasMode::Points),
    ),
    (
        CMD_MODE_CURVATURE,
        "Edit Curvature",
        Some("C"),
        CanvasRequest::SetMode(CanvasMode::Curvature),
    ),
    (
        CMD_MODE_MEASURE,
        "Measure",
        Some("M"),
        CanvasRequest::SetMode(CanvasMode::Measure),
    ),
    (
        CMD_MODE_WALK,
        "Walk Pieces",
        Some("W"),
        CanvasRequest::SetMode(CanvasMode::Walk),
    ),
    (
        CMD_WALK_FORWARD,
        "Walk Forward",
        Some("Period"),
        CanvasRequest::WalkStep { forward: true },
    ),
    (
        CMD_WALK_BACK,
        "Walk Back",
        Some("Comma"),
        CanvasRequest::WalkStep { forward: false },
    ),
    (
        CMD_WALK_REVERSE,
        "Reverse Walk",
        None,
        CanvasRequest::ToggleWalkReverse,
    ),
    (
        CMD_WALK_MIRROR,
        "Mirror Walking Piece",
        None,
        CanvasRequest::ToggleWalkMirror,
    ),
    (
        CMD_SELECT_NEXT,
        "Select Next",
        Some("Mod+CloseBracket"),
        CanvasRequest::SelectNext,
    ),
    (
        CMD_SELECT_PREVIOUS,
        "Select Previous",
        Some("Mod+OpenBracket"),
        CanvasRequest::SelectPrevious,
    ),
    (
        CMD_TOGGLE_GRID,
        "Show Grid",
        None,
        CanvasRequest::ToggleGrid,
    ),
    (
        CMD_TOGGLE_GRID_AUTO,
        "Adaptive Grid",
        None,
        CanvasRequest::ToggleGridAuto,
    ),
    (
        CMD_TOGGLE_RULERS,
        "Show Rulers",
        None,
        CanvasRequest::ToggleRulers,
    ),
    (
        CMD_TOGGLE_GUIDES,
        "Show Guides",
        None,
        CanvasRequest::ToggleGuides,
    ),
    (
        CMD_TOGGLE_NAMES,
        "Show Piece Names",
        None,
        CanvasRequest::ToggleNames,
    ),
    (
        CMD_TOGGLE_LENGTHS,
        "Show Segment Lengths",
        None,
        CanvasRequest::ToggleLengths,
    ),
    (
        CMD_TOGGLE_REFERENCE_OUTLINE,
        "Original Outline",
        None,
        CanvasRequest::ToggleReferenceOutline,
    ),
    (
        CMD_TOGGLE_SEAMS,
        "Show Seams",
        None,
        CanvasRequest::ToggleSeams,
    ),
    (
        CMD_TOGGLE_CHECK_SEAMS,
        "Check Seams",
        None,
        CanvasRequest::ToggleCheckSeams,
    ),
    (
        CMD_TOGGLE_AUTOPAN,
        "Edge Panning",
        None,
        CanvasRequest::ToggleAutopan,
    ),
    (
        CMD_TOGGLE_LASSO,
        "Lasso Selection",
        Some("L"),
        CanvasRequest::ToggleLasso,
    ),
    (
        CMD_TOGGLE_SNAP,
        "Snap to Pattern",
        None,
        CanvasRequest::ToggleSnapGeometry,
    ),
    (
        CMD_TOGGLE_GRID_SNAP,
        "Snap to Grid",
        None,
        CanvasRequest::ToggleSnapGrid,
    ),
    (
        CMD_TOGGLE_SMART_GUIDES,
        "Smart Guides",
        None,
        CanvasRequest::ToggleSmartGuides,
    ),
    (
        CMD_TOGGLE_GUIDE_SNAP,
        "Snap to Guides",
        None,
        CanvasRequest::ToggleSnapGuides,
    ),
    (
        CMD_NUDGE_LEFT,
        "Nudge Left",
        Some("Left"),
        CanvasRequest::Nudge {
            direction: DVec2::NEG_X,
            large: false,
        },
    ),
    (
        CMD_NUDGE_RIGHT,
        "Nudge Right",
        Some("Right"),
        CanvasRequest::Nudge {
            direction: DVec2::X,
            large: false,
        },
    ),
    (
        CMD_NUDGE_UP,
        "Nudge Up",
        Some("Up"),
        CanvasRequest::Nudge {
            direction: DVec2::Y,
            large: false,
        },
    ),
    (
        CMD_NUDGE_DOWN,
        "Nudge Down",
        Some("Down"),
        CanvasRequest::Nudge {
            direction: DVec2::NEG_Y,
            large: false,
        },
    ),
    (
        CMD_NUDGE_LEFT_LARGE,
        "Nudge Left Far",
        Some("Shift+Left"),
        CanvasRequest::Nudge {
            direction: DVec2::NEG_X,
            large: true,
        },
    ),
    (
        CMD_NUDGE_RIGHT_LARGE,
        "Nudge Right Far",
        Some("Shift+Right"),
        CanvasRequest::Nudge {
            direction: DVec2::X,
            large: true,
        },
    ),
    (
        CMD_NUDGE_UP_LARGE,
        "Nudge Up Far",
        Some("Shift+Up"),
        CanvasRequest::Nudge {
            direction: DVec2::Y,
            large: true,
        },
    ),
    (
        CMD_NUDGE_DOWN_LARGE,
        "Nudge Down Far",
        Some("Shift+Down"),
        CanvasRequest::Nudge {
            direction: DVec2::NEG_Y,
            large: true,
        },
    ),
];

/// The command id `text`, one of the constants of this module.
pub(crate) fn command_id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the id constants of this module are qualified names")
}

/// The parameter name `text`, one of the constants of this module.
fn param_name(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The refusal for a required parameter that is missing or has the wrong type.
fn missing(name: &str) -> CommandError {
    CommandError::Params(SchemaError::MissingParam {
        name: param_name(name),
    })
}

/// A required parameter named `name` with the label `label` of type `ty`.
fn required(name: &str, label: &str, ty: ParamType) -> ParamDef {
    ParamDef {
        name: param_name(name),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default: None,
    }
}

/// The schema of a command whose one parameter is `def`.
fn single(def: ParamDef) -> ParamSchema {
    ParamSchema::new(vec![def])
        .expect("one parameter cannot repeat a name")
        .grouped_as_options()
}

/// The choice option for the piece style id `id`, labelled by the registry rule: the id with
/// its first letter capitalised and underscores shown as spaces.
fn style_option(id: &str) -> ChoiceOption {
    let spaced = id.replace('_', " ");
    let mut chars = spaced.chars();
    let label = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    ChoiceOption {
        id: id.to_owned(),
        label,
        tip: String::new(),
    }
}

/// The text of a zoom of `zoom` points per millimetre as a percentage of the true size.
pub(crate) fn zoom_percent_text(strings: &Strings, zoom: f64) -> String {
    let percent = format!("{:.0}", zoom / ACTUAL_ZOOM * 100.0);
    strings.format(Text::CanvasZoomPercent, &[("percent", percent.as_str())])
}

/// The status bar text about the canvas: the pattern position under the pointer and the zoom.
/// `None` while the pointer is not over the canvas.
pub(crate) fn status_text(
    strings: &Strings,
    units: &DisplayUnits,
    shared: &CanvasShared,
) -> Option<String> {
    let status = shared.status()?;
    let at = status.cursor?;
    let x = display_number(units, Unit::Millimetre, at.x);
    let y = display_number(units, Unit::Millimetre, at.y);
    let place = strings.format(Text::StatusCursor, &[("x", x.as_str()), ("y", y.as_str())]);
    Some(format!(
        "{place}  {}",
        zoom_percent_text(strings, status.view.zoom)
    ))
}

/// The parameters of a run of the zoom command for `percent`.
pub(crate) fn zoom_to_params(percent: f64) -> ParamValues {
    let mut params = ParamValues::new();
    params.insert(param_name(PARAM_PERCENT), Value::number(percent));
    params
}

/// The engine mod of the namespace `canvas`: the view commands and the canvas panel.
#[derive(Debug)]
pub(crate) struct CanvasMod {
    /// Where the commands post their requests.
    shared: CanvasShared,
}

impl CanvasMod {
    /// The mod whose commands post to `shared`.
    pub(crate) fn new(shared: CanvasShared) -> CanvasMod {
        CanvasMod { shared }
    }

    /// The command `id` labelled `label` that posts `request`.
    fn command(&self, id: &str, label: &str, request: CanvasRequest) -> CommandDef {
        let shared = self.shared.clone();
        CommandDef::new(command_id(id), label, move |_context, _params| {
            shared.post(request.clone());
            Ok(())
        })
    }

    /// `def`, the command `id`, with its tooltip when it has one and its check when the command has state: a toggle reads its
    /// setting or walk choice, and a mode command is on while no tool runs and the canvas is in
    /// its mode.
    fn with_check(&self, def: CommandDef, id: &str) -> CommandDef {
        let def = def.with_tip(tip_of(id));
        let shared = self.shared.clone();
        if let Some(setting) = toggle_setting(id) {
            return def.with_checked(CheckKind::Toggle, move |_session| {
                setting(&shared.settings())
            });
        }
        if let Some(mode) = mode_of(id) {
            return def.with_checked(CheckKind::Choice, move |session| {
                session.active_tool().is_none()
                    && shared.status().is_some_and(|status| status.mode == mode)
            });
        }
        match id {
            CMD_WALK_REVERSE => def.with_checked(CheckKind::Toggle, move |_session| {
                shared.status().is_some_and(|status| status.walk_reverse)
            }),
            CMD_WALK_MIRROR => def.with_checked(CheckKind::Toggle, move |_session| {
                shared.status().is_some_and(|status| status.walk_mirror)
            }),
            _ => def,
        }
    }

    /// The command that empties the selection of the active document. It acts on the session
    /// directly, so it works while no canvas is shown.
    fn clear_selection(&self) -> CommandDef {
        let run = |context: &mut CommandContext<'_>, _params: &ParamValues| {
            context.set_selection(Selection::new());
            Ok(())
        };
        CommandDef::new(command_id(CMD_CLEAR_SELECTION), "Clear Selection", run)
    }

    /// The command that sets the zoom to a percentage of the true size.
    fn zoom_to(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let Some(Value::Number { value, .. }) = params.get(&param_name(PARAM_PERCENT)) else {
                return Err(missing(PARAM_PERCENT));
            };
            shared.post(CanvasRequest::ZoomTo(*value));
            Ok(())
        };
        let ty = ParamType::Number {
            unit: Unit::Dimensionless,
            min: MIN_PERCENT,
            max: MAX_PERCENT,
        };
        CommandDef::new(command_id(CMD_ZOOM_TO), "Zoom To…", run).with_params(single(required(
            PARAM_PERCENT,
            "Percent",
            ty,
        )))
    }

    /// The command that sets how pieces are filled.
    fn set_piece_style(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let chosen = match params.get(&param_name(PARAM_STYLE)) {
                Some(Value::Choice(id)) => style_from(id),
                _ => None,
            };
            let style = chosen.ok_or_else(|| missing(PARAM_STYLE))?;
            shared.post(CanvasRequest::SetPieceStyle(style));
            Ok(())
        };
        let options = PIECE_STYLES
            .into_iter()
            .map(|style| style_option(style_id(style)))
            .collect();
        let ty = ParamType::Choice { options };
        CommandDef::new(command_id(CMD_SET_PIECE_STYLE), "Piece Style…", run)
            .with_params(single(required(PARAM_STYLE, "Style", ty)))
    }

    /// The command that sets which internal distances the canvas shows.
    fn set_distance_display(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let chosen = match params.get(&param_name(PARAM_MODE)) {
                Some(Value::Choice(id)) => distance_from(id),
                _ => None,
            };
            let mode = chosen.ok_or_else(|| missing(PARAM_MODE))?;
            shared.post(CanvasRequest::SetDistanceDisplay(mode));
            Ok(())
        };
        let options = [
            None,
            Some(DistanceMode::ToOutline),
            Some(DistanceMode::ToCentre),
        ]
        .into_iter()
        .map(|mode| style_option(distance_id(mode)))
        .collect();
        let ty = ParamType::Choice { options };
        CommandDef::new(
            command_id(CMD_SET_DISTANCE_DISPLAY),
            "Internal Distances…",
            run,
        )
        .with_params(single(required(PARAM_MODE, "Mode", ty)))
    }

    /// The command that sets the distance of a small and a large nudge.
    fn set_nudge_steps(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let number = |name: &str| match params.get(&param_name(name)) {
                Some(Value::Number { value, .. }) => Ok(*value),
                _ => Err(missing(name)),
            };
            shared.post(CanvasRequest::SetNudgeSteps {
                step: number(PARAM_STEP)?,
                large: number(PARAM_LARGE_STEP)?,
            });
            Ok(())
        };
        let ty = || ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_STEP_MM,
            max: MAX_STEP_MM,
        };
        let schema = ParamSchema::new(vec![
            required(PARAM_STEP, "Step", ty()),
            required(PARAM_LARGE_STEP, "Large step", ty()),
        ])
        .expect("the two parameter names differ")
        .grouped_as_options();
        CommandDef::new(command_id(CMD_SET_NUDGE_STEPS), "Nudge Steps…", run).with_params(schema)
    }

    /// The command that sets the distance between grid lines.
    fn set_grid_spacing(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let Some(Value::Number { value, .. }) = params.get(&param_name(PARAM_SPACING)) else {
                return Err(missing(PARAM_SPACING));
            };
            shared.post(CanvasRequest::SetGridSpacing(*value));
            Ok(())
        };
        let ty = ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_SPACING_MM,
            max: MAX_SPACING_MM,
        };
        CommandDef::new(command_id(CMD_SET_GRID_SPACING), "Grid Spacing…", run)
            .with_params(single(required(PARAM_SPACING, "Spacing", ty)))
    }

    /// The command that sets the difference of side lengths the seam check warns above.
    fn set_seam_difference(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let Some(Value::Number { value, .. }) = params.get(&param_name(PARAM_DIFFERENCE))
            else {
                return Err(missing(PARAM_DIFFERENCE));
            };
            shared.post(CanvasRequest::SetSeamDifference(*value));
            Ok(())
        };
        let ty = ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_SEAM_DIFFERENCE_MM,
            max: MAX_SEAM_DIFFERENCE_MM,
        };
        CommandDef::new(command_id(CMD_SET_SEAM_DIFFERENCE), "Seam Difference…", run)
            .with_params(single(required(PARAM_DIFFERENCE, "Difference", ty)))
    }
}

/// The name, in the interface settings a prompt reads, of the snap step in millimetres.
const SETTING_SNAP_STEP: &str = "canvas.snap_step";

/// The name, in the interface settings, of the 3D view's move snap step in millimetres.
pub(crate) const SETTING_MOVE_STEP: &str = "view3d.move_step";

/// The name, in the interface settings, of the 3D view's turn snap step, a number in radians.
pub(crate) const SETTING_TURN_STEP: &str = "view3d.turn_step";

/// The name, in the interface settings, of the 3D view's scale snap step, a dimensionless number
/// in percent.
pub(crate) const SETTING_SCALE_STEP: &str = "view3d.scale_step";

/// The canvas settings as the interface settings a command's prompt reads: the snap step in
/// millimetres under `canvas.snap_step`, the 3D view's three snap steps under `view3d.move_step`
/// (millimetres), `view3d.turn_step` (radians) and `view3d.scale_step` (percent), with the length of
/// the display length unit.
pub(crate) fn interface_settings(
    settings: &CanvasSettings,
    units: &DisplayUnits,
) -> InterfaceSettings {
    InterfaceSettings::new(units.from_display(Unit::Millimetre, 1.0))
        .with(SETTING_SNAP_STEP, Value::mm(settings.snap_step))
        .with(SETTING_MOVE_STEP, Value::mm(settings.move_step))
        .with(SETTING_TURN_STEP, Value::rad(settings.turn_step))
        .with(SETTING_SCALE_STEP, Value::number(settings.scale_step))
}

/// The values the prompt of `canvas.set_snap_step` opens with: the snap step field shows the
/// current step.
fn snap_step_start(_session: &Session, interface: &InterfaceSettings) -> ParamValues {
    let mut values = ParamValues::new();
    if let Some(Value::Number { value, .. }) = interface.get(SETTING_SNAP_STEP) {
        values.insert(param_name(PARAM_SNAP_STEP), Value::mm(*value));
    }
    values
}

impl CanvasMod {
    /// The command that sets the distance between the points grid snapping lands on, in
    /// millimetres.
    fn set_snap_step(&self) -> CommandDef {
        let shared = self.shared.clone();
        let run = move |_context: &mut CommandContext<'_>, params: &ParamValues| {
            let Some(Value::Number { value, .. }) = params.get(&param_name(PARAM_SNAP_STEP)) else {
                return Err(missing(PARAM_SNAP_STEP));
            };
            shared.post(CanvasRequest::SetSnapStep(*value));
            Ok(())
        };
        let ty = ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_STEP_MM,
            max: MAX_STEP_MM,
        };
        CommandDef::new(command_id(CMD_SET_SNAP_STEP), "Snap Step…", run)
            .with_params(single(required(PARAM_SNAP_STEP, "Snap step", ty)))
            .with_start(snap_step_start)
    }
}

impl Mod for CanvasMod {
    fn namespace(&self) -> &str {
        "canvas"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        for (id, label, shortcut, request) in SIMPLE_COMMANDS {
            let mut def = self.command(id, label, request);
            if let Some(text) = shortcut {
                let chord =
                    KeyChord::parse(text).expect("the shortcuts of this module are chord text");
                def = def.with_shortcut(chord);
            }
            registrar.command(self.with_check(def, id))?;
        }
        let chord = KeyChord::parse("Mod+Shift+A").expect("the shortcut is chord text");
        registrar.command(self.clear_selection().with_shortcut(chord))?;
        registrar.command(self.zoom_to())?;
        registrar.command(self.set_piece_style())?;
        registrar.command(self.set_grid_spacing())?;
        registrar.command(self.set_seam_difference())?;
        registrar.command(self.set_snap_step())?;
        registrar.command(self.set_nudge_steps())?;
        registrar.command(self.set_distance_display())?;
        for (key, english) in SEAM_LINES {
            registrar.message(MessageDef::new(seam_line_key(key), english))?;
        }
        let id = PanelId::parse(PANEL_CANVAS).expect("the panel id constant is a qualified name");
        registrar.panel(PanelDef {
            id,
            label: "Pattern".to_owned(),
            tip: String::new(),
            default_dock: DockSide::Center,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })?;
        let transform =
            PanelId::parse(PANEL_TRANSFORM).expect("the panel id constant is a qualified name");
        registrar.panel(PanelDef {
            id: transform,
            label: "Transform".to_owned(),
            tip: String::new(),
            default_dock: DockSide::Right,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })
    }
}

/// The interface mod of the namespace `canvas`: the canvas views.
pub(crate) struct CanvasUiMod {
    /// What the canvas views share with the commands.
    shared: CanvasShared,
}

impl CanvasUiMod {
    /// The interface mod whose views read and report through `shared`.
    pub(crate) fn new(shared: CanvasShared) -> CanvasUiMod {
        CanvasUiMod { shared }
    }
}

impl UiMod for CanvasUiMod {
    fn namespace(&self) -> &str {
        "canvas"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let panel =
            PanelId::parse(PANEL_CANVAS).expect("the panel id constant is a qualified name");
        let shared = self.shared.clone();
        let factory = Arc::new(move || Box::new(CanvasView::new(shared.clone())) as _);
        registrar.panel_view(&panel, factory)?;
        let reverse = CommandId::parse(CMD_REVERSE_SEAM)
            .expect("the command id constants are qualified names");
        let details = KindDetails {
            lines: seam_lines_of,
            commands: vec![reverse],
        };
        registrar.kind_details(&SewingKinds::new().seam, details)?;
        let grid_snap = CommandId::parse(CMD_TOGGLE_GRID_SNAP)
            .expect("the command id constants are qualified names");
        registrar.bar_toggle(&panel, BarGroup::End, &grid_snap, Icon::MAGNET)?;
        let snap_step = CommandId::parse(CMD_SET_SNAP_STEP)
            .expect("the command id constants are qualified names");
        registrar.bar_number(&panel, BarGroup::End, &snap_step)?;
        let focus = CommandId::parse(CMD_FOCUS).expect("the command id constant is qualified");
        registrar.bar_button(&panel, BarGroup::End, &focus, Icon::EXPAND)?;
        registrar.panel_toolbar_edge(&panel, PanelEdge::Right)?;
        for (id, icon) in GRID_MODES {
            let command =
                CommandId::parse(id).expect("the command id constants are qualified names");
            registrar.panel_toolbar_item(&panel, &command, icon)?;
        }
        for (id, icon) in GRID_TOOLS {
            let tool = ToolId::parse(id).expect("the tool id constants are qualified names");
            registrar.panel_tool_item(&panel, &tool, icon)?;
        }
        let sewing = [
            (TOOL_SEW, Icon::LINK),
            (TOOL_FREE_SEW, Icon::ARROWS_LEFT_RIGHT_TO_LINE),
        ]
        .map(|(id, icon)| {
            let tool = ToolId::parse(id).expect("the tool id constants are qualified names");
            (Action::Tool(tool), icon)
        });
        registrar.panel_toolbar_slot(&panel, &sewing)?;
        for (id, icon) in GRID_COMMANDS {
            let command =
                CommandId::parse(id).expect("the command id constants are qualified names");
            registrar.panel_toolbar_item(&panel, &command, icon)?;
        }
        let transform =
            PanelId::parse(PANEL_TRANSFORM).expect("the panel id constant is a qualified name");
        registrar.panel_view(&transform, Arc::new(|| Box::new(TransformPanelView::new())))
    }
}
