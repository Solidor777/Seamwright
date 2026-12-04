// SPDX-License-Identifier: GPL-3.0-only
//! The commands that add, move, flip, offset and delete guides.
//!
//! A guide is an infinite line through `origin` (millimetres) with a direction `angle`
//! (radians, in `[0, PI)`). Its left normal is the direction turned a quarter turn
//! counter-clockwise, `(-sin angle, cos angle)`; a move or an offset runs along it. A command
//! that changes a guide refuses a locked guide with `PatternError::Locked` and changes nothing.
//! Guides own no points and belong to no piece, so no command here validates a piece.

use std::f64::consts::{FRAC_PI_2, PI};

use glam::DVec2;
use seamwright_doc::pattern::{GuideView, PatternError, PatternGeometry, PatternKinds};
use seamwright_doc::{
    Document, ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Transaction, Unit, Value,
};
use seamwright_geom::LENGTH_TOLERANCE;

use super::create::{COUNT, INTERVAL, def, id, number, number_def, pn, point};
use super::ops::{active_geometry, ensure_unlocked};
use super::points::{ref_def, segment_arg, segment_def};
use super::transform::{active, normalised};
use crate::{CommandContext, CommandDef, CommandError, Registrar, RegistryError, Selection};

#[cfg(test)]
mod tests;

/// The id of the command that adds a guide through a point.
pub const CMD_ADD_GUIDE: &str = "pattern.add_guide";
/// The id of the command that adds a guide along a segment.
pub const CMD_ADD_GUIDE_ALONG_SEGMENT: &str = "pattern.add_guide_along_segment";
/// The id of the command that adds a guide through two points.
pub const CMD_ADD_GUIDE_THROUGH_POINTS: &str = "pattern.add_guide_through_points";
/// The id of the command that moves a guide across its direction.
pub const CMD_MOVE_GUIDE: &str = "pattern.move_guide";
/// The id of the command that turns a guide a quarter turn about its origin.
pub const CMD_FLIP_GUIDE: &str = "pattern.flip_guide";
/// The id of the command that adds parallel copies of a guide.
pub const CMD_OFFSET_GUIDES: &str = "pattern.offset_guides";
/// The id of the command that deletes every unlocked guide.
pub const CMD_DELETE_ALL_GUIDES: &str = "pattern.delete_all_guides";

/// The name of the guide parameter.
const GUIDE: &str = "guide";
/// The name of the origin parameter, in millimetres.
const ORIGIN: &str = "origin";
/// The name of the angle parameter, in radians.
const ANGLE: &str = "angle";
/// The name of the segment parameter.
const SEGMENT: &str = "segment";
/// The name of the first point parameter.
const FIRST: &str = "first";
/// The name of the second point parameter.
const SECOND: &str = "second";
/// The name of the move distance parameter, in millimetres.
const DISTANCE: &str = "distance";

/// The largest distance or interval a parameter may hold in either direction, in millimetres.
const LENGTH_LIMIT_MM: f64 = 1e6;
/// The most guides one offset run adds.
const MAX_COPIES: i64 = 1000;

/// The ids of the objects selected in the active document, oldest first.
fn selected(cx: &CommandContext<'_>) -> Vec<ObjectId> {
    cx.session()
        .active_document()
        .map(|open| open.selection().ids().to_vec())
        .unwrap_or_default()
}

/// The guide a command works on: the parameter `guide` when it names one, else the selection's
/// primary guide (the last selected guide), else `NothingSelected`.
fn guide_arg(
    cx: &CommandContext<'_>,
    geometry: &PatternGeometry,
    params: &ParamValues,
) -> Result<GuideView, CommandError> {
    let find = |id: ObjectId| geometry.guides().iter().find(|guide| guide.id == id);
    if let Some(Value::Ref(Some(listed))) = params.get(&pn(GUIDE)) {
        return find(*listed).cloned().ok_or_else(|| {
            PatternError::WrongKind {
                object: *listed,
                expected: "guide",
            }
            .into()
        });
    }
    selected(cx)
        .into_iter()
        .rev()
        .find_map(|candidate| find(candidate).cloned())
        .ok_or_else(|| PatternError::NothingSelected.into())
}

/// The guide a command changes, after the lock check.
fn unlocked_guide(
    cx: &CommandContext<'_>,
    params: &ParamValues,
) -> Result<GuideView, CommandError> {
    let (document, geometry) = active(cx)?;
    let guide = guide_arg(cx, &geometry, params)?;
    check_unlocked(&geometry, &document, guide.id)?;
    Ok(guide)
}

/// Refuses with `Locked` when `guide` is locked.
fn check_unlocked(
    geometry: &PatternGeometry,
    document: &Document,
    guide: ObjectId,
) -> Result<(), CommandError> {
    ensure_unlocked(geometry, document, &[guide]).map_err(CommandError::from)
}

/// The left normal of a guide with direction `angle` radians, a unit vector.
fn left_normal(angle: f64) -> DVec2 {
    DVec2::new(-angle.sin(), angle.cos())
}

/// The direction angle in radians, in `[0, PI)`, of the line from `from` to `to`. Two
/// positions within `LENGTH_TOLERANCE` millimetres of each other give `OutOfRange` for `what`.
fn angle_between(from: DVec2, to: DVec2, what: &'static str) -> Result<f64, CommandError> {
    let direction = to - from;
    if direction.length() <= LENGTH_TOLERANCE {
        return Err(PatternError::OutOfRange { what }.into());
    }
    Ok(normalised(direction.y.atan2(direction.x)))
}

/// Inserts a guide through `origin` at `angle` radians.
fn insert_guide(
    tx: &mut Transaction<'_>,
    origin: DVec2,
    angle: f64,
) -> Result<ObjectId, CommandError> {
    let values = ParamValues::from([
        (pn(ORIGIN), Value::Point(origin)),
        (pn(ANGLE), Value::rad(angle)),
    ]);
    Ok(tx.insert(&PatternKinds::new().guide, values)?)
}

/// Adds one guide and selects it.
fn add_one(cx: &mut CommandContext<'_>, origin: DVec2, angle: f64) -> Result<(), CommandError> {
    let created = cx.edit_active(|tx| insert_guide(tx, origin, angle))?;
    cx.set_selection(Selection::from_ids([created]));
    Ok(())
}

/// Adds a guide through `origin` at `angle`.
fn add_guide(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let origin = point(params, ORIGIN)?;
    let angle = normalised(number(params, ANGLE)?);
    add_one(cx, origin, angle)
}

/// Adds a guide through the start and the end of a segment.
fn add_along_segment(
    cx: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(cx)?;
    let segment = segment_arg(cx, &geometry, params, SEGMENT)?;
    let edge = geometry
        .edge(segment)
        .ok_or(PatternError::MissingObject(segment))?;
    let position = |point: ObjectId| {
        geometry
            .point(point)
            .ok_or(PatternError::MissingObject(point))
    };
    let (start, end) = (position(edge.start)?, position(edge.end)?);
    let angle = angle_between(start, end, "segment")?;
    add_one(cx, start, angle)
}

/// The point the parameter `name` names, if it names one, as its id and position.
fn listed_point(
    geometry: &PatternGeometry,
    params: &ParamValues,
    name: &str,
) -> Result<Option<(ObjectId, DVec2)>, CommandError> {
    let Some(Value::Ref(Some(listed))) = params.get(&pn(name)) else {
        return Ok(None);
    };
    match geometry.point(*listed) {
        Some(at) => Ok(Some((*listed, at))),
        None => Err(PatternError::WrongKind {
            object: *listed,
            expected: "point",
        }
        .into()),
    }
}

/// The two points of the through-points command: each parameter when it names a point, else the
/// last two selected points (the second is the last, the first the one before it).
fn point_pair(
    cx: &CommandContext<'_>,
    geometry: &PatternGeometry,
    params: &ParamValues,
) -> Result<(DVec2, DVec2), CommandError> {
    let chosen: Vec<(ObjectId, DVec2)> = selected(cx)
        .into_iter()
        .filter_map(|candidate| geometry.point(candidate).map(|at| (candidate, at)))
        .collect();
    let second = match listed_point(geometry, params, SECOND)? {
        Some(listed) => listed,
        None => *chosen.last().ok_or(PatternError::NothingSelected)?,
    };
    let first = match listed_point(geometry, params, FIRST)? {
        Some(listed) => listed,
        None => *chosen
            .iter()
            .rev()
            .find(|(candidate, _)| *candidate != second.0)
            .ok_or(PatternError::NothingSelected)?,
    };
    Ok((first.1, second.1))
}

/// Adds a guide through two points. Two points at one position give `OutOfRange`.
fn add_through_points(
    cx: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(cx)?;
    let (first, second) = point_pair(cx, &geometry, params)?;
    let angle = angle_between(first, second, "point")?;
    add_one(cx, first, angle)
}

/// Moves a guide by `distance` millimetres along its left normal.
fn move_guide(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let distance = number(params, DISTANCE)?;
    let guide = unlocked_guide(cx, params)?;
    let moved = guide.origin + left_normal(guide.angle) * distance;
    cx.edit_active(|tx| {
        tx.set(guide.id, &pn(ORIGIN), Value::Point(moved))?;
        Ok(())
    })
}

/// Turns a guide a quarter turn about its origin.
fn flip_guide(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let guide = unlocked_guide(cx, params)?;
    let turned = normalised(guide.angle + FRAC_PI_2);
    cx.edit_active(|tx| {
        tx.set(guide.id, &pn(ANGLE), Value::rad(turned))?;
        Ok(())
    })
}

/// Adds `count` guides parallel to a guide, copy `k` at `k × interval` millimetres along its left
/// normal, and selects them.
fn offset_guides(cx: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let interval = number(params, INTERVAL)?;
    let count = match params.get(&pn(COUNT)) {
        Some(Value::Int(count)) => *count,
        _ => return Err(super::create::missing(COUNT)),
    };
    let guide = unlocked_guide(cx, params)?;
    let normal = left_normal(guide.angle);
    let created = cx.edit_active(|tx| {
        (1..=count)
            .map(|k| {
                insert_guide(
                    tx,
                    guide.origin + normal * (k as f64 * interval),
                    guide.angle,
                )
            })
            .collect::<Result<Vec<ObjectId>, CommandError>>()
    })?;
    cx.set_selection(Selection::from_ids(created));
    Ok(())
}

/// Deletes every guide that is not locked. With none to delete the run records nothing.
fn delete_all_guides(
    cx: &mut CommandContext<'_>,
    _params: &ParamValues,
) -> Result<(), CommandError> {
    let geometry = active_geometry(cx)?;
    let doomed: Vec<ObjectId> = geometry
        .guides()
        .iter()
        .filter(|guide| !geometry.is_locked(guide.id))
        .map(|guide| guide.id)
        .collect();
    if doomed.is_empty() {
        return Ok(());
    }
    cx.edit_active(|tx| {
        for guide in doomed {
            tx.remove(guide)?;
        }
        Ok(())
    })
}

/// A required length in millimetres from `-LENGTH_LIMIT_MM` to `LENGTH_LIMIT_MM`.
fn signed_length_def(name: &str, label: &str) -> ParamDef {
    let ty = ParamType::Number {
        unit: Unit::Millimetre,
        min: -LENGTH_LIMIT_MM,
        max: LENGTH_LIMIT_MM,
    };
    def(name, label, ty, None)
}

/// The optional point reference parameter `name`.
fn point_ref_def(name: &str, label: &str) -> ParamDef {
    ref_def(name, label, PatternKinds::new().point)
}

/// The schema of `defs`; the names in each list are distinct.
fn schema(defs: Vec<ParamDef>) -> ParamSchema {
    ParamSchema::new(defs)
        .expect("the guide command parameters have distinct names")
        .grouped_as_options()
}

/// The optional guide reference parameter.
fn guide_def() -> ParamDef {
    ref_def(GUIDE, "Guide", PatternKinds::new().guide)
}

/// Registers the seven guide commands.
pub(super) fn register(registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    let angle = number_def(ANGLE, "Angle", Unit::Radian, (0.0, PI), 0.0);
    registrar.command(
        CommandDef::new(id(CMD_ADD_GUIDE), "Add Guide…", add_guide).with_params(schema(vec![
            def(ORIGIN, "Origin", ParamType::Point, None),
            angle,
        ])),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_GUIDE_ALONG_SEGMENT),
            "Guide Along Segment",
            add_along_segment,
        )
        .with_params(schema(vec![segment_def(SEGMENT, "Segment")])),
    )?;
    registrar.command(
        CommandDef::new(
            id(CMD_ADD_GUIDE_THROUGH_POINTS),
            "Guide Through Points",
            add_through_points,
        )
        .with_params(schema(vec![
            point_ref_def(FIRST, "First"),
            point_ref_def(SECOND, "Second"),
        ])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_MOVE_GUIDE), "Move Guide…", move_guide).with_params(schema(vec![
            guide_def(),
            signed_length_def(DISTANCE, "Distance"),
        ])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_FLIP_GUIDE), "Flip Guide", flip_guide)
            .with_params(schema(vec![guide_def()])),
    )?;
    registrar.command(
        CommandDef::new(id(CMD_OFFSET_GUIDES), "Offset Guide…", offset_guides).with_params(schema(
            vec![
                guide_def(),
                signed_length_def(INTERVAL, "Interval"),
                def(
                    COUNT,
                    "Count",
                    ParamType::Int {
                        min: 1,
                        max: MAX_COPIES,
                    },
                    Some(Value::Int(1)),
                ),
            ],
        )),
    )?;
    registrar.command(CommandDef::new(
        id(CMD_DELETE_ALL_GUIDES),
        "Delete All Guides",
        delete_all_guides,
    ))
}
