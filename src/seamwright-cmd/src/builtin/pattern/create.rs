// SPDX-License-Identifier: GPL-3.0-only
//! The commands that create a rectangle, ellipse or circle piece, with optional copies.
//!
//! Copies are spaced along a direction by the piece's exact width along it plus an interval, so
//! neighbours never overlap and are `interval` millimetres apart. Every created piece is selected,
//! the last one primary, and one run is one undo step.

use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{ContourRole, PatternError};
use seamwright_doc::{
    ChoiceOption, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, Unit, Value,
};
use seamwright_geom::{Curve, GeomError, LineSeg, Path, ellipse};

use crate::builtin::pattern::ops::{
    ContourDesc, PieceDesc, check_pieces, extent_along, insert_piece, replica_offsets,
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

/// The name of the width parameter, in millimetres.
const WIDTH: &str = "width";
/// The name of the height parameter, in millimetres.
const HEIGHT: &str = "height";
/// The name of the lower-left corner parameter of a rectangle.
const CORNER: &str = "corner";
/// The name of the centre parameter of an ellipse or circle.
const CENTRE: &str = "centre";
/// The name of the parameter that says which circle measure `size` is.
const SIZE_BY: &str = "size_by";
/// The name of the circle size parameter, in millimetres.
const SIZE: &str = "size";
/// The name of the number-of-copies parameter.
const COUNT: &str = "count";
/// The name of the gap-between-copies parameter, in millimetres.
const INTERVAL: &str = "interval";
/// The name of the replication direction parameter, in radians.
const ANGLE: &str = "angle";
/// The name of the piece name parameter.
const NAME: &str = "name";
/// The size choice that measures a circle across.
const DIAMETER: &str = "diameter";
/// The size choice that measures a circle from its centre.
const RADIUS: &str = "radius";
/// The size choice that measures a circle around.
const CIRCUMFERENCE: &str = "circumference";

/// The parameter name `text`, one of the constants of this module.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The command id `text`, one of the constants of this module.
fn id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the id constants of this module are qualified names")
}

/// A parameter definition named `name` with the label `label`.
fn def(name: &str, label: &str, ty: ParamType, default: Option<Value>) -> ParamDef {
    ParamDef {
        name: pn(name),
        label: label.to_owned(),
        ty,
        default,
    }
}

/// A required size in millimetres from 0.01 to 1e6.
fn size_def(name: &str, label: &str) -> ParamDef {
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

/// The four parameters every creation command ends with: copies, gap, direction and name.
fn replication_defs() -> Vec<ParamDef> {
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
        def(
            NAME,
            "Name",
            ParamType::Text {
                multiline: false,
                max_chars: 64,
            },
            Some(Value::Text(String::new())),
        ),
    ]
}

/// The schema of a creation command: `leading` definitions, then the replication ones.
fn schema(leading: Vec<ParamDef>) -> ParamSchema {
    let mut defs = leading;
    defs.extend(replication_defs());
    ParamSchema::new(defs).expect("the creation parameters have distinct names")
}

/// The value of the required number parameter `name`.
fn number(params: &ParamValues, name: &str) -> Result<f64, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Number { value, .. }) => Ok(*value),
        _ => Err(missing(name)),
    }
}

/// The value of the required point parameter `name`.
fn point(params: &ParamValues, name: &str) -> Result<DVec2, CommandError> {
    match params.get(&pn(name)) {
        Some(Value::Point(point)) => Ok(*point),
        _ => Err(missing(name)),
    }
}

/// The error for a run that lacks the parameter `name` in the form its schema gives it.
fn missing(name: &str) -> CommandError {
    CommandError::Params(seamwright_doc::SchemaError::MissingParam { name: pn(name) })
}

/// The refusal for a shape the geometry crate rejects despite a size inside the schema range.
fn geometry_refused(error: GeomError) -> CommandError {
    tracing::warn!(?error, "the geometry crate refused a creation shape");
    PatternError::OutOfRange { what: "size" }.into()
}

/// The closed outline of the shape in `outline`, replicated and inserted as pieces.
///
/// The copy count, interval, direction and name come from `params`. The pieces are checked inside
/// the edit, so a refusal records no undo step, and they become the selection.
fn create_pieces(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
    outline: Vec<Curve>,
) -> Result<(), CommandError> {
    let count = match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => usize::try_from(*count).map_err(|_| missing(COUNT))?,
        _ => return Err(missing(COUNT)),
    };
    let interval = number(params, INTERVAL)?;
    let angle = number(params, ANGLE)?;
    let Some(Value::Text(name)) = params.get(&pn(NAME)) else {
        return Err(missing(NAME));
    };
    let desc =
        ContourDesc::from_curves(ContourRole::Outline, true, &outline).map_err(geometry_refused)?;
    let path = Path::new(outline, true).map_err(geometry_refused)?;
    let offsets = replica_offsets(extent_along(&path, angle), count, interval, angle);
    let created = context.edit_active(|tx| {
        let mut ids = Vec::with_capacity(offsets.len());
        for offset in offsets {
            let piece = PieceDesc {
                name: name.clone(),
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
fn rectangle_curves(corner: DVec2, width: f64, height: f64) -> Result<Vec<Curve>, GeomError> {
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
fn ellipse_curves(centre: DVec2, width: f64, height: f64) -> Result<Vec<Curve>, GeomError> {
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

/// The circle command: `size` is a diameter, a radius or a circumference in millimetres.
fn create_circle(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let size = number(params, SIZE)?;
    let Some(Value::Choice(by)) = params.get(&pn(SIZE_BY)) else {
        return Err(missing(SIZE_BY));
    };
    let diameter = match by.as_str() {
        DIAMETER => size,
        RADIUS => 2.0 * size,
        _ => size / PI,
    };
    let curves =
        ellipse_curves(point(params, CENTRE)?, diameter, diameter).map_err(geometry_refused)?;
    create_pieces(context, params, curves)
}

/// A choice option with the id `id`, labelled with the id's first letter capitalised.
fn option(id: &str) -> ChoiceOption {
    let mut chars = id.chars();
    let label = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    ChoiceOption {
        id: id.to_owned(),
        label,
    }
}

/// Registers the three creation commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    registrar.command(
        CommandDef::new(
            id(CMD_CREATE_RECTANGLE),
            "New Rectangle Piece…",
            create_rectangle,
        )
        .with_params(schema(vec![
            size_def(WIDTH, "Width"),
            size_def(HEIGHT, "Height"),
            point_def(CORNER, "Corner"),
        ])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_CREATE_ELLIPSE), "New Ellipse Piece…", create_ellipse).with_params(
            schema(vec![
                size_def(WIDTH, "Width"),
                size_def(HEIGHT, "Height"),
                point_def(CENTRE, "Centre"),
            ]),
        ),
    )?;
    let size_by = def(
        SIZE_BY,
        "Size by",
        ParamType::Choice {
            options: vec![option(DIAMETER), option(RADIUS), option(CIRCUMFERENCE)],
        },
        Some(Value::Choice(DIAMETER.to_owned())),
    );
    registrar.command(
        CommandDef::new(id(CMD_CREATE_CIRCLE), "New Circle Piece…", create_circle).with_params(
            schema(vec![
                size_by,
                size_def(SIZE, "Size"),
                point_def(CENTRE, "Centre"),
            ]),
        ),
    )
}
