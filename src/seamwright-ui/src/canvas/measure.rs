// SPDX-License-Identifier: GPL-3.0-only
//! Measure mode and the internal distance display: the pointer gestures both modes share, the
//! two measured points, and the dimension lines of a selected internal contour or point.
//!
//! Nothing here changes the document. The numbers come from `seamwright_doc::pattern::measure`.

use std::collections::BTreeSet;

use egui::{Event, Key, PointerButton, Pos2, Rect};
use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::pattern::measure::{
    AlongLengths, DistanceMode, contour_position, internal_distances, length_along,
};
use seamwright_geom::{Curve, ParamCurve, Path};
use seamwright_render::canvas::{Marker, OverlayInput, PointShape, Viewport};

use super::select::{CLICK_SLOP_POINTS, tolerance_mm, world_of};
use super::snapping::Snapper;

/// What one frame of the canvas gives the measure and walk gestures.
pub(super) struct PointerFrame<'a> {
    /// The input events of the frame, oldest first.
    pub(super) events: &'a [Event],
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// The geometry of the shown document, or `None` when there is none.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held.
    pub(super) active: bool,
    /// Snaps the positions a click sets.
    pub(super) snap: Snapper<'a>,
}

/// One step of a primary-button gesture.
pub(super) enum Gesture {
    /// A press and its release stayed within the click slop; the position is the press.
    Click(Pos2),
    /// The pointer moved beyond the click slop with the button held, or released after doing so;
    /// the position is where the pointer is.
    Drag(Pos2),
}

/// Reads primary-button presses, moves and releases into gestures.
#[derive(Default)]
pub(super) struct Tracker {
    /// Where the held button went down, and whether the pointer has moved beyond the slop.
    press: Option<(Pos2, bool)>,
}

impl Tracker {
    /// The gestures that the events of `frame` complete or continue, oldest first.
    pub(super) fn update(&mut self, frame: &PointerFrame<'_>) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        for event in frame.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if frame.active && frame.pointer.is_some() && frame.rect.contains(*pos) => {
                    self.press = Some((*pos, false));
                }
                Event::PointerMoved(pos) => {
                    if let Some((start, moved)) = &mut self.press {
                        *moved |= (*pos - *start).length() >= CLICK_SLOP_POINTS;
                        if *moved {
                            gestures.push(Gesture::Drag(*pos));
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some((start, moved)) = self.press.take() {
                        gestures.push(if moved {
                            Gesture::Drag(*pos)
                        } else {
                            Gesture::Click(start)
                        });
                    }
                }
                _ => {}
            }
        }
        gestures
    }
}

/// Whether Escape was pressed in `events`.
pub(super) fn escape_pressed(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            }
        )
    })
}

/// The contour of any piece whose path passes nearest to `at` (millimetres), if it passes
/// within `tolerance` millimetres.
fn contour_near(geometry: &PatternGeometry, at: DVec2, tolerance: f64) -> Option<ObjectId> {
    geometry
        .pieces()
        .iter()
        .flat_map(|piece| std::iter::once(&piece.outline).chain(&piece.internals))
        .map(|contour| (contour.id, contour.path.closest(at).distance))
        .filter(|(_, distance)| *distance <= tolerance)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The two points of a finished measurement, with what they say.
pub(super) struct Reading {
    /// The first point in millimetres.
    pub(super) from: DVec2,
    /// The second point in millimetres.
    pub(super) to: DVec2,
    /// The lengths along the contour both points lie on, or `None` when they lie on none or on
    /// two.
    pub(super) along: Option<AlongLengths>,
}

impl Reading {
    /// The straight distance between the points, in millimetres.
    pub(super) fn distance(&self) -> f64 {
        self.from.distance(self.to)
    }

    /// The offset from the first point to the second, in millimetres.
    pub(super) fn offset(&self) -> DVec2 {
        self.to - self.from
    }

    /// The angle of the offset from the +x axis, in radians.
    pub(super) fn angle(&self) -> f64 {
        self.offset().to_angle()
    }
}

/// The points that measure mode has set.
#[derive(Default)]
pub(super) struct MeasureState {
    /// The points set so far, in millimetres: none, one or two.
    points: Vec<DVec2>,
    /// The pointer gestures.
    tracker: Tracker,
}

impl MeasureState {
    /// Forgets the points.
    pub(super) fn clear(&mut self) {
        self.points.clear();
    }

    /// Reads the events of `frame`: a click sets the next point at its snapped position, and a
    /// click after two points starts again with the new one. Escape forgets the points.
    pub(super) fn update(&mut self, frame: &PointerFrame<'_>) {
        for gesture in self.tracker.update(frame) {
            if let Gesture::Click(pos) = gesture {
                let at = world_of(frame.view, frame.rect, pos);
                let point = frame.snap.snap(at, &BTreeSet::new()).point;
                if self.points.len() >= 2 {
                    self.points.clear();
                }
                self.points.push(point);
            }
        }
        if escape_pressed(frame.events) {
            self.clear();
        }
    }

    /// The finished measurement, or `None` while fewer than two points are set. The lengths along
    /// a contour are given when both points lie within the pick tolerance of `view` of the same
    /// contour.
    pub(super) fn reading(
        &self,
        geometry: Option<&PatternGeometry>,
        view: &Viewport,
    ) -> Option<Reading> {
        let [from, to] = self.points[..] else {
            return None;
        };
        let along = geometry.and_then(|geometry| {
            let tolerance = tolerance_mm(view);
            let contour = contour_near(geometry, from, tolerance)?;
            if contour_near(geometry, to, tolerance)? != contour {
                return None;
            }
            let a = contour_position(geometry, contour, from)?;
            let b = contour_position(geometry, contour, to)?;
            length_along(geometry, a, b).ok()
        });
        Some(Reading { from, to, along })
    }

    /// Adds the markers of the points and the line between them to `input`.
    pub(super) fn add_to(&self, input: &mut OverlayInput) {
        for point in &self.points {
            input.markers.push(Marker {
                at: *point,
                shape: PointShape::Disc,
            });
        }
        if let [from, to] = self.points[..] {
            input.preview_lines.push((vec![from, to], false));
        }
    }
}

/// One dimension line of the internal distance display.
pub(super) struct Dimension {
    /// Where the ray starts, in millimetres.
    pub(super) from: DVec2,
    /// Where the ray meets the outline, in millimetres.
    pub(super) to: DVec2,
    /// The distance, in millimetres.
    pub(super) length: f64,
}

/// How far from a side of its bounds a point may lie and still count as on that side, in
/// millimetres.
const ON_SIDE_MM: f64 = 1e-6;

/// The number of equal parameter steps in which one curve is scanned for its extreme point.
const EXTREME_SCAN_STEPS: usize = 64;

/// The number of golden-section steps that narrow the scan's best step to the extreme point.
const EXTREME_REFINE_STEPS: usize = 80;

/// The point of the closed `path` that lies on the side of its exact bounds that `direction` (a
/// unit axis vector, pointing out of the bounds) faces. It is the rule `internal_distances`
/// applies to a contour, so that a drawn line starts where its number was measured. When a whole edge lies on that side the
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

/// Where the four rays of `internal_distances` for `object` start in `mode`, in the order left,
/// right, top, bottom, or `None` when the geometry holds no contour or point `object`. The rule
/// is the one `internal_distances` documents.
fn ray_starts(
    geometry: &PatternGeometry,
    object: ObjectId,
    mode: DistanceMode,
) -> Option<[DVec2; 4]> {
    let Some(contour) = geometry.contour(object) else {
        return geometry.point(object).map(|point| [point; 4]);
    };
    let bounds = contour.path.bounds();
    let centre = bounds.centre();
    match mode {
        DistanceMode::ToCentre => Some([centre; 4]),
        DistanceMode::ToOutline => Some(
            [DVec2::NEG_X, DVec2::X, DVec2::Y, DVec2::NEG_Y]
                .map(|direction| extreme_point(&contour.path, direction)),
        ),
    }
}

/// The dimension lines of the objects `selection` that `internal_distances` measures in `mode`.
/// An object it refuses, and a ray that meets no outline, give no line.
pub(super) fn dimensions(
    geometry: &PatternGeometry,
    selection: &[ObjectId],
    mode: DistanceMode,
) -> Vec<Dimension> {
    let mut lines = Vec::new();
    for object in selection {
        let Ok(distances) = internal_distances(geometry, *object, mode) else {
            continue;
        };
        let Some(starts) = ray_starts(geometry, *object, mode) else {
            continue;
        };
        let rays = [
            (DVec2::NEG_X, distances.left),
            (DVec2::X, distances.right),
            (DVec2::Y, distances.top),
            (DVec2::NEG_Y, distances.bottom),
        ];
        for (start, (direction, length)) in starts.into_iter().zip(rays) {
            if let Some(length) = length {
                lines.push(Dimension {
                    from: start,
                    to: start + direction * length,
                    length,
                });
            }
        }
    }
    lines
}
