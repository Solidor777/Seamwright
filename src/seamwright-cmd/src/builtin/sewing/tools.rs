// SPDX-License-Identifier: GPL-3.0-only
//! The tools that sew: Sew takes two edges with a click each, and Free Sew takes two stretches
//! with a click at each end.
//!
//! A click is a position in pattern millimetres. It takes places on any contour, locked or not,
//! and the tool ends by running the sew command with the two sides.

use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::{
    ContourGeom, ContourPlace, MIN_SIDE_MM, PatternGeometry, SeamSide, SideGeom, place_at,
};
use seamwright_doc::sewing::side_values;
use seamwright_doc::{
    Message, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, QualifiedName, Unit, Value,
};

use super::{CMD_SEW, MSG_NO_LENGTH, MSG_OVERLAP, key};
use crate::{
    CommandId, MessageDef, PickKind, PointerInput, Preview, PreviewShape, Prompt, Registrar,
    RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep, ToolView,
};

#[cfg(test)]
mod tests;

/// The id of the tool that sews two edges.
pub const TOOL_SEW: &str = "sewing.sew_tool";
/// The id of the tool that sews two stretches.
pub const TOOL_FREE_SEW: &str = "sewing.free_sew_tool";

/// The key of the message for a click with no edge near it.
const MSG_NO_EDGE: &str = "sewing.no_edge";
/// The key of the message for the edge that the first click took.
const MSG_SAME_EDGE: &str = "sewing.same_edge";
/// The key of the message for a length that the contour does not hold.
const MSG_TOO_LONG: &str = "sewing.too_long";
/// The key of the note that gives the length of one side.
const NOTE_LENGTH: &str = "sewing.length_note";
/// The key of the note that gives both lengths and their difference.
const NOTE_DIFFERENCE: &str = "sewing.difference_note";
/// The prompt of the Sew tool that holds no edge.
const PROMPT_FIRST_EDGE: &str = "sewing.prompt_first_edge";
/// The prompt of the Sew tool that holds the first edge.
const PROMPT_SECOND_EDGE: &str = "sewing.prompt_second_edge";
/// The prompt of the Free Sew tool before its first click.
const PROMPT_FIRST_START: &str = "sewing.prompt_first_start";
/// The prompt of the Free Sew tool that holds the start of the first stretch.
const PROMPT_FIRST_END: &str = "sewing.prompt_first_end";
/// The prompt of the Free Sew tool that holds the first stretch.
const PROMPT_SECOND_START: &str = "sewing.prompt_second_start";
/// The prompt of the Free Sew tool that holds the start of the second stretch.
const PROMPT_SECOND_END: &str = "sewing.prompt_second_end";

/// The name of the typed length of a stretch, in millimetres.
const LENGTH: &str = "length";
/// The tolerance, in millimetres, that the lit sides are flattened to.
const PREVIEW_TOLERANCE_MM: f64 = 0.05;
/// The length of the arrow on a lit side, in pick distances.
const ARROW_TOLERANCES: f64 = 3.0;
/// The error of adding up curve lengths, millimetres: a length this far past a limit is on it.
const ROUND_OFF_MM: f64 = 1e-9;

/// The parameter name of the typed length.
fn length_name() -> ParamName {
    ParamName::new(LENGTH).expect("the typed length name is a valid name")
}

/// The message keyed `text`, one of the constants of this module or its parent.
fn message(text: &str) -> Message {
    Message::new(key(text))
}

/// The refusal of an input with the message keyed `text`.
fn rejected(text: &str) -> ToolError {
    ToolError::Rejected(message(text))
}

/// A note with the key `text` whose arguments are the lengths `args`, millimetres.
fn note(text: &str, args: &[(&str, f64)]) -> Message {
    args.iter().fold(message(text), |note, &(name, mm)| {
        let name = ParamName::new(name).expect("the note argument names are valid names");
        note.with_arg(name, Value::mm(mm))
    })
}

/// The note over a second side of `b_mm` millimetres beside a first one of `a_mm`.
fn difference_note(a_mm: f64, b_mm: f64) -> Message {
    let args = [("a", a_mm), ("b", b_mm), ("d", (a_mm - b_mm).abs())];
    note(NOTE_DIFFERENCE, &args)
}

/// A place of a contour under the pointer.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// The contour.
    contour: ObjectId,
    /// The length along the contour's path from its first vertex, millimetres.
    at_mm: f64,
    /// The point, in pattern millimetres.
    point: DVec2,
}

/// The place of `contour` nearest to `at`, and its distance, millimetres.
fn spot_on(contour: &ContourGeom, at: DVec2) -> (Spot, f64) {
    let nearest = contour.path.closest(at);
    let spot = Spot {
        contour: contour.id,
        at_mm: contour.path.length_at(nearest.index, nearest.t),
        point: nearest.point,
    };
    (spot, nearest.distance)
}

/// The contour and the place on it nearest to the pointer, among the places within the pick
/// distance.
fn under<'a>(
    geometry: &'a PatternGeometry,
    pointer: &PointerInput,
) -> Option<(&'a ContourGeom, Spot)> {
    geometry
        .pieces()
        .iter()
        .flat_map(|piece| std::iter::once(&piece.outline).chain(&piece.internals))
        .map(|contour| {
            let (spot, distance) = spot_on(contour, pointer.press);
            (contour, spot, distance)
        })
        .filter(|&(_, _, distance)| distance <= pointer.tolerance)
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(contour, spot, _)| (contour, spot))
}

/// The whole edge under the pointer, walked from the end nearer to it.
fn edge_under(geometry: &PatternGeometry, pointer: &PointerInput) -> Option<SeamSide> {
    let (contour, spot) = under(geometry, pointer)?;
    let place = place_at(contour, spot.at_mm);
    let forward = place.fraction <= 0.5;
    let end = |fraction| ContourPlace {
        segment: place.segment,
        fraction,
    };
    let (from, to) = if forward { (0.0, 1.0) } else { (1.0, 0.0) };
    Some(SeamSide {
        contour: contour.id,
        from: end(from),
        to: end(to),
        forward,
    })
}

/// Adds the lit line of `side` to `shapes`, with an arrow at its middle that points along the
/// walk.
fn light(shapes: &mut Vec<PreviewShape>, side: &SideGeom<'_>, tolerance_mm: f64) {
    shapes.push(PreviewShape::Polyline {
        points: side.polyline(PREVIEW_TOLERANCE_MM),
        closed: false,
    });
    let middle = side.at(0.5);
    let half = middle.direction * (ARROW_TOLERANCES * tolerance_mm / 2.0);
    let tip = middle.point + half;
    let back = tip - middle.direction * tolerance_mm;
    let across = middle.direction.perp() * (tolerance_mm / 2.0);
    shapes.push(PreviewShape::Polyline {
        points: vec![middle.point - half, tip, back + across, tip, back - across],
        closed: false,
    });
}

/// The parameters of the sew command for the sides `a` and `b`.
fn sewn(a: &SeamSide, b: &SeamSide) -> ToolStep {
    let mut params = side_values(0, a);
    params.extend(side_values(1, b));
    ToolStep::Finish(params)
}

/// The Sew tool: a click on an edge, then a click on the edge it is sewn to.
struct SewTool {
    /// The side the first click took.
    first: Option<SeamSide>,
}

impl SewTool {
    /// The edge a click here takes, or the key of the message that refuses the click.
    fn pick(
        &self,
        geometry: &PatternGeometry,
        pointer: &PointerInput,
    ) -> Result<SeamSide, &'static str> {
        let side = edge_under(geometry, pointer).ok_or(MSG_NO_EDGE)?;
        if self
            .first
            .is_some_and(|first| first.from.segment == side.from.segment)
        {
            return Err(MSG_SAME_EDGE);
        }
        Ok(side)
    }
}

impl Tool for SewTool {
    fn prompt(&self) -> Prompt {
        let mut accepts = vec![PickKind::Pointer {
            stream: false,
            anchor: None,
            // A position snapped to a corner lies on two edges, so it cannot tell them apart.
            snap: false,
        }];
        let text = if self.first.is_some() {
            accepts.push(PickKind::Back);
            PROMPT_SECOND_EDGE
        } else {
            PROMPT_FIRST_EDGE
        };
        Prompt {
            message: message(text),
            accepts,
        }
    }

    fn preview(&self, view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let geometry = PatternGeometry::build(view.document());
        let mut preview = Preview::default();
        let first = self.first.and_then(|side| SideGeom::read(&geometry, &side));
        if let Some(first) = &first {
            light(&mut preview.shapes, first, pointer.tolerance);
        }
        match self.pick(&geometry, pointer) {
            Ok(side) => {
                if let Some(side) = SideGeom::read(&geometry, &side) {
                    light(&mut preview.shapes, &side, pointer.tolerance);
                    preview.note = first.map(|first| {
                        let note = difference_note(first.length_mm(), side.length_mm());
                        (pointer.press, note)
                    });
                }
            }
            // After the first click the pointer is still on the chosen edge, which is no mistake.
            Err(MSG_NO_EDGE | MSG_SAME_EDGE) => {}
            Err(refusal) => preview.refused = Some(message(refusal)),
        }
        preview
    }

    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(pointer) => {
                let geometry = PatternGeometry::build(view.document());
                let side = self.pick(&geometry, &pointer).map_err(rejected)?;
                if let Some(first) = self.first {
                    return Ok(sewn(&first, &side));
                }
                self.first = Some(side);
                Ok(ToolStep::Continue)
            }
            ToolInput::Back => {
                self.first = None;
                Ok(ToolStep::Continue)
            }
            _ => Err(ToolError::UnexpectedInput),
        }
    }
}

/// The side of `length_mm` millimetres or, with none given, to the place `to`, that starts at
/// `start` and walks toward `to`. On a closed contour the walk is the shorter way to `to`,
/// forward on a tie, and holds at most half of the contour.
fn stretch(
    contour: &ContourGeom,
    start: Spot,
    to: Spot,
    length_mm: Option<f64>,
) -> Result<SeamSide, &'static str> {
    let total = contour.path.length();
    let ahead = to.at_mm - start.at_mm;
    let (forward, apart) = if contour.closed {
        let ahead = ahead.rem_euclid(total);
        (ahead <= total - ahead, ahead.min(total - ahead))
    } else {
        (ahead > 0.0, ahead.abs())
    };
    // A click on the start gives no direction.
    if apart < MIN_SIDE_MM {
        return Err(MSG_NO_LENGTH);
    }
    let length = length_mm.unwrap_or(apart);
    let mut end = start.at_mm + if forward { length } else { -length };
    if contour.closed {
        if length > total / 2.0 + ROUND_OFF_MM {
            return Err(MSG_TOO_LONG);
        }
        end = end.rem_euclid(total);
    } else if !(-ROUND_OFF_MM..=total + ROUND_OFF_MM).contains(&end) {
        return Err(MSG_TOO_LONG);
    }
    Ok(SeamSide {
        contour: contour.id,
        from: place_at(contour, start.at_mm),
        to: place_at(contour, end),
        forward,
    })
}

/// The Free Sew tool: the start and the end of a stretch, then those of the stretch it is sewn
/// to.
struct FreeSewTool {
    /// The first stretch and where it starts, once its two clicks are made.
    first: Option<(SeamSide, Spot)>,
    /// The start of the stretch being drawn.
    start: Option<Spot>,
    /// The typed length of the stretch being drawn, millimetres.
    length: Option<f64>,
}

impl FreeSewTool {
    /// The stretch from `start` that a click here ends, or the key of the message that refuses the
    /// click. Without a typed length the second stretch takes the length of the first one when
    /// the place at that length is within the pick distance of the pointer.
    fn ended(
        &self,
        geometry: &PatternGeometry,
        start: Spot,
        pointer: &PointerInput,
    ) -> Result<SeamSide, &'static str> {
        let contour = geometry.contour(start.contour).ok_or(MSG_NO_LENGTH)?;
        let (to, _) = spot_on(contour, pointer.press);
        let first = self
            .first
            .and_then(|(side, _)| SideGeom::read(geometry, &side));
        let equal = first
            .filter(|_| self.length.is_none())
            .and_then(|first| stretch(contour, start, to, Some(first.length_mm())).ok())
            .filter(|side| {
                SideGeom::read(geometry, side).is_some_and(|side| {
                    side.at(1.0).point.distance(pointer.press) <= pointer.tolerance
                })
            });
        let side = match equal {
            Some(side) => side,
            None => stretch(contour, start, to, self.length)?,
        };
        let read = SideGeom::read(geometry, &side).ok_or(MSG_NO_LENGTH)?;
        if first.is_some_and(|first| first.overlaps(&read)) {
            return Err(MSG_OVERLAP);
        }
        Ok(side)
    }
}

impl Tool for FreeSewTool {
    fn prompt(&self) -> Prompt {
        let mut accepts = vec![PickKind::Pointer {
            stream: false,
            anchor: None,
            snap: true,
        }];
        let text = match (self.first.is_some(), self.start.is_some()) {
            (false, false) => PROMPT_FIRST_START,
            (false, true) => PROMPT_FIRST_END,
            (true, false) => PROMPT_SECOND_START,
            (true, true) => PROMPT_SECOND_END,
        };
        if self.start.is_some() {
            accepts.push(PickKind::Value {
                name: length_name(),
            });
        }
        if self.first.is_some() || self.start.is_some() {
            accepts.push(PickKind::Back);
        }
        Prompt {
            message: message(text),
            accepts,
        }
    }

    fn preview(&self, view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let geometry = PatternGeometry::build(view.document());
        let mut preview = Preview::default();
        let first = self
            .first
            .and_then(|(side, _)| SideGeom::read(&geometry, &side));
        if let Some(first) = &first {
            light(&mut preview.shapes, first, pointer.tolerance);
        }
        let Some(start) = self.start else {
            if let Some((_, spot)) = under(&geometry, pointer) {
                preview.shapes.push(PreviewShape::Point(spot.point));
            }
            return preview;
        };
        preview.shapes.push(PreviewShape::Point(start.point));
        match self.ended(&geometry, start, pointer) {
            Ok(side) => {
                if let Some(side) = SideGeom::read(&geometry, &side) {
                    light(&mut preview.shapes, &side, pointer.tolerance);
                    let length = side.length_mm();
                    let words = match first {
                        Some(first) => difference_note(first.length_mm(), length),
                        None => note(NOTE_LENGTH, &[(LENGTH, length)]),
                    };
                    preview.note = Some((pointer.press, words));
                }
            }
            // After the click on a start the pointer is still on it, which is no mistake.
            Err(MSG_NO_LENGTH) => {}
            Err(refusal) => preview.refused = Some(message(refusal)),
        }
        preview
    }

    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(pointer) => {
                let geometry = PatternGeometry::build(view.document());
                let Some(start) = self.start else {
                    let (_, spot) =
                        under(&geometry, &pointer).ok_or_else(|| rejected(MSG_NO_EDGE))?;
                    self.start = Some(spot);
                    return Ok(ToolStep::Continue);
                };
                let side = self.ended(&geometry, start, &pointer).map_err(rejected)?;
                if let Some((first, _)) = self.first {
                    return Ok(sewn(&first, &side));
                }
                self.first = Some((side, start));
                self.start = None;
                self.length = None;
                Ok(ToolStep::Continue)
            }
            ToolInput::Value {
                value: Value::Number { value, .. },
                ..
            } => {
                if !value.is_finite() || value < MIN_SIDE_MM {
                    return Err(rejected(MSG_NO_LENGTH));
                }
                self.length = Some(value);
                Ok(ToolStep::Continue)
            }
            ToolInput::Back => {
                if self.start.take().is_none() {
                    self.start = self.first.take().map(|(_, start)| start);
                }
                self.length = None;
                Ok(ToolStep::Continue)
            }
            _ => Err(ToolError::UnexpectedInput),
        }
    }
}

/// The typed values of the Free Sew tool: the length of the stretch being drawn, in millimetres.
fn free_sew_values() -> ParamSchema {
    ParamSchema::new(vec![ParamDef {
        name: length_name(),
        label: "Length".to_owned(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Millimetre,
            min: MIN_SIDE_MM,
            max: 1e6,
        },
        default: None,
    }])
    .expect("the free sew values have distinct names")
    .grouped_as_options()
}

/// Registers the messages of the tools and the two tools.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let messages = [
        (MSG_NO_EDGE, "There is no edge here."),
        (MSG_SAME_EDGE, "This edge is chosen."),
        (MSG_TOO_LONG, "The length does not fit here."),
        (NOTE_LENGTH, "{length}"),
        (NOTE_DIFFERENCE, "{a} / {b}, difference {d}"),
        (PROMPT_FIRST_EDGE, "Click an edge."),
        (PROMPT_SECOND_EDGE, "Click the edge it is sewn to."),
        (PROMPT_FIRST_START, "Click the start of a stretch."),
        (
            PROMPT_FIRST_END,
            "Click the end of the stretch, or type a length and click its direction.",
        ),
        (
            PROMPT_SECOND_START,
            "Click the start of the stretch it is sewn to.",
        ),
        (
            PROMPT_SECOND_END,
            "Click the end of the second stretch, or type a length and click its direction.",
        ),
    ];
    for (text, english) in messages {
        let qualified: QualifiedName = key(text);
        registrar.message(MessageDef::new(qualified, english))?;
    }
    let tool = |id: &str, label: &str, tip: &str, values: ParamSchema, create| ToolDef {
        id: ToolId::parse(id).expect("the tool id constants are qualified names"),
        label: label.to_owned(),
        default_shortcut: None,
        options: ParamSchema::empty(),
        values,
        places_at_pointer: false,
        tip: tip.to_owned(),
        escape_steps_back: true,
        finishes_without_click: |_| false,
        command: CommandId::parse(CMD_SEW).expect("the command id constant is qualified"),
        create,
    };
    registrar.tool(tool(
        TOOL_SEW,
        "Sew",
        "Click an edge, then the edge it is sewn to. Click near the ends that meet.",
        ParamSchema::empty(),
        Arc::new(|_| Box::new(SewTool { first: None })),
    ))?;
    registrar.tool(tool(
        TOOL_FREE_SEW,
        "Free Sew",
        "Click the start and end of a stretch, then the start and end of the stretch it is sewn to.",
        free_sew_values(),
        Arc::new(|_| {
            Box::new(FreeSewTool {
                first: None,
                start: None,
                length: None,
            })
        }),
    ))
}
