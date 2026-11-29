// SPDX-License-Identifier: GPL-3.0-only
//! Canvas picking: which objects lie under a pointer position, and which a box or a lasso
//! encloses.
//!
//! Picking reads only the assembled pattern geometry. Positions, tolerances and lengths are in
//! millimetres. A locked object (see `PatternGeometry::is_locked`) can be neither picked nor
//! selected, whatever its kind. [`pick_any`] ignores locks so a right-click can find the target.

use std::collections::BTreeSet;

use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{
    ContourGeom, ContourRole, EdgeGeom, PatternGeometry, PieceGeom, SegmentShape,
};
use seamwright_geom::{Aabb, Curve, ParamCurve};

#[cfg(test)]
mod tests;

/// The flattening tolerance in millimetres of the lasso enclosure test.
const LASSO_FLATTEN_TOLERANCE: f64 = 0.1;

/// Which end of a segment a handle belongs to.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::HandleEnd;
///
/// assert_ne!(HandleEnd::Start, HandleEnd::End);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleEnd {
    /// The handle at the start point of the segment; the control point of a conic.
    Start,
    /// The handle at the end point of a Bezier segment.
    End,
}

/// One thing under a pointer position.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::{PickTarget, target_id};
///
/// let id = ObjectId::from_raw(1).unwrap();
/// assert_eq!(target_id(PickTarget::Piece(id)), id);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickTarget {
    /// A piece.
    Piece(ObjectId),
    /// An internal or hole contour.
    Contour(ObjectId),
    /// A vertex or via point.
    Point(ObjectId),
    /// A segment, with where along it the hit lies.
    Segment {
        /// The segment.
        segment: ObjectId,
        /// The hit's position as a fraction of the segment's length, from 0 to 1.
        t: f64,
        /// The closest point of the segment to the pointer, in millimetres.
        at: DVec2,
    },
    /// A Bezier or conic handle of a segment.
    Handle {
        /// The segment the handle belongs to.
        segment: ObjectId,
        /// Which handle of the segment.
        end: HandleEnd,
    },
    /// A guide line.
    Guide(ObjectId),
}

/// Which kinds of object a pick or a selection may return. The default allows none.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::PickFilter;
///
/// let filter = PickFilter { points: true, ..PickFilter::default() };
/// assert!(filter.points && !filter.pieces);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PickFilter {
    /// Allow pieces.
    pub pieces: bool,
    /// Allow internal and hole contours.
    pub contours: bool,
    /// Allow vertex and via points.
    pub points: bool,
    /// Allow segments.
    pub segments: bool,
    /// Allow segment handles; a pick still needs the segment in its `handles_of` list.
    pub handles: bool,
    /// Allow guides.
    pub guides: bool,
}

/// The object a target stands for; a handle stands for its segment.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::{HandleEnd, PickTarget, target_id};
///
/// let segment = ObjectId::from_raw(7).unwrap();
/// assert_eq!(target_id(PickTarget::Handle { segment, end: HandleEnd::End }), segment);
/// ```
pub fn target_id(target: PickTarget) -> ObjectId {
    match target {
        PickTarget::Piece(id)
        | PickTarget::Contour(id)
        | PickTarget::Point(id)
        | PickTarget::Guide(id) => id,
        PickTarget::Segment { segment, .. } | PickTarget::Handle { segment, .. } => segment,
    }
}

/// The rank of a target's class in the pick order: lower ranks win.
fn class_rank(target: PickTarget) -> u8 {
    match target {
        PickTarget::Handle { .. } => 0,
        PickTarget::Point(_) => 1,
        PickTarget::Segment { .. } => 2,
        PickTarget::Guide(_) => 3,
        PickTarget::Contour(_) => 4,
        PickTarget::Piece(_) => 5,
    }
}

/// The curves that segment `edge` of `contour` draws.
pub(super) fn edge_curves<'a>(contour: &'a ContourGeom, edge: &EdgeGeom) -> &'a [Curve] {
    contour
        .path
        .curves()
        .get(edge.curves.clone())
        .unwrap_or(&[])
}

/// The polyline through `curves` in millimetres, starting at the first curve's start point, with
/// curves flattened to within `tolerance` millimetres.
pub(super) fn flatten_curves(curves: &[Curve], tolerance: f64) -> Vec<DVec2> {
    let mut points: Vec<DVec2> = curves.first().map(Curve::start).into_iter().collect();
    for curve in curves {
        curve.flatten_into(tolerance, &mut points);
    }
    points
}

/// The position in millimetres of the handle `end` of the Bezier or conic segment `segment`, or
/// [`None`] when the segment has no such handle.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Document, ObjectId};
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{HandleEnd, handle_point};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// assert_eq!(handle_point(&geometry, ObjectId::from_raw(1).unwrap(), HandleEnd::Start), None);
/// ```
pub fn handle_point(geom: &PatternGeometry, segment: ObjectId, end: HandleEnd) -> Option<DVec2> {
    let contour = geom.contour(geom.owner(segment)?.contour?)?;
    let edge = geom.edge(segment)?;
    let curve = edge_curves(contour, edge).first()?;
    match (edge.shape, curve, end) {
        (SegmentShape::Bezier, Curve::Cubic(c), HandleEnd::Start) => Some(c.p1),
        (SegmentShape::Conic, Curve::Conic(c), HandleEnd::Start) => Some(c.p1),
        (SegmentShape::Bezier, Curve::Cubic(c), HandleEnd::End) => Some(c.p2),
        _ => None,
    }
}

/// The vertex and via points of `contour` with their positions in millimetres.
fn contour_points<'a>(
    geom: &'a PatternGeometry,
    contour: &'a ContourGeom,
) -> impl Iterator<Item = (ObjectId, DVec2)> + 'a {
    contour
        .vertices()
        .into_iter()
        .chain(contour.edges.iter().flat_map(|e| e.via.iter().copied()))
        .filter_map(|id| geom.point(id).map(|at| (id, at)))
}

/// The outline and internal contours of `piece`.
fn contours_of(piece: &PieceGeom) -> impl Iterator<Item = &ContourGeom> {
    std::iter::once(&piece.outline).chain(&piece.internals)
}

/// Whether `id` is out of reach: locked, unless `ignore_locks` is set.
fn blocked(geom: &PatternGeometry, id: ObjectId, ignore_locks: bool) -> bool {
    !ignore_locks && geom.is_locked(id)
}

/// One hit with its distance from the pointer in millimetres.
struct Hit {
    /// What was hit.
    target: PickTarget,
    /// The distance from the pointer; zero for a hit inside a piece or a closed contour.
    distance: f64,
}

/// The distance from `at` to `piece` when the pointer is on it, or [`None`]: zero inside the
/// outline and outside every hole, otherwise the distance to the outline within `tolerance`.
fn piece_distance(piece: &PieceGeom, at: DVec2, tolerance: f64) -> Option<f64> {
    let edge = piece.outline.path.closest(at).distance;
    if edge <= tolerance {
        return Some(edge);
    }
    let in_hole = piece
        .internals
        .iter()
        .any(|c| c.role == ContourRole::Hole && c.path.contains(at));
    (piece.outline.path.contains(at) && !in_hole).then_some(0.0)
}

/// The distance from `at` to the contour `contour` when the pointer is on it, or [`None`]: the
/// distance to its path within `tolerance`, or zero inside a closed internal contour.
fn contour_distance(contour: &ContourGeom, at: DVec2, tolerance: f64) -> Option<f64> {
    let near = contour.path.closest(at).distance;
    if near <= tolerance {
        return Some(near);
    }
    (contour.role == ContourRole::Internal && contour.closed && contour.path.contains(at))
        .then_some(0.0)
}

/// The closest approach of the segment `edge` of `contour` to `at` within `tolerance`: the hit and
/// its distance.
fn segment_hit(contour: &ContourGeom, edge: &EdgeGeom, at: DVec2, tolerance: f64) -> Option<Hit> {
    let mut before = 0.0;
    let mut best: Option<(f64, f64, DVec2)> = None;
    for curve in edge_curves(contour, edge) {
        let near = curve.closest(at);
        if best.is_none_or(|(d, _, _)| near.distance < d) {
            best = Some((
                near.distance,
                before + curve.length_between(0.0, near.t),
                near.point,
            ));
        }
        before += curve.length();
    }
    let (distance, along, point) = best?;
    let t = if edge.length > 0.0 {
        (along / edge.length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (distance <= tolerance).then_some(Hit {
        target: PickTarget::Segment {
            segment: edge.segment,
            t,
            at: point,
        },
        distance,
    })
}

/// Every object under `at` that `filter` allows, best first.
///
/// A hit lies within `tolerance` millimetres of the pointer. Hits are ordered by class
/// (handles, points, segments, guides, contours, pieces), then by distance, then by higher id
/// first. A handle is a hit only for a segment listed in `handles_of`. A piece is a hit inside
/// its outline and outside its holes, or within `tolerance` of its outline; a closed internal
/// contour is a hit inside as well as on its path.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{PickFilter, pick_all};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let filter = PickFilter { pieces: true, ..PickFilter::default() };
/// assert!(pick_all(&geometry, DVec2::ZERO, 1.0, &filter, &[]).is_empty());
/// ```
pub fn pick_all(
    geom: &PatternGeometry,
    at: DVec2,
    tolerance: f64,
    filter: &PickFilter,
    handles_of: &[ObjectId],
) -> Vec<PickTarget> {
    pick_ordered(geom, at, tolerance, filter, handles_of, false)
}

/// Every object under `at` that `filter` allows, locked objects included, best first.
///
/// Follows the order and tie-break of [`pick_all`]; the canvas uses it only to find the target of
/// a right-click, so a locked object can be unlocked.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{PickFilter, pick_any};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let filter = PickFilter { pieces: true, ..PickFilter::default() };
/// assert_eq!(pick_any(&geometry, DVec2::ZERO, 1.0, &filter, &[]), None);
/// ```
pub fn pick_any(
    geom: &PatternGeometry,
    at: DVec2,
    tolerance: f64,
    filter: &PickFilter,
    handles_of: &[ObjectId],
) -> Option<PickTarget> {
    pick_ordered(geom, at, tolerance, filter, handles_of, true)
        .into_iter()
        .next()
}

/// The hits of [`pick_all`], with locked objects included when `ignore_locks` is set.
fn pick_ordered(
    geom: &PatternGeometry,
    at: DVec2,
    tolerance: f64,
    filter: &PickFilter,
    handles_of: &[ObjectId],
    ignore_locks: bool,
) -> Vec<PickTarget> {
    let mut hits: Vec<Hit> = Vec::new();
    for piece in geom.pieces() {
        if filter.pieces
            && !blocked(geom, piece.id, ignore_locks)
            && let Some(distance) = piece_distance(piece, at, tolerance)
        {
            hits.push(Hit {
                target: PickTarget::Piece(piece.id),
                distance,
            });
        }
        for contour in contours_of(piece).filter(|c| !blocked(geom, c.id, ignore_locks)) {
            if filter.contours
                && contour.role != ContourRole::Outline
                && let Some(distance) = contour_distance(contour, at, tolerance)
            {
                hits.push(Hit {
                    target: PickTarget::Contour(contour.id),
                    distance,
                });
            }
            if filter.points {
                for (id, position) in contour_points(geom, contour) {
                    let distance = position.distance(at);
                    if distance <= tolerance && !blocked(geom, id, ignore_locks) {
                        hits.push(Hit {
                            target: PickTarget::Point(id),
                            distance,
                        });
                    }
                }
            }
            for edge in contour
                .edges
                .iter()
                .filter(|e| !blocked(geom, e.segment, ignore_locks))
            {
                if filter.segments {
                    hits.extend(segment_hit(contour, edge, at, tolerance));
                }
                if filter.handles && handles_of.contains(&edge.segment) {
                    for end in [HandleEnd::Start, HandleEnd::End] {
                        let distance = handle_point(geom, edge.segment, end)
                            .map(|handle| handle.distance(at))
                            .filter(|d| *d <= tolerance);
                        hits.extend(distance.map(|distance| Hit {
                            target: PickTarget::Handle {
                                segment: edge.segment,
                                end,
                            },
                            distance,
                        }));
                    }
                }
            }
        }
    }
    if filter.guides {
        for guide in geom
            .guides()
            .iter()
            .filter(|g| !blocked(geom, g.id, ignore_locks))
        {
            let direction = dvec2(guide.angle.cos(), guide.angle.sin());
            let distance = direction.perp_dot(at - guide.origin).abs();
            if distance <= tolerance {
                hits.push(Hit {
                    target: PickTarget::Guide(guide.id),
                    distance,
                });
            }
        }
    }
    hits.sort_by(|a, b| {
        class_rank(a.target)
            .cmp(&class_rank(b.target))
            .then(a.distance.total_cmp(&b.distance))
            .then(target_id(b.target).cmp(&target_id(a.target)))
    });
    hits.into_iter().map(|h| h.target).collect()
}

/// The best object under `at`: the first of [`pick_all`].
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{PickFilter, pick};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let filter = PickFilter { pieces: true, ..PickFilter::default() };
/// assert_eq!(pick(&geometry, DVec2::ZERO, 1.0, &filter, &[]), None);
/// ```
pub fn pick(
    geom: &PatternGeometry,
    at: DVec2,
    tolerance: f64,
    filter: &PickFilter,
    handles_of: &[ObjectId],
) -> Option<PickTarget> {
    pick_all(geom, at, tolerance, filter, handles_of)
        .into_iter()
        .next()
}

/// A region that objects must lie entirely inside to be selected.
trait Enclosure {
    /// Whether the point `p` is inside.
    fn holds_point(&self, p: DVec2) -> bool;
    /// Whether every point of every curve of `curves` is inside; false for no curves.
    fn holds_curves(&self, curves: &[Curve]) -> bool;
}

/// A rectangle, tested against the exact bounds of curves.
struct BoxEnclosure(Aabb);

impl Enclosure for BoxEnclosure {
    fn holds_point(&self, p: DVec2) -> bool {
        self.0.contains(p)
    }

    fn holds_curves(&self, curves: &[Curve]) -> bool {
        !curves.is_empty() && curves.iter().all(|c| self.0.contains_box(c.bounds()))
    }
}

/// A polygon with the even-odd rule, tested against curves flattened at
/// `LASSO_FLATTEN_TOLERANCE`.
struct LassoEnclosure<'a>(&'a [DVec2]);

impl LassoEnclosure<'_> {
    /// Even-odd point-in-polygon test: a ray from `p` towards +x crosses the polygon's edges an odd
    /// number of times exactly when `p` is inside.
    fn contains(&self, p: DVec2) -> bool {
        let n = self.0.len();
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (self.0[i], self.0[(i + 1) % n]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }
}

impl Enclosure for LassoEnclosure<'_> {
    fn holds_point(&self, p: DVec2) -> bool {
        self.contains(p)
    }

    fn holds_curves(&self, curves: &[Curve]) -> bool {
        !curves.is_empty()
            && flatten_curves(curves, LASSO_FLATTEN_TOLERANCE)
                .into_iter()
                .all(|p| self.contains(p))
    }
}

/// The ids of the objects `filter` allows that lie entirely inside `region`, ascending.
fn select(geom: &PatternGeometry, region: &dyn Enclosure, filter: &PickFilter) -> Vec<ObjectId> {
    let mut ids = BTreeSet::new();
    for piece in geom.pieces() {
        if filter.pieces
            && !geom.is_locked(piece.id)
            && contours_of(piece).all(|c| region.holds_curves(c.path.curves()))
        {
            ids.insert(piece.id);
        }
        for contour in contours_of(piece).filter(|c| !geom.is_locked(c.id)) {
            if filter.contours
                && contour.role != ContourRole::Outline
                && region.holds_curves(contour.path.curves())
            {
                ids.insert(contour.id);
            }
            if filter.points {
                ids.extend(
                    contour_points(geom, contour)
                        .filter(|(id, at)| !geom.is_locked(*id) && region.holds_point(*at))
                        .map(|(id, _)| id),
                );
            }
            if filter.segments {
                ids.extend(
                    contour
                        .edges
                        .iter()
                        .filter(|e| {
                            !geom.is_locked(e.segment)
                                && region.holds_curves(edge_curves(contour, e))
                        })
                        .map(|e| e.segment),
                );
            }
        }
    }
    ids.into_iter().collect()
}

/// The objects `filter` allows whose exact bounds lie entirely inside `rect`, in ascending id
/// order. A point is inside when its position is. Guides and handles are never selected.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_geom::Aabb;
/// use seamwright_render::canvas::{PickFilter, box_select};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let rect = Aabb::from_points([dvec2(0.0, 0.0), dvec2(10.0, 10.0)]).unwrap();
/// let filter = PickFilter { pieces: true, ..PickFilter::default() };
/// assert!(box_select(&geometry, rect, &filter).is_empty());
/// ```
pub fn box_select(geom: &PatternGeometry, rect: Aabb, filter: &PickFilter) -> Vec<ObjectId> {
    select(geom, &BoxEnclosure(rect), filter)
}

/// The objects `filter` allows whose points, flattened at 0.1 mm, all lie inside `polygon` by the
/// even-odd rule, in ascending id order. A point is inside when its position is. Guides and
/// handles are never selected.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{PickFilter, lasso_select};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let polygon = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0)];
/// let filter = PickFilter { pieces: true, ..PickFilter::default() };
/// assert!(lasso_select(&geometry, &polygon, &filter).is_empty());
/// ```
pub fn lasso_select(
    geom: &PatternGeometry,
    polygon: &[DVec2],
    filter: &PickFilter,
) -> Vec<ObjectId> {
    select(geom, &LassoEnclosure(polygon), filter)
}
