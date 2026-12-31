// SPDX-License-Identifier: GPL-3.0-only
//! The commands that create a rectangle, ellipse, circle, polygon, spiral or freehand piece.
//!
//! The rectangle, ellipse and circle commands make optional copies, spaced along a direction by
//! the piece's exact width along it plus an interval, so neighbours never overlap and are
//! `interval` millimetres apart. Every created piece is selected, the last one primary, and one
//! run is one undo step.

use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{ContourRole, PatternError};
use seamwright_doc::{
    ChoiceOption, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, Unit, Value,
};
use seamwright_geom::{
    Curve, GeomError, LENGTH_TOLERANCE, LineSeg, ParamCurve, Path, archimedean_length,
    archimedean_spiral, archimedean_turns_for_length, ellipse, fit_cubics, offset_curve,
    reflection_across,
};

use crate::builtin::pattern::ops::{
    ContourDesc, EdgeDesc, NodeDesc, PieceDesc, check_pieces, extent_along, insert_piece,
    replica_offsets,
};
use crate::{
    CommandContext, CommandDef, CommandError, CommandId, Registrar, RegistryError, Selection,
};

#[cfg(test)]
mod tests;

/// The id of the command that creates a rectangle piece.
pub const CMD_CREATE_RECTANGLE: &str = "pattern.create_rectangle";
/// The id of the command that creates an ellipse piece.
pub const CMD_CREATE_ELLIPSE: &str = "pattern.create_ellipse";
/// The id of the command that creates a circle piece.
pub const CMD_CREATE_CIRCLE: &str = "pattern.create_circle";

/// The id of the command that creates a polygon piece.
pub const CMD_CREATE_POLYGON: &str = "pattern.create_polygon";
/// The id of the command that creates a spiral piece.
pub const CMD_CREATE_SPIRAL: &str = "pattern.create_spiral";
/// The id of the command that creates a freehand piece.
pub const CMD_CREATE_FREEHAND: &str = "pattern.create_freehand";

/// The name of the polygon vertex list parameter, in millimetres.
pub(super) const VERTICES: &str = "vertices";
/// The name of the polygon vertex kind list parameter.
pub(super) const KINDS: &str = "kinds";
/// The name of the polygon handle list parameter, in millimetres.
pub(super) const HANDLES: &str = "handles";
/// The name of the polygon mirror parameter.
pub(super) const MIRROR: &str = "mirror";
/// The name of the spiral inner radius parameter, in millimetres.
const INNER_RADIUS: &str = "inner_radius";
/// The most characters a piece name holds.
const NAME_MAX_CHARS: usize = 64;
/// The name of the spiral spacing parameter, in millimetres per turn.
const PITCH: &str = "pitch";
/// The name of the spiral edge length parameter, in millimetres.
const LENGTH: &str = "length";
/// The name of the parameter that says which spiral edge `length` measures.
const LENGTH_OF: &str = "length_of";
/// The name of the parameter that says which side of the spiral curve the strip lies on.
const SIDE: &str = "side";
/// The name of the spiral direction parameter.
const CLOCKWISE: &str = "clockwise";
/// The name of the freehand sample list parameter, in millimetres.
pub(super) const SAMPLES: &str = "samples";
/// The name of the freehand fit tolerance parameter, in millimetres.
pub(super) const TOLERANCE: &str = "tolerance";
/// The vertex kind that is a sharp corner.
pub(super) const KIND_CORNER: &str = "corner";
/// The vertex kind that is a point on a spline.
pub(super) const KIND_CURVE: &str = "curve";
/// The vertex kind that is a smooth node with a handle.
pub(super) const KIND_BEZIER: &str = "bezier";
/// The mirror choice that draws no reflection.
const MIRROR_NONE: &str = "none";
/// The mirror choice that reflects across the line through the first and last vertex.
const MIRROR_LOCAL: &str = "local";
/// The mirror choice that reflects across the horizontal line through the first vertex.
const MIRROR_X_AXIS: &str = "x_axis";
/// The mirror choice that reflects across the vertical line through the first vertex.
const MIRROR_Y_AXIS: &str = "y_axis";
/// The choice that measures the spiral edge nearer the centre.
const EDGE_INNER: &str = "inner";
/// The choice that measures the spiral edge farther from the centre.
const EDGE_OUTER: &str = "outer";
/// The choice that puts the strip on the far side of the spiral curve from the centre.
const SIDE_OUTSIDE: &str = "outside";
/// The choice that puts the strip on the near side of the spiral curve to the centre.
const SIDE_INSIDE: &str = "inside";
/// The largest deviation of an offset spiral edge from the exact offset, in millimetres.
const OFFSET_TOLERANCE_MM: f64 = 0.01;
/// The most iterations the spiral length solver runs.
const SOLVER_ITERATIONS: usize = 100;

/// The name of the width parameter, in millimetres.
pub(super) const WIDTH: &str = "width";
/// The name of the height parameter, in millimetres.
pub(super) const HEIGHT: &str = "height";
/// The name of the lower-left corner parameter of a rectangle.
pub(super) const CORNER: &str = "corner";
/// The name of the centre parameter of an ellipse or circle.
pub(super) const CENTRE: &str = "centre";
/// The name of the parameter that says which circle measure `size` is.
pub(super) const SIZE_BY: &str = "size_by";
/// The name of the circle size parameter, in millimetres.
pub(super) const SIZE: &str = "size";
/// The name of the number-of-copies parameter.
pub(super) const COUNT: &str = "count";
/// The name of the gap-between-copies parameter, in millimetres.
pub(super) const INTERVAL: &str = "interval";
/// The name of the replication direction parameter, in radians.
pub(super) const ANGLE: &str = "angle";
/// The name of the piece name parameter.
const NAME: &str = "name";
/// The size choice that measures a circle across.
pub(super) const DIAMETER: &str = "diameter";
/// The size choice that measures a circle from its centre.
pub(super) const RADIUS: &str = "radius";
/// The size choice that measures a circle around.
const CIRCUMFERENCE: &str = "circumference";

/// The parameter name `text`, one of the constants of this module.
pub(super) fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The command id `text`, one of the constants of this module.
pub(super) fn id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the id constants of this module are qualified names")
}

/// A parameter definition named `name` with the label `label`.
pub(super) fn def(name: &str, label: &str, ty: ParamType, default: Option<Value>) -> ParamDef {
    ParamDef {
        name: pn(name),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default,
    }
}

/// The circle size parameter that says which measure `size` is; it defaults to the diameter.
pub(super) fn size_by_def() -> ParamDef {
    def(
        SIZE_BY,
        "Size by",
        ParamType::Choice {
            options: vec![option(DIAMETER), option(RADIUS), option(CIRCUMFERENCE)],
        },
        Some(Value::Choice(DIAMETER.to_owned())),
    )
}

/// A required size in millimetres from 0.01 to 1e6.
pub(super) fn size_def(name: &str, label: &str) -> ParamDef {
    let ty = ParamType::Number {
        unit: Unit::Millimetre,
        min: 0.01,
        max: 1e6,
    };
    def(name, label, ty, None)
}

/// A point parameter that defaults to the origin.
fn point_def(name: &str, label: &str) -> ParamDef {
    def(
        name,
        label,
        ParamType::Point,
        Some(Value::Point(DVec2::ZERO)),
    )
}

/// The three parameters that place copies of a shape: count, gap and direction.
pub(super) fn copies_defs() -> Vec<ParamDef> {
    vec![
        def(
            COUNT,
            "Count",
            ParamType::Int { min: 1, max: 1000 },
            Some(Value::Int(1)),
        ),
        def(
            INTERVAL,
            "Interval",
            ParamType::Number {
                unit: Unit::Millimetre,
                min: 0.0,
                max: 1e6,
            },
            Some(Value::mm(10.0)),
        ),
        def(
            ANGLE,
            "Angle",
            ParamType::Number {
                unit: Unit::Radian,
                min: -TAU,
                max: TAU,
            },
            Some(Value::rad(0.0)),
        ),
    ]
}

/// The four parameters every creation command ends with: copies, gap, direction and name.
pub(super) fn replication_defs() -> Vec<ParamDef> {
    let mut defs = copies_defs();
    defs.push(name_def());
    defs
}

/// The piece name parameter, empty by default.
pub(super) fn name_def() -> ParamDef {
    def(
        NAME,
        "Name",
        ParamType::Text {
            multiline: false,
            max_chars: NAME_MAX_CHARS,
        },
        Some(Value::Text(String::new())),
    )
}

/// The schema of a creation command: `leading` definitions, then the replication ones.
fn schema(leading: Vec<ParamDef>) -> ParamSchema {
    let mut defs = leading;
    defs.extend(replication_defs());
    ParamSchema::new(defs)
        .expect("the creation parameters have distinct names")
        .grouped_as_options()
}

/// `schema` with `width` and `height` marked as a proportional pair.
pub(super) fn width_height_linked(schema: ParamSchema) -> ParamSchema {
    schema
        .with_ratio_link(pn(WIDTH), pn(HEIGHT))
        .expect("width and height are lengths of one unit")
}

/// The value of the required number parameter `name`.
pub(super) fn number(params: &ParamValues, name: &str) -> Result<f64, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Number { value, .. }) => Ok(*value),
        _ => Err(missing(name)),
    }
}

/// The value of the required point parameter `name`.
pub(super) fn point(params: &ParamValues, name: &str) -> Result<DVec2, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Point(point)) => Ok(*point),
        _ => Err(missing(name)),
    }
}

/// The text of the piece name parameter.
fn name_of(params: &ParamValues) -> Result<&String, CommandError> {
    match params.get(&pn(NAME)) {
        Some(Value::Text(name)) => Ok(name),
        _ => Err(missing(NAME)),
    }
}

/// The id of the option chosen in the choice parameter `name`.
pub(super) fn choice<'a>(params: &'a ParamValues, name: &str) -> Result<&'a str, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Choice(id)) => Ok(id),
        _ => Err(missing(name)),
    }
}

/// The value of the required boolean parameter `name`.
pub(super) fn flag(params: &ParamValues, name: &str) -> Result<bool, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(missing(name)),
    }
}

/// The items of the required list parameter `name`.
fn list<'a>(params: &'a ParamValues, name: &str) -> Result<&'a [Value], CommandError> {
    match params.get(&pn(name)) {
        Some(Value::List(items)) => Ok(items),
        _ => Err(missing(name)),
    }
}

/// The points of the required point-list parameter `name`, in millimetres.
fn point_list(params: &ParamValues, name: &str) -> Result<Vec<DVec2>, CommandError> {
    list(params, name)?
        .iter()
        .map(|item| match item {
            Value::Point(point) => Ok(*point),
            _ => Err(missing(name)),
        })
        .collect()
}

/// The option ids of the required choice-list parameter `name`.
fn choice_list<'a>(params: &'a ParamValues, name: &str) -> Result<Vec<&'a str>, CommandError> {
    list(params, name)?
        .iter()
        .map(|item| match item {
            Value::Choice(id) => Ok(id.as_str()),
            _ => Err(missing(name)),
        })
        .collect()
}

/// The error for a run that lacks the parameter `name` in the form its schema gives it.
pub(super) fn missing(name: &str) -> CommandError {
    CommandError::Params(seamwright_doc::SchemaError::MissingParam { name: pn(name) })
}

/// The refusal for a shape the geometry crate rejects despite a size inside the schema range.
pub(super) fn geometry_refused(error: GeomError) -> CommandError {
    tracing::warn!(?error, "the geometry crate refused a creation shape");
    PatternError::OutOfRange { what: "size" }.into()
}

/// The name of copy `copy` (0-based) of a piece named `name`: copy 0 keeps `name`, copy `k` is
/// `"<name> <k + 1>"`, and an empty `name` stays empty on every copy. A copy name that would pass
/// `NAME_MAX_CHARS` characters has its base cut at a character boundary just enough for the suffix
/// to fit.
fn copy_name(name: &str, copy: usize) -> String {
    if copy == 0 || name.is_empty() {
        return name.to_owned();
    }
    let suffix = format!(" {}", copy + 1);
    let room = NAME_MAX_CHARS.saturating_sub(suffix.chars().count());
    let base: String = name.chars().take(room).collect();
    format!("{base}{suffix}")
}

/// The offsets in millimetres of the copies of the closed shape `path`, from the copy count,
/// interval and direction in `params`: the first copy has offset zero. The commands that
/// create copies and the previews of their tools both read the copies through this.
pub(super) fn replica_offsets_of(
    params: &ParamValues,
    path: &Path,
) -> Result<Vec<DVec2>, CommandError> {
    let count = match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => usize::try_from(*count).map_err(|_| missing(COUNT))?,
        _ => return Err(missing(COUNT)),
    };
    let interval = number(params, INTERVAL)?;
    let angle = number(params, ANGLE)?;
    Ok(replica_offsets(
        extent_along(path, angle),
        count,
        interval,
        angle,
    ))
}

/// The closed outline of the shape in `outline`, replicated and inserted as pieces.
///
/// The copy count, interval, direction and name come from `params`; copies after the first are
/// named by `copy_name`. The pieces are checked inside
/// the edit, so a refusal records no undo step, and they become the selection.
fn create_pieces(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
    outline: Vec<Curve>,
) -> Result<(), CommandError> {
    let name = name_of(params)?;
    let desc =
        ContourDesc::from_curves(ContourRole::Outline, true, &outline).map_err(geometry_refused)?;
    let path = Path::new(outline, true).map_err(geometry_refused)?;
    let offsets = replica_offsets_of(params, &path)?;
    let created = context.edit_active(|tx| {
        let mut ids = Vec::with_capacity(offsets.len());
        for (copy, offset) in offsets.into_iter().enumerate() {
            let piece = PieceDesc {
                name: copy_name(name, copy),
                outline: desc.transformed(&DAffine2::from_translation(offset)),
                internals: Vec::new(),
            };
            ids.push(insert_piece(tx, &piece)?);
        }
        let listed: BTreeSet<_> = ids.iter().copied().collect();
        check_pieces(tx.document(), &listed)?;
        Ok(ids)
    })?;
    context.set_selection(Selection::from_ids(created));
    Ok(())
}

/// The four line segments of the rectangle with lower-left corner `corner`, counter-clockwise.
pub(super) fn rectangle_curves(
    corner: DVec2,
    width: f64,
    height: f64,
) -> Result<Vec<Curve>, GeomError> {
    let points = [
        corner,
        corner + DVec2::new(width, 0.0),
        corner + DVec2::new(width, height),
        corner + DVec2::new(0.0, height),
    ];
    let ends = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(ends)
        .map(|(a, b)| LineSeg::new(*a, *b).map(Curve::Line))
        .collect()
}

/// The four conic segments of the ellipse with the given centre and full axes, in millimetres.
pub(super) fn ellipse_curves(
    centre: DVec2,
    width: f64,
    height: f64,
) -> Result<Vec<Curve>, GeomError> {
    Ok(ellipse(centre, width / 2.0, height / 2.0, 0.0)?
        .into_iter()
        .map(Curve::Conic)
        .collect())
}

/// The rectangle command.
fn create_rectangle(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let curves = rectangle_curves(
        point(params, CORNER)?,
        number(params, WIDTH)?,
        number(params, HEIGHT)?,
    )
    .map_err(geometry_refused)?;
    create_pieces(context, params, curves)
}

/// The ellipse command.
fn create_ellipse(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let curves = ellipse_curves(
        point(params, CENTRE)?,
        number(params, WIDTH)?,
        number(params, HEIGHT)?,
    )
    .map_err(geometry_refused)?;
    create_pieces(context, params, curves)
}

/// The diameter in millimetres of the circle whose `size` (millimetres) is measured by the choice
/// `by`: a diameter, a radius or a circumference.
pub(super) fn circle_diameter(size: f64, by: &str) -> f64 {
    match by {
        DIAMETER => size,
        RADIUS => 2.0 * size,
        _ => size / PI,
    }
}

/// The circle command: `size` is a diameter, a radius or a circumference in millimetres.
fn create_circle(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let size = number(params, SIZE)?;
    let by = choice(params, SIZE_BY)?;
    let diameter = circle_diameter(size, by);
    let curves =
        ellipse_curves(point(params, CENTRE)?, diameter, diameter).map_err(geometry_refused)?;
    create_pieces(context, params, curves)
}

/// How a drawn polygon vertex shapes the outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VertexKind {
    /// A sharp corner between straight or curved edges.
    Corner,
    /// A point the spline of its edge passes through.
    Curve,
    /// A smooth node with an out-handle.
    Bezier,
}

/// A drawn polygon vertex.
#[derive(Debug, Clone, Copy)]
struct Vertex {
    /// The position in millimetres.
    at: DVec2,
    /// How the vertex shapes the outline.
    kind: VertexKind,
    /// The out-handle offset in millimetres; the in-handle is its negative. Read only for a
    /// bezier vertex.
    handle: DVec2,
}

/// The vertices of the polygon lists, where an empty `kinds` or `handles` list means every
/// corner or every zero handle and any other list must match `vertices` in length.
fn read_vertices(params: &ParamValues) -> Result<Vec<Vertex>, CommandError> {
    let at = point_list(params, VERTICES)?;
    let kinds = choice_list(params, KINDS)?;
    let handles = point_list(params, HANDLES)?;
    if !kinds.is_empty() && kinds.len() != at.len() {
        return Err(PatternError::ListLengthMismatch { param: KINDS }.into());
    }
    if !handles.is_empty() && handles.len() != at.len() {
        return Err(PatternError::ListLengthMismatch { param: HANDLES }.into());
    }
    Ok(at
        .iter()
        .enumerate()
        .map(|(index, at)| Vertex {
            at: *at,
            kind: match kinds.get(index).copied() {
                None | Some(KIND_CORNER) => VertexKind::Corner,
                Some(KIND_CURVE) => VertexKind::Curve,
                Some(_) => VertexKind::Bezier,
            },
            handle: handles.get(index).copied().unwrap_or(DVec2::ZERO),
        })
        .collect())
}

/// `vertices` with each vertex closer than `LENGTH_TOLERANCE` to the previous kept one dropped,
/// and, when `closed`, with trailing vertices that coincide with the first dropped too.
fn merge_coincident(vertices: Vec<Vertex>, closed: bool) -> Vec<Vertex> {
    let mut kept: Vec<Vertex> = Vec::with_capacity(vertices.len());
    for vertex in vertices {
        if kept
            .last()
            .is_none_or(|last| last.at.distance(vertex.at) >= LENGTH_TOLERANCE)
        {
            kept.push(vertex);
        }
    }
    while closed
        && kept.len() > 1
        && let (Some(first), Some(last)) = (kept.first(), kept.last())
        && first.at.distance(last.at) < LENGTH_TOLERANCE
    {
        kept.pop();
    }
    kept
}

/// `vertices` followed by their reflections in reverse order, across the axis `mode` names.
///
/// A reflection within `LENGTH_TOLERANCE` of its original is dropped. A reflected handle is
/// negated as well as reflected: the reflected outline is travelled in the opposite direction, so
/// the out-handle of a reflected node is the reflection of the original in-handle.
fn mirrored(vertices: Vec<Vertex>, mode: &str) -> Result<Vec<Vertex>, GeomError> {
    let (Some(first), Some(last)) = (vertices.first(), vertices.last()) else {
        return Ok(vertices);
    };
    let direction = match mode {
        MIRROR_NONE => return Ok(vertices),
        MIRROR_LOCAL => last.at - first.at,
        MIRROR_X_AXIS => DVec2::X,
        MIRROR_Y_AXIS => DVec2::Y,
        _ => return Ok(vertices),
    };
    let reflection = reflection_across(first.at, direction)?;
    let reflected: Vec<Vertex> = vertices
        .iter()
        .rev()
        .filter_map(|vertex| {
            let at = reflection.transform_point2(vertex.at);
            (at.distance(vertex.at) >= LENGTH_TOLERANCE).then(|| Vertex {
                at,
                kind: vertex.kind,
                handle: -reflection.transform_vector2(vertex.handle),
            })
        })
        .collect();
    let mut all = vertices;
    all.extend(reflected);
    Ok(all)
}

/// The nodes of the contour through `vertices`: closed, or an open chain from the first vertex to
/// the last.
///
/// A closed list is rotated to start at a vertex that is not a curve vertex; an open list must
/// begin and end with one. Each curve vertex becomes a via point of the spline on the edge it
/// lies on. The edge between two nodes is a spline when it has via points, else a Bezier when
/// either end is a bezier vertex, else a line; a corner end of a spline or Bezier edge has a zero
/// handle, which is automatic for a spline. The two ends of an open chain are not smooth.
fn polygon_nodes(vertices: &[Vertex], closed: bool) -> Result<Vec<NodeDesc>, CommandError> {
    let start = if closed {
        vertices
            .iter()
            .position(|vertex| vertex.kind != VertexKind::Curve)
    } else {
        let curved_end = [vertices.first(), vertices.last()]
            .into_iter()
            .flatten()
            .any(|vertex| vertex.kind == VertexKind::Curve);
        (!curved_end).then_some(0)
    }
    .ok_or(PatternError::OutOfRange { what: KINDS })?;
    let mut anchors: Vec<(Vertex, Vec<DVec2>)> = Vec::new();
    for vertex in vertices.iter().cycle().skip(start).take(vertices.len()) {
        match (vertex.kind, anchors.last_mut()) {
            (VertexKind::Curve, Some((_, vias))) => vias.push(vertex.at),
            _ => anchors.push((*vertex, Vec::new())),
        }
    }
    let ends: Vec<&(Vertex, Vec<DVec2>)> = if closed {
        anchors.iter().cycle().skip(1).take(anchors.len()).collect()
    } else {
        anchors.iter().skip(1).collect()
    };
    let mut nodes: Vec<NodeDesc> = anchors
        .iter()
        .zip(ends)
        .enumerate()
        .map(|(index, ((from, vias), (to, _)))| {
            let start_handle = if from.kind == VertexKind::Bezier {
                from.handle
            } else {
                DVec2::ZERO
            };
            let end_handle = if to.kind == VertexKind::Bezier {
                -to.handle
            } else {
                DVec2::ZERO
            };
            let edge = if !vias.is_empty() {
                EdgeDesc::Spline {
                    via: vias.clone(),
                    start_handle,
                    end_handle,
                }
            } else if from.kind == VertexKind::Bezier || to.kind == VertexKind::Bezier {
                EdgeDesc::Bezier {
                    handle_start: start_handle,
                    handle_end: end_handle,
                }
            } else {
                EdgeDesc::Line
            };
            NodeDesc {
                at: from.at,
                smooth: from.kind == VertexKind::Bezier && (closed || index > 0),
                edge,
            }
        })
        .collect();
    if !closed && let Some((last, _)) = anchors.last() {
        nodes.push(NodeDesc {
            at: last.at,
            smooth: false,
            edge: EdgeDesc::Line,
        });
    }
    Ok(nodes)
}

/// The contour that the polygon parameters (`vertices`, `kinds`, `handles`, `mirror`) describe,
/// with the role `role`. A closed contour needs three vertices and an open one two, after
/// coincident vertices merge.
pub(super) fn polygon_contour(
    params: &ParamValues,
    role: ContourRole,
    closed: bool,
) -> Result<ContourDesc, CommandError> {
    let vertices = merge_coincident(read_vertices(params)?, closed);
    let needed = if closed { 3 } else { 2 };
    if vertices.len() < needed {
        return Err(PatternError::TooFewPoints {
            needed,
            found: vertices.len(),
        }
        .into());
    }
    let vertices = mirrored(vertices, choice(params, MIRROR)?).map_err(geometry_refused)?;
    Ok(ContourDesc {
        role,
        closed,
        nodes: polygon_nodes(&vertices, closed)?,
    })
}

/// The polygon command.
fn create_polygon(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let outline = polygon_contour(params, ContourRole::Outline, true)?;
    create_piece(context, params, outline)
}

/// The total turn in radians of the tangent of an Archimedean spiral of pitch `pitch` (mm per
/// turn) between the angle where its radius is `radius` mm and `angle` radians further on.
fn spiral_turning(radius: f64, pitch: f64, angle: f64) -> f64 {
    let phase = radius / (pitch / TAU);
    angle + (phase + angle).atan() - phase.atan()
}

/// The angle in radians at which the edge at signed distance `offset` mm from the Archimedean
/// spiral (inner radius `radius` mm, `pitch` mm per turn) has arc length `length` mm, positive
/// `offset` being away from the centre.
///
/// Algorithm: the arc length of an offset curve is the length of the curve plus the offset times
/// the total turning angle of the tangent (do Carmo, Differential Geometry of Curves and Surfaces,
/// 1976, section 1-7), with the turning angle of an Archimedean spiral in closed form. Newton's
/// method, safeguarded by a bracket so a step that leaves it bisects, solves the equation; the
/// plain spiral's angle for the same length is the starting guess. The length grows with the
/// angle except near an inner radius of about 0 mm, where an offset toward the centre exceeds the
/// curve's radius of curvature and the edge briefly doubles back; there the formula counts that
/// stretch as negative length, which shifts the edge length by about 0.01 % of the request.
fn offset_edge_angle(radius: f64, pitch: f64, offset: f64, length: f64) -> Result<f64, GeomError> {
    let b = pitch / TAU;
    let phase = radius / b;
    let value = |angle: f64| {
        archimedean_length(radius, pitch, angle / TAU)
            + offset * spiral_turning(radius, pitch, angle)
            - length
    };
    let slope = |angle: f64| {
        let p = phase + angle;
        b * p.hypot(1.0) + offset * (1.0 + 1.0 / (1.0 + p * p))
    };
    let guess = archimedean_turns_for_length(radius, pitch, length)? * TAU;
    let mut low = 0.0;
    let mut high = guess;
    let mut doublings = 0;
    while value(high) < 0.0 {
        low = high;
        high *= 2.0;
        doublings += 1;
        if doublings > SOLVER_ITERATIONS {
            return Err(GeomError::NoConvergence);
        }
    }
    let mut angle = guess.clamp(low, high);
    for _ in 0..SOLVER_ITERATIONS {
        let residual = value(angle);
        if residual < 0.0 {
            low = angle;
        } else {
            high = angle;
        }
        let mut next = angle - residual / slope(angle);
        if !(next > low && next < high) {
            next = 0.5 * (low + high);
        }
        if (next - angle).abs() <= 1e-12 * angle.max(1.0) {
            return Ok(next);
        }
        angle = next;
    }
    Err(GeomError::NoConvergence)
}

/// The spiral command.
fn create_spiral(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let inner_radius = number(params, INNER_RADIUS)?;
    let width = number(params, WIDTH)?;
    let pitch = number(params, PITCH)?;
    let length = number(params, LENGTH)?;
    let measure_inner = choice(params, LENGTH_OF)? == EDGE_INNER;
    let outside = choice(params, SIDE)? == SIDE_OUTSIDE;
    let clockwise = flag(params, CLOCKWISE)?;
    let centre = point(params, CENTRE)?;
    if width >= pitch {
        return Err(PatternError::SpiralOverlap.into());
    }
    let start_radius = if outside {
        inner_radius
    } else {
        inner_radius + width
    };
    // The Archimedean curve is the inner edge for a strip outside it and the outer edge for a
    // strip inside it; the other edge is its offset, away from the centre or toward it.
    let measured_is_curve = measure_inner == outside;
    let turns = if measured_is_curve {
        archimedean_turns_for_length(start_radius, pitch, length)
    } else {
        let away = if outside { width } else { -width };
        offset_edge_angle(start_radius, pitch, away, length).map(|angle| angle / TAU)
    }
    .map_err(geometry_refused)?;
    let curves: Vec<Curve> = archimedean_spiral(centre, start_radius, pitch, turns, clockwise)
        .map_err(geometry_refused)?
        .into_iter()
        .map(Curve::Cubic)
        .collect();
    // Positive distance is to the left of travel, where the centre lies for a counter-clockwise
    // spiral.
    let left_is_centre = !clockwise;
    let toward_centre = if left_is_centre { width } else { -width };
    let distance = if outside {
        -toward_centre
    } else {
        toward_centre
    };
    let mut offset = Vec::new();
    for curve in &curves {
        offset
            .extend(offset_curve(curve, distance, OFFSET_TOLERANCE_MM).map_err(geometry_refused)?);
    }
    let (inner, outer) = if outside {
        (curves, offset)
    } else {
        (offset, curves)
    };
    let outline = spiral_outline(&inner, &outer).map_err(geometry_refused)?;
    let outline =
        ContourDesc::from_curves(ContourRole::Outline, true, &outline).map_err(geometry_refused)?;
    create_piece(context, params, outline)
}

/// The closed chain of the spiral strip: `inner` forward, a straight end cap, `outer` backward
/// and a straight start cap.
fn spiral_outline(inner: &[Curve], outer: &[Curve]) -> Result<Vec<Curve>, GeomError> {
    let (Some(inner_first), Some(inner_last), Some(outer_first), Some(outer_last)) =
        (inner.first(), inner.last(), outer.first(), outer.last())
    else {
        return Err(GeomError::Degenerate {
            what: "too_few_points",
        });
    };
    let mut chain: Vec<Curve> = inner.to_vec();
    chain.push(Curve::Line(LineSeg::new(
        inner_last.end(),
        outer_last.end(),
    )?));
    chain.extend(outer.iter().rev().map(ParamCurve::reversed));
    chain.push(Curve::Line(LineSeg::new(
        outer_first.start(),
        inner_first.start(),
    )?));
    Ok(chain)
}

/// The closed outline that the freehand command fits through `samples`, in millimetres, within
/// `tolerance` millimetres: samples closer than a tenth of the tolerance to the previous kept one
/// are dropped, and fewer than three kept samples give `TooFewPoints`.
pub(super) fn freehand_curves(
    samples: &[DVec2],
    tolerance: f64,
) -> Result<Vec<Curve>, CommandError> {
    let mut kept: Vec<DVec2> = Vec::new();
    for sample in samples {
        if kept
            .last()
            .is_none_or(|last| last.distance(*sample) >= tolerance / 10.0)
        {
            kept.push(*sample);
        }
    }
    if kept.len() < 3 {
        return Err(PatternError::TooFewPoints {
            needed: 3,
            found: kept.len(),
        }
        .into());
    }
    Ok(fit_cubics(&kept, tolerance, true)
        .map_err(geometry_refused)?
        .into_iter()
        .map(Curve::Cubic)
        .collect())
}

/// The freehand command.
fn create_freehand(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let tolerance = number(params, TOLERANCE)?;
    let curves = freehand_curves(&point_list(params, SAMPLES)?, tolerance)?;
    let outline =
        ContourDesc::from_curves(ContourRole::Outline, true, &curves).map_err(geometry_refused)?;
    create_piece(context, params, outline)
}

/// Inserts one piece with the closed outline `outline` and the name from `params`, checks it
/// inside the edit, and selects it.
fn create_piece(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
    outline: ContourDesc,
) -> Result<(), CommandError> {
    let piece = PieceDesc {
        name: name_of(params)?.clone(),
        outline,
        internals: Vec::new(),
    };
    let created = context.edit_active(|tx| {
        let id = insert_piece(tx, &piece)?;
        check_pieces(tx.document(), &BTreeSet::from([id]))?;
        Ok(id)
    })?;
    context.set_selection(Selection::from_ids(vec![created]));
    Ok(())
}

/// A choice option with the id `id`, labelled with the id's underscores shown as spaces and its
/// first letter capitalised.
pub(super) fn option(id: &str) -> ChoiceOption {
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

/// Registers the six creation commands: the rectangle, ellipse and circle commands here, and the
/// polygon, spiral and freehand commands through `register_freeform`.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar.command(
        CommandDef::new(
            id(CMD_CREATE_RECTANGLE),
            "New Rectangle Piece…",
            create_rectangle,
        )
        .with_params(width_height_linked(schema(vec![
            size_def(WIDTH, "Width"),
            size_def(HEIGHT, "Height"),
            point_def(CORNER, "Corner"),
        ]))),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_CREATE_ELLIPSE), "New Ellipse Piece…", create_ellipse).with_params(
            width_height_linked(schema(vec![
                size_def(WIDTH, "Width"),
                size_def(HEIGHT, "Height"),
                point_def(CENTRE, "Centre"),
            ])),
        ),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_CREATE_CIRCLE), "New Circle Piece…", create_circle).with_params(
            schema(vec![
                size_by_def(),
                size_def(SIZE, "Size"),
                point_def(CENTRE, "Centre"),
            ]),
        ),
    )?;
    register_freeform(registrar)
}

/// A list parameter of items of type `item`. A list that may be empty defaults to empty; any
/// other list is required.
pub(super) fn list_def(
    name: &str,
    label: &str,
    item: ParamType,
    min_len: usize,
    max_len: usize,
) -> ParamDef {
    let default = (min_len == 0).then(|| Value::List(Vec::new()));
    let ty = ParamType::List {
        item: Box::new(item),
        min_len,
        max_len,
    };
    def(name, label, ty, default)
}

/// A choice type over the option ids `ids`.
pub(super) fn choice_type(ids: &[&str]) -> ParamType {
    ParamType::Choice {
        options: ids.iter().map(|id| option(id)).collect(),
    }
}

/// A number parameter in `unit` from `min` to `max` with the default `default`.
pub(super) fn number_def(
    name: &str,
    label: &str,
    unit: Unit,
    range: (f64, f64),
    default: f64,
) -> ParamDef {
    let ty = ParamType::Number {
        unit,
        min: range.0,
        max: range.1,
    };
    def(
        name,
        label,
        ty,
        Some(Value::Number {
            value: default,
            unit,
        }),
    )
}

/// The polygon mirror parameter, which defaults to no mirror.
pub(super) fn mirror_def() -> ParamDef {
    def(
        MIRROR,
        "Mirror",
        choice_type(&[MIRROR_NONE, MIRROR_LOCAL, MIRROR_X_AXIS, MIRROR_Y_AXIS]),
        Some(Value::Choice(MIRROR_NONE.to_owned())),
    )
}

/// The freehand fit tolerance parameter, in millimetres.
pub(super) fn tolerance_def() -> ParamDef {
    number_def(TOLERANCE, "Tolerance", Unit::Millimetre, (0.01, 50.0), 0.5)
}

/// Registers the polygon, spiral and freehand commands.
fn register_freeform(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let kinds = choice_type(&[KIND_CORNER, KIND_CURVE, KIND_BEZIER]);
    registrar.command(
        CommandDef::new(id(CMD_CREATE_POLYGON), "New Polygon Piece…", create_polygon).with_params(
            ParamSchema::new(vec![
                list_def(VERTICES, "Vertices", ParamType::Point, 3, 10_000),
                list_def(KINDS, "Kinds", kinds, 0, 10_000),
                list_def(HANDLES, "Handles", ParamType::Point, 0, 10_000),
                mirror_def(),
                name_def(),
            ])
            .expect("the polygon parameters have distinct names")
            .grouped_as_options(),
        ),
    )?;
    let edge = def(
        LENGTH_OF,
        "Length of",
        choice_type(&[EDGE_INNER, EDGE_OUTER]),
        Some(Value::Choice(EDGE_INNER.to_owned())),
    );
    let side = def(
        SIDE,
        "Side",
        choice_type(&[SIDE_OUTSIDE, SIDE_INSIDE]),
        Some(Value::Choice(SIDE_OUTSIDE.to_owned())),
    );
    let clockwise = def(
        CLOCKWISE,
        "Clockwise",
        ParamType::Bool,
        Some(Value::Bool(false)),
    );
    registrar.command(
        CommandDef::new(id(CMD_CREATE_SPIRAL), "New Spiral Piece…", create_spiral).with_params(
            ParamSchema::new(vec![
                number_def(
                    INNER_RADIUS,
                    "Inner radius",
                    Unit::Millimetre,
                    (0.0, 1e5),
                    20.0,
                ),
                size_def(WIDTH, "Width"),
                ParamDef {
                    tip: "Distance from one turn of the spiral to the next.".to_owned(),
                    ..size_def(PITCH, "Turn spacing")
                },
                size_def(LENGTH, "Length"),
                edge,
                side,
                clockwise,
                point_def(CENTRE, "Centre"),
                name_def(),
            ])
            .expect("the spiral parameters have distinct names")
            .grouped_as_options(),
        ),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_CREATE_FREEHAND),
            "New Freehand Piece…",
            create_freehand,
        )
        .with_params(
            ParamSchema::new(vec![
                list_def(SAMPLES, "Samples", ParamType::Point, 3, 100_000),
                tolerance_def(),
                name_def(),
            ])
            .expect("the freehand parameters have distinct names")
            .grouped_as_options(),
        ),
    )
}
