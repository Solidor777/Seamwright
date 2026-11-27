// SPDX-License-Identifier: GPL-3.0-only
//! The drawing tools: polygon, rectangle, ellipse and freehand.
//!
//! A tool gathers pointer gestures in millimetres and ends by issuing the creation command with
//! the parameters it gathered plus its own options. The canvas applies the Shift angle
//! constraint to a polygon edge before the gesture arrives; the tools apply the square and
//! centre modifiers of a shape because they know which corner is first.

use std::f64::consts::TAU;
use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::PatternError;
use seamwright_doc::{Document, Message, ParamSchema, ParamValues, QualifiedName, Value};
use seamwright_geom::LENGTH_TOLERANCE;

use crate::builtin::pattern::create::{
    CENTRE, CMD_CREATE_ELLIPSE, CMD_CREATE_FREEHAND, CMD_CREATE_POLYGON, CMD_CREATE_RECTANGLE,
    CORNER, HANDLES, HEIGHT, KIND_BEZIER, KIND_CORNER, KIND_CURVE, KINDS, SAMPLES, VERTICES, WIDTH,
    mirror_def, name_def, pn, replication_defs, size_def, tolerance_def,
};
use crate::{
    CommandId, KeyChord, MessageDef, PickKind, PointerInput, Preview, PreviewShape, Prompt,
    Registrar, RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep,
};

#[cfg(test)]
mod tests;

/// The id of the tool that draws a polygon piece.
pub const TOOL_POLYGON: &str = "pattern.polygon";
/// The id of the tool that draws a rectangle piece.
pub const TOOL_RECTANGLE: &str = "pattern.rectangle";
/// The id of the tool that draws an ellipse piece.
pub const TOOL_ELLIPSE: &str = "pattern.ellipse";
/// The id of the tool that draws a freehand piece.
pub const TOOL_FREEHAND: &str = "pattern.freehand";

/// The prompt of a polygon tool that holds no vertex.
const PROMPT_POLYGON_FIRST: &str = "pattern.prompt_polygon_first";
/// The prompt of a polygon tool that holds at least one vertex.
const PROMPT_POLYGON_NEXT: &str = "pattern.prompt_polygon_next";
/// The prompt of a rectangle or ellipse tool that waits for its first corner.
const PROMPT_SHAPE_FIRST: &str = "pattern.prompt_shape_first";
/// The prompt of a rectangle or ellipse tool that holds its first corner.
const PROMPT_SHAPE_SECOND: &str = "pattern.prompt_shape_second";
/// The prompt of the freehand tool.
const PROMPT_FREEHAND: &str = "pattern.prompt_freehand";

/// The polygon tool's typed values: the length of the next edge, in millimetres, greater than 0.
fn polygon_values() -> ParamSchema {
    ParamSchema::new(vec![size_def(LENGTH, "Edge length")])
        .expect("the polygon values have distinct names")
}

/// The name of the typed length of the next polygon edge, in millimetres.
const LENGTH: &str = "length";
/// The name of the size refusal of a drawn shape.
const SIZE: &str = "size";
/// The smallest width or height of a drawn shape, in millimetres.
const MIN_SHAPE_MM: f64 = 0.01;
/// The number of points of an ellipse preview outline.
const ELLIPSE_PREVIEW_POINTS: usize = 64;
/// The fewest samples a freehand stroke needs.
const MIN_SAMPLES: usize = 3;
/// The fewest vertices a polygon needs.
const MIN_VERTICES: usize = 3;

/// The refusal for a value outside its range, named `what`.
fn out_of_range(what: &'static str) -> ToolError {
    ToolError::Rejected(PatternError::OutOfRange { what }.message())
}

/// The prompt message with the key `key`, one of the constants of this module.
fn prompt_message(key: &str) -> Message {
    Message::parse(key).expect("the prompt key constants of this module are qualified names")
}

/// Whether the gesture `input` is a click: the pointer did not move, or moved less than the
/// pick distance of the gesture.
fn is_click(input: &PointerInput) -> bool {
    !input.dragged || input.press.distance(input.release) < input.tolerance
}

/// How a drawn polygon vertex shapes the outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A sharp corner.
    Corner,
    /// A point the spline of its edge passes through.
    Curve,
    /// A smooth node with an out-handle.
    Bezier,
}

impl Kind {
    /// The creation command's choice id for the kind.
    fn id(self) -> &'static str {
        match self {
            Kind::Corner => KIND_CORNER,
            Kind::Curve => KIND_CURVE,
            Kind::Bezier => KIND_BEZIER,
        }
    }
}

/// A vertex a polygon tool holds.
#[derive(Debug, Clone, Copy)]
struct Placed {
    /// The position in millimetres.
    at: DVec2,
    /// How the vertex shapes the outline.
    kind: Kind,
    /// The out-handle offset in millimetres; zero unless the kind is a bezier.
    handle: DVec2,
}

/// The polygon tool: clicks, drags and Alt-clicks place vertices until the outline closes.
struct PolygonTool {
    /// The options the tool started with, passed on to the command.
    options: ParamValues,
    /// The vertices placed so far.
    vertices: Vec<Placed>,
    /// The typed length in millimetres of the next edge, until the next vertex uses it.
    length: Option<f64>,
}

impl PolygonTool {
    /// The step that ends the tool with the vertices placed.
    fn finish(&self) -> ToolStep {
        let mut params = self.options.clone();
        let list =
            |item: &dyn Fn(&Placed) -> Value| Value::List(self.vertices.iter().map(item).collect());
        params.insert(pn(VERTICES), list(&|vertex| Value::Point(vertex.at)));
        params.insert(
            pn(KINDS),
            list(&|vertex| Value::Choice(vertex.kind.id().to_owned())),
        );
        params.insert(pn(HANDLES), list(&|vertex| Value::Point(vertex.handle)));
        ToolStep::Finish(params)
    }

    /// The vertex a click or drag `input` places: at the press, or when a length was typed, at
    /// that distance from the last vertex toward the press.
    fn place(&mut self, input: &PointerInput) -> Result<Placed, ToolError> {
        let mut at = input.press;
        if let (Some(length), Some(last)) = (self.length, self.vertices.last()) {
            let direction = input.press - last.at;
            if direction.length() < LENGTH_TOLERANCE {
                return Err(out_of_range(LENGTH));
            }
            at = last.at + direction.normalize() * length;
        }
        self.length = None;
        let placed = if is_click(input) {
            let kind = if input.modifiers.alt {
                Kind::Curve
            } else {
                Kind::Corner
            };
            Placed {
                at,
                kind,
                handle: DVec2::ZERO,
            }
        } else {
            Placed {
                at,
                kind: Kind::Bezier,
                handle: input.release - input.press,
            }
        };
        Ok(placed)
    }
}

impl Tool for PolygonTool {
    fn prompt(&self) -> Prompt {
        let last = self.vertices.last().map(|vertex| vertex.at);
        let mut accepts = vec![PickKind::Pointer {
            stream: false,
            anchor: last,
        }];
        let key = if last.is_some() {
            accepts.push(PickKind::Value { name: pn(LENGTH) });
            accepts.push(PickKind::Back);
            PROMPT_POLYGON_NEXT
        } else {
            PROMPT_POLYGON_FIRST
        };
        if self.vertices.len() >= MIN_VERTICES {
            accepts.push(PickKind::Confirm);
        }
        Prompt {
            message: prompt_message(key),
            accepts,
        }
    }

    fn preview(&self, _document: &Document, cursor_mm: DVec2) -> Preview {
        if self.vertices.is_empty() {
            return Preview::default();
        }
        let mut points: Vec<DVec2> = self.vertices.iter().map(|vertex| vertex.at).collect();
        let marks: Vec<PreviewShape> = points.iter().copied().map(PreviewShape::Point).collect();
        points.push(cursor_mm);
        let mut shapes = vec![PreviewShape::Polyline {
            points,
            closed: false,
        }];
        shapes.extend(marks);
        Preview { shapes }
    }

    fn input(&mut self, _document: &Document, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(pointer) => {
                let closes = self.length.is_none()
                    && self.vertices.len() >= MIN_VERTICES
                    && is_click(&pointer)
                    && self
                        .vertices
                        .first()
                        .is_some_and(|first| first.at.distance(pointer.press) <= pointer.tolerance);
                if closes {
                    return Ok(self.finish());
                }
                let placed = self.place(&pointer)?;
                self.vertices.push(placed);
                Ok(ToolStep::Continue)
            }
            ToolInput::Value {
                value: Value::Number { value, .. },
                ..
            } => {
                if !value.is_finite() || value < LENGTH_TOLERANCE {
                    return Err(out_of_range(LENGTH));
                }
                self.length = Some(value);
                Ok(ToolStep::Continue)
            }
            ToolInput::Back => {
                self.vertices.pop();
                self.length = None;
                Ok(ToolStep::Continue)
            }
            ToolInput::Confirm => Ok(self.finish()),
            ToolInput::Point(_) | ToolInput::Object(_) | ToolInput::Value { .. } => {
                Err(ToolError::UnexpectedInput)
            }
        }
    }
}

/// The two-corner shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// An axis-aligned rectangle.
    Rectangle,
    /// An axis-aligned ellipse inscribed in the box of its two corners.
    Ellipse,
}

/// The rectangle and ellipse tool: a drag, or two clicks, give the two corners.
struct ShapeTool {
    /// The shape drawn.
    shape: Shape,
    /// The options the tool started with, passed on to the command.
    options: ParamValues,
    /// The first corner in millimetres, once a click stored it.
    first: Option<DVec2>,
}

impl ShapeTool {
    /// The lower-left and upper-right corners, in millimetres, of the shape from the point
    /// `first` to the point `second`. Shift makes the sides equal by the larger of the two,
    /// keeping each side's sign; Alt makes `first` the centre.
    fn corners(first: DVec2, second: DVec2, shift: bool, alt: bool) -> (DVec2, DVec2) {
        let mut delta = second - first;
        if shift {
            let side = delta.x.abs().max(delta.y.abs());
            delta = DVec2::new(side * delta.x.signum(), side * delta.y.signum());
        }
        let (a, b) = if alt {
            (first - delta, first + delta)
        } else {
            (first, first + delta)
        };
        (a.min(b), a.max(b))
    }
}

impl Tool for ShapeTool {
    fn prompt(&self) -> Prompt {
        let key = if self.first.is_some() {
            PROMPT_SHAPE_SECOND
        } else {
            PROMPT_SHAPE_FIRST
        };
        Prompt {
            message: prompt_message(key),
            accepts: vec![PickKind::Pointer {
                stream: false,
                anchor: None,
            }],
        }
    }

    fn preview(&self, _document: &Document, cursor_mm: DVec2) -> Preview {
        let Some(first) = self.first else {
            return Preview::default();
        };
        let (low, high) = (first.min(cursor_mm), first.max(cursor_mm));
        let points = match self.shape {
            Shape::Rectangle => vec![
                low,
                DVec2::new(high.x, low.y),
                high,
                DVec2::new(low.x, high.y),
            ],
            Shape::Ellipse => {
                let (centre, radii) = ((low + high) / 2.0, (high - low) / 2.0);
                (0..ELLIPSE_PREVIEW_POINTS)
                    .map(|step| {
                        let angle = TAU * step as f64 / ELLIPSE_PREVIEW_POINTS as f64;
                        centre + radii * DVec2::new(angle.cos(), angle.sin())
                    })
                    .collect()
            }
        };
        Preview {
            shapes: vec![PreviewShape::Polyline {
                points,
                closed: true,
            }],
        }
    }

    fn input(&mut self, _document: &Document, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Pointer(pointer) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        let (first, second) = match (self.first.take(), pointer.dragged) {
            (None, true) => (pointer.press, pointer.release),
            (None, false) => {
                self.first = Some(pointer.press);
                return Ok(ToolStep::Continue);
            }
            (Some(first), _) => (first, pointer.press),
        };
        let modifiers = pointer.modifiers;
        let (low, high) = Self::corners(first, second, modifiers.shift, modifiers.alt);
        let size = high - low;
        if size.x < MIN_SHAPE_MM || size.y < MIN_SHAPE_MM {
            return Err(out_of_range(SIZE));
        }
        let mut params = self.options.clone();
        params.insert(pn(WIDTH), Value::mm(size.x));
        params.insert(pn(HEIGHT), Value::mm(size.y));
        let (name, at) = match self.shape {
            Shape::Rectangle => (CORNER, low),
            Shape::Ellipse => (CENTRE, (low + high) / 2.0),
        };
        params.insert(pn(name), Value::Point(at));
        Ok(ToolStep::Finish(params))
    }
}

/// The freehand tool: one drag is the whole outline.
struct FreehandTool {
    /// The options the tool started with, passed on to the command.
    options: ParamValues,
}

impl Tool for FreehandTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: prompt_message(PROMPT_FREEHAND),
            accepts: vec![PickKind::Pointer {
                stream: true,
                anchor: None,
            }],
        }
    }

    fn preview(&self, _document: &Document, _cursor_mm: DVec2) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _document: &Document, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Pointer(pointer) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        if !pointer.dragged || pointer.samples.len() < MIN_SAMPLES {
            let error = PatternError::TooFewPoints {
                needed: MIN_SAMPLES,
                found: pointer.samples.len(),
            };
            return Err(ToolError::Rejected(error.message()));
        }
        let mut params = self.options.clone();
        let samples = pointer.samples.into_iter().map(Value::Point).collect();
        params.insert(pn(SAMPLES), Value::List(samples));
        Ok(ToolStep::Finish(params))
    }
}

/// The tool id `text`, one of the constants of this module.
fn tool_id(text: &str) -> ToolId {
    ToolId::parse(text).expect("the tool id constants of this module are qualified names")
}

/// The command id `text`, one of the constants of the creation commands.
fn command_id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the command id constants are qualified names")
}

/// The default shortcut with the chord text `text`, one of the constants of this module.
fn shortcut(text: &str) -> Option<KeyChord> {
    Some(KeyChord::parse(text).expect("the shortcuts of this module are chord text"))
}

/// The tool options made of the replication parameters named `names`.
fn shape_options(names: &[&str]) -> ParamSchema {
    let defs = replication_defs()
        .into_iter()
        .filter(|def| names.contains(&def.name.as_str()))
        .collect();
    ParamSchema::new(defs).expect("the replication parameters have distinct names")
}

/// Registers the prompt messages and the four drawing tools.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let prompts = [
        (PROMPT_POLYGON_FIRST, "Click to place the first point."),
        (
            PROMPT_POLYGON_NEXT,
            "Click to add a corner, drag for a curve handle, Alt+click for a curve point. Click the first point or press Enter to close.",
        ),
        (
            PROMPT_SHAPE_FIRST,
            "Drag a shape, or click its first corner. Shift keeps it square or round. Alt draws from the centre.",
        ),
        (PROMPT_SHAPE_SECOND, "Click the opposite corner."),
        (PROMPT_FREEHAND, "Drag to draw the outline."),
    ];
    for (key, english) in prompts {
        let qualified = QualifiedName::parse(key).expect("the prompt keys are qualified names");
        registrar.message(MessageDef::new(qualified, english))?;
    }
    let polygon_options = ParamSchema::new(vec![mirror_def(), name_def()])
        .expect("the polygon options have distinct names");
    registrar.tool(ToolDef {
        id: tool_id(TOOL_POLYGON),
        label: "Polygon Piece".to_owned(),
        default_shortcut: shortcut("P"),
        options: polygon_options,
        values: polygon_values(),
        command: command_id(CMD_CREATE_POLYGON),
        create: Arc::new(|options| {
            Box::new(PolygonTool {
                options: options.clone(),
                vertices: Vec::new(),
                length: None,
            })
        }),
    })?;
    let shapes = [
        (
            TOOL_RECTANGLE,
            "Rectangle Piece",
            "R",
            CMD_CREATE_RECTANGLE,
            Shape::Rectangle,
        ),
        (
            TOOL_ELLIPSE,
            "Ellipse Piece",
            "E",
            CMD_CREATE_ELLIPSE,
            Shape::Ellipse,
        ),
    ];
    for (id, label, chord, command, shape) in shapes {
        registrar.tool(ToolDef {
            id: tool_id(id),
            label: label.to_owned(),
            default_shortcut: shortcut(chord),
            options: shape_options(&["count", "interval", "angle", "name"]),
            values: ParamSchema::empty(),
            command: command_id(command),
            create: Arc::new(move |options| {
                Box::new(ShapeTool {
                    shape,
                    options: options.clone(),
                    first: None,
                })
            }),
        })?;
    }
    let freehand_options = ParamSchema::new(vec![tolerance_def(), name_def()])
        .expect("the freehand options have distinct names");
    registrar.tool(ToolDef {
        id: tool_id(TOOL_FREEHAND),
        label: "Freehand Piece".to_owned(),
        default_shortcut: shortcut("F"),
        options: freehand_options,
        values: ParamSchema::empty(),
        command: command_id(CMD_CREATE_FREEHAND),
        create: Arc::new(|options| {
            Box::new(FreehandTool {
                options: options.clone(),
            })
        }),
    })
}
