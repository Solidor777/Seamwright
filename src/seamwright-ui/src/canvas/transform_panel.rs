// SPDX-License-Identifier: GPL-3.0-only
//! The transform panel: the position and size of the selection as typed fields.
//!
//! The fields read the exact bounds of the selected objects. Every edit is queued as a run of
//! `pattern.move`, `pattern.scale` or `pattern.rotate` on the selection, and the steps of one drag
//! share a gesture, so a drag is one undo step.

use glam::DVec2;
use seamwright_cmd::CommandId;
use seamwright_cmd::builtin::pattern::ops::objects_bounds;
use seamwright_cmd::builtin::pattern::{CMD_MOVE, CMD_ROTATE, CMD_SCALE};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{ChoiceOption, GestureId, ParamType, ParamValues, Unit, Value};
use seamwright_geom::Aabb;

use super::{command_id, param_name, required};
use crate::editors::{EditorEnv, FieldValue, ParamChange, ParamEdit, show_field};
use crate::panel_context::{follow_focus, scrolled_rows};
use crate::property_heading::property_heading;
use crate::{PanelContext, PanelView, SchemaOwner, Text};

/// The property id and the scope of the one property the panel shows.
const PROPERTY: &str = "canvas.transform";

/// The smallest width or height the fields take, in millimetres.
const MIN_SIZE_MM: f64 = 0.001;

/// The point of the bounds of the selection that the position fields name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    /// The upper left corner.
    TopLeft,
    /// The middle of the top edge.
    Top,
    /// The upper right corner.
    TopRight,
    /// The middle of the left edge.
    Left,
    /// The centre of the bounds.
    Centre,
    /// The middle of the right edge.
    Right,
    /// The lower left corner.
    BottomLeft,
    /// The middle of the bottom edge.
    Bottom,
    /// The lower right corner.
    BottomRight,
}

/// Every anchor with its option id, in the order the choice lists them.
const ANCHORS: [(Anchor, &str, Text); 9] = [
    (Anchor::TopLeft, "top_left", Text::TransformAnchorTopLeft),
    (Anchor::Top, "top", Text::TransformAnchorTop),
    (Anchor::TopRight, "top_right", Text::TransformAnchorTopRight),
    (Anchor::Left, "left", Text::TransformAnchorLeft),
    (Anchor::Centre, "centre", Text::TransformAnchorCentre),
    (Anchor::Right, "right", Text::TransformAnchorRight),
    (
        Anchor::BottomLeft,
        "bottom_left",
        Text::TransformAnchorBottomLeft,
    ),
    (Anchor::Bottom, "bottom", Text::TransformAnchorBottom),
    (
        Anchor::BottomRight,
        "bottom_right",
        Text::TransformAnchorBottomRight,
    ),
];

impl Anchor {
    /// The option id of this anchor.
    fn id(self) -> &'static str {
        ANCHORS
            .iter()
            .find(|(anchor, _, _)| *anchor == self)
            .map_or("centre", |(_, id, _)| id)
    }

    /// The anchor with the option id `id`.
    fn from_id(id: &str) -> Option<Anchor> {
        ANCHORS
            .iter()
            .find(|(_, option, _)| *option == id)
            .map(|(anchor, _, _)| *anchor)
    }

    /// The position of this anchor on `bounds`, in millimetres. The pattern plane is y up, so the
    /// top edge is the greatest y.
    fn point(self, bounds: &Aabb) -> DVec2 {
        let (along_x, along_y) = match self {
            Anchor::TopLeft => (0.0, 1.0),
            Anchor::Top => (0.5, 1.0),
            Anchor::TopRight => (1.0, 1.0),
            Anchor::Left => (0.0, 0.5),
            Anchor::Centre => (0.5, 0.5),
            Anchor::Right => (1.0, 0.5),
            Anchor::BottomLeft => (0.0, 0.0),
            Anchor::Bottom => (0.5, 0.0),
            Anchor::BottomRight => (1.0, 0.0),
        };
        bounds.min + bounds.size() * DVec2::new(along_x, along_y)
    }
}

/// One command the panel asks the shell to run.
struct Request {
    /// The command to run.
    command: &'static str,
    /// The parameters of the run.
    params: ParamValues,
    /// The drag the run belongs to.
    gesture: Option<GestureId>,
}

/// The view of the transform panel.
pub(super) struct TransformPanelView {
    /// The point of the bounds the position fields name.
    anchor: Anchor,
    /// Whether a typed width or height scales both sides by one factor.
    keep_ratio: bool,
}

impl TransformPanelView {
    /// A view anchored at the centre that keeps the aspect ratio.
    pub(super) fn new() -> TransformPanelView {
        TransformPanelView {
            anchor: Anchor::Centre,
            keep_ratio: true,
        }
    }
}

impl Default for TransformPanelView {
    fn default() -> TransformPanelView {
        TransformPanelView::new()
    }
}

/// The value of the number parameter `name` in the parameters of a run.
fn number_params(values: &[(&str, Value)]) -> ParamValues {
    let mut params = ParamValues::new();
    for (name, value) in values {
        params.insert(param_name(name), value.clone());
    }
    params
}

/// The new number of a change of a number field, or `None` for any other change.
fn new_number(change: &ParamChange) -> Option<f64> {
    match &change.edit {
        ParamEdit::Set(Value::Number { value, .. }) => Some(*value),
        _ => None,
    }
}

/// What the panel reads of the active document.
struct Reading {
    /// The exact bounds of the selection, or `None` for an empty or unmeasurable selection.
    bounds: Option<Aabb>,
    /// Whether the selection is one point.
    single_point: bool,
}

impl TransformPanelView {
    /// The bounds of the selection of the active document.
    fn read(cx: &PanelContext<'_>) -> Reading {
        let Some(open) = cx.session().active_document() else {
            return Reading {
                bounds: None,
                single_point: false,
            };
        };
        let ids = open.selection().ids();
        let geometry = PatternGeometry::build(open.editor().document());
        Reading {
            bounds: objects_bounds(&geometry, ids),
            single_point: ids.len() == 1 && geometry.point(ids[0]).is_some(),
        }
    }

    /// The scale run for new sizes of the bounds about `pivot`: factors `x` and `y`.
    fn scale(factor: DVec2, pivot: DVec2, gesture: Option<GestureId>) -> Request {
        let params = number_params(&[
            ("x", Value::number(factor.x)),
            ("y", Value::number(factor.y)),
            ("pivot_mode", Value::Choice("point".to_owned())),
            ("pivot", Value::Point(pivot)),
        ]);
        Request {
            command: CMD_SCALE,
            params,
            gesture,
        }
    }
}

impl PanelView for TransformPanelView {
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        scrolled_rows(ui, |ui| self.fields(ui, cx));
    }
}

impl TransformPanelView {
    /// Draws the heading and the rows of fields, and queues the edits the user makes.
    fn fields(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        let reading = TransformPanelView::read(cx);
        let owner_command: CommandId = command_id(CMD_MOVE);
        let enabled = reading.bounds.is_some() && cx.session().is_enabled(&owner_command);
        let bounds = reading.bounds.unwrap_or(Aabb {
            min: DVec2::ZERO,
            max: DVec2::ZERO,
        });
        let size = bounds.size();
        let anchor_at = self.anchor.point(&bounds);
        let mut requests = Vec::new();
        let units = cx.property_units(PROPERTY);
        let picked = {
            let heading = cx.session().registry().panel(cx.panel());
            let heading = heading.map_or_else(
                || cx.panel().to_string(),
                |def| cx.strings().panel_label(def).to_string(),
            );
            let choice = cx.unit_override(PROPERTY);
            ui.horizontal(|ui| {
                property_heading(ui, &heading, true, choice, cx.units().length, cx.strings())
            })
            .inner
        };
        {
            let strings = cx.strings();
            let env = EditorEnv {
                strings,
                units: &units,
                owner: SchemaOwner::Command(&owner_command),
                enabled,
            };
            let always = EditorEnv {
                enabled: true,
                ..env
            };
            let sized = EditorEnv {
                enabled: enabled && !reading.single_point,
                ..env
            };
            let keep_ratio = self.keep_ratio;
            let mut anchor = self.anchor;
            let mut keep = self.keep_ratio;
            egui::Grid::new("transform_fields")
                .num_columns(4)
                .show(ui, |ui| {
                    let label = strings.text(Text::TransformAnchor);
                    ui.label(label);
                    let options = ANCHORS
                        .iter()
                        .map(|(_, id, text)| ChoiceOption {
                            id: (*id).to_owned(),
                            label: strings.text(*text).to_owned(),
                        })
                        .collect();
                    let def = required("anchor", label, ParamType::Choice { options });
                    let shown = FieldValue::Single(Value::Choice(anchor.id().to_owned()));
                    let (change, response) = show_field(ui, &def, &shown, &always);
                    follow_focus(&response);
                    if let Some(change) = change
                        && let ParamEdit::Set(Value::Choice(id)) = change.edit
                        && let Some(chosen) = Anchor::from_id(&id)
                    {
                        anchor = chosen;
                    }
                    ui.end_row();
                    let number_row = |ui: &mut egui::Ui,
                                      env: &EditorEnv<'_>,
                                      text: Text,
                                      name: &str,
                                      unit: Unit,
                                      range: (f64, f64),
                                      shown: f64|
                     -> Option<ParamChange> {
                        let label = strings.text(text);
                        ui.label(label);
                        let ty = ParamType::Number {
                            unit,
                            min: range.0,
                            max: range.1,
                        };
                        let def = required(name, label, ty);
                        let value = FieldValue::Single(Value::Number { value: shown, unit });
                        let (change, response) = show_field(ui, &def, &value, env);
                        follow_focus(&response);
                        change
                    };
                    let free = (f64::NEG_INFINITY, f64::INFINITY);
                    let positive = (MIN_SIZE_MM, f64::INFINITY);
                    let turn = (-std::f64::consts::TAU, std::f64::consts::TAU);
                    let mm = Unit::Millimetre;
                    let x = number_row(ui, &env, Text::TransformX, "x", mm, free, anchor_at.x);
                    let y = number_row(ui, &env, Text::TransformY, "y", mm, free, anchor_at.y);
                    ui.end_row();
                    let w = number_row(ui, &sized, Text::TransformWidth, "w", mm, positive, size.x);
                    let h =
                        number_row(ui, &sized, Text::TransformHeight, "h", mm, positive, size.y);
                    ui.end_row();
                    let turned = number_row(
                        ui,
                        &env,
                        Text::TransformAngle,
                        "angle",
                        Unit::Radian,
                        turn,
                        0.0,
                    );
                    ui.end_row();
                    follow_focus(&ui.checkbox(&mut keep, strings.text(Text::TransformKeepRatio)));
                    let moves = [(x, DVec2::X, anchor_at.x), (y, DVec2::Y, anchor_at.y)];
                    for (change, axis, now) in moves {
                        if let Some(change) = &change
                            && let Some(wanted) = new_number(change)
                        {
                            let params =
                                number_params(&[("delta", Value::Point(axis * (wanted - now)))]);
                            requests.push(Request {
                                command: CMD_MOVE,
                                params,
                                gesture: change.gesture,
                            });
                        }
                    }
                    for (change, along_x) in [(w, true), (h, false)] {
                        let old = if along_x { size.x } else { size.y };
                        if let Some(change) = &change
                            && let Some(wanted) = new_number(change)
                            && old > 0.0
                        {
                            let factor = wanted / old;
                            let other = if keep_ratio { factor } else { 1.0 };
                            let both = if along_x {
                                DVec2::new(factor, other)
                            } else {
                                DVec2::new(other, factor)
                            };
                            requests.push(TransformPanelView::scale(
                                both,
                                anchor_at,
                                change.gesture,
                            ));
                        }
                    }
                    if let Some(change) = &turned
                        && let Some(angle) = new_number(change)
                    {
                        let params = number_params(&[
                            ("angle", Value::rad(angle)),
                            ("pivot_mode", Value::Choice("point".to_owned())),
                            ("pivot", Value::Point(anchor_at)),
                        ]);
                        requests.push(Request {
                            command: CMD_ROTATE,
                            params,
                            gesture: change.gesture,
                        });
                    }
                });
            self.anchor = anchor;
            self.keep_ratio = keep;
        }
        if let Some(unit) = picked {
            cx.set_unit_override(PROPERTY, unit);
        }
        for request in requests {
            cx.run_command(command_id(request.command), request.params, request.gesture);
        }
    }
}
