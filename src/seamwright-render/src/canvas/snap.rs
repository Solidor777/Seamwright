// SPDX-License-Identifier: GPL-3.0-only
//! Snapping and angle constraint for pointer positions on the canvas.
//!
//! `snap` gathers every candidate within the tolerance of the cursor and one arbiter picks the
//! winner by kind priority (the declaration order of `SnapKind`), then by distance. Smart guides
//! then align the result with nearby vertices when nothing stronger than a point on a line won.

use std::collections::BTreeSet;

use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{ContourGeom, PatternGeometry};
use seamwright_geom::{Curve, ParamCurve};

use super::{Viewport, grid_step};

#[cfg(test)]
mod tests;

/// The cross product magnitude below which two guide directions count as parallel.
const PARALLEL_EPSILON: f64 = 1e-12;

/// What snapping may land on, and how close the cursor must be.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::snap::SnapSettings;
///
/// let settings = SnapSettings {
///     geometry: true,
///     grid: false,
///     grid_spacing: 25.0,
///     grid_auto: true,
///     smart_guides: true,
///     guides: true,
///     tolerance_px: 8.0,
/// };
/// assert!(settings.geometry && !settings.grid);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapSettings {
    /// Whether vertices, curve points, midpoints, intersections and points on lines are
    /// candidates.
    pub geometry: bool,
    /// Whether the nearest grid node is a candidate. The nodes are those of the grid as drawn at
    /// the current zoom (`grid_step`); where the drawn grid hides its lines they are the nodes of
    /// `grid_spacing`. It does not depend on whether the grid is shown.
    pub grid: bool,
    /// The distance between grid nodes at the grid's finest, in millimetres; positive and finite.
    pub grid_spacing: f64,
    /// Whether the grid steps by powers of ten when zoomed out, as the drawn grid does.
    pub grid_auto: bool,
    /// Whether the result aligns with the x or y of nearby vertices.
    pub smart_guides: bool,
    /// Whether guide lines and the crossings of two guide lines are candidates.
    pub guides: bool,
    /// The distance from the cursor within which a candidate applies, in screen points.
    pub tolerance_px: f64,
}

/// What a snap landed on. The declaration order is the priority order: earlier wins.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::snap::SnapKind;
///
/// assert!(SnapKind::Vertex < SnapKind::Midpoint);
/// assert!(SnapKind::OnSegment < SnapKind::Grid);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapKind {
    /// A vertex of a contour.
    Vertex,
    /// A crossing of two segments.
    Intersection,
    /// The point halfway along a segment's length.
    Midpoint,
    /// A via point of a spline segment.
    CurvePoint,
    /// A crossing of two guide lines.
    GuideCrossing,
    /// The nearest point on a guide line.
    Guide,
    /// The nearest point on a segment.
    OnSegment,
    /// A grid node.
    Grid,
}

/// The candidate a snap landed on.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::snap::{SnapHit, SnapKind};
///
/// let hit = SnapHit { at: dvec2(1.0, 2.0), kind: SnapKind::Grid, target: None };
/// assert_eq!(hit.kind, SnapKind::Grid);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapHit {
    /// The position of the candidate, in millimetres.
    pub at: DVec2,
    /// What kind of candidate it is.
    pub kind: SnapKind,
    /// The object the candidate belongs to: the point for a vertex or curve point, the segment
    /// for a midpoint or a point on a line, the first segment of an intersection, the guide for a
    /// guide point and the first guide of a guide crossing. `None` for a grid node.
    pub target: Option<ObjectId>,
}

/// A line from a vertex to the snapped point that shows an alignment.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::snap::SmartGuide;
///
/// let guide = SmartGuide { from: dvec2(0.0, 0.0), to: dvec2(0.0, 5.0) };
/// assert_eq!(guide.to.x, guide.from.x);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmartGuide {
    /// The vertex that was aligned with, in millimetres.
    pub from: DVec2,
    /// The aligned point, in millimetres.
    pub to: DVec2,
}

/// The result of one snap.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::snap::SnapOutcome;
///
/// let outcome = SnapOutcome { point: dvec2(1.0, 1.0), hit: None, guides: Vec::new() };
/// assert!(outcome.hit.is_none());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SnapOutcome {
    /// The snapped position in millimetres: the candidate's position, with the x or y replaced
    /// by the aligned vertex's when a smart guide applies. It is the cursor when nothing snaps.
    pub point: DVec2,
    /// The candidate that won, if any.
    pub hit: Option<SnapHit>,
    /// The alignments that were applied, at most one per axis.
    pub guides: Vec<SmartGuide>,
}

/// One snap candidate.
#[derive(Clone, Copy)]
struct Candidate {
    /// The position in millimetres.
    at: DVec2,
    /// The kind of candidate.
    kind: SnapKind,
    /// The object it belongs to.
    target: Option<ObjectId>,
}

/// Keeps the best candidate within the tolerance of a cursor: lowest kind, then nearest.
struct Arbiter {
    /// The cursor in millimetres.
    cursor: DVec2,
    /// The distance from the cursor within which a candidate applies, in millimetres.
    tolerance: f64,
    /// The best candidate so far and its distance.
    best: Option<(Candidate, f64)>,
}

impl Arbiter {
    /// Offers `candidate`; it replaces the best one when it is within the tolerance and has a
    /// better kind, or the same kind and a smaller distance.
    fn offer(&mut self, candidate: Candidate) {
        let distance = candidate.at.distance(self.cursor);
        if distance > self.tolerance {
            return;
        }
        let better = match &self.best {
            None => true,
            Some((best, best_distance)) => (candidate.kind, distance) < (best.kind, *best_distance),
        };
        if better {
            self.best = Some((candidate, distance));
        }
    }
}

/// The contours of `geom` that snapping may use: those whose piece and contour are neither in
/// `exclude` nor locked.
fn usable_contours<'a>(
    geom: &'a PatternGeometry,
    exclude: &'a BTreeSet<ObjectId>,
) -> impl Iterator<Item = &'a ContourGeom> {
    geom.pieces()
        .iter()
        .filter(|piece| !exclude.contains(&piece.id) && !geom.is_locked(piece.id))
        .flat_map(|piece| std::iter::once(&piece.outline).chain(piece.internals.iter()))
        .filter(|contour| !exclude.contains(&contour.id) && !geom.is_locked(contour.id))
}

/// The vertices of `geom` that snapping may use, with their positions in millimetres.
fn usable_vertices<'a>(
    geom: &'a PatternGeometry,
    exclude: &'a BTreeSet<ObjectId>,
) -> impl Iterator<Item = (ObjectId, DVec2)> {
    usable_contours(geom, exclude)
        .flat_map(ContourGeom::vertices)
        .filter(|id| !exclude.contains(id) && !geom.is_locked(*id))
        .filter_map(|id| geom.point(id).map(|at| (id, at)))
}

/// A curve of a usable segment.
struct NearCurve<'a> {
    /// The segment the curve belongs to.
    segment: ObjectId,
    /// The curve.
    curve: &'a Curve,
}

/// Offers the candidates that come from points and segments.
fn offer_geometry(geom: &PatternGeometry, exclude: &BTreeSet<ObjectId>, arbiter: &mut Arbiter) {
    let cursor = arbiter.cursor;
    let reach = arbiter.tolerance;
    for (id, at) in usable_vertices(geom, exclude) {
        arbiter.offer(Candidate {
            at,
            kind: SnapKind::Vertex,
            target: Some(id),
        });
    }
    let mut near: Vec<NearCurve<'_>> = Vec::new();
    for contour in usable_contours(geom, exclude) {
        for edge in &contour.edges {
            if exclude.contains(&edge.segment) || geom.is_locked(edge.segment) {
                continue;
            }
            for id in &edge.via {
                if let Some(at) = geom
                    .point(*id)
                    .filter(|_| !exclude.contains(id) && !geom.is_locked(*id))
                {
                    arbiter.offer(Candidate {
                        at,
                        kind: SnapKind::CurvePoint,
                        target: Some(*id),
                    });
                }
            }
            let start = contour.path.length_at(edge.curves.start, 0.0);
            if let Ok(middle) = contour.path.point_at_length(start + edge.length / 2.0) {
                arbiter.offer(Candidate {
                    at: middle.point,
                    kind: SnapKind::Midpoint,
                    target: Some(edge.segment),
                });
            }
            for curve in &contour.path.curves()[edge.curves.clone()] {
                if !curve.bounds().expanded(reach).contains(cursor) {
                    continue;
                }
                let nearest = curve.closest(cursor);
                arbiter.offer(Candidate {
                    at: nearest.point,
                    kind: SnapKind::OnSegment,
                    target: Some(edge.segment),
                });
                near.push(NearCurve {
                    segment: edge.segment,
                    curve,
                });
            }
        }
    }
    for (index, a) in near.iter().enumerate() {
        for b in &near[index + 1..] {
            if a.segment == b.segment {
                continue;
            }
            for (s, _) in a.curve.intersect(b.curve) {
                arbiter.offer(Candidate {
                    at: a.curve.eval(s),
                    kind: SnapKind::Intersection,
                    target: Some(a.segment),
                });
            }
        }
    }
}

/// Offers the nearest point on each guide and the crossing of each pair of guides.
fn offer_guides(geom: &PatternGeometry, exclude: &BTreeSet<ObjectId>, arbiter: &mut Arbiter) {
    let guides: Vec<_> = geom
        .guides()
        .iter()
        .filter(|guide| !exclude.contains(&guide.id) && !geom.is_locked(guide.id))
        .collect();
    for guide in &guides {
        let direction = DVec2::from_angle(guide.angle);
        let along = (arbiter.cursor - guide.origin).dot(direction);
        arbiter.offer(Candidate {
            at: guide.origin + direction * along,
            kind: SnapKind::Guide,
            target: Some(guide.id),
        });
    }
    for (index, a) in guides.iter().enumerate() {
        for b in &guides[index + 1..] {
            let (da, db) = (DVec2::from_angle(a.angle), DVec2::from_angle(b.angle));
            let cross = da.perp_dot(db);
            if cross.abs() < PARALLEL_EPSILON {
                continue;
            }
            let along = (b.origin - a.origin).perp_dot(db) / cross;
            arbiter.offer(Candidate {
                at: a.origin + da * along,
                kind: SnapKind::GuideCrossing,
                target: Some(a.id),
            });
        }
    }
}

/// The position of the vertex nearest to `cursor` among those whose coordinate on `axis` (0 for
/// x, 1 for y) lies within `tolerance` of the cursor's, in millimetres.
fn aligned_vertex(vertices: &[DVec2], cursor: DVec2, axis: usize, tolerance: f64) -> Option<DVec2> {
    vertices
        .iter()
        .copied()
        .filter(|v| (v[axis] - cursor[axis]).abs() <= tolerance)
        .min_by(|a, b| a.distance(cursor).total_cmp(&b.distance(cursor)))
}

/// The snapped position for `cursor` in millimetres.
///
/// Candidates within `settings.tolerance_px / view.zoom` millimetres of the cursor compete;
/// objects in `exclude` and anything locked (`PatternGeometry::is_locked`) are skipped. The
/// arbiter keeps the best `SnapKind` and, within a kind, the nearest candidate; crossings come
/// from `Curve::intersect`. When nothing
/// stronger than `SnapKind::OnSegment` won and `settings.smart_guides` is set, the x of the
/// result becomes the x of the usable vertex nearest to the cursor whose x lies within the
/// tolerance, and likewise y, each with a `SmartGuide`. The winning `hit` is kept as found.
///
/// # Examples
///
/// ```
/// use std::collections::BTreeSet;
/// use glam::{DVec2, dvec2};
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::Viewport;
/// use seamwright_render::canvas::snap::{SnapKind, SnapSettings, snap};
///
/// let settings = SnapSettings {
///     geometry: true,
///     grid: true,
///     grid_spacing: 10.0,
///     grid_auto: true,
///     smart_guides: false,
///     guides: true,
///     tolerance_px: 8.0,
/// };
/// let view = Viewport::new(dvec2(800.0, 800.0));
/// let outcome = snap(
///     &PatternGeometry::default(),
///     dvec2(11.0, 19.0),
///     &view,
///     &settings,
///     &BTreeSet::new(),
/// );
/// assert_eq!(outcome.hit.map(|hit| hit.kind), Some(SnapKind::Grid));
/// assert_eq!(outcome.point, dvec2(10.0, 20.0));
/// ```
pub fn snap(
    geom: &PatternGeometry,
    cursor: DVec2,
    view: &Viewport,
    settings: &SnapSettings,
    exclude: &BTreeSet<ObjectId>,
) -> SnapOutcome {
    let tolerance = settings.tolerance_px / view.zoom;
    let mut arbiter = Arbiter {
        cursor,
        tolerance,
        best: None,
    };
    if settings.geometry {
        offer_geometry(geom, exclude, &mut arbiter);
    }
    if settings.guides {
        offer_guides(geom, exclude, &mut arbiter);
    }
    if settings.grid {
        let step = grid_step(view, settings.grid_spacing, settings.grid_auto)
            .unwrap_or(settings.grid_spacing);
        arbiter.offer(Candidate {
            at: (cursor / step).round() * step,
            kind: SnapKind::Grid,
            target: None,
        });
    }
    let hit = arbiter.best.map(|(candidate, _)| SnapHit {
        at: candidate.at,
        kind: candidate.kind,
        target: candidate.target,
    });
    let mut point = hit.map_or(cursor, |hit| hit.at);
    let mut guides = Vec::new();
    let weak = hit.is_none_or(|hit| hit.kind >= SnapKind::OnSegment);
    if settings.smart_guides && weak {
        let vertices: Vec<DVec2> = usable_vertices(geom, exclude).map(|(_, at)| at).collect();
        let x = aligned_vertex(&vertices, cursor, 0, tolerance);
        let y = aligned_vertex(&vertices, cursor, 1, tolerance);
        if let Some(from) = x {
            point.x = from.x;
        }
        if let Some(from) = y {
            point.y = from.y;
        }
        guides.extend(
            [x, y]
                .into_iter()
                .flatten()
                .map(|from| SmartGuide { from, to: point }),
        );
    }
    SnapOutcome { point, hit, guides }
}

/// The point at the distance of `point` from `anchor` on the nearest direction that is a multiple
/// of `step` radians, all in millimetres. The result is `anchor` itself when `point` equals
/// `anchor`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::snap::constrain_angle;
///
/// let snapped = constrain_angle(dvec2(0.0, 0.0), dvec2(10.0, 1.0), std::f64::consts::FRAC_PI_4);
/// assert!((snapped.y).abs() < 1e-9);
/// ```
pub fn constrain_angle(anchor: DVec2, point: DVec2, step: f64) -> DVec2 {
    let offset = point - anchor;
    let length = offset.length();
    if length == 0.0 {
        return anchor;
    }
    let angle = (offset.y.atan2(offset.x) / step).round() * step;
    anchor + DVec2::from_angle(angle) * length
}
