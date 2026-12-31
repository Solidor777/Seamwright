// SPDX-License-Identifier: GPL-3.0-only
//! The commands that add internal shapes, internal lines and holes to a piece, and the command that
//! turns an internal contour into a hole or back.
//!
//! Every contour these commands add is a `pattern.contour` of role `internal` or `hole`, listed in
//! the `internals` of one piece: the `piece` parameter, or the piece that owns the selection's
//! primary object. A typed shape is built at the origin, placed by distances from the outline's
//! exact bounds ([`place_inside`]) and copied along a direction. A new contour must lie inside or
//! on the outline, and a new hole strictly inside it ([`check_inside`]); later edits are not
//! checked. Every added contour is selected, and one run is one undo step.

use std::collections::BTreeSet;

use std::f64::consts::{FRAC_PI_2, TAU};

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{
    ContourRole, PatternError, PatternGeometry, PatternKinds, PieceView,
};
use seamwright_doc::{ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Unit, Value};
use seamwright_geom::{Curve, LineSeg, ParamCurve, Path};

use crate::builtin::pattern::create::{
    ANGLE, HANDLES, HEIGHT, KIND_BEZIER, KIND_CORNER, KIND_CURVE, KINDS, SIZE, SIZE_BY, VERTICES,
    WIDTH, choice, choice_type, circle_diameter, copies_defs, def, ellipse_curves, flag,
    geometry_refused, id, list_def, mirror_def, missing, number, number_def, pn, polygon_contour,
    rectangle_curves, replica_offsets_of, size_by_def, size_def, width_height_linked,
};
use crate::builtin::pattern::ops::{
    ContourDesc, EdgeDesc, HorizontalFrom, NodeDesc, Placement, VerticalFrom, active_geometry,
    check_inside, check_pieces, ensure_unlocked, insert_contour, place_inside, target_piece,
};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError, Selection};

#[cfg(test)]
mod tests;

/// The id of the command that adds an internal rectangle or rectangular hole to a piece.
pub const CMD_ADD_INTERNAL_RECTANGLE: &str = "pattern.add_internal_rectangle";
/// The id of the command that adds an internal ellipse or elliptical hole to a piece.
pub const CMD_ADD_INTERNAL_ELLIPSE: &str = "pattern.add_internal_ellipse";
/// The id of the command that adds an internal circle or round hole to a piece.
pub const CMD_ADD_INTERNAL_CIRCLE: &str = "pattern.add_internal_circle";
/// The id of the command that adds an internal polygon or internal line to a piece.
pub const CMD_ADD_INTERNAL_POLYGON: &str = "pattern.add_internal_polygon";
/// The id of the command that makes an internal contour a hole or a plain internal shape.
pub const CMD_SET_CONTOUR_ROLE: &str = "pattern.set_contour_role";
/// The id of the command that adds a line perpendicular to a point or a segment to a piece.
pub const CMD_ADD_PERPENDICULAR_LINE: &str = "pattern.add_perpendicular_line";

/// The name of the parameter that names the piece to add to.
pub(super) const PIECE: &str = "piece";
/// The name of the parameter that names the contour whose role changes.
const CONTOUR: &str = "contour";
/// The name of the contour role parameter.
const ROLE: &str = "role";
/// The name of the parameter that names the point or segment a perpendicular line starts from.
pub(super) const SOURCE: &str = "source";
/// The name of the parameter that says what the perpendicular direction is measured from.
const REFERENCE: &str = "reference";
/// The name of the perpendicular line length parameter, in millimetres.
const LENGTH: &str = "length";
/// The name of the parameter that ends a perpendicular line at the piece outline.
const EXTEND_TO_OUTLINE: &str = "extend_to_outline";
/// The name of the parameter that names the segment a perpendicular line ends at.
pub(super) const END_AT: &str = "end_at";
/// The name of the parameter that grows a perpendicular line to both sides of its base point.
const BOTH_SIDES: &str = "both_sides";
/// The name of the parameter that turns a perpendicular line around.
const REVERSE: &str = "reverse";
/// The name of the parameter that puts the base point at the middle of a source segment.
const AT_MIDDLE: &str = "at_middle";
/// The name of the base point distance parameter, in millimetres from the segment start.
const DISTANCE: &str = "distance";
/// The reference choice that measures the angle from the tangent at the base point.
const REFERENCE_LOCAL: &str = "local";
/// The reference choice that measures the angle from the x axis.
const REFERENCE_X_AXIS: &str = "x_axis";
/// The reference choice that measures the angle from the y axis.
const REFERENCE_Y_AXIS: &str = "y_axis";
/// The least distance, in millimetres, beyond the base point at which a crossing ends a line.
const CROSSING_MIN_MM: f64 = 1e-6;
/// The longest perpendicular line, in millimetres.
const LINE_LENGTH_MAX_MM: f64 = 1e6;
/// The perpendicular line length that the parameter defaults to, in millimetres.
const LINE_LENGTH_DEFAULT_MM: f64 = 50.0;
/// The name of the parameter that says whether a polygon is closed.
pub(super) const CLOSED: &str = "closed";
/// The name of the parameter that says where the horizontal distance starts.
pub(super) const HORIZONTAL_FROM: &str = "horizontal_from";
/// The name of the horizontal placement distance parameter, in millimetres.
pub(super) const HORIZONTAL_DISTANCE: &str = "horizontal_distance";
/// The name of the parameter that says where the vertical distance starts.
pub(super) const VERTICAL_FROM: &str = "vertical_from";
/// The name of the vertical placement distance parameter, in millimetres.
pub(super) const VERTICAL_DISTANCE: &str = "vertical_distance";
/// The role choice of a plain internal shape or line.
const ROLE_INTERNAL: &str = "internal";
/// The role choice of a hole.
const ROLE_HOLE: &str = "hole";
/// The most a placement distance may be, in millimetres, in either direction.
const PLACEMENT_LIMIT_MM: f64 = 1e6;
/// The placement distance that parameters default to, in millimetres.
const PLACEMENT_DEFAULT_MM: f64 = 10.0;

/// The optional piece reference parameter; it defaults to no piece, which means the piece that
/// owns the selection's primary object.
fn piece_def() -> ParamDef {
    let ty = ParamType::Ref {
        kinds: vec![PatternKinds::new().piece],
        optional: true,
    };
    def(PIECE, "Piece", ty, Some(Value::Ref(None)))
}

/// The role parameter. It defaults to a plain internal shape when `required` is false.
pub(super) fn role_def(required: bool) -> ParamDef {
    let ty = choice_type(&[ROLE_INTERNAL, ROLE_HOLE]);
    let default = (!required).then(|| Value::Choice(ROLE_INTERNAL.to_owned()));
    def(ROLE, "Role", ty, default)
}

/// The parameter that says whether an internal polygon is closed; it defaults to closed.
pub(super) fn closed_def() -> ParamDef {
    def(CLOSED, "Closed", ParamType::Bool, Some(Value::Bool(true)))
}

/// The four placement parameters: where each distance starts and how many millimetres it is.
fn placement_defs() -> Vec<ParamDef> {
    let range = (-PLACEMENT_LIMIT_MM, PLACEMENT_LIMIT_MM);
    let side = "Which side of the piece the distance is measured from.";
    let distance = "Distance from that side to the shape.";
    let tipped = |def: ParamDef, tip: &str| ParamDef {
        tip: tip.to_owned(),
        ..def
    };
    vec![
        tipped(
            def(
                HORIZONTAL_FROM,
                "X from",
                choice_type(&["left", "centre", "right"]),
                Some(Value::Choice("left".to_owned())),
            ),
            side,
        ),
        tipped(
            number_def(
                HORIZONTAL_DISTANCE,
                "X distance",
                seamwright_doc::Unit::Millimetre,
                range,
                PLACEMENT_DEFAULT_MM,
            ),
            distance,
        ),
        tipped(
            def(
                VERTICAL_FROM,
                "Y from",
                choice_type(&["top", "centre", "bottom"]),
                Some(Value::Choice("top".to_owned())),
            ),
            side,
        ),
        tipped(
            number_def(
                VERTICAL_DISTANCE,
                "Y distance",
                seamwright_doc::Unit::Millimetre,
                range,
                PLACEMENT_DEFAULT_MM,
            ),
            distance,
        ),
    ]
}

/// The schema of a typed shape command: `leading` definitions, then the piece, role, placement
/// and copy definitions.
fn shape_schema(leading: Vec<ParamDef>) -> ParamSchema {
    let mut defs = leading;
    defs.push(piece_def());
    defs.push(role_def(false));
    defs.extend(placement_defs());
    defs.extend(copies_defs());
    ParamSchema::new(defs)
        .expect("the internal shape parameters have distinct names")
        .grouped_as_options()
}

/// The contour role the `role` parameter names.
fn role_of(params: &ParamValues) -> Result<ContourRole, CommandError> {
    ContourRole::parse(choice(params, ROLE)?).ok_or_else(|| missing(ROLE))
}

/// The placement the four placement parameters describe.
fn placement_of(params: &ParamValues) -> Result<Placement, CommandError> {
    let horizontal_from = match choice(params, HORIZONTAL_FROM)? {
        "centre" => HorizontalFrom::Centre,
        "right" => HorizontalFrom::Right,
        _ => HorizontalFrom::Left,
    };
    let vertical_from = match choice(params, VERTICAL_FROM)? {
        "centre" => VerticalFrom::Centre,
        "bottom" => VerticalFrom::Bottom,
        _ => VerticalFrom::Top,
    };
    Ok(Placement {
        horizontal_from,
        horizontal_distance: number(params, HORIZONTAL_DISTANCE)?,
        vertical_from,
        vertical_distance: number(params, VERTICAL_DISTANCE)?,
    })
}

/// Inserts `contours` as new internals of `piece`, checks them inside the edit, and selects them.
fn add_contours(
    context: &mut CommandContext<'_>,
    piece: seamwright_doc::ObjectId,
    contours: &[ContourDesc],
) -> Result<(), CommandError> {
    let created = context.edit_active(|tx| {
        let mut ids = Vec::with_capacity(contours.len());
        for contour in contours {
            ids.push(insert_contour(tx, contour)?);
        }
        let object = tx
            .document()
            .object(piece)
            .ok_or(PatternError::MissingObject(piece))?;
        let mut internals = PieceView::read(object)?.internals;
        internals.extend(ids.iter().copied());
        tx.set(piece, &pn("internals"), Value::RefList(internals))?;
        let geometry = check_pieces(tx.document(), &BTreeSet::from([piece]))?;
        for &contour in &ids {
            check_inside(&geometry, piece, contour)?;
        }
        Ok(ids)
    })?;
    context.set_selection(Selection::from_ids(created));
    Ok(())
}

/// Adds the closed shape `curves`, built at the origin, to the target piece: placed by the
/// placement parameters, then copied `count` times along `angle`.
fn add_shape(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
    curves: Vec<Curve>,
) -> Result<(), CommandError> {
    let piece = target_piece(context, params)?;
    let placement = placement_of(params)?;
    let desc =
        ContourDesc::from_curves(role_of(params)?, true, &curves).map_err(geometry_refused)?;
    let shape = Path::new(curves, true).map_err(geometry_refused)?;
    let geometry = active_geometry(context)?;
    let outline = geometry
        .piece(piece)
        .ok_or(PatternError::NoPiece)?
        .outline
        .path
        .bounds();
    let origin = place_inside(&outline, &shape.bounds(), &placement);
    let offsets = replica_offsets_of(params, &shape)?;
    let contours: Vec<ContourDesc> = offsets
        .into_iter()
        .map(|offset| desc.transformed(&DAffine2::from_translation(origin + offset)))
        .collect();
    add_contours(context, piece, &contours)
}

/// The internal rectangle command.
fn add_internal_rectangle(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let curves = rectangle_curves(DVec2::ZERO, number(params, WIDTH)?, number(params, HEIGHT)?)
        .map_err(geometry_refused)?;
    add_shape(context, params, curves)
}

/// The internal ellipse command.
fn add_internal_ellipse(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let curves = ellipse_curves(DVec2::ZERO, number(params, WIDTH)?, number(params, HEIGHT)?)
        .map_err(geometry_refused)?;
    add_shape(context, params, curves)
}

/// The internal circle command: `size` is a diameter, a radius or a circumference in millimetres.
fn add_internal_circle(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let diameter = circle_diameter(number(params, SIZE)?, choice(params, SIZE_BY)?);
    let curves = ellipse_curves(DVec2::ZERO, diameter, diameter).map_err(geometry_refused)?;
    add_shape(context, params, curves)
}

/// The internal polygon command: the vertices are used as given, with no placement and no copies.
/// An open polygon is an internal line.
fn add_internal_polygon(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let piece = target_piece(context, params)?;
    let contour = polygon_contour(params, role_of(params)?, flag(params, CLOSED)?)?;
    add_contours(context, piece, &[contour])
}

/// The contour the role command works on: the `contour` parameter, else the selection's primary
/// when it is a contour, else the contour that owns the primary.
fn role_target(
    context: &CommandContext<'_>,
    params: &ParamValues,
    geometry: &PatternGeometry,
) -> Result<seamwright_doc::ObjectId, CommandError> {
    if let Some(Value::Ref(Some(contour))) = params.get(&pn(CONTOUR)) {
        return Ok(*contour);
    }
    let primary = context
        .session()
        .active_document()
        .and_then(|open| open.selection().primary())
        .ok_or(PatternError::NothingSelected)?;
    if geometry.contour(primary).is_some() {
        return Ok(primary);
    }
    let owner = geometry.owner(primary).and_then(|owner| owner.contour);
    Ok(owner.ok_or(PatternError::WrongKind {
        object: primary,
        expected: "contour",
    })?)
}

/// The role command: sets `role` on an internal contour. A hole must lie strictly inside the
/// outline and be closed.
fn set_contour_role(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let role = role_of(params)?;
    let geometry = active_geometry(context)?;
    let contour = role_target(context, params, &geometry)?;
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    ensure_unlocked(&geometry, open.editor().document(), &[contour])?;
    let current = geometry
        .contour(contour)
        .ok_or(PatternError::MissingObject(contour))?;
    if current.role == ContourRole::Outline {
        return Err(PatternError::BadValue {
            object: contour,
            param: ROLE,
        }
        .into());
    }
    let piece = geometry
        .owner(contour)
        .ok_or(PatternError::MissingObject(contour))?
        .piece;
    context.edit_active(|tx| {
        tx.set(contour, &pn(ROLE), Value::Choice(role.as_str().to_owned()))?;
        let checked = check_pieces(tx.document(), &BTreeSet::from([piece]))?;
        if role == ContourRole::Hole {
            check_inside(&checked, piece, contour)?;
        }
        Ok(())
    })
}

/// The flag parameter `name` with the default `default`.
fn bool_def(name: &str, label: &str, default: bool) -> ParamDef {
    def(name, label, ParamType::Bool, Some(Value::Bool(default)))
}

/// Every parameter of the perpendicular line command, in the order the command lists them.
pub(super) fn perpendicular_defs() -> Vec<ParamDef> {
    let kinds = PatternKinds::new();
    let source = ParamType::Ref {
        kinds: vec![kinds.point, kinds.segment.clone()],
        optional: true,
    };
    let end_at = ParamType::Ref {
        kinds: vec![kinds.segment],
        optional: true,
    };
    vec![
        def(SOURCE, "Source", source, Some(Value::Ref(None))),
        number_def(ANGLE, "Angle", Unit::Radian, (-TAU, TAU), FRAC_PI_2),
        def(
            REFERENCE,
            "Reference",
            choice_type(&[REFERENCE_LOCAL, REFERENCE_X_AXIS, REFERENCE_Y_AXIS]),
            Some(Value::Choice(REFERENCE_LOCAL.to_owned())),
        ),
        number_def(
            LENGTH,
            "Length",
            Unit::Millimetre,
            (0.01, LINE_LENGTH_MAX_MM),
            LINE_LENGTH_DEFAULT_MM,
        ),
        bool_def(EXTEND_TO_OUTLINE, "Extend to outline", false),
        def(END_AT, "End at", end_at, Some(Value::Ref(None))),
        bool_def(BOTH_SIDES, "Both sides", false),
        bool_def(REVERSE, "Reverse", false),
        bool_def(AT_MIDDLE, "At middle", true),
        number_def(
            DISTANCE,
            "Distance",
            Unit::Millimetre,
            (0.0, LINE_LENGTH_MAX_MM),
            0.0,
        ),
    ]
}

/// Where a perpendicular line starts: the base point and the unit tangent of the source there,
/// both in the pattern plane, and the piece that owns the source.
struct Base {
    /// The base point, in millimetres.
    at: DVec2,
    /// The unit tangent of the source at the base point.
    tangent: DVec2,
    /// The piece the line is added to.
    piece: ObjectId,
}

/// The unit vector along `tangent`, or a refusal naming `source` when the curve has no tangent
/// there.
fn unit_tangent(tangent: Option<DVec2>, source: ObjectId) -> Result<DVec2, PatternError> {
    tangent
        .and_then(DVec2::try_normalize)
        .ok_or(PatternError::BadValue {
            object: source,
            param: SOURCE,
        })
}

/// The base point of a perpendicular line from the segment `source`: its middle, or the distance
/// from its start, both measured along the segment.
fn segment_base(
    geometry: &PatternGeometry,
    params: &ParamValues,
    source: ObjectId,
    contour: ObjectId,
    piece: ObjectId,
) -> Result<Base, CommandError> {
    let edge = geometry
        .edge(source)
        .ok_or(PatternError::MissingObject(source))?;
    let whole = geometry
        .contour(contour)
        .ok_or(PatternError::MissingObject(contour))?;
    let curves = whole.path.curves()[edge.curves.clone()].to_vec();
    let path = Path::new(curves, false).map_err(geometry_refused)?;
    let along = if flag(params, AT_MIDDLE)? {
        path.length() / 2.0
    } else {
        number(params, DISTANCE)?
    };
    if along > path.length() {
        return Err(PatternError::OutOfRange { what: "length" }.into());
    }
    let at = path.point_at_length(along).map_err(geometry_refused)?;
    Ok(Base {
        at: at.point,
        tangent: unit_tangent(Some(at.tangent), source)?,
        piece,
    })
}

/// The base point of a perpendicular line from the point `source`. The tangent of a vertex is the
/// start tangent of the segment that leaves it, or the end tangent of the segment that reaches
/// it when none leaves; the tangent of a via point is that of the curve through it.
fn point_base(
    geometry: &PatternGeometry,
    source: ObjectId,
    at: DVec2,
    owner: seamwright_doc::pattern::Owner,
) -> Result<Base, CommandError> {
    let contour = owner
        .contour
        .and_then(|contour| geometry.contour(contour))
        .ok_or(PatternError::NoPiece)?;
    let curves = contour.path.curves();
    let tangent = if let Some(segment) = owner.segment {
        let edge = geometry
            .edge(segment)
            .ok_or(PatternError::MissingObject(segment))?;
        let nearest = curves[edge.curves.clone()]
            .iter()
            .map(|curve| (curve, curve.closest(at)))
            .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance));
        nearest.and_then(|(curve, near)| curve.tangent(near.t))
    } else if let Some(edge) = contour.edges.iter().find(|edge| edge.start == source) {
        curves[edge.curves.start].tangent(0.0)
    } else {
        let edge = contour.edges.iter().find(|edge| edge.end == source);
        edge.and_then(|edge| curves[edge.curves.end - 1].tangent(1.0))
    };
    Ok(Base {
        at,
        tangent: unit_tangent(tangent, source)?,
        piece: owner.piece,
    })
}

/// The first crossing of the ray from `base` along `direction` with `target` that lies more than
/// `CROSSING_MIN_MM` from `base`, in millimetres.
fn first_crossing(base: DVec2, direction: DVec2, target: &Path) -> Result<DVec2, CommandError> {
    let bounds = target.bounds();
    let corners = [
        bounds.min,
        bounds.max,
        DVec2::new(bounds.min.x, bounds.max.y),
        DVec2::new(bounds.max.x, bounds.min.y),
    ];
    let reach = corners
        .iter()
        .map(|corner| corner.distance(base))
        .fold(0.0, f64::max)
        + 1.0;
    let line = LineSeg::new(base, base + direction * reach).map_err(geometry_refused)?;
    let ray = Path::new(vec![Curve::Line(line)], false).map_err(geometry_refused)?;
    ray.intersections(target)
        .into_iter()
        .map(|crossing| (crossing.point - base).dot(direction))
        .filter(|along| *along > CROSSING_MIN_MM)
        .min_by(f64::total_cmp)
        .map(|along| base + direction * along)
        .ok_or_else(|| PatternError::NoIntersection.into())
}

/// The source of a perpendicular line: the `source` parameter, else the selection's primary.
fn perpendicular_source(
    context: &CommandContext<'_>,
    params: &ParamValues,
) -> Result<ObjectId, CommandError> {
    if let Some(Value::Ref(Some(source))) = params.get(&pn(SOURCE)) {
        return Ok(*source);
    }
    let primary = context
        .session()
        .active_document()
        .and_then(|open| open.selection().primary());
    Ok(primary.ok_or(PatternError::NothingSelected)?)
}

/// The path the free ends of a perpendicular line stop at: the curves of the `end_at` segment,
/// else the piece outline when `extend_to_outline` is set, else none.
fn stop_path(
    geometry: &PatternGeometry,
    params: &ParamValues,
    base: &Base,
) -> Result<Option<Path>, CommandError> {
    if let Some(Value::Ref(Some(end_at))) = params.get(&pn(END_AT)) {
        let wrong = PatternError::BadValue {
            object: *end_at,
            param: END_AT,
        };
        let owner = geometry.owner(*end_at).ok_or(wrong.clone())?;
        let edge = geometry.edge(*end_at).ok_or(wrong.clone())?;
        let contour = owner
            .contour
            .and_then(|contour| geometry.contour(contour))
            .filter(|_| owner.piece == base.piece)
            .ok_or(wrong)?;
        let curves = contour.path.curves()[edge.curves.clone()].to_vec();
        return Ok(Some(Path::new(curves, false).map_err(geometry_refused)?));
    }
    if flag(params, EXTEND_TO_OUTLINE)? {
        let piece = geometry
            .piece(base.piece)
            .ok_or(PatternError::MissingObject(base.piece))?;
        return Ok(Some(piece.outline.path.clone()));
    }
    Ok(None)
}

/// The perpendicular line command: adds an open internal line of two nodes, starting at the base
/// point of a point or a segment and running along the source's tangent (or an axis) turned by
/// `angle`.
fn add_perpendicular_line(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let source = perpendicular_source(context, params)?;
    let geometry = active_geometry(context)?;
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    ensure_unlocked(&geometry, open.editor().document(), &[source])?;
    let owner = geometry.owner(source).ok_or(PatternError::NoPiece)?;
    let base = if let Some(contour) = owner.contour.filter(|_| geometry.edge(source).is_some()) {
        segment_base(&geometry, params, source, contour, owner.piece)?
    } else if let Some(at) = geometry.point(source) {
        point_base(&geometry, source, at, owner)?
    } else {
        return Err(PatternError::WrongKind {
            object: source,
            expected: "point or segment",
        }
        .into());
    };
    let turn = DVec2::from_angle(number(params, ANGLE)?);
    let mut direction = match choice(params, REFERENCE)? {
        REFERENCE_X_AXIS => turn.rotate(DVec2::X),
        REFERENCE_Y_AXIS => turn.rotate(DVec2::Y),
        _ => turn.rotate(base.tangent),
    };
    if flag(params, REVERSE)? {
        direction = -direction;
    }
    let length = number(params, LENGTH)?;
    let stop = stop_path(&geometry, params, &base)?;
    let end_along = |way: DVec2| match &stop {
        Some(path) => first_crossing(base.at, way, path),
        None => Ok(base.at + way * length),
    };
    let end = end_along(direction)?;
    let start = if flag(params, BOTH_SIDES)? {
        end_along(-direction)?
    } else {
        base.at
    };
    let node = |at: DVec2| NodeDesc {
        at,
        smooth: false,
        edge: EdgeDesc::Line,
    };
    let line = ContourDesc {
        role: ContourRole::Internal,
        closed: false,
        nodes: vec![node(start), node(end)],
    };
    add_contours(context, base.piece, &[line])
}

/// Registers the four internal shape commands, the role command and the perpendicular line command.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_INTERNAL_RECTANGLE),
            "Add Internal Rectangle…",
            add_internal_rectangle,
        )
        .with_params(width_height_linked(shape_schema(vec![
            size_def(WIDTH, "Width"),
            size_def(HEIGHT, "Height"),
        ]))),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_INTERNAL_ELLIPSE),
            "Add Internal Ellipse…",
            add_internal_ellipse,
        )
        .with_params(width_height_linked(shape_schema(vec![
            size_def(WIDTH, "Width"),
            size_def(HEIGHT, "Height"),
        ]))),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_INTERNAL_CIRCLE),
            "Add Internal Circle…",
            add_internal_circle,
        )
        .with_params(shape_schema(vec![size_by_def(), size_def(SIZE, "Size")])),
    )?;
    let kinds = choice_type(&[KIND_CORNER, KIND_CURVE, KIND_BEZIER]);
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_INTERNAL_POLYGON),
            "Add Internal Polygon…",
            add_internal_polygon,
        )
        .with_params(
            ParamSchema::new(vec![
                list_def(VERTICES, "Vertices", ParamType::Point, 2, 10_000),
                list_def(KINDS, "Kinds", kinds, 0, 10_000),
                list_def(HANDLES, "Handles", ParamType::Point, 0, 10_000),
                mirror_def(),
                closed_def(),
                piece_def(),
                role_def(false),
            ])
            .expect("the internal polygon parameters have distinct names")
            .grouped_as_options(),
        ),
    )?;
    let contour = def(
        CONTOUR,
        "Contour",
        ParamType::Ref {
            kinds: vec![PatternKinds::new().contour],
            optional: true,
        },
        Some(Value::Ref(None)),
    );
    registrar.command(
        CommandDef::new(
            id(CMD_SET_CONTOUR_ROLE),
            "Make Hole or Shape…",
            set_contour_role,
        )
        .with_params(
            ParamSchema::new(vec![contour, role_def(true)])
                .expect("the role parameters have distinct names")
                .grouped_as_options(),
        ),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_PERPENDICULAR_LINE),
            "Add Perpendicular Line…",
            add_perpendicular_line,
        )
        .with_params(
            ParamSchema::new(perpendicular_defs())
                .expect("the perpendicular line parameters have distinct names")
                .grouped_as_options(),
        ),
    )
}
