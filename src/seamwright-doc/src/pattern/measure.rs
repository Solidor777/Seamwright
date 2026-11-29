// SPDX-License-Identifier: GPL-3.0-only
//! Measurement over a pattern's geometry: positions along a contour, the lengths between two of
//! them, the distances from an internal shape to its outline, and the pose of one contour walked
//! along another.
//!
//! Every function reads a [`PatternGeometry`] and changes no document. Lengths are millimetres
//! and angles are radians.

use glam::{DAffine2, DVec2};
use seamwright_geom::{
    Curve, LineSeg, ParamCurve, Path, PathPoint, reflection_across, rotation_about,
};

use super::{ContourGeom, ContourRole, PatternError, PatternGeometry};
use crate::ObjectId;

/// A place on a contour, as a length from the contour's first vertex along its path.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::measure::ContourPosition;
///
/// let at = ContourPosition { contour: ObjectId::from_raw(1).unwrap(), length: 12.5 };
/// assert_eq!(at.length, 12.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourPosition {
    /// The contour the position is on.
    pub contour: ObjectId,
    /// The length from the contour's first vertex along its path, in millimetres.
    pub length: f64,
}

/// The position on `contour` of the point of its path nearest to `at` (millimetres), or [`None`]
/// when the geometry holds no such contour.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::pattern::measure::contour_position;
///
/// let id = ObjectId::from_raw(1).unwrap();
/// assert!(contour_position(&PatternGeometry::default(), id, DVec2::ZERO).is_none());
/// ```
pub fn contour_position(
    geom: &PatternGeometry,
    contour: ObjectId,
    at: DVec2,
) -> Option<ContourPosition> {
    let geometry = geom.contour(contour)?;
    let nearest = geometry.path.closest(at);
    Some(ContourPosition {
        contour,
        length: geometry.path.length_at(nearest.index, nearest.t),
    })
}

/// The lengths between two positions on one contour, in millimetres.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::measure::AlongLengths;
///
/// let along = AlongLengths { forward: 75.0, backward: Some(225.0) };
/// assert_eq!(along.forward + along.backward.unwrap(), 300.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlongLengths {
    /// The length from the first position to the second in the direction of the path. On a closed
    /// contour it wraps past the end; on an open one it is the distance between the two lengths.
    pub forward: f64,
    /// The length the other way round a closed contour, or [`None`] on an open contour.
    pub backward: Option<f64>,
}

/// The lengths along their contour between `from` and `to`.
///
/// # Errors
///
/// [`PatternError::NotOnContour`] with `to.contour` when the two positions are on different
/// contours, and [`PatternError::MissingObject`] when the geometry holds no such contour.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::pattern::measure::{ContourPosition, length_along};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let from = ContourPosition { contour: id(1), length: 0.0 };
/// let to = ContourPosition { contour: id(2), length: 0.0 };
/// assert!(length_along(&PatternGeometry::default(), from, to).is_err());
/// ```
pub fn length_along(
    geom: &PatternGeometry,
    from: ContourPosition,
    to: ContourPosition,
) -> Result<AlongLengths, PatternError> {
    if from.contour != to.contour {
        return Err(PatternError::NotOnContour(to.contour));
    }
    let contour = geom
        .contour(from.contour)
        .ok_or(PatternError::MissingObject(from.contour))?;
    if contour.closed {
        let total = contour.path.length();
        let forward = (to.length - from.length).rem_euclid(total);
        Ok(AlongLengths {
            forward,
            backward: Some(total - forward),
        })
    } else {
        Ok(AlongLengths {
            forward: (to.length - from.length).abs(),
            backward: None,
        })
    }
}

/// Where the rays that measure an internal object start.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::measure::DistanceMode;
///
/// assert_ne!(DistanceMode::ToOutline, DistanceMode::ToCentre);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMode {
    /// From the four extreme sides of a closed internal contour.
    ToOutline,
    /// From the centre of the object's bounds, or from a point itself.
    ToCentre,
}

/// The distances from an internal object to the outline along the four axis directions, in
/// millimetres. A direction whose ray meets no outline is [`None`].
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::measure::InternalDistances;
///
/// let d = InternalDistances { left: Some(20.0), right: None, top: None, bottom: Some(5.0) };
/// assert_eq!(d.left, Some(20.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InternalDistances {
    /// The distance along the ray towards negative x.
    pub left: Option<f64>,
    /// The distance along the ray towards positive x.
    pub right: Option<f64>,
    /// The distance along the ray towards positive y.
    pub top: Option<f64>,
    /// The distance along the ray towards negative y.
    pub bottom: Option<f64>,
}

/// The first crossing of the ray from `start` along the unit vector `direction` with
/// `outline`, as a distance in millimetres from `start`.
fn ray_distance(
    outline: &ContourGeom,
    start: DVec2,
    direction: DVec2,
) -> Result<Option<f64>, PatternError> {
    let bounds = outline.path.bounds();
    let reach = bounds.size().length() + start.distance(bounds.centre()) + 1.0;
    let geometry = |error| PatternError::Geometry {
        object: outline.id,
        error,
    };
    let line = LineSeg::new(start, start + direction * reach).map_err(geometry)?;
    let ray = Path::new(vec![Curve::Line(line)], false).map_err(geometry)?;
    Ok(outline
        .path
        .intersections(&ray)
        .iter()
        .map(|crossing| crossing.point.distance(start))
        .min_by(f64::total_cmp))
}

/// How far from a side of its bounds a point may lie and still count as on that side, in
/// millimetres.
const ON_SIDE_MM: f64 = 1e-6;

/// The number of equal parameter steps in which one curve is scanned for its extreme point.
const EXTREME_SCAN_STEPS: usize = 64;

/// The number of golden-section steps that narrow the scan's best step to the extreme point.
const EXTREME_REFINE_STEPS: usize = 80;

/// The point of the closed `path` that lies on the side of its exact bounds that `direction` (a
/// unit axis vector, pointing out of the bounds) faces. When a whole edge lies on that side the
/// point is the one of it nearest the middle of the side; otherwise it is the single point
/// furthest along `direction`.
///
/// Algorithm: the nearest path point to the middle of the side answers when it lies on the side.
/// Otherwise each curve is scanned at equal parameter steps for the point furthest along
/// `direction`, and the best step is narrowed by golden-section search (Kiefer 1953), which suits
/// a quantity that rises and then falls over the step.
fn extreme_point(path: &Path, direction: DVec2) -> DVec2 {
    let bounds = path.bounds();
    let corner = DVec2::select(direction.cmpgt(DVec2::ZERO), bounds.max, bounds.min);
    let reach = corner.dot(direction);
    let centre = bounds.centre();
    let middle = centre + direction * (reach - centre.dot(direction));
    let nearest = path.closest(middle).point;
    if reach - nearest.dot(direction) <= ON_SIDE_MM {
        return nearest;
    }
    let along = |curve: &Curve, t: f64| curve.eval(t).dot(direction);
    let mut best = (f64::NEG_INFINITY, nearest);
    for curve in path.curves() {
        let steps = EXTREME_SCAN_STEPS as f64;
        let scanned = (0..=EXTREME_SCAN_STEPS)
            .map(|k| k as f64 / steps)
            .max_by(|a, b| along(curve, *a).total_cmp(&along(curve, *b)))
            .unwrap_or(0.0);
        let (mut low, mut high) = (
            (scanned - 1.0 / steps).max(0.0),
            (scanned + 1.0 / steps).min(1.0),
        );
        let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
        for _ in 0..EXTREME_REFINE_STEPS {
            let a = high - ratio * (high - low);
            let b = low + ratio * (high - low);
            if along(curve, a) < along(curve, b) {
                low = a;
            } else {
                high = b;
            }
        }
        let t = (low + high) / 2.0;
        let point = curve.eval(t);
        if point.dot(direction) > best.0 {
            best = (point.dot(direction), point);
        }
    }
    best.1
}

/// The distances from `object`, an internal or hole contour or a point of a piece, to the outline
/// of its piece. Each distance is measured along a horizontal or vertical ray to the nearest
/// crossing with the outline.
///
/// With [`DistanceMode::ToOutline`] the left ray starts at the point of the contour that lies on
/// the left side of its exact bounds, its leftmost point, and likewise for the right, top and
/// bottom rays. When a whole edge of the contour lies on a side, the ray starts at the point of
/// that edge nearest the middle of the side. With
/// [`DistanceMode::ToCentre`] all four rays start at the centre of the contour's bounds. A point
/// starts all four rays at itself.
///
/// # Errors
///
/// [`PatternError::MissingObject`] when the geometry holds no piece that owns `object`;
/// [`PatternError::WrongKind`] when `object` is neither a contour nor a point;
/// [`PatternError::OutOfRange`] with `role` for an outline, and with `mode` for
/// [`DistanceMode::ToOutline`] on a point or an open contour; [`PatternError::Geometry`] when a
/// ray cannot be built.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::pattern::measure::{DistanceMode, internal_distances};
///
/// let id = ObjectId::from_raw(1).unwrap();
/// let refused = internal_distances(&PatternGeometry::default(), id, DistanceMode::ToCentre);
/// assert!(refused.is_err());
/// ```
pub fn internal_distances(
    geom: &PatternGeometry,
    object: ObjectId,
    mode: DistanceMode,
) -> Result<InternalDistances, PatternError> {
    let owner = geom
        .owner(object)
        .ok_or(PatternError::MissingObject(object))?;
    let piece = geom
        .piece(owner.piece)
        .ok_or(PatternError::MissingObject(object))?;
    let out_of_range = |what| PatternError::OutOfRange { what };
    let starts = if let Some(contour) = geom.contour(object) {
        if contour.role == ContourRole::Outline {
            return Err(out_of_range("role"));
        }
        let bounds = contour.path.bounds();
        match mode {
            DistanceMode::ToCentre => [bounds.centre(); 4],
            DistanceMode::ToOutline if contour.closed => {
                [DVec2::NEG_X, DVec2::X, DVec2::Y, DVec2::NEG_Y]
                    .map(|direction| extreme_point(&contour.path, direction))
            }
            DistanceMode::ToOutline => return Err(out_of_range("mode")),
        }
    } else if let Some(point) = geom.point(object) {
        if mode != DistanceMode::ToCentre {
            return Err(out_of_range("mode"));
        }
        [point; 4]
    } else {
        return Err(PatternError::WrongKind {
            object,
            expected: "contour",
        });
    };
    let outline = &piece.outline;
    Ok(InternalDistances {
        left: ray_distance(outline, starts[0], DVec2::NEG_X)?,
        right: ray_distance(outline, starts[1], DVec2::X)?,
        top: ray_distance(outline, starts[2], DVec2::Y)?,
        bottom: ray_distance(outline, starts[3], DVec2::NEG_Y)?,
    })
}

/// How two contours are walked against each other.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::measure::{ContourPosition, WalkSetup};
///
/// let at = |n| ContourPosition { contour: ObjectId::from_raw(n).unwrap(), length: 0.0 };
/// let setup = WalkSetup { fixed: at(1), moving: at(2), reverse: false, mirror: false };
/// assert!(!setup.reverse);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkSetup {
    /// Where the walk starts on the contour that stays put.
    pub fixed: ContourPosition,
    /// Where the walk starts on the contour that moves.
    pub moving: ContourPosition,
    /// Whether the moving contour is walked against its path direction.
    pub reverse: bool,
    /// Whether the moving contour is reflected across its tangent line at the walking point.
    pub mirror: bool,
}

/// The state of a walk after some distance.
///
/// # Examples
///
/// ```
/// use glam::{DAffine2, DVec2};
/// use seamwright_doc::pattern::measure::WalkPose;
///
/// let pose = WalkPose {
///     transform: DAffine2::IDENTITY,
///     fixed_point: DVec2::ZERO,
///     moving_point: DVec2::ZERO,
///     fixed_marks: Vec::new(),
///     moving_marks: Vec::new(),
/// };
/// assert_eq!(pose.transform, DAffine2::IDENTITY);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct WalkPose {
    /// The rigid motion, preceded by a reflection when the setup mirrors, that takes the moving
    /// contour to its place beside the fixed one.
    pub transform: DAffine2,
    /// The walking point on the fixed contour, in millimetres.
    pub fixed_point: DVec2,
    /// The walking point on the moving contour before `transform`, in millimetres.
    pub moving_point: DVec2,
    /// Each vertex of the fixed contour passed so far, with the distance walked to reach it in
    /// millimetres, nearest first.
    pub fixed_marks: Vec<(ObjectId, f64)>,
    /// Each vertex of the moving contour passed so far, with the distance walked to reach it in
    /// millimetres, nearest first.
    pub moving_marks: Vec<(ObjectId, f64)>,
}

/// The point of `contour` at length `s` from its first vertex. A closed contour wraps; an open
/// one clamps to its ends.
fn point_along(contour: &ContourGeom, s: f64) -> Result<PathPoint, PatternError> {
    let total = contour.path.length();
    let s = if contour.closed {
        s.rem_euclid(total)
    } else {
        s.clamp(0.0, total)
    };
    contour
        .path
        .point_at_length(s)
        .map_err(|error| PatternError::Geometry {
            object: contour.id,
            error,
        })
}

/// The vertices of `contour` that a walk of `walked` millimetres from the length `start` has
/// passed, with their walked distances. The walk follows the path direction when `forward` is
/// set and runs against it otherwise.
fn marks(contour: &ContourGeom, start: f64, walked: f64, forward: bool) -> Vec<(ObjectId, f64)> {
    let total = contour.path.length();
    let mut at = 0.0;
    let mut lengths = Vec::with_capacity(contour.edges.len() + 1);
    for edge in &contour.edges {
        lengths.push(at);
        at += edge.length;
    }
    if !contour.closed {
        lengths.push(at);
    }
    let mut found: Vec<(ObjectId, f64)> = contour
        .vertices()
        .into_iter()
        .zip(lengths)
        .filter_map(|(vertex, length)| {
            let signed = if forward {
                length - start
            } else {
                start - length
            };
            let distance = if contour.closed {
                signed.rem_euclid(total)
            } else {
                signed
            };
            (distance >= 0.0 && distance <= walked).then_some((vertex, distance))
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

/// The pose of the moving contour of `setup` after `walked` millimetres of walking.
///
/// The fixed walking point is the point at `fixed.length + walked` along the fixed contour and
/// the moving one is at `moving.length + walked` (`moving.length - walked` when `reverse`),
/// both wrapping on a closed contour and clamped on an open one. The transform is the rigid
/// motion, preceded by a reflection across the moving tangent line when `mirror`, that takes
/// the moving point to the fixed point and the moving contour's walking-direction tangent there
/// to the fixed contour's.
///
/// # Errors
///
/// [`PatternError::MissingObject`] when the geometry holds no contour for `fixed` or for
/// `moving`;
/// [`PatternError::Geometry`] when a walking point or the reflection cannot be built.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::pattern::measure::{ContourPosition, WalkSetup, walk_pose};
///
/// let at = |n| ContourPosition { contour: ObjectId::from_raw(n).unwrap(), length: 0.0 };
/// let setup = WalkSetup { fixed: at(1), moving: at(2), reverse: false, mirror: false };
/// assert!(walk_pose(&PatternGeometry::default(), &setup, 10.0).is_err());
/// ```
pub fn walk_pose(
    geom: &PatternGeometry,
    setup: &WalkSetup,
    walked: f64,
) -> Result<WalkPose, PatternError> {
    let fixed = geom
        .contour(setup.fixed.contour)
        .ok_or(PatternError::MissingObject(setup.fixed.contour))?;
    let moving = geom
        .contour(setup.moving.contour)
        .ok_or(PatternError::MissingObject(setup.moving.contour))?;
    let sign = if setup.reverse { -1.0 } else { 1.0 };
    let fixed_at = point_along(fixed, setup.fixed.length + walked)?;
    let moving_at = point_along(moving, setup.moving.length + sign * walked)?;
    let moving_tangent = moving_at.tangent * sign;
    let turn = rotation_about(
        moving_at.point,
        fixed_at.tangent.to_angle() - moving_tangent.to_angle(),
    );
    let shift = DAffine2::from_translation(fixed_at.point - moving_at.point);
    let mut transform = shift * turn;
    if setup.mirror {
        let reflection = reflection_across(moving_at.point, moving_tangent).map_err(|error| {
            PatternError::Geometry {
                object: moving.id,
                error,
            }
        })?;
        transform *= reflection;
    }
    Ok(WalkPose {
        transform,
        fixed_point: fixed_at.point,
        moving_point: moving_at.point,
        fixed_marks: marks(fixed, setup.fixed.length, walked, true),
        moving_marks: marks(moving, setup.moving.length, walked, !setup.reverse),
    })
}

#[cfg(test)]
mod tests;
