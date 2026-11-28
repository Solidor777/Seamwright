// SPDX-License-Identifier: GPL-3.0-only
//! The commands that move, rotate, scale and flip pattern objects.
//!
//! Every command resolves its objects to a set of point ids first (see
//! [`ops::resolve_points`](super::ops::resolve_points)), so an object that owns another selected
//! object moves each point once. A run refuses the whole selection when one object is locked, and
//! ends with [`ops::check_pieces`](super::ops::check_pieces) on every piece it touched.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{GuideView, PatternError, PatternGeometry, PatternKinds};
use seamwright_doc::{
    Document, ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Unit, Value,
};
use seamwright_geom::{reflection_across, rotation_about, scale_about};

use super::create::{choice, choice_type, def, id, number, pn, point};
use super::ops::{
    check_pieces, ensure_unlocked, objects_bounds, resolve_points, targets, transform_points,
};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError};

#[cfg(test)]
mod tests;

/// The id of the command that translates objects.
pub const CMD_MOVE: &str = "pattern.move";
/// The id of the command that rotates objects about a pivot.
pub const CMD_ROTATE: &str = "pattern.rotate";
/// The id of the command that scales objects about a pivot.
pub const CMD_SCALE: &str = "pattern.scale";
/// The id of the command that mirrors objects across a line through a pivot.
pub const CMD_FLIP: &str = "pattern.flip";

/// The name of the parameter that lists the objects to transform.
const OBJECTS: &str = "objects";
/// The name of the translation parameter, in millimetres.
const DELTA: &str = "delta";
/// The name of the rotation angle parameter, in radians.
const ANGLE: &str = "angle";
/// The name of the horizontal scale factor parameter.
const X: &str = "x";
/// The name of the vertical scale factor parameter.
const Y: &str = "y";
/// The name of the mirror axis parameter.
const AXIS: &str = "axis";
/// The name of the parameter that says where the pivot comes from.
const PIVOT_MODE: &str = "pivot_mode";
/// The name of the pivot position parameter, in millimetres.
const PIVOT: &str = "pivot";

/// The pivot mode that uses the centre of the bounds of the objects.
const CENTRE: &str = "centre";
/// The pivot mode that uses the `pivot` parameter.
const POINT: &str = "point";
/// The axis option that mirrors x across the vertical line through the pivot.
const HORIZONTAL: &str = "horizontal";
/// The axis option that mirrors y across the horizontal line through the pivot.
const VERTICAL: &str = "vertical";

/// The smallest scale factor a run accepts.
const MIN_SCALE: f64 = 0.001;
/// The largest scale factor a run accepts.
const MAX_SCALE: f64 = 1000.0;
/// The turn, in radians, a rotation run accepts in either direction: one full turn.
const MAX_TURN: f64 = 2.0 * PI;

/// What a transform does to the angle of a guide, whose line direction is an undirected angle in
/// radians.
#[derive(Debug, Clone, Copy)]
enum GuideTurn {
    /// The angle stays (translation and scaling).
    Keep,
    /// The angle grows by this many radians (rotation).
    Add(f64),
    /// The angle is mirrored across a line with this direction angle in radians (a flip): the
    /// mirror image of direction `a` is `2 * axis - a`.
    Mirror(f64),
}

/// A transform of the pattern plane and what it does to guide angles.
#[derive(Debug, Clone, Copy)]
struct Transform {
    /// The map applied to every point, in millimetres.
    affine: DAffine2,
    /// The change of a guide's angle.
    turn: GuideTurn,
}

/// `angle` in radians brought into the range `[0, PI)` of a guide angle.
fn normalised(angle: f64) -> f64 {
    let wrapped = angle.rem_euclid(PI);
    if wrapped >= PI { 0.0 } else { wrapped }
}

/// The pivot of a run: the `pivot` parameter in point mode, else the centre of the bounds of
/// `objects`.
fn pivot_of(
    params: &ParamValues,
    geometry: &PatternGeometry,
    objects: &[ObjectId],
) -> Result<DVec2, CommandError> {
    if choice(params, PIVOT_MODE)? == POINT {
        return point(params, PIVOT);
    }
    objects_bounds(geometry, objects)
        .map(|bounds| bounds.centre())
        .ok_or_else(|| PatternError::NothingSelected.into())
}

/// The document and geometry of the active document.
fn active(cx: &CommandContext<'_>) -> Result<(Document, PatternGeometry), CommandError> {
    let open = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let document = open.editor().document().clone();
    let geometry = PatternGeometry::build(&document);
    Ok((document, geometry))
}

/// Applies the transform that `make` builds from the run's parameters, the geometry, the targets
/// and the pivot, to every target as one recorded edit.
fn run_transform(
    cx: &mut CommandContext<'_>,
    params: &ParamValues,
    make: impl FnOnce(&ParamValues, &PatternGeometry, &[ObjectId]) -> Result<Transform, CommandError>,
) -> Result<(), CommandError> {
    let objects = targets(cx, params, OBJECTS)?;
    let (document, geometry) = active(cx)?;
    ensure_unlocked(&geometry, &document, &objects)?;
    let transform = make(params, &geometry, &objects)?;
    let points = resolve_points(&geometry, &objects);
    let guides: Vec<GuideView> = geometry
        .guides()
        .iter()
        .filter(|guide| objects.contains(&guide.id))
        .cloned()
        .collect();
    let mut touched: BTreeSet<ObjectId> = points
        .iter()
        .filter_map(|&point| geometry.owner(point).map(|owner| owner.piece))
        .collect();
    touched.extend(
        objects
            .iter()
            .filter(|&&object| geometry.piece(object).is_some()),
    );
    cx.edit_active(|tx| {
        transform_points(tx, &geometry, &points, &transform.affine)?;
        let origin = pn("origin");
        let angle = pn(ANGLE);
        for guide in &guides {
            let at = transform.affine.transform_point2(guide.origin);
            let turned = match transform.turn {
                GuideTurn::Keep => guide.angle,
                GuideTurn::Add(by) => guide.angle + by,
                GuideTurn::Mirror(axis) => 2.0 * axis - guide.angle,
            };
            tx.set(guide.id, &origin, Value::Point(at))?;
            tx.set(guide.id, &angle, Value::rad(normalised(turned)))?;
        }
        check_pieces(tx.document(), &touched)?;
        Ok(())
    })
}

/// Translates the targets by `delta`.
fn run_move(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let delta = point(params, DELTA)?;
    run_transform(cx, params, |_, _, _| {
        Ok(Transform {
            affine: DAffine2::from_translation(delta),
            turn: GuideTurn::Keep,
        })
    })
}

/// Rotates the targets by `angle` radians about the pivot.
fn run_rotate(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let angle = number(params, ANGLE)?;
    run_transform(cx, params, |params, geometry, objects| {
        let pivot = pivot_of(params, geometry, objects)?;
        Ok(Transform {
            affine: rotation_about(pivot, angle),
            turn: GuideTurn::Add(angle),
        })
    })
}

/// Scales the targets by `x` and `y` about the pivot.
fn run_scale(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let (sx, sy) = (number(params, X)?, number(params, Y)?);
    run_transform(cx, params, |params, geometry, objects| {
        let pivot = pivot_of(params, geometry, objects)?;
        Ok(Transform {
            affine: scale_about(pivot, sx, sy),
            turn: GuideTurn::Keep,
        })
    })
}

/// Mirrors the targets across the line through the pivot that `axis` names.
fn run_flip(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let axis = choice(params, AXIS)?.to_owned();
    run_transform(cx, params, |params, geometry, objects| {
        let pivot = pivot_of(params, geometry, objects)?;
        let (direction, mirror) = if axis == HORIZONTAL {
            (DVec2::Y, PI / 2.0)
        } else {
            (DVec2::X, 0.0)
        };
        let affine = reflection_across(pivot, direction)
            .map_err(|_| PatternError::OutOfRange { what: "axis" })?;
        Ok(Transform {
            affine,
            turn: GuideTurn::Mirror(mirror),
        })
    })
}

/// The `objects` parameter: any pattern object, empty meaning the selection.
fn objects_def() -> ParamDef {
    let kinds = PatternKinds::new();
    let ty = ParamType::RefList {
        kinds: vec![
            kinds.point,
            kinds.segment,
            kinds.contour,
            kinds.piece,
            kinds.guide,
        ],
    };
    def(OBJECTS, "Objects", ty, Some(Value::RefList(Vec::new())))
}

/// The `pivot_mode` and `pivot` parameters.
fn pivot_defs() -> [ParamDef; 2] {
    [
        def(
            PIVOT_MODE,
            "Pivot mode",
            choice_type(&[CENTRE, POINT]),
            Some(Value::Choice(CENTRE.to_owned())),
        ),
        def(
            PIVOT,
            "Pivot",
            ParamType::Point,
            Some(Value::Point(DVec2::ZERO)),
        ),
    ]
}

/// A schema of `objects`, then `own`, then the pivot parameters when `pivoted`.
fn schema(own: Vec<ParamDef>, pivoted: bool) -> ParamSchema {
    let mut defs = vec![objects_def()];
    defs.extend(own);
    if pivoted {
        defs.extend(pivot_defs());
    }
    ParamSchema::new(defs).expect("the parameter names of a transform command are distinct")
}

/// Registers the four transform commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let delta = def(DELTA, "Delta", ParamType::Point, None);
    registrar.command(
        CommandDef::new(id(CMD_MOVE), "Move…", run_move).with_params(schema(vec![delta], false)),
    )?;
    let angle = number_def_required(ANGLE, "Angle", Unit::Radian, (-MAX_TURN, MAX_TURN));
    registrar.command(
        CommandDef::new(id(CMD_ROTATE), "Rotate…", run_rotate)
            .with_params(schema(vec![angle], true)),
    )?;
    let factors = vec![
        number_def_required(X, "X", Unit::Dimensionless, (MIN_SCALE, MAX_SCALE)),
        number_def_required(Y, "Y", Unit::Dimensionless, (MIN_SCALE, MAX_SCALE)),
    ];
    registrar.command(
        CommandDef::new(id(CMD_SCALE), "Scale…", run_scale).with_params(schema(factors, true)),
    )?;
    let axis = def(AXIS, "Axis", choice_type(&[HORIZONTAL, VERTICAL]), None);
    registrar.command(
        CommandDef::new(id(CMD_FLIP), "Flip…", run_flip).with_params(schema(vec![axis], true)),
    )
}

/// A required number parameter in `unit` from `range.0` to `range.1`.
fn number_def_required(name: &str, label: &str, unit: Unit, range: (f64, f64)) -> ParamDef {
    def(
        name,
        label,
        ParamType::Number {
            unit,
            min: range.0,
            max: range.1,
        },
        None,
    )
}
