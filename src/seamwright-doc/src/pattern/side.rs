// SPDX-License-Identifier: GPL-3.0-only
//! A side of a seam: a stretch of a contour from one place to another.
//!
//! A place is a segment and a share of that segment's length, so it keeps to its segment when the
//! segment changes length. A side may run over several segments and, round a closed contour, past
//! the contour's first vertex. Lengths are millimetres.

use glam::DVec2;
use seamwright_geom::{Curve, ParamCurve, Path};

use super::measure::point_along;
use super::{ContourGeom, PatternGeometry};
use crate::ObjectId;

#[cfg(test)]
mod tests;

/// The shortest side a seam may have, millimetres.
pub const MIN_SIDE_MM: f64 = 0.01;

/// The error of adding up curve lengths, millimetres: lengths closer than this are one length.
const ROUND_OFF_MM: f64 = 1e-9;

/// How far from a place on a side the direction of the walk is read, millimetres. It is above the
/// error of adding up curve lengths and far below [`MIN_SIDE_MM`].
const DIRECTION_STEP_MM: f64 = 1e-6;

/// A place on a contour: a share of the length of one segment.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::ContourPlace;
///
/// let middle = ContourPlace { segment: ObjectId::from_raw(1).unwrap(), fraction: 0.5 };
/// assert_eq!(middle.fraction, 0.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourPlace {
    /// The segment the place is on.
    pub segment: ObjectId,
    /// The share of the segment's length from its start, 0 to 1.
    pub fraction: f64,
}

/// A stretch of a contour, walked from one place to another.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourPlace, SeamSide};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let place = |fraction| ContourPlace { segment: id(2), fraction };
/// let whole = SeamSide { contour: id(1), from: place(0.0), to: place(1.0), forward: true };
/// assert!(whole.forward);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamSide {
    /// The contour the side runs along.
    pub contour: ObjectId,
    /// The place the walk starts at.
    pub from: ContourPlace,
    /// The place the walk ends at.
    pub to: ContourPlace,
    /// Whether the walk goes in the order of the contour's segments.
    pub forward: bool,
}

/// A point of a side and the direction of the walk there.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_doc::pattern::SidePoint;
///
/// let start = SidePoint { point: DVec2::ZERO, direction: DVec2::X };
/// assert_eq!(start.direction.length(), 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidePoint {
    /// The point, in pattern millimetres.
    pub point: DVec2,
    /// The unit direction of the walk.
    pub direction: DVec2,
}

/// A side read against the geometry of its contour.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::SideGeom;
///
/// fn middle_length_mm(side: &SideGeom<'_>) -> f64 {
///     side.length_mm() / 2.0
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct SideGeom<'a> {
    /// The contour the side runs along.
    contour: &'a ContourGeom,
    /// The length along the contour at the start of the walk, millimetres.
    start_mm: f64,
    /// The length of the side, millimetres.
    length_mm: f64,
    /// Whether the walk goes in the order of the contour's segments.
    forward: bool,
}

/// The length along `contour` at `place`, millimetres, or [`None`] when the contour does not hold
/// the segment.
fn length_of(contour: &ContourGeom, place: ContourPlace) -> Option<f64> {
    let mut before = 0.0;
    for edge in &contour.edges {
        if edge.segment == place.segment {
            return Some(before + place.fraction * edge.length);
        }
        before += edge.length;
    }
    None
}

/// The length that the two ranges of contour length share, millimetres.
fn shared(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

impl<'a> SideGeom<'a> {
    /// Reads `side` against `geometry`: [`None`] when the contour or a segment is missing, or the
    /// side is shorter than [`MIN_SIDE_MM`].
    ///
    /// On a closed contour a walk that would end before it starts goes round past the first
    /// vertex. On an open one such a side is [`None`].
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide, SideGeom};
    ///
    /// let id = |n| ObjectId::from_raw(n).unwrap();
    /// let place = |fraction| ContourPlace { segment: id(2), fraction };
    /// let side = SeamSide { contour: id(1), from: place(0.0), to: place(1.0), forward: true };
    /// let empty = PatternGeometry::build(&Document::new());
    /// assert!(SideGeom::read(&empty, &side).is_none());
    /// ```
    pub fn read(geometry: &'a PatternGeometry, side: &SeamSide) -> Option<SideGeom<'a>> {
        let contour = geometry.contour(side.contour)?;
        let start_mm = length_of(contour, side.from)?;
        let end_mm = length_of(contour, side.to)?;
        let mut length_mm = if side.forward {
            end_mm - start_mm
        } else {
            start_mm - end_mm
        };
        if length_mm.abs() < ROUND_OFF_MM {
            return None;
        }
        if length_mm < 0.0 && contour.closed {
            length_mm += contour.path.length();
        }
        (length_mm >= MIN_SIDE_MM).then_some(SideGeom {
            contour,
            start_mm,
            length_mm,
            forward: side.forward,
        })
    }

    /// The contour the side runs along.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::ObjectId;
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn contour_id(side: &SideGeom<'_>) -> ObjectId {
    ///     side.contour().id
    /// }
    /// ```
    pub fn contour(&self) -> &'a ContourGeom {
        self.contour
    }

    /// The length of the side, millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn difference_mm(a: &SideGeom<'_>, b: &SideGeom<'_>) -> f64 {
    ///     (a.length_mm() - b.length_mm()).abs()
    /// }
    /// ```
    pub fn length_mm(&self) -> f64 {
        self.length_mm
    }

    /// The point at the share `fraction`, 0 to 1, of the side's length from its start. At a
    /// vertex the direction is the one the walk leaves it in, and at the side's end the one it
    /// arrives in.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn middle(side: &SideGeom<'_>) -> DVec2 {
    ///     side.at(0.5).point
    /// }
    /// ```
    pub fn at(&self, fraction: f64) -> SidePoint {
        let sign = if self.forward { 1.0 } else { -1.0 };
        let on_path = |walked_mm: f64| {
            point_along(self.contour, self.start_mm + sign * walked_mm)
                .expect("a length wrapped or clamped to the contour is on its path")
        };
        let walked = fraction * self.length_mm;
        // The direction is read a little way along the walk, so that a place on a vertex takes
        // the segment the walk is on and not the one behind it.
        let ahead = if walked + DIRECTION_STEP_MM <= self.length_mm {
            walked + DIRECTION_STEP_MM
        } else {
            walked - DIRECTION_STEP_MM
        };
        SidePoint {
            point: on_path(walked).point,
            direction: on_path(ahead).tangent * sign,
        }
    }

    /// The share of the side at the length `contour_length_mm` from the contour's first vertex
    /// along its path; [`None`] outside the side.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn holds_the_first_vertex(side: &SideGeom<'_>) -> bool {
    ///     side.fraction_of(0.0).is_some()
    /// }
    /// ```
    pub fn fraction_of(&self, contour_length_mm: f64) -> Option<f64> {
        let mut walked = if self.forward {
            contour_length_mm - self.start_mm
        } else {
            self.start_mm - contour_length_mm
        };
        if self.contour.closed {
            walked = walked.rem_euclid(self.contour.path.length());
            // Round-off just before the start reads as nearly a whole turn.
            if walked > self.contour.path.length() - ROUND_OFF_MM {
                walked = 0.0;
            }
        }
        (-ROUND_OFF_MM..=self.length_mm + ROUND_OFF_MM)
            .contains(&walked)
            .then(|| (walked / self.length_mm).clamp(0.0, 1.0))
    }

    /// The share of the side nearest to `at`, and the distance, millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn is_near(side: &SideGeom<'_>, at: DVec2) -> bool {
    ///     side.closest(at).1 < 2.0
    /// }
    /// ```
    pub fn closest(&self, at: DVec2) -> (f64, f64) {
        let mut best = (0.0, f64::INFINITY);
        for (begin, curve) in self.pieces() {
            let nearest = curve.closest(at);
            let along = begin + curve.length_between(0.0, nearest.t);
            if nearest.distance < best.1
                && let Some(fraction) = self.fraction_of(along)
            {
                best = (fraction, nearest.distance);
            }
        }
        best
    }

    /// A polyline within `tolerance_mm` of the side, from its start to its end.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn drawn(side: &SideGeom<'_>) -> Vec<DVec2> {
    ///     side.polyline(0.1)
    /// }
    /// ```
    pub fn polyline(&self, tolerance_mm: f64) -> Vec<DVec2> {
        let curves = self.pieces().into_iter().map(|(_, curve)| curve).collect();
        let mut points = Path::new(curves, false)
            .expect("the pieces of a side join end to end")
            .flatten(tolerance_mm);
        if !self.forward {
            points.reverse();
        }
        points
    }

    /// The segments the side covers for more than [`MIN_SIDE_MM`], in walking order. Each is
    /// listed once, where the walk first reaches it.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn is_on_one_edge(side: &SideGeom<'_>) -> bool {
    ///     side.segments().len() == 1
    /// }
    /// ```
    pub fn segments(&self) -> Vec<ObjectId> {
        let mut stretches = self.stretches();
        if !self.forward {
            stretches.reverse();
        }
        let mut found = Vec::new();
        for stretch in stretches {
            let mut covered = Vec::new();
            let mut before = 0.0;
            for edge in &self.contour.edges {
                if shared(stretch, (before, before + edge.length)) > MIN_SIDE_MM {
                    covered.push(edge.segment);
                }
                before += edge.length;
            }
            if !self.forward {
                covered.reverse();
            }
            for segment in covered {
                if !found.contains(&segment) {
                    found.push(segment);
                }
            }
        }
        found
    }

    /// Whether the two sides share more than [`MIN_SIDE_MM`] of one contour.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::SideGeom;
    ///
    /// fn may_be_sewn(a: &SideGeom<'_>, b: &SideGeom<'_>) -> bool {
    ///     !a.overlaps(b)
    /// }
    /// ```
    pub fn overlaps(&self, other: &SideGeom<'_>) -> bool {
        if self.contour.id != other.contour.id {
            return false;
        }
        let mut length = 0.0;
        for a in self.stretches() {
            for b in other.stretches() {
                length += shared(a, b);
            }
        }
        length > MIN_SIDE_MM
    }

    /// The ranges of contour length the side covers, millimetres, each from its lower to its
    /// higher end, in the order the contour's path meets them from the side's lowest place. A
    /// side past the first vertex of a closed contour has two.
    fn stretches(&self) -> Vec<(f64, f64)> {
        let total = self.contour.path.length();
        let mut low = if self.forward {
            self.start_mm
        } else {
            self.start_mm - self.length_mm
        };
        if self.contour.closed {
            low = low.rem_euclid(total);
        }
        let high = low + self.length_mm;
        if self.contour.closed && high > total + ROUND_OFF_MM {
            vec![(low, total), (0.0, high - total)]
        } else {
            vec![(low, high)]
        }
    }

    /// The parts of the contour's curves that the side covers, in the order of `stretches`, each
    /// with the contour length at its start, millimetres.
    fn pieces(&self) -> Vec<(f64, Curve)> {
        let mut pieces = Vec::new();
        for (low, high) in self.stretches() {
            let mut before = 0.0;
            for curve in self.contour.path.curves() {
                let length = curve.length();
                let begin = low.max(before);
                let end = high.min(before + length);
                // A part of no length has no direction, so it is left out.
                if end - begin > ROUND_OFF_MM {
                    let parameter = |curve: &Curve, at_mm: f64| {
                        curve
                            .t_at_length(at_mm.clamp(0.0, curve.length()))
                            .expect("a length inside a curve has a parameter")
                    };
                    let head = curve.split(parameter(curve, end - before)).0;
                    let part = head.split(parameter(&head, begin - before)).1;
                    pieces.push((begin, part));
                }
                before += length;
            }
        }
        pieces
    }
}

/// The place at the length `length_mm` along `contour`. A vertex is the start of the segment after
/// it; the full length is the end of the last segment.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourGeom, ContourRole, EdgeGeom, SegmentShape, place_at};
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
/// let contour = ContourGeom {
///     id: id(4),
///     role: ContourRole::Internal,
///     closed: false,
///     locked: false,
///     edges: vec![EdgeGeom {
///         segment: id(3),
///         start: id(1),
///         end: id(2),
///         via: vec![],
///         shape: SegmentShape::Line,
///         curves: 0..1,
///         length: 10.0,
///     }],
///     path: Path::new(vec![Curve::Line(line)], false).unwrap(),
/// };
/// assert_eq!(place_at(&contour, 2.5).fraction, 0.25);
/// ```
pub fn place_at(contour: &ContourGeom, length_mm: f64) -> ContourPlace {
    let mut before = 0.0;
    for edge in &contour.edges {
        if length_mm < before + edge.length - ROUND_OFF_MM {
            return ContourPlace {
                segment: edge.segment,
                fraction: ((length_mm - before) / edge.length).clamp(0.0, 1.0),
            };
        }
        before += edge.length;
    }
    let last = contour.edges.last().expect("a contour has a segment");
    ContourPlace {
        segment: last.segment,
        fraction: 1.0,
    }
}

/// The place of `contour` nearest to `at`, and the distance, millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourGeom, ContourRole, EdgeGeom, SegmentShape, nearest_place};
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
/// let contour = ContourGeom {
///     id: id(4),
///     role: ContourRole::Internal,
///     closed: false,
///     locked: false,
///     edges: vec![EdgeGeom {
///         segment: id(3),
///         start: id(1),
///         end: id(2),
///         via: vec![],
///         shape: SegmentShape::Line,
///         curves: 0..1,
///         length: 10.0,
///     }],
///     path: Path::new(vec![Curve::Line(line)], false).unwrap(),
/// };
/// let (place, distance) = nearest_place(&contour, dvec2(5.0, 2.0));
/// assert_eq!((place.fraction, distance), (0.5, 2.0));
/// ```
pub fn nearest_place(contour: &ContourGeom, at: DVec2) -> (ContourPlace, f64) {
    let nearest = contour.path.closest(at);
    let along = contour.path.length_at(nearest.index, nearest.t);
    (place_at(contour, along), nearest.distance)
}
