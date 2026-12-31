// SPDX-License-Identifier: GPL-3.0-only
//! The drawing tools: polygon, rectangle, ellipse and freehand pieces, the internal polygon,
//! rectangle and ellipse tools that draw inside a piece, the perpendicular line tool, and the tool
//! that pastes the clipboard at a click.
//!
//! A tool gathers pointer gestures in millimetres and ends by issuing the creation command with
//! the parameters it gathered plus its own options. The canvas applies the Shift angle
//! constraint to a polygon edge before the gesture arrives; the tools apply the square and
//! centre modifiers of a shape because they know which corner is first.

use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::pattern::{ContourRole, PatternError, PatternGeometry, PatternKinds};
use seamwright_doc::{
    Document, Message, ObjectId, ParamDef, ParamSchema, ParamValues, QualifiedName, Value,
};
use seamwright_geom::{Curve, GeomError, LENGTH_TOLERANCE, Path};

use crate::builtin::pattern::clipboard::{self, CMD_PASTE};
use crate::builtin::pattern::create::{
    CENTRE, CMD_CREATE_ELLIPSE, CMD_CREATE_FREEHAND, CMD_CREATE_POLYGON, CMD_CREATE_RECTANGLE,
    CORNER, HANDLES, HEIGHT, KIND_BEZIER, KIND_CORNER, KIND_CURVE, KINDS, SAMPLES, TOLERANCE,
    VERTICES, WIDTH, ellipse_curves, freehand_curves, mirror_def, name_def, number, pn,
    polygon_contour, rectangle_curves, replica_offsets_of, replication_defs, size_def,
    tolerance_def,
};
use crate::builtin::pattern::curves::{
    CMD_SMOOTH_CORNER, CURVATURE, curvature_def, rounded_corner,
};
use crate::builtin::pattern::internals::{
    CLOSED, CMD_ADD_INTERNAL_ELLIPSE, CMD_ADD_INTERNAL_POLYGON, CMD_ADD_INTERNAL_RECTANGLE,
    CMD_ADD_PERPENDICULAR_LINE, END_AT, HORIZONTAL_DISTANCE, HORIZONTAL_FROM, PIECE, SOURCE,
    VERTICAL_DISTANCE, VERTICAL_FROM, closed_def, perpendicular_defs, role_def,
};
use crate::{
    CommandId, KeyChord, MessageDef, PickKind, PointerInput, Preview, PreviewShape, Prompt,
    Registrar, RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep, ToolView,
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
/// The id of the tool that draws an internal polygon or internal line in a piece.
pub const TOOL_INTERNAL_POLYGON: &str = "pattern.internal_polygon";
/// The id of the tool that draws an internal rectangle in a piece.
pub const TOOL_INTERNAL_RECTANGLE: &str = "pattern.internal_rectangle";
/// The id of the tool that draws an internal ellipse in a piece.
pub const TOOL_INTERNAL_ELLIPSE: &str = "pattern.internal_ellipse";
/// The id of the tool that draws a line perpendicular to a point or a segment.
pub const TOOL_PERPENDICULAR_LINE: &str = "pattern.perpendicular_line";
/// The id of the tool that rounds a corner.
pub const TOOL_ROUND_CORNER: &str = "pattern.round_corner";
/// The id of the tool that pastes the clipboard where the pointer clicks.
pub const TOOL_PASTE_HERE: &str = "pattern.paste_here";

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
/// The prompt of the paste tool.
const PROMPT_PASTE_HERE: &str = "pattern.prompt_paste_here";
/// The prompt of the perpendicular line tool that waits for its source.
const PROMPT_PICK_SOURCE: &str = "pattern.prompt_pick_point_or_segment";
/// The prompt of the round corner tool that waits for the corner.
const PROMPT_PICK_CORNER: &str = "pattern.prompt_pick_corner";
/// The prompt of the round corner tool that waits for the length.
const PROMPT_ROUND_LENGTH: &str = "pattern.prompt_round_length";
/// The name of the corner point parameter.
const POINT: &str = "point";
/// The prompt of the perpendicular line tool that holds its source.
const PROMPT_PICK_END: &str = "pattern.prompt_pick_end_segment";

/// The polygon tool's typed values: the length of the next edge, in millimetres, greater than 0.
fn polygon_values() -> ParamSchema {
    ParamSchema::new(vec![size_def(LENGTH, "Edge length")])
        .expect("the polygon values have distinct names")
        .grouped_as_options()
}

/// The name of the typed length of the next polygon edge, in millimetres.
const LENGTH: &str = "length";
/// The name of the size refusal of a drawn shape.
const SIZE: &str = "size";
/// The smallest width or height of a drawn shape, in millimetres.
const MIN_SHAPE_MM: f64 = 0.01;
/// The tolerance, in millimetres, that the curves of a preview are flattened to.
const PREVIEW_TOLERANCE_MM: f64 = 0.05;
/// The fewest samples a freehand stroke needs.
const MIN_SAMPLES: usize = 3;
/// The fewest vertices a closed polygon needs.
const MIN_VERTICES: usize = 3;
/// The fewest vertices an open line needs.
const MIN_LINE_VERTICES: usize = 2;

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

/// A preview polyline through `path` flattened to `PREVIEW_TOLERANCE_MM`, closed when `closed`.
fn outline(path: &Path, closed: bool) -> PreviewShape {
    PreviewShape::Polyline {
        points: path.flatten(PREVIEW_TOLERANCE_MM),
        closed,
    }
}

/// The preview shape of the closed or open outline of `curves`, or none when they do not form a
/// path.
fn curves_outline(curves: Vec<Curve>, closed: bool) -> Option<PreviewShape> {
    Path::new(curves, closed)
        .ok()
        .map(|path| outline(&path, closed))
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

/// The piece an internal tool adds to: the topmost unlocked piece whose outline holds the press
/// that starts the current attempt, else the piece that owns the selection's primary object. It
/// holds until `Target::reset`, which a tool calls when an
/// attempt ends (`PolygonTool` when Back empties its vertices, `ShapeTool` whenever it holds no
/// first corner).
struct Target {
    /// Whether the tool adds to a piece; a tool that creates pieces has no target.
    internal: bool,
    /// Whether the current attempt has chosen its piece.
    chosen: bool,
    /// The piece found under the press that started the current attempt, if any.
    piece: Option<ObjectId>,
}

impl Target {
    /// The target of a tool that creates pieces.
    fn none() -> Target {
        Target {
            internal: false,
            chosen: false,
            piece: None,
        }
    }

    /// The target of a tool that adds to a piece.
    fn internal() -> Target {
        Target {
            internal: true,
            ..Target::none()
        }
    }

    /// Looks for the piece under `press`, in millimetres, else the piece that owns the primary
    /// object of the selection, unless the current attempt already chose.
    fn choose(&mut self, view: &ToolView<'_>, press: DVec2) {
        if !self.internal || self.chosen {
            return;
        }
        self.chosen = true;
        let geometry = PatternGeometry::build(view.document());
        self.piece = geometry
            .pieces()
            .iter()
            .rev()
            .find(|piece| !geometry.is_locked(piece.id) && piece.outline.path.contains(press))
            .map(|piece| piece.id)
            .or_else(|| {
                let owner = geometry.owner(view.selection().primary()?)?;
                Some(owner.piece)
            });
    }

    /// Forgets the piece, so the next pointer input chooses again.
    fn reset(&mut self) {
        self.chosen = false;
        self.piece = None;
    }

    /// Names the piece in `params` when one was found; otherwise the command picks its own.
    fn apply(&self, params: &mut ParamValues) {
        if let Some(piece) = self.piece {
            params.insert(pn(PIECE), Value::Ref(Some(piece)));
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
    /// Whether the outline closes; an open line needs two vertices and never closes by a click.
    closed: bool,
    /// The piece an internal polygon is added to.
    target: Target,
}

impl PolygonTool {
    /// The fewest vertices the tool finishes with.
    fn min_vertices(&self) -> usize {
        if self.closed {
            MIN_VERTICES
        } else {
            MIN_LINE_VERTICES
        }
    }

    /// The options of the tool plus the polygon parameters that list `vertices`.
    fn params_of(&self, vertices: &[Placed]) -> ParamValues {
        let mut params = self.options.clone();
        let list =
            |item: &dyn Fn(&Placed) -> Value| Value::List(vertices.iter().map(item).collect());
        params.insert(pn(VERTICES), list(&|vertex| Value::Point(vertex.at)));
        params.insert(
            pn(KINDS),
            list(&|vertex| Value::Choice(vertex.kind.id().to_owned())),
        );
        params.insert(pn(HANDLES), list(&|vertex| Value::Point(vertex.handle)));
        params
    }

    /// The parameters of the command that ends the tool with the vertices placed.
    fn params(&self) -> ParamValues {
        let mut params = self.params_of(&self.vertices);
        self.target.apply(&mut params);
        params
    }

    /// The step that ends the tool with the vertices placed.
    fn finish(&self) -> ToolStep {
        ToolStep::Finish(self.params())
    }

    /// Whether the gesture `pointer` closes the outline: a click on the first vertex of a closed
    /// outline that holds enough vertices, with no length typed.
    fn closes(&self, pointer: &PointerInput) -> bool {
        self.closed
            && self.length.is_none()
            && self.vertices.len() >= MIN_VERTICES
            && is_click(pointer)
            && self
                .vertices
                .first()
                .is_some_and(|first| first.at.distance(pointer.press) <= pointer.tolerance)
    }

    /// Whether the gesture `pointer` is a click on the last vertex placed, with no length typed:
    /// it places nothing, so a double-click there leaves one vertex.
    fn repeats_last(&self, pointer: &PointerInput) -> bool {
        self.length.is_none()
            && is_click(pointer)
            && self
                .vertices
                .last()
                .is_some_and(|last| last.at.distance(pointer.press) <= pointer.tolerance)
    }

    /// The outline finishing with `vertices` creates. A closed tool with at least
    /// `MIN_VERTICES` vertices gives the closed outline of the command, mirror and curve
    /// vertices at the ends included. With fewer, or for an open line, finishing creates no
    /// such outline (the command refuses, or refuses a curve vertex at an end), so the open
    /// chain through the vertices is shown, mirrored as the command mirrors it.
    fn finished(&self, vertices: &[Placed]) -> Option<PreviewShape> {
        if self.closed && vertices.len() >= MIN_VERTICES {
            let params = self.params_of(vertices);
            let contour = polygon_contour(&params, ContourRole::Outline, true).ok()?;
            return Some(outline(&contour.to_path().ok()?, true));
        }
        self.chain(vertices)
    }

    /// The open outline through `vertices`, mirrored by the tool's mirror option: a curve
    /// vertex at either end is drawn as a corner, because an open chain cannot end in one.
    fn chain(&self, vertices: &[Placed]) -> Option<PreviewShape> {
        let last = vertices.len().checked_sub(1).filter(|last| *last > 0)?;
        let mut ends = vertices.to_vec();
        for index in [0, last] {
            if ends[index].kind == Kind::Curve {
                ends[index].kind = Kind::Corner;
            }
        }
        let params = self.params_of(&ends);
        let contour = polygon_contour(&params, ContourRole::Outline, false).ok()?;
        Some(outline(&contour.to_path().ok()?, false))
    }

    /// The vertex a click or drag `input` places: at the press, or when a length was typed, at
    /// that distance from the last vertex toward the press.
    fn placed(&self, input: &PointerInput) -> Result<Placed, ToolError> {
        let mut at = input.press;
        if let (Some(length), Some(last)) = (self.length, self.vertices.last()) {
            let direction = input.press - last.at;
            if direction.length() < LENGTH_TOLERANCE {
                return Err(out_of_range(LENGTH));
            }
            at = last.at + direction.normalize() * length;
        }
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
            snap: true,
        }];
        let key = if last.is_some() {
            accepts.push(PickKind::Value { name: pn(LENGTH) });
            accepts.push(PickKind::Back);
            PROMPT_POLYGON_NEXT
        } else {
            PROMPT_POLYGON_FIRST
        };
        if self.vertices.len() >= self.min_vertices() {
            accepts.push(PickKind::Confirm);
        }
        Prompt {
            message: prompt_message(key),
            accepts,
        }
    }

    fn preview(&self, _view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        if self.vertices.is_empty() && is_click(pointer) {
            return Preview::default();
        }
        let mut shapes = Vec::new();
        let mut marks: Vec<DVec2> = self.vertices.iter().map(|vertex| vertex.at).collect();
        if self.closes(pointer) {
            shapes.extend(self.finished(&self.vertices));
        } else if let Ok(placed) = self.placed(pointer) {
            let mut vertices = self.vertices.clone();
            vertices.push(placed);
            shapes.extend(self.finished(&vertices));
            marks.push(placed.at);
            if placed.kind == Kind::Bezier {
                shapes.push(PreviewShape::Polyline {
                    points: vec![placed.at, placed.at + placed.handle],
                    closed: false,
                });
            }
        } else {
            shapes.extend(self.finished(&self.vertices));
        }
        shapes.extend(marks.into_iter().map(PreviewShape::Point));
        Preview {
            shapes,
            ..Preview::default()
        }
    }

    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(pointer) => {
                if self.vertices.is_empty() {
                    self.target.choose(view, pointer.press);
                }
                if self.closes(&pointer) {
                    return Ok(self.finish());
                }
                if self.repeats_last(&pointer) {
                    return Ok(ToolStep::Continue);
                }
                let placed = self.placed(&pointer)?;
                self.length = None;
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
                if self.vertices.is_empty() {
                    self.target.reset();
                }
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
    /// The piece an internal shape is added to.
    target: Target,
}

impl ShapeTool {
    /// The first and second point of the shape that the gesture `pointer` ends, in millimetres,
    /// or none when it only stores the first corner: a drag with no corner stored runs from its
    /// press to its release, and any gesture after the first corner ends at its press.
    fn span(&self, pointer: &PointerInput) -> Option<(DVec2, DVec2)> {
        match (self.first, pointer.dragged) {
            (None, true) => Some((pointer.press, pointer.release)),
            (None, false) => None,
            (Some(first), _) => Some((first, pointer.press)),
        }
    }

    /// The lower-left and upper-right corners of the shape from `first` to `second` with the
    /// keys of `pointer` held, or the refusal for a side shorter than `MIN_SHAPE_MM`.
    fn bounds(
        first: DVec2,
        second: DVec2,
        pointer: &PointerInput,
    ) -> Result<(DVec2, DVec2), ToolError> {
        let modifiers = pointer.modifiers;
        let (low, high) = Self::corners(first, second, modifiers.shift, modifiers.alt);
        let size = high - low;
        if size.x < MIN_SHAPE_MM || size.y < MIN_SHAPE_MM {
            return Err(out_of_range(SIZE));
        }
        Ok((low, high))
    }

    /// The curves of the shape in the box from `low` to `high`, which the creation command builds
    /// from the same box.
    fn curves(&self, low: DVec2, high: DVec2) -> Result<Vec<Curve>, GeomError> {
        let size = high - low;
        match self.shape {
            Shape::Rectangle => rectangle_curves(low, size.x, size.y),
            Shape::Ellipse => ellipse_curves((low + high) / 2.0, size.x, size.y),
        }
    }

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

impl ShapeTool {
    /// Sets the placement parameters of an internal shape whose bounding box runs from `low` to
    /// `high`, in millimetres: the distances from the left and the top of the outline's exact
    /// bounds, so the command recreates the drawn shape. Refuses with `NoPiece` when the target
    /// is empty.
    fn place_inside(
        &self,
        document: &Document,
        params: &mut ParamValues,
        low: DVec2,
        high: DVec2,
    ) -> Result<(), ToolError> {
        let geometry = PatternGeometry::build(document);
        let piece = self
            .target
            .piece
            .and_then(|piece| geometry.piece(piece))
            .ok_or_else(|| ToolError::Rejected(PatternError::NoPiece.message()))?;
        let outline = piece.outline.path.bounds();
        self.target.apply(params);
        params.insert(pn(HORIZONTAL_FROM), Value::Choice("left".to_owned()));
        params.insert(pn(HORIZONTAL_DISTANCE), Value::mm(low.x - outline.min.x));
        params.insert(pn(VERTICAL_FROM), Value::Choice("top".to_owned()));
        params.insert(pn(VERTICAL_DISTANCE), Value::mm(outline.max.y - high.y));
        Ok(())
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
                snap: true,
            }],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let copies = self
            .span(pointer)
            .and_then(|(first, second)| Self::bounds(first, second, pointer).ok())
            .and_then(|(low, high)| self.curves(low, high).ok())
            .and_then(|curves| Path::new(curves, true).ok())
            .and_then(|path| Some((replica_offsets_of(&self.options, &path).ok()?, path)));
        let Some((offsets, path)) = copies else {
            return Preview::default();
        };
        let points = path.flatten(PREVIEW_TOLERANCE_MM);
        Preview {
            shapes: offsets
                .into_iter()
                .map(|offset| PreviewShape::Polyline {
                    points: points.iter().map(|point| *point + offset).collect(),
                    closed: true,
                })
                .collect(),
            ..Preview::default()
        }
    }

    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Pointer(pointer) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        if self.first.is_none() {
            self.target.reset();
            self.target.choose(view, pointer.press);
        }
        let span = self.span(&pointer);
        self.first = None;
        let Some((first, second)) = span else {
            self.first = Some(pointer.press);
            return Ok(ToolStep::Continue);
        };
        let (low, high) = Self::bounds(first, second, &pointer)?;
        let size = high - low;
        let mut params = self.options.clone();
        params.insert(pn(WIDTH), Value::mm(size.x));
        params.insert(pn(HEIGHT), Value::mm(size.y));
        if self.target.internal {
            self.place_inside(view.document(), &mut params, low, high)?;
        } else {
            let (name, at) = match self.shape {
                Shape::Rectangle => (CORNER, low),
                Shape::Ellipse => (CENTRE, (low + high) / 2.0),
            };
            params.insert(pn(name), Value::Point(at));
        }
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
                snap: true,
            }],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let shape = (pointer.dragged && pointer.samples.len() >= MIN_SAMPLES)
            .then(|| number(&self.options, TOLERANCE).ok())
            .flatten()
            .and_then(|tolerance| freehand_curves(&pointer.samples, tolerance).ok())
            .and_then(|curves| curves_outline(curves, true));
        Preview {
            shapes: shape.into_iter().collect(),
            ..Preview::default()
        }
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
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

/// The paste tool: one click finishes the paste with the first copy centred on the click.
struct PasteHereTool;

impl Tool for PasteHereTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: prompt_message(PROMPT_PASTE_HERE),
            accepts: vec![PickKind::Pointer {
                stream: false,
                anchor: None,
                snap: true,
            }],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Pointer(pointer) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        let mut params = ParamValues::new();
        params.insert(pn("placement"), Value::Choice("at_point".to_owned()));
        params.insert(pn("at"), Value::Point(pointer.press));
        Ok(ToolStep::Finish(params))
    }
}

/// The perpendicular line tool: a point or segment is the source, then an end segment or a
/// confirmation finishes the line.
struct PerpendicularTool {
    /// The options the tool started with, passed on to the command.
    options: ParamValues,
    /// The point or segment the line starts from, once picked.
    source: Option<ObjectId>,
}

impl Tool for PerpendicularTool {
    fn prompt(&self) -> Prompt {
        let kinds = PatternKinds::new();
        if self.source.is_none() {
            Prompt {
                message: prompt_message(PROMPT_PICK_SOURCE),
                accepts: vec![PickKind::Object {
                    kinds: vec![kinds.point, kinds.segment],
                }],
            }
        } else {
            Prompt {
                message: prompt_message(PROMPT_PICK_END),
                accepts: vec![
                    PickKind::Object {
                        kinds: vec![kinds.segment],
                    },
                    PickKind::Confirm,
                ],
            }
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let Some(source) = self.source else {
            return match input {
                ToolInput::Object(id) => {
                    self.source = Some(id);
                    Ok(ToolStep::Continue)
                }
                _ => Err(ToolError::UnexpectedInput),
            };
        };
        let mut params = self.options.clone();
        params.insert(pn(SOURCE), Value::Ref(Some(source)));
        match input {
            ToolInput::Object(end) => {
                params.insert(pn(END_AT), Value::Ref(Some(end)));
            }
            ToolInput::Confirm => {}
            _ => return Err(ToolError::UnexpectedInput),
        }
        Ok(ToolStep::Finish(params))
    }
}

/// The round corner tool: a corner point is picked, then a click or a typed number gives the
/// rounding length.
struct RoundCornerTool {
    /// The options the tool started with, passed on to the command.
    options: ParamValues,
    /// The corner picked and its position in millimetres, once picked.
    corner: Option<(ObjectId, DVec2)>,
}

impl RoundCornerTool {
    /// The step that ends the tool with the rounding length `length` in millimetres.
    fn finish(&self, corner: ObjectId, length: f64) -> Result<ToolStep, ToolError> {
        if !length.is_finite() || length < LENGTH_TOLERANCE {
            return Err(out_of_range(LENGTH));
        }
        let mut params = self.options.clone();
        params.insert(pn(POINT), Value::Ref(Some(corner)));
        params.insert(pn(LENGTH), Value::mm(length));
        Ok(ToolStep::Finish(params))
    }
}

impl Tool for RoundCornerTool {
    fn prompt(&self) -> Prompt {
        match self.corner {
            None => Prompt {
                message: prompt_message(PROMPT_PICK_CORNER),
                accepts: vec![PickKind::Object {
                    kinds: vec![PatternKinds::new().point],
                }],
            },
            Some((_, at)) => Prompt {
                message: prompt_message(PROMPT_ROUND_LENGTH),
                accepts: vec![
                    PickKind::Pointer {
                        stream: false,
                        anchor: Some(at),
                        snap: true,
                    },
                    PickKind::Value { name: pn(LENGTH) },
                ],
            },
        }
    }

    fn preview(&self, view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let shape = self
            .corner
            .and_then(|(corner, at)| {
                let length = at.distance(pointer.press);
                let curvature = number(&self.options, CURVATURE).ok()?;
                (length.is_finite() && length >= LENGTH_TOLERANCE)
                    .then(|| rounded_corner(view.document(), corner, length, curvature))?
            })
            .and_then(|curve| curves_outline(vec![curve], false));
        Preview {
            shapes: shape.into_iter().collect(),
            ..Preview::default()
        }
    }

    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let Some((corner, at)) = self.corner else {
            let ToolInput::Object(id) = input else {
                return Err(ToolError::UnexpectedInput);
            };
            let Some(at) = PatternGeometry::build(view.document()).point(id) else {
                let wrong = PatternError::WrongKind {
                    object: id,
                    expected: "point",
                };
                return Err(ToolError::Rejected(wrong.message()));
            };
            self.corner = Some((id, at));
            return Ok(ToolStep::Continue);
        };
        match input {
            ToolInput::Pointer(pointer) => self.finish(corner, at.distance(pointer.press)),
            ToolInput::Value {
                value: Value::Number { value, .. },
                ..
            } => self.finish(corner, value),
            _ => Err(ToolError::UnexpectedInput),
        }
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

/// The tool options made of the definitions `leading` followed by the replication parameters
/// named `names`.
fn shape_options(leading: Vec<ParamDef>, names: &[&str]) -> ParamSchema {
    let mut defs = leading;
    defs.extend(
        replication_defs()
            .into_iter()
            .filter(|def| names.contains(&def.name.as_str())),
    );
    ParamSchema::new(defs)
        .expect("the shape options have distinct names")
        .grouped_as_options()
}

/// The options of the perpendicular line tool: every parameter of its command except the two
/// objects the tool picks.
fn perpendicular_options() -> ParamSchema {
    let defs = perpendicular_defs()
        .into_iter()
        .filter(|def| def.name.as_str() != SOURCE && def.name.as_str() != END_AT)
        .collect();
    ParamSchema::new(defs)
        .expect("the perpendicular line options have distinct names")
        .grouped_as_options()
}

/// Registers the prompt messages and the drawing tools.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let prompts = [
        (PROMPT_POLYGON_FIRST, "Click to place the first point."),
        (
            PROMPT_POLYGON_NEXT,
            "Click to add a corner, drag for a curve handle, Alt+click for a curve point. Double click, press Enter or click the first point to close.",
        ),
        (
            PROMPT_SHAPE_FIRST,
            "Drag a shape, or click its first corner. Shift keeps it square or round. Alt draws from the centre.",
        ),
        (PROMPT_SHAPE_SECOND, "Click the opposite corner."),
        (PROMPT_FREEHAND, "Drag to draw the outline."),
        (PROMPT_PASTE_HERE, "Click where the copy goes."),
        (PROMPT_PICK_SOURCE, "Pick a point or a segment."),
        (PROMPT_PICK_CORNER, "Pick a corner to round."),
        (PROMPT_ROUND_LENGTH, "Click or type the rounding length."),
        (
            PROMPT_PICK_END,
            "Pick the edge to end at, or press Enter to stop at the length or outline.",
        ),
    ];
    for (key, english) in prompts {
        let qualified = QualifiedName::parse(key).expect("the prompt keys are qualified names");
        registrar.message(MessageDef::new(qualified, english))?;
    }
    let polygons = [
        (
            TOOL_POLYGON,
            "Polygon Piece",
            "P",
            CMD_CREATE_POLYGON,
            vec![mirror_def(), name_def()],
            false,
        ),
        (
            TOOL_INTERNAL_POLYGON,
            "Internal Polygon",
            "Shift+P",
            CMD_ADD_INTERNAL_POLYGON,
            vec![closed_def(), mirror_def(), role_def(false)],
            true,
        ),
    ];
    for (id, label, chord, command, options, internal) in polygons {
        registrar.tool(ToolDef {
            id: tool_id(id),
            label: label.to_owned(),
            default_shortcut: shortcut(chord),
            options: ParamSchema::new(options)
                .expect("the polygon options have distinct names")
                .grouped_as_options(),
            values: polygon_values(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: command_id(command),
            create: Arc::new(move |options| {
                let closed = options.get(&pn(CLOSED)) != Some(&Value::Bool(false));
                Box::new(PolygonTool {
                    options: options.clone(),
                    vertices: Vec::new(),
                    length: None,
                    closed,
                    target: if internal {
                        Target::internal()
                    } else {
                        Target::none()
                    },
                })
            }),
        })?;
    }
    let shapes = [
        (
            TOOL_RECTANGLE,
            "Rectangle Piece",
            "R",
            CMD_CREATE_RECTANGLE,
            Shape::Rectangle,
            shape_options(Vec::new(), &["count", "interval", "angle", "name"]),
            false,
        ),
        (
            TOOL_ELLIPSE,
            "Ellipse Piece",
            "E",
            CMD_CREATE_ELLIPSE,
            Shape::Ellipse,
            shape_options(Vec::new(), &["count", "interval", "angle", "name"]),
            false,
        ),
        (
            TOOL_INTERNAL_RECTANGLE,
            "Internal Rectangle",
            "Shift+R",
            CMD_ADD_INTERNAL_RECTANGLE,
            Shape::Rectangle,
            shape_options(vec![role_def(false)], &["count", "interval", "angle"]),
            true,
        ),
        (
            TOOL_INTERNAL_ELLIPSE,
            "Internal Ellipse",
            "Shift+E",
            CMD_ADD_INTERNAL_ELLIPSE,
            Shape::Ellipse,
            shape_options(vec![role_def(false)], &["count", "interval", "angle"]),
            true,
        ),
    ];
    for (id, label, chord, command, shape, options, internal) in shapes {
        registrar.tool(ToolDef {
            id: tool_id(id),
            label: label.to_owned(),
            default_shortcut: shortcut(chord),
            options,
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: command_id(command),
            create: Arc::new(move |options| {
                Box::new(ShapeTool {
                    shape,
                    options: options.clone(),
                    first: None,
                    target: if internal {
                        Target::internal()
                    } else {
                        Target::none()
                    },
                })
            }),
        })?;
    }
    let freehand_options = ParamSchema::new(vec![tolerance_def(), name_def()])
        .expect("the freehand options have distinct names")
        .grouped_as_options();
    registrar.tool(ToolDef {
        id: tool_id(TOOL_FREEHAND),
        label: "Freehand Piece".to_owned(),
        default_shortcut: shortcut("Shift+F"),
        options: freehand_options,
        values: ParamSchema::empty(),
        places_at_pointer: false,
        tip: String::new(),
        escape_steps_back: false,
        finishes_without_click: |_| false,
        command: command_id(CMD_CREATE_FREEHAND),
        create: Arc::new(|options| {
            Box::new(FreehandTool {
                options: options.clone(),
            })
        }),
    })?;
    registrar.tool(ToolDef {
        id: tool_id(TOOL_PASTE_HERE),
        label: "Paste".to_owned(),
        default_shortcut: shortcut("Mod+V"),
        options: ParamSchema::empty(),
        values: ParamSchema::empty(),
        places_at_pointer: true,
        tip: String::new(),
        escape_steps_back: false,
        finishes_without_click: |session| {
            session
                .clipboard()
                .is_some_and(clipboard::holds_only_primitives)
        },
        command: command_id(CMD_PASTE),
        create: Arc::new(|_| Box::new(PasteHereTool)),
    })?;
    registrar.tool(ToolDef {
        id: tool_id(TOOL_ROUND_CORNER),
        label: "Round Corner".to_owned(),
        default_shortcut: None,
        options: ParamSchema::new(vec![curvature_def()])
            .expect("the round corner options have distinct names")
            .grouped_as_options(),
        values: ParamSchema::new(vec![size_def(LENGTH, "Length")])
            .expect("the round corner values have distinct names")
            .grouped_as_options(),
        places_at_pointer: false,
        tip: String::new(),
        escape_steps_back: false,
        finishes_without_click: |_| false,
        command: command_id(CMD_SMOOTH_CORNER),
        create: Arc::new(|options| {
            Box::new(RoundCornerTool {
                options: options.clone(),
                corner: None,
            })
        }),
    })?;
    registrar.tool(ToolDef {
        id: tool_id(TOOL_PERPENDICULAR_LINE),
        label: "Perpendicular Line".to_owned(),
        default_shortcut: None,
        options: perpendicular_options(),
        values: ParamSchema::empty(),
        places_at_pointer: false,
        tip: String::new(),
        escape_steps_back: false,
        finishes_without_click: |_| false,
        command: command_id(CMD_ADD_PERPENDICULAR_LINE),
        create: Arc::new(|options| {
            Box::new(PerpendicularTool {
                options: options.clone(),
                source: None,
            })
        }),
    })
}
