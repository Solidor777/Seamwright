// SPDX-License-Identifier: GPL-3.0-only
//! The canvas settings: the grid, the labels and the piece style, kept in a settings file.
//!
//! The body of the file holds `grid_spacing` (the grid size, millimetres), `snap_step`
//! (millimetres), `grid_auto`, `show_grid`,
//! `show_rulers`, `show_guides`, `show_names`, `show_lengths`, `show_reference_outline`, `piece_style`, `autopan`,
//! `lasso`, `nudge_step` and `nudge_large_step` (both millimetres), `snap_geometry`, `snap_grid`,
//! `smart_guides`, `snap_guides`, `distance_display` (`off`, `outline` or `centre`), `show_seams`,
//! `check_seams` and `seam_difference_mm` (millimetres), and the 3D view's
//! `pivot_mode` (`origin`, `selection` or `smart`), `gizmo_axes` (`world` or `relative`), `move_snap`,
//! `turn_snap` and `scale_snap`, with their steps `move_step` (millimetres), `turn_step` (radians) and
//! `scale_step` (percent). A field that is absent takes its default, so a file written by an older
//! build stays readable; a 3D view field whose value is not one it allows also takes its default.

use seamwright_doc::pattern::measure::DistanceMode;
use seamwright_render::canvas::PieceStyle;
use seamwright_render::view3d::{GizmoAxes, PivotMode};
use serde_json::{Map, Value as Json, json};

#[cfg(test)]
mod tests;

/// The name of the canvas settings file in the config folder.
pub(crate) const CANVAS_FILE: &str = "canvas.json";

/// The `format` field of the canvas settings file.
pub(crate) const CANVAS_TAG: &str = "seamwright-canvas";

/// Every piece style, in the order the style choice lists them.
pub(super) const PIECE_STYLES: [PieceStyle; 4] = [
    PieceStyle::Opaque,
    PieceStyle::Transparent,
    PieceStyle::Monochrome,
    PieceStyle::RandomColour,
];

/// The name of `style` in a settings file and in the style choice.
pub(super) fn style_id(style: PieceStyle) -> &'static str {
    match style {
        PieceStyle::Opaque => "opaque",
        PieceStyle::Transparent => "transparent",
        PieceStyle::Monochrome => "monochrome",
        PieceStyle::RandomColour => "random_colour",
    }
}

/// The piece style named `id`.
pub(super) fn style_from(id: &str) -> Option<PieceStyle> {
    PIECE_STYLES
        .into_iter()
        .find(|style| style_id(*style) == id)
}

/// The name of the internal distance display `mode` in a settings file and in the display choice:
/// `off` for none.
pub(super) fn distance_id(mode: Option<DistanceMode>) -> &'static str {
    match mode {
        None => "off",
        Some(DistanceMode::ToOutline) => "outline",
        Some(DistanceMode::ToCentre) => "centre",
    }
}

/// The internal distance display named `id`: `Some(None)` for `off`, and `None` for a name that
/// is not one of the three.
pub(super) fn distance_from(id: &str) -> Option<Option<DistanceMode>> {
    match id {
        "off" => Some(None),
        "outline" => Some(Some(DistanceMode::ToOutline)),
        "centre" => Some(Some(DistanceMode::ToCentre)),
        _ => None,
    }
}

/// What the user chose to show on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanvasSettings {
    /// The distance between grid lines at the grid's finest, in millimetres: the grid size.
    pub(crate) grid_spacing: f64,
    /// The distance between the points grid snapping lands on, in millimetres.
    pub(crate) snap_step: f64,
    /// Whether the grid spacing grows and shrinks with the zoom.
    pub(crate) grid_auto: bool,
    /// Whether the grid is drawn.
    pub(crate) show_grid: bool,
    /// Whether the rulers are drawn.
    pub(crate) show_rulers: bool,
    /// Whether guide lines are drawn.
    pub(crate) show_guides: bool,
    /// Whether each piece shows its name.
    pub(crate) show_names: bool,
    /// Whether each segment shows its length.
    pub(crate) show_lengths: bool,
    /// Whether a point or handle drag draws the outlines of the dragged pieces as they were when
    /// the drag started.
    pub(crate) show_reference_outline: bool,
    /// How pieces are filled.
    pub(crate) piece_style: PieceStyle,
    /// Whether a drag near the edge of the canvas pans the view.
    pub(crate) autopan: bool,
    /// Whether a drag from empty canvas draws a freehand loop that selects what it encloses,
    /// instead of a box.
    pub(crate) lasso: bool,
    /// The distance one arrow-key press moves the selection, in millimetres.
    pub(crate) nudge_step: f64,
    /// The distance one Shift+arrow-key press moves the selection, in millimetres.
    pub(crate) nudge_large_step: f64,
    /// Whether pointer positions snap to vertices, curve points, midpoints, intersections and
    /// points on lines.
    pub(crate) snap_geometry: bool,
    /// Whether pointer positions snap to grid nodes.
    pub(crate) snap_grid: bool,
    /// Whether pointer positions align with the x or y of nearby vertices.
    pub(crate) smart_guides: bool,
    /// Whether pointer positions snap to guides and their crossings.
    pub(crate) snap_guides: bool,
    /// Which distances from a selected internal contour or point to the outline are drawn, or
    /// `None` for none.
    pub(crate) distance_display: Option<DistanceMode>,
    /// Whether seams are drawn and picked.
    pub(crate) show_seams: bool,
    /// Whether a seam whose sides differ too much in length takes the warning colour.
    pub(crate) check_seams: bool,
    /// The difference of the two sides' lengths above which the check warns, in millimetres.
    pub(crate) seam_difference_mm: f64,
    /// The point the 3D view's camera orbits about.
    pub(crate) pivot_mode: PivotMode,
    /// Whether the 3D view's transform gizmo uses the world axes or the object's own.
    pub(crate) gizmo_axes: GizmoAxes,
    /// Whether a gizmo move snaps to `move_step`.
    pub(crate) move_snap: bool,
    /// The step a snapped gizmo move lands on, in millimetres.
    pub(crate) move_step: f64,
    /// Whether a gizmo turn snaps to `turn_step`.
    pub(crate) turn_snap: bool,
    /// The step a snapped gizmo turn lands on, in radians.
    pub(crate) turn_step: f64,
    /// Whether a gizmo scale snaps to `scale_step`.
    pub(crate) scale_snap: bool,
    /// The step a snapped gizmo scale lands on, in percent.
    pub(crate) scale_step: f64,
}

impl Default for CanvasSettings {
    fn default() -> CanvasSettings {
        CanvasSettings {
            grid_spacing: 10.0,
            snap_step: 25.0,
            grid_auto: true,
            show_grid: true,
            show_rulers: true,
            show_guides: true,
            show_names: true,
            show_lengths: false,
            show_reference_outline: true,
            piece_style: PieceStyle::Opaque,
            autopan: true,
            lasso: false,
            nudge_step: 1.0,
            nudge_large_step: 10.0,
            snap_geometry: true,
            snap_grid: false,
            smart_guides: true,
            snap_guides: true,
            distance_display: None,
            show_seams: true,
            check_seams: false,
            seam_difference_mm: 3.0,
            pivot_mode: PivotMode::Origin,
            gizmo_axes: GizmoAxes::World,
            move_snap: false,
            move_step: 10.0,
            turn_snap: false,
            turn_step: std::f64::consts::PI / 12.0,
            scale_snap: false,
            scale_step: 10.0,
        }
    }
}

/// The refusal that names the field `field`.
fn refused(field: &str) -> String {
    format!("the `{field}` field is not a value it allows")
}

/// The positive finite number `field` of `body`, or `default` when the field is absent.
fn length(body: &Map<String, Json>, field: &str, default: f64) -> Result<f64, String> {
    match body.get(field) {
        None => Ok(default),
        Some(json) => json
            .as_f64()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| refused(field)),
    }
}

/// The flag `field` of `body`, or `default` when the field is absent.
fn flag(body: &Map<String, Json>, field: &str, default: bool) -> Result<bool, String> {
    match body.get(field) {
        None => Ok(default),
        Some(json) => json.as_bool().ok_or_else(|| refused(field)),
    }
}

/// The positive finite number `field` of `body`, or `default` when the field is absent or holds
/// anything else.
fn length_or(body: &Map<String, Json>, field: &str, default: f64) -> f64 {
    body.get(field)
        .and_then(Json::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(default)
}

/// The flag `field` of `body`, or `default` when the field is absent or holds anything else.
fn flag_or(body: &Map<String, Json>, field: &str, default: bool) -> bool {
    body.get(field).and_then(Json::as_bool).unwrap_or(default)
}

impl CanvasSettings {
    /// The difference of side lengths in millimetres above which a seam takes the warning colour,
    /// or `None` while seams are not checked.
    pub(crate) fn seam_check_mm(&self) -> Option<f64> {
        self.check_seams.then_some(self.seam_difference_mm)
    }

    /// The body of a settings file that holds these settings.
    pub(crate) fn to_json(&self) -> Map<String, Json> {
        let json = json!({
            "grid_spacing": self.grid_spacing,
            "snap_step": self.snap_step,
            "grid_auto": self.grid_auto,
            "show_grid": self.show_grid,
            "show_rulers": self.show_rulers,
            "show_guides": self.show_guides,
            "show_names": self.show_names,
            "show_lengths": self.show_lengths,
            "show_reference_outline": self.show_reference_outline,
            "piece_style": style_id(self.piece_style),
            "autopan": self.autopan,
            "lasso": self.lasso,
            "nudge_step": self.nudge_step,
            "nudge_large_step": self.nudge_large_step,
            "snap_geometry": self.snap_geometry,
            "snap_grid": self.snap_grid,
            "smart_guides": self.smart_guides,
            "snap_guides": self.snap_guides,
            "distance_display": distance_id(self.distance_display),
            "show_seams": self.show_seams,
            "check_seams": self.check_seams,
            "seam_difference_mm": self.seam_difference_mm,
            "pivot_mode": self.pivot_mode.id(),
            "gizmo_axes": self.gizmo_axes.id(),
            "move_snap": self.move_snap,
            "move_step": self.move_step,
            "turn_snap": self.turn_snap,
            "turn_step": self.turn_step,
            "scale_snap": self.scale_snap,
            "scale_step": self.scale_step,
        });
        match json {
            Json::Object(body) => body,
            _ => Map::new(),
        }
    }

    /// The settings in the body of a settings file. A field that is absent takes its default;
    /// a field with a value outside its set is an error that names the field.
    pub(crate) fn from_json(body: &Map<String, Json>) -> Result<CanvasSettings, String> {
        let defaults = CanvasSettings::default();
        let grid_spacing = match body.get("grid_spacing") {
            None => defaults.grid_spacing,
            Some(json) => json
                .as_f64()
                .filter(|spacing| spacing.is_finite() && *spacing > 0.0)
                .ok_or_else(|| refused("grid_spacing"))?,
        };
        let piece_style = match body.get("piece_style") {
            None => defaults.piece_style,
            Some(json) => json
                .as_str()
                .and_then(style_from)
                .ok_or_else(|| refused("piece_style"))?,
        };
        let distance_display = match body.get("distance_display") {
            None => defaults.distance_display,
            Some(json) => json
                .as_str()
                .and_then(distance_from)
                .ok_or_else(|| refused("distance_display"))?,
        };
        Ok(CanvasSettings {
            grid_spacing,
            snap_step: length(body, "snap_step", defaults.snap_step)?,
            grid_auto: flag(body, "grid_auto", defaults.grid_auto)?,
            show_grid: flag(body, "show_grid", defaults.show_grid)?,
            show_rulers: flag(body, "show_rulers", defaults.show_rulers)?,
            show_guides: flag(body, "show_guides", defaults.show_guides)?,
            show_names: flag(body, "show_names", defaults.show_names)?,
            show_lengths: flag(body, "show_lengths", defaults.show_lengths)?,
            show_reference_outline: flag(
                body,
                "show_reference_outline",
                defaults.show_reference_outline,
            )?,
            piece_style,
            autopan: flag(body, "autopan", defaults.autopan)?,
            lasso: flag(body, "lasso", defaults.lasso)?,
            nudge_step: length(body, "nudge_step", defaults.nudge_step)?,
            nudge_large_step: length(body, "nudge_large_step", defaults.nudge_large_step)?,
            snap_geometry: flag(body, "snap_geometry", defaults.snap_geometry)?,
            snap_grid: flag(body, "snap_grid", defaults.snap_grid)?,
            smart_guides: flag(body, "smart_guides", defaults.smart_guides)?,
            snap_guides: flag(body, "snap_guides", defaults.snap_guides)?,
            distance_display,
            show_seams: flag(body, "show_seams", defaults.show_seams)?,
            check_seams: flag(body, "check_seams", defaults.check_seams)?,
            seam_difference_mm: length(body, "seam_difference_mm", defaults.seam_difference_mm)?,
            pivot_mode: body
                .get("pivot_mode")
                .and_then(Json::as_str)
                .and_then(PivotMode::from_id)
                .unwrap_or(defaults.pivot_mode),
            gizmo_axes: body
                .get("gizmo_axes")
                .and_then(Json::as_str)
                .and_then(GizmoAxes::from_id)
                .unwrap_or(defaults.gizmo_axes),
            move_snap: flag_or(body, "move_snap", defaults.move_snap),
            move_step: length_or(body, "move_step", defaults.move_step),
            turn_snap: flag_or(body, "turn_snap", defaults.turn_snap),
            turn_step: length_or(body, "turn_step", defaults.turn_step),
            scale_snap: flag_or(body, "scale_snap", defaults.scale_snap),
            scale_step: length_or(body, "scale_step", defaults.scale_step),
        })
    }
}
