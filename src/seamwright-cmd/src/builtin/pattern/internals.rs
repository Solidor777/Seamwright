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

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{
    ContourRole, PatternError, PatternGeometry, PatternKinds, PieceView,
};
use seamwright_doc::{ParamDef, ParamSchema, ParamType, ParamValues, Value};
use seamwright_geom::{Curve, Path};

use crate::builtin::pattern::create::{
    ANGLE, COUNT, HANDLES, HEIGHT, INTERVAL, KIND_BEZIER, KIND_CORNER, KIND_CURVE, KINDS, SIZE,
    SIZE_BY, VERTICES, WIDTH, choice, choice_type, circle_diameter, copies_defs, def,
    ellipse_curves, flag, geometry_refused, id, list_def, mirror_def, missing, number, number_def,
    pn, polygon_contour, rectangle_curves, size_by_def, size_def, width_height_linked,
};
use crate::builtin::pattern::ops::{
    ContourDesc, HorizontalFrom, Placement, VerticalFrom, check_inside, check_pieces,
    ensure_unlocked, extent_along, insert_contour, place_inside, replica_offsets, target_piece,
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

/// The name of the parameter that names the piece to add to.
const PIECE: &str = "piece";
/// The name of the parameter that names the contour whose role changes.
const CONTOUR: &str = "contour";
/// The name of the contour role parameter.
const ROLE: &str = "role";
/// The name of the parameter that says whether a polygon is closed.
const CLOSED: &str = "closed";
/// The name of the parameter that says where the horizontal distance starts.
const HORIZONTAL_FROM: &str = "horizontal_from";
/// The name of the horizontal placement distance parameter, in millimetres.
const HORIZONTAL_DISTANCE: &str = "horizontal_distance";
/// The name of the parameter that says where the vertical distance starts.
const VERTICAL_FROM: &str = "vertical_from";
/// The name of the vertical placement distance parameter, in millimetres.
const VERTICAL_DISTANCE: &str = "vertical_distance";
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
fn role_def(required: bool) -> ParamDef {
    let ty = choice_type(&[ROLE_INTERNAL, ROLE_HOLE]);
    let default = (!required).then(|| Value::Choice(ROLE_INTERNAL.to_owned()));
    def(ROLE, "Role", ty, default)
}

/// The four placement parameters: where each distance starts and how many millimetres it is.
fn placement_defs() -> Vec<ParamDef> {
    let range = (-PLACEMENT_LIMIT_MM, PLACEMENT_LIMIT_MM);
    vec![
        def(
            HORIZONTAL_FROM,
            "Horizontal from",
            choice_type(&["left", "centre", "right"]),
            Some(Value::Choice("left".to_owned())),
        ),
        number_def(
            HORIZONTAL_DISTANCE,
            "Horizontal distance",
            seamwright_doc::Unit::Millimetre,
            range,
            PLACEMENT_DEFAULT_MM,
        ),
        def(
            VERTICAL_FROM,
            "Vertical from",
            choice_type(&["top", "centre", "bottom"]),
            Some(Value::Choice("top".to_owned())),
        ),
        number_def(
            VERTICAL_DISTANCE,
            "Vertical distance",
            seamwright_doc::Unit::Millimetre,
            range,
            PLACEMENT_DEFAULT_MM,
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
    ParamSchema::new(defs).expect("the internal shape parameters have distinct names")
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

/// The geometry of the active document.
fn active_geometry(context: &CommandContext<'_>) -> Result<PatternGeometry, CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    Ok(PatternGeometry::build(open.editor().document()))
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
    let count = match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => usize::try_from(*count).map_err(|_| missing(COUNT))?,
        _ => return Err(missing(COUNT)),
    };
    let interval = number(params, INTERVAL)?;
    let angle = number(params, ANGLE)?;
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
    let offsets = replica_offsets(extent_along(&shape, angle), count, interval, angle);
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

/// Registers the four internal shape commands and the role command.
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
    let closed = def(CLOSED, "Closed", ParamType::Bool, Some(Value::Bool(true)));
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
                closed,
                piece_def(),
                role_def(false),
            ])
            .expect("the internal polygon parameters have distinct names"),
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
                .expect("the role parameters have distinct names"),
        ),
    )
}
